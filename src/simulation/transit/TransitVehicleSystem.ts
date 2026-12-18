import { STOP_BOARDINGS_PER_TICK, TRANSIT_MODE_DEFINITIONS, type TransitMode } from '../../data/transit.ts';
import type { TransportationEdge, TransportationGraph } from '../traffic/TransportationGraph.ts';
import type { PathfindingSystem, RouteResult } from '../traffic/PathfindingSystem.ts';
import { compareTransitIds, retargetStopReference, retargetTransferLegs, stopListTransitionFor, survivorInDirection, type PassengerQueueSystem, type TransitPassengerCohort, type TransitStopListChangeContext, type TransitTransferLeg } from './PassengerQueueSystem.ts';
import type { TransitLine, TransitNetworkSystem } from './TransitNetworkSystem.ts';

export type TransitDirectionKey = 'forward' | 'reverse';
export type TransitVehicleState = 'dwell' | 'moving' | 'out_of_service';
export type TransitVehicle = Readonly<{
  id: string; lineId: string; mode: TransitMode; directionKey: TransitDirectionKey; stopIndex: number; state: TransitVehicleState;
  capacity: number; onboard: readonly TransitPassengerCohort[]; dwellRemainingTicks: number; stopServiced: boolean;
  roadEdgeIds: readonly string[]; currentRoadEdgeIndex: number; edgeProgressTicks: number; dedicatedRemainingTicks: number;
  delayTicks: number; inServiceTicks: number; runStartedTick: number; hasDepartedOrigin: boolean;
}>;
type MutableVehicle = {
  id: string; lineId: string; mode: TransitMode; directionKey: TransitDirectionKey; stopIndex: number;
  state: TransitVehicleState; capacity: number; onboard: TransitPassengerCohort[]; dwellRemainingTicks: number;
  stopServiced: boolean; roadEdgeIds: string[]; currentRoadEdgeIndex: number; edgeProgressTicks: number;
  dedicatedRemainingTicks: number; delayTicks: number; inServiceTicks: number; runStartedTick: number; hasDepartedOrigin: boolean;
};
export type TransitVehicleStateSnapshot = Readonly<{ nextVehicleId: number; vehicles: readonly TransitVehicle[] }>;
export type TransitVehicleEvent = Readonly<{
  type: 'boarded' | 'passenger_completed' | 'run_completed' | 'run_failed' | 'fare_refunded' | 'passenger_left_behind';
  vehicleId: string; lineId: string; weight?: number; fareRevenue?: number; delayTicks?: number;
  /** On run_failed/fare_refunded: boarding fare (and the boarded weight it was charged on) to refund in the statistics; the mobility fiscal cursor nets an already-credited refund against future fares, so the trip is never credited twice. fare_refunded carries only the refund (a cohort dropped by the stop-list settle whose run otherwise continues) and never counts as a failed run. */
  fareRefund?: number; boardingsRefund?: number;
}>;
/** Weight the stop-removal settle dropped from one line's onboard cohorts (no stop remains to alight or requeue at). */
export type TransitStopRemovalStranded = Readonly<{ lineId: string; weight: number }>;

/** Fleet-policy hook: called once at stop arrival; returns extra holding ticks. */
export type TransitStopHook = (
  arrival: Readonly<Pick<TransitVehicle, 'id' | 'directionKey' | 'stopIndex' | 'delayTicks'>>,
  line: TransitLine,
  stopId: string,
  tick: number,
) => number;
const CARDINAL = [[0,-1],[1,0],[0,1],[-1,0]] as const;
const SURFACE_LOAD: Readonly<Record<Exclude<TransitMode,'metro'>, number>> = Object.freeze({ bus: 2, brt: 3, tram: 4 });

/** Shared by surface vehicle motion, route search and passenger ETA. */
export function surfaceTravelTicks(
  mode: Exclude<TransitMode, 'metro'>,
  edge: TransportationEdge,
  roadTravelTime: (edge: TransportationEdge) => number,
): number {
  const raw = Math.max(edge.freeFlowTicks, roadTravelTime(edge));
  return mode === 'brt' ? edge.freeFlowTicks + (raw - edge.freeFlowTicks) * 0.35 : raw;
}

