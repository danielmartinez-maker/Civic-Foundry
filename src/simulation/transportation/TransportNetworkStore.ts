import {
  ALL_VEHICLE_PERMISSIONS,
  VEHICLE_PERMISSION,
  type Carriageway,
  type CarriagewayId,
  type JunctionId,
  type Lane,
  type LaneId,
  type LaneOperatingState,
  type RoadSegment,
  type TransportMutationResult,
  type TransportNetworkAuthority,
  type TransportNetworkSnapshot,
  type TurnMovement,
  type TurnMovementId,
  type VehiclePermissionMask,
} from "./TransportNetworkTypes.ts";
import type { RoadType } from "../../data/roads.ts";
import type { RoadSystem } from "../../world/roads/RoadSystem.ts";
import type { EdgeTrafficMetric } from "../traffic/TrafficSystem.ts";
import {
  RoutePlanner,
  type PlannerEffect,
  type PlannerNetwork,
  type PlannerTurn,
  type RouteResult,
} from "../traffic/PathfindingSystem.ts";
import type {
  TransportationEdge,
  TransportationGraph,
} from "../traffic/TransportationGraph.ts";
import {
  type DynamicRouteOptions,
  type DynamicRoutingSnapshot,
  DynamicRoutingSystem,
  GeneralizedTravelCostSystem,
} from "./MovementAwarePathfindingSystem.ts";
import {
  IntersectionControlSystem,
  validateSignalTiming,
  type IntersectionControlSnapshot,
  type SignalTiming,
} from "../traffic/IntersectionSystem.ts";
import { buildLaneGroups } from "./LaneGroupBuilder.ts";
import {
  type LegacyAuthorityProjection,
  LEGACY_CELL_METERS,
  LegacyRoadNetworkAdapter,
} from "./LegacyRoadNetworkAdapter.ts";
import { LegacyTransportationGraphAdapter } from "./LegacyTransportationGraphAdapter.ts";
import {
  buildRoutingTopology,
  type RoutingTopology,
} from "./RoutingTopology.ts";

function requireId(value: string, label: string): void {
  if (value.length === 0) throw new Error(`${label} id must not be empty`);
}

function requireFinite(value: number, label: string): void {
  if (!Number.isFinite(value)) throw new Error(`${label} must be finite`);
}

function requireNonNegative(value: number, label: string): void {
  requireFinite(value, label);
  if (value < 0) throw new Error(`${label} must be non-negative`);
}

function requirePermissionMask(
  mask: VehiclePermissionMask,
  label: string,
): void {
  if (
    !Number.isInteger(mask) ||
    mask < 0 ||
    (mask & ~ALL_VEHICLE_PERMISSIONS) !== 0
  ) {
    throw new Error(`${label} contains invalid vehicle permissions`);
  }
}

function indexedById<T extends { id: string }>(
  items: readonly T[],
  label: string,
): Map<string, T> {
  const result = new Map<string, T>();
  for (const item of items) {
    requireId(item.id, label);
    if (result.has(item.id))
      throw new Error(`Duplicate ${label} id: ${item.id}`);
    result.set(item.id, item);
  }
  return result;
}

function requireUniqueReferences(
  values: readonly string[],
  label: string,
): void {
  if (new Set(values).size !== values.length)
    throw new Error(`${label} contains duplicate references`);
}

function compareId<T extends { id: string }>(a: T, b: T): number {
  return a.id.localeCompare(b.id);
}

function copySegment(segment: RoadSegment): RoadSegment {
  return {
    ...segment,
    carriagewayIds: [...segment.carriagewayIds].sort((a, b) =>
      a.localeCompare(b),
    ),
    ...(segment.sourceLegacyCells
      ? {
          sourceLegacyCells: [...segment.sourceLegacyCells].sort((a, b) =>
            a.localeCompare(b),
          ),
        }
      : {}),
  };
}

function copyCarriageway(
  carriageway: Carriageway,
  laneById: ReadonlyMap<string, Lane>,
): Carriageway {
  return {
    ...carriageway,
    laneIds: [...carriageway.laneIds].sort((a, b) => {
      const aLane = laneById.get(a);
      const bLane = laneById.get(b);
      if (aLane && bLane && aLane.ordinal !== bLane.ordinal)
        return aLane.ordinal - bLane.ordinal;
      return a.localeCompare(b);
    }),
  };
}

function copyMovement(
  movement: TurnMovement,
  laneById: ReadonlyMap<string, Lane>,
): TurnMovement {
  const laneOrder = (a: string, b: string): number => {
    const aLane = laneById.get(a);
    const bLane = laneById.get(b);
    if (aLane && bLane && aLane.ordinal !== bLane.ordinal)
      return aLane.ordinal - bLane.ordinal;
    return a.localeCompare(b);
  };
  return {
    ...movement,
    fromLaneIds: [...movement.fromLaneIds].sort(laneOrder),
    toLaneIds: [...movement.toLaneIds].sort(laneOrder),
  };
}

function canonicalizeAuthority(
  authority: TransportNetworkAuthority,
): TransportNetworkAuthority {
  const lanes = authority.lanes.map((lane) => ({ ...lane })).sort(compareId);
  const laneById = new Map(lanes.map((lane) => [lane.id, lane]));
  return {
    junctions: authority.junctions
      .map((junction) => ({ ...junction }))
      .sort(compareId),
    segments: authority.segments.map(copySegment).sort(compareId),
    carriageways: authority.carriageways
      .map((item) => copyCarriageway(item, laneById))
      .sort(compareId),
    lanes,
    movements: authority.movements
      .map((item) => copyMovement(item, laneById))
      .sort(compareId),
  };
}

export function validateTransportAuthority(
  authority: TransportNetworkAuthority,
): void {
  const junctions = indexedById(authority.junctions, "junction");
  const segments = indexedById(authority.segments, "segment");
  const carriageways = indexedById(authority.carriageways, "carriageway");
  const lanes = indexedById(authority.lanes, "lane");
  indexedById(authority.movements, "movement");

  for (const junction of authority.junctions) {
    requireFinite(junction.x, `Junction ${junction.id} x`);
    requireFinite(junction.y, `Junction ${junction.id} y`);
  }

  for (const segment of authority.segments) {
    if (
      !junctions.has(segment.startJunctionId) ||
      !junctions.has(segment.endJunctionId)
    ) {
      throw new Error(`Segment ${segment.id} references a missing junction`);
    }
    if (segment.startJunctionId === segment.endJunctionId) {
      throw new Error(`Segment ${segment.id} endpoints must be distinct`);
    }
    requireUniqueReferences(
      segment.carriagewayIds,
      `Segment ${segment.id} carriageways`,
    );
    requireFinite(segment.lengthMeters, `Segment ${segment.id} length`);
    if (segment.lengthMeters <= 0)
      throw new Error(`Segment ${segment.id} length must be positive`);
    requireNonNegative(segment.speedLimitKph, `Segment ${segment.id} speed`);
    requireFinite(segment.condition, `Segment ${segment.id} condition`);
    for (const carriagewayId of segment.carriagewayIds) {
      const carriageway = carriageways.get(carriagewayId);
      if (!carriageway || carriageway.segmentId !== segment.id) {
        throw new Error(
          `Segment ${segment.id} references invalid carriageway ${carriagewayId}`,
        );
      }
    }
  }

  for (const carriageway of authority.carriageways) {
    const segment = segments.get(carriageway.segmentId);
    if (!segment)
      throw new Error(
        `Carriageway ${carriageway.id} references missing segment ${carriageway.segmentId}`,
      );
    if (!segment.carriagewayIds.includes(carriageway.id)) {
      throw new Error(
        `Carriageway ${carriageway.id} is not owned by segment ${segment.id}`,
      );
    }
    const expectedFrom =
      carriageway.direction === "forward"
        ? segment.startJunctionId
        : segment.endJunctionId;
    const expectedTo =
      carriageway.direction === "forward"
        ? segment.endJunctionId
        : segment.startJunctionId;
    if (
      carriageway.fromJunctionId !== expectedFrom ||
      carriageway.toJunctionId !== expectedTo
    ) {
      throw new Error(
        `Carriageway ${carriageway.id} endpoints do not match its segment orientation`,
      );
    }
    requireUniqueReferences(
      carriageway.laneIds,
      `Carriageway ${carriageway.id} lanes`,
    );
    const ordinals = new Set<number>();
    for (const laneId of carriageway.laneIds) {
      const lane = lanes.get(laneId);
      if (!lane || lane.carriagewayId !== carriageway.id) {
        throw new Error(
          `Carriageway ${carriageway.id} references invalid lane ${laneId}`,
        );
      }
      if (ordinals.has(lane.ordinal))
        throw new Error(
          `Duplicate lane ordinal ${lane.ordinal} in carriageway ${carriageway.id}`,
        );
      ordinals.add(lane.ordinal);
    }
  }

  for (const lane of authority.lanes) {
    const carriageway = carriageways.get(lane.carriagewayId);
    if (!carriageway || !carriageway.laneIds.includes(lane.id)) {
      throw new Error(
        `Lane ${lane.id} references invalid carriageway ${lane.carriagewayId}`,
      );
    }
    if (!Number.isInteger(lane.ordinal) || lane.ordinal < 0)
      throw new Error(`Lane ${lane.id} ordinal must be a non-negative integer`);
    requirePermissionMask(lane.permissions, `Lane ${lane.id}`);
    requireNonNegative(lane.baseCapacityPerMinute, `Lane ${lane.id} capacity`);
    requireNonNegative(lane.freeFlowSpeedKph, `Lane ${lane.id} speed`);
  }

  for (const movement of authority.movements) {
    const from = carriageways.get(movement.fromCarriagewayId);
    const to = carriageways.get(movement.toCarriagewayId);
    if (!from || !to)
      throw new Error(
        `Movement ${movement.id} references a missing carriageway`,
      );
    if (!junctions.has(movement.junctionId))
      throw new Error(
        `Movement ${movement.id} references missing junction ${movement.junctionId}`,
      );
    if (from.toJunctionId !== movement.junctionId) {
      throw new Error(
        `Movement ${movement.id} incoming carriageway must terminate at junction ${movement.junctionId}`,
      );
    }
    if (to.fromJunctionId !== movement.junctionId) {
      throw new Error(
        `Movement ${movement.id} outgoing carriageway must originate at junction ${movement.junctionId}`,
      );
    }
    requireUniqueReferences(
      movement.fromLaneIds,
      `Movement ${movement.id} incoming lanes`,
    );
    requireUniqueReferences(
      movement.toLaneIds,
      `Movement ${movement.id} outgoing lanes`,
    );
    if (movement.fromLaneIds.length === 0 || movement.toLaneIds.length === 0) {
      throw new Error(
        `Movement ${movement.id} must reference incoming and outgoing lanes`,
      );
    }
    for (const laneId of movement.fromLaneIds) {
      if (!from.laneIds.includes(laneId))
        throw new Error(
          `Movement ${movement.id} incoming lane ${laneId} belongs to the wrong carriageway`,
        );
    }
    for (const laneId of movement.toLaneIds) {
      if (!to.laneIds.includes(laneId))
        throw new Error(
          `Movement ${movement.id} outgoing lane ${laneId} belongs to the wrong carriageway`,
        );
    }
    requirePermissionMask(movement.permissions, `Movement ${movement.id}`);
    requireNonNegative(
      movement.basePenaltyTicks,
      `Movement ${movement.id} penalty`,
    );
  }
}

function emptyAuthority(): TransportNetworkAuthority {
  return {
    junctions: [],
    segments: [],
    carriageways: [],
    lanes: [],
    movements: [],
  };
}

export class TransportNetworkStore {
  topologyRevision = 0;
  costEpoch = 0;
  private authority: TransportNetworkAuthority = emptyAuthority();

  replaceAuthority(
    authority: TransportNetworkAuthority,
  ): TransportMutationResult {
    try {
      validateTransportAuthority(authority);
      const candidate = canonicalizeAuthority(authority);
      if (JSON.stringify(candidate) === JSON.stringify(this.authority))
        return { ok: true, changed: false };
      this.authority = candidate;
      this.topologyRevision += 1;
      return { ok: true, changed: true };
    } catch (error) {
      return {
        ok: false,
        changed: false,
        reason: error instanceof Error ? error.message : String(error),
      };
    }
  }

  setLaneOperatingState(
    laneId: LaneId,
    state: LaneOperatingState,
  ): TransportMutationResult {
    return this.mutateLane(laneId, (lane) =>
      lane.operatingState === state ? lane : { ...lane, operatingState: state },
    );
  }

  setLanePermissions(
    laneId: LaneId,
    permissions: VehiclePermissionMask,
  ): TransportMutationResult {
    return this.mutateLane(laneId, (lane) =>
      lane.permissions === permissions ? lane : { ...lane, permissions },
    );
  }

  setMovementAllowed(
    movementId: TurnMovementId,
    allowed: boolean,
  ): TransportMutationResult {
    return this.mutateMovement(movementId, (movement) =>
      movement.allowed === allowed ? movement : { ...movement, allowed },
    );
  }

  setMovementPermissions(
    movementId: TurnMovementId,
    permissions: VehiclePermissionMask,
  ): TransportMutationResult {
    return this.mutateMovement(movementId, (movement) =>
      movement.permissions === permissions
        ? movement
        : { ...movement, permissions },
    );
  }

  advanceCostEpoch(): number {
    this.costEpoch += 1;
    return this.costEpoch;
  }

  snapshot(): TransportNetworkSnapshot {
    const copy = canonicalizeAuthority(this.authority);
    return {
      ...copy,
      topologyRevision: this.topologyRevision,
      costEpoch: this.costEpoch,
    };
  }

  restore(snapshot: TransportNetworkSnapshot): void {
    validateTransportAuthority(snapshot);
    if (
      !Number.isSafeInteger(snapshot.topologyRevision) ||
      snapshot.topologyRevision < 0
    ) {
      throw new Error("topologyRevision must be a non-negative safe integer");
    }
    if (!Number.isSafeInteger(snapshot.costEpoch) || snapshot.costEpoch < 0) {
      throw new Error("costEpoch must be a non-negative safe integer");
    }
    const authority: TransportNetworkAuthority = {
      junctions: snapshot.junctions,
      segments: snapshot.segments,
      carriageways: snapshot.carriageways,
      lanes: snapshot.lanes,
      movements: snapshot.movements,
    };
    this.authority = canonicalizeAuthority(authority);
    this.topologyRevision = snapshot.topologyRevision;
    this.costEpoch = snapshot.costEpoch;
  }

  private mutateLane(
    laneId: LaneId,
    transform: (lane: Lane) => Lane,
  ): TransportMutationResult {
    const current = this.authority.lanes.find((lane) => lane.id === laneId);
    if (!current)
      return { ok: false, changed: false, reason: `Unknown lane: ${laneId}` };
    const next = transform(current);
    if (next === current) return { ok: true, changed: false };
    return this.commitTopologyMutation({
      ...this.authority,
      lanes: this.authority.lanes.map((lane) =>
        lane.id === laneId ? next : lane,
      ),
    });
  }

  private mutateMovement(
    movementId: TurnMovementId,
    transform: (movement: TurnMovement) => TurnMovement,
  ): TransportMutationResult {
    const current = this.authority.movements.find(
      (movement) => movement.id === movementId,
    );
    if (!current)
      return {
        ok: false,
        changed: false,
        reason: `Unknown movement: ${movementId}`,
      };
    const next = transform(current);
    if (next === current) return { ok: true, changed: false };
    return this.commitTopologyMutation({
      ...this.authority,
      movements: this.authority.movements.map((movement) =>
        movement.id === movementId ? next : movement,
      ),
    });
  }

  private commitTopologyMutation(
    authority: TransportNetworkAuthority,
  ): TransportMutationResult {
    try {
      validateTransportAuthority(authority);
      this.authority = canonicalizeAuthority(authority);
      this.topologyRevision += 1;
      return { ok: true, changed: true };
    } catch (error) {
      return {
        ok: false,
        changed: false,
        reason: error instanceof Error ? error.message : String(error),
      };
    }
  }
}

// ---- Folded from ParkingAuthoritySystem.ts (TypeScript file count is frozen during the C++ migration).
export type CurbRegulation =
  "none" | "metered" | "loading" | "permit" | "no-parking" | "time-limited";

