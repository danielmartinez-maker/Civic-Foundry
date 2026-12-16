import type { TransportationGraph } from "./TransportationGraph.ts";
import {
  type Carriageway,
  type Junction,
  type JunctionId,
  roadClassRank,
  type RoadSegment,
  type TransportNetworkAuthority,
  type TurnMovement,
  type TurnMovementId,
} from "../transportation/TransportNetworkTypes.ts";
import type { Transportation3RRuntime } from "../transportation/TransportNetworkStore.ts";

export type IntersectionQueueEntry = Readonly<{
  vehicleId: string;
  travelerWeight: number;
  queuedTick: number;
  priority?: "normal" | "emergency";
  /** Snapshot-only marker for a traveler that cleared capacity but has not yet been acknowledged by its owning system. */
  released?: boolean;
}>;

export type IntersectionSnapshot = Readonly<
  Record<
    string,
    readonly Readonly<{
      incomingEdgeId: string;
      entries: readonly IntersectionQueueEntry[];
    }>[]
  >
>;

type MutableIntersectionQueueEntry = {
  vehicleId: string;
  travelerWeight: number;
  queuedTick: number;
  priority: "normal" | "emergency";
};

type ApproachQueue = {
  incomingEdgeId: string;
  entries: MutableIntersectionQueueEntry[];
};

export class IntersectionSystem {
  private readonly queues = new Map<string, ApproachQueue[]>();
  /** Released IDs remain pending until their owning vehicle system acknowledges them via removeVehicle(). */
  private readonly pendingReleased = new Map<string, Map<string, string>>();
  /** Prevents multiple consumers from spending the same node capacity more than once in a simulation tick. */
  private readonly lastSteppedTick = new Map<string, number>();

  enqueue(
    nodeId: string,
    incomingEdgeId: string,
    entry: IntersectionQueueEntry,
    _outgoingEdgeId?: string,
  ): void {
    if (entry.released)
      throw new Error("released intersection entries are snapshot-only");
    if (entry.travelerWeight <= 0 || !Number.isFinite(entry.travelerWeight))
      throw new Error("invalid traveler weight");
    const approaches = this.queues.get(nodeId) ?? [];
    let approach = approaches.find(
      (candidate) => candidate.incomingEdgeId === incomingEdgeId,
    );
    if (!approach) {
      approach = { incomingEdgeId, entries: [] };
      approaches.push(approach);
      approaches.sort((a, b) =>
        a.incomingEdgeId.localeCompare(b.incomingEdgeId),
      );
      this.queues.set(nodeId, approaches);
    }
    if (this.hasVehicle(entry.vehicleId)) return;
    approach.entries.push({ ...entry, priority: entry.priority ?? "normal" });
    approach.entries.sort(
      (a, b) =>
        (a.priority === "emergency" ? 0 : 1) -
          (b.priority === "emergency" ? 0 : 1) ||
        a.queuedTick - b.queuedTick ||
        a.vehicleId.localeCompare(b.vehicleId),
    );
  }

  stepNode(
    graph: TransportationGraph,
    nodeId: string,
    tick?: number,
  ): string[] {
    const pending = this.pendingReleased.get(nodeId);
    if (pending && pending.size > 0) return [...pending.keys()].sort();
    if (tick !== undefined && this.lastSteppedTick.get(nodeId) === tick)
      return [];
    if (tick !== undefined) this.lastSteppedTick.set(nodeId, tick);

    const approaches = this.queues.get(nodeId);
    if (!approaches || approaches.length === 0) return [];
    const outgoing = graph.outgoingEdges(nodeId);
    const capacity =
      outgoing.length === 0
        ? 0
        : Math.max(...outgoing.map((edge) => edge.intersectionServiceRate));
    if (capacity <= 0) return [];

    const candidates = approaches
      .flatMap((approach) =>
        approach.entries.map((entry) => ({ approach, entry })),
      )
      .sort(
        (a, b) =>
          (a.entry.priority === "emergency" ? 0 : 1) -
            (b.entry.priority === "emergency" ? 0 : 1) ||
          a.entry.queuedTick - b.entry.queuedTick ||
          a.entry.vehicleId.localeCompare(b.entry.vehicleId),
      );

    let remaining = capacity;
    const released: Array<{ vehicleId: string; incomingEdgeId: string }> = [];
    for (const candidate of candidates) {
      if (remaining <= 1e-9) break;
      if (candidate.entry.travelerWeight > remaining + 1e-9) {
        candidate.entry.travelerWeight -= remaining;
        break;
      }
      remaining -= candidate.entry.travelerWeight;
      released.push({
        vehicleId: candidate.entry.vehicleId,
        incomingEdgeId: candidate.approach.incomingEdgeId,
      });
      const index = candidate.approach.entries.findIndex(
        (entry) => entry.vehicleId === candidate.entry.vehicleId,
      );
      if (index >= 0) candidate.approach.entries.splice(index, 1);
    }
    this.pruneEmpty(nodeId);
    if (released.length > 0)
      this.pendingReleased.set(
        nodeId,
        new Map(released.map((item) => [item.vehicleId, item.incomingEdgeId])),
      );
    return released.map((item) => item.vehicleId);
  }

  removeVehicle(vehicleId: string): void {
    for (const [nodeId, approaches] of [...this.queues.entries()]) {
      for (const approach of approaches) {
        const index = approach.entries.findIndex(
          (entry) => entry.vehicleId === vehicleId,
        );
        if (index >= 0) approach.entries.splice(index, 1);
      }
      this.pruneEmpty(nodeId);
    }
    for (const [nodeId, ids] of [...this.pendingReleased.entries()]) {
      ids.delete(vehicleId);
      if (ids.size === 0) this.pendingReleased.delete(nodeId);
    }
  }