export class TransitVehicleSystem {
  private readonly vehicles = new Map<string, MutableVehicle>();
  private nextVehicleId = 1;

  dispatchRun(line: TransitLine, tick: number): string | null {
    if (!line.enabled || line.stopIds.length < 2) return null;
    if (this.nextVehicleId >= Number.MAX_SAFE_INTEGER) return null;
    const definition = TRANSIT_MODE_DEFINITIONS[line.mode];
    const id = `transit-vehicle:${this.nextVehicleId++}`;
    this.vehicles.set(id, { id, lineId: line.id, mode: line.mode, directionKey: 'forward', stopIndex: 0, state: 'dwell', capacity: definition.vehicleCapacity, onboard: [], dwellRemainingTicks: 0, stopServiced: false, roadEdgeIds: [], currentRoadEdgeIndex: 0, edgeProgressTicks: 0, dedicatedRemainingTicks: 0, delayTicks: 0, inServiceTicks: 0, runStartedTick: tick, hasDepartedOrigin: false });
    return id;
  }

  activeCount(lineId?: string): number { return [...this.vehicles.values()].filter((v) => v.state !== 'out_of_service' && (lineId === undefined || v.lineId === lineId)).length; }
  listVehicles(): TransitVehicle[] { return [...this.vehicles.values()].map((v) => this.copy(v)).sort((a,b)=>a.id.localeCompare(b.id)); }
  getVehicle(id: string): TransitVehicle | undefined { const v = this.vehicles.get(id); return v ? this.copy(v) : undefined; }
  snapshotState(): TransitVehicleStateSnapshot { return Object.freeze({ nextVehicleId: this.nextVehicleId, vehicles: Object.freeze(this.listVehicles()) }); }
  restoreState(state: TransitVehicleStateSnapshot): void {
    // Validate-then-commit: a forged snapshot throws before any live vehicle is touched.
    if (!state || typeof state !== 'object' || !Array.isArray(state.vehicles)) throw new Error('invalid transit vehicle state');
    if (!Number.isSafeInteger(state.nextVehicleId) || state.nextVehicleId < 1) throw new Error('invalid transit vehicle id state');
    const nonEmpty = (value: unknown): value is string => typeof value === 'string' && value.length > 0;
    const finiteNonNegative = (value: unknown): value is number => typeof value === 'number' && Number.isFinite(value) && value >= 0;
    const vehicles = new Map<string, MutableVehicle>();
    const cohortIds = new Set<string>();
    let maxVehicleSuffix = 0;
    for (const vehicle of state.vehicles) {
      if (!vehicle || typeof vehicle !== 'object' || !nonEmpty(vehicle.id) || vehicles.has(vehicle.id)
        || !nonEmpty(vehicle.lineId) || !(vehicle.mode in TRANSIT_MODE_DEFINITIONS)
        || (vehicle.directionKey !== 'forward' && vehicle.directionKey !== 'reverse')
        || (vehicle.state !== 'dwell' && vehicle.state !== 'moving' && vehicle.state !== 'out_of_service')
        || typeof vehicle.stopServiced !== 'boolean'
        || !Number.isInteger(vehicle.capacity) || vehicle.capacity <= 0
        || !Number.isInteger(vehicle.stopIndex) || vehicle.stopIndex < 0
        || !finiteNonNegative(vehicle.dwellRemainingTicks) || !finiteNonNegative(vehicle.dedicatedRemainingTicks)
        || !finiteNonNegative(vehicle.delayTicks) || !Number.isInteger(vehicle.edgeProgressTicks) || vehicle.edgeProgressTicks < 0
        || !Number.isInteger(vehicle.currentRoadEdgeIndex) || vehicle.currentRoadEdgeIndex < 0
        || !Number.isInteger(vehicle.inServiceTicks) || vehicle.inServiceTicks < 0
        || !Number.isInteger(vehicle.runStartedTick) || vehicle.runStartedTick < 0
        || !Array.isArray(vehicle.roadEdgeIds) || vehicle.roadEdgeIds.some((edgeId: string) => !nonEmpty(edgeId))
        || vehicle.currentRoadEdgeIndex > vehicle.roadEdgeIds.length
        || !Array.isArray(vehicle.onboard)) throw new Error('invalid transit vehicle state');
      for (const cohort of vehicle.onboard) {
        if (!cohort || typeof cohort !== 'object' || !nonEmpty(cohort.id) || !nonEmpty(cohort.personTripId)
          || !nonEmpty(cohort.alightingStopId) || !nonEmpty(cohort.destinationRoadNodeId)
          || !Number.isFinite(cohort.travelerWeight) || cohort.travelerWeight <= 0
          || !Number.isInteger(cohort.enqueuedTick) || cohort.enqueuedTick < 0
          || (cohort.paidFare !== undefined && (!Number.isFinite(cohort.paidFare) || cohort.paidFare < 0))
          || !Array.isArray(cohort.transferLegs)
          || cohort.transferLegs.some((leg: TransitTransferLeg) => !leg || typeof leg !== 'object' || !nonEmpty(leg.lineId) || !nonEmpty(leg.directionKey) || !nonEmpty(leg.boardingStopId) || !nonEmpty(leg.alightingStopId))) throw new Error('invalid transit vehicle onboard cohort');
        if (cohort.lineId !== vehicle.lineId) throw new Error(`onboard cohort ${cohort.id} does not belong to vehicle ${vehicle.id}`);
        if (cohortIds.has(cohort.id)) throw new Error(`duplicate transit passenger cohort: ${cohort.id}`);
        cohortIds.add(cohort.id);
      }
      const suffix = /(\d+)$/.exec(vehicle.id);
      if (suffix) maxVehicleSuffix = Math.max(maxVehicleSuffix, Number(suffix[1]));
      const restored: MutableVehicle = { ...vehicle, onboard: vehicle.onboard.map((cohort: TransitPassengerCohort) => ({ ...cohort, transferLegs: cohort.transferLegs.map((leg: TransitTransferLeg) => ({ ...leg })) })), roadEdgeIds: [...vehicle.roadEdgeIds] };
      vehicles.set(restored.id, restored);
    }
    if (state.nextVehicleId <= maxVehicleSuffix) throw new Error('transit vehicle id counter would reuse a live vehicle id');
    this.vehicles.clear();
    for (const [id, vehicle] of vehicles) this.vehicles.set(id, vehicle);
    this.nextVehicleId = state.nextVehicleId;
  }
  /** Rollback only: assigns a snapshot captured from this system directly, without re-validation (see PassengerQueueSystem.restoreCaptured). */
  restoreCaptured(state: TransitVehicleStateSnapshot): void {
    this.vehicles.clear();
    for (const vehicle of state.vehicles) {
      const restored: MutableVehicle = { ...vehicle, onboard: vehicle.onboard.map((cohort: TransitPassengerCohort) => ({ ...cohort, transferLegs: cohort.transferLegs.map((leg: TransitTransferLeg) => ({ ...leg })) })), roadEdgeIds: [...vehicle.roadEdgeIds] };
      this.vehicles.set(restored.id, restored);
    }
    this.nextVehicleId = state.nextVehicleId;
  }
  edgeLoads(): Record<string, number> {
    const result: Record<string, number> = {};
    for (const v of this.vehicles.values()) {
      if (v.state !== 'moving' || v.mode === 'metro') continue;
      const edgeId = v.roadEdgeIds[v.currentRoadEdgeIndex]; if (!edgeId) continue;
      result[edgeId] = (result[edgeId] ?? 0) + SURFACE_LOAD[v.mode];
    }
    return result;
  }

