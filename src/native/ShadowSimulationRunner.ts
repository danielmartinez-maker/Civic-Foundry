import type {
  CivicInstitutionSystem,
  ServiceFacilitySystem,
} from "../simulation/services/ServiceFacilitySystem.ts";
import type { ServiceVehicleSystem } from "../simulation/services/ServiceVehicleSystem.ts";
import type { ServiceDispatchSystem } from "../simulation/services/ServiceDispatchSystem.ts";
import type { FirmAccountsSystem } from "../simulation/economy/EconomyScheduler.ts";
import type {
  WaterSupplySystem,
  WastewaterSystem,
} from "../simulation/utilities/UtilitySystem.ts";
import type {
  RealEstateRegistry,
  PropertyMarketSystem,
  PropertyMarkets,
} from "../simulation/development/PropertyMarketSystem.ts";
import type {
  HouseholdRegistry,
  PopulationSystem,
} from "../simulation/population/PopulationSystem.ts";
import type { Transportation3RRuntime } from "../simulation/transportation/TransportNetworkStore.ts";
import type { SimulationCore } from "../simulation/core/SimulationCore.ts";
import {
  NativeEngineBridge,
  nativeShadowEnabledFromGlobal,
} from "./NativeEngineBridge.ts";
import type {
  NativeCommand,
  NativeDomainHash,
  NativeEngineAddon,
} from "./NativeEngineTypes.ts";

export type ShadowReferenceRuntime = Readonly<{
  submit: (commands: readonly NativeCommand[]) => void;
  step: (ticks: number) => void;
  domainHash?: (domain: string) => bigint;
}>;

export type ShadowDomainComparison = Readonly<{
  domain: string;
  native: NativeDomainHash;
  /** Equal hashes alone do not establish replay parity or gameplay ownership. */
  evidence: "reference-snapshot" | "unclassified-hash" | "unavailable";
  reference?: bigint;
  matches?: boolean;
}>;

export type ShadowSimulationSession = Readonly<{
  runner: ShadowSimulationRunner;
  dispose: () => void;
}>;

export type ProjectionDomain =
  | "world"
  | "cadastre"
  | "buildings"
  | "transportation"
  | "households"
  | "population"
  | "economy"
  | "realestate"
  | "propertymarkets"
  | "utilities"
  | "services";

export class ShadowSimulationRunner {
  private readonly reference: ShadowReferenceRuntime;
  private readonly native: NativeEngineBridge;
  private fault: Error | undefined;
  // Projection inputs are reference-fed even if fetched after a shadow step.
  // Keep provenance conservative; an invalidated native hash is unavailable.
  private readonly referenceFedDomains = new Set<string>();

  constructor(reference: ShadowReferenceRuntime, native: NativeEngineBridge) {
    this.reference = reference;
    this.native = native;
  }

  private requireSynchronizedPair(): void {
    if (this.fault) throw this.fault;
  }

  private notePairFailure(operation: string, error: unknown): void {
    this.fault = new Error(
      `Shadow simulation faulted during ${operation}. Rebuild both runtimes from the same checkpoint.`,
      { cause: error },
    );
  }

  submit(commands: readonly NativeCommand[]): void {
    this.requireSynchronizedPair();
    const normalized = this.native.submit(commands);
    try {
      this.reference.submit(normalized);
    } catch (error) {
      this.notePairFailure("command submission", error);
      throw error;
    }
  }

  step(ticks = 1): void {
    this.requireSynchronizedPair();
    // Either runtime can report failure after committing some ticks; there is
    // no atomic cross-engine rollback. Do not compare potentially skewed state.
    try {
      this.native.step(ticks);
      this.reference.step(ticks);
    } catch (error) {
      this.notePairFailure("step", error);
      throw error;
    }
  }

