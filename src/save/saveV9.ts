import type { BuildingV2 } from "../simulation/buildings/BuildingTypes.ts";
import type { SimulationCore } from "../simulation/core/SimulationCore.ts";
import type { PropertyMarketSnapshot } from "../simulation/development/PropertyMarketSystem.ts";
import type { ParcelZoningAssignment } from "../simulation/zoning/ZoningTypes.ts";
import type { CadastralSnapshot } from "../world/cadastre/CadastralTypes.ts";
import { hydrateCoreV8, type SaveV8, serializeCoreV8 } from "./saveV8.ts";
import type { DynamicRoutingSnapshot } from "../simulation/transportation/MovementAwarePathfindingSystem.ts";
import {
  validateSignalTiming,
  type IntersectionControlSnapshot,
} from "../simulation/traffic/IntersectionSystem.ts";
import type { ParkingAuthoritySnapshot } from "../simulation/transportation/TransportNetworkStore.ts";
import type {
  PavementWearRow,
  TransportationIncidentSnapshot,
} from "../simulation/transportation/TransportNetworkStore.ts";
import {
  endActiveIncidentsWithMissingReferences,
  isCurbRegulation,
} from "../simulation/transportation/TransportNetworkStore.ts";
import type { CivicInstitutionsSnapshot } from "../simulation/services/ServiceFacilitySystem.ts";
import type { TransitFleetSnapshot } from "../simulation/transit/TransitOperationsSystem.ts";
import type { FirmAccountsSnapshot } from "../simulation/economy/EconomyScheduler.ts";
import {
  validateHouseholdsAgainstHousing,
  type HouseholdSnapshot,
  type LifeCycleSnapshot,
} from "../simulation/population/PopulationSystem.ts";
import {
  RealEstateRegistry,
  developmentPostedCentsAt,
  developmentPostedTargetsCents,
  type DevelopmentFinanceSnapshot,
  type PlanningSnapshot,
  type RedevelopmentSnapshot,
  type MortgageSnapshot,
  type PropertyMarketsSnapshot,
  type RealEstateSnapshot,
} from "../simulation/development/PropertyMarketSystem.ts";
import { REAL_ESTATE_RULES } from "../data/economy.ts";
import type {
  WastewaterSnapshot,
  WaterSupplySnapshot,
} from "../simulation/utilities/UtilitySystem.ts";

export type SaveV9 = Omit<SaveV8, "saveVersion" | "gameVersion"> &
  Readonly<{
    saveVersion: 9;
    gameVersion: "0.9.0-urban-fabric";
    urbanFabric: CadastralSnapshot;
    zoningV2: Readonly<{
      parcelAssignments: readonly ParcelZoningAssignment[];
    }>;
    buildingsV2: readonly BuildingV2[];
    propertyMarket: PropertyMarketSnapshot;
  }>;

export function serializeCoreV9(
  core: SimulationCore,
  baseV8: SaveV8 = serializeCoreV8(core),
): SaveV9 {
  return {
    ...baseV8,
    saveVersion: 9,
    gameVersion: "0.9.0-urban-fabric",
    urbanFabric: core.cadastre.snapshot(),
    zoningV2: Object.freeze({
      parcelAssignments: core.zoning.listParcelAssignments(),
    }),
    buildingsV2: core.buildings.listV2(),
    propertyMarket: core.propertyMarket.snapshot(),
  };
}

export function hydrateCoreV9(input: unknown): SimulationCore {
  if (!isRecord(input) || input.saveVersion !== 9) return hydrateCoreV8(input);
  if (input.gameVersion !== "0.9.0-urban-fabric")
    throw new Error("invalid V9 game version");
  if (!isRecord(input.urbanFabric))
    throw new Error("urbanFabric must be an object");
  if (
    !isRecord(input.zoningV2) ||
    !Array.isArray(input.zoningV2.parcelAssignments)
  )
    throw new Error("zoningV2 parcel assignments must be an array");
  if (!Array.isArray(input.buildingsV2))
    throw new Error("buildingsV2 must be an array");
  if (!isRecord(input.propertyMarket))
    throw new Error("propertyMarket must be an object");
  validateAdversarialState(input);

  const save = input as unknown as SaveV9;
  validateRawUrbanFabricReferences(save);
  const {
    urbanFabric: _urbanFabric,
    zoningV2: _zoningV2,
    buildingsV2: _buildingsV2,
    propertyMarket: _propertyMarket,
    ...withoutUrbanFabric
  } = save;
  const v8: SaveV8 = {
    ...withoutUrbanFabric,
    saveVersion: 8,
    gameVersion: "0.8.0-world-foundation",
  };
  const core = hydrateCoreV8(v8);

  core.cadastre.replaceSnapshot(save.urbanFabric);
  core.lots.rebuildFromCadastre(core.cadastre, (parcel) => {
    const zone = parcel.zoningDistrictId;
    return zone === "residential" ||
      zone === "commercial" ||
      zone === "industrial"
      ? zone
      : undefined;
  });
  const historicalParcelIds = new Set(
    core.cadastre.listLineage().flatMap((event) => event.sourceParcelIds),
  );
  validateUrbanFabricReferences(
    core,
    save.zoningV2.parcelAssignments,
    save.buildingsV2,
    save.propertyMarket,
    historicalParcelIds,
  );
  core.zoning.restoreParcelAssignments(save.zoningV2.parcelAssignments);
  core.buildings.restoreV2(save.buildingsV2);
  core.propertyMarket.restore(save.propertyMarket, {
    isHistoricalParcelId: (parcelId) => historicalParcelIds.has(parcelId),
  });
  return core;
}

function validateAdversarialState(root: Record<string, unknown>): void {
  validateFiniteAndLocalIds(root, "save");
  validateTransitState(root);
  validateEconomyState(root);
  validateUrbanFabricShape(root);
}

function validateFiniteAndLocalIds(value: unknown, path: string): void {
  if (typeof value === "number") {
    if (!Number.isFinite(value))
      throw new Error(`${path} contains non-finite number`);
    return;
  }
  if (Array.isArray(value)) {
    const ids = new Set<string>();
    for (let index = 0; index < value.length; index++) {
      const item = value[index];
      if (isRecord(item) && "id" in item) {
        if (typeof item.id !== "string" || item.id.trim().length === 0)
          throw new Error(`${path}[${index}] has invalid id`);
        if (ids.has(item.id))
          throw new Error(`${path} contains duplicate id: ${item.id}`);
        ids.add(item.id);
      }
      validateFiniteAndLocalIds(item, `${path}[${index}]`);
    }
    return;
  }
  if (!isRecord(value)) return;
  for (const [key, child] of Object.entries(value))
    validateFiniteAndLocalIds(child, `${path}.${key}`);
}

function validateUrbanFabricShape(root: Record<string, unknown>): void {
  const urban = requireRecord(root.urbanFabric, "urbanFabric");
  const parcels = requireArray(urban.parcels, "urbanFabric.parcels");
  const parcelIds = new Set<string>();
  for (const raw of parcels) {
    const parcel = requireRecord(raw, "urbanFabric parcel");
    const id = requireNonEmptyString(parcel.id, "urbanFabric parcel id");
    parcelIds.add(id);
  }
  const zoning = requireRecord(root.zoningV2, "zoningV2");
  const assignmentKeys = new Set<string>();
  for (const raw of requireArray(
    zoning.parcelAssignments,
    "zoningV2.parcelAssignments",
  )) {
    const assignment = requireRecord(raw, "zoning assignment");
    const parcelId = requireNonEmptyString(
      assignment.parcelId,
      "zoning assignment parcelId",
    );
    if (assignmentKeys.has(parcelId))
      throw new Error(`duplicate parcel zoning assignment: ${parcelId}`);
    assignmentKeys.add(parcelId);
  }
  const property = requireRecord(root.propertyMarket, "propertyMarket");
  const holdingKeys = new Set<string>();
  for (const raw of requireArray(
    property.holdings,
    "propertyMarket.holdings",
  )) {
    const holding = requireRecord(raw, "property holding");
    const parcelId = requireNonEmptyString(
      holding.parcelId,
      "property holding parcelId",
    );
    if (holdingKeys.has(parcelId))
      throw new Error(`duplicate property holding: ${parcelId}`);
    holdingKeys.add(parcelId);
  }
  for (const raw of requireArray(root.buildingsV2, "buildingsV2")) {
    const building = requireRecord(raw, "canonical building");
    const parcelRefs = requireArray(
      building.parcelIds,
      `building ${String(building.id)} parcelIds`,
    );
    if (parcelRefs.length === 0)
      throw new Error(`building ${String(building.id)} has no parcels`);
    const unique = new Set<string>();
    for (const value of parcelRefs) {
      const parcelId = requireNonEmptyString(
        value,
        `building ${String(building.id)} parcelId`,
      );
      if (unique.has(parcelId))
        throw new Error(
          `building ${String(building.id)} has duplicate parcel: ${parcelId}`,
        );
      unique.add(parcelId);
    }
  }
}

function validateRawUrbanFabricReferences(save: SaveV9): void {
  const parcelIds = new Set(
    save.urbanFabric.parcels.map((parcel) => parcel.id),
  );
  const historicalIds = new Set(
    save.urbanFabric.lineage.flatMap((event) => event.sourceParcelIds),
  );
  const requireParcel = (parcelId: string, source: string): void => {
    if (!parcelIds.has(parcelId))
      throw new Error(`${source} references missing parcel: ${parcelId}`);
  };
  for (const assignment of save.zoningV2.parcelAssignments)
    requireParcel(assignment.parcelId, "zoning assignment");
  for (const building of save.buildingsV2)
    for (const parcelId of building.parcelIds)
      requireParcel(parcelId, `building ${building.id}`);
  for (const holding of save.propertyMarket.holdings)
    requireParcel(holding.parcelId, "property holding");
  for (const transaction of save.propertyMarket.transactions) {
    for (const parcelId of transaction.parcelIds) {
      if (!parcelIds.has(parcelId) && !historicalIds.has(parcelId))
        throw new Error(
          `property transaction ${transaction.id} references unknown parcel history: ${parcelId}`,
        );
    }
  }
}

function validateTransitState(root: Record<string, unknown>): void {
  if (!isRecord(root.transit)) return;
  const transit = root.transit;
  const network = requireRecord(transit.network, "transit.network");
  const mobility = requireRecord(transit.mobility, "transit.mobility");
  const stopIds = new Set(
    requireArray(network.stops, "transit.network.stops").map((raw) =>
      requireNonEmptyString(
        requireRecord(raw, "transit stop").id,
        "transit stop id",
      ),
    ),
  );
  const lineRecords = requireArray(network.lines, "transit.network.lines").map(
    (raw) => requireRecord(raw, "transit line"),
  );
  const lineIds = new Set(
    lineRecords.map((line) =>
      requireNonEmptyString(line.id, "transit line id"),
    ),
  );
  for (const line of lineRecords) {
    const seenStops = new Set<string>();
    for (const value of requireArray(
      line.stopIds,
      `transit line ${String(line.id)} stopIds`,
    )) {
      const stopId = requireNonEmptyString(value, "transit line stop id");
      if (!stopIds.has(stopId))
        throw new Error(`transit line references missing stop: ${stopId}`);
      if (seenStops.has(stopId))
        throw new Error(`transit line contains duplicate stop: ${stopId}`);
      seenStops.add(stopId);
    }
  }

  const passengers = requireRecord(
    mobility.passengers,
    "transit.mobility.passengers",
  );
  const vehicles = requireRecord(
    mobility.vehicles,
    "transit.mobility.vehicles",
  );
  const operations = requireRecord(
    mobility.operations,
    "transit.mobility.operations",
  );
  const queueKeys = new Set<string>();
  const cohortIds = new Set<string>();
  const validateCohort = (raw: unknown, source: string): void => {
    const cohort = requireRecord(raw, source);
    const id = requireNonEmptyString(cohort.id, `${source} id`);
    if (cohortIds.has(id))
      throw new Error(`duplicate transit passenger cohort: ${id}`);
    cohortIds.add(id);
    const lineId = requireNonEmptyString(cohort.lineId, `${source} lineId`);
    const boardingStopId = requireNonEmptyString(
      cohort.boardingStopId,
      `${source} boardingStopId`,
    );
    const alightingStopId = requireNonEmptyString(
      cohort.alightingStopId,
      `${source} alightingStopId`,
    );
    if (
      !lineIds.has(lineId) ||
      !stopIds.has(boardingStopId) ||
      !stopIds.has(alightingStopId)
    )
      throw new Error("invalid transit passenger reference");
    for (const legRaw of requireArray(
      cohort.transferLegs,
      `${source} transferLegs`,
    )) {
      const leg = requireRecord(legRaw, "transit transfer leg");
      const legLineId = requireNonEmptyString(
        leg.lineId,
        "transit transfer lineId",
      );
      const legBoard = requireNonEmptyString(
        leg.boardingStopId,
        "transit transfer boardingStopId",
      );
      const legAlight = requireNonEmptyString(
        leg.alightingStopId,
        "transit transfer alightingStopId",
      );
      if (
        !lineIds.has(legLineId) ||
        !stopIds.has(legBoard) ||
        !stopIds.has(legAlight)
      )
        throw new Error("invalid transit transfer reference");
    }
  };
  for (const raw of requireArray(
    passengers.queues,
    "transit passenger queues",
  )) {
    const queue = requireRecord(raw, "transit passenger queue");
    const stopId = requireNonEmptyString(queue.stopId, "transit queue stopId");
    const lineId = requireNonEmptyString(queue.lineId, "transit queue lineId");
    const directionKey = requireNonEmptyString(
      queue.directionKey,
      "transit queue directionKey",
    );
    const key = `${stopId}|${lineId}|${directionKey}`;
    if (queueKeys.has(key))
      throw new Error(`duplicate transit passenger queue: ${key}`);
    queueKeys.add(key);
    if (!stopIds.has(stopId) || !lineIds.has(lineId))
      throw new Error("invalid transit queue reference");
    for (const cohort of requireArray(queue.cohorts, "transit queue cohorts"))
      validateCohort(cohort, "transit queue cohort");
  }
  for (const raw of requireArray(vehicles.vehicles, "transit vehicles")) {
    const vehicle = requireRecord(raw, "transit vehicle");
    const lineId = requireNonEmptyString(
      vehicle.lineId,
      "transit vehicle lineId",
    );
    if (!lineIds.has(lineId))
      throw new Error("invalid transit vehicle line reference");
    for (const cohort of requireArray(
      vehicle.onboard,
      "transit vehicle onboard",
    ))
      validateCohort(cohort, "onboard transit cohort");
  }
  const operationLines = new Set<string>();
  for (const raw of requireArray(operations.lines, "transit operation lines")) {
    const row = requireRecord(raw, "transit operation line");
    const lineId = requireNonEmptyString(
      row.lineId,
      "transit operation lineId",
    );
    if (!lineIds.has(lineId))
      throw new Error("invalid transit operations line reference");
    if (operationLines.has(lineId))
      throw new Error(`duplicate transit operations line: ${lineId}`);
    operationLines.add(lineId);
  }
}

