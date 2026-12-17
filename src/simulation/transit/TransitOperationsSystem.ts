import type {
  TransportationEdge,
  TransportationGraph,
} from "../traffic/TransportationGraph.ts";
import type { PathfindingSystem } from "../traffic/PathfindingSystem.ts";
import {
  compareTransitIds,
  retargetStopReference,
  retargetTransferLegs,
  stopListTransitionFor,
  stopReferenceNeedsRetarget,
  type PassengerQueueSystem,
  type PassengerQueueSnapshot,
  type TransitPassengerCohort,
  type TransitStopListChangeContext,
} from "./PassengerQueueSystem.ts";
import type {
  TransitLine,
  TransitLineStopsChange,
  TransitNetworkSystem,
  TransitNetworkSnapshot,
  TransitStopRemoval,
} from "./TransitNetworkSystem.ts";
import type {
  TransitStopHook,
  TransitVehicle,
  TransitVehicleEvent,
  TransitVehicleStateSnapshot,
  TransitVehicleSystem,
} from "./TransitVehicleSystem.ts";
import {
  TRANSIT_DEPOT_DEFINITIONS,
  TRANSIT_FLEET_RULES,
  TRANSIT_LIMITS,
  TRANSIT_MODE_DEFINITIONS,
  type TransitDepotType,
  type TransitMode,
} from "../../data/transit.ts";

export type TransitLineOperationsSnapshot = Readonly<{
  lineId: string;
  fleetLimit: number;
  dispatchedRuns: number;
  missedRuns: number;
  failedRuns: number;
  boardings: number;
  completedPassengerWeight: number;
  fareRevenue: number;
  delayTicks: number;
  vehicleTicks: number;
  operatingCost: number;
  costRecovery: number;
  reliability: number;
}>;
/**
 * The vehicle-aware variant: the base snapshot deliberately carries no
 * active-vehicle count (it used to hard-code 0); only this snapshot, which is
 * handed the live vehicle system, reports how many vehicles are running.
 */
export type TransitLineOperationsWithVehiclesSnapshot =
  TransitLineOperationsSnapshot & Readonly<{ activeVehicles: number }>;
export type TransitDispatchView = Readonly<{
  nextSlotTick: number | null;
  oldestPendingTick: number | null;
  pendingSlots: number;
  dispatchableUnits: number;
  readiness:
    | "paused"
    | "limit"
    | "ready"
    | "maintenance"
    | "in-service"
    | "waiting-on-unit";
}>;
type PersistedLineState = {
  fleetLimit: number;
  nextDispatchTick: number;
  dispatchedRuns: number;
  missedRuns: number;
  failedRuns: number;
  boardings: number;
  completedPassengerWeight: number;
  fareRevenue: number;
  delayTicks: number;
  vehicleTicks: number;
  operatingCost: number;
};
// The dispatch ledger is exactly the persisted shape: no hidden in-memory
// flags. A toggle re-anchors it synchronously (applyEnabledTransition), so
// every save point holds a self-consistent ledger.
export type TransitOperationsStateSnapshot = Readonly<{
  lines: readonly Readonly<{ lineId: string } & PersistedLineState>[];
}>;
/** The ledger row ensure() would create, shared read-only by peekLine. */
const DEFAULT_LINE_STATE: PersistedLineState = Object.freeze({
  fleetLimit: 2,
  nextDispatchTick: 0,
  dispatchedRuns: 0,
  missedRuns: 0,
  failedRuns: 0,
  boardings: 0,
  completedPassengerWeight: 0,
  fareRevenue: 0,
  delayTicks: 0,
  vehicleTicks: 0,
  operatingCost: 0,
});
const COST_PER_TICK: Readonly<Record<TransitMode, number>> = Object.freeze({
  bus: 0.06,
  brt: 0.09,
  tram: 0.12,
  metro: 0.25,
});

/** How often the live core runs the `transit-consistent` kernel invariant. */
export const TRANSIT_INVARIANT_INTERVAL_TICKS = 10;
/**
 * In-memory fare-ledger baseline for one line: the boardings/fareRevenue the
 * ledger held when the line's current fare took effect for new boardings.
 * Past boardings were charged at the fare then in effect, so the ledger can
 * only match `boardings x fare` since this baseline — a fare change re-baselines
 * instead of repricing trips already taken. Baselines are not persisted (they
 * are absent from `TransitOperationsStateSnapshot`); a restore clears them and
 * the next operations step re-establishes them from the restored ledger.
 */
export type TransitFareBaseline = Readonly<{
  lineId: string;
  fare: number;
  boardings: number;
  fareRevenue: number;
}>;
/**
 * In-memory passenger-ledger baseline for one line: the boardings, completed
 * weight and onboard weight the ledger held when its fare baseline was taken.
 * Conservation is residual-relative (`boardings - completed - onboard` never
 * drops below its baseline value), because a migrated ledger can legitimately
 * start below zero residual — riders boarded before boarding accounting
 * existed, or under a ledger that was zeroed by an old-version migration, are
 * onboard against boardings of zero. Like fare baselines these are not
 * persisted; a restore clears them and the next step re-establishes them.
 */
export type TransitPassengerBaseline = Readonly<{
  lineId: string;
  boardings: number;
  completedPassengerWeight: number;
  onboardWeight: number;
}>;

