import {
  type RoutingArc,
  type RoutingState,
  routingStateKey,
  type RoutingTopology,
} from "./RoutingTopology.ts";
import type {
  CarriagewayId,
  JunctionId,
  TurnMovementId,
  VehiclePermissionMask,
} from "./TransportNetworkTypes.ts";

export type MovementRouteResult = Readonly<{
  junctionIds: readonly JunctionId[];
  carriagewayIds: readonly CarriagewayId[];
  movementIds: readonly TurnMovementId[];
  totalCost: number;
}>;

export type MovementRouteOptions = Readonly<{
  permissions: VehiclePermissionMask;
  costEpoch: number;
  costKey?: string;
  arcCost?: (arc: RoutingArc) => number;
}>;

export type MovementPathfindingDiagnostics = {
  requests: number;
  cacheHits: number;
  cacheMisses: number;
};

type QueueEntry = Readonly<{
  state: RoutingState;
  stateKey: string;
  g: number;
  f: number;
  incomingArcId: string;
}>;

const EPSILON = 1e-9;

function defaultArcCost(arc: RoutingArc): number {
  return arc.traversalTicks + arc.movementPenaltyTicks;
}

function hasOriginState(
  topology: RoutingTopology,
  junctionId: string,
): boolean {
  const key = routingStateKey({ junctionId });
  return topology.states.some(
    (candidate) => routingStateKey(candidate) === key,
  );
}

export class MovementAwarePathfindingSystem {
  readonly diagnostics: MovementPathfindingDiagnostics = {
    requests: 0,
    cacheHits: 0,
    cacheMisses: 0,
  };
  private readonly cache = new Map<string, MovementRouteResult | null>();
  private cachedTopologyRevision = -1;

  findRoute(
    topology: RoutingTopology,
    startJunctionId: JunctionId,
    endJunctionId: JunctionId,
    options: MovementRouteOptions,
  ): MovementRouteResult | null {
    this.diagnostics.requests++;

    if (this.cachedTopologyRevision !== topology.revision) {
      this.cache.clear();
      this.cachedTopologyRevision = topology.revision;
    }

    const canCache =
      options.arcCost === undefined || options.costKey !== undefined;
    const cacheKey = `${topology.revision}|${options.costEpoch}|${options.permissions}|${options.costKey ?? "static"}|${startJunctionId}|${endJunctionId}`;
    if (canCache && this.cache.has(cacheKey)) {
      this.diagnostics.cacheHits++;
      return this.cache.get(cacheKey) ?? null;
    }
    this.diagnostics.cacheMisses++;

    if (
      !hasOriginState(topology, startJunctionId) ||
      !hasOriginState(topology, endJunctionId)
    ) {
      if (canCache) this.cache.set(cacheKey, null);
      return null;
    }

    if (startJunctionId === endJunctionId) {
      const route: MovementRouteResult = Object.freeze({
        junctionIds: Object.freeze([startJunctionId]),
        carriagewayIds: Object.freeze([]),
        movementIds: Object.freeze([]),
        totalCost: 0,
      });
      if (canCache) this.cache.set(cacheKey, route);
      return route;
    }

    const startState: RoutingState = { junctionId: startJunctionId };
    const startKey = routingStateKey(startState);
    const costOf = options.arcCost ?? defaultArcCost;
    const open: QueueEntry[] = [
      { state: startState, stateKey: startKey, g: 0, f: 0, incomingArcId: "" },
    ];
    const best = new Map<string, number>([[startKey, 0]]);
    const stateByKey = new Map<string, RoutingState>([[startKey, startState]]);
    const previousStateKey = new Map<string, string>();
    const previousArc = new Map<string, RoutingArc>();
    let goalKey: string | undefined;

    while (open.length > 0) {
      open.sort(
        (a, b) =>
          a.f - b.f ||
          a.g - b.g ||
          a.stateKey.localeCompare(b.stateKey) ||
          a.incomingArcId.localeCompare(b.incomingArcId),
      );
      const current = open.shift();
      if (!current) break;
      const known = best.get(current.stateKey);
      if (known === undefined || current.g > known + EPSILON) continue;
      if (current.state.junctionId === endJunctionId) {
        goalKey = current.stateKey;
        break;
      }

      for (const arc of topology.outgoingArcs(current.state)) {
        if ((arc.permissions & options.permissions) === 0) continue;
        const cost = costOf(arc);
        if (!Number.isFinite(cost) || cost < 0) continue;

        const nextState = arc.toState;
        const nextKey = routingStateKey(nextState);
        const nextG = current.g + cost;
        const priorG = best.get(nextKey);
        const priorArcId = previousArc.get(nextKey)?.id;
        const improves = priorG === undefined || nextG < priorG - EPSILON;
        const tiesDeterministically =
          priorG !== undefined &&
          Math.abs(nextG - priorG) <= EPSILON &&
          arc.id.localeCompare(priorArcId ?? "\uffff") < 0;
        if (!improves && !tiesDeterministically) continue;

        best.set(nextKey, nextG);
        stateByKey.set(nextKey, nextState);
        previousStateKey.set(nextKey, current.stateKey);
        previousArc.set(nextKey, arc);
        open.push({
          state: nextState,
          stateKey: nextKey,
          g: nextG,
          f: nextG,
          incomingArcId: arc.id,
        });
      }
    }

    if (!goalKey) {
      if (canCache) this.cache.set(cacheKey, null);
      return null;
    }

    const junctionIds: JunctionId[] = [];
    const carriagewayIds: CarriagewayId[] = [];
    const movementIds: TurnMovementId[] = [];
    let cursor = goalKey;

    while (cursor !== startKey) {
      const currentState = stateByKey.get(cursor);
      const prior = previousStateKey.get(cursor);
      const arc = previousArc.get(cursor);
      if (!currentState || !prior || !arc) {
        if (canCache) this.cache.set(cacheKey, null);
        return null;
      }
      junctionIds.push(currentState.junctionId);
      carriagewayIds.push(arc.carriagewayId);
      if (arc.movementId) movementIds.push(arc.movementId);
      cursor = prior;
    }

    junctionIds.push(startJunctionId);
    junctionIds.reverse();
    carriagewayIds.reverse();
    movementIds.reverse();

    const route: MovementRouteResult = Object.freeze({
      junctionIds: Object.freeze(junctionIds),
      carriagewayIds: Object.freeze(carriagewayIds),
      movementIds: Object.freeze(movementIds),
      totalCost: best.get(goalKey) ?? 0,
    });
    if (canCache) this.cache.set(cacheKey, route);
    return route;
  }