  loadReferenceProjections(
    core: SimulationCore,
    domains: readonly ProjectionDomain[],
  ): void {
    this.requireSynchronizedPair();
    for (const domain of domains) {
      let input: unknown;
      switch (domain) {
        case "world":
          input = core.world.snapshotAuthoritative();
          break;
        case "cadastre": {
          const snapshot = core.cadastre.snapshot();
          input = {
            ...snapshot,
            parcels: snapshot.parcels.map((parcel) => ({
              ...parcel,
              boundary: core.cadastre.parcelPolygon(parcel.id),
            })),
          };
          break;
        }
        case "buildings":
          input = core.buildings.listV2();
          break;
        case "transportation": {
          const runtime = core.transportation3R;
          const { junctions, segments, carriageways, lanes, movements } =
            runtime.networkSnapshot();
          input = {
            network: { junctions, segments, carriageways, lanes, movements },
            control: runtime.intersections.snapshot(),
            routing: runtime.dynamicRouting.snapshot(),
            parking: runtime.parking.snapshot(),
            incidents: runtime.incidents.snapshot(),
          };
          break;
        }
        case "population":
          input = {
            aggregate: { population: core.population.population },
            households: core.households.snapshot(),
            lifeCycle: core.households.lifeCycleSnapshot(),
          };
          break;
        case "households":
          input = {
            households: core.households.snapshot(),
            people: core.households.people(),
            lifeCycle: core.households.lifeCycleSnapshot(),
          };
          break;
        case "economy":
          input = core.firmAccounts.snapshot();
          break;
        case "realestate":
          input = core.realEstate.snapshot();
          break;
        case "propertymarkets":
          input = {
            property: core.propertyMarket.snapshot(),
            markets: core.propertyMarkets.snapshot(),
          };
          break;
        case "utilities":
          input = {
            waterSupply: core.waterSupply.snapshot(),
            wastewater: core.wastewater.snapshot(),
          };
          break;
        case "services": {
          const institutions = core.civicInstitutions.snapshot();
          input = {
            facilities: {
              facilities: core.services.listFacilities(),
              funding: core.services.fundingSnapshot(),
              fiscalPaymentRatio: core.services.getFiscalPaymentRatio(),
              nextFacilityId: core.services.getNextId(),
            },
            institutions,
            vehicles: { vehicles: core.serviceVehicles.listVehicles() },
            dispatch: {
              jobs: core.serviceDispatch.listJobs(),
              nextJobId: core.serviceDispatch.getNextJobId(),
            },
          };
          break;
        }
      }
      const json = JSON.stringify(input, (_key, value: unknown) => {
        if (typeof value === "number" && !Number.isFinite(value))
          throw new Error("projection input must contain finite numbers");
        return value;
      });
      this.native.loadProjectionInput(domain, JSON.parse(json) as unknown);
      this.referenceFedDomains.add(domain);
    }
  }

  compareDomains(
    domains: readonly string[],
  ): readonly ShadowDomainComparison[] {
    this.requireSynchronizedPair();
    return Object.freeze(
      domains.map((domain) => {
        const native = this.native.domainHash(domain);
        if (native.ownership === "unowned" || !this.reference.domainHash)
          return Object.freeze({
            domain,
            native,
            evidence: "unavailable" as const,
          });
        const reference = this.reference.domainHash(domain);
        return Object.freeze({
          domain,
          native,
          reference,
          evidence: this.referenceFedDomains.has(domain)
            ? ("reference-snapshot" as const)
            : ("unclassified-hash" as const),
          matches: reference === native.value,
        });
      }),
    );
  }
}

export function createShadowSimulationSessionIfEnabled(
  reference: ShadowReferenceRuntime,
  addon: NativeEngineAddon,
  config: Readonly<{
    seed?: number;
    startTick?: number;
    speed?: 0 | 1 | 2 | 4;
  }> = {},
  scope: unknown = globalThis,
): ShadowSimulationSession | null {
  if (!nativeShadowEnabledFromGlobal(scope)) return null;

  const bridge = new NativeEngineBridge(addon, config);
  const runner = new ShadowSimulationRunner(reference, bridge);
  return Object.freeze({
    runner,
    dispose: () => bridge.dispose(),
  });
}

// Version 2 uses the same sorted JSON / UTF-8 FNV-1a contract as the native
// domain hashes. Quantization is a proposed reference policy, not parity proof.
import type { WorldFoundation } from "../world/foundation/WorldFoundation.ts";
import type { WorldFoundationSnapshot } from "../world/foundation/WorldFoundationTypes.ts";

function worldPrecision(key: string): number {
  if (["slope", "aspectRadians", "x", "y"].includes(key)) return 8;
  if (
    [
      "soilDepthMeters",
      "bearingCapacityKpa",
      "bedrockDepthMeters",
      "groundwaterDepthMeters",
      "elevation",
    ].includes(key)
  )
    return 5;
  return 6;
}