export class TransitOperationsSystem {
  private readonly state = new Map<string, PersistedLineState>();
  private readonly fareBaselines = new Map<
    string,
    { fare: number; boardings: number; fareRevenue: number }
  >();
  private readonly passengerBaselines = new Map<
    string,
    {
      boardings: number;
      completedPassengerWeight: number;
      onboardWeight: number;
    }
  >();
  private fleet: TransitFleetSystem | null = null;
  setFleetLimit(lineId: string, count: number): number {
    const s = this.ensure(lineId);
    s.fleetLimit = Math.max(0, Math.floor(Number.isFinite(count) ? count : 0));
    return s.fleetLimit;
  }
  /**
   * Authoritative enable/disable transition, applied synchronously by the
   * network's enabled-change listener (wired by the core) at the moment the
   * toggle happens — between ticks, so any save taken afterwards persists a
   * self-consistent ledger. Enabling re-anchors the dispatch schedule to the
   * next tick that will run (`nextTick`, supplied by the core clock owner as
   * the tick after the toggle) and drops any backlog slots; disabling drops
   * backlog slots too. The outcome matches the old first-enabled-tick reset
   * for every toggle separated by a tick in the new state; the reset simply
   * happens at the toggle call instead of a tick later.
   */
  applyEnabledTransition(
    lineId: string,
    enabled: boolean,
    nextTick: number,
  ): void {
    const s = this.ensure(lineId);
    if (enabled) {
      s.nextDispatchTick = Math.max(
        0,
        Math.floor(Number.isFinite(nextTick) ? nextTick : 0),
      );
    }
    this.fleet?.clearPending(lineId);
  }
  step(
    tick: number,
    network: TransitNetworkSystem,
    vehicles: TransitVehicleSystem,
    queues: PassengerQueueSystem,
    graph: TransportationGraph,
    pathfinding: PathfindingSystem,
    roadTravelTime: (edge: TransportationEdge) => number,
  ): void {
    const lines = network.listLines().sort((a, b) => a.id.localeCompare(b.id));
    if (this.fleet)
      this.fleet.prepare(
        tick,
        lines,
        (lineId) => this.ensure(lineId).fleetLimit,
      );
    let onboardByLine: Map<string, number> | null = null;
    for (const line of lines) {
      const s = this.ensure(line.id);
      const fareBaseline = this.fareBaselines.get(line.id);
      if (!fareBaseline || fareBaseline.fare !== line.fare) {
        // Onboard weight is only needed when a baseline is (re)established,
        // so the per-line map is computed lazily, at most once per step.
        onboardByLine ??= new Map<string, number>();
        if (onboardByLine.size === 0)
          for (const vehicle of vehicles.listVehicles())
            onboardByLine.set(
              vehicle.lineId,
              (onboardByLine.get(vehicle.lineId) ?? 0) +
                vehicle.onboard.reduce(
                  (sum, cohort) => sum + cohort.travelerWeight,
                  0,
                ),
            );
        this.establishBaselines(
          line.id,
          line.fare,
          s,
          onboardByLine.get(line.id) ?? 0,
        );
      }
      if (!line.enabled) {
        this.fleet?.clearPending(line.id);
        continue;
      }
      if (
        !this.fleet &&
        s.nextDispatchTick < tick &&
        s.dispatchedRuns === 0 &&
        s.missedRuns === 0 &&
        s.failedRuns === 0
      ) {
        // Standalone V7 ledger with no toggle wiring: a never-dispatched
        // ledger whose first slot is already in the past re-anchors to this
        // tick instead of replaying slots from tick zero. Fleet-backed
        // cores re-anchor at the toggle call, and restored fleet ledgers
        // keep their saved continuation (including a stale tick written by
        // a pre-fix save), so this derivation never fires for them.
        s.nextDispatchTick = tick;
      }
      if (this.fleet) {
        this.fleet.dispatchLine(line, tick, s, vehicles);
        continue;
      }
      while (tick >= s.nextDispatchTick) {
        if (vehicles.activeCount(line.id) < s.fleetLimit) {
          if (vehicles.dispatchRun(line, tick)) {
            s.dispatchedRuns++;
          } else {
            s.missedRuns++;
          }
        } else {
          s.missedRuns++;
        }
        s.nextDispatchTick += line.headwayTicks;
        if (line.headwayTicks <= 0) break;
      }
    }
    const delayBefore = new Map(
      vehicles.listVehicles().map((v) => [v.id, v.delayTicks] as const),
    );
    for (const v of vehicles.listVehicles()) {
      const line = network.getLine(v.lineId);
      if (!line) continue;
      const s = this.ensure(v.lineId);
      s.vehicleTicks++;
      s.operatingCost +=
        COST_PER_TICK[line.mode] *
        (this.fleet ? this.fleet.costMultiplier(v.id) : 1);
    }
    const events = vehicles.step(
      tick,
      network,
      queues,
      graph,
      pathfinding,
      roadTravelTime,
      this.fleet ? this.fleet.stopHook() : undefined,
    );
    for (const v of vehicles.listVehicles()) {
      const delta = Math.max(0, v.delayTicks - (delayBefore.get(v.id) ?? 0));
      if (delta > 0) this.ensure(v.lineId).delayTicks += delta;
    }
    this.apply(events);
    this.fleet?.release(events, tick);
  }
  /**
   * Synchronous road-change settle for transit runs: repairs every vehicle
   * naming a demolished road edge (see TransitVehicleSystem) and applies
   * the resulting events exactly as step() does — failed-run counters and
   * fleet-unit release — so a save taken between ticks never names a
   * demolished road edge and the fleet binding stays valid.
   */
  repairRoutesAfterRoadChange(
    network: TransitNetworkSystem,
    vehicles: TransitVehicleSystem,
    queues: PassengerQueueSystem,
    graph: TransportationGraph,
    tick: number,
  ): void {
    const events = vehicles.repairRoutesAfterRoadChange(
      graph,
      network,
      queues,
      tick,
    );
    this.apply(events);
    this.fleet?.release(events, tick);
  }
  /**
   * Synchronous stop-removal settle, run in the deletion call (the core
   * wires it to TransitNetworkSystem.onStopRemoved; `tick` is the next tick
   * number, matching the road-change settle). See
   * settleAfterStopListChange for the shared rules.
   */
  settleAfterStopRemoval(
    network: TransitNetworkSystem,
    removal: TransitStopRemoval,
    vehicles: TransitVehicleSystem,
    queues: PassengerQueueSystem,
    tick: number,
  ): void {
    this.settleAfterStopListChange(
      {
        deletedStops: [removal.stop],
        transitions: removal.affectedLines.map((line) => ({
          lineId: line.lineId,
          stopIdsBefore: line.stopIdsBefore,
          stopIdsAfter: line.stopIdsAfter,
        })),
      },
      network,
      vehicles,
      queues,
      tick,
    );
  }
  /**
   * Synchronous settle for a line stop-list rewrite (setLineStops: the
   * player's remove-stop-from-line, set-route, and append-stop commands,
   * wired by the core to TransitNetworkSystem.onLineStopsChange). Same
   * rules as stop removal, by stop id: cohorts whose boarding or alighting
   * stop the rewrite dropped re-target or strand exactly as for a deleted
   * stop, and vehicles re-base by stop id (a reorder that breaks segment
   * adjacency settles the vehicle dwelling at its destination — see
   * TransitVehicleSystem.settleAfterStopListChange). No stop is deleted,
   * so deletedStops is empty.
   */
  settleAfterLineStopsChange(
    network: TransitNetworkSystem,
    change: TransitLineStopsChange,
    vehicles: TransitVehicleSystem,
    queues: PassengerQueueSystem,
    tick: number,
  ): void {
    this.settleAfterStopListChange(
      { deletedStops: [], transitions: [change] },
      network,
      vehicles,
      queues,
      tick,
    );
  }
  /**
   * Shared stop-list settle (stop deletion and stop-list rewrites):
   * vehicles are settled first (cohorts re-targeted, dwelling/stranded
   * runs failed through the requeue/refund path, stop indices re-based —
   * see TransitVehicleSystem), their events applied exactly as step()'s
   * are, then waiting cohorts are settled (see
   * PassengerQueueSystem.settleAfterStopListChange and
   * retargetQueuedCohort). Every dropped cohort's weight — waiting cohorts
   * stranded at a dropped stop or on a line with no viable re-target, and
   * onboard cohorts dropped because their line has no stops left — is
   * accounted in the fleet schedule's left-behind counter for its line; no
   * fare is charged for a waiting cohort, so stranding one needs no refund,
   * and the passenger ledger is untouched by waiting-cohort stranding (a
   * cohort enters boardings only when it boards). Arrival-history keys are
   * stop indices, so they are dropped for changed lines. Only existing
   * persisted shapes are mutated: no save version changes.
   *
   * Atomic across the touched subsystems: snapshots of vehicles, queues,
   * operations (including the in-memory fare/passenger baselines apply()
   * can mutate) and fleet are captured first, and a throw in either the
   * vehicle or the queue phase restores all of them before propagating.
   * The network rewrite that triggered the settle is not part of the
   * capture — rolling that back is the caller's transaction checkpoint.
   */
  private settleAfterStopListChange(
    context: TransitStopListChangeContext,
    network: TransitNetworkSystem,
    vehicles: TransitVehicleSystem,
    queues: PassengerQueueSystem,
    tick: number,
  ): void {
    const vehicleSnapshot = vehicles.snapshotState();
    const queueSnapshot = queues.snapshot();
    const operationsSnapshot = this.snapshotState();
    const fareBaselines = this.fareBaselinesSnapshot();
    const passengerBaselines = this.passengerBaselinesSnapshot();
    const fleetSnapshot = this.fleet?.snapshot();
    try {
      const vehicleResult = vehicles.settleAfterStopListChange(
        context,
        network,
        queues,
        tick,
      );
      this.apply(vehicleResult.events);
      this.fleet?.release(vehicleResult.events, tick);
      const queued = queues.settleAfterStopListChange((cohort) =>
        this.retargetQueuedCohort(context, network, cohort),
      );
      if (this.fleet) {
        const strandedWeights = new Map<string, number>();
        for (const entry of vehicleResult.stranded)
          strandedWeights.set(
            entry.lineId,
            (strandedWeights.get(entry.lineId) ?? 0) + entry.weight,
          );
        for (const cohort of queued.stranded)
          strandedWeights.set(
            cohort.lineId,
            (strandedWeights.get(cohort.lineId) ?? 0) + cohort.travelerWeight,
          );
        for (const [lineId, weight] of [...strandedWeights.entries()].sort(
          (a, b) => compareTransitIds(a[0], b[0]),
        ))
          this.fleet.recordStrandedWeight(lineId, weight);
        this.fleet.clearArrivalHistoryForLines(
          context.transitions.map((transition) => transition.lineId),
        );
      }
    } catch (error) {
      vehicles.restoreCaptured(vehicleSnapshot);
      queues.restoreCaptured(queueSnapshot);
      this.restoreCaptured(operationsSnapshot);
      this.fareBaselines.clear();
      for (const baseline of fareBaselines)
        this.fareBaselines.set(baseline.lineId, {
          fare: baseline.fare,
          boardings: baseline.boardings,
          fareRevenue: baseline.fareRevenue,
        });
      this.passengerBaselines.clear();
      for (const baseline of passengerBaselines)
        this.passengerBaselines.set(baseline.lineId, {
          boardings: baseline.boardings,
          completedPassengerWeight: baseline.completedPassengerWeight,
          onboardWeight: baseline.onboardWeight,
        });
      if (this.fleet && fleetSnapshot) this.fleet.restore(fleetSnapshot);
      throw error;
    }
  }
  /**
   * Queue-side re-target for one waiting cohort:
   * - every cohort queued on a line this change drops below two stops
   *   strands (null), referenced the dropped stop or not — a one-stop
   *   disabled line can never serve it, and stranding keeps the weight
   *   accounted instead of leaving it waiting forever;
   * - a cohort queued at a boarding stop the change dropped from its
   *   line (or deleted) strands, exactly as at a deleted stop;
   * - otherwise a dropped alighting stop becomes the nearest remaining
   *   stop on its line (survivor distance by old position, direction
   *   tie-break — see retargetStopReference), stranding when the line is
   *   missing or has fewer than two stops left, or when the re-target
   *   would degenerate to boarding == alighting.
   * Transfer legs re-target per leg, truncating where a leg cannot be
   * re-targeted. Cohorts the change never touched pass through unchanged.
   */
  private retargetQueuedCohort(
    context: TransitStopListChangeContext,
    network: TransitNetworkSystem,
    cohort: TransitPassengerCohort,
  ): TransitPassengerCohort | null {
    const transition = stopListTransitionFor(context, cohort.lineId);
    if (transition && transition.stopIdsAfter.length < 2) return null;
    if (
      stopReferenceNeedsRetarget(context, cohort.lineId, cohort.boardingStopId)
    )
      return null;
    const alightingNeeds = stopReferenceNeedsRetarget(
      context,
      cohort.lineId,
      cohort.alightingStopId,
    );
    const legsNeed = cohort.transferLegs.some(
      (leg) =>
        stopReferenceNeedsRetarget(context, leg.lineId, leg.boardingStopId) ||
        stopReferenceNeedsRetarget(context, leg.lineId, leg.alightingStopId),
    );
    if (!alightingNeeds && !legsNeed) return cohort;
    let alightingStopId = cohort.alightingStopId;
    let retargetedAlighting = false;
    if (alightingNeeds) {
      const line = network.getLine(cohort.lineId);
      if (!line || line.stopIds.length < 2) return null;
      const target = retargetStopReference(
        context,
        cohort.lineId,
        line,
        (id) => network.getStop(id),
        cohort.alightingStopId,
        cohort.directionKey,
        "nearest",
      );
      if (!target || target === cohort.boardingStopId) return null;
      alightingStopId = target;
      retargetedAlighting = true;
    }
    return {
      ...cohort,
      alightingStopId,
      transferLegs: retargetTransferLegs(
        context,
        network,
        cohort.transferLegs,
        retargetedAlighting ? alightingStopId : undefined,
      ),
    };
  }
  /** 5R: installs (or removes) depot-backed fleet and timetable operations. Absent, dispatch is the V7 model. */
  setFleetPolicy(fleet: TransitFleetSystem | null): void {
    this.fleet = fleet;
  }
  fleetLimit(lineId: string): number {
    return this.ensure(lineId).fleetLimit;
  }
  snapshotLine(lineId: string): TransitLineOperationsSnapshot {
    return this.describeLine(lineId, this.ensure(lineId));
  }
  /** Read-only counterpart of snapshotLine: a never-dispatched line reports the same defaults without creating a ledger row. Presentation getters must be able to run between ticks without changing what a save holds. */
  peekLine(lineId: string): TransitLineOperationsSnapshot {
    return this.describeLine(
      lineId,
      this.state.get(lineId) ?? DEFAULT_LINE_STATE,
    );
  }
  peekLineWithVehicles(
    lineId: string,
    vehicles: TransitVehicleSystem,
  ): TransitLineOperationsWithVehiclesSnapshot {
    return {
      ...this.peekLine(lineId),
      activeVehicles: vehicles.activeCount(lineId),
    };
  }
  /** Reads the booked line slot and present capacity; not a prediction of departure time. */
  peekDispatch(
    line: TransitLine,
    vehicles: TransitVehicleSystem,
  ): TransitDispatchView {
    const state = this.state.get(line.id) ?? DEFAULT_LINE_STATE;
    const active = vehicles.activeCount(line.id);
    const inventory = this.fleet?.peekDispatchInventory(line.id);
    const dispatchableUnits =
      inventory?.ready ?? Math.max(0, state.fleetLimit - active);
    return Object.freeze({
      nextSlotTick: line.enabled ? state.nextDispatchTick : null,
      oldestPendingTick: line.enabled
        ? (inventory?.oldestPendingTick ?? null)
        : null,
      pendingSlots: line.enabled ? (inventory?.pendingSlots ?? 0) : 0,
      dispatchableUnits,
      readiness: !line.enabled
        ? "paused"
        : active >= state.fleetLimit
          ? "limit"
          : dispatchableUnits > 0
            ? "ready"
            : inventory?.maintenance
              ? "maintenance"
              : (inventory?.inService ?? 0) > 0
                ? "in-service"
                : "waiting-on-unit",
    });
  }
  private describeLine(
    lineId: string,
    s: PersistedLineState,
  ): TransitLineOperationsSnapshot {
    const costRecovery =
      s.operatingCost <= 0
        ? s.fareRevenue > 0
          ? 1
          : 0
        : s.fareRevenue / s.operatingCost;
    const reliability =
      s.vehicleTicks <= 0
        ? 1
        : Math.max(
            0,
            Math.min(1, 1 - s.delayTicks / Math.max(1, s.vehicleTicks)),
          );
    return {
      lineId,
      fleetLimit: s.fleetLimit,
      dispatchedRuns: s.dispatchedRuns,
      missedRuns: s.missedRuns,
      failedRuns: s.failedRuns,
      boardings: s.boardings,
      completedPassengerWeight: s.completedPassengerWeight,
      fareRevenue: s.fareRevenue,
      delayTicks: s.delayTicks,
      vehicleTicks: s.vehicleTicks,
      operatingCost: s.operatingCost,
      costRecovery,
      reliability,
    };
  }
  snapshotLineWithVehicles(
    lineId: string,
    vehicles: TransitVehicleSystem,
  ): TransitLineOperationsWithVehiclesSnapshot {
    return {
      ...this.snapshotLine(lineId),
      activeVehicles: vehicles.activeCount(lineId),
    };
  }
  listLineIds(): string[] {
    return [...this.state.keys()].sort();
  }
  snapshotState(): TransitOperationsStateSnapshot {
    return Object.freeze({
      lines: Object.freeze(
        [...this.state.entries()]
          .sort((a, b) => a[0].localeCompare(b[0]))
          .map(([lineId, state]) => Object.freeze({ lineId, ...state })),
      ),
    });
  }
  restoreState(snapshot: TransitOperationsStateSnapshot): void {
    // Validate-then-commit: every counter is checked against the candidate
    // map first, so a forged snapshot throws with live counters untouched.
    // Counts and ticks are integers; boardings, completed weight, fare
    // revenue, delay and operating cost are weights/money and may be
    // fractional, but must be finite and never negative.
    if (
      !snapshot ||
      typeof snapshot !== "object" ||
      !Array.isArray(snapshot.lines)
    )
      throw new Error("invalid transit operations state");
    const integerCount = (value: unknown): value is number =>
      typeof value === "number" && Number.isInteger(value) && value >= 0;
    const finiteAmount = (value: unknown): value is number =>
      typeof value === "number" && Number.isFinite(value) && value >= 0;
    const restored = new Map<string, PersistedLineState>();
    for (const line of snapshot.lines) {
      if (
        !line ||
        typeof line !== "object" ||
        typeof line.lineId !== "string" ||
        line.lineId.length === 0 ||
        restored.has(line.lineId) ||
        !integerCount(line.fleetLimit) ||
        !integerCount(line.nextDispatchTick) ||
        !integerCount(line.dispatchedRuns) ||
        !integerCount(line.missedRuns) ||
        !integerCount(line.failedRuns) ||
        !integerCount(line.vehicleTicks) ||
        !finiteAmount(line.boardings) ||
        !finiteAmount(line.completedPassengerWeight) ||
        !finiteAmount(line.fareRevenue) ||
        !finiteAmount(line.delayTicks) ||
        !finiteAmount(line.operatingCost)
      )
        throw new Error("invalid transit operations state");
      const { lineId, ...state } = line;
      restored.set(lineId, { ...state });
    }
    this.state.clear();
    for (const [lineId, state] of restored) this.state.set(lineId, state);
    // Baselines describe boardings since the fare in effect when they were
    // taken; a restored ledger re-establishes them on the next step.
    this.fareBaselines.clear();
    this.passengerBaselines.clear();
  }
  /** Sorted in-memory fare baselines for the `transit-consistent` invariant. */
  fareBaselinesSnapshot(): readonly TransitFareBaseline[] {
    return Object.freeze(
      [...this.fareBaselines.entries()]
        .sort((a, b) => a[0].localeCompare(b[0]))
        .map(([lineId, baseline]) => Object.freeze({ lineId, ...baseline })),
    );
  }
  /** Sorted in-memory passenger baselines for the `transit-consistent` invariant. */
  passengerBaselinesSnapshot(): readonly TransitPassengerBaseline[] {
    return Object.freeze(
      [...this.passengerBaselines.entries()]
        .sort((a, b) => a[0].localeCompare(b[0]))
        .map(([lineId, baseline]) => Object.freeze({ lineId, ...baseline })),
    );
  }
  private establishBaselines(
    lineId: string,
    fare: number,
    s: PersistedLineState,
    onboardWeight: number,
  ): void {
    this.fareBaselines.set(lineId, {
      fare,
      boardings: s.boardings,
      fareRevenue: s.fareRevenue,
    });
    this.passengerBaselines.set(lineId, {
      boardings: s.boardings,
      completedPassengerWeight: s.completedPassengerWeight,
      onboardWeight,
    });
  }
  /** Rollback only: assigns a snapshot captured from this system directly, without re-validation (see PassengerQueueSystem.restoreCaptured). */
  restoreCaptured(snapshot: TransitOperationsStateSnapshot): void {
    this.state.clear();
    for (const line of snapshot.lines) {
      const { lineId, ...state } = line;
      this.state.set(lineId, { ...state });
    }
  }
  private apply(events: readonly TransitVehicleEvent[]): void {
    for (const e of events) {
      const s = this.ensure(e.lineId);
      if (e.type === "boarded") {
        s.boardings += e.weight ?? 0;
        s.fareRevenue += e.fareRevenue ?? 0;
      } else if (e.type === "passenger_completed")
        s.completedPassengerWeight += e.weight ?? 0;
      else if (e.type === "passenger_left_behind")
        this.fleet?.recordLeftBehindWeight(e.lineId, e.weight ?? 0);
      else if (e.type === "run_failed") {
        s.failedRuns++;
        this.applyRefund(s, e);
      } else if (e.type === "fare_refunded") {
        // Stop-list settle dropped one onboard cohort while its run
        // otherwise continues: refund without counting a failed run.
        this.applyRefund(s, e);
      }
    }
  }
  /**
   * F1 refund accounting shared by run_failed and fare_refunded: refunds
   * the fare charged at boarding (and the boardings weight it was charged
   * on) in the statistics. If the treasury was already credited,
   * MobilityScheduler's fiscal cursor nets the refund against future
   * fares (see consumeFiscalDelta).
   */
  private applyRefund(s: PersistedLineState, e: TransitVehicleEvent): void {
    const fareBefore = s.fareRevenue;
    const boardingsBefore = s.boardings;
    if (e.fareRefund) s.fareRevenue = Math.max(0, s.fareRevenue - e.fareRefund);
    if (e.boardingsRefund)
      s.boardings = Math.max(0, s.boardings - e.boardingsRefund);
    // Keep the fare baseline describing this ledger: a refund of a cohort
    // boarded before the baseline fare took effect removes the fare it was
    // actually charged, which the baseline must absorb so that
    // fareRevenue - baseline matches boardings since the baseline x fare.
    // Absorb only the amounts actually removed: when a restored ledger is
    // smaller than the refund the Math.max(0, ...) clamp engages, and
    // absorbing the full refund would drift the baseline off the ledger.
    const baseline = this.fareBaselines.get(e.lineId);
    if (baseline && (e.fareRefund || e.boardingsRefund))
      baseline.fareRevenue +=
        -(fareBefore - s.fareRevenue) +
        (boardingsBefore - s.boardings) * baseline.fare;
  }
  private ensure(id: string): PersistedLineState {
    let s = this.state.get(id);
    if (!s) {
      s = { ...DEFAULT_LINE_STATE };
      this.state.set(id, s);
    }
    return s;
  }
}