  queueLength(nodeId?: string): number {
    if (nodeId !== undefined)
      return (this.queues.get(nodeId) ?? []).reduce(
        (sum, approach) => sum + approach.entries.length,
        0,
      );
    let total = 0;
    for (const approaches of this.queues.values())
      total += approaches.reduce(
        (sum, approach) => sum + approach.entries.length,
        0,
      );
    return total;
  }

  snapshot(): IntersectionSnapshot {
    const result: Record<
      string,
      Array<{ incomingEdgeId: string; entries: IntersectionQueueEntry[] }>
    > = {};
    const nodeIds = new Set([
      ...this.queues.keys(),
      ...this.pendingReleased.keys(),
    ]);
    for (const nodeId of [...nodeIds].sort()) {
      const approaches = this.queues.get(nodeId) ?? [];
      const pending =
        this.pendingReleased.get(nodeId) ?? new Map<string, string>();
      const edgeIds = new Set([
        ...approaches.map((approach) => approach.incomingEdgeId),
        ...pending.values(),
      ]);
      result[nodeId] = [...edgeIds].sort().map((incomingEdgeId) => {
        const approach = approaches.find(
          (candidate) => candidate.incomingEdgeId === incomingEdgeId,
        );
        const entries: IntersectionQueueEntry[] = (approach?.entries ?? []).map(
          (entry) => ({ ...entry }),
        );
        for (const [vehicleId, edgeId] of [...pending.entries()].sort(
          ([a], [b]) => a.localeCompare(b),
        )) {
          if (edgeId !== incomingEdgeId) continue;
          entries.push({
            vehicleId,
            travelerWeight: 0,
            queuedTick: 0,
            priority: "normal",
            released: true,
          });
        }
        return { incomingEdgeId, entries };
      });
    }
    return result;
  }

  restore(snapshot: IntersectionSnapshot): void {
    // Build the complete replacement state first: a duplicate released
    // vehicle part-way through must leave this system exactly as it was.
    const queues = new Map<string, ApproachQueue[]>();
    const pendingReleased = new Map<string, Map<string, string>>();
    for (const nodeId of Object.keys(snapshot).sort()) {
      const approaches = snapshot[nodeId] ?? [];
      const queued: ApproachQueue[] = [];
      const released = new Map<string, string>();
      for (const approach of approaches) {
        const entries: MutableIntersectionQueueEntry[] = [];
        for (const entry of approach.entries) {
          if (entry.released) {
            if (released.has(entry.vehicleId))
              throw new Error("duplicate released intersection vehicle");
            released.set(entry.vehicleId, approach.incomingEdgeId);
            continue;
          }
          entries.push({ ...entry, priority: entry.priority ?? "normal" });
        }
        if (entries.length > 0)
          queued.push({ incomingEdgeId: approach.incomingEdgeId, entries });
      }
      if (queued.length > 0) queues.set(nodeId, queued);
      if (released.size > 0) pendingReleased.set(nodeId, released);
    }
    this.queues.clear();
    this.pendingReleased.clear();
    this.lastSteppedTick.clear();
    for (const [nodeId, queued] of queues) this.queues.set(nodeId, queued);
    for (const [nodeId, released] of pendingReleased)
      this.pendingReleased.set(nodeId, released);
  }

  private hasVehicle(vehicleId: string): boolean {
    for (const approaches of this.queues.values()) {
      if (
        approaches.some((approach) =>
          approach.entries.some((entry) => entry.vehicleId === vehicleId),
        )
      )
        return true;
    }
    for (const released of this.pendingReleased.values())
      if (released.has(vehicleId)) return true;
    return false;
  }

  private pruneEmpty(nodeId: string): void {
    const approaches = this.queues.get(nodeId);
    if (!approaches) return;
    const remaining = approaches.filter(
      (approach) => approach.entries.length > 0,
    );
    if (remaining.length === 0) this.queues.delete(nodeId);
    else this.queues.set(nodeId, remaining);
  }
}

// ---- Folded from IntersectionControlSystem.ts (TypeScript file count is frozen during the C++ migration).
export type IntersectionControlType = "stop" | "signal";
export type MovementPermission =
  "protected" | "permissive" | "stop" | "prohibited";
export type MovementQueuePriority = "normal" | "emergency";

export type MovementQueueEntry = Readonly<{
  vehicleId: string;
  travelerWeight: number;
  queuedTick: number;
  priority?: MovementQueuePriority;
}>;

type MutableMovementQueueEntry = {
  vehicleId: string;
  travelerWeight: number;
  queuedTick: number;
  priority: MovementQueuePriority;
};

export type IntersectionCapacityContext = Readonly<{
  capacityMultiplierBySegment?: Readonly<Record<string, number>>;
}>;

export type SignalTiming = Readonly<{
  cycleTicks: number;
  horizontalThroughTicks: number;
  horizontalLeftTicks: number;
  verticalThroughTicks: number;
  verticalLeftTicks: number;
  phaseOffsetTicks: number;
}>;

export const DEFAULT_SIGNAL_TIMING: SignalTiming = Object.freeze({
  cycleTicks: 80,
  horizontalThroughTicks: 30,
  horizontalLeftTicks: 10,
  verticalThroughTicks: 30,
  verticalLeftTicks: 10,
  phaseOffsetTicks: 0,
});

const SIGNAL_TIMING_FIELDS = [
  "cycleTicks",
  "horizontalThroughTicks",
  "horizontalLeftTicks",
  "verticalThroughTicks",
  "verticalLeftTicks",
  "phaseOffsetTicks",
] as const;

/**
 * Validates a candidate signal timing and returns a frozen copy holding
 * exactly the six timing fields. Shared by the setter, snapshot restore,
 * the 3R invariant and save hydration so every entry point applies the
 * same integer/split/offset rules. Rejects rather than normalizes.
 */