  /**
   * Road-change route repair, run synchronously when a road is demolished
   * through the core API instead of waiting for the next tick's step: a save
   * taken between ticks validates every road edge a vehicle names, so a run
   * must not keep naming a demolished edge until the next operations step.
   * Repairs run in sorted vehicle order. A moving run whose remaining road
   * edges name a demolished edge fails exactly as step() would fail it at
   * this tick — same passenger recovery and `run_failed` event. A run
   * naming only already-traversed edges keeps its trip with the traversed
   * prefix pruned. Dwell and metro runs name no road edges and are
   * untouched. Callers must apply the returned events as step()'s are
   * applied (operations counters, fleet release).
   */
  repairRoutesAfterRoadChange(graph: TransportationGraph, network: TransitNetworkSystem, queues: PassengerQueueSystem, tick: number): TransitVehicleEvent[] {
    const events: TransitVehicleEvent[] = [];
    for (const v of [...this.vehicles.values()].sort((a, b) => a.id.localeCompare(b.id))) {
      if (!v.roadEdgeIds.some((id) => !graph.getEdge(id))) continue;
      const remainingMissing = v.currentRoadEdgeIndex >= v.roadEdgeIds.length || v.roadEdgeIds.slice(v.currentRoadEdgeIndex).some((id) => !graph.getEdge(id));
      if (remainingMissing) { this.fail(v, network.getLine(v.lineId), queues, tick, events); continue; }
      v.roadEdgeIds = v.roadEdgeIds.slice(v.currentRoadEdgeIndex); v.currentRoadEdgeIndex = 0;
    }
    return events;
  }