// ---- 5R.3 scheduled operations and 5R.4 depots and fleet (folded here; the TypeScript file count is frozen).
export const CONTRACT_DEPOT_ID = "depot:regional";
export type TransitUnitState =
  "ready" | "in_service" | "awaiting_bay" | "maintenance";
export type TransitDepot = Readonly<{
  id: string;
  type: TransitDepotType;
  x: number;
  y: number;
}>;
export type TransitFleetUnit = Readonly<{
  id: string;
  depotId: string;
  lineId: string;
  mode: TransitMode;
  condition: number;
  state: TransitUnitState;
  remainingTicks: number;
  vehicleId: string | null;
  serviceStartTick: number;
}>;
export type TransitScheduledRun = Readonly<{
  vehicleId: string;
  unitId: string;
  lineId: string;
  slotTick: number;
  departedTick: number;
}>;
export type TransitLineSchedule = Readonly<{
  lineId: string;
  pendingSlots: readonly number[];
  scheduledRuns: number;
  missedSlots: number;
  lateDepartures: number;
  departureLatenessTicks: number;
  unitShortTicks: number;
  arrivals: number;
  onTimeArrivals: number;
  arrivalLatenessTicks: number;
  bunchedArrivals: number;
  holdTicks: number;
  leftBehindWeight: number;
  unitShortfall: number;
}>;
export type TransitFleetSnapshot = Readonly<{
  contractCapacity: number;
  nextDepotId: number;
  nextUnitId: number;
  depots: readonly TransitDepot[];
  units: readonly TransitFleetUnit[];
  runs: readonly TransitScheduledRun[];
  schedules: readonly TransitLineSchedule[];
  lastArrivals: readonly Readonly<{ key: string; tick: number }>[];
}>;
export type TransitLineFleetView = Readonly<{
  lineId: string;
  units: number;
  ready: number;
  inService: number;
  inMaintenance: number;
  contractUnits: number;
  shortfall: number;
  pendingSlots: number;
  scheduledRuns: number;
  missedSlots: number;
  lateDepartures: number;
  meanDepartureLateness: number;
  onTimeShare: number;
  bunchedArrivals: number;
  holdTicks: number;
  leftBehindWeight: number;
  meanCondition: number;
}>;
export type TransitDepotView = Readonly<{
  id: string;
  type: TransitDepotType;
  label: string;
  x: number;
  y: number;
  units: number;
  storage: number;
  inMaintenance: number;
  maintenanceBays: number;
  awaitingBay: number;
}>;
type MutableUnit = {
  -readonly [K in keyof TransitFleetUnit]: TransitFleetUnit[K];
};
type MutableSchedule = {
  -readonly [K in keyof TransitLineSchedule]: TransitLineSchedule[K];
} & { pendingSlots: number[] };
type DispatchLedger = {
  nextDispatchTick: number;
  dispatchedRuns: number;
  missedRuns: number;
  fleetLimit: number;
};
/** Zeroed schedule counters: ensure() copies them per line (with a fresh pendingSlots array); peek views read them directly for schedule-less lines. */
const DEFAULT_LINE_SCHEDULE: Readonly<
  Omit<MutableSchedule, "lineId" | "pendingSlots">