function normalizeWorldValue(value: unknown, key = ""): unknown {
  if (typeof value === "number") {
    const integerKeys = [
      "width",
      "height",
      "seed",
      "outletIndex",
      "memberCount",
      "upstreamAreaCells",
      "fromIndex",
      "toIndex",
      "receiver",
      "flowAccumulation",
      "accumulation",
    ];
    if (integerKeys.includes(key) && !Number.isInteger(value))
      throw new Error("world " + key + " must be an integer");
    return quantize(
      value,
      integerKeys.includes(key) ? 0 : worldPrecision(key),
      "world " + key,
    );
  }
  if (Array.isArray(value))
    return value.map((item) => normalizeWorldValue(item, key));
  if (value !== null && typeof value === "object") {
    const input = value as Record<string, unknown>;
    const result: Record<string, unknown> = {};
    for (const name of Object.keys(input).sort())
      result[name] = normalizeWorldValue(input[name], name);
    return result;
  }
  return value;
}

/** A detached canonical JSON projection; the source world remains authoritative. */
export function projectWorldFoundation(
  world: WorldFoundation,
): WorldFoundationSnapshot {
  const snapshot = world.snapshotAuthoritative();
  const compareId = (a: { id: string }, b: { id: string }): number =>
    a.id < b.id ? -1 : a.id > b.id ? 1 : 0;
  return normalizeWorldValue({
    ...snapshot,
    geography: { entities: [...snapshot.geography.entities].sort(compareId) },
    hydrology: {
      ...snapshot.hydrology,
      watersheds: [...snapshot.hydrology.watersheds].sort(compareId),
      channels: [...snapshot.hydrology.channels].sort(compareId),
    },
  }) as WorldFoundationSnapshot;
}

/** Reference hash, independent of the native domain's ownership status. */
export function hashWorldFoundation(world: WorldFoundation): Readonly<{
  version: 2;
  value: bigint;
  sections: Readonly<Record<keyof WorldFoundationSnapshot, bigint>>;
}> {
  const projection = projectWorldFoundation(world);
  const sections = Object.fromEntries(
    (Object.keys(projection) as (keyof WorldFoundationSnapshot)[]).map(
      (key) => [key, hashJson(projection[key])],
    ),
  ) as Record<keyof WorldFoundationSnapshot, bigint>;
  return { version: 2, value: hashJson(projection), sections };
}

function hashJson(value: unknown): bigint {
  const bytes = new TextEncoder().encode(JSON.stringify(value));
  let hash = 14_695_981_039_346_656_037n;
  for (const byte of bytes)
    hash = BigInt.asUintN(64, (hash ^ BigInt(byte)) * 1_099_511_628_211n);
  return hash;
}

type UtilitiesReference = Readonly<{
  waterSupply: WaterSupplySystem;
  wastewater: WastewaterSystem;
}>;

/** Persisted water storage and wastewater queues, detached from the live systems. */
export function projectUtilities(core: UtilitiesReference) {
  const compare = (a: { facilityId: string }, b: { facilityId: string }) =>
    a.facilityId < b.facilityId ? -1 : a.facilityId > b.facilityId ? 1 : 0;
  return {
    wastewater: {
      facilities: [...core.wastewater.snapshot().facilities]
        .sort(compare)
        .map((row) => ({
          facilityId: row.facilityId,
          pendingUnits: row.pendingUnits,
        })),
    },
    waterSupply: {
      facilities: [...core.waterSupply.snapshot().facilities]
        .sort(compare)
        .map((row) => ({
          facilityId: row.facilityId,
          storageUnits: row.storageUnits,
        })),
    },
  };
}

export function hashUtilities(core: UtilitiesReference) {
  const projection = projectUtilities(core);
  return {
    version: 1 as const,
    value: hashJson(projection),
    sections: {
      waterSupply: hashJson(projection.waterSupply),
      wastewater: hashJson(projection.wastewater),
    },
  };
}

function quantize(value: number, precision: number, label: string): number {
  if (!Number.isFinite(value)) throw new Error(label + " must be finite");
  const scaled = value * 10 ** precision;
  if (!Number.isFinite(scaled) || Math.abs(scaled) > 2 ** 53)
    throw new Error(label + " exceeds the safe magnitude range");
  const magnitude = Math.abs(scaled);
  const whole = Math.floor(magnitude);
  const rounded = whole + (magnitude - whole >= 0.5 ? 1 : 0);
  return rounded === 0 ? 0 : scaled < 0 ? -rounded : rounded;
}

import type { CadastralGraph } from "../world/cadastre/CadastralGraph.ts";
import type { WorldPoint } from "../world/cadastre/Geometry.ts";