  /**
   * Stop-list-change settle for vehicles, run synchronously in the change
   * call (vehicles are repaired in sorted id order; the caller applies the
   * returned events exactly as step()'s are applied — operations counters
   * and fleet release — and accounts the returned stranded weight):
   *
   * - Onboard cohorts are re-targeted first, by stop id: an alighting stop
   *   the change dropped from the line becomes the next remaining stop in
   *   the vehicle's direction of travel (the following stop, or the new
   *   terminus behind when it was the terminus ahead); a dropped boarding
   *   stop becomes the stop that took its place in the new list (the new
   *   terminus when it was last); transfer legs re-target per leg (see
   *   retargetTransferLegs). A cohort whose line has no remaining stop to
   *   re-target to is dropped, reported stranded, and refunded its paid
   *   fare (`fare_refunded` event) so boardings and fare revenue never
   *   keep a trip that did not travel.
   * - A vehicle dwelling at a stop the line no longer serves, and every
   *   vehicle on a line the change drops below two stops, fails through
   *   the existing requeue/refund path — except every cohort whose
   *   alighting stop is the recovery stop the failure requeues at: those
   *   alight there (completing, or transferring on) instead of requeueing
   *   onto a degenerate same-stop leg. When the line has no stops left
   *   there is nowhere to requeue: the run fails with its onboard cohorts
   *   dropped (reported stranded) and their paid fares refunded.
   * - Every other vehicle keeps its run with stopIndex re-based by stop
   *   id onto the new list, so it still dwells at the same physical stop.
   *   A moving vehicle keeps travelling only when its origin and
   *   destination stops remain adjacent in the same direction in the new
   *   list; otherwise (destination dropped, origin dropped, or a reorder
   *   broke adjacency) it settles dwelling (unserviced) at its destination
   *   stop by id — or at the following surviving stop when the destination
   *   itself was dropped — with its segment edges and running ticks
   *   cleared. Destination is tested before origin shifts, so a reverse
   *   destination (index-1) can never be mistaken for a stop behind the
   *   vehicle.
   */
  settleAfterStopListChange(context: TransitStopListChangeContext, network: TransitNetworkSystem, queues: PassengerQueueSystem, tick: number): { events: TransitVehicleEvent[]; stranded: TransitStopRemovalStranded[] } {
    const events: TransitVehicleEvent[] = [];
    const strandedWeights = new Map<string, number>();
    const addStranded = (lineId: string, weight: number): void => { strandedWeights.set(lineId, (strandedWeights.get(lineId) ?? 0) + weight); };
    const getStopCoord = (id: string) => network.getStop(id);
    for (const v of [...this.vehicles.values()].sort((a, b) => compareTransitIds(a.id, b.id))) {
      const line = network.getLine(v.lineId);
      const transition = stopListTransitionFor(context, v.lineId);
      const dropCohort = (cohort: TransitPassengerCohort): void => {
        addStranded(cohort.lineId, cohort.travelerWeight);
        if (cohort.paidFare !== undefined) events.push({ type: 'fare_refunded', vehicleId: v.id, lineId: cohort.lineId, weight: cohort.travelerWeight, fareRefund: cohort.paidFare, boardingsRefund: cohort.travelerWeight });
      };
      const kept: TransitPassengerCohort[] = [];
      for (const cohort of v.onboard) {
        const alightingStopId = retargetStopReference(context, cohort.lineId, network.getLine(cohort.lineId), getStopCoord, cohort.alightingStopId, v.directionKey, 'next');
        if (!alightingStopId) { dropCohort(cohort); continue; }
        const boardingStopId = retargetStopReference(context, cohort.lineId, network.getLine(cohort.lineId), getStopCoord, cohort.boardingStopId, cohort.directionKey, 'clamp');
        if (!boardingStopId) { dropCohort(cohort); continue; }
        kept.push({ ...cohort, boardingStopId, alightingStopId, transferLegs: retargetTransferLegs(context, network, cohort.transferLegs, alightingStopId !== cohort.alightingStopId ? alightingStopId : undefined) });
      }
      v.onboard = kept;
      if (!transition) continue;
      const after = transition.stopIdsAfter;
      const before = transition.stopIdsBefore;
      if (after.length < 2) {
        this.failAfterRemoval(v, line, queues, tick, events, addStranded);
        continue;
      }
      const settleDwellingAt = (newIndex: number): void => {
        v.state = 'dwell'; v.stopServiced = false; v.dwellRemainingTicks = 0;
        v.roadEdgeIds = []; v.currentRoadEdgeIndex = 0; v.edgeProgressTicks = 0; v.dedicatedRemainingTicks = 0;
        v.stopIndex = newIndex;
      };
      const currentStopId = before[v.stopIndex];
      if (v.state === 'moving') {
        const direction = v.directionKey === 'forward' ? 1 : -1;
        const destinationStopId = before[v.stopIndex + direction];
        if (!currentStopId || !destinationStopId) {
          // Index outside the pre-change list (forged state): settle
          // dwelling at the clamped position rather than travelling on.
          settleDwellingAt(Math.max(0, Math.min(v.stopIndex, after.length - 1)));
        } else if (!after.includes(destinationStopId)) {
          // Destination dropped (either direction — tested first, ahead of
          // any origin-shift reasoning): settle at the following survivor.
          const target = survivorInDirection(transition, before.indexOf(destinationStopId), v.directionKey)!;
          settleDwellingAt(after.indexOf(target));
        } else if (!after.includes(currentStopId)) {
          // Departed a stop the line no longer serves: settle at the destination.
          settleDwellingAt(after.indexOf(destinationStopId));
        } else if (after.indexOf(destinationStopId) !== after.indexOf(currentStopId) + direction) {
          // A reorder broke segment adjacency: settle at the destination.
          settleDwellingAt(after.indexOf(destinationStopId));
        } else {
          v.stopIndex = after.indexOf(currentStopId);
        }
      } else if (v.state === 'dwell') {
        if (currentStopId && after.includes(currentStopId)) v.stopIndex = after.indexOf(currentStopId);
        else {
          this.failAfterRemoval(v, line, queues, tick, events, addStranded);
          continue;
        }
      } else {
        // out_of_service: re-base by stop id, clamping a dropped stop's
        // old position into the new list.
        v.stopIndex = currentStopId && after.includes(currentStopId) ? after.indexOf(currentStopId) : Math.min(v.stopIndex, after.length - 1);
      }
    }
    const stranded = [...strandedWeights.entries()].sort((a, b) => compareTransitIds(a[0], b[0])).map(([lineId, weight]) => ({ lineId, weight }));
    return { events, stranded };
  }