> &
  Readonly<{ pendingSlots: readonly number[] }> = Object.freeze({
  pendingSlots: Object.freeze([]),
  scheduledRuns: 0,
  missedSlots: 0,
  lateDepartures: 0,
  departureLatenessTicks: 0,
  unitShortTicks: 0,
  arrivals: 0,
  onTimeArrivals: 0,
  arrivalLatenessTicks: 0,
  bunchedArrivals: 0,
  holdTicks: 0,
  leftBehindWeight: 0,
  unitShortfall: 0,
});
const UNIT_STATES: ReadonlySet<string> = new Set([
  "ready",
  "in_service",
  "awaiting_bay",
  "maintenance",
]);
const finiteNonNegative = (value: unknown): value is number =>
  typeof value === "number" && Number.isFinite(value) && value >= 0;
const integerNonNegative = (value: unknown): value is number =>
  typeof value === "number" && Number.isInteger(value) && value >= 0;
const trailingIdNumber = (id: string): number => {
  const match = /(\d+)$/.exec(id);
  return match ? Number(match[1]) : 0;
};
/**
 * Vehicles are owned units stored at depots. A timetable slot departs only when a
 * ready unit of the line is free; otherwise it waits (departing late) for up to one
 * headway and is then missed. Lateness therefore carries from run to run when a
 * unit's round trip outlasts the headway, and headway holding at stops damps bunching.
 */
export class TransitFleetSystem {
  private readonly depots = new Map<string, TransitDepot>();
  private readonly units = new Map<string, MutableUnit>();
  private readonly runs = new Map<string, TransitScheduledRun>();
  private readonly schedules = new Map<string, MutableSchedule>();
  private readonly lastArrivals = new Map<string, number>();
  private contractCapacity: number = TRANSIT_FLEET_RULES.contractUnits;
  private nextDepotId = 1;
  private nextUnitId = 1;
  private depotRevisionValue = 0;
  revision = 0;

  get depotRevision(): number {
    return this.depotRevisionValue;
  }

  /** Whether another depot ID can be issued without charging or mutating state. */
  hasDepotIdSpace(): boolean {
    return this.nextDepotId < Number.MAX_SAFE_INTEGER;
  }

  addDepot(type: TransitDepotType, x: number, y: number): string {
    if (!this.hasDepotIdSpace())
      throw new Error("transit depot ID space exhausted");
    const id = `transit-depot:${this.nextDepotId++}`;
    this.depots.set(id, Object.freeze({ id, type, x, y }));
    this.depotRevisionValue++;
    this.revision++;
    return id;
  }
  getDepotAt(x: number, y: number): TransitDepot | undefined {
    for (const depot of this.depots.values())
      if (depot.x === x && depot.y === y) return depot;
    return undefined;
  }
  listDepots(): TransitDepot[] {
    return [...this.depots.values()].sort((a, b) =>
      compareTransitIds(a.id, b.id),
    );
  }
  listUnits(): TransitFleetUnit[] {
    return [...this.units.values()]
      .map((unit) => Object.freeze({ ...unit }))
      .sort((a, b) => compareTransitIds(a.id, b.id));
  }
  getRun(vehicleId: string): TransitScheduledRun | undefined {
    return this.runs.get(vehicleId);
  }
  get contractUnitCapacity(): number {
    return this.contractCapacity;
  }

  /** Maintenance, unit procurement into depot storage and retirement of surplus units. */
  prepare(
    tick: number,
    lines: readonly TransitLine[],
    fleetLimit: (lineId: string) => number,
  ): void {
    void tick;
    const live = new Map(lines.map((line) => [line.id, line] as const));
    // A disabled line is a frozen pause for its parked units: ready and
    // awaiting_bay units keep their identity and condition, take no bay and
    // start no maintenance while the line is disabled, and no units are
    // procured for it. The one exception: a unit already in a maintenance
    // bay when its line is disabled finishes its remaining ticks (returning
    // ready at condition 100) — it occupies its bay until then. Retirement
    // still applies (below), and an enabled line may evict the oldest idle
    // parked unit to free depot storage (below). Only a missing line, a mode
    // change, or a missing depot orphans a unit, whatever the enabled state.
    for (const unit of this.sortedUnits()) {
      if (unit.state !== "maintenance") continue;
      unit.remainingTicks = Math.max(0, unit.remainingTicks - 1);
      if (unit.remainingTicks === 0) {
        unit.state = "ready";
        unit.condition = 100;
      }
    }
    const busy = new Map<string, number>();
    for (const unit of this.units.values())
      if (unit.state === "maintenance")
        busy.set(unit.depotId, (busy.get(unit.depotId) ?? 0) + 1);
    for (const unit of this.sortedUnits()) {
      if (unit.state !== "awaiting_bay") continue;
      const line = live.get(unit.lineId);
      if (line && !line.enabled) continue;
      const inBays = busy.get(unit.depotId) ?? 0;
      if (inBays >= this.depotBays(unit.depotId)) continue;
      unit.state = "maintenance";
      unit.remainingTicks = TRANSIT_FLEET_RULES.maintenanceTicks;
      busy.set(unit.depotId, inBays + 1);
    }
    for (const unit of this.sortedUnits()) {
      const line = live.get(unit.lineId);
      const orphaned =
        !line ||
        line.mode !== unit.mode ||
        (unit.depotId !== CONTRACT_DEPOT_ID && !this.depots.has(unit.depotId));
      if (orphaned && unit.state !== "in_service") this.units.delete(unit.id);
    }
    for (const key of [...this.lastArrivals.keys()])
      if (!live.has(key.slice(0, key.indexOf("|"))))
        this.lastArrivals.delete(key);
    for (const line of [...lines].sort((a, b) => a.id.localeCompare(b.id))) {
      const schedule = this.ensure(line.id);
      const target = Math.max(0, fleetLimit(line.id));
      const owned = this.sortedUnits().filter(
        (unit) => unit.lineId === line.id,
      );
      // Retirement applies to disabled lines too: lowering the limit below
      // the parked count frees the surplus idle units (newest first), so a
      // permanently disabled line cannot squat on depot storage forever.
      for (const unit of owned
        .filter((candidate) => candidate.state !== "in_service")
        .reverse()) {
        if (owned.length <= target) break;
        this.units.delete(unit.id);
        owned.splice(owned.indexOf(unit), 1);
      }
      if (!line.enabled) {
        schedule.unitShortfall = 0;
        continue;
      }
      for (const unit of owned) {
        if (unit.depotId !== CONTRACT_DEPOT_ID || unit.state !== "ready")
          continue;
        const depotId = this.depotWithRoom(line.mode);
        if (depotId) unit.depotId = depotId;
      }
      let count = owned.length;
      while (count < target) {
        // Parked units of disabled lines keep their storage slot, but never
        // block an enabled line: before falling back to a premium contract
        // unit, retire the oldest idle disabled-line unit from a depot that
        // can store this line's mode to free a slot.
        const depotId =
          this.depotWithRoom(line.mode) ??
          this.retireOldestDisabledIdleFor(line, live) ??
          (this.unitsAt(CONTRACT_DEPOT_ID) < this.contractCapacity
            ? CONTRACT_DEPOT_ID
            : null);
        if (!depotId) break;
        if (this.nextUnitId >= Number.MAX_SAFE_INTEGER) break;
        const id = `transit-unit:${this.nextUnitId++}`;
        this.units.set(id, {
          id,
          depotId,
          lineId: line.id,
          mode: line.mode,
          condition: 100,
          state: "ready",
          remainingTicks: 0,
          vehicleId: null,
          serviceStartTick: 0,
        });
        count++;
      }
      schedule.unitShortfall = Math.max(0, target - count);
    }
  }

  dispatchLine(
    line: TransitLine,
    tick: number,
    ledger: DispatchLedger,
    vehicles: TransitVehicleSystem,
  ): void {
    const schedule = this.ensure(line.id);
    while (tick >= ledger.nextDispatchTick) {
      schedule.pendingSlots.push(ledger.nextDispatchTick);
      schedule.scheduledRuns++;
      ledger.nextDispatchTick += line.headwayTicks;
      if (line.headwayTicks <= 0) break;
    }
    while (schedule.pendingSlots.length > 0) {
      const slot = schedule.pendingSlots[0] as number;
      if (tick - slot > line.headwayTicks) {
        schedule.pendingSlots.shift();
        schedule.missedSlots++;
        ledger.missedRuns++;
        continue;
      }
      const unit = this.sortedUnits().find(
        (candidate) =>
          candidate.lineId === line.id &&
          candidate.state === "ready" &&
          candidate.condition >= TRANSIT_FLEET_RULES.minDispatchCondition,
      );
      if (!unit || vehicles.activeCount(line.id) >= ledger.fleetLimit) {
        schedule.unitShortTicks++;
        break;
      }
      const vehicleId = vehicles.dispatchRun(line, tick);
      schedule.pendingSlots.shift();
      if (!vehicleId) {
        schedule.missedSlots++;
        ledger.missedRuns++;
        continue;
      }
      unit.state = "in_service";
      unit.vehicleId = vehicleId;
      unit.serviceStartTick = tick;
      this.runs.set(
        vehicleId,
        Object.freeze({
          vehicleId,
          unitId: unit.id,
          lineId: line.id,
          slotTick: slot,
          departedTick: tick,
        }),
      );
      ledger.dispatchedRuns++;
      const lateness = tick - slot;
      if (lateness > 0) {
        schedule.lateDepartures++;
        schedule.departureLatenessTicks += lateness;
      }
    }
  }

  clearPending(lineId: string): void {
    const schedule = this.schedules.get(lineId);
    if (schedule) schedule.pendingSlots.length = 0;
  }