/** Every regulation the parking inventory can carry, in canonical order. */
export const CURB_REGULATIONS: readonly CurbRegulation[] = Object.freeze([
  "none",
  "metered",
  "loading",
  "permit",
  "no-parking",
  "time-limited",
]);

export function isCurbRegulation(value: unknown): value is CurbRegulation {
  return (
    typeof value === "string" &&
    (CURB_REGULATIONS as readonly string[]).includes(value)
  );
}

/**
 * A player-set curb regulation for one street segment. The segment id is the
 * inspected road cell's stable key (`"x,y"`, the legacy projection's
 * `sourceLegacyCell`): curb spaces are derived per frontage cell, so the cell
 * stretch in front of a building is the segment a curb override governs.
 */
export type CurbRegulationOverride = Readonly<{
  segmentId: string;
  regulation: CurbRegulation;
}>;

export type ParkingFacility = Readonly<{
  id: string;
  destinationId: string;
  capacity: number;
  occupied: number;
  legal: boolean;
  pricePerTrip: number;
  baseSearchTicks: number;
  curbRegulation: CurbRegulation;
}>;

export type ParkingReservation = Readonly<{
  vehicleId: string;
  facilityId: string;
  /** Tick at which a parked (arrived) vehicle vacates its space; absent while en route. */
  releaseTick?: number;
}>;

export type ParkingAuthoritySnapshot = Readonly<{
  facilities: readonly ParkingFacility[];
  reservations: readonly ParkingReservation[];
  /** Citywide multiplier on priced managed parking (meters, lots, garages); absent = 1. */
  meterRateMultiplier?: number;
  /** Player-set per-segment curb regulations; absent when none are set. */
  curbRegulationOverrides?: readonly CurbRegulationOverride[];
}>;

const FREIGHT_LOADING_DWELL_TICKS = 12;

export const PARKING_METER_RATE_RANGE = Object.freeze({ min: 0, max: 4 });

export type ParkingDestinationState = Readonly<{
  capacity: number;
  occupied: number;
  available: number;
  legalCapacity: number;
  pricePerTrip: number;
  searchPenaltyTicks: number;
  curbRegulations: readonly CurbRegulation[];
}>;

function safeCount(value: number, label: string): number {
  if (!Number.isSafeInteger(value) || value < 0) {
    throw new Error(`${label} must be a non-negative safe integer`);
  }
  return value;
}

function finiteNonNegative(value: number, label: string): number {
  if (!Number.isFinite(value) || value < 0) {
    throw new Error(`${label} must be finite and non-negative`);
  }
  return value;
}

function canonicalFacility(input: ParkingFacility): ParkingFacility {
  if (input.id.length === 0)
    throw new Error("parking facility id must be non-empty");
  if (input.destinationId.length === 0)
    throw new Error("parking destinationId must be non-empty");
  const capacity = safeCount(input.capacity, "parking capacity");
  const occupied = safeCount(input.occupied, "parking occupancy");
  if (occupied > capacity)
    throw new Error("parking occupancy cannot exceed capacity");
  if (!isCurbRegulation(input.curbRegulation))
    throw new Error(`unknown curb regulation: ${String(input.curbRegulation)}`);
  return Object.freeze({
    ...input,
    capacity,
    occupied,
    pricePerTrip: finiteNonNegative(input.pricePerTrip, "parking pricePerTrip"),
    baseSearchTicks: finiteNonNegative(
      input.baseSearchTicks,
      "parking baseSearchTicks",
    ),
  });
}

function sameFacility(
  a: ParkingFacility | undefined,
  b: ParkingFacility,
): boolean {
  return (
    a !== undefined &&
    a.destinationId === b.destinationId &&
    a.capacity === b.capacity &&
    a.occupied === b.occupied &&
    a.legal === b.legal &&
    a.pricePerTrip === b.pricePerTrip &&
    a.baseSearchTicks === b.baseSearchTicks &&
    a.curbRegulation === b.curbRegulation
  );
}

export type ParkingInventoryBuilding = Readonly<{
  id: string;
  zone: "residential" | "commercial" | "industrial";
  intensity: "low" | "medium" | "high";
  residentCapacity: number;
  jobCapacity: number;
  /** Adjacent road cells that allow curbside parking (local/collector). */
  curbFrontageCells: number;
  /**
   * Player-set curb regulation per frontage cell, aligned with the counted
   * frontage cells (the live core passes them in its cardinal-offset order).
   * An absent entry uses the derived default regulation for this building.
   * When present, the list defines the frontage cells.
   */
  curbFrontageRegulations?: readonly (CurbRegulation | undefined)[];
  /**
   * True for retail destinations (the shop typology): their curb is metered
   * even at low intensity. Absent, low-intensity commercial counts as retail
   * (the only low commercial definition); the live core passes the typology
   * answer explicitly.
   */
  retail?: boolean;
}>;

export const MANAGED_PARKING_PREFIX = "inv:";

const OFF_STREET_RATIO = Object.freeze({ low: 0.6, medium: 0.3, high: 0.12 });
// Maintainer decision (3R parking): no off-street lot is free. Low lots charge
// the medium lot's base rate per trip; medium and garage rates are unchanged.
const OFF_STREET_PRICE = Object.freeze({ low: 1, medium: 1, high: 4 });
const OFF_STREET_SEARCH = Object.freeze({ low: 1, medium: 2, high: 1 });

/** Price of one curb trip under a regulation, before the citywide meter rate. */
function curbPricePerTrip(
  regulation: CurbRegulation,
  intensity: ParkingInventoryBuilding["intensity"],
): number {
  return regulation === "metered"
    ? intensity === "high"
      ? 3
      : 1.5
    : regulation === "permit"
      ? 0.5
      : 0;
}

/**
 * Derives the explicit 3R.6 parking inventory for one building: curb spaces
 * along its parking-legal frontage plus an off-street lot (low/medium
 * intensity) or structured garage (high intensity). Denser buildings supply
 * fewer, pricier spaces per trip end, so scarcity concentrates downtown.
 */
export function deriveParkingFacilities(
  building: ParkingInventoryBuilding,
  meterRateMultiplier = 1,
): ParkingFacility[] {
  const facilities: ParkingFacility[] = [];
  const frontageRegulations =
    building.curbFrontageRegulations ??
    Array.from(
      { length: Math.max(0, Math.floor(building.curbFrontageCells)) },
      () => undefined,
    );
  if (frontageRegulations.length > 0) {
    const commercial = building.zone === "commercial";
    // Retail (shop) destinations meter their curb at every intensity, so a
    // mall shopper always pays; other low commercial curb stays unregulated.
    const retail =
      building.retail ?? (commercial && building.intensity === "low");
    const regulation: CurbRegulation =
      commercial && (building.intensity !== "low" || retail)
        ? "metered"
        : building.zone === "industrial"
          ? "time-limited"
          : building.zone === "residential" && building.intensity === "high"
            ? "permit"
            : "none";
    // Group frontage cells by effective regulation (player override where one
    // is set for that segment, otherwise this building's derived default), so
    // a segment override reprices only its own spaces. Uniform frontage keeps
    // the single historical aggregate facility and its id.
    const groups = new Map<CurbRegulation, number>();
    for (const override of frontageRegulations) {
      const effective = override ?? regulation;
      groups.set(effective, (groups.get(effective) ?? 0) + 1);
    }
    const entries = [...groups.entries()];
    for (const [effective, cells] of entries) {
      facilities.push({
        id:
          entries.length === 1
            ? `${MANAGED_PARKING_PREFIX}curb:${building.id}`
            : `${MANAGED_PARKING_PREFIX}curb:${building.id}#${effective}`,
        destinationId: building.id,
        capacity: cells * 2,
        occupied: 0,
        legal: true,
        pricePerTrip:
          curbPricePerTrip(effective, building.intensity) * meterRateMultiplier,
        baseSearchTicks: 6,
        curbRegulation: effective,
      });
    }
  }
  const demandBasis = building.residentCapacity * 0.5 + building.jobCapacity;
  const offStreet = Math.round(
    demandBasis * OFF_STREET_RATIO[building.intensity],
  );
  if (offStreet > 0) {
    facilities.push({
      id: `${MANAGED_PARKING_PREFIX}${building.intensity === "high" ? "garage" : "lot"}:${building.id}`,
      destinationId: building.id,
      capacity: offStreet,
      occupied: 0,
      legal: true,
      pricePerTrip: OFF_STREET_PRICE[building.intensity] * meterRateMultiplier,
      baseSearchTicks: OFF_STREET_SEARCH[building.intensity],
      curbRegulation: "none",
    });
  }
  return facilities;
}

export class ParkingAuthoritySystem {
  private readonly facilities = new Map<string, ParkingFacility>();
  private readonly reservationByVehicle = new Map<string, string>();
  private readonly releaseTickByVehicle = new Map<string, number>();
  private readonly facilityCountByDestination = new Map<string, number>();
  private readonly loadingFacilityIdsByDestination = new Map<
    string,
    Set<string>
  >();
  private meterRate = 1;
  private readonly curbOverrides = new Map<string, CurbRegulation>();

  get meterRateMultiplier(): number {
    return this.meterRate;
  }

  setMeterRateMultiplier(multiplier: number): void {
    if (
      !Number.isFinite(multiplier) ||
      multiplier < PARKING_METER_RATE_RANGE.min ||
      multiplier > PARKING_METER_RATE_RANGE.max
    )
      throw new Error(
        `parking meter rate must be between ${PARKING_METER_RATE_RANGE.min} and ${PARKING_METER_RATE_RANGE.max}`,
      );
    this.meterRate = multiplier;
  }

  /**
   * Sets (or with `null`, clears) the player curb regulation for one street
   * segment. Owned here because the parking inventory is the only consumer;
   * the live core syncs the managed inventory after a successful set, so the
   * override reaches destination prices and reservations through the
   * existing facilities, never around them.
   */
  setCurbRegulationOverride(
    segmentId: string,
    regulation: CurbRegulation | null,
  ): void {
    if (typeof segmentId !== "string" || segmentId.length === 0)
      throw new Error(
        "parking curb override segmentId must be a non-empty string",
      );
    if (regulation === null) {
      this.curbOverrides.delete(segmentId);
      return;
    }
    if (!isCurbRegulation(regulation))
      throw new Error(`unknown curb regulation: ${String(regulation)}`);
    this.curbOverrides.set(segmentId, regulation);
  }

  curbRegulationOverride(segmentId: string): CurbRegulation | undefined {
    return this.curbOverrides.get(segmentId);
  }

  curbRegulationOverrides(): readonly CurbRegulationOverride[] {
    return Object.freeze(
      [...this.curbOverrides.entries()]
        .map(([segmentId, regulation]) =>
          Object.freeze({ segmentId, regulation }),
        )
        .sort((a, b) => a.segmentId.localeCompare(b.segmentId)),
    );
  }

  /** Drops overrides for segments that no longer carry curb parking. */
  purgeCurbRegulationOverrides(validSegmentIds: ReadonlySet<string>): number {
    let purged = 0;
    for (const segmentId of [...this.curbOverrides.keys()]) {
      if (validSegmentIds.has(segmentId)) continue;
      this.curbOverrides.delete(segmentId);
      purged++;
    }
    return purged;
  }

  hasDestination(destinationId: string): boolean {
    return (this.facilityCountByDestination.get(destinationId) ?? 0) > 0;
  }

  /** Marks an arrived vehicle as parked until `releaseTick`. */
  scheduleRelease(vehicleId: string, releaseTick: number): boolean {
    if (!this.reservationByVehicle.has(vehicleId)) return false;
    this.releaseTickByVehicle.set(
      vehicleId,
      safeCount(releaseTick, "parking releaseTick"),
    );
    return true;
  }

  isParked(vehicleId: string): boolean {
    return this.releaseTickByVehicle.has(vehicleId);
  }

  /** Releases every parked vehicle whose dwell has ended; returns the count. */
  releaseDue(tick: number): number {
    const due = [...this.releaseTickByVehicle.entries()]
      .filter(([, releaseTick]) => releaseTick <= tick)
      .map(([vehicleId]) => vehicleId)
      .sort();
    for (const vehicleId of due) this.release(vehicleId);
    return due.length;
  }

  reservedVehicleIds(): readonly string[] {
    return Object.freeze([...this.reservationByVehicle.keys()].sort());
  }

  /**
   * Reconciles every facility whose id starts with `prefix` against `desired`.
   * Occupancy of managed facilities is owned by reservations; capacity never
   * drops below the spaces currently held. A vanished facility that still
   * holds vehicles becomes illegal (no new arrivals) until they leave.
   */
  syncManaged(prefix: string, desired: readonly ParkingFacility[]): number {
    const held = new Map<string, number>();
    for (const facilityId of this.reservationByVehicle.values())
      held.set(facilityId, (held.get(facilityId) ?? 0) + 1);
    let changes = 0;
    const wanted = new Set<string>();
    for (const input of desired) {
      if (!input.id.startsWith(prefix))
        throw new Error(`managed parking id must start with ${prefix}`);
      wanted.add(input.id);
      const occupied = held.get(input.id) ?? 0;
      const next = canonicalFacility({
        ...input,
        occupied,
        capacity: Math.max(input.capacity, occupied),
      });
      if (!sameFacility(this.facilities.get(next.id), next)) {
        this.setFacility(next);
        changes++;
      }
    }
    for (const facility of [...this.facilities.values()]) {
      if (!facility.id.startsWith(prefix) || wanted.has(facility.id)) continue;
      const occupied = held.get(facility.id) ?? 0;
      if (occupied === 0) {
        this.deleteFacility(facility.id);
        changes++;
        continue;
      }
      const retired = canonicalFacility({
        ...facility,
        legal: false,
        capacity: occupied,
        occupied,
      });
      if (!sameFacility(facility, retired)) {
        this.setFacility(retired);
        changes++;
      }
    }
    return changes;
  }

  private setFacility(facility: ParkingFacility): void {
    const previous = this.facilities.get(facility.id);
    if (previous) {
      this.untrackDestination(previous.destinationId);
      this.untrackLoadingFacility(previous);
    }
    this.facilities.set(facility.id, facility);
    if (facility.legal && facility.curbRegulation === "loading") {
      const ids =
        this.loadingFacilityIdsByDestination.get(facility.destinationId) ??
        new Set<string>();
      ids.add(facility.id);
      this.loadingFacilityIdsByDestination.set(facility.destinationId, ids);
    }
    this.facilityCountByDestination.set(
      facility.destinationId,
      (this.facilityCountByDestination.get(facility.destinationId) ?? 0) + 1,
    );
  }

  private deleteFacility(facilityId: string): boolean {
    const previous = this.facilities.get(facilityId);
    if (!previous) return false;
    this.facilities.delete(facilityId);
    this.untrackDestination(previous.destinationId);
    this.untrackLoadingFacility(previous);
    return true;
  }

  private untrackLoadingFacility(facility: ParkingFacility): void {
    const ids = this.loadingFacilityIdsByDestination.get(
      facility.destinationId,
    );
    ids?.delete(facility.id);
    if (ids?.size === 0)
      this.loadingFacilityIdsByDestination.delete(facility.destinationId);
  }

  private untrackDestination(destinationId: string): void {
    const count = (this.facilityCountByDestination.get(destinationId) ?? 0) - 1;
    if (count > 0) this.facilityCountByDestination.set(destinationId, count);
    else this.facilityCountByDestination.delete(destinationId);
  }

  upsert(facility: ParkingFacility): void {
    const canonical = canonicalFacility(facility);
    const reservationCount = [...this.reservationByVehicle.values()].filter(
      (facilityId) => facilityId === canonical.id,
    ).length;
    if (reservationCount > canonical.occupied) {
      throw new Error(
        "parking occupancy cannot drop below active reservations",
      );
    }
    this.setFacility(canonical);
  }

  remove(facilityId: string): boolean {
    if ([...this.reservationByVehicle.values()].includes(facilityId))
      return false;
    return this.deleteFacility(facilityId);
  }