export function validateSignalTiming(
  value: unknown,
  label: string,
): SignalTiming {
  if (typeof value !== "object" || value === null || Array.isArray(value))
    throw new Error(`${label} must be an object`);
  const record = value as Record<string, unknown>;
  const fields = {} as Record<(typeof SIGNAL_TIMING_FIELDS)[number], number>;
  for (const field of SIGNAL_TIMING_FIELDS) {
    const entry = record[field];
    if (typeof entry !== "number" || !Number.isSafeInteger(entry))
      throw new Error(`${label}.${field} must be a safe integer`);
    fields[field] = entry;
  }
  if (fields.cycleTicks < 4)
    throw new Error(`${label}.cycleTicks must be at least 4`);
  for (const field of [
    "horizontalThroughTicks",
    "horizontalLeftTicks",
    "verticalThroughTicks",
    "verticalLeftTicks",
  ] as const) {
    if (fields[field] < 1)
      throw new Error(`${label}.${field} must be at least 1`);
  }
  const durationSum =
    fields.horizontalThroughTicks +
    fields.horizontalLeftTicks +
    fields.verticalThroughTicks +
    fields.verticalLeftTicks;
  if (durationSum !== fields.cycleTicks)
    throw new Error(`${label} durations must sum to cycleTicks`);
  if (
    fields.phaseOffsetTicks < 0 ||
    fields.phaseOffsetTicks >= fields.cycleTicks
  )
    throw new Error(
      `${label}.phaseOffsetTicks must satisfy 0 <= phaseOffsetTicks < cycleTicks`,
    );
  return Object.freeze({ ...fields });
}

export type IntersectionControlSnapshot = Readonly<{
  controls: readonly Readonly<{
    junctionId: JunctionId;
    controlType: IntersectionControlType;
  }>[];
  signalTimings?: readonly Readonly<{
    junctionId: JunctionId;
    timing: SignalTiming;
  }>[];
  queues: readonly Readonly<{
    movementId: TurnMovementId;
    entries: readonly MovementQueueEntry[];
  }>[];
  pendingReleased: readonly Readonly<{
    junctionId: JunctionId;
    releases: readonly Readonly<{
      vehicleId: string;
      movementId: TurnMovementId;
    }>[];
  }>[];
  serviceCredits: readonly Readonly<{
    movementId: TurnMovementId;
    credit: number;
  }>[];
  lastSteppedTicks: readonly Readonly<{
    junctionId: JunctionId;
    tick: number;
  }>[];
}>;

const ALL_WAY_STOP_LANE_SHARE = 0.5;
const SIMULATION_TICKS_PER_MINUTE = 600;

function requireFiniteNonNegative(value: number, label: string): void {
  if (!Number.isFinite(value) || value < 0)
    throw new Error(`${label} must be finite and non-negative`);
}

function entryOrder(
  a: MutableMovementQueueEntry,
  b: MutableMovementQueueEntry,
): number {
  const priority =
    (a.priority === "emergency" ? 0 : 1) - (b.priority === "emergency" ? 0 : 1);
  return (
    priority ||
    a.queuedTick - b.queuedTick ||
    a.vehicleId.localeCompare(b.vehicleId)
  );
}

function axisForApproach(
  movement: TurnMovement,
  junctionById: ReadonlyMap<JunctionId, Junction>,
  carriagewayById: ReadonlyMap<string, Carriageway>,
): "horizontal" | "vertical" {
  const incoming = carriagewayById.get(movement.fromCarriagewayId);
  const junction = junctionById.get(movement.junctionId);
  const origin = incoming
    ? junctionById.get(incoming.fromJunctionId)
    : undefined;
  if (!incoming || !junction || !origin) return "horizontal";
  return Math.abs(origin.x - junction.x) >= Math.abs(origin.y - junction.y)
    ? "horizontal"
    : "vertical";
}

export class IntersectionControlSystem {
  private authority: TransportNetworkAuthority = {
    junctions: [],
    segments: [],
    carriageways: [],
    lanes: [],
    movements: [],
  };
  private junctionById = new Map<JunctionId, Junction>();
  private carriagewayById = new Map<string, Carriageway>();
  private segmentById = new Map<string, RoadSegment>();
  private movementById = new Map<TurnMovementId, TurnMovement>();
  private readonly controlOverrides = new Map<
    JunctionId,
    IntersectionControlType
  >();
  private readonly signalTimingOverrides = new Map<JunctionId, SignalTiming>();
  private readonly queues = new Map<
    TurnMovementId,
    MutableMovementQueueEntry[]
  >();
  private readonly pendingReleased = new Map<
    JunctionId,
    Map<string, TurnMovementId>
  >();
  private readonly serviceCredits = new Map<TurnMovementId, number>();
  private readonly lastSteppedTicks = new Map<JunctionId, number>();

  configure(authority: TransportNetworkAuthority): void {
    this.authority = authority;
    this.junctionById = new Map(
      authority.junctions.map((junction) => [junction.id, junction]),
    );
    this.carriagewayById = new Map(
      authority.carriageways.map((carriageway) => [
        carriageway.id,
        carriageway,
      ]),
    );
    this.segmentById = new Map(
      authority.segments.map((segment) => [segment.id, segment]),
    );
    this.movementById = new Map(
      authority.movements.map((movement) => [movement.id, movement]),
    );

    for (const movementId of [...this.queues.keys()]) {
      if (!this.movementById.has(movementId)) this.queues.delete(movementId);
    }
    for (const movementId of [...this.serviceCredits.keys()]) {
      if (!this.movementById.has(movementId))
        this.serviceCredits.delete(movementId);
    }
    for (const junctionId of [...this.controlOverrides.keys()]) {
      if (!this.junctionById.has(junctionId))
        this.controlOverrides.delete(junctionId);
    }
    for (const junctionId of [...this.signalTimingOverrides.keys()]) {
      if (!this.junctionById.has(junctionId))
        this.signalTimingOverrides.delete(junctionId);
    }
    for (const [junctionId, releases] of [...this.pendingReleased.entries()]) {
      for (const [vehicleId, movementId] of [...releases.entries()]) {
        if (!this.movementById.has(movementId)) releases.delete(vehicleId);
      }
      if (releases.size === 0 || !this.junctionById.has(junctionId))
        this.pendingReleased.delete(junctionId);
    }
    const removedJunctionIds = [...this.lastSteppedTicks.keys()]
      .filter((junctionId) => !this.junctionById.has(junctionId))
      .sort((a, b) => a.localeCompare(b));
    for (const junctionId of removedJunctionIds)
      this.lastSteppedTicks.delete(junctionId);
  }