// Cadastre v1 precision: coordinates 6 decimals in metres; parcel areas 6
// decimals in m?; ticks are integers. Area rounding is at most 0.0000005 m?,
// well below the 0.05 m? cadastral conservation tolerance. Coordinate rounding
// has a perimeter-dependent area effect and has no universal area bound.
type ProjectedPoint = Readonly<{ x: number; y: number }>;
function cadastrePoint(point: WorldPoint): ProjectedPoint {
  return {
    x: quantize(point.x, 6, "cadastre x"),
    y: quantize(point.y, 6, "cadastre y"),
  };
}

// V1 has one outer ring per parcel. Interior rings require a projection version bump.
// Rings are unclosed, counterclockwise, and start at the smallest quantized vertex.
function cadastreRing(ring: readonly WorldPoint[]): readonly ProjectedPoint[] {
  const points = ring.map(cadastrePoint);
  const equal = (a: ProjectedPoint, b: ProjectedPoint) =>
    a.x === b.x && a.y === b.y;
  const first = points[0];
  const last = points.at(-1);
  if (first && last && equal(first, last)) points.pop();
  if (new Set(points.map((p) => p.x + "," + p.y)).size < 3)
    throw new Error("cadastre ring has fewer than three distinct vertices");
  let area = 0n;
  for (let i = 0; i < points.length; i++) {
    const a = points[i];
    const b = points[(i + 1) % points.length];
    if (!a || !b) throw new Error("invalid cadastre ring");
    area += BigInt(a.x) * BigInt(b.y) - BigInt(b.x) * BigInt(a.y);
  }
  if (area === 0n) throw new Error("cadastre ring has zero area");
  if (area < 0n) points.reverse();
  let min = 0;
  for (let i = 1; i < points.length; i++) {
    const p = points[i];
    const q = points[min];
    if (p && q && (p.x < q.x || (p.x === q.x && p.y < q.y))) min = i;
  }
  return [...points.slice(min), ...points.slice(0, min)];
}

const compareId = (a: { id: string }, b: { id: string }): number =>
  a.id < b.id ? -1 : a.id > b.id ? 1 : 0;
const sortedIds = (ids: readonly string[]): string[] => [...ids].sort();

/** Detached reference state; topology and history remain authoritative in the graph. */
export function projectCadastre(graph: CadastralGraph) {
  const snapshot = graph.snapshot();
  const projection = {
    nodes: [...snapshot.nodes]
      .sort(compareId)
      .map((n) => ({ ...n, point: cadastrePoint(n.point) })),
    edges: [...snapshot.edges].sort(compareId),
    blocks: [...snapshot.blocks].sort(compareId).map((b) => ({
      ...b,
      boundary: cadastreRing(b.boundary),
      parcelIds: sortedIds(b.parcelIds),
      roadEdgeIds: sortedIds(b.roadEdgeIds),
    })),
    parcels: [...snapshot.parcels].sort(compareId).map((p) => ({
      ...p,
      boundary: cadastreRing(graph.parcelPolygon(p.id)),
      boundaryEdgeIds: sortedIds(p.boundaryEdgeIds),
      areaM2: quantize(p.areaM2, 6, "cadastre areaM2"),
      centroid: cadastrePoint(p.centroid),
      frontageEdgeIds: sortedIds(p.frontageEdgeIds),
      accessEdgeIds: sortedIds(p.accessEdgeIds),
      historicalParentIds: sortedIds(p.historicalParentIds),
    })),
    easements: [...snapshot.easements].sort(compareId).map((e) => ({
      ...e,
      parcelIds: sortedIds(e.parcelIds),
      geometry: e.geometry.map(cadastrePoint),
    })),
    lineage: [...snapshot.lineage].sort(compareId).map((e) => ({
      ...e,
      tick: quantize(e.tick, 0, "cadastre tick"),
      sourceParcelIds: sortedIds(e.sourceParcelIds),
      resultingParcelIds: sortedIds(e.resultingParcelIds),
    })),
  };
  return sortJsonKeys(projection) as typeof projection;
}

function sortJsonKeys(value: unknown): unknown {
  if (Array.isArray(value)) return value.map(sortJsonKeys);
  if (value !== null && typeof value === "object") {
    const obj = value as Record<string, unknown>;
    return Object.fromEntries(
      Object.keys(obj)
        .sort()
        .map((key) => [key, sortJsonKeys(obj[key])]),
    );
  }
  return value;
}

export function hashCadastre(graph: CadastralGraph) {
  const projection = projectCadastre(graph);
  const sections = Object.fromEntries(
    Object.keys(projection).map((key) => [
      key,
      hashJson(projection[key as keyof typeof projection]),
    ]),
  ) as Record<keyof typeof projection, bigint>;
  return { version: 1 as const, value: hashJson(projection), sections };
}