  clearCache(): void {
    this.cache.clear();
    this.cachedTopologyRevision = -1;
  }
}

// ---- Folded from GeneralizedTravelCostSystem.ts (TypeScript file count is frozen during the C++ migration).
export type GeneralizedTravelCostInput = Readonly<{
  mode: string;
  available: boolean;
  inVehicleTimeTicks: number;
  waitTimeTicks: number;
  accessEgressTicks: number;
  transferCount: number;
  transferPenaltyTicks: number;
  reliabilityPenaltyTicks: number;
  parkingSearchTicks: number;
  moneyCost: number;
  moneyWeightTicksPerCurrency: number;
}>;

export type GeneralizedTravelCostBreakdown = Readonly<{
  inVehicleTimeTicks: number;
  waitTimeTicks: number;
  accessEgressTicks: number;
  transferPenaltyTicks: number;
  reliabilityPenaltyTicks: number;
  parkingSearchTicks: number;
  moneyImpedanceTicks: number;
}>;

export type GeneralizedTravelCostResult = Readonly<{
  input: GeneralizedTravelCostInput;
  totalTicks: number;
  breakdown: GeneralizedTravelCostBreakdown;
}>;

function finiteNonNegative(value: unknown, label: string): number {
  if (typeof value !== "number" || !Number.isFinite(value) || value < 0) {
    throw new Error(`${label} must be finite and non-negative`);
  }
  return value;
}

function validate(input: GeneralizedTravelCostInput): void {
  if (input.mode.trim().length === 0) throw new Error("mode must be non-empty");
  finiteNonNegative(input.inVehicleTimeTicks, "inVehicleTimeTicks");
  finiteNonNegative(input.waitTimeTicks, "waitTimeTicks");
  finiteNonNegative(input.accessEgressTicks, "accessEgressTicks");
  finiteNonNegative(input.transferPenaltyTicks, "transferPenaltyTicks");
  finiteNonNegative(input.reliabilityPenaltyTicks, "reliabilityPenaltyTicks");
  finiteNonNegative(input.parkingSearchTicks, "parkingSearchTicks");
  finiteNonNegative(input.moneyCost, "moneyCost");
  finiteNonNegative(
    input.moneyWeightTicksPerCurrency,
    "moneyWeightTicksPerCurrency",
  );
  if (!Number.isSafeInteger(input.transferCount) || input.transferCount < 0) {
    throw new Error("transferCount must be a non-negative safe integer");
  }
}