  /**
   * Fails a vehicle the stop-list settle cannot keep running: every rider
   * whose alighting stop is the recovery stop alights there (completing or
   * transferring on) instead of requeueing onto a degenerate same-stop
   * leg — whether or not the change re-targeted them; the rest take the
   * existing fail path (requeue at the clamped current stop with the
   * fare/boardings refund). With no stops left on the line the onboard
   * cohorts are dropped instead of requeued onto a deleted stop, and
   * reported stranded with their paid fares refunded.
   */
  private failAfterRemoval(v: MutableVehicle, line: TransitLine | undefined, queues: PassengerQueueSystem, tick: number, events: TransitVehicleEvent[], addStranded: (lineId: string, weight: number) => void): void {
    if (!line || line.stopIds.length === 0) {
      let fareRefund = 0; let boardingsRefund = 0; let weight = 0;
      for (const cohort of v.onboard) {
        weight += cohort.travelerWeight;
        addStranded(v.lineId, cohort.travelerWeight);
        if (cohort.paidFare !== undefined) { fareRefund += cohort.paidFare; boardingsRefund += cohort.travelerWeight; }
      }
      events.push({ type: 'run_failed', vehicleId: v.id, lineId: v.lineId, weight, delayTicks: v.delayTicks, fareRefund, boardingsRefund });
      this.vehicles.delete(v.id);
      return;
    }
    const recoveryStopId = line.stopIds[Math.max(0, Math.min(v.stopIndex, line.stopIds.length - 1))]!;
    const completing = v.onboard.filter((cohort) => cohort.alightingStopId === recoveryStopId);
    if (completing.length > 0) {
      const completingIds = new Set(completing.map((cohort) => cohort.id));
      v.onboard = v.onboard.filter((cohort) => !completingIds.has(cohort.id));
      for (const cohort of [...completing].sort((a, b) => compareTransitIds(a.id, b.id))) {
        if (!queues.enqueueNextTransfer(cohort, tick)) events.push({ type: 'passenger_completed', vehicleId: v.id, lineId: v.lineId, weight: cohort.travelerWeight });
      }
    }
    this.fail(v, line, queues, tick, events);
  }