  reserve(destinationId: string, vehicleId: string): string | null {
    if (vehicleId.length === 0)
      throw new Error("parking vehicleId must be non-empty");
    if (this.reservationByVehicle.has(vehicleId))
      return this.reservationByVehicle.get(vehicleId) ?? null;

    const candidates = [...this.facilities.values()]
      .filter(
        (facility) =>
          facility.destinationId === destinationId &&
          facility.legal &&
          facility.curbRegulation !== "no-parking" &&
          facility.curbRegulation !== "loading" &&
          facility.occupied < facility.capacity,
      )
      .sort(
        (a, b) =>
          a.pricePerTrip - b.pricePerTrip ||
          a.baseSearchTicks - b.baseSearchTicks ||
          a.id.localeCompare(b.id),
      );
    const selected = candidates[0];
    if (!selected) return null;

    this.facilities.set(
      selected.id,
      Object.freeze({ ...selected, occupied: selected.occupied + 1 }),
    );
    this.reservationByVehicle.set(vehicleId, selected.id);
    return selected.id;
  }

  /** Firm-side bays use the same occupancy and expiry ledger as private parking. */
  tryLoadFreight(
    destinationId: string,
    vehicleId: string,
    tick: number,
  ): "no-bay" | "full" | "loaded" {
    if (vehicleId.length === 0)
      throw new Error("freight vehicleId must be non-empty");
    safeCount(tick, "freight loading tick");
    const releaseTick = safeCount(
      tick + FREIGHT_LOADING_DWELL_TICKS,
      "freight loading releaseTick",
    );
    if (this.reservationByVehicle.has(vehicleId)) return "loaded";
    const bayIds = this.loadingFacilityIdsByDestination.get(destinationId);
    if (!bayIds?.size) return "no-bay";
    let selected: ParkingFacility | undefined;
    for (const id of bayIds) {
      const facility = this.facilities.get(id);
      if (
        facility &&
        facility.occupied < facility.capacity &&
        (!selected || facility.id.localeCompare(selected.id) < 0)
      )
        selected = facility;
    }
    if (!selected) return "full";
    this.facilities.set(
      selected.id,
      Object.freeze({ ...selected, occupied: selected.occupied + 1 }),
    );
    this.reservationByVehicle.set(vehicleId, selected.id);
    this.scheduleRelease(vehicleId, releaseTick);
    return "loaded";
  }

  release(vehicleId: string): boolean {
    const facilityId = this.reservationByVehicle.get(vehicleId);
    if (!facilityId) return false;
    const facility = this.facilities.get(facilityId);
    if (!facility || facility.occupied <= 0) {
      throw new Error("parking reservation references invalid occupancy");
    }
    this.facilities.set(
      facility.id,
      Object.freeze({ ...facility, occupied: facility.occupied - 1 }),
    );
    this.reservationByVehicle.delete(vehicleId);
    this.releaseTickByVehicle.delete(vehicleId);
    return true;
  }

  destinationState(destinationId: string): ParkingDestinationState {
    const matching = [...this.facilities.values()]
      .filter((facility) => facility.destinationId === destinationId)
      .sort((a, b) => a.id.localeCompare(b.id));
    const legal = matching.filter(
      (facility) =>
        facility.legal &&
        facility.curbRegulation !== "no-parking" &&
        facility.curbRegulation !== "loading",
    );
    const capacity = matching.reduce(
      (total, facility) => total + facility.capacity,
      0,
    );
    const occupied = matching.reduce(
      (total, facility) => total + facility.occupied,
      0,
    );
    const legalCapacity = legal.reduce(
      (total, facility) => total + facility.capacity,
      0,
    );
    const legalOccupied = legal.reduce(
      (total, facility) => total + facility.occupied,
      0,
    );
    const available = Math.max(0, legalCapacity - legalOccupied);
    const pricePerTrip =
      legal.length > 0
        ? Math.min(...legal.map((facility) => facility.pricePerTrip))
        : 0;
    const baseSearchTicks =
      legalCapacity > 0
        ? legal.reduce(
            (total, facility) =>
              total + facility.baseSearchTicks * facility.capacity,
            0,
          ) / legalCapacity
        : 0;
    const occupancyRatio =
      legalCapacity > 0 ? legalOccupied / legalCapacity : 1;
    const searchPenaltyTicks = baseSearchTicks * (1 + occupancyRatio * 2);
    const curbRegulations = Object.freeze(
      [...new Set(legal.map((facility) => facility.curbRegulation))].sort(),
    );

    return Object.freeze({
      capacity,
      occupied,
      available,
      legalCapacity,
      pricePerTrip,
      searchPenaltyTicks,
      curbRegulations,
    });
  }

  snapshot(): ParkingAuthoritySnapshot {
    return Object.freeze({
      ...(this.meterRate === 1 ? {} : { meterRateMultiplier: this.meterRate }),
      ...(this.curbOverrides.size === 0
        ? {}
        : { curbRegulationOverrides: this.curbRegulationOverrides() }),
      facilities: Object.freeze(
        [...this.facilities.values()].sort((a, b) => a.id.localeCompare(b.id)),
      ),
      reservations: Object.freeze(
        [...this.reservationByVehicle.entries()]
          .map(([vehicleId, facilityId]) => {
            const releaseTick = this.releaseTickByVehicle.get(vehicleId);
            return Object.freeze(
              releaseTick === undefined
                ? { vehicleId, facilityId }
                : { vehicleId, facilityId, releaseTick },
            );
          })
          .sort((a, b) => a.vehicleId.localeCompare(b.vehicleId)),
      ),
    });
  }

  restore(snapshot: ParkingAuthoritySnapshot): void {
    const facilities = new Map<string, ParkingFacility>();
    for (const facility of snapshot.facilities) {
      const canonical = canonicalFacility(facility);
      if (facilities.has(canonical.id))
        throw new Error(`duplicate parking facility id: ${canonical.id}`);
      facilities.set(canonical.id, canonical);
    }
    const reservations = new Map<string, string>();
    const reservationCounts = new Map<string, number>();
    const releaseTicks = new Map<string, number>();
    for (const reservation of snapshot.reservations) {
      if (reservation.vehicleId.length === 0)
        throw new Error("parking reservation vehicleId must be non-empty");
      if (reservations.has(reservation.vehicleId)) {
        throw new Error(
          `duplicate parking reservation vehicle: ${reservation.vehicleId}`,
        );
      }
      if (!facilities.has(reservation.facilityId)) {
        throw new Error(
          `parking reservation references unknown facility: ${reservation.facilityId}`,
        );
      }
      reservations.set(reservation.vehicleId, reservation.facilityId);
      if (reservation.releaseTick !== undefined)
        releaseTicks.set(
          reservation.vehicleId,
          safeCount(reservation.releaseTick, "parking releaseTick"),
        );
      reservationCounts.set(
        reservation.facilityId,
        (reservationCounts.get(reservation.facilityId) ?? 0) + 1,
      );
    }
    for (const [facilityId, count] of reservationCounts) {
      const facility = facilities.get(facilityId);
      if (!facility || count > facility.occupied) {
        throw new Error("parking snapshot reservations exceed occupancy");
      }
    }
    // Validate the meter rate before swapping any state in (the setter
    // throws on an out-of-range rate, and a failed restore must be atomic).
    let meterRate = 1;
    if (snapshot.meterRateMultiplier !== undefined) {
      const multiplier = snapshot.meterRateMultiplier;
      if (
        !Number.isFinite(multiplier) ||
        multiplier < PARKING_METER_RATE_RANGE.min ||
        multiplier > PARKING_METER_RATE_RANGE.max
      )
        throw new Error(
          `parking meter rate must be between ${PARKING_METER_RATE_RANGE.min} and ${PARKING_METER_RATE_RANGE.max}`,
        );
      meterRate = multiplier;
    }
    // Validate curb overrides before swapping any state in (atomic restore).
    // Only an absent field means no overrides: a present non-array is corrupt.
    const curbOverrides = new Map<string, CurbRegulation>();
    const rawOverrides: unknown = snapshot.curbRegulationOverrides;
    if (rawOverrides !== undefined && !Array.isArray(rawOverrides))
      throw new Error("parking curbRegulationOverrides must be an array");
    for (const entry of rawOverrides ?? []) {
      if (typeof entry !== "object" || entry === null || Array.isArray(entry))
        throw new Error("parking curb override entry must be an object");
      const { segmentId, regulation } = entry as {
        segmentId?: unknown;
        regulation?: unknown;
      };
      if (typeof segmentId !== "string" || segmentId.length === 0)
        throw new Error(
          "parking curb override segmentId must be a non-empty string",
        );
      if (!isCurbRegulation(regulation))
        throw new Error(`unknown curb regulation: ${String(regulation)}`);
      if (curbOverrides.has(segmentId))
        throw new Error(
          `duplicate parking curb override for segment: ${segmentId}`,
        );
      curbOverrides.set(segmentId, regulation);
    }

    this.facilities.clear();
    this.facilityCountByDestination.clear();
    this.loadingFacilityIdsByDestination.clear();
    for (const facility of facilities.values()) this.setFacility(facility);
    this.reservationByVehicle.clear();
    for (const [vehicleId, facilityId] of reservations) {
      this.reservationByVehicle.set(vehicleId, facilityId);
    }
    this.releaseTickByVehicle.clear();
    for (const [vehicleId, releaseTick] of releaseTicks)
      this.releaseTickByVehicle.set(vehicleId, releaseTick);
    this.meterRate = meterRate;
    this.curbOverrides.clear();
    for (const [segmentId, regulation] of curbOverrides)
      this.curbOverrides.set(segmentId, regulation);
  }
}

// ---- Folded from TransportationIncidentSystem.ts (TypeScript file count is frozen during the C++ migration).
export type TransportationIncidentKind =
  "crash" | "breakdown" | "closure" | "hazard";
export type TransportationResponseKind =
  "police" | "fire" | "medical" | "road-service" | "none";

export type TransportationIncident = Readonly<{
  id: string;
  kind: TransportationIncidentKind;
  segmentId: string;
  laneIds: readonly string[];
  startTick: number;
  endTick: number;
  capacityMultiplier: number;
  traversalPenaltyTicks: number;
  requiredResponse: TransportationResponseKind;
}>;

export const ROAD_WORK_ZONE = Object.freeze({
  minimumTicks: 10,
  maximumTicks: 120,
  maximumActive: 8,
  capacityMultiplier: 0.6,
  traversalPenaltyTicks: 8,
});
const roadWorksId = (segmentId: string): string => `road-works:${segmentId}`;
function isPlayerRoadWorks(incident: TransportationIncident): boolean {
  return (
    incident.kind === "closure" &&
    incident.id === roadWorksId(incident.segmentId)
  );
}

export type TransportationIncidentSnapshot = Readonly<{
  currentTick: number;
  incidents: readonly TransportationIncident[];
}>;

export type TransportationIncidentEffects = Readonly<{
  capacityMultiplier: number;
  closedLaneIds: readonly string[];
  traversalPenaltyTicks: number;
}>;

export type TransportationServiceRequest = Readonly<{
  incidentId: string;
  requiredResponse: Exclude<TransportationResponseKind, "none">;
}>;

function safeTick(value: number, label: string): number {
  if (!Number.isSafeInteger(value) || value < 0) {
    throw new Error(`${label} must be a non-negative safe integer`);
  }
  return value;
}

function canonicalIncident(
  input: TransportationIncident,
): TransportationIncident {
  if (input.id.length === 0) throw new Error("incident id must be non-empty");
  if (input.segmentId.length === 0)
    throw new Error("incident segmentId must be non-empty");
  const startTick = safeTick(input.startTick, "incident startTick");
  const endTick = safeTick(input.endTick, "incident endTick");
  if (endTick <= startTick)
    throw new Error("incident endTick must be greater than startTick");
  if (
    !Number.isFinite(input.capacityMultiplier) ||
    input.capacityMultiplier < 0 ||
    input.capacityMultiplier > 1
  ) {
    throw new Error(
      "incident capacityMultiplier must be finite and between 0 and 1",
    );
  }
  if (
    !Number.isFinite(input.traversalPenaltyTicks) ||
    input.traversalPenaltyTicks < 0
  ) {
    throw new Error(
      "incident traversalPenaltyTicks must be finite and non-negative",
    );
  }
  const laneIds = [...new Set(input.laneIds)].sort();
  if (laneIds.some((id) => id.length === 0))
    throw new Error("incident lane ids must be non-empty");

  return Object.freeze({
    ...input,
    laneIds: Object.freeze(laneIds),
    startTick,
    endTick,
  });
}

/**
 * Reconciles incidents whose segment or lane no longer exists, in sorted
 * incident id order. Incidents active at `currentTick` are ended by moving
 * their endTick to `currentTick` (they stay in history). Incidents that have
 * not started yet (`startTick > currentTick`) are removed entirely: they
 * never happened, so they do not belong in history, and leaving them would
 * let them become active later with a dangling reference. Ended incidents
 * are returned unchanged and stay in history (they are only persisted and
 * read for statistics, never for routing). The end is `startTick + 1` when
 * the incident starts at `currentTick`, because zero-length windows
 * (endTick <= startTick) are not representable; such an incident becomes
 * inactive on the next tick advance, before the next invariant check.
 * Shared by the live runtime (on network rebuild) and save restore (old
 * saves written before incidents were reconciled).
 */
export function endActiveIncidentsWithMissingReferences(
  incidents: readonly TransportationIncident[],
  currentTick: number,
  validSegmentIds: ReadonlySet<string>,
  validLaneIds: ReadonlySet<string>,
): readonly TransportationIncident[] {
  const tick = safeTick(currentTick, "incident currentTick");
  const sorted = [...incidents].sort((a, b) => a.id.localeCompare(b.id));
  const reconciled: TransportationIncident[] = [];
  for (const incident of sorted) {
    const missing =
      !validSegmentIds.has(incident.segmentId) ||
      incident.laneIds.some((laneId) => !validLaneIds.has(laneId));
    if (!missing) {
      reconciled.push(incident);
      continue;
    }
    const isActive = incident.startTick <= tick && tick < incident.endTick;
    if (isActive) {
      // A player's temporary work zone is invalid immediately when the link
      // disappears, even if it was set earlier in this very tick.
      if (isPlayerRoadWorks(incident)) continue;
      reconciled.push(
        canonicalIncident({
          ...incident,
          endTick: Math.max(tick, incident.startTick + 1),
        }),
      );
      continue;
    }
    if (incident.startTick > tick) {
      // Validate before dropping so a malformed scheduled incident is still
      // rejected on restore instead of being silently forgiven.
      canonicalIncident(incident);
      continue;
    }
    // Ended incident: retained as history even though its road is gone.
    reconciled.push(incident);
  }
  return Object.freeze(reconciled);
}

const NO_INCIDENT_EFFECTS: TransportationIncidentEffects = Object.freeze({
  capacityMultiplier: 1,
  closedLaneIds: Object.freeze([]),
  traversalPenaltyTicks: 0,
});

export class TransportationIncidentSystem {
  private readonly incidents = new Map<string, TransportationIncident>();
  private currentTick = 0;
  /** Bumped on every incident mutation; keys the per-tick active/effects cache. */
  private version = 0;
  private cache:
    | {
        tick: number;
        version: number;
        active: readonly TransportationIncident[];
        effects: Map<string, TransportationIncidentEffects>;
        capacityBySegment: Readonly<Record<string, number>>;
      }
    | undefined;

  upsert(incident: TransportationIncident): void {
    const canonical = canonicalIncident(incident);
    this.incidents.set(canonical.id, canonical);
    this.version++;
  }

  remove(incidentId: string): boolean {
    const removed = this.incidents.delete(incidentId);
    if (removed) this.version++;
    return removed;
  }

  /**
   * 3R.7: a responder has arrived at the crash roadway and finished clearing
   * it on scene, so the incident's disruption ends earlier than its unstopped
   * duration. Only ever shortens: a later endTick, a missing incident, or an
   * end at/before the start tick (clamped to start + 1, the smallest
   * representable window) leaves the incident unchanged. Returns true when
   * the incident was shortened.
   */
  shortenIncident(incidentId: string, endTick: number): boolean {
    const tick = safeTick(endTick, "incident shortened endTick");
    const incident = this.incidents.get(incidentId);
    if (!incident) return false;
    const shortenedEndTick = Math.max(tick, incident.startTick + 1);
    if (shortenedEndTick >= incident.endTick) return false;
    this.incidents.set(
      incidentId,
      canonicalIncident({ ...incident, endTick: shortenedEndTick }),
    );
    this.version++;
    return true;
  }