function validateEconomyState(root: Record<string, unknown>): void {
  if (!isRecord(root.economyDomain)) return;
  const economy = root.economyDomain;
  const inventories = requireRecord(
    economy.inventories,
    "economyDomain.inventories",
  );
  const inventoryKeys = new Set<string>();
  for (const raw of requireArray(
    inventories.records,
    "economy inventory records",
  )) {
    const row = requireRecord(raw, "economy inventory record");
    const firmId = requireNonEmptyString(
      row.firmId,
      "economy inventory firmId",
    );
    const commodity = requireNonEmptyString(
      row.commodity,
      "economy inventory commodity",
    );
    const key = `${firmId}|${commodity}`;
    if (inventoryKeys.has(key))
      throw new Error(`duplicate economy inventory record: ${key}`);
    inventoryKeys.add(key);
  }
  const shipmentIds = new Set<string>();
  for (const raw of requireArray(inventories.cargo, "economy cargo")) {
    const cargo = requireRecord(raw, "economy cargo row");
    const token = requireRecord(cargo.token, "economy cargo token");
    const shipmentId = requireNonEmptyString(
      token.shipmentId,
      "economy cargo shipmentId",
    );
    if (shipmentIds.has(shipmentId))
      throw new Error(`duplicate economy cargo shipment: ${shipmentId}`);
    shipmentIds.add(shipmentId);
  }
  const financialFirmIds = new Set<string>();
  for (const raw of requireArray(economy.financials, "economy financials")) {
    const row = requireRecord(raw, "economy financial row");
    const firmId = requireNonEmptyString(
      row.firmId,
      "economy financial firmId",
    );
    if (financialFirmIds.has(firmId))
      throw new Error(`duplicate economy financial firm reference: ${firmId}`);
    financialFirmIds.add(firmId);
  }
}

function validateUrbanFabricReferences(
  core: SimulationCore,
  assignments: readonly ParcelZoningAssignment[],
  buildings: readonly BuildingV2[],
  propertyMarket: PropertyMarketSnapshot,
  historicalParcelIds: ReadonlySet<string>,
): void {
  const requireParcel = (parcelId: string, source: string): void => {
    if (!core.cadastre.getParcel(parcelId))
      throw new Error(`${source} references missing parcel: ${parcelId}`);
  };
  const requireHistoricalParcel = (parcelId: string, source: string): void => {
    if (
      !core.cadastre.getParcel(parcelId) &&
      !historicalParcelIds.has(parcelId)
    )
      throw new Error(
        `${source} references unknown parcel history: ${parcelId}`,
      );
  };
  for (const assignment of assignments)
    requireParcel(assignment.parcelId, "zoning assignment");
  for (const building of buildings)
    for (const parcelId of building.parcelIds)
      requireParcel(parcelId, `building ${building.id}`);
  for (const holding of propertyMarket.holdings)
    requireParcel(holding.parcelId, "property holding");
  for (const transaction of propertyMarket.transactions)
    for (const parcelId of transaction.parcelIds)
      requireHistoricalParcel(
        parcelId,
        `property transaction ${transaction.id}`,
      );
}

function requireRecord(value: unknown, name: string): Record<string, unknown> {
  if (!isRecord(value)) throw new Error(`${name} must be an object`);
  return value;
}
function requireArray(value: unknown, name: string): unknown[] {
  if (!Array.isArray(value)) throw new Error(`${name} must be an array`);
  return value;
}
function requireNonEmptyString(value: unknown, name: string): string {
  if (typeof value !== "string" || value.trim().length === 0)
    throw new Error(`${name} must be a non-empty string`);
  return value;
}
function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

// ---- Folded from saveV10.ts (TypeScript file count is frozen during the C++ migration).
export type TransportationSaveStateV10 = Readonly<{
  intersections: IntersectionControlSnapshot;
  dynamicRouting: DynamicRoutingSnapshot;
  incidents: TransportationIncidentSnapshot;
  parking: ParkingAuthoritySnapshot;
}>;

export type SaveV10 = Omit<SaveV9, "saveVersion" | "gameVersion"> &
  Readonly<{
    saveVersion: 10;
    gameVersion: "0.10.0-transportation-3r";
    transportation3R: TransportationSaveStateV10;
  }>;

export function serializeCoreV10(
  core: SimulationCore,
  baseV9: SaveV9 = serializeCoreV9(core),
): SaveV10 {
  core.transportation3R.refreshNetwork(core.roads, core.transportationGraph);
  return Object.freeze({
    ...baseV9,
    saveVersion: 10,
    gameVersion: "0.10.0-transportation-3r",
    transportation3R: Object.freeze({
      intersections: core.transportation3R.intersections.snapshot(),
      dynamicRouting: core.transportation3R.dynamicRouting.snapshot(),
      incidents: core.transportation3R.incidents.snapshot(),
      parking: core.transportation3R.parking.snapshot(),
    }),
  });
}

export function hydrateCoreV10(input: unknown): SimulationCore {
  if (!isRecord(input) || input.saveVersion !== 10) return hydrateCoreV9(input);
  if (input.gameVersion !== "0.10.0-transportation-3r") {
    throw new Error("invalid V10 game version");
  }
  if (!isRecord(input.transportation3R)) {
    throw new Error("transportation3R must be an object");
  }

  const save = input as unknown as SaveV10;
  const { transportation3R: _transportation3R, ...withoutTransportation } =
    save;
  const v9: SaveV9 = {
    ...withoutTransportation,
    saveVersion: 9,
    gameVersion: "0.9.0-urban-fabric",
  };
  const core = hydrateCoreV9(v9);
  core.transportation3R.refreshNetwork(core.roads, core.transportationGraph);
  const transportation3R = pruneStaleTransportationSaveState(
    core,
    save.transportation3R,
  );
  validateTransportationReferences(core, transportation3R);
  core.transportation3R.incidents.restore(transportation3R.incidents);
  core.transportation3R.parking.restore(transportation3R.parking);
  core.transportation3R.dynamicRouting.restore(transportation3R.dynamicRouting);
  core.transportation3R.intersections.restore(transportation3R.intersections);
  return core;
}

/**
 * Cleans references that predate network-rebuild reconciliation out of an
 * old save instead of rejecting it as corrupt: active incidents whose
 * segment or lane has been demolished are ended at the snapshot tick (they
 * stay in history), not-yet-started incidents whose segment or lane has
 * been demolished are removed entirely (they never happened, so they do
 * not belong in history and must not become active later with a dangling
 * reference), while ended incidents are kept as-is even when the road
 * they named is gone, last stepped ticks for demolished junctions are
 * dropped, and dynamic routing record/blocked keys for carriageways and
 * movements that no longer exist are pruned (cost epoch preserved).
 */
function pruneStaleTransportationSaveState(
  core: SimulationCore,
  state: TransportationSaveStateV10,
): TransportationSaveStateV10 {
  const network = core.transportation3R.networkSnapshot();
  const junctionIds = new Set(network.junctions.map((item) => item.id));
  const carriagewayIds = new Set(network.carriageways.map((item) => item.id));
  const movementIds = new Set(network.movements.map((item) => item.id));
  const segmentIds = new Set(network.segments.map((item) => item.id));
  const laneIds = new Set(network.lanes.map((item) => item.id));
  const incidents = endActiveIncidentsWithMissingReferences(
    state.incidents.incidents,
    state.incidents.currentTick,
    segmentIds,
    laneIds,
  );
  const incidentsChanged =
    incidents.length !== state.incidents.incidents.length ||
    incidents.some(
      (incident, index) => incident !== state.incidents.incidents[index],
    );
  const lastSteppedTicks = state.intersections.lastSteppedTicks.filter((item) =>
    junctionIds.has(item.junctionId),
  );
  const filterRoutingRecord = (record: Readonly<Record<string, number>>) => {
    const entries = Object.entries(record).filter(([id]) =>
      carriagewayIds.has(id),
    );
    return {
      record: Object.freeze(Object.fromEntries(entries)),
      changed: entries.length !== Object.keys(record).length,
    };
  };
  const travel = filterRoutingRecord(
    state.dynamicRouting.state.travelTimeTicksByCarriageway,
  );
  const congestion = filterRoutingRecord(
    state.dynamicRouting.state.congestionPenaltyTicksByCarriageway,
  );
  const incidentPenalty = filterRoutingRecord(
    state.dynamicRouting.state.incidentPenaltyTicksByCarriageway,
  );
  const blockedCarriagewayIds =
    state.dynamicRouting.state.blockedCarriagewayIds.filter((id) =>
      carriagewayIds.has(id),
    );
  const blockedMovementIds =
    state.dynamicRouting.state.blockedMovementIds.filter((id) =>
      movementIds.has(id),
    );
  const dynamicRoutingChanged =
    travel.changed ||
    congestion.changed ||
    incidentPenalty.changed ||
    blockedCarriagewayIds.length !==
      state.dynamicRouting.state.blockedCarriagewayIds.length ||
    blockedMovementIds.length !==
      state.dynamicRouting.state.blockedMovementIds.length;
  return Object.freeze({
    intersections:
      lastSteppedTicks.length === state.intersections.lastSteppedTicks.length
        ? state.intersections
        : Object.freeze({
            ...state.intersections,
            lastSteppedTicks: Object.freeze(lastSteppedTicks),
          }),
    dynamicRouting: dynamicRoutingChanged
      ? Object.freeze({
          costEpoch: state.dynamicRouting.costEpoch,
          state: Object.freeze({
            ...state.dynamicRouting.state,
            travelTimeTicksByCarriageway: travel.record,
            congestionPenaltyTicksByCarriageway: congestion.record,
            incidentPenaltyTicksByCarriageway: incidentPenalty.record,
            blockedCarriagewayIds: Object.freeze(blockedCarriagewayIds),
            blockedMovementIds: Object.freeze(blockedMovementIds),
          }),
        })
      : state.dynamicRouting,
    incidents: incidentsChanged
      ? Object.freeze({ currentTick: state.incidents.currentTick, incidents })
      : state.incidents,
    parking: state.parking,
  });
}