export class GeneralizedTravelCostSystem {
  evaluate(
    input: GeneralizedTravelCostInput,
  ): GeneralizedTravelCostResult | null {
    validate(input);
    if (!input.available) return null;

    const breakdown: GeneralizedTravelCostBreakdown = Object.freeze({
      inVehicleTimeTicks: input.inVehicleTimeTicks,
      waitTimeTicks: input.waitTimeTicks,
      accessEgressTicks: input.accessEgressTicks,
      transferPenaltyTicks: input.transferCount * input.transferPenaltyTicks,
      reliabilityPenaltyTicks: input.reliabilityPenaltyTicks,
      parkingSearchTicks: input.parkingSearchTicks,
      moneyImpedanceTicks: input.moneyCost * input.moneyWeightTicksPerCurrency,
    });
    const totalTicks = Object.values(breakdown).reduce(
      (total, value) => total + value,
      0,
    );
    if (!Number.isFinite(totalTicks))
      throw new Error("generalized travel cost must remain finite");

    return Object.freeze({
      input: Object.freeze({ ...input }),
      totalTicks,
      breakdown,
    });
  }
}

// ---- Folded from DynamicRoutingSystem.ts (TypeScript file count is frozen during the C++ migration).
export type DynamicRoutingStateInput = Readonly<{
  travelTimeTicksByCarriageway?: Readonly<Record<CarriagewayId, number>>;
  congestionPenaltyTicksByCarriageway?: Readonly<Record<CarriagewayId, number>>;
  incidentPenaltyTicksByCarriageway?: Readonly<Record<CarriagewayId, number>>;
  blockedCarriagewayIds?: readonly CarriagewayId[];
  blockedMovementIds?: readonly TurnMovementId[];
}>;

export type DynamicRoutingSnapshot = Readonly<{
  costEpoch: number;
  state: Readonly<{
    travelTimeTicksByCarriageway: Readonly<Record<CarriagewayId, number>>;
    congestionPenaltyTicksByCarriageway: Readonly<
      Record<CarriagewayId, number>
    >;
    incidentPenaltyTicksByCarriageway: Readonly<Record<CarriagewayId, number>>;
    blockedCarriagewayIds: readonly CarriagewayId[];
    blockedMovementIds: readonly TurnMovementId[];
  }>;
}>;

export type DynamicRouteOptions = Readonly<{
  permissions: VehiclePermissionMask;
  destinationAccessible: boolean;
  costKey?: string;
  carriagewayCost?: (carriagewayId: CarriagewayId) => number;
  distanceOnly?: boolean;
}>;

function canonicalRecord(
  input: Readonly<Record<string, number>> | undefined,
  label: string,
): Readonly<Record<string, number>> {
  if (
    input !== undefined &&
    (input === null || typeof input !== "object" || Array.isArray(input))
  ) {
    throw new Error(`${label} must be an object`);
  }
  const result: Record<string, number> = {};
  for (const key of Object.keys(input ?? {}).sort()) {
    if (key.length === 0) throw new Error(`${label} contains an empty id`);
    result[key] = finiteNonNegative(input?.[key], `${label}.${key}`);
  }
  return Object.freeze(result);
}

function canonicalIds(
  input: readonly string[] | undefined,
  label: string,
): readonly string[] {
  if (input !== undefined && !Array.isArray(input)) {
    throw new Error(`${label} must be an array`);
  }
  const ids = [...new Set(input ?? [])].sort();
  if (ids.some((id) => id.length === 0))
    throw new Error(`${label} contains an empty id`);
  return Object.freeze(ids);
}

function canonicalState(
  input: DynamicRoutingStateInput,
): DynamicRoutingSnapshot["state"] {
  return Object.freeze({
    travelTimeTicksByCarriageway: canonicalRecord(
      input.travelTimeTicksByCarriageway,
      "travelTimeTicksByCarriageway",
    ),
    congestionPenaltyTicksByCarriageway: canonicalRecord(
      input.congestionPenaltyTicksByCarriageway,
      "congestionPenaltyTicksByCarriageway",
    ),
    incidentPenaltyTicksByCarriageway: canonicalRecord(
      input.incidentPenaltyTicksByCarriageway,
      "incidentPenaltyTicksByCarriageway",
    ),
    blockedCarriagewayIds: canonicalIds(
      input.blockedCarriagewayIds,
      "blockedCarriagewayIds",
    ),
    blockedMovementIds: canonicalIds(
      input.blockedMovementIds,
      "blockedMovementIds",
    ),
  });
}