  private activeView(): NonNullable<TransportationIncidentSystem["cache"]> {
    const cached = this.cache;
    if (
      cached &&
      cached.tick === this.currentTick &&
      cached.version === this.version
    )
      return cached;
    const active = Object.freeze(
      [...this.incidents.values()]
        .filter(
          (incident) =>
            incident.startTick <= this.currentTick &&
            this.currentTick < incident.endTick,
        )
        .sort((a, b) => a.id.localeCompare(b.id)),
    );
    const grouped = new Map<string, TransportationIncident[]>();
    for (const incident of active) {
      const list = grouped.get(incident.segmentId);
      if (list) list.push(incident);
      else grouped.set(incident.segmentId, [incident]);
    }
    const effects = new Map<string, TransportationIncidentEffects>();
    for (const [segmentId, matching] of grouped) {
      let capacityMultiplier = 1;
      let traversalPenaltyTicks = 0;
      const closedLaneIds = new Set<string>();
      for (const incident of matching) {
        capacityMultiplier *= incident.capacityMultiplier;
        traversalPenaltyTicks += incident.traversalPenaltyTicks;
        for (const laneId of incident.laneIds) closedLaneIds.add(laneId);
      }
      effects.set(
        segmentId,
        Object.freeze({
          capacityMultiplier,
          closedLaneIds: Object.freeze([...closedLaneIds].sort()),
          traversalPenaltyTicks,
        }),
      );
    }
    this.cache = {
      tick: this.currentTick,
      version: this.version,
      active,
      effects,
      capacityBySegment:
        grouped.size === 0
          ? NO_CAPACITY_REDUCTION
          : Object.freeze(
              Object.fromEntries(
                [...effects].map(([id, effect]) => [
                  id,
                  effect.capacityMultiplier,
                ]),
              ),
            ),
    };
    return this.cache;
  }

  /**
   * Ends active incidents whose segment or lane no longer exists (network
   * rebuild), keeping them in history to age out through prune(), and removes
   * not-yet-started incidents with a missing segment or lane entirely.
   * Removals are applied in sorted incident id order. Returns the ids of the
   * incidents that were ended or removed.
   */
  endActiveWithMissingReferences(
    validSegmentIds: ReadonlySet<string>,
    validLaneIds: ReadonlySet<string>,
  ): readonly string[] {
    const sorted = [...this.incidents.values()].sort((a, b) =>
      a.id.localeCompare(b.id),
    );
    const reconciled = endActiveIncidentsWithMissingReferences(
      sorted,
      this.currentTick,
      validSegmentIds,
      validLaneIds,
    );
    const reconciledById = new Map(
      reconciled.map((incident) => [incident.id, incident]),
    );
    const reconciledIds: string[] = [];
    for (const incident of sorted) {
      const next = reconciledById.get(incident.id);
      if (!next) {
        this.incidents.delete(incident.id);
        reconciledIds.push(incident.id);
        continue;
      }
      if (next === this.incidents.get(incident.id)) continue;
      this.incidents.set(incident.id, next);
      reconciledIds.push(incident.id);
    }
    if (reconciledIds.length > 0) this.version++;
    return Object.freeze(reconciledIds);
  }

  workZoneEndTick(segmentId: string, tick: number): number | null {
    const incident = this.incidents.get(roadWorksId(segmentId));
    return incident &&
      isPlayerRoadWorks(incident) &&
      incident.startTick <= tick &&
      tick < incident.endTick
      ? incident.endTick
      : null;
  }

  capacityMultipliers(): Readonly<Record<string, number>> {
    return this.activeView().capacityBySegment;
  }

  /** Retain a bounded recent window for generated crashes and player work zones. */
  prune(beforeTick: number): number {
    let removed = 0;
    for (const [id, incident] of [...this.incidents.entries()]) {
      if (
        (incident.kind === "crash" || isPlayerRoadWorks(incident)) &&
        incident.endTick < beforeTick
      ) {
        this.incidents.delete(id);
        removed++;
      }
    }
    if (removed > 0) this.version++;
    return removed;
  }

  advance(simulationTick: number): void {
    this.currentTick = safeTick(simulationTick, "simulationTick");
  }

  active(): readonly TransportationIncident[] {
    return this.activeView().active;
  }

  hasActive(): boolean {
    return this.activeView().active.length > 0;
  }

  effectsForSegment(segmentId: string): TransportationIncidentEffects {
    return this.activeView().effects.get(segmentId) ?? NO_INCIDENT_EFFECTS;
  }

  serviceRequests(): readonly TransportationServiceRequest[] {
    return Object.freeze(
      this.active()
        .filter(
          (
            incident,
          ): incident is TransportationIncident & {
            requiredResponse: Exclude<TransportationResponseKind, "none">;
          } => incident.requiredResponse !== "none",
        )
        .map((incident) =>
          Object.freeze({
            incidentId: incident.id,
            requiredResponse: incident.requiredResponse,
          }),
        ),
    );
  }

  snapshot(): TransportationIncidentSnapshot {
    return Object.freeze({
      currentTick: this.currentTick,
      incidents: Object.freeze(
        [...this.incidents.values()].sort((a, b) => a.id.localeCompare(b.id)),
      ),
    });
  }

  restore(snapshot: TransportationIncidentSnapshot): void {
    const currentTick = safeTick(
      snapshot.currentTick,
      "incident snapshot currentTick",
    );
    const next = new Map<string, TransportationIncident>();
    for (const incident of snapshot.incidents) {
      const canonical = canonicalIncident(incident);
      if (next.has(canonical.id))
        throw new Error(`duplicate incident id: ${canonical.id}`);
      next.set(canonical.id, canonical);
    }
    this.incidents.clear();
    for (const [id, incident] of next) this.incidents.set(id, incident);
    this.currentTick = currentTick;
    this.version++;
  }
}

// ---- Folded from Transportation3RRuntime.ts (TypeScript file count is frozen during the C++ migration).
export type LegacyDynamicRouteOptions = DynamicRouteOptions &
  Readonly<{
    edgeCost?: (edge: TransportationEdge) => number;
  }>;

export type BicycleJourney = Readonly<{
  nodeIds: readonly string[];
  edgeIds: readonly string[];
  distanceMeters: number;
  estimatedTicks: number;
}>;

function legacyNodeId(x: number, y: number): string {
  return `n:${x},${y}`;
}

function legacyEdgeId(
  fromX: number,
  fromY: number,
  toX: number,
  toY: number,
): string {
  return `e:${legacyNodeId(fromX, fromY)}>${legacyNodeId(toX, toY)}`;
}

// ---- 3R.7 crash and disruption model.
export type CrashGenerationInput = Readonly<{
  seed: number;
  tick: number;
  edgeMetrics: readonly EdgeTrafficMetric[];
}>;

export type CrashSeverity = "minor" | "major" | "severe";

/** Evaluations run on this cadence; risk per evaluation covers the whole window. */
export const CRASH_EVALUATION_INTERVAL_TICKS = 5;
export const PAVEMENT_WEAR_INTERVAL_TICKS = 50;
const PAVEMENT_CONDITION_BPS = 10_000;
const PAVEMENT_MAX_WEAR_BPS = 6_000;
const PAVEMENT_WEAR_CAP_PER_PASS = 120;
export type PavementWearRow = Readonly<{
  segmentId: string;
  wearBasisPoints: number;
}>;
export type PavementMaintenanceView = Readonly<{
  condition: number;
  linkedSegments: number;
  wornSegments: number;
  cost: number;
}>;
const CRASH_RISK_PER_VEHICLE = 0.00006;
const CRASH_PROBABILITY_CEILING = 0.08;
const CRASH_HISTORY_TICKS = 300;
const WEATHER_WINDOW_TICKS = 240;

/** Stateless, seed-stable uniform in [0, 1): identical after save -> load. */
export function transportationHashUnit(
  seed: number,
  tick: number,
  key: string,
): number {
  let h = (0x811c9dc5 ^ (seed >>> 0)) >>> 0;
  const text = `${tick}|${key}`;
  for (let i = 0; i < text.length; i++) {
    h ^= text.charCodeAt(i);
    h = Math.imul(h, 0x01000193) >>> 0;
  }
  h ^= h >>> 16;
  h = Math.imul(h, 0x85ebca6b) >>> 0;
  h ^= h >>> 13;
  h = Math.imul(h, 0xc2b2ae35) >>> 0;
  h ^= h >>> 16;
  return (h >>> 0) / 0x1_0000_0000;
}

/** Deterministic road-surface wetness for the weather window containing `tick` (0 dry .. 1 storm). */
export function transportationWeatherWetness(
  seed: number,
  tick: number,
): number {
  const window = Math.floor(tick / WEATHER_WINDOW_TICKS);
  const roll = transportationHashUnit(seed, window, "weather");
  return roll < 0.6 ? 0 : (roll - 0.6) / 0.4;
}

const CRASH_SEVERITY_PROFILE: Readonly<
  Record<
    CrashSeverity,
    Readonly<{
      capacityMultiplier: number;
      traversalPenaltyTicks: number;
      durationTicks: number;
      requiredResponse: TransportationResponseKind;
    }>
  >
> = Object.freeze({
  minor: {
    capacityMultiplier: 0.6,
    traversalPenaltyTicks: 4,
    durationTicks: 60,
    requiredResponse: "police",
  },
  major: {
    capacityMultiplier: 0.3,
    traversalPenaltyTicks: 10,
    durationTicks: 150,
    requiredResponse: "medical",
  },
  severe: {
    capacityMultiplier: 0,
    traversalPenaltyTicks: 20,
    durationTicks: 90,
    requiredResponse: "medical",
  },
});

export type JunctionMarker = Readonly<{
  x: number;
  y: number;
  control: "stop" | "signal";
  timing: SignalTiming | null;
}>;
export type CrashMarker = Readonly<{
  id: string;
  x: number;
  y: number;
  severity: CrashSeverity;
}>;
export type TransportMarkers = Readonly<{
  junctions: readonly JunctionMarker[];
  crashes: readonly CrashMarker[];
}>;

export function crashSeverityForIncident(
  incident: TransportationIncident,
): CrashSeverity | null {
  if (incident.kind !== "crash") return null;
  const match = /:(minor|major|severe)$/.exec(incident.id);
  return match ? (match[1] as CrashSeverity) : null;
}

/** Service incident severity the live core assigns when a crash requests a response. */
export function crashServiceSeverity(severity: CrashSeverity): number {
  return severity === "severe" ? 0.9 : severity === "major" ? 0.6 : 0.3;
}

const NO_CAPACITY_REDUCTION: Readonly<Record<string, number>> = Object.freeze(
  {},
);

export class Transportation3RRuntime {
  readonly dynamicRouting = new DynamicRoutingSystem();
  readonly generalizedCosts = new GeneralizedTravelCostSystem();
  readonly incidents = new TransportationIncidentSystem();
  readonly parking = new ParkingAuthoritySystem();
  readonly intersections = new IntersectionControlSystem();

  private readonly networkAdapter = new LegacyRoadNetworkAdapter();
  private readonly graphAdapter = new LegacyTransportationGraphAdapter();
  private readonly networkStore = new TransportNetworkStore();
  private projection: LegacyAuthorityProjection | undefined;
  private refreshedGraph: TransportationGraph | undefined;
  private refreshedGraphRevision = -1;
  private costValues: Float64Array | undefined;
  private markerCache:
    | { topologyRevision: number; junctions: readonly JunctionMarker[] }
    | undefined;
  private costBlockedKey = "";
  private costCarriagewayKey = "";
  private costFingerprintRevision = -1;
  private topology: RoutingTopology | undefined;
  private currentSnapshot: TransportNetworkSnapshot | undefined;
  private readonly carriagewayByLegacyEdge = new Map<string, CarriagewayId>();
  private readonly legacyEdgeByCarriageway = new Map<CarriagewayId, string>();
  private readonly junctionByLegacyNode = new Map<string, JunctionId>();
  private readonly legacyNodeByJunction = new Map<JunctionId, string>();
  private readonly segmentByCarriageway = new Map<CarriagewayId, RoadSegment>();
  private readonly movementByTurn = new Map<string, TurnMovementId>();
  private plannerCache:
    | Readonly<{
        snapshot: TransportNetworkSnapshot;
        revision: number;
        network: PlannerNetwork;
      }>
    | undefined;
  private readonly roadTypeBySegment = new Map<string, RoadType>();
  private readonly pavementWear = new Map<string, number>();
  private pavementRows: readonly PavementWearRow[] | undefined;
  private readonly pavementSegmentsByCell = new Map<string, string[]>();
  private readonly pavementSegmentIds = new Set<string>();

  private privateCarLeftTurnBans = new Set<TurnMovementId>();
  private readonly leftTurnViews = new Map<
    string,
    { id: string; from: string; to: string }[]
  >();

  privateCarLeftTurnSnapshot(): readonly string[] {
    return Object.freeze([...this.privateCarLeftTurnBans].sort());
  }

  privateCarLeftTurnsForNode(nodeId: string) {
    return (this.leftTurnViews.get(nodeId) ?? []).map((turn) => ({
      ...turn,
      banned: this.privateCarLeftTurnBans.has(turn.id),
    }));
  }

  setPrivateCarLeftTurn(
    roads: RoadSystem,
    graph: TransportationGraph,
    nodeId: string,
    id: string,
    banned: boolean,
  ): { ok: boolean; reason?: string } {
    this.refreshNetwork(roads, graph);
    if (
      typeof banned !== "boolean" ||
      !this.leftTurnViews.get(nodeId)?.some((turn) => turn.id === id)
    )
      return {
        ok: false,
        reason: "Choose an existing left turn at this junction.",
      };
    if (this.privateCarLeftTurnBans.has(id) === banned) return { ok: true };
    if (banned) this.privateCarLeftTurnBans.add(id);
    else this.privateCarLeftTurnBans.delete(id);
    this.refreshNetwork(roads, graph, true);
    return { ok: true };
  }

  restorePrivateCarLeftTurns(
    input: unknown,
    roads: RoadSystem,
    graph: TransportationGraph,
  ): void {
    if (!Array.isArray(input))
      throw new Error("invalid turn restriction array");
    this.refreshNetwork(roads, graph);
    if (input.length === 0 && this.privateCarLeftTurnBans.size === 0) return;
    const lefts = new Set(
      this.networkSnapshot()
        .movements.filter((move) => move.turnKind === "left")
        .map((move) => move.id),
    );
    const next = new Set<string>();
    for (const id of input) {
      if (typeof id !== "string" || !lefts.has(id) || next.has(id))
        throw new Error("invalid or duplicate turn restriction");
      next.add(id);
    }
    if (
      next.size === this.privateCarLeftTurnBans.size &&
      [...next].every((id) => this.privateCarLeftTurnBans.has(id))
    )
      return;
    this.privateCarLeftTurnBans = next;
    this.refreshNetwork(roads, graph, true);
  }

  refreshNetwork(
    roads: RoadSystem,
    graph: TransportationGraph,
    force = false,
  ): boolean {
    const projection = this.networkAdapter.projectAuthorityIfNeeded(roads);
    // Hot path: intersections, traffic and the kernel all ask for a refresh several
    // times per tick. The adapter returns the identical projection object until the
    // road revision moves, so skip re-validating and re-comparing the whole network.
    if (
      !force &&
      projection === this.projection &&
      graph === this.refreshedGraph &&
      graph.revision === this.refreshedGraphRevision &&
      this.currentSnapshot !== undefined
    )
      return false;
    const projected = projection.authority;
    let authority = projected;
    if (this.privateCarLeftTurnBans.size > 0) {
      const surviving = new Set<string>();
      const movements = projected.movements.map((move) => {
        if (
          move.turnKind !== "left" ||
          !this.privateCarLeftTurnBans.has(move.id)
        )
          return move;
        surviving.add(move.id);
        // Grandfather queued/in-flight traffic by leaving intersection service allowed.
        return {
          ...move,
          permissions: move.permissions & ~VEHICLE_PERMISSION.privateCar,
        };
      });
      this.privateCarLeftTurnBans = surviving;
      authority = { ...projected, movements };
    }
    const mutation = this.networkStore.replaceAuthority(authority);
    if (!mutation.ok)
      throw new Error(mutation.reason ?? "transport authority rejected");

    const graphChanged = graph.loadProjection(
      this.graphAdapter.project(projection),
    );
    const topologyChanged =
      mutation.changed ||
      this.currentSnapshot === undefined ||
      this.currentSnapshot.topologyRevision !==
        this.networkStore.topologyRevision;
    this.projection = projection;

    if (topologyChanged) {
      this.currentSnapshot = this.networkStore.snapshot();
      const laneGroups = buildLaneGroups(this.currentSnapshot);
      this.topology = buildRoutingTopology(this.currentSnapshot, laneGroups);
      this.intersections.configure(this.currentSnapshot);
      this.rebuildIndexes(this.currentSnapshot);
      this.endActiveIncidentsWithMissingReferences(this.currentSnapshot);
      // Curb overrides are keyed by road cell; a demolished cell (or one
      // rebuilt as an arterial, which carries no curb parking) loses its
      // override on the same rebuild that purges junction state.
      this.roadTypeBySegment.clear();
      const typeByJunction = new Map(
        projection.sourceRoadTypes.map((source) => [
          source.junctionId,
          source.roadType,
        ]),
      );
      for (const junction of this.currentSnapshot.junctions) {
        const roadType = typeByJunction.get(junction.id);
        if (roadType)
          this.roadTypeBySegment.set(`${junction.x},${junction.y}`, roadType);
      }
      this.parking.purgeCurbRegulationOverrides(
        new Set(
          [...this.roadTypeBySegment.entries()]
            .filter(([, roadType]) => roadType !== "arterial")
            .map(([segmentId]) => segmentId),
        ),
      );
    }

    this.refreshedGraph = graph;
    this.refreshedGraphRevision = graph.revision;
    return topologyChanged || graphChanged;
  }