function validateTransportationReferences(
  core: SimulationCore,
  state: TransportationSaveStateV10,
): void {
  const network = core.transportation3R.networkSnapshot();
  const junctionIds = new Set(network.junctions.map((item) => item.id));
  const carriagewayIds = new Set(network.carriageways.map((item) => item.id));
  const movementIds = new Set(network.movements.map((item) => item.id));

  for (const control of state.intersections.controls) {
    if (!junctionIds.has(control.junctionId)) {
      throw new Error(
        `V10 intersection control references missing junction: ${control.junctionId}`,
      );
    }
  }
  // Signal timings (Save V24) validate like controls, not like the pruned
  // lastSteppedTicks: junctions are rebuilt from the save's own roads first,
  // so a timing naming a missing junction is an internally inconsistent
  // save. Runs before any restore, so a forged payload commits nothing.
  // Only an absent field means no overrides: a present null (or any other
  // non-array) is corruption, never silently treated as empty.
  const rawSignalTimings: unknown = state.intersections.signalTimings;
  if (rawSignalTimings !== undefined && !Array.isArray(rawSignalTimings)) {
    throw new Error("V24 signal timings must be an array");
  }
  const signalTimingJunctions = new Set<string>();
  for (const entry of rawSignalTimings ?? []) {
    if (typeof entry !== "object" || entry === null || Array.isArray(entry)) {
      throw new Error("V24 signal timing entry must be an object");
    }
    const { junctionId, timing } = entry as {
      junctionId?: unknown;
      timing?: unknown;
    };
    if (typeof junctionId !== "string" || junctionId.length === 0) {
      throw new Error(
        "V24 signal timing junctionId must be a non-empty string",
      );
    }
    if (!junctionIds.has(junctionId)) {
      throw new Error(
        `V24 signal timing references missing junction: ${junctionId}`,
      );
    }
    if (signalTimingJunctions.has(junctionId)) {
      throw new Error(
        `V24 duplicate signal timing for junction: ${junctionId}`,
      );
    }
    signalTimingJunctions.add(junctionId);
    validateSignalTiming(
      timing,
      `V24 signal timing for junction ${junctionId}`,
    );
  }
  for (const queue of state.intersections.queues) {
    if (!movementIds.has(queue.movementId)) {
      throw new Error(
        `V10 intersection queue references missing movement: ${queue.movementId}`,
      );
    }
  }
  for (const pending of state.intersections.pendingReleased) {
    if (!junctionIds.has(pending.junctionId)) {
      throw new Error(
        `V10 released queue references missing junction: ${pending.junctionId}`,
      );
    }
    for (const release of pending.releases) {
      if (!movementIds.has(release.movementId)) {
        throw new Error(
          `V10 released queue references missing movement: ${release.movementId}`,
        );
      }
    }
  }
  for (const item of state.intersections.serviceCredits) {
    if (!movementIds.has(item.movementId)) {
      throw new Error(
        `V10 service credit references missing movement: ${item.movementId}`,
      );
    }
  }
  for (const item of state.intersections.lastSteppedTicks) {
    if (!junctionIds.has(item.junctionId)) {
      throw new Error(
        `V10 stepped tick references missing junction: ${item.junctionId}`,
      );
    }
  }

  for (const id of Object.keys(
    state.dynamicRouting.state.travelTimeTicksByCarriageway,
  )) {
    if (!carriagewayIds.has(id)) {
      throw new Error(
        `V10 routing state references missing carriageway: ${id}`,
      );
    }
  }
  for (const id of Object.keys(
    state.dynamicRouting.state.congestionPenaltyTicksByCarriageway,
  )) {
    if (!carriagewayIds.has(id)) {
      throw new Error(
        `V10 congestion state references missing carriageway: ${id}`,
      );
    }
  }
  for (const id of Object.keys(
    state.dynamicRouting.state.incidentPenaltyTicksByCarriageway,
  )) {
    if (!carriagewayIds.has(id)) {
      throw new Error(
        `V10 incident routing state references missing carriageway: ${id}`,
      );
    }
  }
  for (const id of state.dynamicRouting.state.blockedCarriagewayIds) {
    if (!carriagewayIds.has(id)) {
      throw new Error(
        `V10 blocked routing state references missing carriageway: ${id}`,
      );
    }
  }
  for (const id of state.dynamicRouting.state.blockedMovementIds) {
    if (!movementIds.has(id)) {
      throw new Error(
        `V10 blocked routing state references missing movement: ${id}`,
      );
    }
  }

  // Curb regulation overrides (Save V25) name street segments by road cell.
  // Roads are rebuilt from the save first, so an override naming a missing
  // cell, an arterial cell (which carries no curb parking), a duplicate
  // segment or an unknown regulation is an internally inconsistent save.
  // Only an absent field means no overrides: a present null (or any other
  // non-array) is corruption. Runs before any restore, so a forged payload
  // commits nothing; pre-V25 envelopes have the field stripped on migration.
  const rawCurbOverrides: unknown = state.parking.curbRegulationOverrides;
  if (rawCurbOverrides !== undefined && !Array.isArray(rawCurbOverrides)) {
    throw new Error("V25 curb regulation overrides must be an array");
  }
  const curbOverrideSegments = new Set<string>();
  for (const entry of rawCurbOverrides ?? []) {
    if (typeof entry !== "object" || entry === null || Array.isArray(entry)) {
      throw new Error("V25 curb regulation override entry must be an object");
    }
    const { segmentId, regulation } = entry as {
      segmentId?: unknown;
      regulation?: unknown;
    };
    if (typeof segmentId !== "string" || segmentId.length === 0) {
      throw new Error(
        "V25 curb regulation override segmentId must be a non-empty string",
      );
    }
    const match = /^(\d+),(\d+)$/.exec(segmentId);
    const road = match
      ? core.roads.get(Number(match[1]), Number(match[2]))
      : undefined;
    if (!road) {
      throw new Error(
        `V25 curb regulation override references missing segment: ${segmentId}`,
      );
    }
    if (road.type === "arterial") {
      throw new Error(
        `V25 curb regulation override references arterial segment: ${segmentId}`,
      );
    }
    if (curbOverrideSegments.has(segmentId)) {
      throw new Error(
        `V25 duplicate curb regulation override for segment: ${segmentId}`,
      );
    }
    curbOverrideSegments.add(segmentId);
    if (!isCurbRegulation(regulation)) {
      throw new Error(`unknown curb regulation: ${String(regulation)}`);
    }
  }

  // Incident segment/lane references are deliberately not validated here:
  // pruneStaleTransportationSaveState has already ended active incidents
  // whose segment or lane is gone and removed not-yet-started incidents
  // with a missing segment or lane, and ended incidents are retained as
  // history even when the road they named has been demolished. Old saves
  // therefore load and are cleaned up on restore instead of being rejected.
}

// ---- Save V11: 4R Civic Institutions (folded here; the TypeScript file count is frozen).
export type SaveV11 = Omit<SaveV10, "saveVersion" | "gameVersion"> &
  Readonly<{
    saveVersion: 11;
    gameVersion: "0.11.0-civic-institutions";
    civicInstitutions: CivicInstitutionsSnapshot;
  }>;

export function serializeCoreV11(
  core: SimulationCore,
  baseV10: SaveV10 = serializeCoreV10(core),
): SaveV11 {
  core.civicInstitutions.syncFacilities();
  return Object.freeze({
    ...baseV10,
    saveVersion: 11,
    gameVersion: "0.11.0-civic-institutions",
    civicInstitutions: core.civicInstitutions.snapshot(),
  });
}

/**
 * Loads V11, or migrates any older save: facilities placed before 4R keep
 * working at their full required staff in good condition, so no placed asset
 * loses service on upgrade.
 */
export function hydrateCoreV11(input: unknown): SimulationCore {
  if (!isRecord(input) || input.saveVersion !== 11) {
    const migrated = hydrateCoreV10(input);
    migrated.civicInstitutions.seedFullyStaffed();
    return migrated;
  }
  if (input.gameVersion !== "0.11.0-civic-institutions")
    throw new Error("invalid V11 game version");
  if (!isRecord(input.civicInstitutions))
    throw new Error("civicInstitutions must be an object");
  const save = input as unknown as SaveV11;
  const { civicInstitutions, ...withoutInstitutions } = save;
  const core = hydrateCoreV10({
    ...withoutInstitutions,
    saveVersion: 10,
    gameVersion: "0.10.0-transportation-3r",
  });
  core.civicInstitutions.restore(civicInstitutions);
  return core;
}

// ---- Save V12: 5R Mobility & Transit 2.0 (depots, fleet units, timetables).
export type SaveV12 = Omit<SaveV11, "saveVersion" | "gameVersion"> &
  Readonly<{
    saveVersion: 12;
    gameVersion: "0.12.0-mobility-transit";
    transitFleet: TransitFleetSnapshot;
  }>;

export function serializeCoreV12(
  core: SimulationCore,
  baseV11: SaveV11 = serializeCoreV11(core),
): SaveV12 {
  return Object.freeze({
    ...baseV11,
    saveVersion: 12,
    gameVersion: "0.12.0-mobility-transit",
    transitFleet: core.transitFleet.snapshot(),
  });
}

/**
 * Loads V12, or migrates any older save: the regional contract operator takes
 * over every existing line's fleet (with capacity for all of it), and vehicles
 * already on the road finish their runs as contract units, so V7 transit lines
 * become valid timetabled service plans without losing a run.
 */
export function hydrateCoreV12(input: unknown): SimulationCore {
  if (!isRecord(input) || input.saveVersion !== 12) {
    const migrated = hydrateCoreV11(input);
    const operations = migrated.mobility.operations;
    migrated.transitFleet.adoptLegacyFleet(
      migrated.transit.listLines(),
      (lineId) => operations.fleetLimit(lineId),
      migrated.mobility.vehicles.listVehicles(),
    );
    return migrated;
  }
  if (input.gameVersion !== "0.12.0-mobility-transit")
    throw new Error("invalid V12 game version");
  if (!isRecord(input.transitFleet))
    throw new Error("transitFleet must be an object");
  const save = input as unknown as SaveV12;
  const { transitFleet, ...withoutFleet } = save;
  const core = hydrateCoreV11({
    ...withoutFleet,
    saveVersion: 11,
    gameVersion: "0.11.0-civic-institutions",
  });
  validateTransitFleetAgainstCore(core, transitFleet);
  core.transitFleet.restore(transitFleet);
  core.transitFleet.assertBoundTo(core.mobility.vehicles.listVehicles());
  return core;
}

/**
 * Cross-checks the raw V12 fleet payload against the already-hydrated world
 * before any of it is committed: depot cells mirror `placeTransitDepot`
 * (buildable, no road, no zone, no building/service/stop/utility facility,
 * and no second depot on the same cell), and every unit, run and schedule
 * names a line that exists in the network, with unit modes matching their
 * line's mode. Malformed entries are skipped here and reported by
 * `TransitFleetSystem.restore`'s own shape validation.
 */
function validateTransitFleetAgainstCore(
  core: SimulationCore,
  fleet: TransitFleetSnapshot,
): void {
  const raw = fleet as unknown as Record<string, unknown>;
  const utilityCells = new Set(
    core.utilities
      .listFacilities()
      .map((facility) => `${facility.x},${facility.y}`),
  );
  const depotCells = new Set<string>();
  for (const entry of Array.isArray(raw.depots) ? raw.depots : []) {
    if (
      !isRecord(entry) ||
      !Number.isInteger(entry.x) ||
      !Number.isInteger(entry.y)
    )
      continue;
    const x = Number(entry.x);
    const y = Number(entry.y);
    const cell = `${x},${y}`;
    if (depotCells.has(cell))
      throw new Error(
        `V12 transit depot cell is duplicated: ${String(entry.id)}`,
      );
    depotCells.add(cell);
    if (
      !core.terrain.isBuildable(x, y) ||
      core.roads.has(x, y) ||
      core.zoning.get(x, y) ||
      core.buildings.getAt(x, y) ||
      core.services.getAt(x, y) ||
      core.transit.getStopAt(x, y) ||
      utilityCells.has(cell)
    )
      throw new Error(
        `V12 transit depot occupies an invalid cell: ${String(entry.id)}`,
      );
  }
  const lines = new Map(
    core.transit.listLines().map((line) => [line.id, line] as const),
  );
  for (const entry of Array.isArray(raw.units) ? raw.units : []) {
    if (!isRecord(entry) || typeof entry.lineId !== "string") continue;
    const line = lines.get(entry.lineId);
    if (!line)
      throw new Error(
        `V12 transit fleet unit references missing line: ${entry.lineId}`,
      );
    if (typeof entry.mode === "string" && entry.mode !== line.mode)
      throw new Error(
        `V12 transit fleet unit mode does not match its line: ${String(entry.id)}`,
      );
  }
  for (const entry of Array.isArray(raw.runs) ? raw.runs : []) {
    if (!isRecord(entry) || typeof entry.lineId !== "string") continue;
    if (!lines.has(entry.lineId))
      throw new Error(
        `V12 transit run references missing line: ${entry.lineId}`,
      );
  }
  for (const entry of Array.isArray(raw.schedules) ? raw.schedules : []) {
    if (!isRecord(entry) || typeof entry.lineId !== "string") continue;
    if (!lines.has(entry.lineId))
      throw new Error(
        `V12 transit schedule references missing line: ${entry.lineId}`,
      );
  }
}

// ---- Save V13: 6R Economy 2.0 (sectors, firm accounts, economic ledger).
export type SaveV13 = Omit<SaveV12, "saveVersion" | "gameVersion"> &
  Readonly<{
    saveVersion: 13;
    gameVersion: "0.13.0-economy";
    firmAccounts: FirmAccountsSnapshot;
  }>;

export function serializeCoreV13(
  core: SimulationCore,
  baseV12: SaveV12 = serializeCoreV12(core),
): SaveV13 {
  return Object.freeze({
    ...baseV12,
    saveVersion: 13,
    gameVersion: "0.13.0-economy",
    firmAccounts: core.firmAccounts.snapshot(),
  });
}

/**
 * Loads V13, or migrates any older save: every active V7 firm joins the
 * transitional sector its goods flows support and opens an account with zero
 * cash and zero debt. No financial history is invented for it.
 */