  step(tick: number, network: TransitNetworkSystem, queues: PassengerQueueSystem, graph: TransportationGraph, pathfinding: PathfindingSystem, roadTravelTime: (edge: TransportationEdge) => number, stopHook?: TransitStopHook): TransitVehicleEvent[] {
    const events: TransitVehicleEvent[] = [];
    const ordered = [...this.vehicles.values()].sort((a, b) => a.id.localeCompare(b.id));
    // On the live fleet path, every arrival alights and enqueues transfers before
    // any vehicle boards. A receiving vehicle's ID must not decide whether its
    // same-tick connection is possible. Preserve the frozen standalone path.
    const opened = stopHook ? new Set<string>() : null;
    // Ephemeral per-tick gate: shared by every fleet vehicle at the same stop.
    const remainingAtStop = new Map<string, number>();
    if (opened) {
      for (const v of ordered) {
        if (v.state !== 'dwell' || v.stopServiced) continue;
        const line = network.getLine(v.lineId);
        if (!line?.enabled || line.stopIds.length < 2) continue;
        if (this.openStop(v, line, queues, tick, events)) this.vehicles.delete(v.id);
        else opened.add(v.id);
      }
    }
    for (const v of ordered) {
      if (opened && !this.vehicles.has(v.id)) continue;
      v.inServiceTicks++;
      const line = network.getLine(v.lineId);
      if (!line || !line.enabled || line.stopIds.length < 2) { this.fail(v, line, queues, tick, events); continue; }
      if (v.state === 'dwell') {
        const stopId = line.stopIds[v.stopIndex];
        if (!stopId) { this.fail(v, line, queues, tick, events); continue; }
        if (stopHook) {
          if (opened?.has(v.id)) {
            const hold = stopHook(v, line, stopId, tick);
            if (Number.isFinite(hold) && hold > 0) v.dwellRemainingTicks += Math.floor(hold);
          }
          // Boarding is still allowed on the departure tick, before the first
          // movement. Enqueue order, direction, capacity and fare remain owned
          // by the same queue/vehicle path even for late-arriving riders.
          const stop = network.getStop(stopId);
          if (stop && queues.hasWaiting(stopId, line.id, v.directionKey)) {
            const remaining = remainingAtStop.get(stopId) ?? STOP_BOARDINGS_PER_TICK[stop.type];
            const boarded = this.boardAtStop(v, line, stopId, queues, events, remaining);
            remainingAtStop.set(stopId, Math.max(0, remaining - boarded));
          }
        } else if (!v.stopServiced) {
          if (this.openStop(v, line, queues, tick, events)) { this.vehicles.delete(v.id); continue; }
          this.boardAtStop(v, line, stopId, queues, events);
        }
        if (v.dwellRemainingTicks > 0) { v.dwellRemainingTicks--; continue; }
        if (!this.prepareNextSegment(v, line, network, graph, pathfinding, roadTravelTime, tick)) {
          this.fail(v, line, queues, tick, events);
          continue;
        }
        if (stopHook) {
          const weight = queues.waitingWeight(stopId, line.id, v.directionKey);
          if (weight > 0) events.push({ type: 'passenger_left_behind', vehicleId: v.id, lineId: line.id, weight });
        }
        continue;
      }
      if (v.state === 'moving') {
        if (v.mode === 'metro') { v.dedicatedRemainingTicks--; if (v.dedicatedRemainingTicks <= 0) this.arriveNextStop(v); continue; }
        const remaining = v.roadEdgeIds.slice(v.currentRoadEdgeIndex);
        if (remaining.some((id) => !graph.getEdge(id))) { this.fail(v, line, queues, tick, events); continue; }
        const edgeId = v.roadEdgeIds[v.currentRoadEdgeIndex]; const edge = edgeId ? graph.getEdge(edgeId) : undefined;
        if (!edge) { this.arriveNextStop(v); continue; }
        const travel = surfaceTravelTicks(v.mode, edge, roadTravelTime); v.edgeProgressTicks++;
        if (v.edgeProgressTicks + 1e-9 < travel) continue;
        v.edgeProgressTicks = 0; v.currentRoadEdgeIndex++;
        if (v.currentRoadEdgeIndex >= v.roadEdgeIds.length) this.arriveNextStop(v);
      }
    }
    return events;
  }