  setControlType(
    junctionId: JunctionId,
    controlType: IntersectionControlType,
  ): void {
    if (!this.junctionById.has(junctionId))
      throw new Error(`unknown junction ${junctionId}`);
    if (controlType !== "stop" && controlType !== "signal")
      throw new Error(
        `invalid intersection control type: ${String(controlType)}`,
      );
    this.controlOverrides.set(junctionId, controlType);
  }

  controlType(junctionId: JunctionId): IntersectionControlType {
    const override = this.controlOverrides.get(junctionId);
    if (override) return override;
    const incoming = this.authority.carriageways.filter(
      (carriageway) => carriageway.toJunctionId === junctionId,
    );
    const signalWarrant = incoming.some(
      (carriageway) =>
        roadClassRank(carriageway.operatingClass) >= roadClassRank("arterial"),
    );
    return signalWarrant ? "signal" : "stop";
  }

  /**
   * Sets (or with `null`, clears) a junction's signal-timing override.
   * Validation runs before any mutation, so a rejected timing leaves the
   * previous override intact. Timing on a stop-controlled junction is
   * stored but inert: the stop early-exit in movementPermission precedes
   * phase math.
   */
  setSignalTiming(junctionId: JunctionId, timing: SignalTiming | null): void {
    if (!this.junctionById.has(junctionId))
      throw new Error(`unknown junction ${junctionId}`);
    if (timing === null) {
      this.signalTimingOverrides.delete(junctionId);
      return;
    }
    const validated = validateSignalTiming(
      timing,
      `signal timing for junction ${junctionId}`,
    );
    this.signalTimingOverrides.set(junctionId, validated);
  }

  signalTiming(junctionId: JunctionId): SignalTiming {
    if (!this.junctionById.has(junctionId))
      throw new Error(`unknown junction ${junctionId}`);
    return this.signalTimingOverrides.get(junctionId) ?? DEFAULT_SIGNAL_TIMING;
  }

  movementPermission(
    movementId: TurnMovementId,
    tick: number,
  ): MovementPermission {
    const movement = this.requireMovement(movementId);
    if (!movement.allowed) return "prohibited";
    if (this.controlType(movement.junctionId) === "stop") return "stop";

    const timing =
      this.signalTimingOverrides.get(movement.junctionId) ??
      DEFAULT_SIGNAL_TIMING;
    const phase =
      (((Math.floor(tick) - timing.phaseOffsetTicks) % timing.cycleTicks) +
        timing.cycleTicks) %
      timing.cycleTicks;
    const horizontalThroughEnd = timing.horizontalThroughTicks;
    const horizontalLeftEnd = horizontalThroughEnd + timing.horizontalLeftTicks;
    const verticalThroughEnd = horizontalLeftEnd + timing.verticalThroughTicks;
    const axis = axisForApproach(
      movement,
      this.junctionById,
      this.carriagewayById,
    );
    const throughGreen =
      axis === "horizontal"
        ? phase < horizontalThroughEnd
        : phase >= horizontalLeftEnd && phase < verticalThroughEnd;
    const protectedLeft =
      axis === "horizontal"
        ? phase >= horizontalThroughEnd && phase < horizontalLeftEnd
        : phase >= verticalThroughEnd;

    if (movement.turnKind === "u-turn") return "prohibited";
    if (movement.turnKind === "left")
      return protectedLeft ? "protected" : "prohibited";
    if (movement.turnKind === "right")
      return throughGreen ? "protected" : "permissive";
    return throughGreen ? "protected" : "prohibited";
  }

  enqueue(movementId: TurnMovementId, entry: MovementQueueEntry): void {
    const movement = this.requireMovement(movementId);
    if (!movement.allowed)
      throw new Error(`movement ${movementId} is not allowed`);
    if (!entry.vehicleId) throw new Error("vehicleId must not be empty");
    if (!Number.isFinite(entry.travelerWeight) || entry.travelerWeight <= 0)
      throw new Error("invalid traveler weight");
    requireFiniteNonNegative(entry.queuedTick, "queuedTick");
    if (this.hasVehicle(entry.vehicleId)) return;

    const queue = this.queues.get(movementId) ?? [];
    queue.push({
      vehicleId: entry.vehicleId,
      travelerWeight: entry.travelerWeight,
      queuedTick: entry.queuedTick,
      priority: entry.priority ?? "normal",
    });
    queue.sort(entryOrder);
    this.queues.set(movementId, queue);
  }

  queueDemand(movementId: TurnMovementId): number {
    return (this.queues.get(movementId) ?? []).reduce(
      (sum, entry) => sum + entry.travelerWeight,
      0,
    );
  }

  queueLength(junctionId?: JunctionId): number {
    let total = 0;
    for (const [movementId, entries] of this.queues) {
      if (
        junctionId !== undefined &&
        this.movementById.get(movementId)?.junctionId !== junctionId
      )
        continue;
      total += entries.length;
    }
    return total;
  }