  /**
   * Stop-removal settle: accounts dropped (stranded) passenger weight in
   * the line schedule's left-behind counter — the existing persisted
   * counter for riders who did not travel — so the weight stays visible in
   * fleet views without inventing a new persisted field.
   */
  recordStrandedWeight(lineId: string, weight: number): void {
    this.recordLeftBehindWeight(lineId, weight);
  }

  /** Counts capacity overflow once, when a serviced vehicle closes its doors. */
  recordLeftBehindWeight(lineId: string, weight: number): void {
    if (!Number.isFinite(weight) || weight <= 0) return;
    this.ensure(lineId).leftBehindWeight += weight;
  }

  /**
   * Stop-removal settle: arrival-history keys are stop indices
   * (`lineId|direction|stopIndex`), so a deletion re-interprets every key
   * of an affected line. Drop them; bunching/holding comparisons restart
   * from the post-deletion stop list.
   */
  clearArrivalHistoryForLines(lineIds: readonly string[]): void {
    if (lineIds.length === 0) return;
    const affected = new Set(lineIds);
    for (const key of [...this.lastArrivals.keys()]) {
      const separator = key.indexOf("|");
      const lineId = separator >= 0 ? key.slice(0, separator) : key;
      if (affected.has(lineId)) this.lastArrivals.delete(key);
    }
  }

  costMultiplier(vehicleId: string): number {
    const run = this.runs.get(vehicleId);
    const unit = run ? this.units.get(run.unitId) : undefined;
    return !unit || unit.depotId === CONTRACT_DEPOT_ID
      ? TRANSIT_FLEET_RULES.contractCostMultiplier
      : 1;
  }

  stopHook(): TransitStopHook {
    return (vehicle, line, _stopId, tick) => {
      const schedule = this.ensure(line.id);
      const run = this.runs.get(vehicle.id);
      const key = `${line.id}|${vehicle.directionKey}|${vehicle.stopIndex}`;
      const previous = this.lastArrivals.get(key);
      this.lastArrivals.set(key, tick);
      const lateness =
        (run ? run.departedTick - run.slotTick : 0) + vehicle.delayTicks;
      schedule.arrivals++;
      schedule.arrivalLatenessTicks += Math.max(0, lateness);
      if (lateness <= TRANSIT_FLEET_RULES.onTimeToleranceTicks)
        schedule.onTimeArrivals++;
      if (previous === undefined) return 0;
      const half = line.headwayTicks / 2;
      const gap = tick - previous;
      if (gap >= half) return 0;
      schedule.bunchedArrivals++;
      if (lateness > TRANSIT_FLEET_RULES.onTimeToleranceTicks) return 0;
      const hold = Math.min(
        TRANSIT_FLEET_RULES.maxHoldTicks,
        Math.ceil(half - gap),
      );
      schedule.holdTicks += hold;
      return hold;
    };
  }

  /** Units return from completed or failed runs, wear down, and queue for a maintenance bay. */
  release(events: readonly TransitVehicleEvent[], tick: number): void {
    for (const event of events) {
      if (event.type !== "run_completed" && event.type !== "run_failed")
        continue;
      const run = this.runs.get(event.vehicleId);
      if (!run) continue;
      this.runs.delete(event.vehicleId);
      const unit = this.units.get(run.unitId);
      if (!unit) continue;
      unit.condition = Math.max(
        0,
        unit.condition -
          Math.max(0, tick - unit.serviceStartTick) *
            TRANSIT_FLEET_RULES.wearPerServiceTick,
      );
      unit.vehicleId = null;
      unit.state =
        unit.condition < TRANSIT_FLEET_RULES.maintenanceThreshold
          ? "awaiting_bay"
          : "ready";
    }
  }

  /**
   * Migration from pre-5R saves: the contract operator takes over every existing
   * fleet, and vehicles already on the road keep running as contract units.
   */
  adoptLegacyFleet(
    lines: readonly TransitLine[],
    fleetLimit: (lineId: string) => number,
    vehicles: readonly TransitVehicle[],
  ): void {
    const requested = lines.reduce(
      (sum, line) => sum + Math.max(0, fleetLimit(line.id)),
      0,
    );
    this.contractCapacity = Math.max(
      TRANSIT_FLEET_RULES.contractUnits,
      requested,
      vehicles.length,
    );
    for (const vehicle of vehicles) {
      if (this.runs.has(vehicle.id)) continue;
      if (this.nextUnitId >= Number.MAX_SAFE_INTEGER)
        throw new Error("transit unit ID space exhausted");
      const id = `transit-unit:${this.nextUnitId++}`;
      this.units.set(id, {
        id,
        depotId: CONTRACT_DEPOT_ID,
        lineId: vehicle.lineId,
        mode: vehicle.mode,
        condition: 100,
        state: "in_service",
        remainingTicks: 0,
        vehicleId: vehicle.id,
        serviceStartTick: vehicle.runStartedTick,
      });
      this.runs.set(
        vehicle.id,
        Object.freeze({
          vehicleId: vehicle.id,
          unitId: id,
          lineId: vehicle.lineId,
          slotTick: vehicle.runStartedTick,
          departedTick: vehicle.runStartedTick,
        }),
      );
    }
    this.revision++;
  }

  /** Point-in-time inventory for the authoritative departure ledger. Does not create a schedule. */
  peekDispatchInventory(lineId: string): Readonly<{
    ready: number;
    inService: number;
    maintenance: number;
    oldestPendingTick: number | null;
    pendingSlots: number;
  }> {
    let ready = 0;
    let inService = 0;
    let maintenance = 0;
    for (const unit of this.units.values()) {
      if (unit.lineId !== lineId) continue;
      if (
        unit.state === "ready" &&
        unit.condition >= TRANSIT_FLEET_RULES.minDispatchCondition
      )
        ready++;
      else if (unit.state === "in_service") inService++;
      else if (unit.state === "awaiting_bay" || unit.state === "maintenance")
        maintenance++;
    }
    const slots = this.schedules.get(lineId)?.pendingSlots;
    return {
      ready,
      inService,
      maintenance,
      oldestPendingTick: slots?.[0] ?? null,
      pendingSlots: slots?.length ?? 0,
    };
  }

  lineView(lineId: string): TransitLineFleetView {
    return this.viewForLine(lineId, this.ensure(lineId));
  }
  /** Read-only counterpart of lineView: a line with no schedule yet reports zeroed counters (and its real units) without creating a schedule row, so presentation can read between ticks without changing what a save holds. */
  peekLineView(lineId: string): TransitLineFleetView {
    return this.viewForLine(lineId, this.schedules.get(lineId));
  }
  /** Grouped read-only views for many lines: units are sorted and grouped once instead of once per line. */
  peekLineViews(
    lineIds: readonly string[],
  ): ReadonlyMap<string, TransitLineFleetView> {
    const unitsByLine = new Map<string, MutableUnit[]>();
    for (const unit of this.sortedUnits()) {
      const units = unitsByLine.get(unit.lineId) ?? [];
      units.push(unit);
      unitsByLine.set(unit.lineId, units);
    }
    return new Map(
      lineIds.map(
        (lineId) =>
          [
            lineId,
            this.viewForLine(
              lineId,
              this.schedules.get(lineId),
              unitsByLine.get(lineId) ?? [],
            ),
          ] as const,
      ),
    );
  }
  private viewForLine(
    lineId: string,
    schedule: MutableSchedule | undefined,
    units: readonly MutableUnit[] = this.sortedUnits().filter(
      (unit) => unit.lineId === lineId,
    ),
  ): TransitLineFleetView {
    const counters = schedule ?? DEFAULT_LINE_SCHEDULE;
    const departures =
      counters.scheduledRuns -
      counters.missedSlots -
      counters.pendingSlots.length;
    return Object.freeze({
      lineId,
      units: units.length,
      ready: units.filter((unit) => unit.state === "ready").length,
      inService: units.filter((unit) => unit.state === "in_service").length,
      inMaintenance: units.filter(
        (unit) => unit.state === "maintenance" || unit.state === "awaiting_bay",
      ).length,
      contractUnits: units.filter((unit) => unit.depotId === CONTRACT_DEPOT_ID)
        .length,
      shortfall: counters.unitShortfall,
      pendingSlots: counters.pendingSlots.length,
      scheduledRuns: counters.scheduledRuns,
      missedSlots: counters.missedSlots,
      lateDepartures: counters.lateDepartures,
      meanDepartureLateness:
        departures <= 0 ? 0 : counters.departureLatenessTicks / departures,
      onTimeShare:
        counters.arrivals <= 0
          ? 1
          : counters.onTimeArrivals / counters.arrivals,
      bunchedArrivals: counters.bunchedArrivals,
      holdTicks: counters.holdTicks,
      leftBehindWeight: counters.leftBehindWeight,
      meanCondition:
        units.length <= 0
          ? 100
          : units.reduce((sum, unit) => sum + unit.condition, 0) / units.length,
    });
  }

  depotView(depotId: string): TransitDepotView | undefined {
    const depot = this.depots.get(depotId);
    if (!depot) return undefined;
    const definition = TRANSIT_DEPOT_DEFINITIONS[depot.type];
    const units = this.sortedUnits().filter((unit) => unit.depotId === depotId);
    return Object.freeze({
      id: depot.id,
      type: depot.type,
      label: definition.label,
      x: depot.x,
      y: depot.y,
      units: units.length,
      storage: definition.storage,
      inMaintenance: units.filter((unit) => unit.state === "maintenance")
        .length,
      maintenanceBays: definition.maintenanceBays,
      awaitingBay: units.filter((unit) => unit.state === "awaiting_bay").length,
    });
  }

  snapshot(): TransitFleetSnapshot {
    return Object.freeze({
      contractCapacity: this.contractCapacity,
      nextDepotId: this.nextDepotId,
      nextUnitId: this.nextUnitId,
      depots: Object.freeze(this.listDepots()),
      units: Object.freeze(this.listUnits()),
      runs: Object.freeze(
        [...this.runs.values()].sort((a, b) =>
          a.vehicleId.localeCompare(b.vehicleId),
        ),
      ),
      schedules: Object.freeze(
        [...this.schedules.values()]
          .sort((a, b) => a.lineId.localeCompare(b.lineId))
          .map((schedule) =>
            Object.freeze({
              ...schedule,
              pendingSlots: Object.freeze([...schedule.pendingSlots]),
            }),
          ),
      ),
      lastArrivals: Object.freeze(
        [...this.lastArrivals.entries()]
          .sort((a, b) => a[0].localeCompare(b[0]))
          .map(([key, tick]) => Object.freeze({ key, tick })),
      ),
    });
  }