import type { BuildingSystem } from "../simulation/buildings/BuildingSystem.ts";

// Scaled integers: geometry, area, ratios, condition and costs use six
// decimals; counts, years, floor levels and tick timestamps must be integral;
// tick durations are quantized like other continuous values.
function normalizeBuildingValue(value: unknown, key = ""): unknown {
  if (typeof value === "number") {
    const integer = [
      "stories",
      "yearBuilt",
      "level",
      "lastMajorRenovationTick",
      "approvalTick",
      "startedTick",
      "completionTick",
      "residentialUnits",
      "jobs",
      "hotelRooms",
    ].includes(key);
    if (integer && !Number.isSafeInteger(value))
      throw new Error("building " + key + " must be a safe integer");
    return quantize(value, integer ? 0 : 6, "building " + key);
  }
  if (Array.isArray(value))
    return value.map((item) => normalizeBuildingValue(item, key));
  if (value !== null && typeof value === "object") {
    return Object.fromEntries(
      Object.entries(value)
        .filter(([, item]) => item !== undefined)
        .map(([name, item]) => [name, normalizeBuildingValue(item, name)]),
    );
  }
  return value;
}

/** Detached projection of the canonical building store, excluding legacy state. */
export function projectBuildings(store: BuildingSystem) {
  const buildings = [...store.listV2()].sort(compareId);
  const ids = new Set<string>();
  for (const building of buildings) {
    if (!building.id.trim() || ids.has(building.id))
      throw new Error("invalid or duplicate building id");
    ids.add(building.id);
    if (
      !building.parcelIds.length ||
      building.parcelIds.some((id) => !id.trim()) ||
      new Set(building.parcelIds).size !== building.parcelIds.length
    )
      throw new Error("invalid building parcel ids");
  }
  const projection = {
    identity: buildings.map(
      ({ id, parcelIds, typologyId, developerId, ownerId, yearBuilt }) => ({
        id,
        parcelIds: sortedIds(parcelIds),
        typologyId,
        developerId,
        ownerId,
        yearBuilt,
      }),
    ),
    massing: buildings.map(
      ({
        id,
        footprint,
        grossFloorAreaM2,
        usableFloorAreaM2,
        heightMeters,
        stories,
        realizedFAR,
        coverageRatio,
        floors,
        entitlement,
        projectCost,
      }) => ({
        id,
        footprint: cadastreRing(footprint),
        grossFloorAreaM2,
        usableFloorAreaM2,
        heightMeters,
        stories,
        realizedFAR,
        coverageRatio,
        floors,
        entitlement: {
          ...entitlement,
          approvedUses: [...entitlement.approvedUses].sort(),
        },
        projectCost,
      }),
    ),
    lifecycle: buildings.map(({ id, status, lifecycle, project }) => ({
      id,
      status,
      lifecycle,
      project,
    })),
  };
  // Footprints have already been quantized by cadastreRing.
  const normalized = normalizeBuildingValue({
    ...projection,
    massing: projection.massing.map(({ footprint: _footprint, ...rest }) => ({
      ...rest,
      footprint: [],
    })),
  }) as typeof projection;
  normalized.massing = normalized.massing.map((item, index) => ({
    ...item,
    footprint: projection.massing[index]?.footprint ?? [],
  }));
  return sortJsonKeys(normalized) as typeof projection;
}

export function hashBuildings(store: BuildingSystem) {
  const projection = projectBuildings(store);
  const sections = {
    identity: hashJson(projection.identity),
    massing: hashJson(projection.massing),
    lifecycle: hashJson(projection.lifecycle),
  };
  return { version: 1 as const, value: hashJson(projection), sections };
}

// Timestamps and discrete counters are integers; physical quantities, costs,
// durations and credits use six decimal places.
function normalizeTransportation(value: unknown, key = ""): unknown {
  if (typeof value === "number") {
    const integer = [
      "tick",
      "queuedTick",
      "lastSteppedTick",
      "startTick",
      "endTick",
      "currentTick",
      "releaseTick",
      "costEpoch",
      "ordinal",
      "permissions",
      "capacity",
      "occupied",
      "cycleTicks",
      "horizontalThroughTicks",
      "horizontalLeftTicks",
      "verticalThroughTicks",
      "verticalLeftTicks",
      "phaseOffsetTicks",
    ].includes(key);
    if (integer && !Number.isSafeInteger(value))
      throw new Error("transportation " + key + " must be a safe integer");
    return quantize(value, integer ? 0 : 6, "transportation " + key);
  }
  if (Array.isArray(value))
    return value.map((item) => normalizeTransportation(item, key));
  if (value !== null && typeof value === "object") {
    const result: Record<string, unknown> = {};
    for (const name of Object.keys(value).sort())
      result[name] = normalizeTransportation(
        (value as Record<string, unknown>)[name],
        name,
      );
    return result;
  }
  return value;
}