  stepJunction(
    junctionId: JunctionId,
    tick: number,
    context: IntersectionCapacityContext = {},
  ): string[] {
    requireFiniteNonNegative(tick, "tick");
    const pending = this.pendingReleased.get(junctionId);
    if (pending && pending.size > 0)
      return [...pending.keys()].sort((a, b) => a.localeCompare(b));
    const previousTick = this.lastSteppedTicks.get(junctionId);
    if (previousTick === tick) return [];
    const elapsedTicks =
      previousTick === undefined ? 1 : Math.max(1, tick - previousTick);
    this.lastSteppedTicks.set(junctionId, tick);

    const movementIds = this.authority.movements
      .filter(
        (movement) =>
          movement.junctionId === junctionId &&
          movement.allowed &&
          (this.queues.get(movement.id)?.length ?? 0) > 0,
      )
      .map((movement) => movement.id)
      .sort((a, b) => a.localeCompare(b));
    if (movementIds.length === 0) return [];

    const control = this.controlType(junctionId);
    // An all-way stop serves one vehicle at a time across the whole junction:
    // roughly half of one lane's saturation flow, shared by the approaches that
    // currently have queues, however many lanes they have. Signals keep full lane
    // capacity during green, so they out-serve stops once demand is heavy.
    const stopApproaches =
      control === "stop"
        ? new Set(
            movementIds.map(
              (movementId) =>
                this.requireMovement(movementId).fromCarriagewayId,
            ),
          ).size
        : 0;
    for (const movementId of movementIds) {
      const permission = this.movementPermission(movementId, tick);
      if (permission === "prohibited") continue;
      const perTick =
        control === "stop"
          ? (this.serviceCapacityPerTick(movementId, context, true) *
              ALL_WAY_STOP_LANE_SHARE) /
            Math.max(1, stopApproaches)
          : this.serviceCapacityPerTick(movementId, context);
      const credit = this.serviceCredits.get(movementId) ?? 0;
      const cap = Math.max(1, perTick * 10);
      this.serviceCredits.set(
        movementId,
        Math.min(cap, credit + perTick * elapsedTicks),
      );
    }

    const protectedIds = movementIds.filter(
      (movementId) => this.movementPermission(movementId, tick) === "protected",
    );
    const permissiveIds = movementIds.filter(
      (movementId) =>
        this.movementPermission(movementId, tick) === "permissive",
    );
    const stopIds = movementIds.filter(
      (movementId) => this.movementPermission(movementId, tick) === "stop",
    );
    let releases: Array<{ vehicleId: string; movementId: TurnMovementId }> = [];

    if (control === "stop") {
      const movementId = this.selectHeadMovement(stopIds);
      if (movementId) releases = this.dischargeMovement(movementId);
    } else {
      for (const movementId of protectedIds)
        releases.push(...this.dischargeMovement(movementId));
      if (releases.length === 0) {
        const movementId = this.selectHeadMovement(permissiveIds);
        if (movementId) releases = this.dischargeMovement(movementId);
      }
    }

    if (releases.length === 0) return [];
    releases.sort((a, b) => a.vehicleId.localeCompare(b.vehicleId));
    this.pendingReleased.set(
      junctionId,
      new Map(
        releases.map((release) => [release.vehicleId, release.movementId]),
      ),
    );
    return releases.map((release) => release.vehicleId);
  }

  removeVehicle(vehicleId: string): void {
    for (const [movementId, queue] of [...this.queues.entries()]) {
      const next = queue.filter((entry) => entry.vehicleId !== vehicleId);
      if (next.length === 0) this.queues.delete(movementId);
      else if (next.length !== queue.length) this.queues.set(movementId, next);
    }
    for (const [junctionId, releases] of [...this.pendingReleased.entries()]) {
      releases.delete(vehicleId);
      if (releases.size === 0) this.pendingReleased.delete(junctionId);
    }
  }

  snapshot(): IntersectionControlSnapshot {
    return Object.freeze({
      controls: Object.freeze(
        [...this.controlOverrides.entries()]
          .sort(([a], [b]) => a.localeCompare(b))
          .map(([junctionId, controlType]) =>
            Object.freeze({ junctionId, controlType }),
          ),
      ),
      ...(this.signalTimingOverrides.size > 0
        ? {
            signalTimings: Object.freeze(
              [...this.signalTimingOverrides.entries()]
                .sort(([a], [b]) => a.localeCompare(b))
                .map(([junctionId, timing]) =>
                  Object.freeze({
                    junctionId,
                    timing: Object.freeze({ ...timing }),
                  }),
                ),
            ),
          }
        : {}),
      queues: Object.freeze(
        [...this.queues.entries()]
          .sort(([a], [b]) => a.localeCompare(b))
          .map(([movementId, entries]) =>
            Object.freeze({
              movementId,
              entries: Object.freeze(
                entries.map((entry) => Object.freeze({ ...entry })),
              ),
            }),
          ),
      ),
      pendingReleased: Object.freeze(
        [...this.pendingReleased.entries()]
          .sort(([a], [b]) => a.localeCompare(b))
          .map(([junctionId, releases]) =>
            Object.freeze({
              junctionId,
              releases: Object.freeze(
                [...releases.entries()]
                  .sort(([a], [b]) => a.localeCompare(b))
                  .map(([vehicleId, movementId]) =>
                    Object.freeze({ vehicleId, movementId }),
                  ),
              ),
            }),
          ),
      ),
      serviceCredits: Object.freeze(
        [...this.serviceCredits.entries()]
          .sort(([a], [b]) => a.localeCompare(b))
          .map(([movementId, credit]) => Object.freeze({ movementId, credit })),
      ),
      lastSteppedTicks: Object.freeze(
        [...this.lastSteppedTicks.entries()]
          .sort(([a], [b]) => a.localeCompare(b))
          .map(([junctionId, tick]) => Object.freeze({ junctionId, tick })),
      ),
    });
  }