  networkSnapshot(): TransportNetworkSnapshot {
    return this.currentSnapshot ?? this.networkStore.snapshot();
  }

  pavementCondition(segmentId: string): number {
    return (
      (PAVEMENT_CONDITION_BPS - (this.pavementWear.get(segmentId) ?? 0)) /
      PAVEMENT_CONDITION_BPS
    );
  }

  /** A sparse, quantized condition book. Road geometry and graph revisions stay independent. */
  pavementSnapshot(): readonly PavementWearRow[] {
    return (this.pavementRows ??= Object.freeze(
      [...this.pavementWear]
        .sort(([a], [b]) => (a < b ? -1 : a > b ? 1 : 0))
        .map(([segmentId, wearBasisPoints]) =>
          Object.freeze({ segmentId, wearBasisPoints }),
        ),
    ));
  }

  restorePavement(input: unknown): void {
    if (!Array.isArray(input) || input.length > this.pavementSegmentIds.size)
      throw new Error("Invalid pavement wear row count");
    const validated = new Map<string, number>();
    for (const row of input) {
      if (
        typeof row !== "object" ||
        row === null ||
        !("segmentId" in row) ||
        typeof row.segmentId !== "string" ||
        !("wearBasisPoints" in row) ||
        typeof row.wearBasisPoints !== "number" ||
        !Number.isSafeInteger(row.wearBasisPoints) ||
        row.wearBasisPoints < 1 ||
        row.wearBasisPoints > PAVEMENT_MAX_WEAR_BPS
      )
        throw new Error("Invalid pavement wear row");
      if (!this.pavementSegmentIds.has(row.segmentId))
        throw new Error(`Unknown pavement segment: ${row.segmentId}`);
      if (validated.has(row.segmentId))
        throw new Error(`Duplicate pavement segment: ${row.segmentId}`);
      validated.set(row.segmentId, row.wearBasisPoints);
    }
    this.pavementWear.clear();
    for (const [id, wear] of validated) this.pavementWear.set(id, wear);
    this.pavementRows = undefined;
  }

  advancePavement(input: CrashGenerationInput): void {
    if (input.tick <= 0 || input.tick % PAVEMENT_WEAR_INTERVAL_TICKS !== 0)
      return;
    const loadBySegment = new Map<string, number>();
    for (const metric of input.edgeMetrics) {
      if (
        !Number.isFinite(metric.weightedVehicles) ||
        metric.weightedVehicles <= 0
      )
        continue;
      const lane = this.carriagewayByLegacyEdge.get(metric.edgeId);
      const segment =
        lane === undefined ? undefined : this.segmentByCarriageway.get(lane);
      if (!segment) continue;
      // Quantize before summing so reversing the metric order cannot change wear.
      const load = Math.round(Math.min(200, metric.weightedVehicles) * 10);
      if (load > 0)
        loadBySegment.set(
          segment.id,
          (loadBySegment.get(segment.id) ?? 0) + load,
        );
    }
    const weatherFactor =
      1 + transportationWeatherWetness(input.seed, input.tick) * 0.75;
    for (const [segmentId, load] of loadBySegment) {
      const increment = Math.min(
        PAVEMENT_WEAR_CAP_PER_PASS,
        Math.max(1, Math.round((load * weatherFactor) / 10)),
      );
      const previous = this.pavementWear.get(segmentId) ?? 0;
      const next = Math.min(PAVEMENT_MAX_WEAR_BPS, previous + increment);
      if (next !== previous) {
        this.pavementWear.set(segmentId, next);
        this.pavementRows = undefined;
      }
    }
  }

  pavementAt(x: number, y: number): PavementMaintenanceView | null {
    const ids = this.pavementSegmentsByCell.get(`${x},${y}`);
    if (!ids?.length) return null;
    let worst = 0;
    let wornSegments = 0;
    let cost = 0;
    for (const id of ids) {
      const wear = this.pavementWear.get(id) ?? 0;
      if (wear === 0) continue;
      worst = Math.max(worst, wear);
      wornSegments++;
      cost += Math.ceil(wear / 10);
    }
    return Object.freeze({
      condition: (PAVEMENT_CONDITION_BPS - worst) / PAVEMENT_CONDITION_BPS,
      linkedSegments: ids.length,
      wornSegments,
      cost,
    });
  }

  /** Apply a resurfacing transaction authorized by the simulation treasury. */
  resurfacePavementAt(x: number, y: number): void {
    for (const id of this.pavementSegmentsByCell.get(`${x},${y}`) ?? [])
      if (this.pavementWear.delete(id)) this.pavementRows = undefined;
  }

  updateCosts(
    graph: TransportationGraph,
    edgeMetrics: readonly EdgeTrafficMetric[],
    simulationTick: number,
  ): number {
    this.incidents.advance(simulationTick);
    const metricByEdge = new Map<string, EdgeTrafficMetric>();
    for (const metric of edgeMetrics) metricByEdge.set(metric.edgeId, metric);
    const carriageways = this.networkSnapshot().carriageways;
    const count = carriageways.length;
    // Numeric scratch rows (travel, congestion, incident) in canonical carriageway
    // order: comparing these is far cheaper than rebuilding and signing records.
    const values = new Float64Array(count * 3);
    const blockedCarriagewayIds: CarriagewayId[] = [];
    const anyIncident = this.incidents.hasActive();

    for (let index = 0; index < count; index++) {
      const carriageway = carriageways[index]!;
      const edgeId = this.legacyEdgeByCarriageway.get(carriageway.id);
      const edge = edgeId ? graph.getEdge(edgeId) : undefined;
      const metric = edgeId ? metricByEdge.get(edgeId) : undefined;
      const freeFlow = edge?.freeFlowTicks ?? 0;
      values[index * 3] = freeFlow;
      values[index * 3 + 1] = Math.max(
        0,
        (metric?.travelTimeTicks ?? freeFlow) - freeFlow,
      );
      if (!anyIncident) continue;
      const segment = this.segmentByCarriageway.get(carriageway.id);
      const effects = segment
        ? this.incidents.effectsForSegment(segment.id)
        : NO_INCIDENT_EFFECTS;
      values[index * 3 + 2] = effects.traversalPenaltyTicks;
      const allLanesClosed =
        carriageway.laneIds.length > 0 &&
        effects.closedLaneIds.length > 0 &&
        carriageway.laneIds.every((laneId) =>
          effects.closedLaneIds.includes(laneId),
        );
      if (effects.capacityMultiplier <= 0 || allLanesClosed)
        blockedCarriagewayIds.push(carriageway.id);
    }

    const blockedKey = blockedCarriagewayIds.join(",");
    // Carriageway identity is part of the fingerprint: an equal-cost topology
    // swap (same count and values, different ids) must rebuild routing state
    // instead of keeping keys for carriageways that no longer exist. An
    // unchanged network produces the same key and still hits the fast path,
    // leaving routing state and routes bit-identical.
    const carriagewayKey = carriageways
      .map((carriageway) => carriageway.id)
      .join(",");
    const previous = this.costValues;
    if (
      previous !== undefined &&
      previous.length === values.length &&
      blockedKey === this.costBlockedKey &&
      carriagewayKey === this.costCarriagewayKey &&
      this.dynamicRouting.stateRevision === this.costFingerprintRevision &&
      previous.every((value, index) => value === values[index])
    )
      return this.dynamicRouting.costEpoch;

    const travelTimeTicksByCarriageway: Record<CarriagewayId, number> = {};
    const congestionPenaltyTicksByCarriageway: Record<CarriagewayId, number> =
      {};
    const incidentPenaltyTicksByCarriageway: Record<CarriagewayId, number> = {};
    for (let index = 0; index < count; index++) {
      const id = carriageways[index]!.id;
      travelTimeTicksByCarriageway[id] = values[index * 3]!;
      congestionPenaltyTicksByCarriageway[id] = values[index * 3 + 1]!;
      incidentPenaltyTicksByCarriageway[id] = values[index * 3 + 2]!;
    }
    const epoch = this.dynamicRouting.updateState({
      travelTimeTicksByCarriageway,
      congestionPenaltyTicksByCarriageway,
      incidentPenaltyTicksByCarriageway,
      blockedCarriagewayIds,
    });
    this.costValues = values;
    this.costBlockedKey = blockedKey;
    this.costCarriagewayKey = carriagewayKey;
    this.costFingerprintRevision = this.dynamicRouting.stateRevision;
    return epoch;
  }

  findLegacyRoute(
    graph: TransportationGraph,
    startNodeId: string,
    endNodeId: string,
    options: LegacyDynamicRouteOptions,
  ): RouteResult | null {
    const topology = this.topology;
    const startJunctionId = this.junctionByLegacyNode.get(startNodeId);
    const endJunctionId = this.junctionByLegacyNode.get(endNodeId);
    if (!topology || !startJunctionId || !endJunctionId) return null;

    const route = this.dynamicRouting.findRoute(
      topology,
      startJunctionId,
      endJunctionId,
      {
        permissions: options.permissions,
        destinationAccessible: options.destinationAccessible,
        ...(options.distanceOnly ? { distanceOnly: true } : {}),
        ...(options.costKey === undefined ? {} : { costKey: options.costKey }),
        ...(options.edgeCost
          ? {
              carriagewayCost: (carriagewayId: CarriagewayId): number => {
                const edgeId = this.legacyEdgeByCarriageway.get(carriagewayId);
                const edge = edgeId ? graph.getEdge(edgeId) : undefined;
                return edge ? options.edgeCost!(edge) : Number.NaN;
              },
            }
          : {}),
      },
    );
    if (!route) return null;

    const nodeIds = route.junctionIds.map((junctionId) =>
      this.legacyNodeByJunction.get(junctionId),
    );
    const edgeIds = route.carriagewayIds.map((carriagewayId) =>
      this.legacyEdgeByCarriageway.get(carriagewayId),
    );
    if (
      nodeIds.some((nodeId) => nodeId === undefined) ||
      edgeIds.some((edgeId) => edgeId === undefined)
    )
      return null;
    return Object.freeze({
      nodeIds: Object.freeze(nodeIds as string[]),
      edgeIds: Object.freeze(edgeIds as string[]),
      totalCost: route.totalCost,
    });
  }

  /** Physical-time estimate for the Inspector, with its established costs. */
  previewBicycleJourney(
    graph: TransportationGraph,
    origins: readonly string[],
    destinations: readonly string[],
  ): BicycleJourney | null {
    const result = this.sharedStreetBicycleJourney(
      graph,
      origins,
      destinations,
      "time",
    );
    return result
      ? {
          nodeIds: result.nodeIds,
          edgeIds: result.edgeIds,
          distanceMeters: result.distanceMeters,
          estimatedTicks: result.routeCost,
        }
      : null;
  }

  /** One live OD search, using the same legal graph and the range metric of mode choice. */
  routeSharedStreetBicycle(
    graph: TransportationGraph,
    start: string,
    end: string,
  ): Readonly<{ nodeIds: readonly string[]; distanceCells: number }> | null {
    const result = this.sharedStreetBicycleJourney(
      graph,
      [start],
      [end],
      "distance",
    );
    return result
      ? { nodeIds: result.nodeIds, distanceCells: result.routeCost }
      : null;
  }

  private sharedStreetBicycleJourney(
    graph: TransportationGraph,
    originNodeIds: readonly string[],
    destinationNodeIds: readonly string[],
    metric: "time" | "distance" = "time",
  ) {
    const eligible = (id: string): boolean => {
      const type = graph.getNode(id)?.roadType;
      return type === "local" || type === "collector";
    };
    const starts = [...new Set(originNodeIds)].filter(eligible).sort();
    const ends = [...new Set(destinationNodeIds)].filter(eligible).sort();
    let best: RouteResult | null = null;
    for (const start of starts) {
      for (const end of ends) {
        // Same frontage is a valid zero-distance route. Stable iteration
        // breaks equal shortest-path ties without consulting simulation RNG.
        const route = this.findLegacyRoute(graph, start, end, {
          permissions: VEHICLE_PERMISSION.bicycle,
          destinationAccessible: true,
          ...(metric === "distance"
            ? { costKey: "shared-street-bicycle-distance", distanceOnly: true }
            : {}),
          edgeCost: (edge) => {
            if (!eligible(edge.from) || !eligible(edge.to)) return Number.NaN;
            if (metric === "distance") return edge.lengthCells;
            const speedKph = edge.roadType === "collector" ? 12 : 15;
            return (edge.lengthCells * LEGACY_CELL_METERS * 36) / speedKph;
          },
        });
        if (route && (!best || route.totalCost < best.totalCost)) best = route;
        if (best?.totalCost === 0) break;
      }
      if (best?.totalCost === 0) break;
    }
    if (!best) return null;
    let distanceMeters = 0;
    for (const id of best.edgeIds) {
      const edge = graph.getEdge(id);
      if (!edge) return null;
      distanceMeters += edge.lengthCells * LEGACY_CELL_METERS;
    }
    return {
      nodeIds: best.nodeIds,
      edgeIds: best.edgeIds,
      distanceMeters,
      routeCost: best.totalCost,
    };
  }

  /** What a way costs a car now, as `findLegacyRoute` adds it up. */
  legacyRouteCost(
    graph: TransportationGraph,
    edgeIds: readonly string[],
  ): number {
    const { streets, streetByEdge } = this.plannerStreets(graph);
    let turns: readonly PlannerTurn[] = [];
    return edgeIds.reduce((cost, edgeId) => {
      const street = streetByEdge.get(edgeId);
      const carriagewayId = this.carriagewayByLegacyEdge.get(edgeId);
      if (street === undefined || carriagewayId === undefined) return Infinity;
      const turn = turns.find(({ to }) => to === street);
      const { edge } = streets[street]!;
      ({ turns } = streets[street]!);
      const ticks = this.dynamicRouting.carriagewayTicks(
        carriagewayId,
        edge.freeFlowTicks,
      );
      return cost + (ticks + (turn?.penaltyTicks ?? 0));
    }, 0);
  }