export function hydrateCoreV13(input: unknown): SimulationCore {
  if (!isRecord(input) || input.saveVersion !== 13) {
    const migrated = hydrateCoreV12(input);
    migrated.firmAccounts.reconcile(migrated.economyDomain.firms.list());
    return migrated;
  }
  if (input.gameVersion !== "0.13.0-economy")
    throw new Error("invalid V13 game version");
  if (!isRecord(input.firmAccounts))
    throw new Error("firmAccounts must be an object");
  const save = input as unknown as SaveV13;
  const { firmAccounts, ...withoutAccounts } = save;
  const core = hydrateCoreV12({
    ...withoutAccounts,
    saveVersion: 12,
    gameVersion: "0.12.0-mobility-transit",
  });
  core.firmAccounts.restore(firmAccounts);
  core.firmAccounts.assertBoundTo(core.economyDomain.firms.list());
  return core;
}

// ---- Save V14: 7R Real Estate Capitalism (owners, property ledger).
export type SaveV14 = Omit<SaveV13, "saveVersion" | "gameVersion"> &
  Readonly<{
    saveVersion: 14;
    gameVersion: "0.14.0-real-estate";
    realEstate: RealEstateSnapshot;
  }>;

export function serializeCoreV14(
  core: SimulationCore,
  baseV13: SaveV13 = serializeCoreV13(core),
): SaveV14 {
  return Object.freeze({
    ...baseV13,
    saveVersion: 14,
    gameVersion: "0.14.0-real-estate",
    realEstate: core.realEstate.snapshot(),
  });
}

/**
 * Loads V14, or migrates any older save: every current parcel holder is registered
 * as an owner of the kind its property implies, with zero cash and zero debt. Past
 * property transactions are adopted as already posted, so no history is invented.
 */
export function hydrateCoreV14(input: unknown): SimulationCore {
  if (!isRecord(input) || input.saveVersion !== 14) {
    const migrated = hydrateCoreV13(input);
    migrated.realEstate.adoptHistory(
      RealEstateRegistry.latestSequence(
        migrated.propertyMarket.listTransactions(),
      ),
    );
    migrated.advanceRealEstate();
    return migrated;
  }
  if (input.gameVersion !== "0.14.0-real-estate")
    throw new Error("invalid V14 game version");
  if (!isRecord(input.realEstate))
    throw new Error("realEstate must be an object");
  const save = input as unknown as SaveV14;
  const { realEstate, ...withoutRealEstate } = save;
  const core = hydrateCoreV13({
    ...withoutRealEstate,
    saveVersion: 13,
    gameVersion: "0.13.0-economy",
  });
  core.realEstate.restore(realEstate);
  core.realEstate.assertBoundTo(core.propertyMarket.listTransactions());
  return core;
}

// ---- Save V15: 7R rental and for-sale markets (listings, comparables, price index).
export type SaveV15 = Omit<SaveV14, "saveVersion" | "gameVersion"> &
  Readonly<{
    saveVersion: 15;
    gameVersion: "0.15.0-property-markets";
    propertyMarkets: PropertyMarketsSnapshot;
  }>;

export function serializeCoreV15(
  core: SimulationCore,
  baseV14: SaveV14 = serializeCoreV14(core),
): SaveV15 {
  return Object.freeze({
    ...baseV14,
    saveVersion: 15,
    gameVersion: "0.15.0-property-markets",
    propertyMarkets: core.propertyMarkets.snapshot(),
  });
}

/**
 * Loads V15, or migrates any older save with no listings: the next market cycle
 * sees each building for the first time and records its occupancy without
 * counting it as leases or sales, so no market history is invented.
 */
export function hydrateCoreV15(input: unknown): SimulationCore {
  if (!isRecord(input) || input.saveVersion !== 15)
    return hydrateCoreV14(input);
  if (input.gameVersion !== "0.15.0-property-markets")
    throw new Error("invalid V15 game version");
  if (!isRecord(input.propertyMarkets))
    throw new Error("propertyMarkets must be an object");
  const save = input as unknown as SaveV15;
  const { propertyMarkets, ...withoutMarkets } = save;
  const core = hydrateCoreV14({
    ...withoutMarkets,
    saveVersion: 14,
    gameVersion: "0.14.0-real-estate",
  });
  core.propertyMarkets.restore(propertyMarkets);
  return core;
}

// ---- Save V16: 7R.5 household mortgages.
export type SaveV16 = Omit<SaveV15, "saveVersion" | "gameVersion"> &
  Readonly<{
    saveVersion: 16;
    gameVersion: "0.16.0-mortgages";
    mortgages: MortgageSnapshot;
  }>;

export function serializeCoreV16(
  core: SimulationCore,
  baseV15: SaveV15 = serializeCoreV15(core),
): SaveV16 {
  return Object.freeze({
    ...baseV15,
    saveVersion: 16,
    gameVersion: "0.16.0-mortgages",
    mortgages: core.mortgages.snapshot(),
  });
}

/**
 * Loads V16, or migrates any older save with an empty mortgage book: homes already owned
 * are owned outright, so no debt is invented. Only sales from then on are financed.
 */
export function hydrateCoreV16(input: unknown): SimulationCore {
  if (!isRecord(input) || input.saveVersion !== 16)
    return hydrateCoreV15(input);
  if (input.gameVersion !== "0.16.0-mortgages")
    throw new Error("invalid V16 game version");
  if (!isRecord(input.mortgages))
    throw new Error("mortgages must be an object");
  const save = input as unknown as SaveV16;
  const { mortgages, ...withoutMortgages } = save;
  const core = hydrateCoreV15({
    ...withoutMortgages,
    saveVersion: 15,
    gameVersion: "0.15.0-property-markets",
  });
  core.mortgages.restore(mortgages);
  return core;
}

// ---- Save V17: 7R.6/7R.7 developer finance, lenders and contractors.
export type SaveV17 = Omit<SaveV16, "saveVersion" | "gameVersion"> &
  Readonly<{
    saveVersion: 17;
    gameVersion: "0.17.0-development-finance";
    developmentFinance: DevelopmentFinanceSnapshot;
  }>;

export function serializeCoreV17(
  core: SimulationCore,
  baseV16: SaveV16 = serializeCoreV16(core),
): SaveV17 {
  return Object.freeze({
    ...baseV16,
    saveVersion: 17,
    gameVersion: "0.17.0-development-finance",
    developmentFinance: core.developmentFinance.snapshot(),
  });
}

/**
 * Loads V17, or migrates any older save with an empty finance book: projects already
 * under way keep their V7 developer commitments and finish without a pro forma. Only
 * awards from the migration on are underwritten.
 */
export function hydrateCoreV17(input: unknown): SimulationCore {
  if (!isRecord(input) || input.saveVersion !== 17)
    return hydrateCoreV16(input);
  if (input.gameVersion !== "0.17.0-development-finance")
    throw new Error("invalid V17 game version");
  if (!isRecord(input.developmentFinance))
    throw new Error("developmentFinance must be an object");
  const save = input as unknown as SaveV17;
  const { developmentFinance, ...withoutFinance } = save;
  const core = hydrateCoreV16({
    ...withoutFinance,
    saveVersion: 16,
    gameVersion: "0.16.0-mortgages",
  });
  core.developmentFinance.restore(developmentFinance);
  return core;
}

// ---- Save V18: 7R.8 planning and approval.
export type SaveV18 = Omit<SaveV17, "saveVersion" | "gameVersion"> &
  Readonly<{
    saveVersion: 18;
    gameVersion: "0.18.0-planning";
    planning: PlanningSnapshot;
  }>;

export function serializeCoreV18(
  core: SimulationCore,
  baseV17: SaveV17 = serializeCoreV17(core),
): SaveV18 {
  return Object.freeze({
    ...baseV17,
    saveVersion: 18,
    gameVersion: "0.18.0-planning",
    planning: core.planning.snapshot(),
  });
}

/**
 * Loads V18, or migrates any older save with an empty planning pipeline: projects
 * already under way keep going, and every award from the migration on needs a permit.
 */
export function hydrateCoreV18(input: unknown): SimulationCore {
  if (!isRecord(input) || input.saveVersion !== 18)
    return hydrateCoreV17(input);
  if (input.gameVersion !== "0.18.0-planning")
    throw new Error("invalid V18 game version");
  if (!isRecord(input.planning)) throw new Error("planning must be an object");
  const save = input as unknown as SaveV18;
  const { planning, ...withoutPlanning } = save;
  const core = hydrateCoreV17({
    ...withoutPlanning,
    saveVersion: 17,
    gameVersion: "0.17.0-development-finance",
  });
  core.planning.restore(planning);
  return core;
}

// ---- Save V19: 7R.9 redevelopment and displacement safeguards.
export type SaveV19 = Omit<SaveV18, "saveVersion" | "gameVersion"> &
  Readonly<{
    saveVersion: 19;
    gameVersion: "0.19.0-redevelopment";
    redevelopmentSafeguards: RedevelopmentSnapshot;
  }>;

export function serializeCoreV19(
  core: SimulationCore,
  baseV18: SaveV18 = serializeCoreV18(core),
): SaveV19 {
  return Object.freeze({
    ...baseV18,
    saveVersion: 19,
    gameVersion: "0.19.0-redevelopment",
    redevelopmentSafeguards: core.redevelopmentSafeguards.snapshot(),
  });
}

/**
 * Loads V19, or migrates any older save with an empty redevelopment record: no past
 * displacement is invented, and redevelopments from the migration on are screened and settled.
 */
export function hydrateCoreV19(input: unknown): SimulationCore {
  if (!isRecord(input) || input.saveVersion !== 19)
    return hydrateCoreV18(input);
  if (input.gameVersion !== "0.19.0-redevelopment")
    throw new Error("invalid V19 game version");
  if (!isRecord(input.redevelopmentSafeguards))
    throw new Error("redevelopmentSafeguards must be an object");
  const save = input as unknown as SaveV19;
  const { redevelopmentSafeguards, ...withoutSafeguards } = save;
  const core = hydrateCoreV18({
    ...withoutSafeguards,
    saveVersion: 18,
    gameVersion: "0.18.0-planning",
  });
  core.redevelopmentSafeguards.restore(redevelopmentSafeguards);
  return core;
}

// ---- Save V20: 8.1 households and people.
export type SaveV20 = Omit<SaveV19, "saveVersion" | "gameVersion"> &
  Readonly<{
    saveVersion: 20;
    gameVersion: "0.20.0-households";
    households: HouseholdSnapshot;
  }>;

export function serializeCoreV20(
  core: SimulationCore,
  baseV19: SaveV19 = serializeCoreV19(core),
): SaveV20 {
  return Object.freeze({
    ...baseV19,
    saveVersion: 20,
    gameVersion: "0.20.0-households",
    households: core.households.snapshot(),
  });
}

/**
 * Loads V20, or migrates any older save by forming households from the residents already
 * placed in each building, as new arrivals of their income band.
 */
export function hydrateCoreV20(input: unknown): SimulationCore {
  if (!isRecord(input) || input.saveVersion !== 20) {
    const migrated = hydrateCoreV19(input);
    migrated.reconcileHouseholds();
    return migrated;
  }
  if (input.gameVersion !== "0.20.0-households")
    throw new Error("invalid V20 game version");
  if (!isRecord(input.households))
    throw new Error("households must be an object");
  const save = input as unknown as SaveV20;
  const { households, ...withoutHouseholds } = save;
  const core = hydrateCoreV19({
    ...withoutHouseholds,
    saveVersion: 19,
    gameVersion: "0.19.0-redevelopment",
  });
  // Cross-validate the saved cohorts against the candidate's own housing placements
  // and population before any of them is committed: a cohort in a building housing
  // never placed, per-building people that disagree with placed residents, empty
  // cohorts over housed residents, or housed plus unplaced residents that do not
  // account for the population all reject the save and discard the candidate.
  // V21 and later envelopes reach this same check through their delegation.
  const housing = core.housingRelocation.snapshotState();
  validateHouseholdsAgainstHousing({
    allocations: housing.allocations,
    cohorts: households.cohorts,
    population: core.population.population,
    unplacedResidents: housing.unplaced.reduce(
      (sum, item) => sum + item.residents,
      0,
    ),
  });
  core.households.restore(households);
  return core;
}

// ---- Save V21: 8.2 life cycle.
export type SaveV21 = Omit<SaveV20, "saveVersion" | "gameVersion"> &
  Readonly<{
    saveVersion: 21;
    gameVersion: "0.21.0-life-cycle";
    householdLifeCycle: LifeCycleSnapshot;
  }>;

export function serializeCoreV21(
  core: SimulationCore,
  baseV20: SaveV20 = serializeCoreV20(core),
): SaveV21 {
  return Object.freeze({
    ...baseV20,
    saveVersion: 21,
    gameVersion: "0.21.0-life-cycle",
    householdLifeCycle: core.households.lifeCycleSnapshot(),
  });
}

/**
 * Loads V21, or migrates any older save with no pending births or deaths and no life events
 * counted; the life cycle starts at the next month.
 */