  restore(snapshot: TransitFleetSnapshot): void {
    if (!snapshot || typeof snapshot !== "object")
      throw new Error("transit fleet state must be an object");
    if (
      !integerNonNegative(snapshot.contractCapacity) ||
      !Number.isSafeInteger(snapshot.nextDepotId) ||
      snapshot.nextDepotId < 1 ||
      !Number.isSafeInteger(snapshot.nextUnitId) ||
      snapshot.nextUnitId < 1
    )
      throw new Error("invalid transit fleet counters");
    for (const field of [
      "depots",
      "units",
      "runs",
      "schedules",
      "lastArrivals",
    ] as const)
      if (!Array.isArray(snapshot[field]))
        throw new Error(`transit fleet ${field} must be an array`);
    const depots = new Map<string, TransitDepot>();
    const depotCells = new Set<string>();
    let maxDepotSuffix = 0;
    for (const depot of snapshot.depots) {
      if (
        typeof depot.id !== "string" ||
        depot.id.length === 0 ||
        !(depot.type in TRANSIT_DEPOT_DEFINITIONS) ||
        !Number.isInteger(depot.x) ||
        !Number.isInteger(depot.y) ||
        depots.has(depot.id)
      )
        throw new Error("invalid transit depot");
      const cell = `${depot.x},${depot.y}`;
      if (depotCells.has(cell))
        throw new Error(`duplicate transit depot cell: ${cell}`);
      depotCells.add(cell);
      maxDepotSuffix = Math.max(maxDepotSuffix, trailingIdNumber(depot.id));
      depots.set(
        depot.id,
        Object.freeze({
          id: depot.id,
          type: depot.type,
          x: depot.x,
          y: depot.y,
        }),
      );
    }
    const units = new Map<string, MutableUnit>();
    let maxUnitSuffix = 0;
    for (const unit of snapshot.units) {
      if (
        typeof unit.id !== "string" ||
        unit.id.length === 0 ||
        units.has(unit.id) ||
        typeof unit.lineId !== "string" ||
        unit.lineId.length === 0 ||
        typeof unit.depotId !== "string" ||
        !(unit.mode in TRANSIT_MODE_DEFINITIONS) ||
        !UNIT_STATES.has(unit.state)
      )
        throw new Error("invalid transit fleet unit");
      if (unit.depotId !== CONTRACT_DEPOT_ID && !depots.has(unit.depotId))
        throw new Error(
          `transit fleet unit references missing depot: ${unit.depotId}`,
        );
      if (
        !finiteNonNegative(unit.condition) ||
        unit.condition > 100 ||
        !integerNonNegative(unit.remainingTicks) ||
        !integerNonNegative(unit.serviceStartTick)
      )
        throw new Error("invalid transit fleet unit values");
      if (
        unit.state === "ready" &&
        unit.condition < TRANSIT_FLEET_RULES.minDispatchCondition
      )
        throw new Error(
          "ready transit fleet unit is below the dispatch condition",
        );
      // An absent vehicleId (JSON round trips drop undefined) reads as null
      // for a unit that is not in service; an in-service unit still needs its
      // live binding.
      const vehicleId = unit.vehicleId === undefined ? null : unit.vehicleId;
      if (
        unit.state === "in_service"
          ? typeof vehicleId !== "string" || vehicleId.length === 0
          : vehicleId !== null
      )
        throw new Error("transit fleet unit service binding is inconsistent");
      maxUnitSuffix = Math.max(maxUnitSuffix, trailingIdNumber(unit.id));
      units.set(unit.id, { ...unit, vehicleId });
    }
    const runs = new Map<string, TransitScheduledRun>();
    for (const run of snapshot.runs) {
      const unit = units.get(run.unitId);
      if (
        !unit ||
        unit.vehicleId !== run.vehicleId ||
        typeof run.lineId !== "string" ||
        run.lineId.length === 0 ||
        run.lineId !== unit.lineId ||
        runs.has(run.vehicleId) ||
        !integerNonNegative(run.slotTick) ||
        !integerNonNegative(run.departedTick) ||
        run.departedTick < run.slotTick
      )
        throw new Error("invalid transit scheduled run");
      runs.set(run.vehicleId, Object.freeze({ ...run }));
    }
    for (const unit of units.values())
      if (unit.vehicleId !== null && !runs.has(unit.vehicleId))
        throw new Error("transit fleet unit has no scheduled run");
    const schedules = new Map<string, MutableSchedule>();
    for (const schedule of snapshot.schedules) {
      // Counts and tick totals are integers; arrival lateness and
      // left-behind weight accumulate fractional traveler weights/delays.
      const integerCounters = [
        schedule.scheduledRuns,
        schedule.missedSlots,
        schedule.lateDepartures,
        schedule.departureLatenessTicks,
        schedule.unitShortTicks,
        schedule.arrivals,
        schedule.onTimeArrivals,
        schedule.bunchedArrivals,
        schedule.holdTicks,
        schedule.unitShortfall,
      ];
      const fractionalCounters = [
        schedule.arrivalLatenessTicks,
        schedule.leftBehindWeight,
      ];
      if (
        typeof schedule.lineId !== "string" ||
        schedule.lineId.length === 0 ||
        schedules.has(schedule.lineId) ||
        !integerCounters.every(integerNonNegative) ||
        !fractionalCounters.every(finiteNonNegative) ||
        schedule.onTimeArrivals > schedule.arrivals ||
        schedule.missedSlots > schedule.scheduledRuns ||
        schedule.bunchedArrivals > schedule.arrivals ||
        !Array.isArray(schedule.pendingSlots) ||
        !schedule.pendingSlots.every(integerNonNegative)
      )
        throw new Error("invalid transit line schedule");
      schedules.set(schedule.lineId, {
        ...schedule,
        pendingSlots: [...schedule.pendingSlots],
      });
    }
    const lastArrivals = new Map<string, number>();
    for (const entry of snapshot.lastArrivals) {
      if (
        typeof entry.key !== "string" ||
        !entry.key.includes("|") ||
        lastArrivals.has(entry.key) ||
        !integerNonNegative(entry.tick)
      )
        throw new Error("invalid transit arrival record");
      lastArrivals.set(entry.key, entry.tick);
    }
    if (
      snapshot.nextDepotId <= maxDepotSuffix ||
      snapshot.nextUnitId <= maxUnitSuffix
    )
      throw new Error("invalid transit fleet counters");
    this.depotRevisionValue++;
    this.depots.clear();
    for (const [id, depot] of depots) this.depots.set(id, depot);
    this.units.clear();
    for (const [id, unit] of units) this.units.set(id, unit);
    this.runs.clear();
    for (const [id, run] of runs) this.runs.set(id, run);
    this.schedules.clear();
    for (const [id, schedule] of schedules) this.schedules.set(id, schedule);
    this.lastArrivals.clear();
    for (const [key, tick] of lastArrivals) this.lastArrivals.set(key, tick);
    this.contractCapacity = snapshot.contractCapacity;
    this.nextDepotId = snapshot.nextDepotId;
    this.nextUnitId = snapshot.nextUnitId;
    this.revision++;
  }

  /** Every bound run must still name a live vehicle (checked after mobility state is restored). */
  assertBoundTo(vehicles: readonly TransitVehicle[]): void {
    const live = new Set(vehicles.map((vehicle) => vehicle.id));
    for (const run of this.runs.values())
      if (!live.has(run.vehicleId))
        throw new Error(
          `transit scheduled run references missing vehicle: ${run.vehicleId}`,
        );
    for (const vehicle of vehicles)
      if (!this.runs.has(vehicle.id))
        throw new Error(`transit vehicle has no fleet unit: ${vehicle.id}`);
  }

  private sortedUnits(): MutableUnit[] {
    return [...this.units.values()].sort((a, b) =>
      compareTransitIds(a.id, b.id),
    );
  }
  private unitsAt(depotId: string): number {
    let count = 0;
    for (const unit of this.units.values())
      if (unit.depotId === depotId) count++;
    return count;
  }
  private depotBays(depotId: string): number {
    if (depotId === CONTRACT_DEPOT_ID)
      return TRANSIT_FLEET_RULES.contractMaintenanceBays;
    const depot = this.depots.get(depotId);
    return depot ? TRANSIT_DEPOT_DEFINITIONS[depot.type].maintenanceBays : 0;
  }
  private depotWithRoom(mode: TransitMode): string | null {
    for (const depot of this.listDepots()) {
      const definition = TRANSIT_DEPOT_DEFINITIONS[depot.type];
      if (
        definition.modes.includes(mode) &&
        this.unitsAt(depot.id) < definition.storage
      )
        return depot.id;
    }
    return null;
  }
  /**
   * Retires the oldest idle parked unit of a disabled line (ready or
   * awaiting_bay, in compareTransitIds order) from a depot that can store
   * `line.mode`, freeing its storage slot for an enabled line's procurement.
   * Returns the freed depot id, or null when no disabled line has an idle
   * unit parked in such a depot. Contract units are never evicted: they hold
   * no city-depot slot to free.
   */
  private retireOldestDisabledIdleFor(
    line: TransitLine,
    live: ReadonlyMap<string, TransitLine>,
  ): string | null {
    for (const unit of this.sortedUnits()) {
      if (unit.lineId === line.id) continue;
      if (unit.state !== "ready" && unit.state !== "awaiting_bay") continue;
      if (unit.depotId === CONTRACT_DEPOT_ID) continue;
      const owner = live.get(unit.lineId);
      if (!owner || owner.enabled) continue;
      const depot = this.depots.get(unit.depotId);
      if (!depot) continue;
      if (!TRANSIT_DEPOT_DEFINITIONS[depot.type].modes.includes(line.mode))
        continue;
      this.units.delete(unit.id);
      return depot.id;
    }
    return null;
  }
  private ensure(lineId: string): MutableSchedule {
    let schedule = this.schedules.get(lineId);
    if (!schedule) {
      schedule = { lineId, ...DEFAULT_LINE_SCHEDULE, pendingSlots: [] };
      this.schedules.set(lineId, schedule);
    }
    return schedule;
  }
}