  /** The streets as route planners see them, in the order of the carriageways. */
  private plannerStreets(graph: TransportationGraph): PlannerNetwork {
    const snapshot = this.networkSnapshot();
    const cached = this.plannerCache;
    if (cached?.snapshot === snapshot && cached.revision === graph.revision)
      return cached.network;
    const indexById = new Map(
      snapshot.carriageways.map(({ id }, index) => [id, index]),
    );
    const turns = snapshot.carriageways.map((): PlannerTurn[] => []);
    snapshot.movements.forEach((movement, index) => {
      const from = indexById.get(movement.fromCarriagewayId);
      const to = indexById.get(movement.toCarriagewayId);
      if (from === undefined || to === undefined || !movement.allowed) return;
      const allows = (vehicle: number): boolean =>
        (movement.permissions & vehicle) !== 0;
      turns[from]!.push({
        index,
        from,
        to,
        kind: movement.turnKind,
        penaltyTicks: movement.basePenaltyTicks,
        forCars: allows(VEHICLE_PERMISSION.privateCar),
        forBicycles: allows(VEHICLE_PERMISSION.bicycle),
      });
    });
    const streetByEdge = new Map<string, number>();
    const leaving = new Map<string, number[]>();
    const streets = snapshot.carriageways.map(({ id, laneIds }, index) => {
      const edge = graph.getEdge(this.legacyEdgeByCarriageway.get(id) ?? "");
      if (!edge) throw new Error(`carriageway ${id} has no edge`);
      streetByEdge.set(edge.id, index);
      const others = leaving.get(edge.from) ?? [];
      others.push(index);
      leaving.set(edge.from, others);
      return Object.freeze({
        edge,
        lanes: laneIds.length,
        isHorizontal: graph.getNode(edge.from)?.y === graph.getNode(edge.to)?.y,
        turns: Object.freeze(turns[index]!),
        hasJunction: graph.outgoingEdges(edge.to).length > 2,
      });
    });
    const network = Object.freeze({ streets, streetByEdge, leaving });
    this.plannerCache = { snapshot, revision: graph.revision, network };
    return network;
  }

  /** TRN-06: a planner for the streets as they are now, without any cars yet. */
  createRoutePlanner(
    graph: TransportationGraph,
    otherLoads: Readonly<Record<string, number>>,
    tick: number,
  ): RoutePlanner {
    const network = this.plannerStreets(graph);
    const effects = new Map<number, PlannerEffect>();
    if (this.incidents.hasActive())
      this.networkSnapshot().carriageways.forEach(({ id, laneIds }, index) => {
        const segment = this.segmentByCarriageway.get(id);
        if (!segment) return;
        const effect = this.incidents.effectsForSegment(segment.id);
        effects.set(index, {
          openShare: effect.capacityMultiplier,
          delayTicks: effect.traversalPenaltyTicks,
          allLanesClosed: laneIds.every((lane) =>
            effect.closedLaneIds.includes(lane),
          ),
        });
      });
    return new RoutePlanner({
      network,
      effect: (street) => effects.get(street),
      control: (nodeId) => {
        const junction = this.junctionByLegacyNode.get(nodeId);
        return junction && this.intersections.controlType(junction) === "signal"
          ? this.intersections.signalTiming(junction)
          : "stop";
      },
      otherLoads,
      tick,
    });
  }

  segmentIdForLegacyEdge(edgeId: string): string | undefined {
    const carriagewayId = this.carriagewayByLegacyEdge.get(edgeId);
    return carriagewayId
      ? this.segmentByCarriageway.get(carriagewayId)?.id
      : undefined;
  }

  carriagewayIdForLegacyEdge(edgeId: string): CarriagewayId | undefined {
    return this.carriagewayByLegacyEdge.get(edgeId);
  }

  junctionIdForLegacyNode(nodeId: string): JunctionId | undefined {
    return this.junctionByLegacyNode.get(nodeId);
  }

  movementIdForLegacyTurn(
    nodeId: string,
    incomingEdgeId: string,
    outgoingEdgeId: string,
  ): TurnMovementId | undefined {
    const junctionId = this.junctionByLegacyNode.get(nodeId);
    const incoming = this.carriagewayByLegacyEdge.get(incomingEdgeId);
    const outgoing = this.carriagewayByLegacyEdge.get(outgoingEdgeId);
    if (!junctionId || !incoming || !outgoing) return undefined;
    return this.movementByTurn.get(`${junctionId}|${incoming}|${outgoing}`);
  }

  legacyNodeIdForJunction(junctionId: JunctionId): string | undefined {
    return this.legacyNodeByJunction.get(junctionId);
  }

  legacyEdgeIdForCarriageway(carriagewayId: CarriagewayId): string | undefined {
    return this.legacyEdgeByCarriageway.get(carriagewayId);
  }

  nextRoadWorksExpiry(tick: number): number | null {
    let next = Infinity;
    for (const incident of this.incidents.active())
      if (isPlayerRoadWorks(incident) && incident.endTick > tick)
        next = Math.min(next, incident.endTick);
    return Number.isFinite(next) ? next : null;
  }

  /** A boundary approach is constrained only if all paths through the boundary strip to an inward road cross works. */
  gatewayApproachWorkRatio(
    graph: TransportationGraph,
    nodeId: string,
    width: number,
    height: number,
    tick: number,
  ): number | null {
    if (!this.incidents.active().some(isPlayerRoadWorks)) return null;
    const hasInwardPath = (avoidWorks: boolean): boolean => {
      const pending = [nodeId],
        seen = new Set(pending);
      for (let i = 0; i < pending.length; i++) {
        for (const edge of graph.outgoingEdges(pending[i]!)) {
          const segment = this.segmentIdForLegacyEdge(edge.id);
          if (
            avoidWorks &&
            segment &&
            this.incidents.workZoneEndTick(segment, tick) !== null
          )
            continue;
          const next = graph.getNode(edge.to);
          if (!next) continue;
          if (
            next.x > 0 &&
            next.y > 0 &&
            next.x < width - 1 &&
            next.y < height - 1
          )
            return true;
          if (!seen.has(next.id)) {
            seen.add(next.id);
            pending.push(next.id);
          }
        }
      }
      return false;
    };
    return !hasInwardPath(true) && hasInwardPath(false)
      ? ROAD_WORK_ZONE.capacityMultiplier
      : null;
  }

  roadWorksAt(graph: TransportationGraph, x: number, y: number, tick: number) {
    return graph.outgoingEdges(legacyNodeId(x, y)).flatMap((edge) => {
      const to = graph.getNode(edge.to);
      const segmentId = this.segmentIdForLegacyEdge(edge.id);
      return to && segmentId
        ? [
            {
              segmentId,
              x: to.x,
              y: to.y,
              endTick: this.incidents.workZoneEndTick(segmentId, tick),
            },
          ]
        : [];
    });
  }

  /** Bounded, on-demand road topology check. Never changes incident or routing state. */
  previewRoadClosure(
    graph: TransportationGraph,
    x: number,
    y: number,
    segmentId: string,
    tick: number,
  ) {
    const from = legacyNodeId(x, y);
    const link = graph
      .outgoingEdges(from)
      .find((edge) => this.segmentIdForLegacyEdge(edge.id) === segmentId);
    if (!link) return null;

    const open = (edge: TransportationEdge) =>
      Number.isFinite(this.incidentAdjustedEdgeCost(edge, edge.freeFlowTicks));
    const check = (start: string, end: string) => {
      const direct = graph
        .outgoingEdges(start)
        .find(
          (edge) =>
            edge.to === end &&
            this.segmentIdForLegacyEdge(edge.id) === segmentId,
        );
      if (!direct || !open(direct))
        return { status: "already-blocked" as const, hops: null };
      const queue = [{ id: start, hops: 0 }];
      const seen = new Set([start]);
      let examined = 0;
      for (let index = 0; index < queue.length; index++) {
        const current = queue[index]!;
        for (const edge of graph.outgoingEdges(current.id)) {
          if (++examined > 2048)
            return { status: "incomplete" as const, hops: null };
          if (
            seen.has(edge.to) ||
            this.segmentIdForLegacyEdge(edge.id) === segmentId ||
            !open(edge)
          )
            continue;
          const hops = current.hops + 1;
          if (edge.to === end) return { status: "alternate" as const, hops };
          seen.add(edge.to);
          queue.push({ id: edge.to, hops });
        }
      }
      return { status: "no-alternate" as const, hops: null };
    };
    return {
      tick,
      directions: [check(from, link.to), check(link.to, from)] as const,
    };
  }

  setRoadWorks(
    graph: TransportationGraph,
    x: number,
    y: number,
    segmentId: string,
    tick: number,
    duration: number | null,
  ): { ok: boolean; reason?: string } {
    const link = this.roadWorksAt(graph, x, y, tick).find(
      (entry) => entry.segmentId === segmentId,
    );
    if (!link)
      return { ok: false, reason: "Choose a road link touching this cell." };
    if (duration === null) {
      if (link.endTick === null)
        return {
          ok: false,
          reason: "There is no active work zone on this link.",
        };
      this.incidents.remove(roadWorksId(segmentId));
      return { ok: true };
    }
    if (
      !Number.isSafeInteger(duration) ||
      duration < ROAD_WORK_ZONE.minimumTicks ||
      duration > ROAD_WORK_ZONE.maximumTicks ||
      !Number.isSafeInteger(tick + duration)
    )
      return {
        ok: false,
        reason: "Work zones last 10 to 120 whole simulation ticks.",
      };
    if (link.endTick !== null)
      return { ok: false, reason: "This link already has a work zone." };
    if (
      this.incidents.active().filter(isPlayerRoadWorks).length >=
      ROAD_WORK_ZONE.maximumActive
    )
      return { ok: false, reason: "At most eight work zones can run at once." };
    this.incidents.upsert({
      id: roadWorksId(segmentId),
      kind: "closure",
      segmentId,
      laneIds: [],
      startTick: tick,
      endTick: tick + duration,
      capacityMultiplier: ROAD_WORK_ZONE.capacityMultiplier,
      traversalPenaltyTicks: ROAD_WORK_ZONE.traversalPenaltyTicks,
      requiredResponse: "none",
    });
    return { ok: true };
  }

  incidentCapacityMultipliers(): Readonly<Record<string, number>> {
    return this.incidents.capacityMultipliers();
  }

  incidentAdjustedEdgeCost(edge: TransportationEdge, baseCost: number): number {
    const carriagewayId = this.carriagewayByLegacyEdge.get(edge.id);
    const segment = carriagewayId
      ? this.segmentByCarriageway.get(carriagewayId)
      : undefined;
    if (!segment) return baseCost;
    const effects = this.incidents.effectsForSegment(segment.id);
    if (effects.capacityMultiplier <= 0) return Number.POSITIVE_INFINITY;
    return (
      Math.max(edge.freeFlowTicks, baseCost) + effects.traversalPenaltyTicks
    );
  }

  /**
   * 3R.7: rolls crash risk for every loaded carriageway. Probability grows with
   * exposure (vehicles on the link), speed, junction geometry (approach legs),
   * control type (uncontrolled conflicts > stop > signal), pavement condition
   * and wet weather. Crashes cut segment capacity, add delay and request an
   * emergency response; severe crashes close the segment for routing.
   *
   * Pavement wear is maintained separately from static road topology.
   */
  generateCrashes(
    input: CrashGenerationInput,
  ): readonly TransportationIncident[] {
    const tick = safeTick(input.tick, "crash tick");
    this.incidents.advance(tick);
    this.incidents.prune(tick - CRASH_HISTORY_TICKS);
    if (tick % CRASH_EVALUATION_INTERVAL_TICKS !== 0) return Object.freeze([]);
    const snapshot = this.networkSnapshot();
    if (snapshot.segments.length === 0) return Object.freeze([]);

    const active = this.incidents.active();
    const blockedSegments = new Set(
      active
        .filter((incident) => !isPlayerRoadWorks(incident))
        .map((incident) => incident.segmentId),
    );
    const activeCrashes = active.filter(
      (incident) => incident.kind === "crash",
    ).length;
    const crashCap = Math.min(6, 1 + Math.floor(snapshot.segments.length / 40));
    if (activeCrashes >= crashCap) return Object.freeze([]);

    const legsByJunction = new Map<JunctionId, number>();
    for (const segment of snapshot.segments) {
      for (const junctionId of [segment.startJunctionId, segment.endJunctionId])
        legsByJunction.set(
          junctionId,
          (legsByJunction.get(junctionId) ?? 0) + 1,
        );
    }
    const carriagewayById = new Map(
      snapshot.carriageways.map((carriageway) => [carriageway.id, carriageway]),
    );
    const wetness = transportationWeatherWetness(input.seed, tick);
    const weatherFactor = 1 + wetness * 0.9;
    const created: TransportationIncident[] = [];
    const metrics = [...input.edgeMetrics]
      .filter((metric) => metric.weightedVehicles > 0)
      .sort((a, b) => a.edgeId.localeCompare(b.edgeId));

    for (const metric of metrics) {
      if (activeCrashes + created.length >= crashCap) break;
      const carriagewayId = this.carriagewayByLegacyEdge.get(metric.edgeId);
      const carriageway = carriagewayId
        ? carriagewayById.get(carriagewayId)
        : undefined;
      const segment = carriagewayId
        ? this.segmentByCarriageway.get(carriagewayId)
        : undefined;
      if (!carriageway || !segment || blockedSegments.has(segment.id)) continue;

      const legs = legsByJunction.get(carriageway.toJunctionId) ?? 1;
      const control =
        legs <= 2
          ? "none"
          : this.intersections.controlType(carriageway.toJunctionId);
      const geometryFactor = legs >= 4 ? 1.4 : legs === 3 ? 1.15 : 0.8;
      const controlFactor =
        control === "signal" ? 0.7 : control === "stop" ? 1 : 0.6;
      const speedFactor = (Math.max(10, segment.speedLimitKph) / 50) ** 2;
      const conditionFactor =
        1 +
        Math.max(
          0,
          1 - Math.min(segment.condition, this.pavementCondition(segment.id)),
        );
      const probability = Math.min(
        CRASH_PROBABILITY_CEILING,
        CRASH_RISK_PER_VEHICLE *
          metric.weightedVehicles *
          speedFactor *
          geometryFactor *
          controlFactor *
          conditionFactor *
          weatherFactor,
      );
      if (
        transportationHashUnit(input.seed, tick, `crash|${metric.edgeId}`) >=
        probability
      )
        continue;

      const severityRoll = transportationHashUnit(
        input.seed,
        tick,
        `severity|${metric.edgeId}`,
      );
      const severity: CrashSeverity =
        severityRoll < 0.05 + wetness * 0.05
          ? "severe"
          : severityRoll < 0.3
            ? "major"
            : "minor";
      const profile = CRASH_SEVERITY_PROFILE[severity];
      const laneId = carriageway.laneIds[0];
      const incident = canonicalIncident({
        id: `crash:${tick}:${segment.id}:${severity}`,
        kind: "crash",
        segmentId: segment.id,
        laneIds: laneId === undefined ? [] : [laneId],
        startTick: tick,
        endTick: tick + profile.durationTicks,
        capacityMultiplier: profile.capacityMultiplier,
        traversalPenaltyTicks: profile.traversalPenaltyTicks,
        requiredResponse: profile.requiredResponse,
      });
      this.incidents.upsert(incident);
      blockedSegments.add(segment.id);
      created.push(incident);
    }
    return Object.freeze(created);
  }

  /**
   * Player control: switch a road junction (legacy node "n:x,y") between stop and
   * signal control. Persisted through the intersection snapshot (Save V10).
   */
  setJunctionControl(
    nodeId: string,
    controlType: "stop" | "signal",
  ): { ok: boolean; reason?: string } {
    const junctionId = this.junctionByLegacyNode.get(nodeId);
    if (!junctionId) return { ok: false, reason: "not a road junction" };
    if (this.junctionLegCount(junctionId) < 3)
      return {
        ok: false,
        reason: "only intersections of three or more roads take signals",
      };
    this.intersections.setControlType(junctionId, controlType);
    this.markerCache = undefined;
    return { ok: true };
  }

  junctionControlAt(nodeId: string): "stop" | "signal" | null {
    const junctionId = this.junctionByLegacyNode.get(nodeId);
    if (!junctionId || this.junctionLegCount(junctionId) < 3) return null;
    return this.intersections.controlType(junctionId);
  }

  /**
   * Player control: set (or with `null`, clear) the signal timing of a road
   * junction (legacy node "n:x,y"). Same three-or-more-roads guard as the
   * stop/signal switch; timing validation failures are reported, not thrown,
   * and leave the previous timing untouched. Timing lives only in
   * IntersectionControlSystem and persists through its snapshot (Save V10+).
   */
  setJunctionSignalTiming(
    nodeId: string,
    timing: SignalTiming | null,
  ): { ok: boolean; reason?: string } {
    const junctionId = this.junctionByLegacyNode.get(nodeId);
    if (!junctionId) return { ok: false, reason: "not a road junction" };
    if (this.junctionLegCount(junctionId) < 3)
      return {
        ok: false,
        reason: "only intersections of three or more roads take signals",
      };
    try {
      this.intersections.setSignalTiming(junctionId, timing);
    } catch (error) {
      return {
        ok: false,
        reason: error instanceof Error ? error.message : String(error),
      };
    }
    this.markerCache = undefined;
    return { ok: true };
  }