  private openStop(v: MutableVehicle, line: TransitLine, queues: PassengerQueueSystem, tick: number, events: TransitVehicleEvent[]): boolean {
    // The stop was removed from the line: settle the run and its riders.
    const stopId = line.stopIds[v.stopIndex];
    if (!stopId) { this.fail(v, line, queues, tick, events); return true; }
    const alight = queues.alight(v.onboard, stopId);
    v.onboard = alight.continuing;
    for (const cohort of alight.alighted) {
      if (!queues.enqueueNextTransfer(cohort, tick)) {
        events.push({ type: 'passenger_completed', vehicleId: v.id, lineId: v.lineId, weight: cohort.travelerWeight });
      }
    }
    if (v.directionKey === 'reverse' && v.stopIndex === 0 && v.hasDepartedOrigin) {
      events.push({ type: 'run_completed', vehicleId: v.id, lineId: v.lineId, delayTicks: v.delayTicks });
      return true;
    }
    if (v.directionKey === 'forward' && v.stopIndex === line.stopIds.length - 1) v.directionKey = 'reverse';
    v.stopServiced = true;
    v.dwellRemainingTicks = TRANSIT_MODE_DEFINITIONS[v.mode].dwellTicks;
    return false;
  }

  private boardAtStop(
    v: MutableVehicle, line: TransitLine, stopId: string, queues: PassengerQueueSystem, events: TransitVehicleEvent[],
    platformRemaining = Infinity,
  ): number {
    if (!queues.hasWaiting(stopId, line.id, v.directionKey)) return 0;
    const capacity = Math.min(platformRemaining, v.capacity - v.onboard.reduce((sum, c) => sum + c.travelerWeight, 0));
    if (capacity <= 1e-9) return 0;
    const boarded = queues.board(stopId, line.id, v.directionKey, capacity);
    for (const cohort of boarded.boarded) {
      v.onboard.push({ ...cohort, paidFare: cohort.travelerWeight * line.fare });
    }
    if (boarded.boardedWeight > 0) {
      events.push({
        type: 'boarded', vehicleId: v.id, lineId: v.lineId,
        weight: boarded.boardedWeight, fareRevenue: boarded.boardedWeight * line.fare,
      });
    }
    return boarded.boardedWeight;
  }