/** Snapshots assembled for the `transit-consistent` kernel invariant. */
export type TransitConsistencyInput = Readonly<{
  network: TransitNetworkSnapshot;
  fleet: TransitFleetSnapshot;
  operations: TransitOperationsStateSnapshot;
  vehicles: TransitVehicleStateSnapshot;
  passengers: PassengerQueueSnapshot;
  /**
   * In-memory fare baselines (`TransitOperationsSystem.fareBaselinesSnapshot`).
   * A line without a baseline is checked from a zero baseline at its current
   * fare, i.e. fareRevenue must equal boardings x fare outright.
   */
  fareBaselines?: readonly TransitFareBaseline[];
  /**
   * In-memory passenger baselines (`passengerBaselinesSnapshot`). When present
   * for a line, conservation is residual-relative: `boardings - completed -
   * onboard` may not drop below its baseline value, so a migrated ledger that
   * starts with riders onboard against zero boardings is accounted from that
   * baseline instead of failing outright. Without a baseline the absolute
   * check applies (completed + onboard must not exceed boarded).
   */
  passengerBaselines?: readonly TransitPassengerBaseline[];
}>;

/**
 * Pure snapshot validator behind the `transit-consistent` kernel invariant
 * (5R audit F5): every unit, run, queue cohort and vehicle references an
 * existing line and stop; units, runs and vehicles bind bijectively; depot
 * storage and maintenance-bay counts stay within their definitions (and the
 * contract operator within its capacity); schedule counters are consistent;
 * passenger weight is accounted per line (boarded weight covers completed
 * plus onboard weight — any surplus boarded weight alighted into a planned
 * transfer leg, the only other exit from a vehicle; relative to the line's
 * passenger baseline when one is supplied, so migrated ledgers that start
 * with riders onboard against zero boardings are accounted from there); the fare ledger is
 * never negative and matches boardings x fare since the line's fare baseline;
 * and the unit/depot/vehicle id counters stay ahead of every live id.
 * The 1e-6 relative tolerances follow the household validator precedent for
 * fractional traveler weights accumulated in different orders.
 */