export function hydrateCoreV21(input: unknown): SimulationCore {
  if (!isRecord(input) || input.saveVersion !== 21)
    return hydrateCoreV20(input);
  if (input.gameVersion !== "0.21.0-life-cycle")
    throw new Error("invalid V21 game version");
  if (!isRecord(input.householdLifeCycle))
    throw new Error("householdLifeCycle must be an object");
  // The last life-cycle month cannot be later than the save itself. Checking the
  // raw clock tick here stops a forged huge month tick from loosening the totals
  // bound in restoreLifeCycle (which also caps every total absolutely, so
  // inflating the clock tick too still fails).
  const clockTick = isRecord(input.clock) ? input.clock.tick : undefined;
  const lastMonthTick = input.householdLifeCycle.lastMonthTick;
  if (
    typeof clockTick === "number" &&
    Number.isSafeInteger(clockTick) &&
    clockTick >= 0 &&
    typeof lastMonthTick === "number" &&
    Number.isSafeInteger(lastMonthTick) &&
    lastMonthTick > clockTick
  )
    throw new Error("invalid life cycle month beyond save tick");
  const save = input as unknown as SaveV21;
  const { householdLifeCycle, ...withoutLifeCycle } = save;
  const core = hydrateCoreV20({
    ...withoutLifeCycle,
    saveVersion: 20,
    gameVersion: "0.20.0-households",
  });
  core.households.restoreLifeCycle(householdLifeCycle);
  return core;
}

// ---- Save V22: 7R construction finance posted balances.
export type SaveV22 = Omit<SaveV21, "saveVersion" | "gameVersion"> &
  Readonly<{
    saveVersion: 22;
    gameVersion: "0.22.0-construction-ledger";
  }>;

export function serializeCoreV22(
  core: SimulationCore,
  baseV21: SaveV21 = serializeCoreV21(core),
): SaveV22 {
  return Object.freeze({
    ...baseV21,
    saveVersion: 22,
    gameVersion: "0.22.0-construction-ledger",
    developmentFinance: core.developmentFinance.snapshot(),
  });
}

/**
 * A genuine V22 save carries, on every development finance project, the posted draw and
 * interest balances in integer cents, and on every ledger owner the construction debt
 * sub-account those postings accrued to. Every value must be a present, non-negative
 * safe integer; posted balances must not exceed their completion loan targets and must
 * equal the targets at the most recent registry pass at or before the save tick that
 * the project's tick and progress allow. There is no wholly-unposted exemption: a V21
 * save migrates by posting that catch-up during hydration (see hydrateCoreV22), so
 * every genuine V22 save, migrated or native, already carries it. Every project must
 * also have a live developer-market commitment: on the live core a commitment settles
 * its project at release time, in the same tick, so no genuine save can contain a
 * project whose commitment is gone, and a save that deletes the commitment (with or
 * without zeroing the balances and construction debt to hide them) is rejected by
 * name. Each owner's construction debt must equal exactly the sum of its open
 * projects' posted balances. Every project is also cross-checked against its
 * developer-market commitment before any of that: its start tick is the commitment's
 * award tick, its developer is the commitment's developer, its completion tick is the
 * commitment's completion tick plus the pro forma's boom delay ticks (the schedule a
 * construction boom stretches), its pro forma schedule spans start to completion, and
 * a developer with posted balances exists as a ledger owner. All of this is checked
 * here against the raw input before any candidate core state is built, so a forged
 * save throws without committing anything.
 */
function validateV22PostedBalances(
  developmentFinance: unknown,
  realEstate: unknown,
  tick: unknown,
  developmentMarket: unknown,
): void {
  if (!isRecord(developmentFinance))
    throw new Error("developmentFinance must be an object");
  if (!Array.isArray(developmentFinance.projects))
    throw new Error("invalid development finance posted balance");
  if (typeof tick !== "number" || !Number.isSafeInteger(tick) || tick < 0)
    throw new Error("invalid development finance posted balance at save tick");
  if (!isRecord(realEstate) || !Array.isArray(realEstate.owners))
    throw new Error("invalid real estate construction debt");
  const postedByDeveloper = new Map<string, number>();
  const lastPassTick = tick - (tick % REAL_ESTATE_RULES.cadenceTicks);
  const commitmentsByAwardId = new Map<
    string,
    { developerId: string; awardTick: number; completionTick: number }
  >();
  if (
    isRecord(developmentMarket) &&
    Array.isArray(developmentMarket.commitments)
  ) {
    for (const raw of developmentMarket.commitments) {
      if (
        !isRecord(raw) ||
        typeof raw.awardId !== "string" ||
        raw.awardId.length === 0
      )
        continue;
      if (
        typeof raw.developerId !== "string" ||
        raw.developerId.length === 0 ||
        typeof raw.awardTick !== "number" ||
        !Number.isSafeInteger(raw.awardTick) ||
        raw.awardTick < 0 ||
        typeof raw.completionTick !== "number" ||
        !Number.isSafeInteger(raw.completionTick) ||
        raw.completionTick < raw.awardTick
      )
        continue;
      if (commitmentsByAwardId.has(raw.awardId))
        throw new Error(
          `invalid development market commitment duplicate award ${raw.awardId}`,
        );
      commitmentsByAwardId.set(raw.awardId, {
        developerId: raw.developerId,
        awardTick: raw.awardTick,
        completionTick: raw.completionTick,
      });
    }
  }
  const projectPostings: {
    awardId: string;
    developerId: string;
    startTick: number;
    completionTick: number;
    scheduleTicks: number;
    delayTicks: number;
    postedDrawCents: number;
    postedInterestCents: number;
    progressDrawCents: number;
    progressInterestCents: number;
  }[] = [];
  for (const raw of developmentFinance.projects) {
    if (!isRecord(raw) || !isRecord(raw.proForma))
      throw new Error("invalid development finance posted balance");
    if (typeof raw.awardId !== "string" || raw.awardId.length === 0)
      throw new Error("invalid development finance posted balance");
    if (typeof raw.developerId !== "string" || raw.developerId.length === 0)
      throw new Error("invalid development finance posted balance");
    if (
      typeof raw.startTick !== "number" ||
      !Number.isSafeInteger(raw.startTick) ||
      raw.startTick < 0
    )
      throw new Error("invalid development finance posted balance");
    if (
      typeof raw.completionTick !== "number" ||
      !Number.isSafeInteger(raw.completionTick) ||
      raw.completionTick < raw.startTick
    )
      throw new Error("invalid development finance posted balance");
    const { loan, interestCarry, scheduleTicks, delayTicks } = raw.proForma;
    if (
      typeof delayTicks !== "number" ||
      !Number.isSafeInteger(delayTicks) ||
      delayTicks < 0
    )
      throw new Error("invalid development finance posted balance");
    if (
      typeof loan !== "number" ||
      !Number.isFinite(loan) ||
      typeof interestCarry !== "number" ||
      !Number.isFinite(interestCarry) ||
      typeof scheduleTicks !== "number" ||
      !Number.isSafeInteger(scheduleTicks) ||
      scheduleTicks < 0
    )
      throw new Error("invalid development finance posted balance");
    const loanCents = Math.max(0, Math.round(loan * 100));
    const targets = developmentPostedTargetsCents({ loan, interestCarry });
    const posted = (value: unknown): number => {
      if (
        typeof value !== "number" ||
        !Number.isSafeInteger(value) ||
        value < 0
      )
        throw new Error("invalid development finance posted balance");
      return value;
    };
    const postedDrawCents = posted(raw.postedDrawCents);
    const postedInterestCents = posted(raw.postedInterestCents);
    if (
      postedDrawCents > targets.drawCents ||
      postedInterestCents > targets.interestCents ||
      postedDrawCents + postedInterestCents > loanCents
    )
      throw new Error(
        "invalid development finance posted balance exceeds its completion loan target",
      );
    const progress = developmentPostedCentsAt(
      { loan, interestCarry, scheduleTicks },
      raw.startTick,
      lastPassTick,
    );
    projectPostings.push({
      awardId: raw.awardId,
      developerId: raw.developerId,
      startTick: raw.startTick,
      completionTick: raw.completionTick,
      scheduleTicks,
      delayTicks,
      postedDrawCents,
      postedInterestCents,
      progressDrawCents: progress.drawCents,
      progressInterestCents: progress.interestCents,
    });
  }
  const constructionByOwner = new Map<string, number>();
  for (const raw of realEstate.owners) {
    if (
      !isRecord(raw) ||
      typeof raw.ownerId !== "string" ||
      raw.ownerId.length === 0
    )
      throw new Error("invalid real estate construction debt");
    const value = raw.constructionDebtCents;
    if (
      typeof value !== "number" ||
      !Number.isSafeInteger(value) ||
      value < 0 ||
      constructionByOwner.has(raw.ownerId)
    )
      throw new Error(
        `invalid real estate construction debt for ${raw.ownerId}`,
      );
    constructionByOwner.set(raw.ownerId, value);
  }
  // Cross-check every project against its developer-market commitment, and against
  // the ledger, before trusting any of its own fields: the posted targets above are
  // derived from the project's pro forma and start tick, so a forged project that
  // disagrees with the commitment the building is actually being built under must be
  // rejected here, with the mismatched field named. A project with no live commitment
  // cannot occur in a genuine save — release-time settlement removes the project in
  // the tick its commitment leaves — so its absence is rejected by name rather than
  // bound-checked. The completion check allows for a construction boom: underwrite
  // sets the project completion to the commitment completion plus the pro forma delay
  // ticks, and the schedule to the commitment duration plus those same delay ticks.
  for (const posting of projectPostings) {
    const commitment = commitmentsByAwardId.get(posting.awardId);
    if (!commitment)
      throw new Error(
        `invalid development finance project ${posting.awardId} has no live developer commitment`,
      );
    if (posting.startTick !== commitment.awardTick)
      throw new Error(
        `invalid development finance project ${posting.awardId} startTick ${posting.startTick} does not match commitment awardTick ${commitment.awardTick}`,
      );
    if (posting.developerId !== commitment.developerId)
      throw new Error(
        `invalid development finance project ${posting.awardId} developerId ${posting.developerId} does not match commitment developerId ${commitment.developerId}`,
      );
    if (
      posting.completionTick !==
      commitment.completionTick + posting.delayTicks
    )
      throw new Error(
        `invalid development finance project ${posting.awardId} completionTick ${posting.completionTick} does not match commitment completionTick ${commitment.completionTick} plus delayTicks ${posting.delayTicks}`,
      );
    if (posting.scheduleTicks !== posting.completionTick - posting.startTick)
      throw new Error(
        `invalid development finance project ${posting.awardId} proForma.scheduleTicks ${posting.scheduleTicks} does not match completionTick - startTick ${posting.completionTick - posting.startTick}`,
      );
    if (
      posting.postedDrawCents + posting.postedInterestCents > 0 &&
      !constructionByOwner.has(posting.developerId)
    )
      throw new Error(
        `construction finance developer ${posting.developerId} for project ${posting.awardId} is not a real estate owner`,
      );
  }
  // No wholly-unposted exemption and no bound-only tier: a save that zeroes every
  // posted balance and every construction debt while a project is past its start is a
  // forgery, not a migration, because the V21 -> V22 migration posts the catch-up at
  // load. Every project — each now known to hold a live commitment — must therefore
  // carry exactly the targets at the most recent registry pass.
  for (const posting of projectPostings) {
    if (
      posting.postedDrawCents !== posting.progressDrawCents ||
      posting.postedInterestCents !== posting.progressInterestCents
    )
      throw new Error(
        `invalid development finance posted balance inconsistent with project progress at tick ${tick}`,
      );
    postedByDeveloper.set(
      posting.developerId,
      (postedByDeveloper.get(posting.developerId) ?? 0) +
        posting.postedDrawCents +
        posting.postedInterestCents,
    );
  }
  const constructionMismatch = (
    ownerId: string,
    constructionDebt: number,
    postedTotal: number,
  ): void => {
    if (constructionDebt !== postedTotal)
      throw new Error(
        `construction debt for ${ownerId} of ${constructionDebt} cents does not equal posted construction balances of ${postedTotal} cents`,
      );
  };
  for (const [ownerId, constructionDebt] of constructionByOwner)
    constructionMismatch(
      ownerId,
      constructionDebt,
      postedByDeveloper.get(ownerId) ?? 0,
    );
  for (const [developerId, postedTotal] of postedByDeveloper)
    constructionMismatch(
      developerId,
      constructionByOwner.get(developerId) ?? 0,
      postedTotal,
    );
}

/**
 * Loads V22, validating every posted balance and construction debt balance before
 * delegating. V21 and older saves migrate through hydrateCoreV21; their projects carry
 * no posted balances and their owners no construction debt, both restoring at zero.
 * The migration then performs the construction-finance catch-up during hydration:
 * for each live project it posts the targets for the most recent registry pass,
 * floor(tick / cadenceTicks) * cadenceTicks, exactly as the registry pass at that
 * tick would have, so the migrated core is indistinguishable from a native V22 core
 * that never saved and its first registry pass after load posts nothing twice. A save
 * with no projects past their start posts nothing, because every target is still zero.
 */