/** Detached reference projection of the 3R runtime; callers refresh roads first. */
export function projectTransportation(runtime: Transportation3RRuntime) {
  const { junctions, segments, carriageways, lanes, movements } =
    runtime.networkSnapshot();
  return normalizeTransportation({
    network: { junctions, segments, carriageways, lanes, movements },
    control: runtime.intersections.snapshot(),
    routing: runtime.dynamicRouting.snapshot(),
    parking: runtime.parking.snapshot(),
    incidents: runtime.incidents.snapshot(),
  }) as Record<
    "network" | "control" | "routing" | "parking" | "incidents",
    unknown
  >;
}

export function hashTransportation(runtime: Transportation3RRuntime) {
  const projection = projectTransportation(runtime);
  const sections = {
    network: hashJson(projection.network),
    control: hashJson(projection.control),
    routing: hashJson(projection.routing),
    parking: hashJson(projection.parking),
    incidents: hashJson(projection.incidents),
  };
  return { version: 1 as const, value: hashJson(projection), sections };
}

type PopulationReference = Readonly<{
  population: PopulationSystem;
  households: HouseholdRegistry;
}>;

function normalizePopulation(value: unknown, key = ""): unknown {
  if (typeof value === "number") {
    const integer = [
      "population",
      "lastSettledTick",
      "lastMonthTick",
      "savings",
      "debt",
    ].includes(key);
    if (integer && !Number.isSafeInteger(value))
      throw new Error("population " + key + " must be a safe integer");
    return quantize(value, integer ? 0 : 6, "population " + key);
  }
  if (Array.isArray(value))
    return value.map((item) => normalizePopulation(item, key));
  if (value !== null && typeof value === "object") {
    const object = value as Record<string, unknown>;
    return Object.fromEntries(
      Object.keys(object)
        .sort()
        .map((name) => [name, normalizePopulation(object[name], name)]),
    );
  }
  return value;
}

/** Detached persisted aggregate, weighted cohorts, and life-cycle reference state. */
export function projectPopulation(core: PopulationReference) {
  const snapshot = core.households.snapshot();
  const cohorts = [...snapshot.cohorts].sort((a, b) => {
    for (const key of ["buildingId", "band", "tenure", "type"] as const) {
      if (a[key] < b[key]) return -1;
      if (a[key] > b[key]) return 1;
    }
    return 0;
  });
  const projection = {
    aggregate: { population: core.population.population },
    households: { ...snapshot, cohorts },
    lifeCycle: core.households.lifeCycleSnapshot(),
  };
  return normalizePopulation(projection) as typeof projection;
}

export function hashPopulation(core: PopulationReference) {
  const projection = projectPopulation(core);
  const sections = {
    aggregate: hashJson(projection.aggregate),
    households: hashJson(projection.households),
    lifeCycle: hashJson(projection.lifeCycle),
  };
  return { version: 1 as const, value: hashJson(projection), sections };
}

type HouseholdsReference = Readonly<{ households: HouseholdRegistry }>;

/** Detached registry, derived weighted people, and life-cycle state. */
export function projectHouseholds(core: HouseholdsReference) {
  const snapshot = core.households.snapshot();
  const cohorts = [...snapshot.cohorts].sort((a, b) => {
    for (const key of ["buildingId", "band", "tenure", "type"] as const) {
      if (a[key] < b[key]) return -1;
      if (a[key] > b[key]) return 1;
    }
    return 0;
  });
  const projection = {
    households: { ...snapshot, cohorts },
    people: core.households.people(),
    lifeCycle: core.households.lifeCycleSnapshot(),
  };
  return normalizePopulation(projection) as typeof projection;
}

export function hashHouseholds(core: HouseholdsReference) {
  const projection = projectHouseholds(core);
  const sections = {
    households: hashJson(projection.households),
    people: hashJson(projection.people),
    lifeCycle: hashJson(projection.lifeCycle),
  };
  return { version: 1 as const, value: hashJson(projection), sections };
}