export function validateTransitConsistency(
  input: TransitConsistencyInput,
): void {
  function fail(message: string): never {
    throw new Error(message);
  }
  const approxWithin = (actual: number, expected: number): boolean =>
    Math.abs(actual - expected) <=
    1e-6 * Math.max(1, Math.abs(actual), Math.abs(expected)) + 1e-9;

  const stopIds = new Set<string>();
  for (const stop of input.network.stops) {
    if (stopIds.has(stop.id)) fail(`duplicate transit stop: ${stop.id}`);
    stopIds.add(stop.id);
  }
  const lineById = new Map<string, TransitLine>();
  for (const line of input.network.lines) {
    if (lineById.has(line.id)) fail(`duplicate transit line: ${line.id}`);
    if (!(line.mode in TRANSIT_MODE_DEFINITIONS))
      fail(`transit line ${line.id} has unknown mode: ${line.mode}`);
    if (
      !Number.isFinite(line.fare) ||
      line.fare < 0 ||
      line.fare > TRANSIT_LIMITS.maxFare
    )
      fail(
        `transit line ${line.id} fare must be within 0..${TRANSIT_LIMITS.maxFare}`,
      );
    const seenStops = new Set<string>();
    for (const stopId of line.stopIds) {
      if (!stopIds.has(stopId))
        fail(`transit line ${line.id} references unknown stop: ${stopId}`);
      if (seenStops.has(stopId))
        fail(`transit line ${line.id} repeats stop: ${stopId}`);
      seenStops.add(stopId);
    }
    lineById.set(line.id, line);
  }

  const depotById = new Map<string, TransitDepot>();
  const depotCells = new Set<string>();
  let maxDepotSuffix = 0;
  for (const depot of input.fleet.depots) {
    if (depotById.has(depot.id)) fail(`duplicate transit depot: ${depot.id}`);
    if (!(depot.type in TRANSIT_DEPOT_DEFINITIONS))
      fail(`transit depot ${depot.id} has unknown type: ${depot.type}`);
    const cell = `${depot.x},${depot.y}`;
    if (depotCells.has(cell)) fail(`duplicate transit depot cell: ${cell}`);
    depotCells.add(cell);
    maxDepotSuffix = Math.max(maxDepotSuffix, trailingIdNumber(depot.id));
    depotById.set(depot.id, depot);
  }

  const unitById = new Map<string, TransitFleetUnit>();
  const claimedVehicles = new Map<string, string>();
  const unitCountByDepot = new Map<string, number>();
  const maintenanceCountByDepot = new Map<string, number>();
  let maxUnitSuffix = 0;
  for (const unit of input.fleet.units) {
    if (unitById.has(unit.id)) fail(`duplicate transit fleet unit: ${unit.id}`);
    const line = lineById.get(unit.lineId);
    if (!line)
      fail(
        `transit fleet unit ${unit.id} references unknown line: ${unit.lineId}`,
      );
    if (!(unit.mode in TRANSIT_MODE_DEFINITIONS))
      fail(`transit fleet unit ${unit.id} has unknown mode: ${unit.mode}`);
    if (unit.mode !== line.mode)
      fail(
        `transit fleet unit ${unit.id} mode ${unit.mode} does not match line ${line.id} mode ${line.mode}`,
      );
    if (unit.depotId !== CONTRACT_DEPOT_ID && !depotById.has(unit.depotId))
      fail(
        `transit fleet unit ${unit.id} references unknown depot: ${unit.depotId}`,
      );
    if (
      !Number.isFinite(unit.condition) ||
      unit.condition < 0 ||
      unit.condition > 100
    )
      fail(`transit fleet unit ${unit.id} condition must be within 0..100`);
    if (!UNIT_STATES.has(unit.state))
      fail(`transit fleet unit ${unit.id} has unknown state: ${unit.state}`);
    if (
      unit.state === "ready" &&
      unit.condition < TRANSIT_FLEET_RULES.minDispatchCondition
    )
      fail(
        `transit fleet unit ${unit.id} is ready below the dispatch condition ${TRANSIT_FLEET_RULES.minDispatchCondition}`,
      );
    if ((unit.state === "in_service") !== (unit.vehicleId !== null))
      fail(`transit fleet unit ${unit.id} service binding is inconsistent`);
    if (unit.vehicleId !== null) {
      if (claimedVehicles.has(unit.vehicleId))
        fail(
          `transit vehicle ${unit.vehicleId} is claimed by multiple fleet units`,
        );
      claimedVehicles.set(unit.vehicleId, unit.id);
    }
    unitCountByDepot.set(
      unit.depotId,
      (unitCountByDepot.get(unit.depotId) ?? 0) + 1,
    );
    if (unit.state === "maintenance")
      maintenanceCountByDepot.set(
        unit.depotId,
        (maintenanceCountByDepot.get(unit.depotId) ?? 0) + 1,
      );
    maxUnitSuffix = Math.max(maxUnitSuffix, trailingIdNumber(unit.id));
    unitById.set(unit.id, unit);
  }
  for (const depot of input.fleet.depots) {
    const definition = TRANSIT_DEPOT_DEFINITIONS[depot.type];
    const stored = unitCountByDepot.get(depot.id) ?? 0;
    if (stored > definition.storage)
      fail(
        `transit depot ${depot.id} stores ${stored} units exceeding storage ${definition.storage}`,
      );
    const inBays = maintenanceCountByDepot.get(depot.id) ?? 0;
    if (inBays > definition.maintenanceBays)
      fail(
        `transit depot ${depot.id} has ${inBays} units in maintenance bays exceeding ${definition.maintenanceBays}`,
      );
  }
  const contractUnits = unitCountByDepot.get(CONTRACT_DEPOT_ID) ?? 0;
  if (contractUnits > input.fleet.contractCapacity)
    fail(
      `contract depot stores ${contractUnits} units exceeding contract capacity ${input.fleet.contractCapacity}`,
    );
  const contractInBays = maintenanceCountByDepot.get(CONTRACT_DEPOT_ID) ?? 0;
  if (contractInBays > TRANSIT_FLEET_RULES.contractMaintenanceBays)
    fail(
      `contract depot has ${contractInBays} units in maintenance bays exceeding ${TRANSIT_FLEET_RULES.contractMaintenanceBays}`,
    );

  const cohortIds = new Set<string>();
  const checkCohort = (cohort: TransitPassengerCohort, where: string): void => {
    if (cohortIds.has(cohort.id))
      fail(`duplicate passenger cohort: ${cohort.id}`);
    cohortIds.add(cohort.id);
    if (!lineById.has(cohort.lineId))
      fail(
        `${where} cohort ${cohort.id} references unknown line: ${cohort.lineId}`,
      );
    if (!stopIds.has(cohort.boardingStopId))
      fail(
        `${where} cohort ${cohort.id} references unknown stop: ${cohort.boardingStopId}`,
      );
    if (!stopIds.has(cohort.alightingStopId))
      fail(
        `${where} cohort ${cohort.id} references unknown stop: ${cohort.alightingStopId}`,
      );
    if (!Number.isFinite(cohort.travelerWeight) || cohort.travelerWeight <= 0)
      fail(`${where} cohort ${cohort.id} traveler weight must be positive`);
    for (const leg of cohort.transferLegs) {
      if (!lineById.has(leg.lineId))
        fail(
          `${where} cohort ${cohort.id} transfer leg references unknown line: ${leg.lineId}`,
        );
      if (!stopIds.has(leg.boardingStopId))
        fail(
          `${where} cohort ${cohort.id} transfer leg references unknown stop: ${leg.boardingStopId}`,
        );
      if (!stopIds.has(leg.alightingStopId))
        fail(
          `${where} cohort ${cohort.id} transfer leg references unknown stop: ${leg.alightingStopId}`,
        );
    }
  };

  const vehicleById = new Map<string, TransitVehicle>();
  let maxVehicleSuffix = 0;
  for (const vehicle of input.vehicles.vehicles) {
    if (vehicleById.has(vehicle.id))
      fail(`duplicate transit vehicle: ${vehicle.id}`);
    const line = lineById.get(vehicle.lineId);
    if (!line)
      fail(
        `transit vehicle ${vehicle.id} references unknown line: ${vehicle.lineId}`,
      );
    if (!(vehicle.mode in TRANSIT_MODE_DEFINITIONS))
      fail(`transit vehicle ${vehicle.id} has unknown mode: ${vehicle.mode}`);
    if (vehicle.mode !== line.mode)
      fail(
        `transit vehicle ${vehicle.id} mode ${vehicle.mode} does not match line ${line.id} mode ${line.mode}`,
      );
    if (
      !Number.isInteger(vehicle.stopIndex) ||
      vehicle.stopIndex < 0 ||
      vehicle.stopIndex >= line.stopIds.length
    )
      fail(
        `transit vehicle ${vehicle.id} stop index ${vehicle.stopIndex} is outside line ${line.id} stops`,
      );
    for (const cohort of vehicle.onboard) {
      if (cohort.lineId !== vehicle.lineId)
        fail(
          `onboard cohort ${cohort.id} does not belong to transit vehicle ${vehicle.id}`,
        );
      checkCohort(cohort, "onboard");
    }
    maxVehicleSuffix = Math.max(maxVehicleSuffix, trailingIdNumber(vehicle.id));
    vehicleById.set(vehicle.id, vehicle);
  }

  const runByVehicle = new Map<string, TransitScheduledRun>();
  for (const run of input.fleet.runs) {
    if (runByVehicle.has(run.vehicleId))
      fail(`duplicate transit scheduled run for vehicle: ${run.vehicleId}`);
    const unit = unitById.get(run.unitId);
    if (!unit)
      fail(
        `transit scheduled run for vehicle ${run.vehicleId} references unknown unit: ${run.unitId}`,
      );
    if (!lineById.has(run.lineId))
      fail(
        `transit scheduled run for vehicle ${run.vehicleId} references unknown line: ${run.lineId}`,
      );
    if (run.lineId !== unit.lineId)
      fail(
        `transit scheduled run for vehicle ${run.vehicleId} line ${run.lineId} does not match its transit fleet unit ${unit.id}`,
      );
    if (unit.vehicleId !== run.vehicleId)
      fail(
        `transit scheduled run for vehicle ${run.vehicleId} is not bound to transit fleet unit ${unit.id}`,
      );
    if (!vehicleById.has(run.vehicleId))
      fail(
        `transit scheduled run references unknown vehicle: ${run.vehicleId}`,
      );
    if (
      !integerNonNegative(run.slotTick) ||
      !integerNonNegative(run.departedTick) ||
      run.departedTick < run.slotTick
    )
      fail(
        `transit scheduled run for vehicle ${run.vehicleId} has invalid slot ticks`,
      );
    runByVehicle.set(run.vehicleId, run);
  }
  for (const unit of input.fleet.units)
    if (unit.vehicleId !== null && !runByVehicle.has(unit.vehicleId))
      fail(`transit fleet unit ${unit.id} in service has no scheduled run`);
  for (const vehicle of input.vehicles.vehicles)
    if (!runByVehicle.has(vehicle.id))
      fail(`transit vehicle ${vehicle.id} has no fleet unit`);

  const scheduleLines = new Set<string>();
  for (const schedule of input.fleet.schedules) {
    if (!lineById.has(schedule.lineId))
      fail(`transit schedule references unknown line: ${schedule.lineId}`);
    if (scheduleLines.has(schedule.lineId))
      fail(`duplicate transit schedule for line: ${schedule.lineId}`);
    scheduleLines.add(schedule.lineId);
    const integerCounters = [
      schedule.scheduledRuns,
      schedule.missedSlots,
      schedule.lateDepartures,
      schedule.departureLatenessTicks,
      schedule.unitShortTicks,
      schedule.arrivals,
      schedule.onTimeArrivals,
      schedule.bunchedArrivals,
      schedule.holdTicks,
      schedule.unitShortfall,
    ];
    if (
      !integerCounters.every(integerNonNegative) ||
      !finiteNonNegative(schedule.arrivalLatenessTicks) ||
      !finiteNonNegative(schedule.leftBehindWeight) ||
      !Array.isArray(schedule.pendingSlots) ||
      !schedule.pendingSlots.every(integerNonNegative)
    )
      fail(`invalid transit schedule counters for line: ${schedule.lineId}`);
    if (schedule.onTimeArrivals > schedule.arrivals)
      fail(
        `transit schedule for line ${schedule.lineId} has on-time arrivals exceeding arrivals`,
      );
    if (schedule.missedSlots > schedule.scheduledRuns)
      fail(
        `transit schedule for line ${schedule.lineId} has missed slots exceeding scheduled runs`,
      );
    if (schedule.bunchedArrivals > schedule.arrivals)
      fail(
        `transit schedule for line ${schedule.lineId} has bunched arrivals exceeding arrivals`,
      );
  }

  const arrivalKeys = new Set<string>();
  for (const entry of input.fleet.lastArrivals) {
    if (arrivalKeys.has(entry.key))
      fail(`duplicate transit arrival record: ${entry.key}`);
    arrivalKeys.add(entry.key);
    const separator = entry.key.indexOf("|");
    const lineId = separator >= 0 ? entry.key.slice(0, separator) : entry.key;
    if (separator < 0 || !lineById.has(lineId))
      fail(`transit arrival record references unknown line: ${entry.key}`);
    if (!integerNonNegative(entry.tick))
      fail(`transit arrival record for line ${lineId} has an invalid tick`);
  }

  for (const queue of input.passengers.queues) {
    if (!stopIds.has(queue.stopId))
      fail(`transit passenger queue references unknown stop: ${queue.stopId}`);
    if (!lineById.has(queue.lineId))
      fail(`transit passenger queue references unknown line: ${queue.lineId}`);
    for (const cohort of queue.cohorts) {
      if (
        cohort.lineId !== queue.lineId ||
        cohort.directionKey !== queue.directionKey ||
        cohort.boardingStopId !== queue.stopId
      )
        fail(`passenger cohort ${cohort.id} does not belong to its queue`);
      checkCohort(cohort, "queued");
    }
  }

  const baselineByLine = new Map<string, TransitFareBaseline>();
  for (const baseline of input.fareBaselines ?? []) {
    if (baselineByLine.has(baseline.lineId))
      fail(`duplicate transit fare baseline for line: ${baseline.lineId}`);
    if (
      !Number.isFinite(baseline.fare) ||
      baseline.fare < 0 ||
      !finiteNonNegative(baseline.boardings) ||
      !finiteNonNegative(baseline.fareRevenue)
    )
      fail(`invalid transit fare baseline for line: ${baseline.lineId}`);
    baselineByLine.set(baseline.lineId, baseline);
  }
  const passengerBaselineByLine = new Map<string, TransitPassengerBaseline>();
  for (const baseline of input.passengerBaselines ?? []) {
    if (passengerBaselineByLine.has(baseline.lineId))
      fail(`duplicate transit passenger baseline for line: ${baseline.lineId}`);
    if (
      !finiteNonNegative(baseline.boardings) ||
      !finiteNonNegative(baseline.completedPassengerWeight) ||
      !finiteNonNegative(baseline.onboardWeight)
    )
      fail(`invalid transit passenger baseline for line: ${baseline.lineId}`);
    passengerBaselineByLine.set(baseline.lineId, baseline);
  }
  const onboardByLine = new Map<string, number>();
  for (const vehicle of input.vehicles.vehicles)
    onboardByLine.set(
      vehicle.lineId,
      (onboardByLine.get(vehicle.lineId) ?? 0) +
        vehicle.onboard.reduce((sum, cohort) => sum + cohort.travelerWeight, 0),
    );
  const operationsLines = new Set<string>();
  for (const line of input.operations.lines) {
    if (operationsLines.has(line.lineId))
      fail(`duplicate transit operations state for line: ${line.lineId}`);
    operationsLines.add(line.lineId);
    const networkLine = lineById.get(line.lineId);
    if (!networkLine)
      fail(`transit operations state references unknown line: ${line.lineId}`);
    const integerCounters = [
      line.fleetLimit,
      line.nextDispatchTick,
      line.dispatchedRuns,
      line.missedRuns,
      line.failedRuns,
      line.vehicleTicks,
    ];
    if (!integerCounters.every(integerNonNegative))
      fail(`invalid transit operations counters for line: ${line.lineId}`);
    if (!finiteNonNegative(line.fareRevenue))
      fail(
        `transit line ${line.lineId} fare ledger must be finite and never negative`,
      );
    const amounts = [
      line.boardings,
      line.completedPassengerWeight,
      line.delayTicks,
      line.operatingCost,
    ];
    if (!amounts.every(finiteNonNegative))
      fail(`invalid transit operations amounts for line: ${line.lineId}`);
    const baseline =
      baselineByLine.get(line.lineId) ??
      ({
        lineId: line.lineId,
        fare: networkLine.fare,
        boardings: 0,
        fareRevenue: 0,
      } as const);
    const expectedFareRevenue =
      baseline.fareRevenue +
      (line.boardings - baseline.boardings) * baseline.fare;
    if (!approxWithin(line.fareRevenue, expectedFareRevenue))
      fail(
        `transit line ${line.lineId} fare ledger ${line.fareRevenue} does not match boardings x fare ${expectedFareRevenue}`,
      );
    const onboard = onboardByLine.get(line.lineId) ?? 0;
    const passengerBaseline = passengerBaselineByLine.get(line.lineId);
    if (passengerBaseline) {
      // Residual-relative: genuine accounting never lowers the residual
      // (boarding, completion and failure refunds all preserve it; a transfer
      // alighting raises it), while a migrated ledger may start negative.
      const residual = line.boardings - line.completedPassengerWeight - onboard;
      const baselineResidual =
        passengerBaseline.boardings -
        passengerBaseline.completedPassengerWeight -
        passengerBaseline.onboardWeight;
      if (
        !approxWithin(residual, baselineResidual) &&
        residual < baselineResidual
      )
        fail(
          `transit line ${line.lineId} completed ${line.completedPassengerWeight} plus onboard ${onboard} exceeds boarded ${line.boardings} since its ledger baseline (residual ${residual} below baseline ${baselineResidual})`,
        );
    } else if (
      !approxWithin(line.boardings, line.completedPassengerWeight + onboard) &&
      line.completedPassengerWeight + onboard > line.boardings
    )
      fail(
        `transit line ${line.lineId} completed ${line.completedPassengerWeight} plus onboard ${onboard} exceeds boarded ${line.boardings}`,
      );
  }

  if (
    !Number.isInteger(input.fleet.nextUnitId) ||
    input.fleet.nextUnitId < 1 ||
    input.fleet.nextUnitId <= maxUnitSuffix
  )
    fail(
      `transit fleet nextUnitId ${input.fleet.nextUnitId} would reuse a live unit id`,
    );
  if (
    !Number.isInteger(input.fleet.nextDepotId) ||
    input.fleet.nextDepotId < 1 ||
    input.fleet.nextDepotId <= maxDepotSuffix
  )
    fail(
      `transit fleet nextDepotId ${input.fleet.nextDepotId} would reuse a live depot id`,
    );
  if (
    !Number.isInteger(input.vehicles.nextVehicleId) ||
    input.vehicles.nextVehicleId < 1 ||
    input.vehicles.nextVehicleId <= maxVehicleSuffix
  )
    fail(
      `transit vehicle nextVehicleId ${input.vehicles.nextVehicleId} would reuse a live vehicle id`,
    );
}