  restore(snapshot: IntersectionControlSnapshot): void {
    // Validate and build the complete replacement state first, in the same
    // order setControlType/enqueue used to apply it: a snapshot that throws
    // part-way must leave this system exactly as it was, because live
    // transaction rollback restores it directly.
    const controls = new Map<JunctionId, IntersectionControlType>();
    for (const item of snapshot.controls) {
      if (!this.junctionById.has(item.junctionId))
        throw new Error(`unknown junction ${item.junctionId}`);
      if (item.controlType !== "stop" && item.controlType !== "signal")
        throw new Error(
          `invalid intersection control type: ${String(item.controlType)}`,
        );
      controls.set(item.junctionId, item.controlType);
    }
    const queues = new Map<TurnMovementId, MutableMovementQueueEntry[]>();
    const pendingReleased = new Map<JunctionId, Map<string, TurnMovementId>>();
    const hasVehicle = (vehicleId: string): boolean => {
      for (const entries of queues.values())
        if (entries.some((entry) => entry.vehicleId === vehicleId)) return true;
      for (const releases of pendingReleased.values())
        if (releases.has(vehicleId)) return true;
      return false;
    };
    for (const item of snapshot.queues) {
      for (const entry of item.entries) {
        const movement = this.requireMovement(item.movementId);
        if (!movement.allowed)
          throw new Error(`movement ${item.movementId} is not allowed`);
        if (!entry.vehicleId) throw new Error("vehicleId must not be empty");
        if (!Number.isFinite(entry.travelerWeight) || entry.travelerWeight <= 0)
          throw new Error("invalid traveler weight");
        requireFiniteNonNegative(entry.queuedTick, "queuedTick");
        if (hasVehicle(entry.vehicleId)) continue;
        const queue = queues.get(item.movementId) ?? [];
        queue.push({
          vehicleId: entry.vehicleId,
          travelerWeight: entry.travelerWeight,
          queuedTick: entry.queuedTick,
          priority: entry.priority ?? "normal",
        });
        queue.sort(entryOrder);
        queues.set(item.movementId, queue);
      }
    }
    for (const item of snapshot.pendingReleased) {
      if (!this.junctionById.has(item.junctionId))
        throw new Error(`unknown junction ${item.junctionId}`);
      const releases = new Map<string, TurnMovementId>();
      for (const release of item.releases) {
        const movement = this.requireMovement(release.movementId);
        if (movement.junctionId !== item.junctionId)
          throw new Error("released movement belongs to the wrong junction");
        if (hasVehicle(release.vehicleId))
          throw new Error(
            `duplicate intersection vehicle ${release.vehicleId}`,
          );
        releases.set(release.vehicleId, release.movementId);
      }
      if (releases.size > 0) pendingReleased.set(item.junctionId, releases);
    }
    const serviceCredits = new Map<TurnMovementId, number>();
    for (const item of snapshot.serviceCredits) {
      this.requireMovement(item.movementId);
      requireFiniteNonNegative(item.credit, "service credit");
      serviceCredits.set(item.movementId, item.credit);
    }
    const lastSteppedTicks = new Map<JunctionId, number>();
    for (const item of snapshot.lastSteppedTicks) {
      if (!this.junctionById.has(item.junctionId))
        throw new Error(`unknown junction ${item.junctionId}`);
      requireFiniteNonNegative(item.tick, "last stepped tick");
      lastSteppedTicks.set(item.junctionId, item.tick);
    }
    const signalTimings = new Map<JunctionId, SignalTiming>();
    // Only an absent field means no overrides: a present null (or any other
    // non-array) is a forged snapshot, never silently treated as empty.
    const rawSignalTimings: unknown = snapshot.signalTimings;
    if (rawSignalTimings !== undefined && !Array.isArray(rawSignalTimings))
      throw new Error("signalTimings must be an array");
    for (const item of rawSignalTimings ?? []) {
      if (typeof item !== "object" || item === null || Array.isArray(item))
        throw new Error("signal timing entry must be an object");
      const entry = item as { junctionId?: unknown; timing?: unknown };
      if (typeof entry.junctionId !== "string" || entry.junctionId.length === 0)
        throw new Error("signal timing junctionId must be a non-empty string");
      if (!this.junctionById.has(entry.junctionId as JunctionId))
        throw new Error(`unknown junction ${entry.junctionId}`);
      if (signalTimings.has(entry.junctionId as JunctionId))
        throw new Error(
          `duplicate signal timing for junction ${entry.junctionId}`,
        );
      signalTimings.set(
        entry.junctionId as JunctionId,
        validateSignalTiming(
          entry.timing,
          `signal timing for junction ${entry.junctionId}`,
        ),
      );
    }

    // Every entry has validated, so nothing in the swap can throw.
    this.controlOverrides.clear();
    this.signalTimingOverrides.clear();
    this.queues.clear();
    this.pendingReleased.clear();
    this.serviceCredits.clear();
    this.lastSteppedTicks.clear();
    for (const [junctionId, controlType] of controls)
      this.controlOverrides.set(junctionId, controlType);
    for (const [junctionId, timing] of signalTimings)
      this.signalTimingOverrides.set(junctionId, timing);
    for (const [movementId, queue] of queues)
      this.queues.set(movementId, queue);
    for (const [junctionId, releases] of pendingReleased)
      this.pendingReleased.set(junctionId, releases);
    for (const [movementId, credit] of serviceCredits)
      this.serviceCredits.set(movementId, credit);
    for (const [junctionId, tick] of lastSteppedTicks)
      this.lastSteppedTicks.set(junctionId, tick);
  }

  private requireMovement(movementId: TurnMovementId): TurnMovement {
    const movement = this.movementById.get(movementId);
    if (!movement) throw new Error(`unknown movement ${movementId}`);
    return movement;
  }

  private hasVehicle(vehicleId: string): boolean {
    for (const entries of this.queues.values())
      if (entries.some((entry) => entry.vehicleId === vehicleId)) return true;
    for (const releases of this.pendingReleased.values())
      if (releases.has(vehicleId)) return true;
    return false;
  }

  private selectHeadMovement(
    movementIds: readonly TurnMovementId[],
  ): TurnMovementId | undefined {
    return movementIds
      .map((movementId) => ({
        movementId,
        entry: this.queues.get(movementId)?.[0],
      }))
      .filter(
        (
          candidate,
        ): candidate is {
          movementId: TurnMovementId;
          entry: MutableMovementQueueEntry;
        } => candidate.entry !== undefined,
      )
      .sort(
        (a, b) =>
          entryOrder(a.entry, b.entry) ||
          a.movementId.localeCompare(b.movementId),
      )[0]?.movementId;
  }