export function hydrateCoreV22(input: unknown): SimulationCore {
  if (!isRecord(input) || input.saveVersion !== 22) {
    const migrated = hydrateCoreV21(input);
    const tick = migrated.clock.tick;
    const lastPassTick = tick - (tick % REAL_ESTATE_RULES.cadenceTicks);
    const liveAwardIds = new Set(
      migrated.developerMarket
        .listCommitments()
        .map((commitment) => commitment.awardId),
    );
    migrated.developmentFinance.advance(
      lastPassTick,
      migrated.realEstate,
      liveAwardIds,
    );
    // A V21 save taken under the old pass-only settlement can hold a project whose
    // commitment already left, at zero posted balances: settle it now, at load, so the
    // migrated core is the strict-valid state a native V22 run carries and re-saving
    // it before the next registry pass cannot resurrect the orphan.
    migrated.developmentFinance.reconcile(
      liveAwardIds,
      tick,
      migrated.realEstate,
    );
    return migrated;
  }
  if (input.gameVersion !== "0.22.0-construction-ledger")
    throw new Error("invalid V22 game version");
  validateV22PostedBalances(
    input.developmentFinance,
    input.realEstate,
    isRecord(input.clock) ? input.clock.tick : undefined,
    input.developmentMarket,
  );
  return hydrateCoreV21({
    ...input,
    saveVersion: 21,
    gameVersion: "0.21.0-life-cycle",
  });
}

// ---- Save V23: explicit crash roadway targets on service incidents and jobs.
// The target rides in the inherited services blob (incidents/jobs): a crash
// incident and the job it spawned each carry `roadwayTarget`
// ({ crashId, segmentId, anchorNodeId, laneIds }), recorded once when the
// crash response was created. Dispatch reads the job field directly, so the
// target survives the crash record itself being pruned after the call ends.
// Pre-V23 saves carry no such field and their incidents keep building-access
// dispatch; existing crashes are not retroactively given a responder job.
export type SaveV23 = Omit<SaveV22, "saveVersion" | "gameVersion"> &
  Readonly<{
    saveVersion: 23;
    gameVersion: "0.23.0-crash-responders";
  }>;

export function serializeCoreV23(
  core: SimulationCore,
  baseV22: SaveV22 = serializeCoreV22(core),
): SaveV23 {
  return Object.freeze({
    ...baseV22,
    saveVersion: 23,
    gameVersion: "0.23.0-crash-responders",
  });
}

const V23_CRASH_ID =
  /^crash:(\d+):(s:legacy:-?\d+,-?\d+>-?\d+,-?\d+):(minor|major|severe)$/;
const V23_ANCHOR_NODE = /^n:(-?\d+),(-?\d+)$/;

type V23RoadwayTarget = Readonly<{
  crashId: string;
  segmentId: string;
  anchorNodeId: string;
  laneIds: readonly string[];
  tick: number;
}>;

function v23Invalid(reason: string): Error {
  return new Error(`invalid V23 crash roadway target: ${reason}`);
}

/**
 * Validates one raw roadway target before any candidate core is built: exact
 * shape, crash id format (`crash:<tick>:s:legacy:<x>,<y>><x>,<y>:<severity>`),
 * the target segment must be the segment embedded in the crash id, and the
 * anchor must be one of that segment's endpoint cells.
 */
function parseV23RoadwayTarget(raw: unknown): V23RoadwayTarget {
  if (!isRecord(raw)) throw v23Invalid("target must be an object");
  const keys = Object.keys(raw).sort();
  if (
    keys.length !== 4 ||
    keys[0] !== "anchorNodeId" ||
    keys[1] !== "crashId" ||
    keys[2] !== "laneIds" ||
    keys[3] !== "segmentId"
  )
    throw v23Invalid(
      "target must carry exactly crashId, segmentId, anchorNodeId and laneIds",
    );
  const { crashId, segmentId, anchorNodeId, laneIds } = raw;
  if (
    typeof crashId !== "string" ||
    crashId.length === 0 ||
    typeof segmentId !== "string" ||
    segmentId.length === 0 ||
    typeof anchorNodeId !== "string" ||
    anchorNodeId.length === 0 ||
    !Array.isArray(laneIds) ||
    laneIds.some(
      (laneId) => typeof laneId !== "string" || laneId.length === 0,
    ) ||
    new Set(laneIds).size !== laneIds.length
  )
    throw v23Invalid("target fields are malformed");
  const crash = V23_CRASH_ID.exec(crashId);
  const anchor = V23_ANCHOR_NODE.exec(anchorNodeId);
  if (!crash || !anchor) throw v23Invalid("crashId or anchorNodeId format");
  const tick = Number(crash[1]);
  if (!Number.isSafeInteger(tick) || tick < 0) throw v23Invalid("crash tick");
  if (segmentId !== crash[2])
    throw v23Invalid("segmentId does not match the crash segment");
  const endpoints = crash[2].slice("s:legacy:".length).split(">");
  if (
    `${anchor[1]},${anchor[2]}` !== endpoints[0] &&
    `${anchor[1]},${anchor[2]}` !== endpoints[1]
  )
    throw v23Invalid("anchor is not on the crash segment");
  return Object.freeze({
    crashId,
    segmentId,
    anchorNodeId,
    laneIds: Object.freeze([...laneIds]),
    tick,
  });
}

function v23TargetsEqual(
  left: V23RoadwayTarget,
  right: V23RoadwayTarget,
): boolean {
  return (
    left.crashId === right.crashId &&
    left.segmentId === right.segmentId &&
    left.anchorNodeId === right.anchorNodeId &&
    [...left.laneIds].sort().join("\n") === [...right.laneIds].sort().join("\n")
  );
}

const V23_JOB_TYPE_BY_INCIDENT_KIND: Readonly<Record<string, string>> =
  Object.freeze({
    fire: "fire_response",
    police: "police_response",
    medical: "medical_response",
  });

const V23_ACTIVE_JOB_STATUSES: ReadonlySet<string> = new Set([
  "waiting",
  "assigned",
  "responding",
  "servicing",
  "returning",
]);

const V23_TERMINAL_JOB_STATUSES: ReadonlySet<string> = new Set([
  "failed",
  "cancelled",
  "completed",
]);

/**
 * Checks every roadway target in a genuine V23 save against the raw input
 * before delegating to the V22 hydrator. Every target must be well-formed
 * (above) and its incident/job pair must agree exactly. An active pair —
 * either side still live — must additionally reference a transportation crash
 * that exists in the save with the same segment, lanes, start tick and
 * required response, with its anchor cell present among the save's road
 * cells, and no other active job may claim the same crash. Terminal pairs
 * (calls already completed or cancelled) are shape- and agreement-checked
 * only, because their crash record may legitimately have been pruned from
 * history, or their roadway demolished, after the call ended — unless a
 * vehicle is still outbound or servicing for the job: a failed job may
 * only be held by a returning vehicle (the recall keeps `currentJobId`
 * while driving home) or an idle one, and a completed job may be held by
 * no vehicle at all (finishLeg resets the vehicle first), so a live
 * vehicle exposes a forged terminal pair and is rejected by name. A returning pair with no vehicle
 * actively serving it likewise keeps the runtime invariant's narrow
 * returning exemption: a pruned (missing) crash record is skipped and the
 * anchor cell may have been demolished, but a crash record that is
 * present is still compared in full, and a returning targeted job must be
 * held by exactly one returning vehicle (held by none, it would stick in
 * returning forever).
 */
function validateV23RoadwayTargets(input: Record<string, unknown>): void {
  if (
    !isRecord(input.services) ||
    !Array.isArray(input.services.incidents) ||
    !Array.isArray(input.services.jobs)
  )
    throw v23Invalid("services must carry incidents and jobs");
  if (!isRecord(input.roads) || !Array.isArray(input.roads.cells))
    throw v23Invalid("roads must carry cells");
  if (
    !isRecord(input.transportation3R) ||
    !isRecord(input.transportation3R.incidents) ||
    !Array.isArray(input.transportation3R.incidents.incidents)
  )
    throw v23Invalid("transportation incidents must carry incidents");

  const roadCellKeys = new Set<string>();
  for (const cell of input.roads.cells) {
    if (
      isRecord(cell) &&
      Number.isSafeInteger(cell.x) &&
      Number.isSafeInteger(cell.y)
    )
      roadCellKeys.add(`${cell.x},${cell.y}`);
  }
  const crashesById = new Map<string, Record<string, unknown>>();
  for (const crash of input.transportation3R.incidents.incidents) {
    if (isRecord(crash) && typeof crash.id === "string" && crash.id.length > 0)
      crashesById.set(crash.id, crash);
  }
  const jobsById = new Map<string, Record<string, unknown>>();
  for (const job of input.services.jobs) {
    if (isRecord(job) && typeof job.id === "string" && job.id.length > 0)
      jobsById.set(job.id, job);
  }
  // Vehicles still actively serving a job, first by save order (genuine
  // saves list vehicles in id order). A missing or malformed vehicles
  // field is left for the delegated hydrator to reject; it cannot hide a
  // serving vehicle in a save that otherwise loads.
  const servingVehicleByJobId = new Map<
    string,
    Readonly<{ id: string; state: string }>
  >();
  const heldVehiclesByJobId = new Map<
    string,
    Array<Readonly<{ id: string; state: string }>>
  >();
  if (Array.isArray(input.services.vehicles)) {
    for (const vehicle of input.services.vehicles) {
      if (
        !isRecord(vehicle) ||
        typeof vehicle.currentJobId !== "string" ||
        vehicle.currentJobId.length === 0
      )
        continue;
      if (vehicle.state !== "outbound" && vehicle.state !== "servicing")
        continue;
      if (!servingVehicleByJobId.has(vehicle.currentJobId))
        servingVehicleByJobId.set(vehicle.currentJobId, {
          id:
            typeof vehicle.id === "string" && vehicle.id.length > 0
              ? vehicle.id
              : "?",
          state: vehicle.state,
        });
    }
    // A completed job is never held in a genuine save (finishLeg resets
    // the vehicle before dispatch marks it completed), so any vehicle
    // referencing one — in any state — is rejected. The returning-hold
    // exemption for terminal jobs applies to failed jobs only.
    for (const vehicle of input.services.vehicles) {
      if (
        !isRecord(vehicle) ||
        typeof vehicle.currentJobId !== "string" ||
        vehicle.currentJobId.length === 0
      )
        continue;
      const held = heldVehiclesByJobId.get(vehicle.currentJobId);
      const heldVehicle = {
        id:
          typeof vehicle.id === "string" && vehicle.id.length > 0
            ? vehicle.id
            : "?",
        state:
          typeof vehicle.state === "string"
            ? vehicle.state
            : String(vehicle.state),
      };
      if (held) held.push(heldVehicle);
      else heldVehiclesByJobId.set(vehicle.currentJobId, [heldVehicle]);
      const heldJob = jobsById.get(vehicle.currentJobId);
      if (heldJob?.status === "completed")
        throw v23Invalid(
          `completed job ${vehicle.currentJobId} is still referenced by ${String(vehicle.state)} vehicle ${typeof vehicle.id === "string" && vehicle.id.length > 0 ? vehicle.id : "?"}`,
        );
    }
  }
  const rejectTerminalJobActivelyServed = (
    job: Record<string, unknown>,
  ): void => {
    if (
      typeof job.id !== "string" ||
      !V23_TERMINAL_JOB_STATUSES.has(job.status as string)
    )
      return;
    const vehicle = servingVehicleByJobId.get(job.id);
    if (vehicle)
      throw v23Invalid(
        `terminal job ${job.id} (${String(job.status)}) is still referenced by ${vehicle.state} vehicle ${vehicle.id}`,
      );
  };
  // A returning targeted job is driven by exactly one returning vehicle;
  // held by none (or in any other state, or by several), nothing will ever
  // complete it and it would stick in returning forever.
  const rejectReturningJobWithoutReturningHolder = (
    job: Record<string, unknown>,
  ): void => {
    if (job.status !== "returning" || typeof job.id !== "string") return;
    const holders = heldVehiclesByJobId.get(job.id) ?? [];
    const holder = holders[0];
    if (holders.length !== 1 || !holder || holder.state !== "returning")
      throw v23Invalid(
        `returning job ${job.id} must be held by exactly one returning vehicle (found ${holders.length})`,
      );
  };

  const activeJobByCrash = new Map<string, string>();
  const registerActiveCrash = (
    target: V23RoadwayTarget,
    jobId: string,
  ): void => {
    const claimedBy = activeJobByCrash.get(target.crashId);
    if (claimedBy !== undefined && claimedBy !== jobId)
      throw v23Invalid(`duplicate crash responder job for ${target.crashId}`);
    activeJobByCrash.set(target.crashId, jobId);
  };
  // Compares a target against its crash record when the record is present;
  // returns false when the record is missing (pruned) instead of throwing.
  const validatePresentCrashTarget = (
    target: V23RoadwayTarget,
    kind: string,
  ): boolean => {
    const crash = crashesById.get(target.crashId);
    if (!crash) return false;
    const crashLaneIds = Array.isArray(crash.laneIds)
      ? [...crash.laneIds].sort()
      : [];
    if (
      crash.kind !== "crash" ||
      crash.segmentId !== target.segmentId ||
      crashLaneIds.join("\n") !== [...target.laneIds].sort().join("\n") ||
      crash.startTick !== target.tick ||
      crash.requiredResponse !== kind
    )
      throw v23Invalid(`roadway mismatch with crash ${target.crashId}`);
    return true;
  };
  const validateActiveTarget = (
    target: V23RoadwayTarget,
    kind: string,
  ): void => {
    if (!validatePresentCrashTarget(target, kind))
      throw v23Invalid(`missing incident ${target.crashId}`);
    const anchor = V23_ANCHOR_NODE.exec(target.anchorNodeId)!;
    if (!roadCellKeys.has(`${anchor[1]},${anchor[2]}`))
      throw v23Invalid(
        `anchor node missing from rebuilt network for crash ${target.crashId}`,
      );
  };
  // Returning pairs (no vehicle actively serving) keep only the runtime
  // invariant's exemptions: a pruned crash record is skipped, and the
  // anchor cell may be demolished — but a crash record that is present is
  // still compared in full.
  const validateReturningTarget = (
    target: V23RoadwayTarget,
    kind: string,
  ): void => {
    validatePresentCrashTarget(target, kind);
  };

  // Every incident counts toward its job's claim, targeted or not: an
  // untargeted duplicate claiming a targeted job would otherwise slip
  // past the targeted-only checks below and split the pair's ownership.
  // (Incidents with a malformed job id are left for the delegated
  // hydrator to reject; they cannot be counted.)
  const incidentCountByJobId = new Map<string, number>();
  for (const incident of input.services.incidents) {
    if (
      !isRecord(incident) ||
      typeof incident.serviceJobId !== "string" ||
      incident.serviceJobId.length === 0
    )
      continue;
    const count = (incidentCountByJobId.get(incident.serviceJobId) ?? 0) + 1;
    if (count > 1)
      throw v23Invalid(`duplicate claim on job ${incident.serviceJobId}`);
    incidentCountByJobId.set(incident.serviceJobId, count);
  }

  const claimedByJob = new Map<string, V23RoadwayTarget>();
  for (const incident of input.services.incidents) {
    if (!isRecord(incident) || incident.roadwayTarget === undefined) continue;
    const target = parseV23RoadwayTarget(incident.roadwayTarget);
    const expectedJobType =
      V23_JOB_TYPE_BY_INCIDENT_KIND[incident.kind as string];
    if (
      !expectedJobType ||
      typeof incident.serviceJobId !== "string" ||
      incident.serviceJobId.length === 0
    )
      throw v23Invalid("incident kind or linked job id");
    const job = jobsById.get(incident.serviceJobId);
    if (!job || job.type !== expectedJobType)
      throw v23Invalid(`linked job for incident ${String(incident.id)}`);
    const jobTarget = parseV23RoadwayTarget(job.roadwayTarget);
    if (!v23TargetsEqual(jobTarget, target))
      throw v23Invalid("incident and job disagree");
    claimedByJob.set(incident.serviceJobId, target);
    rejectTerminalJobActivelyServed(job);
    rejectReturningJobWithoutReturningHolder(job);
    const activelyServed = servingVehicleByJobId.has(incident.serviceJobId);
    const returningExempt = job.status === "returning" && !activelyServed;
    const active =
      !returningExempt &&
      (activelyServed ||
        incident.status === "active" ||
        V23_ACTIVE_JOB_STATUSES.has(job.status as string));
    if (active) validateActiveTarget(target, incident.kind as string);
    else if (returningExempt)
      validateReturningTarget(target, incident.kind as string);
    if (active || V23_ACTIVE_JOB_STATUSES.has(job.status as string))
      registerActiveCrash(target, incident.serviceJobId);
  }
  for (const job of input.services.jobs) {
    if (!isRecord(job) || job.roadwayTarget === undefined) continue;
    const target = parseV23RoadwayTarget(job.roadwayTarget);
    const claimed =
      typeof job.id === "string" ? claimedByJob.get(job.id) : undefined;
    rejectTerminalJobActivelyServed(job);
    rejectReturningJobWithoutReturningHolder(job);
    const incidentCount =
      typeof job.id === "string" ? (incidentCountByJobId.get(job.id) ?? 0) : 0;
    if (incidentCount !== 1)
      throw v23Invalid(
        `job ${String(job.id)} must reference exactly one service incident (found ${incidentCount})`,
      );
    if (!claimed)
      throw v23Invalid(`job ${String(job.id)} has no matching incident`);
    if (!v23TargetsEqual(claimed, target))
      throw v23Invalid("incident and job disagree");
    if (V23_ACTIVE_JOB_STATUSES.has(job.status as string)) {
      const kind = Object.keys(V23_JOB_TYPE_BY_INCIDENT_KIND).find(
        (candidate) => V23_JOB_TYPE_BY_INCIDENT_KIND[candidate] === job.type,
      );
      if (!kind) throw v23Invalid("job type cannot carry a roadway target");
      const activelyServed =
        typeof job.id === "string" && servingVehicleByJobId.has(job.id);
      if (job.status === "returning" && !activelyServed)
        validateReturningTarget(target, kind);
      else validateActiveTarget(target, kind);
      registerActiveCrash(target, job.id as string);
    }
  }
}