type RealEstateReference = Readonly<{ realEstate: RealEstateRegistry }>;

function normalizeRealEstate(value: unknown, key = ""): unknown {
  if (typeof value === "number") {
    if (!Number.isSafeInteger(value))
      throw new Error("real estate " + key + " must be a safe integer");
    return value === 0 ? 0 : value;
  }
  if (Array.isArray(value))
    return value.map((item) => normalizeRealEstate(item, key));
  if (value !== null && typeof value === "object") {
    const object = value as Record<string, unknown>;
    return Object.fromEntries(
      Object.keys(object)
        .sort()
        .map((name) => [name, normalizeRealEstate(object[name], name)]),
    );
  }
  return value;
}

/** Detached owner registry and its monetary ledger, in integer cents. */
export function projectRealEstate(core: RealEstateReference) {
  const snapshot = core.realEstate.snapshot();
  const owners = [...snapshot.owners].sort((a, b) =>
    a.ownerId < b.ownerId ? -1 : a.ownerId > b.ownerId ? 1 : 0,
  );
  const {
    balances,
    lastPostedTransaction,
    transfers,
    transferVolume,
    transferTaxes,
  } = snapshot;
  const projection = {
    owners,
    ledger: {
      balances,
      lastPostedTransaction,
      transfers,
      transferVolume,
      transferTaxes,
    },
  };
  return normalizeRealEstate(projection) as typeof projection;
}

export function hashRealEstate(core: RealEstateReference) {
  const projection = projectRealEstate(core);
  const sections = {
    owners: hashJson(projection.owners),
    ledger: hashJson(projection.ledger),
  };
  return { version: 1 as const, value: hashJson(projection), sections };
}

type PropertyMarketsReference = Readonly<{
  propertyMarket: PropertyMarketSystem;
  propertyMarkets: PropertyMarkets;
}>;

function normalizePropertyMarkets(value: unknown, key = ""): unknown {
  if (typeof value === "number") {
    const dollars = [
      "reservationValue",
      "price",
      "landValue",
      "improvementValue",
    ].includes(key);
    if (!dollars && !Number.isSafeInteger(value))
      throw new Error("property markets " + key + " must be a safe integer");
    const result = quantize(value, dollars ? 2 : 0, "property markets " + key);
    if (!Number.isSafeInteger(result))
      throw new Error("property markets " + key + " must be a safe integer");
    return result;
  }
  if (Array.isArray(value))
    return value.map((item) => normalizePropertyMarkets(item, key));
  if (value !== null && typeof value === "object") {
    const object = value as Record<string, unknown>;
    return Object.fromEntries(
      Object.keys(object)
        .sort()
        .map((name) => [name, normalizePropertyMarkets(object[name], name)]),
    );
  }
  return value;
}

/** Detached property holdings and ordered transaction and comparable histories. */
export function projectPropertyMarkets(core: PropertyMarketsReference) {
  const property = core.propertyMarket.snapshot();
  const markets = core.propertyMarkets.snapshot();
  const projection = {
    property: {
      ...property,
      holdings: [...property.holdings].sort((a, b) =>
        a.parcelId < b.parcelId ? -1 : a.parcelId > b.parcelId ? 1 : 0,
      ),
      transactions: property.transactions.map((transaction) => ({
        ...transaction,
        parcelIds: [...transaction.parcelIds].sort(),
      })),
    },
    markets: {
      ...markets,
      listings: [...markets.listings].sort((a, b) =>
        a.buildingId < b.buildingId ? -1 : a.buildingId > b.buildingId ? 1 : 0,
      ),
    },
  };
  return normalizePropertyMarkets(projection) as typeof projection;
}

export function hashPropertyMarkets(core: PropertyMarketsReference) {
  const projection = projectPropertyMarkets(core);
  const sections = {
    property: hashJson(projection.property),
    markets: hashJson(projection.markets),
  };
  return { version: 1 as const, value: hashJson(projection), sections };
}

type EconomyReference = Readonly<{ firmAccounts: FirmAccountsSystem }>;

function normalizeEconomy(value: unknown, key = ""): unknown {
  if (typeof value === "number") {
    if (!Number.isSafeInteger(value))
      throw new Error("economy " + key + " must be a safe integer");
    return quantize(value, 0, "economy " + key);
  }
  if (Array.isArray(value))
    return value.map((item) => normalizeEconomy(item, key));
  if (value !== null && typeof value === "object") {
    const object = value as Record<string, unknown>;
    return Object.fromEntries(
      Object.keys(object)
        .sort()
        .map((name) => [name, normalizeEconomy(object[name], name)]),
    );
  }
  return value;
}