  junctionSignalTimingAt(nodeId: string): SignalTiming | null {
    const junctionId = this.junctionByLegacyNode.get(nodeId);
    if (!junctionId || this.junctionLegCount(junctionId) < 3) return null;
    return this.intersections.signalTiming(junctionId);
  }

  /**
   * Player control: set (or with `null`, clear) the curb parking regulation
   * of one street segment (legacy node "n:x,y", the inspected road cell).
   * Unknown cells and arterials — which carry no curb spaces in the derived
   * inventory — are rejected; the override itself is owned and validated by
   * the parking system and takes effect through the managed inventory sync.
   */
  setCurbRegulationAt(
    nodeId: string,
    regulation: CurbRegulation | null,
  ): { ok: boolean; reason?: string } {
    const segmentId = this.segmentIdForLegacyNode(nodeId);
    if (segmentId === undefined)
      return { ok: false, reason: "not a road segment" };
    if (this.roadTypeBySegment.get(segmentId) === "arterial")
      return { ok: false, reason: "arterial streets carry no curb parking" };
    try {
      this.parking.setCurbRegulationOverride(segmentId, regulation);
    } catch (error) {
      return {
        ok: false,
        reason: error instanceof Error ? error.message : String(error),
      };
    }
    return { ok: true };
  }

  curbRegulationOverrideAt(nodeId: string): CurbRegulation | null {
    const segmentId = this.segmentIdForLegacyNode(nodeId);
    if (segmentId === undefined) return null;
    return this.parking.curbRegulationOverride(segmentId) ?? null;
  }

  private segmentIdForLegacyNode(nodeId: string): string | undefined {
    const junctionId = this.junctionByLegacyNode.get(nodeId);
    if (!junctionId) return undefined;
    const legacyNodeId = this.legacyNodeByJunction.get(junctionId);
    return legacyNodeId?.startsWith("n:") ? legacyNodeId.slice(2) : undefined;
  }

  private junctionLegCount(junctionId: JunctionId): number {
    let legs = 0;
    for (const segment of this.networkSnapshot().segments)
      if (
        segment.startJunctionId === junctionId ||
        segment.endJunctionId === junctionId
      )
        legs++;
    return legs;
  }

  /**
   * Render-facing markers: controlled intersections and active crash scenes, in
   * legacy grid cells. Junction markers are cached per topology/control change.
   */
  transportMarkers(): TransportMarkers {
    const snapshot = this.networkSnapshot();
    const cached = this.markerCache;
    let junctions: readonly JunctionMarker[];
    if (cached && cached.topologyRevision === snapshot.topologyRevision) {
      junctions = cached.junctions;
    } else {
      const legs = new Map<JunctionId, number>();
      for (const segment of snapshot.segments)
        for (const id of [segment.startJunctionId, segment.endJunctionId])
          legs.set(id, (legs.get(id) ?? 0) + 1);
      junctions = Object.freeze(
        snapshot.junctions
          .filter((junction) => (legs.get(junction.id) ?? 0) >= 3)
          .map((junction) => {
            const control = this.intersections.controlType(junction.id);
            return Object.freeze({
              x: junction.x,
              y: junction.y,
              control,
              timing:
                control === "signal"
                  ? this.intersections.signalTiming(junction.id)
                  : null,
            });
          }),
      );
      this.markerCache = {
        topologyRevision: snapshot.topologyRevision,
        junctions,
      };
    }
    const crashes: CrashMarker[] = [];
    for (const incident of this.incidents.active()) {
      const severity = crashSeverityForIncident(incident);
      if (!severity) continue;
      const anchor = this.segmentAnchorCell(incident.segmentId);
      if (anchor)
        crashes.push(
          Object.freeze({
            id: incident.id,
            x: anchor.x,
            y: anchor.y,
            severity,
          }),
        );
    }
    return Object.freeze({ junctions, crashes: Object.freeze(crashes) });
  }

  /** Legacy grid cell nearest the middle of a segment, for dispatching responders. */
  segmentAnchorCell(
    segmentId: string,
  ): Readonly<{ x: number; y: number }> | undefined {
    const snapshot = this.networkSnapshot();
    const segment = snapshot.segments.find(
      (candidate) => candidate.id === segmentId,
    );
    if (!segment) return undefined;
    const junctions = snapshot.junctions.filter(
      (junction) =>
        junction.id === segment.startJunctionId ||
        junction.id === segment.endJunctionId,
    );
    if (junctions.length === 0) return undefined;
    return Object.freeze({
      x: Math.round(
        junctions.reduce((sum, junction) => sum + junction.x, 0) /
          junctions.length,
      ),
      y: Math.round(
        junctions.reduce((sum, junction) => sum + junction.y, 0) /
          junctions.length,
      ),
    });
  }

  private endActiveIncidentsWithMissingReferences(
    snapshot: TransportNetworkSnapshot,
  ): void {
    this.incidents.endActiveWithMissingReferences(
      new Set(snapshot.segments.map((segment) => segment.id)),
      new Set(snapshot.lanes.map((lane) => lane.id)),
    );
  }

  private rebuildIndexes(snapshot: TransportNetworkSnapshot): void {
    this.carriagewayByLegacyEdge.clear();
    this.legacyEdgeByCarriageway.clear();
    this.junctionByLegacyNode.clear();
    this.legacyNodeByJunction.clear();
    this.segmentByCarriageway.clear();
    this.movementByTurn.clear();
    this.pavementSegmentsByCell.clear();
    this.pavementSegmentIds.clear();

    const junctionById = new Map(
      snapshot.junctions.map((junction) => [junction.id, junction]),
    );
    const segmentById = new Map(
      snapshot.segments.map((segment) => [segment.id, segment]),
    );
    for (const segment of snapshot.segments) {
      this.pavementSegmentIds.add(segment.id);
      for (const cell of segment.sourceLegacyCells ?? []) {
        const ids = this.pavementSegmentsByCell.get(cell) ?? [];
        ids.push(segment.id);
        this.pavementSegmentsByCell.set(cell, ids);
      }
    }
    for (const id of this.pavementWear.keys())
      if (!this.pavementSegmentIds.has(id)) {
        this.pavementWear.delete(id);
        this.pavementRows = undefined;
      }
    for (const junction of snapshot.junctions) {
      const nodeId = legacyNodeId(junction.x, junction.y);
      this.junctionByLegacyNode.set(nodeId, junction.id);
      this.legacyNodeByJunction.set(junction.id, nodeId);
    }
    for (const carriageway of snapshot.carriageways) {
      const from = junctionById.get(carriageway.fromJunctionId);
      const to = junctionById.get(carriageway.toJunctionId);
      if (!from || !to) continue;
      const edgeId = legacyEdgeId(from.x, from.y, to.x, to.y);
      this.carriagewayByLegacyEdge.set(edgeId, carriageway.id);
      this.legacyEdgeByCarriageway.set(carriageway.id, edgeId);
      const segment = segmentById.get(carriageway.segmentId);
      if (segment) this.segmentByCarriageway.set(carriageway.id, segment);
    }
    this.leftTurnViews.clear();
    const carriageways = new Map(
      snapshot.carriageways.map((way) => [way.id, way]),
    );
    const compass = (x: number, y: number): string =>
      x < 0 ? "west" : x > 0 ? "east" : y < 0 ? "north" : "south";
    for (const movement of snapshot.movements) {
      if (movement.turnKind === "left") {
        const from = junctionById.get(
          carriageways.get(movement.fromCarriagewayId)?.fromJunctionId ?? "",
        );
        const to = junctionById.get(
          carriageways.get(movement.toCarriagewayId)?.toJunctionId ?? "",
        );
        const junction = junctionById.get(movement.junctionId);
        if (from && to && junction) {
          const nodeId = `n:${junction.x},${junction.y}`;
          const views = this.leftTurnViews.get(nodeId) ?? [];
          views.push({
            id: movement.id,
            from: compass(from.x - junction.x, from.y - junction.y),
            to: compass(to.x - junction.x, to.y - junction.y),
          });
          this.leftTurnViews.set(nodeId, views);
        }
      }
      this.movementByTurn.set(
        `${movement.junctionId}|${movement.fromCarriagewayId}|${movement.toCarriagewayId}`,
        movement.id,
      );
    }
  }
}

// ---- 3R kernel invariant: transportation-3r-consistent.

/** Kernel cadence (ticks) of the transportation-3r-consistent invariant; matches the
 * 100-tick world-foundation invariant registered beside it in SimulationCoreBase. */
export const TRANSPORTATION_3R_INVARIANT_INTERVAL_TICKS = 100;

/**
 * Everything the transportation-3r-consistent invariant checks, assembled from
 * Transportation3RRuntime's public snapshot APIs (network, intersections,
 * dynamic routing, parking and incidents) plus the kernel tick.
 */
export type Transportation3RConsistencyInput = Readonly<{
  tick: number;
  network: TransportNetworkSnapshot;
  privateCarLeftTurnBans?: readonly string[];
  intersections: IntersectionControlSnapshot;
  dynamicRouting: DynamicRoutingSnapshot;
  parking: ParkingAuthoritySnapshot;
  incidents: TransportationIncidentSnapshot;
}>;

function transportation3RSafeCount(value: number, label: string): void {
  if (!Number.isSafeInteger(value) || value < 0) {
    throw new Error(
      `transportation 3R ${label} must be a non-negative safe integer`,
    );
  }
}

function transportation3RIndex<T extends { id: string }>(
  items: readonly T[],
  label: string,
): Map<string, T> {
  const result = new Map<string, T>();
  for (const item of items) {
    if (item.id.length === 0) {
      throw new Error(`transportation 3R ${label} id must be non-empty`);
    }
    if (result.has(item.id)) {
      throw new Error(`transportation 3R duplicate ${label} id: ${item.id}`);
    }
    result.set(item.id, item);
  }
  return result;
}

function transportation3RUniqueReferences(
  values: readonly string[],
  label: string,
): void {
  if (new Set(values).size !== values.length) {
    throw new Error(`transportation 3R ${label} contains duplicate references`);
  }
  if (values.some((value) => value.length === 0)) {
    throw new Error(`transportation 3R ${label} contains an empty id`);
  }
}

/**
 * Pure snapshot validator behind the `transportation-3r-consistent` kernel
 * invariant: unique network ids and safe-integer revisions/counts, segment,
 * carriageway, lane and movement reference integrity in both directions,
 * signal-control and signal-timing entries, queue, pending-release and
 * service-credit references to existing junctions and movements with no
 * vehicle queued twice, last
 * stepped ticks for existing junctions, sane dynamic-routing cost values
 * with record and blocked keys naming existing carriageways and movements,
 * parking occupancy within capacity with reservations against existing
 * facilities not exceeding occupied spaces and release ticks still in the
 * future, curb regulation overrides naming known segments with allowed
 * regulations and no duplicates, incident tick/capacity sanity with
 * endTick after startTick, and
 * active incidents referencing existing segments and lanes. It only reads
 * the assembled snapshots, so it cannot trigger rebuilds or mutate caches.
 *
 * Deliberately not checked, because the owning systems can legitimately
 * hold them at a tick boundary (each verified against the live systems):
 * - ended incident segment/lane existence: a network rebuild ends active
 *   incidents whose segment or lane vanished, but ended incidents stay in
 *   history until generateCrashes prunes them after their window plus
 *   history, and history is only persisted and read for statistics, never
 *   for routing or capacity effects (those use the active view).
 * - incident startTick <= now: canonicalIncident does not bound startTick by
 *   the current tick and the active view treats future incidents as
 *   scheduled but inactive, so a future start is a representable state.
 *   A future incident whose segment or lane has vanished is not checked
 *   here either; the network-rebuild and save-restore reconciles remove
 *   such incidents outright (they never happened) so they cannot become
 *   active later with a dangling reference.
 * - parking destinationId -> existing building: syncManaged deliberately
 *   retires a vanished facility that still holds vehicles (legal=false) and
 *   deletes unoccupied facilities only at the next inventory sync.
 * - signal phase index: no phase is stored; movementPermission derives it
 *   from the tick, the junction's effective timing and its phase offset, so
 *   there is no persisted index to range-check. The persisted timing config
 *   itself (durations summing to the cycle, offset in range) is checked in
 *   the intersections section below.
 */