  private dischargeMovement(
    movementId: TurnMovementId,
  ): Array<{ vehicleId: string; movementId: TurnMovementId }> {
    const queue = this.queues.get(movementId);
    if (!queue || queue.length === 0) return [];
    let credit = this.serviceCredits.get(movementId) ?? 0;
    const released: Array<{ vehicleId: string; movementId: TurnMovementId }> =
      [];
    while (queue.length > 0 && credit > 1e-9) {
      const entry = queue[0];
      if (!entry) break;
      if (entry.travelerWeight > credit + 1e-9) {
        entry.travelerWeight -= credit;
        credit = 0;
        break;
      }
      // A vehicle within 1e-9 of the remaining credit is released; never leave a negative residue.
      credit = Math.max(0, credit - entry.travelerWeight);
      queue.shift();
      released.push({ vehicleId: entry.vehicleId, movementId });
    }
    this.serviceCredits.set(movementId, credit);
    if (queue.length === 0) this.queues.delete(movementId);
    return released;
  }

  private serviceCapacityPerTick(
    movementId: TurnMovementId,
    context: IntersectionCapacityContext,
    singleLane = false,
  ): number {
    const movement = this.requireMovement(movementId);
    const incoming = this.carriagewayById.get(movement.fromCarriagewayId);
    if (!incoming) return 0;
    const segment = this.segmentById.get(incoming.segmentId);
    const multiplierRaw = segment
      ? (context.capacityMultiplierBySegment?.[segment.id] ?? 1)
      : 1;
    const multiplier = Number.isFinite(multiplierRaw)
      ? Math.max(0, Math.min(1, multiplierRaw))
      : 0;
    const lanes = new Set(movement.fromLaneIds);
    const open = this.authority.lanes.filter(
      (lane) => lanes.has(lane.id) && lane.operatingState === "open",
    );
    const capacityPerMinute = singleLane
      ? Math.max(0, ...open.map((lane) => lane.baseCapacityPerMinute))
      : open.reduce((sum, lane) => sum + lane.baseCapacityPerMinute, 0);
    return (capacityPerMinute * multiplier) / SIMULATION_TICKS_PER_MINUTE;
  }
}

// ---- Folded from MovementAwareIntersectionAdapter.ts (TypeScript file count is frozen during the C++ migration).
export type QueuedOutgoingEdgeResolver = (
  vehicleId: string,
  nodeId: string,
  incomingEdgeId: string,
) => string | undefined;

export class MovementAwareIntersectionAdapter extends IntersectionSystem {
  private refreshNetwork: (() => void) | undefined;
  private resolveQueuedOutgoingEdge: QueuedOutgoingEdgeResolver | undefined;
  private readonly runtime: Transportation3RRuntime;

  constructor(runtime: Transportation3RRuntime) {
    super();
    this.runtime = runtime;
  }

  setNetworkRefresher(refreshNetwork: () => void): void {
    this.refreshNetwork = refreshNetwork;
  }

  setQueuedOutgoingEdgeResolver(resolver: QueuedOutgoingEdgeResolver): void {
    this.resolveQueuedOutgoingEdge = resolver;
  }

  override enqueue(
    nodeId: string,
    incomingEdgeId: string,
    entry: IntersectionQueueEntry,
    outgoingEdgeId?: string,
  ): void {
    if (entry.released)
      throw new Error("released intersection entries are snapshot-only");
    this.refreshNetwork?.();
    const movementId = this.resolveMovement(
      nodeId,
      incomingEdgeId,
      outgoingEdgeId ??
        this.resolveQueuedOutgoingEdge?.(
          entry.vehicleId,
          nodeId,
          incomingEdgeId,
        ),
    );
    this.runtime.intersections.enqueue(movementId, this.toMovementEntry(entry));
  }

  override stepNode(
    _graph: TransportationGraph,
    nodeId: string,
    tick = 0,
  ): string[] {
    this.refreshNetwork?.();
    const junctionId = this.runtime.junctionIdForLegacyNode(nodeId);
    if (!junctionId) return [];
    return this.runtime.intersections.stepJunction(junctionId, tick, {
      capacityMultiplierBySegment: this.runtime.incidentCapacityMultipliers(),
    });
  }

  override removeVehicle(vehicleId: string): void {
    this.runtime.intersections.removeVehicle(vehicleId);
  }

  override queueLength(nodeId?: string): number {
    if (nodeId === undefined) return this.runtime.intersections.queueLength();
    this.refreshNetwork?.();
    const junctionId = this.runtime.junctionIdForLegacyNode(nodeId);
    return junctionId ? this.runtime.intersections.queueLength(junctionId) : 0;
  }