/** Removes any roadwayTarget fields so pre-V23 saves migrate with none. */
function stripRoadwayTargetsForMigration(input: unknown): unknown {
  if (!isRecord(input) || !isRecord(input.services)) return input;
  const { incidents, jobs } = input.services;
  if (!Array.isArray(incidents) && !Array.isArray(jobs)) return input;
  const strip = (record: unknown): unknown => {
    if (!isRecord(record) || !("roadwayTarget" in record)) return record;
    const { roadwayTarget: _roadwayTarget, ...rest } = record;
    return rest;
  };
  return {
    ...input,
    services: {
      ...input.services,
      ...(Array.isArray(incidents) ? { incidents: incidents.map(strip) } : {}),
      ...(Array.isArray(jobs) ? { jobs: jobs.map(strip) } : {}),
    },
  };
}

/**
 * Loads V23, validating every roadway target before delegating. V22 and
 * older saves migrate through hydrateCoreV22 with any roadwayTarget fields
 * stripped: their incidents carry no roadway target and keep building-access
 * dispatch, and no responder job is invented for a crash that is already
 * open — that is the explicit migration rule, not an inference.
 */
export function hydrateCoreV23(input: unknown): SimulationCore {
  if (!isRecord(input) || input.saveVersion !== 23)
    return hydrateCoreV22(stripRoadwayTargetsForMigration(input));
  if (input.gameVersion !== "0.23.0-crash-responders")
    throw new Error("invalid V23 game version");
  validateV23RoadwayTargets(input);
  return hydrateCoreV22({
    ...input,
    saveVersion: 22,
    gameVersion: "0.22.0-construction-ledger",
  });
}

// ---- Save V24: per-junction signal timing overrides.
// Timing rides inside the inherited transportation3R.intersections snapshot
// (`signalTimings`, omitted when no junction carries an override), so the
// envelope adds no new top-level field; the version bump exists because the
// snapshot shape changed and an older hydrate would otherwise silently drop
// timing on downgrade. Pre-V24 saves carry no such field and their junctions
// use the default 80-tick timing (30/10/30/10, offset 0), which reproduces
// the pre-V24 behaviour tick-for-tick. Forged timings are rejected in
// validateTransportationReferences (missing/duplicate junction, shape) and
// by the shared validateSignalTiming before any state is restored.
export type SaveV24 = Omit<SaveV23, "saveVersion" | "gameVersion"> &
  Readonly<{
    saveVersion: 24;
    gameVersion: "0.24.0-signal-timing";
  }>;

export function serializeCoreV24(
  core: SimulationCore,
  baseV23: SaveV23 = serializeCoreV23(core),
): SaveV24 {
  return Object.freeze({
    ...baseV23,
    saveVersion: 24,
    gameVersion: "0.24.0-signal-timing",
  });
}

/** Removes any signalTimings field so pre-V24 saves migrate with none. */
function stripSignalTimingsForMigration(input: unknown): unknown {
  if (!isRecord(input) || !isRecord(input.transportation3R)) return input;
  if (!isRecord(input.transportation3R.intersections)) return input;
  const { signalTimings: _signalTimings, ...intersections } =
    input.transportation3R.intersections;
  return {
    ...input,
    transportation3R: { ...input.transportation3R, intersections },
  };
}

/**
 * Loads V24. V23 and older saves migrate through hydrateCoreV23 with any
 * `signalTimings` field stripped (the V23 roadway-target precedent): their
 * intersection snapshots carry no such field in genuine saves, so every
 * junction restores with the default timing and continues exactly as it
 * did before, and a forged field on a pre-V24 envelope changes nothing.
 */
export function hydrateCoreV24(input: unknown): SimulationCore {
  if (!isRecord(input) || input.saveVersion !== 24)
    return hydrateCoreV23(stripSignalTimingsForMigration(input));
  if (input.gameVersion !== "0.24.0-signal-timing")
    throw new Error("invalid V24 game version");
  return hydrateCoreV23({
    ...input,
    saveVersion: 23,
    gameVersion: "0.23.0-crash-responders",
  });
}

// ---- Save V25: per-segment curb regulation overrides.
// Overrides ride inside the inherited transportation3R.parking snapshot
// (`curbRegulationOverrides`, omitted when no segment carries one), so the
// envelope adds no new top-level field; the version bump exists because the
// snapshot shape changed and an older hydrate would otherwise silently drop
// overrides on downgrade. Pre-V25 saves carry no such field and every
// segment uses its building-derived regulation, reproducing pre-V25
// behaviour tick-for-tick. Forged overrides are rejected in
// validateTransportationReferences (missing/arterial/duplicate segment,
// unknown regulation) before any state is restored.
export type SaveV25 = Omit<SaveV24, "saveVersion" | "gameVersion"> &
  Readonly<{
    saveVersion: 25;
    gameVersion: "0.25.0-curb-regulation";
  }>;

export function serializeCoreV25(
  core: SimulationCore,
  baseV24: SaveV24 = serializeCoreV24(core),
): SaveV25 {
  return Object.freeze({
    ...baseV24,
    saveVersion: 25,
    gameVersion: "0.25.0-curb-regulation",
  });
}

/** Removes any curbRegulationOverrides field so pre-V25 saves migrate with none. */
function stripCurbRegulationOverridesForMigration(input: unknown): unknown {
  if (!isRecord(input) || !isRecord(input.transportation3R)) return input;
  if (!isRecord(input.transportation3R.parking)) return input;
  const { curbRegulationOverrides: _curbRegulationOverrides, ...parking } =
    input.transportation3R.parking;
  return {
    ...input,
    transportation3R: { ...input.transportation3R, parking },
  };
}

/**
 * Loads V25. V24 and older saves migrate through hydrateCoreV24 with any
 * `curbRegulationOverrides` field stripped (the V24 signal-timing
 * precedent): their parking snapshots carry no such field in genuine saves,
 * so every segment restores with its derived regulation and continues
 * exactly as it did before, and a forged field on a pre-V25 envelope
 * changes nothing.
 */
export function hydrateCoreV25(input: unknown): SimulationCore {
  if (!isRecord(input) || input.saveVersion !== 25)
    return hydrateCoreV24(stripCurbRegulationOverridesForMigration(input));
  if (input.gameVersion !== "0.25.0-curb-regulation")
    throw new Error("invalid V25 game version");
  return hydrateCoreV24({
    ...input,
    saveVersion: 24,
    gameVersion: "0.24.0-signal-timing",
  });
}

// ---- Save V26: per-facility water storage levels (Phase 9.1).
// `waterSupply` is a new top-level field listing every placed water
// facility's storage (sorted by facility id, always emitted, empty when
// none is placed). Pre-V26 saves carry no such field; migrated facilities
// start with full storage, which keeps a surplus city tick-identical and
// gives a deficit city one documented buffer discharge. Forged fields on
// pre-V26 envelopes are stripped, never honoured. Current-version payloads
// are validated whole by WaterSupplySystem.restore against the restored
// facility list (unknown/duplicate/non-water ids, fractional/negative/
// over-capacity storage all throw) before the candidate core is returned.
export type SaveV26 = Omit<SaveV25, "saveVersion" | "gameVersion"> &
  Readonly<{
    saveVersion: 26;
    gameVersion: "0.26.0-water-supply";
    waterSupply: WaterSupplySnapshot;
  }>;

export function serializeCoreV26(
  core: SimulationCore,
  baseV25: SaveV25 = serializeCoreV25(core),
): SaveV26 {
  return Object.freeze({
    ...baseV25,
    saveVersion: 26,
    gameVersion: "0.26.0-water-supply",
    waterSupply: core.waterSupply.snapshot(),
  });
}

/** Removes any waterSupply field so pre-V26 saves migrate with none (storage seeds full). */
function stripWaterSupplyForMigration(input: unknown): unknown {
  if (!isRecord(input)) return input;
  const { waterSupply: _waterSupply, ...rest } = input;
  return rest;
}

/**
 * Loads V26. V25 and older saves migrate through hydrateCoreV25 with any
 * `waterSupply` field stripped (the V25 curb-regulation precedent): their
 * placed water facilities are restored facts and storage seeds full on
 * first use, and a forged field on a pre-V26 envelope changes nothing.
 */