  private prepareNextSegment(v: MutableVehicle, line: TransitLine, network: TransitNetworkSystem, graph: TransportationGraph, pathfinding: PathfindingSystem, roadTravelTime: (edge: TransportationEdge)=>number, tick: number): boolean {
    const nextIndex = v.stopIndex + (v.directionKey === 'forward' ? 1 : -1);
    const fromId = line.stopIds[v.stopIndex], toId = line.stopIds[nextIndex]; if (!fromId || !toId) return false;
    const from = network.getStop(fromId), to = network.getStop(toId); if (!from || !to) return false;
    v.stopServiced = false; v.dwellRemainingTicks = 0; v.currentRoadEdgeIndex = 0; v.edgeProgressTicks = 0;
    if (v.mode === 'metro') { v.roadEdgeIds = []; v.dedicatedRemainingTicks = Math.max(10, (Math.abs(from.x-to.x)+Math.abs(from.y-to.y))*5); v.state = 'moving'; v.hasDepartedOrigin = true; return true; }
    const surfaceMode: Exclude<TransitMode, 'metro'> = v.mode;
    const starts = this.accessNodes(from.x, from.y, graph), ends = this.accessNodes(to.x, to.y, graph); if (starts.length === 0 || ends.length === 0) return false;
    let route: RouteResult | null = null; const costKey = `transit:${v.mode}:${Math.floor(tick / 10)}`;
    for (const start of starts) for (const end of ends) {
      const candidate = pathfinding.findRoute(graph, start, end, { edgeCost: edge => surfaceTravelTicks(surfaceMode, edge, roadTravelTime), costKey }); if (!candidate) continue;
      if (!route || candidate.totalCost < route.totalCost - 1e-9 || (Math.abs(candidate.totalCost - route.totalCost) <= 1e-9 && candidate.edgeIds.join('|').localeCompare(route.edgeIds.join('|')) < 0)) route = candidate;
    }
    if (!route) return false;
    v.roadEdgeIds = [...route.edgeIds]; v.dedicatedRemainingTicks = 0; v.state = 'moving'; v.hasDepartedOrigin = true;
    const free = route.edgeIds.reduce((sum,id)=>sum+(graph.getEdge(id)?.freeFlowTicks??0),0);
    const actual = route.totalCost;
    v.delayTicks += Math.max(0, actual-free); return true;
  }

  private accessNodes(x:number,y:number,graph:TransportationGraph): string[] { return CARDINAL.map(([dx,dy])=>graph.findNodeAt(x+dx,y+dy)?.id).filter((id):id is string=>id!==undefined).sort(); }
  private arriveNextStop(v: MutableVehicle): void { v.stopIndex += v.directionKey === 'forward' ? 1 : -1; v.state = 'dwell'; v.stopServiced = false; v.dwellRemainingTicks = 0; v.roadEdgeIds = []; v.currentRoadEdgeIndex = 0; v.edgeProgressTicks = 0; v.dedicatedRemainingTicks = 0; }

  private fail(v: MutableVehicle, line: TransitLine | undefined, queues: PassengerQueueSystem, tick: number, events: TransitVehicleEvent[]): void {
    const fallbackStopId = line?.stopIds[Math.max(0, Math.min(v.stopIndex, line.stopIds.length - 1))];
    let fareRefund = 0; let boardingsRefund = 0;
    for (const cohort of v.onboard) if (cohort.paidFare !== undefined) { fareRefund += cohort.paidFare; boardingsRefund += cohort.travelerWeight; }
    for (const cohort of [...v.onboard].sort((a, b) => compareTransitIds(a.id, b.id))) {
      const recoveryStopId = fallbackStopId ?? cohort.boardingStopId;
      const recovered: TransitPassengerCohort = {
        ...cohort,
        lineId: v.lineId,
        directionKey: v.directionKey,
        boardingStopId: recoveryStopId,
        enqueuedTick: tick,
        transferLegs: cohort.transferLegs.map((leg) => ({ ...leg })),
      };
      if (!queues.enqueue(recoveryStopId, v.lineId, v.directionKey, recovered)) {
        throw new Error(`failed to recover transit passenger cohort: ${cohort.id}`);
      }
    }
    events.push({ type:'run_failed', vehicleId:v.id, lineId:v.lineId, weight:v.onboard.reduce((sum, cohort) => sum + cohort.travelerWeight, 0), delayTicks:v.delayTicks, fareRefund, boardingsRefund });
    this.vehicles.delete(v.id);
  }

  private copy(v: MutableVehicle): TransitVehicle { return { ...v, onboard:v.onboard.map(c=>({...c,transferLegs:c.transferLegs.map(l=>({...l}))})), roadEdgeIds:[...v.roadEdgeIds] }; }
}