  override snapshot(): IntersectionSnapshot {
    this.refreshNetwork?.();
    const snapshot = this.runtime.intersections.snapshot();
    const result = new Map<string, Map<string, IntersectionQueueEntry[]>>();
    const append = (
      junctionId: JunctionId,
      movementId: TurnMovementId,
      entry: IntersectionQueueEntry,
    ): void => {
      const movement = this.runtime
        .networkSnapshot()
        .movements.find((candidate) => candidate.id === movementId);
      if (!movement || movement.junctionId !== junctionId) return;
      const nodeId = this.runtime.legacyNodeIdForJunction(junctionId);
      const incomingEdgeId = this.runtime.legacyEdgeIdForCarriageway(
        movement.fromCarriagewayId,
      );
      if (!nodeId || !incomingEdgeId) return;
      const approaches =
        result.get(nodeId) ?? new Map<string, IntersectionQueueEntry[]>();
      const entries = approaches.get(incomingEdgeId) ?? [];
      entries.push(Object.freeze({ ...entry }));
      approaches.set(incomingEdgeId, entries);
      result.set(nodeId, approaches);
    };

    for (const queue of snapshot.queues) {
      const movement = this.runtime
        .networkSnapshot()
        .movements.find((candidate) => candidate.id === queue.movementId);
      if (!movement) continue;
      for (const entry of queue.entries)
        append(movement.junctionId, queue.movementId, entry);
    }
    for (const pending of snapshot.pendingReleased) {
      for (const release of pending.releases) {
        append(pending.junctionId, release.movementId, {
          vehicleId: release.vehicleId,
          travelerWeight: 0,
          queuedTick: 0,
          priority: "normal",
          released: true,
        });
      }
    }

    return Object.freeze(
      Object.fromEntries(
        [...result.entries()]
          .sort(([a], [b]) => a.localeCompare(b))
          .map(([nodeId, approaches]) => [
            nodeId,
            Object.freeze(
              [...approaches.entries()]
                .sort(([a], [b]) => a.localeCompare(b))
                .map(([incomingEdgeId, entries]) =>
                  Object.freeze({
                    incomingEdgeId,
                    entries: Object.freeze(
                      [...entries].sort(
                        (a, b) =>
                          Number(Boolean(a.released)) -
                            Number(Boolean(b.released)) ||
                          (a.priority === "emergency" ? 0 : 1) -
                            (b.priority === "emergency" ? 0 : 1) ||
                          a.queuedTick - b.queuedTick ||
                          a.vehicleId.localeCompare(b.vehicleId),
                      ),
                    ),
                  }),
                ),
            ),
          ]),
      ),
    );
  }

  override restore(snapshot: IntersectionSnapshot): void {
    this.refreshNetwork?.();
    const queues = new Map<TurnMovementId, MovementQueueEntry[]>();
    const pendingReleased = new Map<
      JunctionId,
      Array<{ vehicleId: string; movementId: TurnMovementId }>
    >();
    const seenVehicles = new Set<string>();

    for (const nodeId of Object.keys(snapshot).sort()) {
      for (const approach of snapshot[nodeId] ?? []) {
        for (const entry of approach.entries) {
          if (seenVehicles.has(entry.vehicleId)) {
            throw new Error(
              `duplicate intersection vehicle ${entry.vehicleId}`,
            );
          }
          seenVehicles.add(entry.vehicleId);
          const outgoingEdgeId = this.resolveQueuedOutgoingEdge?.(
            entry.vehicleId,
            nodeId,
            approach.incomingEdgeId,
          );
          const movementId = this.resolveMovement(
            nodeId,
            approach.incomingEdgeId,
            outgoingEdgeId,
          );
          const movement = this.runtime
            .networkSnapshot()
            .movements.find((candidate) => candidate.id === movementId);
          if (!movement) throw new Error(`missing movement ${movementId}`);
          if (entry.released) {
            const releases = pendingReleased.get(movement.junctionId) ?? [];
            releases.push({ vehicleId: entry.vehicleId, movementId });
            pendingReleased.set(movement.junctionId, releases);
          } else {
            const entries = queues.get(movementId) ?? [];
            entries.push(this.toMovementEntry(entry));
            queues.set(movementId, entries);
          }
        }
      }
    }

    // Carry any 3R signal-timing overrides through: this legacy-shaped
    // restore rebuilds the snapshot from queues only, and without this the
    // timing map would be silently wiped by the swap below. Read after
    // refreshNetwork so overrides for vanished junctions are already purged.
    const currentSignalTimings =
      this.runtime.intersections.snapshot().signalTimings;
    const converted: IntersectionControlSnapshot = Object.freeze({
      controls: Object.freeze([]),
      ...(currentSignalTimings ? { signalTimings: currentSignalTimings } : {}),
      queues: Object.freeze(
        [...queues.entries()]
          .sort(([a], [b]) => a.localeCompare(b))
          .map(([movementId, entries]) =>
            Object.freeze({ movementId, entries: Object.freeze(entries) }),
          ),
      ),
      pendingReleased: Object.freeze(
        [...pendingReleased.entries()]
          .sort(([a], [b]) => a.localeCompare(b))
          .map(([junctionId, releases]) =>
            Object.freeze({
              junctionId,
              releases: Object.freeze(
                releases.sort((a, b) => a.vehicleId.localeCompare(b.vehicleId)),
              ),
            }),
          ),
      ),
      serviceCredits: Object.freeze([]),
      lastSteppedTicks: Object.freeze([]),
    });
    this.runtime.intersections.restore(converted);
  }

  private resolveMovement(
    nodeId: string,
    incomingEdgeId: string,
    outgoingEdgeId?: string,
  ): TurnMovementId {
    const explicit = outgoingEdgeId
      ? this.runtime.movementIdForLegacyTurn(
          nodeId,
          incomingEdgeId,
          outgoingEdgeId,
        )
      : undefined;
    if (explicit) return explicit;

    const junctionId = this.runtime.junctionIdForLegacyNode(nodeId);
    const incomingCarriagewayId =
      this.runtime.carriagewayIdForLegacyEdge(incomingEdgeId);
    if (!junctionId || !incomingCarriagewayId) {
      throw new Error(
        `cannot map legacy intersection approach ${nodeId}/${incomingEdgeId}`,
      );
    }
    const candidates = this.runtime
      .networkSnapshot()
      .movements.filter(
        (movement) =>
          movement.allowed &&
          movement.junctionId === junctionId &&
          movement.fromCarriagewayId === incomingCarriagewayId,
      )
      .sort((a, b) => a.id.localeCompare(b.id));
    if (candidates.length !== 1) {
      throw new Error(
        `queued vehicle requires an outgoing edge at ${nodeId}/${incomingEdgeId}`,
      );
    }
    return candidates[0]!.id;
  }

  private toMovementEntry(entry: IntersectionQueueEntry): MovementQueueEntry {
    return Object.freeze({
      vehicleId: entry.vehicleId,
      travelerWeight: entry.travelerWeight,
      queuedTick: entry.queuedTick,
      priority: entry.priority ?? "normal",
    });
  }
}