function stateSignature(state: DynamicRoutingSnapshot["state"]): string {
  return JSON.stringify(state);
}

export class DynamicRoutingSystem {
  private readonly pathfinding = new MovementAwarePathfindingSystem();
  private currentState = canonicalState({});
  private signature = stateSignature(this.currentState);
  private epoch = 0;
  /** In-memory only: changes whenever the state is replaced (update or restore). */
  private revision = 0;

  get stateRevision(): number {
    return this.revision;
  }

  get costEpoch(): number {
    return this.epoch;
  }

  get diagnostics(): MovementPathfindingDiagnostics {
    return this.pathfinding.diagnostics;
  }

  updateState(input: DynamicRoutingStateInput): number {
    const next = canonicalState(input);
    const nextSignature = stateSignature(next);
    if (nextSignature !== this.signature) {
      this.currentState = next;
      this.signature = nextSignature;
      this.epoch++;
      this.revision++;
    }
    return this.epoch;
  }

  /** How long a carriageway takes now, with traffic and what is in the way. */
  carriagewayTicks(id: CarriagewayId, freeFlowTicks: number): number {
    const {
      travelTimeTicksByCarriageway: travel,
      congestionPenaltyTicksByCarriageway: congestion,
      incidentPenaltyTicksByCarriageway: incident,
    } = this.currentState;
    return (
      (travel[id] ?? freeFlowTicks) +
      (congestion[id] ?? 0) +
      (incident[id] ?? 0)
    );
  }

  findRoute(
    topology: RoutingTopology,
    startJunctionId: JunctionId,
    endJunctionId: JunctionId,
    options: DynamicRouteOptions,
  ): MovementRouteResult | null {
    if (!options.destinationAccessible) return null;

    const blockedCarriageways = new Set(
      this.currentState.blockedCarriagewayIds,
    );
    const blockedMovements = new Set(this.currentState.blockedMovementIds);
    const arcCost = (arc: RoutingArc): number => {
      if (blockedCarriageways.has(arc.carriagewayId)) return Number.NaN;
      if (arc.movementId && blockedMovements.has(arc.movementId))
        return Number.NaN;

      const base = options.carriagewayCost
        ? options.carriagewayCost(arc.carriagewayId)
        : (this.currentState.travelTimeTicksByCarriageway[arc.carriagewayId] ??
            arc.traversalTicks) +
          (this.currentState.congestionPenaltyTicksByCarriageway[
            arc.carriagewayId
          ] ?? 0);
      if (!Number.isFinite(base) || base < 0) return Number.NaN;
      if (options.distanceOnly) return base;
      const incident =
        this.currentState.incidentPenaltyTicksByCarriageway[
          arc.carriagewayId
        ] ?? 0;
      return base + incident + arc.movementPenaltyTicks;
    };

    const costKey = options.carriagewayCost
      ? options.costKey === undefined
        ? undefined
        : `dynamic:${this.epoch}:${options.costKey}`
      : `dynamic:${this.epoch}`;
    return this.pathfinding.findRoute(
      topology,
      startJunctionId,
      endJunctionId,
      {
        permissions: options.permissions,
        costEpoch: this.epoch,
        ...(costKey === undefined ? {} : { costKey }),
        arcCost,
      },
    );
  }

  snapshot(): DynamicRoutingSnapshot {
    return Object.freeze({ costEpoch: this.epoch, state: this.currentState });
  }

  restore(snapshot: DynamicRoutingSnapshot): void {
    if (!Number.isSafeInteger(snapshot.costEpoch) || snapshot.costEpoch < 0) {
      throw new Error(
        "dynamic routing costEpoch must be a non-negative safe integer",
      );
    }
    const state = canonicalState(snapshot.state);
    const signature = stateSignature(state);
    this.currentState = state;
    this.signature = signature;
    this.epoch = snapshot.costEpoch;
    this.revision++;
    this.pathfinding.clearCache();
  }
}