export function validateTransportation3R(
  input: Transportation3RConsistencyInput,
): void {
  transportation3RSafeCount(input.tick, "tick");
  const { network } = input;
  transportation3RSafeCount(network.topologyRevision, "topologyRevision");
  transportation3RSafeCount(network.costEpoch, "network costEpoch");

  const junctions = transportation3RIndex(network.junctions, "junction");
  const segments = transportation3RIndex(network.segments, "segment");
  const carriageways = transportation3RIndex(
    network.carriageways,
    "carriageway",
  );
  const lanes = transportation3RIndex(network.lanes, "lane");
  const movements = transportation3RIndex(network.movements, "movement");
  for (const id of input.privateCarLeftTurnBans ?? []) {
    const movement = movements.get(id);
    if (
      !movement ||
      movement.turnKind !== "left" ||
      !movement.allowed ||
      (movement.permissions & VEHICLE_PERMISSION.privateCar) !== 0
    )
      throw new Error(
        "transportation 3R turn restriction must reference an enabled left movement without private-car permission",
      );
  }

  for (const segment of network.segments) {
    const missingJunction = !junctions.has(segment.startJunctionId)
      ? segment.startJunctionId
      : !junctions.has(segment.endJunctionId)
        ? segment.endJunctionId
        : undefined;
    if (missingJunction !== undefined) {
      throw new Error(
        `transportation 3R segment ${segment.id} references a missing junction: ${missingJunction}`,
      );
    }
    if (segment.startJunctionId === segment.endJunctionId) {
      throw new Error(
        `transportation 3R segment ${segment.id} endpoints must be distinct`,
      );
    }
    if (!Number.isFinite(segment.lengthMeters) || segment.lengthMeters <= 0) {
      throw new Error(
        `transportation 3R segment ${segment.id} lengthMeters must be positive and finite`,
      );
    }
    if (!Number.isFinite(segment.speedLimitKph) || segment.speedLimitKph < 0) {
      throw new Error(
        `transportation 3R segment ${segment.id} speedLimitKph must be finite and non-negative`,
      );
    }
    if (!Number.isFinite(segment.condition)) {
      throw new Error(
        `transportation 3R segment ${segment.id} condition must be finite`,
      );
    }
    transportation3RUniqueReferences(
      segment.carriagewayIds,
      `segment ${segment.id} carriagewayIds`,
    );
    for (const carriagewayId of segment.carriagewayIds) {
      const carriageway = carriageways.get(carriagewayId);
      if (!carriageway || carriageway.segmentId !== segment.id) {
        throw new Error(
          `transportation 3R segment ${segment.id} references invalid carriageway ${carriagewayId}`,
        );
      }
    }
  }

  for (const carriageway of network.carriageways) {
    const segment = segments.get(carriageway.segmentId);
    if (!segment) {
      throw new Error(
        `transportation 3R carriageway ${carriageway.id} references missing segment ${carriageway.segmentId}`,
      );
    }
    if (!segment.carriagewayIds.includes(carriageway.id)) {
      throw new Error(
        `transportation 3R carriageway ${carriageway.id} is not owned by segment ${segment.id}`,
      );
    }
    const expectedFrom =
      carriageway.direction === "forward"
        ? segment.startJunctionId
        : segment.endJunctionId;
    const expectedTo =
      carriageway.direction === "forward"
        ? segment.endJunctionId
        : segment.startJunctionId;
    if (
      carriageway.fromJunctionId !== expectedFrom ||
      carriageway.toJunctionId !== expectedTo
    ) {
      throw new Error(
        `transportation 3R carriageway ${carriageway.id} endpoints do not match its segment orientation`,
      );
    }
    transportation3RUniqueReferences(
      carriageway.laneIds,
      `carriageway ${carriageway.id} laneIds`,
    );
    const ordinals = new Set<number>();
    for (const laneId of carriageway.laneIds) {
      const lane = lanes.get(laneId);
      if (!lane || lane.carriagewayId !== carriageway.id) {
        throw new Error(
          `transportation 3R carriageway ${carriageway.id} references invalid lane ${laneId}`,
        );
      }
      if (ordinals.has(lane.ordinal)) {
        throw new Error(
          `transportation 3R duplicate lane ordinal ${lane.ordinal} in carriageway ${carriageway.id}`,
        );
      }
      ordinals.add(lane.ordinal);
    }
  }

  for (const lane of network.lanes) {
    const carriageway = carriageways.get(lane.carriagewayId);
    if (!carriageway || !carriageway.laneIds.includes(lane.id)) {
      throw new Error(
        `transportation 3R lane ${lane.id} references invalid carriageway ${lane.carriagewayId}`,
      );
    }
    transportation3RSafeCount(lane.ordinal, `lane ${lane.id} ordinal`);
  }

  for (const movement of network.movements) {
    if (!junctions.has(movement.junctionId)) {
      throw new Error(
        `transportation 3R movement ${movement.id} references missing junction ${movement.junctionId}`,
      );
    }
    const from = carriageways.get(movement.fromCarriagewayId);
    const to = carriageways.get(movement.toCarriagewayId);
    if (!from || !to) {
      throw new Error(
        `transportation 3R movement ${movement.id} references a missing carriageway`,
      );
    }
    if (from.toJunctionId !== movement.junctionId) {
      throw new Error(
        `transportation 3R movement ${movement.id} incoming carriageway must terminate at junction ${movement.junctionId}`,
      );
    }
    if (to.fromJunctionId !== movement.junctionId) {
      throw new Error(
        `transportation 3R movement ${movement.id} outgoing carriageway must originate at junction ${movement.junctionId}`,
      );
    }
    if (movement.fromLaneIds.length === 0 || movement.toLaneIds.length === 0) {
      throw new Error(
        `transportation 3R movement ${movement.id} must reference incoming and outgoing lanes`,
      );
    }
    transportation3RUniqueReferences(
      movement.fromLaneIds,
      `movement ${movement.id} incoming laneIds`,
    );
    transportation3RUniqueReferences(
      movement.toLaneIds,
      `movement ${movement.id} outgoing laneIds`,
    );
    for (const laneId of movement.fromLaneIds) {
      if (!from.laneIds.includes(laneId)) {
        throw new Error(
          `transportation 3R movement ${movement.id} incoming lane ${laneId} belongs to the wrong carriageway`,
        );
      }
    }
    for (const laneId of movement.toLaneIds) {
      if (!to.laneIds.includes(laneId)) {
        throw new Error(
          `transportation 3R movement ${movement.id} outgoing lane ${laneId} belongs to the wrong carriageway`,
        );
      }
    }
  }

  const { intersections } = input;
  const controlJunctions = new Set<string>();
  for (const control of intersections.controls) {
    if (!junctions.has(control.junctionId)) {
      throw new Error(
        `transportation 3R signal control references unknown junction: ${control.junctionId}`,
      );
    }
    if (controlJunctions.has(control.junctionId)) {
      throw new Error(
        `transportation 3R duplicate signal control for junction: ${control.junctionId}`,
      );
    }
    controlJunctions.add(control.junctionId);
  }

  const signalTimingJunctions = new Set<string>();
  // Only an absent field means no overrides: a present null (or any other
  // non-array) is corrupt state, reported as such instead of a TypeError.
  const rawSignalTimings: unknown = intersections.signalTimings;
  if (rawSignalTimings !== undefined && !Array.isArray(rawSignalTimings)) {
    throw new Error("transportation 3R signalTimings must be an array");
  }
  for (const entry of rawSignalTimings ?? []) {
    if (typeof entry !== "object" || entry === null || Array.isArray(entry)) {
      throw new Error(
        "transportation 3R signal timing entry must be an object",
      );
    }
    if (!junctions.has(entry.junctionId)) {
      throw new Error(
        `transportation 3R signal timing references unknown junction: ${entry.junctionId}`,
      );
    }
    if (signalTimingJunctions.has(entry.junctionId)) {
      throw new Error(
        `transportation 3R duplicate signal timing for junction: ${entry.junctionId}`,
      );
    }
    signalTimingJunctions.add(entry.junctionId);
    validateSignalTiming(
      entry.timing,
      `transportation 3R signal timing for junction ${entry.junctionId}`,
    );
  }

  const queuedOrReleasedVehicles = new Set<string>();
  const queueMovements = new Set<string>();
  for (const queue of intersections.queues) {
    if (!movements.has(queue.movementId)) {
      throw new Error(
        `transportation 3R queue references unknown movement: ${queue.movementId}`,
      );
    }
    if (queueMovements.has(queue.movementId)) {
      throw new Error(
        `transportation 3R duplicate queue for movement: ${queue.movementId}`,
      );
    }
    queueMovements.add(queue.movementId);
    for (const entry of queue.entries) {
      if (queuedOrReleasedVehicles.has(entry.vehicleId)) {
        throw new Error(
          `transportation 3R vehicle ${entry.vehicleId} is queued or released more than once`,
        );
      }
      queuedOrReleasedVehicles.add(entry.vehicleId);
      transportation3RSafeCount(
        entry.queuedTick,
        `queue entry for vehicle ${entry.vehicleId} queuedTick`,
      );
      if (!Number.isFinite(entry.travelerWeight) || entry.travelerWeight <= 0) {
        throw new Error(
          `transportation 3R queue entry for vehicle ${entry.vehicleId} travelerWeight must be positive and finite`,
        );
      }
    }
  }

  for (const pending of intersections.pendingReleased) {
    if (!junctions.has(pending.junctionId)) {
      throw new Error(
        `transportation 3R pending release references unknown junction: ${pending.junctionId}`,
      );
    }
    for (const release of pending.releases) {
      const movement = movements.get(release.movementId);
      if (!movement) {
        throw new Error(
          `transportation 3R pending release references unknown movement: ${release.movementId}`,
        );
      }
      if (movement.junctionId !== pending.junctionId) {
        throw new Error(
          `transportation 3R pending release vehicle ${release.vehicleId} movement ${release.movementId} belongs to a different junction`,
        );
      }
      if (queuedOrReleasedVehicles.has(release.vehicleId)) {
        throw new Error(
          `transportation 3R vehicle ${release.vehicleId} is queued or released more than once`,
        );
      }
      queuedOrReleasedVehicles.add(release.vehicleId);
    }
  }

  const creditMovements = new Set<string>();
  for (const credit of intersections.serviceCredits) {
    if (!movements.has(credit.movementId)) {
      throw new Error(
        `transportation 3R service credit references unknown movement: ${credit.movementId}`,
      );
    }
    if (creditMovements.has(credit.movementId)) {
      throw new Error(
        `transportation 3R duplicate service credit for movement: ${credit.movementId}`,
      );
    }
    creditMovements.add(credit.movementId);
    if (!Number.isFinite(credit.credit) || credit.credit < 0) {
      throw new Error(
        `transportation 3R service credit for movement ${credit.movementId} must be finite and non-negative`,
      );
    }
  }

  const steppedJunctions = new Set<string>();
  for (const stepped of intersections.lastSteppedTicks) {
    if (steppedJunctions.has(stepped.junctionId)) {
      throw new Error(
        `transportation 3R duplicate last stepped tick for junction: ${stepped.junctionId}`,
      );
    }
    steppedJunctions.add(stepped.junctionId);
    if (!junctions.has(stepped.junctionId)) {
      throw new Error(
        `transportation 3R last stepped tick references unknown junction: ${stepped.junctionId}`,
      );
    }
    transportation3RSafeCount(
      stepped.tick,
      `last stepped tick for junction ${stepped.junctionId}`,
    );
  }

  const { dynamicRouting } = input;
  transportation3RSafeCount(
    dynamicRouting.costEpoch,
    "dynamic routing costEpoch",
  );
  for (const [label, record] of [
    [
      "travelTimeTicksByCarriageway",
      dynamicRouting.state.travelTimeTicksByCarriageway,
    ],
    [
      "congestionPenaltyTicksByCarriageway",
      dynamicRouting.state.congestionPenaltyTicksByCarriageway,
    ],
    [
      "incidentPenaltyTicksByCarriageway",
      dynamicRouting.state.incidentPenaltyTicksByCarriageway,
    ],
  ] as const) {
    for (const [key, value] of Object.entries(record)) {
      if (key.length === 0) {
        throw new Error(
          `transportation 3R ${label} contains an empty carriageway id`,
        );
      }
      if (!Number.isFinite(value) || value < 0) {
        throw new Error(
          `transportation 3R ${label}.${key} must be finite and non-negative`,
        );
      }
      if (!carriageways.has(key)) {
        throw new Error(
          `transportation 3R ${label}.${key} references unknown carriageway`,
        );
      }
    }
  }
  transportation3RUniqueReferences(
    dynamicRouting.state.blockedCarriagewayIds,
    "blockedCarriagewayIds",
  );
  transportation3RUniqueReferences(
    dynamicRouting.state.blockedMovementIds,
    "blockedMovementIds",
  );
  for (const id of dynamicRouting.state.blockedCarriagewayIds) {
    if (!carriageways.has(id)) {
      throw new Error(
        `transportation 3R blockedCarriagewayIds references unknown carriageway: ${id}`,
      );
    }
  }
  for (const id of dynamicRouting.state.blockedMovementIds) {
    if (!movements.has(id)) {
      throw new Error(
        `transportation 3R blockedMovementIds references unknown movement: ${id}`,
      );
    }
  }

  const { parking } = input;
  const facilities = transportation3RIndex(
    parking.facilities,
    "parking facility",
  );
  for (const facility of parking.facilities) {
    if (facility.destinationId.length === 0) {
      throw new Error(
        `transportation 3R parking facility ${facility.id} destinationId must be non-empty`,
      );
    }
    transportation3RSafeCount(
      facility.capacity,
      `parking facility ${facility.id} capacity`,
    );
    transportation3RSafeCount(
      facility.occupied,
      `parking facility ${facility.id} occupied`,
    );
    if (facility.occupied > facility.capacity) {
      throw new Error(
        `transportation 3R parking facility ${facility.id} occupied ${facility.occupied} exceeds capacity ${facility.capacity}`,
      );
    }
    if (!Number.isFinite(facility.pricePerTrip) || facility.pricePerTrip < 0) {
      throw new Error(
        `transportation 3R parking facility ${facility.id} pricePerTrip must be finite and non-negative`,
      );
    }
    if (
      !Number.isFinite(facility.baseSearchTicks) ||
      facility.baseSearchTicks < 0
    ) {
      throw new Error(
        `transportation 3R parking facility ${facility.id} baseSearchTicks must be finite and non-negative`,
      );
    }
  }
  const reservedVehicles = new Set<string>();
  const reservationsByFacility = new Map<string, number>();
  for (const reservation of parking.reservations) {
    if (reservation.vehicleId.length === 0) {
      throw new Error(
        "transportation 3R parking reservation vehicleId must be non-empty",
      );
    }
    if (reservedVehicles.has(reservation.vehicleId)) {
      throw new Error(
        `transportation 3R duplicate parking reservation vehicle: ${reservation.vehicleId}`,
      );
    }
    reservedVehicles.add(reservation.vehicleId);
    if (!facilities.has(reservation.facilityId)) {
      throw new Error(
        `transportation 3R parking reservation ${reservation.vehicleId} references unknown facility: ${reservation.facilityId}`,
      );
    }
    reservationsByFacility.set(
      reservation.facilityId,
      (reservationsByFacility.get(reservation.facilityId) ?? 0) + 1,
    );
    if (reservation.releaseTick !== undefined) {
      transportation3RSafeCount(
        reservation.releaseTick,
        `parking reservation ${reservation.vehicleId} releaseTick`,
      );
      if (reservation.releaseTick <= input.tick) {
        throw new Error(
          `transportation 3R parking reservation ${reservation.vehicleId} releaseTick must be after the current tick`,
        );
      }
    }
  }
  for (const facilityId of [...reservationsByFacility.keys()].sort()) {
    const facility = facilities.get(facilityId)!;
    if (reservationsByFacility.get(facilityId)! > facility.occupied) {
      throw new Error(
        `transportation 3R parking facility ${facilityId} has more reservations than occupied spaces`,
      );
    }
  }
  if (
    parking.meterRateMultiplier !== undefined &&
    (!Number.isFinite(parking.meterRateMultiplier) ||
      parking.meterRateMultiplier < PARKING_METER_RATE_RANGE.min ||
      parking.meterRateMultiplier > PARKING_METER_RATE_RANGE.max)
  ) {
    throw new Error(
      `transportation 3R parking meterRateMultiplier ${parking.meterRateMultiplier} must be within ${PARKING_METER_RATE_RANGE.min}..${PARKING_METER_RATE_RANGE.max}`,
    );
  }
  // Curb overrides name street segments by road cell; every road cell is a
  // junction in the legacy projection, so the junction cells are the known
  // segments. Only an absent field means no overrides.
  const rawCurbOverrides: unknown = parking.curbRegulationOverrides;
  if (rawCurbOverrides !== undefined && !Array.isArray(rawCurbOverrides)) {
    throw new Error(
      "transportation 3R curbRegulationOverrides must be an array",
    );
  }
  const knownSegments = new Set(
    network.junctions.map((junction) => `${junction.x},${junction.y}`),
  );
  const curbOverrideSegments = new Set<string>();
  for (const entry of rawCurbOverrides ?? []) {
    if (typeof entry !== "object" || entry === null || Array.isArray(entry)) {
      throw new Error(
        "transportation 3R curb regulation override entry must be an object",
      );
    }
    const { segmentId, regulation } = entry as {
      segmentId?: unknown;
      regulation?: unknown;
    };
    if (typeof segmentId !== "string" || segmentId.length === 0) {
      throw new Error(
        "transportation 3R curb regulation override segmentId must be a non-empty string",
      );
    }
    if (!knownSegments.has(segmentId)) {
      throw new Error(
        `transportation 3R curb regulation override references unknown segment: ${segmentId}`,
      );
    }
    if (curbOverrideSegments.has(segmentId)) {
      throw new Error(
        `transportation 3R duplicate curb regulation override for segment: ${segmentId}`,
      );
    }
    curbOverrideSegments.add(segmentId);
    if (!isCurbRegulation(regulation)) {
      throw new Error(
        `transportation 3R unknown curb regulation: ${String(regulation)}`,
      );
    }
  }

  const { incidents } = input;
  transportation3RSafeCount(incidents.currentTick, "incidents currentTick");
  transportation3RIndex(incidents.incidents, "incident");
  for (const incident of incidents.incidents) {
    if (incident.segmentId.length === 0) {
      throw new Error(
        `transportation 3R incident ${incident.id} segmentId must be non-empty`,
      );
    }
    transportation3RSafeCount(
      incident.startTick,
      `incident ${incident.id} startTick`,
    );
    transportation3RSafeCount(
      incident.endTick,
      `incident ${incident.id} endTick`,
    );
    if (incident.endTick <= incident.startTick) {
      throw new Error(
        `transportation 3R incident ${incident.id} endTick must be greater than startTick`,
      );
    }
    if (
      !Number.isFinite(incident.capacityMultiplier) ||
      incident.capacityMultiplier < 0 ||
      incident.capacityMultiplier > 1
    ) {
      throw new Error(
        `transportation 3R incident ${incident.id} capacityMultiplier must be within 0..1`,
      );
    }
    if (
      !Number.isFinite(incident.traversalPenaltyTicks) ||
      incident.traversalPenaltyTicks < 0
    ) {
      throw new Error(
        `transportation 3R incident ${incident.id} traversalPenaltyTicks must be finite and non-negative`,
      );
    }
    transportation3RUniqueReferences(
      incident.laneIds,
      `incident ${incident.id} laneIds`,
    );
    // Only active incidents are checked: ended incidents are history and may
    // keep referencing a segment or lane demolished after they ended. Active
    // is the incident system's own definition (its currentTick), matching
    // active() and the effects view.
    const isActive =
      incident.startTick <= incidents.currentTick &&
      incidents.currentTick < incident.endTick;
    if (isActive) {
      if (!segments.has(incident.segmentId)) {
        throw new Error(
          `transportation 3R active incident ${incident.id} references missing segment: ${incident.segmentId}`,
        );
      }
      for (const laneId of incident.laneIds) {
        if (!lanes.has(laneId)) {
          throw new Error(
            `transportation 3R active incident ${incident.id} references missing lane: ${laneId}`,
          );
        }
      }
    }
  }
}