/** Detached reference for the persisted firm accounts and their ledger. */
export function projectEconomy(core: EconomyReference) {
  const snapshot = core.firmAccounts.snapshot();
  const accounts = [...snapshot.accounts].sort((a, b) =>
    a.firmId < b.firmId ? -1 : a.firmId > b.firmId ? 1 : 0,
  );
  const projection = {
    accounts: { accounts },
    ledger: {
      balances: snapshot.balances,
      flows: snapshot.flows,
      writtenOff: snapshot.writtenOff,
      insolvencies: snapshot.insolvencies,
    },
  };
  return normalizeEconomy(projection) as typeof projection;
}

export function hashEconomy(core: EconomyReference) {
  const projection = projectEconomy(core);
  const sections = {
    accounts: hashJson(projection.accounts),
    ledger: hashJson(projection.ledger),
  };
  return { version: 1 as const, value: hashJson(projection), sections };
}
type ServicesReference = Readonly<{
  services: ServiceFacilitySystem;
  civicInstitutions: CivicInstitutionSystem;
  serviceVehicles: ServiceVehicleSystem;
  serviceDispatch: ServiceDispatchSystem;
}>;

function normalizeServices(value: unknown, key = ""): unknown {
  if (typeof value === "number") {
    const integer = [
      "x",
      "y",
      "nextFacilityId",
      "nextJobId",
      "lastShiftTick",
      "staff",
      "patients",
      "releaseTick",
      "arrivedTick",
      "stayTicks",
      "admitted",
      "turnedAway",
      "createdTick",
      "responseStartTick",
      "arrivalTick",
      "completionTick",
      "currentEdgeIndex",
      "accumulatedDelayTicks",
    ].includes(key);
    if (integer && !Number.isSafeInteger(value))
      throw new Error("services " + key + " must be a safe integer");
    return quantize(value, integer ? 0 : 6, "services " + key);
  }
  if (Array.isArray(value))
    return value.map((item) => normalizeServices(item, key));
  if (value !== null && typeof value === "object") {
    const object = value as Record<string, unknown>;
    return Object.fromEntries(
      Object.keys(object)
        .sort()
        .filter((name) => object[name] !== undefined)
        .map((name) => [name, normalizeServices(object[name], name)]),
    );
  }
  return value;
}

/** Detached persisted service authorities. Institution snapshot synchronizes facilities. */
export function projectServices(core: ServicesReference) {
  const institutions = core.civicInstitutions.snapshot();
  const byFacility = (a: { facilityId: string }, b: { facilityId: string }) =>
    a.facilityId < b.facilityId ? -1 : a.facilityId > b.facilityId ? 1 : 0;
  const healthcare = institutions.healthcare;
  const waste = institutions.waste;
  const projection = {
    facilities: {
      facilities: [...core.services.listFacilities()].sort(compareId),
      funding: core.services.fundingSnapshot(),
      fiscalPaymentRatio: core.services.getFiscalPaymentRatio(),
      nextFacilityId: core.services.getNextId(),
    },
    institutions: {
      ...institutions,
      facilities: [...institutions.facilities].sort(byFacility),
      ...(healthcare
        ? {
            healthcare: {
              ...healthcare,
              stays: [...healthcare.stays].sort(
                (a, b) =>
                  byFacility(a, b) ||
                  a.releaseTick - b.releaseTick ||
                  a.patients - b.patients,
              ),
              waiting: [...healthcare.waiting],
            },
          }
        : {}),
      ...(waste
        ? {
            waste: {
              ...waste,
              facilities: [...waste.facilities].sort(byFacility),
            },
          }
        : {}),
    },
    vehicles: {
      vehicles: [...core.serviceVehicles.listVehicles()].sort(compareId),
    },
    dispatch: {
      jobs: [...core.serviceDispatch.listJobs()].sort(compareId),
      nextJobId: core.serviceDispatch.getNextJobId(),
    },
  };
  return normalizeServices(projection) as typeof projection;
}

export function hashServices(core: ServicesReference) {
  const projection = projectServices(core);
  const sections = {
    dispatch: hashJson(projection.dispatch),
    facilities: hashJson(projection.facilities),
    institutions: hashJson(projection.institutions),
    vehicles: hashJson(projection.vehicles),
  };
  return { version: 1 as const, value: hashJson(projection), sections };
}