export function hydrateCoreV26(input: unknown): SimulationCore {
  if (!isRecord(input) || input.saveVersion !== 26)
    return hydrateCoreV25(stripWaterSupplyForMigration(input));
  if (input.gameVersion !== "0.26.0-water-supply")
    throw new Error("invalid V26 game version");
  if (!isRecord(input.waterSupply))
    throw new Error("waterSupply must be an object");
  const save = input as unknown as SaveV26;
  const { waterSupply, ...withoutWaterSupply } = save;
  const core = hydrateCoreV25({
    ...withoutWaterSupply,
    saveVersion: 25,
    gameVersion: "0.25.0-curb-regulation",
  });
  core.waterSupply.restore(waterSupply, core.utilities.listFacilities());
  return core;
}

// ---- Save V27: per-facility wastewater pending queues (Phase 9.2).
// `wastewater` is a new top-level field listing every placed water
// facility's pending queue (sorted by facility id, always emitted, empty
// when none is placed). Pre-V27 saves carry no such field; migrated
// facilities start with an empty queue, which keeps a surplus city (queue
// empty every pass) tick-identical and fabricates no backlog. Forged
// fields on pre-V27 envelopes are stripped, never honoured. Current-version
// payloads are validated whole by WastewaterSystem.restore against the
// restored facility list (unknown/duplicate/non-water ids, missing records,
// fractional/negative/over-capacity pending all throw) before the candidate
// core is returned.
export type SaveV27 = Omit<SaveV26, "saveVersion" | "gameVersion"> &
  Readonly<{
    saveVersion: 27;
    gameVersion: "0.27.0-wastewater";
    wastewater: WastewaterSnapshot;
  }>;

export function serializeCoreV27(
  core: SimulationCore,
  baseV26: SaveV26 = serializeCoreV26(core),
): SaveV27 {
  return Object.freeze({
    ...baseV26,
    saveVersion: 27,
    gameVersion: "0.27.0-wastewater",
    wastewater: core.wastewater.snapshot(),
  });
}

/** Removes any wastewater field so pre-V27 saves migrate with none (queues derive empty). */
function stripWastewaterForMigration(input: unknown): unknown {
  if (!isRecord(input)) return input;
  const { wastewater: _wastewater, ...rest } = input;
  return rest;
}

/**
 * Loads V27. V26 and older saves migrate through hydrateCoreV26 with any
 * `wastewater` field stripped (the V26 water-supply precedent): their
 * placed water facilities are restored facts and queues derive empty on
 * first use, and a forged field on a pre-V27 envelope changes nothing.
 */
export function hydrateCoreV27(input: unknown): SimulationCore {
  if (!isRecord(input) || input.saveVersion !== 27)
    return hydrateCoreV26(stripWastewaterForMigration(input));
  if (input.gameVersion !== "0.27.0-wastewater")
    throw new Error("invalid V27 game version");
  if (!isRecord(input.wastewater))
    throw new Error("wastewater must be an object");
  const save = input as unknown as SaveV27;
  const { wastewater, ...withoutWastewater } = save;
  const core = hydrateCoreV26({
    ...withoutWastewater,
    saveVersion: 26,
    gameVersion: "0.26.0-water-supply",
  });
  core.wastewater.restore(wastewater, core.utilities.listFacilities());
  return core;
}

// ---- Save V28: sparse road-surface wear by current 3R segment ID.
export type SaveV28 = Omit<SaveV27, "saveVersion" | "gameVersion"> &
  Readonly<{
    saveVersion: 28;
    gameVersion: "0.28.0-pavement-maintenance";
    pavementWear: readonly PavementWearRow[];
  }>;

export function serializeCoreV28(
  core: SimulationCore,
  baseV27: SaveV27 = serializeCoreV27(core),
): SaveV28 {
  return Object.freeze({
    ...baseV27,
    saveVersion: 28,
    gameVersion: "0.28.0-pavement-maintenance",
    pavementWear: core.transportation3R.pavementSnapshot(),
  });
}

/** Only V28 can supply wear. Hydration validates references against the rebuilt candidate road network. */
export function hydrateCoreV28(input: unknown): SimulationCore {
  if (!isRecord(input)) return hydrateCoreV27(input);
  const { pavementWear, ...withoutPavementWear } = input;
  if (input.saveVersion !== 28) return hydrateCoreV27(withoutPavementWear);
  if (input.gameVersion !== "0.28.0-pavement-maintenance")
    throw new Error("invalid V28 game version");
  if (!Array.isArray(pavementWear))
    throw new Error("pavementWear must be an array");
  const core = hydrateCoreV27({
    ...withoutPavementWear,
    saveVersion: 27,
    gameVersion: "0.27.0-wastewater",
  });
  core.transportation3R.restorePavement(pavementWear);
  return core;
}

// ---- Save V29: resident attribution for civic facility employees.
export type SaveV29 = Omit<SaveV28, "saveVersion" | "gameVersion"> &
  Readonly<{
    saveVersion: 29;
    gameVersion: "0.29.0-civic-employment";
    civicResidentStaff: readonly Readonly<{
      facilityId: string;
      residents: number;
    }>[];
  }>;

export function serializeCoreV29(
  core: SimulationCore,
  baseV28: SaveV28 = serializeCoreV28(core),
): SaveV29 {
  return Object.freeze({
    ...baseV28,
    saveVersion: 29,
    gameVersion: "0.29.0-civic-employment",
    civicResidentStaff: core.civicInstitutions.residentStaffSnapshot(),
  });
}

/** Older saves did not identify employee origin; migrate their headcount as regional. */
export function hydrateCoreV29(input: unknown): SimulationCore {
  if (!isRecord(input)) return hydrateCoreV28(input);
  const { civicResidentStaff, ...withoutCivicResidentStaff } = input;
  if (input.saveVersion !== 29)
    return hydrateCoreV28(withoutCivicResidentStaff);
  if (input.gameVersion !== "0.29.0-civic-employment")
    throw new Error("invalid V29 game version");
  const core = hydrateCoreV28({
    ...withoutCivicResidentStaff,
    saveVersion: 28,
    gameVersion: "0.28.0-pavement-maintenance",
  });
  core.civicInstitutions.restoreResidentStaff(civicResidentStaff);
  core.skilledLabor.adoptCivicBaseline();
  return core;
}

export type SaveV30 = Omit<SaveV29, "saveVersion" | "gameVersion"> &
  Readonly<{
    saveVersion: 30;
    gameVersion: "0.30.0-crossing-priority";
    crossings: ReturnType<SimulationCore["mobility"]["crossingWindows"]>;
  }>;

export function serializeCoreV30(
  core: SimulationCore,
  base: SaveV29 = serializeCoreV29(core),
): SaveV30 {
  return Object.freeze({
    ...base,
    saveVersion: 30,
    gameVersion: "0.30.0-crossing-priority",
    crossings: core.mobility.crossingWindows(),
  });
}

export function hydrateCoreV30(input: unknown): SimulationCore {
  if (!isRecord(input)) return hydrateCoreV29(input);
  const { crossings, ...base } = input;
  if (input.saveVersion !== 30) return hydrateCoreV29(base);
  if (input.gameVersion !== "0.30.0-crossing-priority")
    throw new Error("invalid V30 game version");
  const core = hydrateCoreV29({
    ...base,
    saveVersion: 29,
    gameVersion: "0.29.0-civic-employment",
  });
  core.mobility.restoreCrossings(
    crossings,
    core.transportationGraph,
    core.clock.tick,
  );
  return core;
}

// ---- Save V31: terrain-edit revision and original construction permissions.
export type SaveV31 = Omit<SaveV30, "saveVersion" | "gameVersion"> &
  Readonly<{
    saveVersion: 31;
    gameVersion: "0.31.0-terrain-sculpting";
    terrainSculpting: ReturnType<
      SimulationCore["world"]["terrainSculptingSnapshot"]
    >;
  }>;

export function serializeCoreV31(
  core: SimulationCore,
  base: SaveV30 = serializeCoreV30(core),
): SaveV31 {
  return Object.freeze({
    ...base,
    saveVersion: 31,
    gameVersion: "0.31.0-terrain-sculpting",
    terrainSculpting: core.world.terrainSculptingSnapshot(),
  });
}

export function hydrateCoreV31(input: unknown): SimulationCore {
  if (!isRecord(input)) return hydrateCoreV30(input);
  const { terrainSculpting, ...base } = input;
  if (input.saveVersion !== 31) return hydrateCoreV30(base);
  if (input.gameVersion !== "0.31.0-terrain-sculpting")
    throw new Error("invalid V31 game version");
  if (
    !isRecord(terrainSculpting) ||
    !Number.isSafeInteger(terrainSculpting.revision) ||
    Number(terrainSculpting.revision) < 0 ||
    !Array.isArray(terrainSculpting.buildablePermissions) ||
    Array.from(terrainSculpting.buildablePermissions).some(
      (value) => typeof value !== "boolean",
    )
  )
    throw new Error("invalid terrainSculpting state");
  const core = hydrateCoreV30({
    ...base,
    saveVersion: 30,
    gameVersion: "0.30.0-crossing-priority",
  });
  core.world.restoreTerrainSculpting(terrainSculpting);
  return core;
}

// ---- Save V32: player-set private-car turn restrictions.
export type SaveV32 = Omit<SaveV31, "saveVersion" | "gameVersion"> &
  Readonly<{
    saveVersion: 32;
    gameVersion: "0.32.0-turn-restrictions";
    privateCarLeftTurnBans: readonly string[];
  }>;

export function serializeCoreV32(
  core: SimulationCore,
  base: SaveV31 = serializeCoreV31(core),
): SaveV32 {
  return Object.freeze({
    ...base,
    saveVersion: 32,
    gameVersion: "0.32.0-turn-restrictions",
    privateCarLeftTurnBans: core.transportation3R.privateCarLeftTurnSnapshot(),
  });
}

export function hydrateCoreV32(input: unknown): SimulationCore {
  if (!isRecord(input)) return hydrateCoreV31(input);
  const { privateCarLeftTurnBans, ...base } = input;
  if (input.saveVersion !== 32) return hydrateCoreV31(base);
  if (input.gameVersion !== "0.32.0-turn-restrictions")
    throw new Error("invalid V32 game version");
  const core = hydrateCoreV31({
    ...base,
    saveVersion: 31,
    gameVersion: "0.31.0-terrain-sculpting",
  });
  core.transportation3R.restorePrivateCarLeftTurns(
    privateCarLeftTurnBans,
    core.roads,
    core.transportationGraph,
  );
  return core;
}

export type SaveV33 = Omit<SaveV32, "saveVersion" | "gameVersion"> &
  Readonly<{
    saveVersion: 33;
    gameVersion: "0.33.0-unemployment-duration";
    unemploymentDuration: ReturnType<
      SimulationCore["unemploymentDuration"]["snapshot"]
    >;
  }>;

export function serializeCoreV33(
  core: SimulationCore,
  base: SaveV32 = serializeCoreV32(core),
): SaveV33 {
  return Object.freeze({
    ...base,
    saveVersion: 33,
    gameVersion: "0.33.0-unemployment-duration",
    unemploymentDuration: core.unemploymentDuration.snapshot(),
  });
}

export function hydrateCoreV33(input: unknown): SimulationCore {
  if (!isRecord(input)) return hydrateCoreV32(input);
  const { unemploymentDuration, ...base } = input;
  if (input.saveVersion !== 33) return hydrateCoreV32(base);
  if (input.gameVersion !== "0.33.0-unemployment-duration")
    throw new Error("invalid V33 game version");
  const core = hydrateCoreV32({
    ...base,
    saveVersion: 32,
    gameVersion: "0.32.0-turn-restrictions",
  });
  core.unemploymentDuration.restore(unemploymentDuration, core.clock.tick);
  return core;
}

export type SaveV34 = Omit<SaveV33, "saveVersion" | "gameVersion"> &
  Readonly<{
    saveVersion: 34;
    gameVersion: "0.34.0-alternate-feeder-isolation";
    isolatedAlternatePowerPlantIds: readonly string[];
  }>;

export function serializeCoreV34(
  core: SimulationCore,
  base: SaveV33 = serializeCoreV33(core),
): SaveV34 {
  return Object.freeze({
    ...base,
    saveVersion: 34,
    gameVersion: "0.34.0-alternate-feeder-isolation",
    isolatedAlternatePowerPlantIds:
      core.utilities.alternatePowerIsolationSnapshot(),
  });
}

export function hydrateCoreV34(input: unknown): SimulationCore {
  if (!isRecord(input)) return hydrateCoreV33(input);
  const { isolatedAlternatePowerPlantIds, ...previous } = input;
  if (input.saveVersion !== 34) return hydrateCoreV33(previous);
  if (input.gameVersion !== "0.34.0-alternate-feeder-isolation")
    throw new Error("invalid V34 game version");
  const core = hydrateCoreV33({
    ...previous,
    saveVersion: 33,
    gameVersion: "0.33.0-unemployment-duration",
  });
  core.utilities.restoreAlternatePowerIsolation(isolatedAlternatePowerPlantIds);
  return core;
}
