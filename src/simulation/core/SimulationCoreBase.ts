import type { FreightGateway } from "../economy/TradeSystem.ts";
import { LegacySimulationCore } from "./LegacySimulationCore.ts";
import type { CellCoord, ZoneType } from "./types.ts";
import { RandomStreamRegistry } from "../kernel/RandomStreamRegistry.ts";
import type { DevelopmentFeasibilitySystem } from "../development/DevelopmentFeasibilitySystem.ts";
import type {
  DevelopmentAward,
  DeveloperCommitment,
  DevelopmentFeasibilityResult,
  PhysicalDevelopmentContext,
  PhysicalDevelopmentFeasibilityResult,
} from "../development/DevelopmentTypes.ts";
import { HighestBestUseSystem } from "../development/HighestBestUseSystem.ts";
import {
  DevelopmentFinanceBook,
  MortgageBook,
  type MortgageRefinanceOffer,
  type MortgageRefinanceQuotePage,
  type MortgageRefinanceResult,
  PlanningPipeline,
  RedevelopmentSafeguards,
  type DisplacementCheck,
  PropertyMarkets,
  PropertyMarketSystem,
  RealEstateRegistry,
  residentialUnits,
  type BuildingUnits,
  type MarketBuildingInput,
} from "../development/PropertyMarketSystem.ts";
import {
  ECONOMY_CADENCE,
  REAL_ESTATE_RULES,
  TRAVEL_DEMAND_RULES,
  type OwnerKind,
} from "../../data/economy.ts";
import {
  HOUSING_BAND_PROFILES,
  type HousingIncomeBand,
  type HousingTenure,
} from "../housing/HousingEconomics.ts";
import {
  HouseholdRegistry,
  bucketKeyForSeq,
  buildPersonView,
  materialisePersonBucket,
  planPersons,
  type PersonPlan,
  type PersonReadModel,
  type PersonReadModelDiagnostics,
  type PersonView,
} from "../population/PopulationSystem.ts";
import type {
  DevelopmentPolicyPatch,
  DevelopmentPolicyState,
} from "../development/DevelopmentPolicySystem.ts";
import type { HousingRelocationState } from "../housing/HousingRelocationSystem.ts";
import { SiteAssemblySystem } from "../development/SiteAssemblySystem.ts";
import { CadastralRuntimeMutationService } from "../land/CadastralRuntimeMutationService.ts";
import { BuildableEnvelopeSystem } from "../zoning/BuildableEnvelopeSystem.ts";
import { ZoningComplianceSystem } from "../zoning/ZoningComplianceSystem.ts";
import { districtForLegacyZone } from "../zoning/ZoningDistrictCatalog.ts";
import { BuildingMassingSystem } from "../buildings/BuildingMassingSystem.ts";
import { projectLegacyBuildingCandidate } from "../buildings/LegacyBuildingProjection.ts";
import { BuildingLifecycleSystem } from "../buildings/BuildingLifecycleSystem.ts";
import { RenovationSystem } from "../buildings/RenovationSystem.ts";
import {
  NEW_BUILDING_LIFECYCLE,
  type BuildingV2,
} from "../buildings/BuildingTypes.ts";
import {
  BUILDING_DEFINITION_BY_ID,
  BUILDING_VARIANTS,
  getBuildingDefinition,
  type BuildingIntensity,
} from "../../data/buildings.ts";
import {
  BUILDING_TYPOLOGY_BY_ID,
  typologyForLegacyDefinition,
} from "../../data/buildingTypologies.ts";
import type { Lot } from "../../world/lots/LotSystem.ts";
import {
  GREEN_CORRIDOR_RADIUS,
  WorldFoundation,
  type GreenCorridorAssessment,
  type StormSurfaceImpact,
  type StormSurfaceRequest,
} from "../../world/foundation/WorldFoundation.ts";
import { CadastralGraph } from "../../world/cadastre/CadastralGraph.ts";
import { ParcelGenerationSystem } from "../../world/cadastre/ParcelGenerationSystem.ts";
import {
  LEGACY_CELL_SIZE_METERS,
  pointInPolygon,
  polygonArea,
  polygonIntersection,
} from "../../world/cadastre/Geometry.ts";
import type { Parcel } from "../../world/cadastre/CadastralTypes.ts";
import type { WorldGenerationConfig } from "../../world/generation/WorldGenerationConfig.ts";
import { resolveWorldGenerationConfig } from "../../world/generation/WorldGenerationConfig.ts";
import type { ScenarioWorldDefinition } from "../../world/generation/ScenarioWorldDefinition.ts";
import type { TerrainGrid } from "../../world/terrain/TerrainGrid.ts";
import type { LandSuitabilityResult } from "../../world/terrain/SoilModel.ts";
import type { RoadType } from "../../data/roads.ts";
import type {
  DesignStormEvent,
  FloodResult,
} from "../../world/hydrology/HydrologyTypes.ts";
import type {
  FloodEventResolvedPayload,
  FloodEventStartedPayload,
  LocalHeatExposure,
  SeasonalWeather,
  WorldGeneratedPayload,
  WorldMigratedTo1RPayload,
} from "../../world/foundation/WorldFoundationTypes.ts";
import {
  MANAGED_PARKING_PREFIX,
  TRANSPORTATION_3R_INVARIANT_INTERVAL_TICKS,
  Transportation3RRuntime,
  crashServiceSeverity,
  crashSeverityForIncident,
  deriveParkingFacilities,
  transportationWeatherWetness,
  validateTransportation3R,
  type CurbRegulation,
  type ParkingFacility,
  type TransportationIncident,
} from "../transportation/TransportNetworkStore.ts";
import { nearestOccupiedBuildingAt } from "../services/IncidentSystem.ts";
import {
  assessFireRisks,
  type FireRiskAssessment,
  type UnresolvedServiceInputs,
} from "../services/ServiceDemandSystem.ts";
import { validateCrashResponses } from "../services/ServiceDispatchSystem.ts";
import {
  definitionForBuilding,
  type Building,
} from "../buildings/BuildingSystem.ts";
import {
  WastewaterSystem,
  WaterSupplySystem,
  validateWastewater,
  validateWaterSupply,
  type WastewaterFacilityPassRow,
  type WaterFacilityPassRow,
  type UtilitySnapshot,
} from "../utilities/UtilitySystem.ts";
import { WASTEWATER_RULES, WATER_SUPPLY_RULES } from "../../data/utilities.ts";
import {
  CivicInstitutionSystem,
  CIVIC_SHIFT_TICKS,
  validateCivicInstitutions,
} from "../services/ServiceFacilitySystem.ts";
import type { ServiceJob } from "../services/ServiceDispatchSystem.ts";
import type { ServiceVehicleEvent } from "../services/ServiceVehicleSystem.ts";
import {
  buildTravelerSegments,
  deriveTravelDemand,
  type BuildingTravelDemand,
  type TripPurpose,
} from "../traffic/TripGenerationSystem.ts";
import {
  MovementAwareIntersectionAdapter,
  type SignalTiming,
} from "../traffic/IntersectionSystem.ts";
import type { TransportationEdge } from "../traffic/TransportationGraph.ts";
import {
  carMover,
  type RoutePlanner,
  type RouteResult,
} from "../traffic/PathfindingSystem.ts";
import {
  ACTIVE_MODE_RULES,
  curbWait,
  segmentWeights,
  strollDislike,
  type MobilityPersonTrip,
  type MobilityTickContext,
  type TravelerSegment,
} from "../mobility/MobilityScheduler.ts";
import type { JourneyPlan } from "../transit/JourneyPlanner.ts";
import {
  TRANSIT_INVARIANT_INTERVAL_TICKS,
  TransitFleetSystem,
  validateTransitConsistency,
} from "../transit/TransitOperationsSystem.ts";
import {
  EntrepreneurshipSystem,
  FirmAccountsSystem,
  SupplierChoiceSystem,
  validateEconomyAccounts,
} from "../economy/EconomyScheduler.ts";
import {
  SkilledLaborMarket,
  validateCivicEmployment,
  type ResidencePool,
  UnemploymentDuration,
} from "../economy/LaborMarketSystem.ts";

/**
 * 5R.2 traveler utility: income sets car ownership and how much money weighs
 * against time. The band constants are the legacy averages the Phase 8
 * household-type table in TRAVEL_DEMAND_RULES reproduces; they live with that
 * table so the calibration and its fallback share one source.
 */
export const TRAVELER_RULES = Object.freeze({
  carOwnership: TRAVEL_DEMAND_RULES.legacyCarOwnershipByBand,
  moneyWeightTicksPerCurrency:
    TRAVEL_DEMAND_RULES.legacyMoneyWeightTicksPerCurrencyByBand,
  reducedMobilityShare: TRAVEL_DEMAND_RULES.legacyReducedMobilityShare,
  fuelCostPerCell: 0.05,
  defaultIncomeMix: Object.freeze({ lower: 0.35, middle: 0.45, upper: 0.2 }),
});

/**
 * Phase 8: per-building household-derived travel demand (multipliers against
 * the legacy weights, people-weighted car availability including the
 * reduced-mobility segment, reduced-mobility share), plus citywide totals.
 * Purely derived from the household registry; reads never mutate the city.
 */
export type TravelDemandSnapshot = Readonly<{
  buildings: readonly Readonly<{
    buildingId: string;
    people: number;
    commuteMultiplier: number;
    shoppingMultiplier: number;
    carAvailableShare: number;
    reducedMobilityShare: number;
  }>[];
  citywide: Readonly<{
    people: number;
    carAvailableShare: number;
    reducedMobilityShare: number;
  }>;
}>;
import {
  TRANSIT_DEPOT_DEFINITIONS,
  type TransitDepotType,
} from "../../data/transit.ts";

export type SimulationCoreOptions = Readonly<{
  width?: number;
  height?: number;
  seed?: number;
  startingFunds?: number;
  terrain?: TerrainGrid;
  world?: WorldFoundation;
  worldConfig?: Partial<WorldGenerationConfig>;
  scenarioWorld?: ScenarioWorldDefinition;
  terrainMode?: "legacy-flat" | "legacy-explicit";
}>;

type HydrationOverride = Readonly<{
  world?: WorldFoundation;
  terrainMode?: "legacy-flat" | "legacy-explicit";
}>;

const hydrationOverrides: HydrationOverride[] = [];
const LEGACY_CELL_AREA_M2 = LEGACY_CELL_SIZE_METERS * LEGACY_CELL_SIZE_METERS;
const CANONICAL_BUILDING_FOOTPRINT_TOLERANCE_M2 = 0.01;

export function withSimulationCoreHydrationOverride<T>(
  override: HydrationOverride,
  operation: () => T,
): T {
  hydrationOverrides.push(override);
  try {
    return operation();
  } finally {
    hydrationOverrides.pop();
  }
}

function activeHydrationOverride(): HydrationOverride | undefined {
  return hydrationOverrides[hydrationOverrides.length - 1];
}

function clampConstructionCostIndex(value: number): number {
  return Math.max(0.85, Math.min(1.5, value));
}

function installTerrainDevelopmentCosts(
  system: DevelopmentFeasibilitySystem,
  preparationMultiplierAt: (x: number, y: number) => number,
  suitabilityAt: (x: number, y: number) => LandSuitabilityResult,
): void {
  const evaluateLot = system.evaluateLot.bind(system);
  system.evaluateLot = (lot, definitions, context) => {
    const multiplier = preparationMultiplierAt(lot.x, lot.y);
    if (!Number.isFinite(multiplier) || multiplier <= 0)
      throw new Error(
        `invalid development terrain cost multiplier at ${lot.x},${lot.y}`,
      );
    return evaluateLot(
      lot,
      definitions,
      {
        ...context,
        constructionCostIndex: clampConstructionCostIndex(
          context.constructionCostIndex * multiplier,
        ),
      },
      suitabilityAt(lot.x, lot.y),
    );
  };
}

function legacyZoneForParcel(parcel: Parcel): ZoneType | undefined {
  const zone = parcel.zoningDistrictId;
  return zone === "residential" ||
    zone === "commercial" ||
    zone === "industrial"
    ? zone
    : undefined;
}

function footprintsMatchWithinTolerance(
  left: BuildingV2["footprint"],
  right: BuildingV2["footprint"],
): boolean {
  const leftArea = polygonArea(left);
  const rightArea = polygonArea(right);
  const overlapArea = polygonIntersection(left, right).reduce(
    (sum, ring) => sum + polygonArea(ring),
    0,
  );
  const symmetricDifferenceArea = leftArea + rightArea - 2 * overlapArea;
  return (
    Math.abs(symmetricDifferenceArea) <=
    CANONICAL_BUILDING_FOOTPRINT_TOLERANCE_M2
  );
}

const PARKING_DWELL_TICKS: Readonly<Record<TripPurpose, number>> =
  Object.freeze({
    commute: 480,
    shopping: 120,
  });
const PARKING_SWEEP_INTERVAL_TICKS = 100;
const EMPTY_PERSON_LIST: readonly PersonView[] = Object.freeze([]);

/** Personhood P1: the durable fields a lazy view rebuild needs; age group/status are re-derived per read. */
type PersonInternalRecord = Readonly<{
  seq: number;
  householdId: PersonView["householdId"];
  householdType: PersonView["householdType"];
  band: HousingIncomeBand;
  tenure: HousingTenure;
  homeBuildingId: string | null;
  birthTick: number;
}>;
const PARKING_INVENTORY_INTERVAL_TICKS = 20;
/** Cadence of the crash-responders-consistent kernel invariant. */
const CRASH_RESPONDERS_INVARIANT_INTERVAL_TICKS = 10;
/** Cadence of the economy-accounts-consistent kernel invariant: the lifecycle cadence, derived from ECONOMY_CADENCE.lifecycle so it cannot diverge from settlement (after which accounts and the production clearing of the same tick have refreshed). */
const ECONOMY_ACCOUNTS_INVARIANT_INTERVAL_TICKS = ECONOMY_CADENCE.lifecycle;
const CARDINAL_OFFSETS = Object.freeze([
  [0, -1],
  [1, 0],
  [0, 1],
  [-1, 0],
] as const);

export class SimulationCore extends LegacySimulationCore {
  readonly world: WorldFoundation;
  readonly cadastre: CadastralGraph;
  readonly parcelGeneration: ParcelGenerationSystem;
  readonly buildableEnvelopes: BuildableEnvelopeSystem;
  readonly zoningCompliance: ZoningComplianceSystem;
  readonly buildingMassing: BuildingMassingSystem;
  readonly buildingLifecycle: BuildingLifecycleSystem;
  readonly renovation: RenovationSystem;
  readonly highestBestUse: HighestBestUseSystem;
  readonly propertyMarket: PropertyMarketSystem;
  readonly siteAssembly: SiteAssemblySystem;
  readonly cadastralMutations: CadastralRuntimeMutationService;
  readonly transportation3R: Transportation3RRuntime;
  readonly civicInstitutions: CivicInstitutionSystem;
  /** 5R.3/5R.4: depots, owned vehicle units and timetabled transit runs. */
  readonly transitFleet: TransitFleetSystem;
  /** 6R.3: sector firm accounts and the economic ledger they post to. */
  readonly firmAccounts: FirmAccountsSystem;
  /** 6R.4: workers matched to jobs by skill, occupation and commuting range. */
  readonly skilledLabor: SkilledLaborMarket;
  readonly unemploymentDuration = new UnemploymentDuration();
  /** 7R.1: owners of every held parcel, and the ledger their property transfers post to. */
  readonly realEstate = new RealEstateRegistry();
  /** 7R.3/7R.4: landlords' posted rents, home listings and the transaction-based price index. */
  readonly propertyMarkets = new PropertyMarkets();
  /** 7R.5: household mortgages, underwritten on income, savings and debt service. */
  readonly mortgages = new MortgageBook();
  /** 7R.6/7R.7: development pro formas, construction lenders and contractor crews. */
  readonly developmentFinance = new DevelopmentFinanceBook();
  /** 7R.8: entitlements moving through concept, zoning, review and permit. */
  readonly planning = new PlanningPipeline();
  /** 7R.9: unit-level redevelopment safeguards, relocation assistance and buyouts. */
  readonly redevelopmentSafeguards = new RedevelopmentSafeguards();
  /** 8.1: the city's residents as weighted household cohorts. */
  readonly households = new HouseholdRegistry();
  /** 9.1: per-facility water storage and the conserved integer supply pass (live core only). */
  readonly waterSupply: WaterSupplySystem;
  /** 9.2: per-facility wastewater pending queues and the conserved integer collection/treatment pass (live core only). */
  readonly wastewater: WastewaterSystem;
  private unitStockCache: {
    tick: number;
    units: readonly BuildingUnits[];
  } | null = null;
  /** 6R.6: suppliers chosen by delivered cost over congested routes. */
  readonly supplierChoice: SupplierChoiceSystem;

  constructor(options: SimulationCoreOptions = {}) {
    const hydration = activeHydrationOverride();
    if (options.world && hydration?.world && options.world !== hydration.world)
      throw new Error("conflicting world hydration override");
    const injectedWorld = options.world ?? hydration?.world;
    const seed = options.seed ?? injectedWorld?.seed ?? 1;
    if (injectedWorld && injectedWorld.seed !== seed)
      throw new Error("world seed does not match simulation seed");

    let world: WorldFoundation;
    let generationRegistry: RandomStreamRegistry | null = null;
    const generatedHere =
      injectedWorld === undefined && options.terrain === undefined;
    if (injectedWorld) {
      if (options.terrain) {
        const compatibility = injectedWorld.legacyTerrain();
        if (
          compatibility.width !== options.terrain.width ||
          compatibility.height !== options.terrain.height
        ) {
          throw new Error(
            "hydrated world dimensions do not match compatibility terrain",
          );
        }
      }
      world = injectedWorld;
    } else if (options.terrain) {
      world = WorldFoundation.fromLegacyTerrain(
        options.terrain,
        seed,
        options.terrainMode ?? hydration?.terrainMode ?? "legacy-explicit",
      );
    } else {
      const config = resolveWorldGenerationConfig({
        ...options.worldConfig,
        ...(options.width !== undefined ? { width: options.width } : {}),
        ...(options.height !== undefined ? { height: options.height } : {}),
      });
      generationRegistry = new RandomStreamRegistry(seed);
      world = WorldFoundation.generate({
        seed,
        config,
        randomRegistry: generationRegistry,
        ...(options.scenarioWorld ? { scenario: options.scenarioWorld } : {}),
      });
    }

    const transportation3R = new Transportation3RRuntime();
    const movementIntersections = new MovementAwareIntersectionAdapter(
      transportation3R,
    );
    super({
      seed,
      terrain: world.legacyTerrain(),
      ...(options.startingFunds !== undefined
        ? { startingFunds: options.startingFunds }
        : {}),
      intersectionSystem: movementIntersections,
    });
    this.utilities.enableAlternatePowerFeeders();
    this.utilities.enablePowerMaintenance(() => this.clock.tick);
    this.transportation3R = transportation3R;
    movementIntersections.setNetworkRefresher(() => {
      this.transportation3R.refreshNetwork(
        this.roads,
        this.transportationGraph,
      );
    });
    movementIntersections.setQueuedOutgoingEdgeResolver((vehicleId) =>
      this.queuedOutgoingEdge(vehicleId),
    );
    this.transportation3R.refreshNetwork(this.roads, this.transportationGraph);
    this.waterSupply = new WaterSupplySystem(
      this.roads,
      this.utilities,
      world.mode === "generated-1r"
        ? { terrain: world.terrain, hydrology: world.hydrology }
        : undefined,
    );
    this.wastewater = new WastewaterSystem(this.roads, this.utilities);
    this.civicInstitutions = new CivicInstitutionSystem(this.services);
    this.services.setOperationsModel(this.civicInstitutions);
    this.serviceDispatch.setTriage(true);
    this.serviceDispatch.setLocalResponse(true);
    this.wasteCollection.setLogisticsPolicy({
      deliver: (facilityId, cargo) =>
        this.civicInstitutions.deliverWaste(facilityId, cargo),
      process: () => this.civicInstitutions.processWaste(),
      queued: () => this.civicInstitutions.queuedWaste(),
    });
    this.serviceVehicles.setOperationsPolicy({
      sceneServiceTicks: (vehicle, jobId) => {
        const facility = this.services.getFacility(vehicle.facilityId);
        const job = this.serviceDispatch.getJob(jobId);
        return facility && job
          ? this.civicInstitutions.sceneServiceTicks(
              facility,
              job.type,
              job.severity,
            )
          : 10;
      },
      recoveryTicks: (vehicle) => {
        const facility = this.services.getFacility(vehicle.facilityId);
        return facility ? this.civicInstitutions.recoveryTicks(facility) : 0;
      },
    });
    this.transitFleet = new TransitFleetSystem();
    this.mobility.operations.setFleetPolicy(this.transitFleet);
    this.firmAccounts = new FirmAccountsSystem();
    this.economyDomain.setAccountsPolicy(this.firmAccounts);
    this.skilledLabor = new SkilledLaborMarket({
      pools: () => this.residencePools(),
      firmCell: (firm) => {
        const building = this.buildings.getById(firm.buildingId);
        return building ? { x: building.x, y: building.y } : undefined;
      },
      sectorOf: (firm) => this.firmAccounts.sectorOf(firm),
      civicResidentStaff: () => this.civicInstitutions.residentStaffTotal(),
    });
    this.economyDomain.setLaborPolicy(this.skilledLabor);
    this.economyDomain.setProductionLaborObserver((tick, count) =>
      this.unemploymentDuration.observe(tick, count),
    );
    this.supplierChoice = new SupplierChoiceSystem(
      (firmId) => {
        const firm = this.economyDomain.firms.get(firmId);
        return firm ? this.firmAccounts.sectorOf(firm) : undefined;
      },
      () => this.clock.tick,
    );
    this.economyDomain.setSupplierPolicy(this.supplierChoice);
    this.economyDomain.setGatewayImportWorkPolicy((gateway) =>
      this.gatewayImportWorkAllowance(gateway),
    );
    this.economyDomain.setFreightLoadingPolicy((firmId, vehicleId, tick) => {
      const firm = this.economyDomain.firms.get(firmId);
      return firm && firm.status !== "closed"
        ? this.transportation3R.parking.tryLoadFreight(
            firm.buildingId,
            vehicleId,
            tick,
          )
        : "no-bay";
    });
    this.economyDomain.setEntrepreneurshipPolicy(
      new EntrepreneurshipSystem((firms, population, inputs) =>
        this.skilledLabor.idleBySkill(firms, population, inputs),
      ),
    );
    // 7R.6 release-time settlement: the developer market notifies synchronously when a
    // commitment is released or cancelled, so its finance project is repaid and removed
    // in the same tick — before the next registry posting pass and before any save can
    // be taken — instead of lingering with frozen balances until the next pass. Award
    // ids settle in sorted order, so several releases in one tick are deterministic.
    this.developerMarket.onCommitmentsRemoved((awardIds, cancellation) => {
      for (const awardId of [...new Set(awardIds)].sort((a, b) =>
        a.localeCompare(b),
      ))
        this.developmentFinance.settleProject(
          awardId,
          this.clock.tick,
          this.realEstate,
          cancellation?.incompleteConstruction,
        );
      this.planning.reconcile(
        new Set(
          this.developerMarket
            .listCommitments()
            .map((commitment) => commitment.awardId),
        ),
      );
    });
    this.world = world;
    this.serviceDispatch.setFireDistrictResolver((x, y) =>
      this.serviceDistrictIdAt(x, y),
    );
    this.transit.setApproachGradeReader((stop, road) => {
      const physical = this.world.terrain;
      return (
        Math.abs(
          physical.getPhysical(stop.x, stop.y).elevationMeters -
            physical.getPhysical(road.x, road.y).elevationMeters,
        ) / physical.metersPerCell
      );
    });
    this.parcelGeneration = new ParcelGenerationSystem();
    this.cadastre = new CadastralGraph();
    this.buildableEnvelopes = new BuildableEnvelopeSystem();
    this.zoningCompliance = new ZoningComplianceSystem();
    this.buildingMassing = new BuildingMassingSystem();
    this.buildingLifecycle = new BuildingLifecycleSystem();
    this.renovation = new RenovationSystem();
    this.highestBestUse = new HighestBestUseSystem();
    this.propertyMarket = new PropertyMarketSystem();
    this.siteAssembly = new SiteAssemblySystem();
    this.cadastralMutations = new CadastralRuntimeMutationService({
      cadastre: this.cadastre,
      buildings: this.buildings,
      zoning: this.zoning,
      propertyMarket: this.propertyMarket,
      lots: this.lots,
      legacyZoneResolver: legacyZoneForParcel,
    });
    this.rebuildCadastreFromLegacyState();

    const preparationMultiplierAt = (x: number, y: number): number =>
      this.world.preparationMultiplierAt(x, y);
    const suitabilityAt = (x: number, y: number): LandSuitabilityResult =>
      this.world.suitabilityAt(x, y);
    this.roads.setCostMultiplierProvider(preparationMultiplierAt);
    installTerrainDevelopmentCosts(
      this.developmentFeasibility,
      preparationMultiplierAt,
      suitabilityAt,
    );
    const redevelopmentFeasibility = (
      this as unknown as {
        redevelopmentFeasibility: DevelopmentFeasibilitySystem;
      }
    ).redevelopmentFeasibility;
    installTerrainDevelopmentCosts(
      redevelopmentFeasibility,
      preparationMultiplierAt,
      suitabilityAt,
    );

    if (generationRegistry)
      this.kernel.random.restore(generationRegistry.snapshot());
    this.kernel.snapshots.register("world", () =>
      this.world.diagnosticSnapshot(),
    );
    this.kernel.invariants.register({
      id: "world-foundation-dimensions",
      cadence: { every: 100 },
      check: () => {
        if (
          this.world.terrain.width !== this.terrain.width ||
          this.world.terrain.height !== this.terrain.height
        ) {
          throw new Error("world compatibility terrain dimensions diverged");
        }
      },
    });
    this.kernel.invariants.register({
      id: "transportation-3r-consistent",
      cadence: { every: TRANSPORTATION_3R_INVARIANT_INTERVAL_TICKS },
      check: ({ tick }) =>
        validateTransportation3R({
          tick,
          network: this.transportation3R.networkSnapshot(),
          privateCarLeftTurnBans:
            this.transportation3R.privateCarLeftTurnSnapshot(),
          intersections: this.transportation3R.intersections.snapshot(),
          dynamicRouting: this.transportation3R.dynamicRouting.snapshot(),
          parking: this.transportation3R.parking.snapshot(),
          incidents: this.transportation3R.incidents.snapshot(),
        }),
    });
    this.kernel.invariants.register({
      id: "civic-institutions-consistent",
      cadence: { every: CIVIC_SHIFT_TICKS },
      check: () => {
        const facilities = this.services.listFacilities();
        // Snapshot first: it syncs one institution record per placed facility.
        const institutions = this.civicInstitutions.snapshot();
        validateCivicInstitutions({
          facilities,
          institutions,
          views: facilities.map((facility) =>
            this.civicInstitutions.view(facility),
          ),
          vehicles: this.serviceVehicles.listVehicles(),
          jobs: this.serviceDispatch.listJobs(),
          schoolEnrollment: facilities
            .filter((facility) => facility.department === "education")
            .map((facility) => ({
              facilityId: facility.id,
              enrolled: this.education.enrolledAt(facility.id),
            })),
        });
      },
    });
    this.kernel.invariants.register({
      id: "transit-consistent",
      cadence: { every: TRANSIT_INVARIANT_INTERVAL_TICKS },
      check: () =>
        validateTransitConsistency({
          network: this.transit.snapshot(),
          fleet: this.transitFleet.snapshot(),
          operations: this.mobility.operations.snapshotState(),
          vehicles: this.mobility.vehicles.snapshotState(),
          passengers: this.mobility.passengers.snapshot(),
          fareBaselines: this.mobility.operations.fareBaselinesSnapshot(),
          passengerBaselines:
            this.mobility.operations.passengerBaselinesSnapshot(),
        }),
    });
    this.kernel.invariants.register({
      id: "economy-accounts-consistent",
      cadence: { every: ECONOMY_ACCOUNTS_INVARIANT_INTERVAL_TICKS },
      check: ({ tick }) =>
        validateEconomyAccounts({
          tick,
          firms: this.economyDomain.firms.list(),
          accounts: this.firmAccounts.snapshot(),
          labor: this.skilledLabor.latest(),
        }),
    });
    this.kernel.invariants.register({
      id: "civic-employment-consistent",
      cadence: { every: ECONOMY_CADENCE.production },
      check: ({ tick }) =>
        validateCivicEmployment({
          tick,
          residentStaff: this.civicInstitutions.residentStaffTotal(),
          employment: this.employmentSnapshot,
          firms: this.economyDomain.firms.list(),
          labor: this.skilledLabor.latest(),
        }),
    });
    this.kernel.invariants.register({
      id: "water-supply-consistent",
      cadence: { every: WATER_SUPPLY_RULES.passIntervalTicks },
      check: () => {
        // The snapshot is a pure derivation (one record per placed facility,
        // full for facilities no pass has synced yet); it never writes state.
        validateWaterSupply({
          facilities: this.utilities.listFacilities(),
          snapshot: this.waterSupply.snapshot(),
          lastPass: this.waterSupply.lastPass(),
        });
      },
    });
    this.kernel.invariants.register({
      id: "wastewater-consistent",
      cadence: { every: WASTEWATER_RULES.passIntervalTicks },
      check: () => {
        // Pure derivation as above: one record per placed facility, empty
        // for facilities no pass has synced yet; it never writes state.
        validateWastewater({
          facilities: this.utilities.listFacilities(),
          snapshot: this.wastewater.snapshot(),
          lastPass: this.wastewater.lastPass(),
        });
      },
    });
    this.kernel.invariants.register({
      id: "crash-responders-consistent",
      cadence: { every: CRASH_RESPONDERS_INVARIANT_INTERVAL_TICKS },
      check: ({ tick }) =>
        validateCrashResponses({
          tick,
          jobs: this.serviceDispatch.listJobs(),
          serviceIncidents: this.incidents.listIncidents(),
          transportationIncidents:
            this.transportation3R.incidents.snapshot().incidents,
          vehicles: this.serviceVehicles.listVehicles(),
        }),
    });
    if (generatedHere) {
      const payload: WorldGeneratedPayload = {
        seed: this.world.seed,
        preset: this.world.config.preset,
        width: this.world.config.width,
        height: this.world.config.height,
        scenarioId: this.world.scenarioId,
      };
      this.kernel.events.append(this.clock.tick, {
        type: "WorldGenerated",
        source: "world",
        payload,
      });
    }
  }

  seasonalWeather(tick = this.clock.tick): SeasonalWeather {
    return this.world.seasonalWeather(
      tick,
      transportationWeatherWetness(this.seed, tick),
    );
  }

  heatExposureAt(
    x: number,
    y: number,
    tick = this.clock.tick,
  ): LocalHeatExposure | null {
    if (!this.world.terrain.inBounds(x, y)) return null;
    return this.localHeatProbe(this.buildings.occupied(), tick)(x, y);
  }

  previewStormSurfaceImpact(request: StormSurfaceRequest): StormSurfaceImpact {
    const width = this.world.terrain.width;
    let occupied: Set<number> | undefined;
    return this.world.previewStormSurfaceImpact(request, (x, y) => {
      if (this.roads.has(x, y)) return true;
      occupied ??= new Set(
        this.buildings.occupied().map(({ x, y }) => y * width + x),
      );
      return occupied.has(y * width + x);
    });
  }

  greenCorridorAt(x: number, y: number): GreenCorridorAssessment | null {
    if (!this.world.terrain.inBounds(x, y)) return null;
    const width = this.world.terrain.width;
    const occupied = new Set<number>();
    for (const building of this.buildings.occupied()) {
      if (
        Math.abs(building.x - x) <= GREEN_CORRIDOR_RADIUS &&
        Math.abs(building.y - y) <= GREEN_CORRIDOR_RADIUS
      ) {
        occupied.add(building.y * width + building.x);
      }
    }
    return this.world.greenCorridorAt(x, y, (nx, ny) =>
      this.roads.has(nx, ny)
        ? "road"
        : occupied.has(ny * width + nx)
          ? "building"
          : undefined,
    );
  }

  protected override coolingTemperaturesForUtilityPass(
    occupied: readonly Building[],
  ): ((x: number, y: number) => number | undefined) | undefined {
    if (occupied.length === 0) return undefined;
    const probe = this.localHeatProbe(occupied, this.clock.tick);
    return (x, y) => probe(x, y)?.airTemperatureC;
  }

  private localHeatProbe(occupied: readonly Building[], tick: number) {
    const weather = this.seasonalWeather(tick);
    // One index per pass, not a building-store scan for each neighbor of each building.
    const width = this.world.terrain.width;
    const pavedLots = new Set(occupied.map(({ x, y }) => y * width + x));
    const isDeveloped = (x: number, y: number) =>
      pavedLots.has(y * width + x) || this.roads.has(x, y);
    return (x: number, y: number) =>
      this.world.heatExposureAt(x, y, weather, isDeveloped);
  }

  override buildRoad(cells: readonly CellCoord[], type: RoadType) {
    const result = super.buildRoad(cells, type);
    if (result.ok) {
      this.settleCrashResponsesAfterRoadChange();
      this.rebuildCadastreFromLegacyState();
      // Land edits run between ticks, so households follow any placement change
      // in the same call: a save taken now must never hold stale cohorts.
      this.reconcileHouseholds();
    }
    return result;
  }

  override paintZone(
    cells: readonly CellCoord[],
    zone: ZoneType,
  ): { painted: number } {
    const result = super.paintZone(cells, zone);
    if (result.painted > 0) {
      this.rebuildCadastreFromLegacyState();
      this.reconcileHouseholds();
    }
    return result;
  }

  override setDevelopmentPolicy(
    patch: DevelopmentPolicyPatch,
  ): DevelopmentPolicyState {
    const result = super.setDevelopmentPolicy(patch);
    // The policy sync may re-place residents under the new tenure options;
    // households follow in the same call (see buildRoad). Checkpoint restore
    // re-restores the household snapshot after this, so its mid-restore sync
    // here is overwritten with the captured cohorts.
    this.reconcileHouseholds();
    return result;
  }

  override restoreHousingState(
    state?: HousingRelocationState,
  ): HousingRelocationState {
    const result = super.restoreHousingState(state);
    this.reconcileHouseholds();
    return result;
  }

  override bulldozeAt(
    x: number,
    y: number,
  ): { ok: boolean; kind?: "road" | "building" | "zone"; reason?: string } {
    // The commitment behind this cell, under either building id, captured before the
    // building goes: the legacy bulldoze cancels by legacy building id, which misses a
    // commitment keyed by the canonical building id, so the live core cancels it by its
    // own building id below, settling its finance project in the same call.
    const commitment = this.commitmentAt(x, y);
    const incompleteConstruction =
      commitment !== undefined &&
      this.buildings.getAt(x, y)?.status === "construction";
    const result = super.bulldozeAt(x, y);
    // A removed road settles any crash response anchored on it in this same
    // call — refresh, cancel, recall, resolve — so a save taken between
    // ticks can never hold an active targeted pair whose crash or anchor
    // cell is gone. (The tick-start reconcile alone would leave that pair
    // live until the next tick, while serializeCore's network refresh
    // would already have ended the crash record underneath it.)
    if (result.ok && result.kind === "road")
      this.settleCrashResponsesAfterRoadChange(true);
    if (result.ok && (result.kind === "road" || result.kind === "zone"))
      this.rebuildCadastreFromLegacyState();
    if (result.ok && result.kind === "building" && commitment)
      this.developerMarket.cancelProject(commitment.buildingId, 0.5, {
        incompleteConstruction,
      });
    // Bulldozing a residential building displaced its residents from housing in
    // the same call; households must leave with them now, not on the next tick,
    // or a save taken between ticks holds cohorts for a building housing no
    // longer places anyone in. The live core wraps this call in its transaction
    // checkpoint, so a failure here rolls the whole bulldoze back.
    if (result.ok) this.reconcileHouseholds();
    if (result.ok) this.reconcileCanonicalBuildingProjection();
    return result;
  }

  override step(ticks = 1): void {
    super.step(ticks);
    this.reconcileCanonicalBuildingProjection();
  }

  protected override refreshTransportationGraph(): void {
    this.transportation3R.refreshNetwork(this.roads, this.transportationGraph);
  }

  protected override crossingControl() {
    let controls: Map<string, SignalTiming | "stop"> | undefined;
    return (node: string) => {
      if (!controls) {
        controls = new Map();
        for (const marker of this.transportation3R.transportMarkers().junctions)
          controls.set(`n:${marker.x},${marker.y}`, marker.timing ?? "stop");
      }
      return controls.get(node) ?? null;
    };
  }

  protected override prepareTransportationRouting(): void {
    // Edge metrics cached by the previous traffic step are mid-tick values that saves do
    // not persist. Recompute them from the current (persisted) vehicle state exactly as
    // hydration does, so routing costs match after save -> load -> continue.
    this.traffic.refreshMetrics(
      this.transportationGraph,
      this.mergeEdgeLoads(
        this.serviceVehicles.edgeLoads(),
        this.mobility.vehicles.edgeLoads(),
        this.economyDomain.freightVehicles.edgeLoads(),
      ),
    );
    this.advanceParking();
    const roadLoads = {
      seed: this.seed,
      tick: this.clock.tick,
      edgeMetrics: this.traffic.edgeMetrics,
    };
    this.transportation3R.advancePavement(roadLoads);
    const generatedCrashes = this.transportation3R.generateCrashes(roadLoads);
    // After generation, which advances and prunes crash records, so a job
    // whose crash was just pruned or whose roadway was demolished is
    // cancelled this tick rather than left travelling to a gone roadway.
    this.reconcileCrashResponses();
    for (const crash of generatedCrashes) this.dispatchCrashResponse(crash);
    this.transportation3R.updateCosts(
      this.transportationGraph,
      this.traffic.edgeMetrics,
      this.clock.tick,
    );
  }

  /**
   * 3R.6 parking lifecycle: arriving cars park for a purpose-specific dwell,
   * failed trips free their space at once, dwell expiries vacate spaces, and
   * the explicit inventory follows the built city.
   */
  private advanceParking(): void {
    const parking = this.transportation3R.parking;
    const tick = this.clock.tick;
    for (const outcome of this.traffic.recentOutcomes) {
      const vehicleId = `trip:${outcome.tripId}`;
      if (parking.isParked(vehicleId)) continue;
      if (outcome.success)
        parking.scheduleRelease(
          vehicleId,
          tick + PARKING_DWELL_TICKS[outcome.purpose],
        );
      else parking.release(vehicleId);
    }
    parking.releaseDue(tick);
    if (tick % PARKING_SWEEP_INTERVAL_TICKS === 0) {
      const enRoute = new Set(
        this.traffic.activeVehicles.map((vehicle) => `trip:${vehicle.tripId}`),
      );
      for (const vehicleId of parking.reservedVehicleIds()) {
        if (
          vehicleId.startsWith("trip:") &&
          !parking.isParked(vehicleId) &&
          !enRoute.has(vehicleId)
        )
          parking.release(vehicleId);
      }
    }
    if (tick % PARKING_INVENTORY_INTERVAL_TICKS === 0)
      parking.syncManaged(MANAGED_PARKING_PREFIX, this.parkingInventory());
  }

  private parkingInventory(): ParkingFacility[] {
    const facilities: ParkingFacility[] = [];
    for (const building of this.buildings.occupied()) {
      const definition = definitionForBuilding(building);
      const frontageCells: { x: number; y: number }[] = [];
      for (const [dx, dy] of CARDINAL_OFFSETS) {
        const road = this.roads.get(building.x + dx, building.y + dy);
        if (road && road.type !== "arterial")
          frontageCells.push({ x: building.x + dx, y: building.y + dy });
      }
      facilities.push(
        ...deriveParkingFacilities(
          {
            id: building.id,
            zone: building.zone as "residential" | "commercial" | "industrial",
            intensity: definition.intensity,
            residentCapacity: definition.residentCapacity,
            jobCapacity: definition.jobCapacity,
            curbFrontageCells: frontageCells.length,
            // Player curb overrides for the segment each frontage cell lies on.
            curbFrontageRegulations: frontageCells.map((cell) =>
              this.transportation3R.parking.curbRegulationOverride(
                `${cell.x},${cell.y}`,
              ),
            ),
            // Retail (shop) typologies meter their curb at every intensity.
            retail:
              typologyForLegacyDefinition(definition.id).primaryUse ===
              "retail",
          },
          this.transportation3R.parking.meterRateMultiplier,
        ),
      );
    }
    return facilities;
  }

  /** Road maintenance quote from the currently connected segment condition book. */
  pavementMaintenanceAt(x: number, y: number) {
    return this.transportation3R.pavementAt(x, y);
  }

  resurfaceRoadAt(
    x: number,
    y: number,
  ): { ok: boolean; cost: number; reason?: string } {
    const quote = this.pavementMaintenanceAt(x, y);
    if (!quote)
      return { ok: false, cost: 0, reason: "no connected road links" };
    if (quote.cost === 0)
      return { ok: false, cost: 0, reason: "no resurfacing needed" };
    if (!this.treasury.tryDebit(quote.cost, "road resurfacing"))
      return { ok: false, cost: quote.cost, reason: "insufficient funds" };
    this.transportation3R.resurfacePavementAt(x, y);
    return { ok: true, cost: quote.cost };
  }

  gatewayImportWorkAllowance(gateway: FreightGateway): number | null {
    const bottleneck = this.transportation3R.gatewayApproachWorkRatio(
      this.transportationGraph,
      gateway.nodeId,
      this.terrain.width,
      this.terrain.height,
      this.clock.tick,
    );
    return bottleneck === null
      ? null
      : Math.floor(gateway.importCapacity * bottleneck);
  }

  roadWorksAt(x: number, y: number) {
    this.transportation3R.refreshNetwork(this.roads, this.transportationGraph);
    return this.transportation3R.roadWorksAt(
      this.transportationGraph,
      x,
      y,
      this.clock.tick,
    );
  }

  previewRoadClosureAt(x: number, y: number, segmentId: string) {
    return this.transportation3R.previewRoadClosure(
      this.transportationGraph,
      x,
      y,
      segmentId,
      this.clock.tick,
    );
  }

  /** Apply or clear an incident-owned partial disruption; cash and geometry are unchanged. */
  setRoadWorksAt(
    x: number,
    y: number,
    segmentId: string,
    duration: number | null,
  ) {
    this.transportation3R.refreshNetwork(this.roads, this.transportationGraph);
    const result = this.transportation3R.setRoadWorks(
      this.transportationGraph,
      x,
      y,
      segmentId,
      this.clock.tick,
      duration,
    );
    if (result.ok)
      this.transportation3R.updateCosts(
        this.transportationGraph,
        this.traffic.edgeMetrics,
        this.clock.tick,
      );
    return result;
  }

  setAlternatePowerIsolationAt(x: number, y: number, isolated: boolean) {
    return this.utilities.setAlternatePowerIsolationAt(x, y, isolated);
  }

  privateCarLeftTurnsAt(x: number, y: number) {
    this.transportation3R.refreshNetwork(this.roads, this.transportationGraph);
    return this.transportation3R.privateCarLeftTurnsForNode(`n:${x},${y}`);
  }

  setPrivateCarLeftTurnAt(
    x: number,
    y: number,
    movementId: string,
    banned: boolean,
  ) {
    return this.transportation3R.setPrivateCarLeftTurn(
      this.roads,
      this.transportationGraph,
      `n:${x},${y}`,
      movementId,
      banned,
    );
  }

  /** Player control: stop or signal control at the road intersection on cell (x, y). */
  setIntersectionControl(
    x: number,
    y: number,
    controlType: "stop" | "signal",
  ): { ok: boolean; reason?: string } {
    this.transportation3R.refreshNetwork(this.roads, this.transportationGraph);
    return this.transportation3R.setJunctionControl(`n:${x},${y}`, controlType);
  }

  intersectionControlAt(x: number, y: number): "stop" | "signal" | null {
    this.transportation3R.refreshNetwork(this.roads, this.transportationGraph);
    return this.transportation3R.junctionControlAt(`n:${x},${y}`);
  }

  /**
   * Player control: set (or with `null`, clear) the signal timing of the
   * intersection on cell (x, y). The default timing is the 80-tick cycle
   * (30/10/30/10, offset 0); invalid timings are rejected with `{ ok: false }`.
   */
  setIntersectionSignalTiming(
    x: number,
    y: number,
    timing: SignalTiming | null,
  ): { ok: boolean; reason?: string } {
    this.transportation3R.refreshNetwork(this.roads, this.transportationGraph);
    return this.transportation3R.setJunctionSignalTiming(`n:${x},${y}`, timing);
  }

  signalTimingAt(x: number, y: number): SignalTiming | null {
    this.transportation3R.refreshNetwork(this.roads, this.transportationGraph);
    return this.transportation3R.junctionSignalTimingAt(`n:${x},${y}`);
  }

  /**
   * Player policy: citywide multiplier on priced parking (meters, lots, garages).
   * Takes effect immediately on the managed inventory; persisted in Save V10.
   */
  setParkingMeterRate(multiplier: number): void {
    const parking = this.transportation3R.parking;
    parking.setMeterRateMultiplier(multiplier);
    parking.syncManaged(MANAGED_PARKING_PREFIX, this.parkingInventory());
  }

  /**
   * Player control: set (or with `null`, clear) the curb parking regulation
   * of the street segment on cell (x, y). The override is owned by the
   * parking system and synced into the managed inventory immediately, so
   * destination prices and reservations reflect it through the existing
   * parking model; clearing restores each fronting building's derived
   * regulation. Unknown segments, arterials and unknown regulations are
   * rejected with `{ ok: false }` and change nothing.
   */
  setCurbRegulationAt(
    x: number,
    y: number,
    regulation: CurbRegulation | null,
  ): { ok: boolean; reason?: string } {
    this.transportation3R.refreshNetwork(this.roads, this.transportationGraph);
    const result = this.transportation3R.setCurbRegulationAt(
      `n:${x},${y}`,
      regulation,
    );
    if (result.ok)
      this.transportation3R.parking.syncManaged(
        MANAGED_PARKING_PREFIX,
        this.parkingInventory(),
      );
    return result;
  }

  /** The player curb override on cell (x, y), or null when none is set. */
  curbRegulationOverrideAt(x: number, y: number): CurbRegulation | null {
    this.transportation3R.refreshNetwork(this.roads, this.transportationGraph);
    return this.transportation3R.curbRegulationOverrideAt(`n:${x},${y}`);
  }

  /**
   * 3R.7: crashes become service incidents anchored to the nearest occupied
   * building, which only carries the incident record. The crash roadway
   * target (crash id, segment, anchor node and lanes) is recorded explicitly
   * on the incident and its job here, at creation; dispatch reads that field
   * and never re-derives which crash an incident belongs to. The carrier
   * building is chosen at any distance (audit F1): the responder travels to
   * the roadway anchor, not the building, so proximity must not drop the
   * crash. A crash is therefore never silently dropped — when no occupied
   * building exists anywhere or the segment has no anchor in the current
   * network, the unanswered response is recorded as a failed incident
   * outcome; and when no station, vehicle or route can take the job,
   * `ServiceDispatchSystem.assignWaiting` leaves it waiting, retried on the
   * 10-tick service-loop cadence (`evaluateServiceLoop`), bounded by the
   * crash record's life: at most `min(6, 1 + floor(segments / 40))` crashes
   * are active at once, and a waiting job is cancelled and its incident
   * resolved as failed when its crash record is pruned (its duration plus
   * the 300-tick crash history). Crash generation only ever requires police
   * or medical response (the severity profiles); a hypothetical fire crash
   * is recorded unanswered below, a `none` crash needs no response by
   * design, and `road-service` has no incident kind in the services model
   * (outcomes are fire/police/medical) to record against.
   */
  private dispatchCrashResponse(crash: TransportationIncident): void {
    if (crash.requiredResponse === "none") return;
    if (
      crash.requiredResponse !== "police" &&
      crash.requiredResponse !== "medical"
    ) {
      if (crash.requiredResponse === "fire")
        this.incidents.recordUnansweredCrashResponse("fire");
      return;
    }
    const anchor = this.transportation3R.segmentAnchorCell(crash.segmentId);
    const anchorNode = anchor
      ? this.transportationGraph.findNodeAt(anchor.x, anchor.y)
      : undefined;
    const nearest = anchor
      ? nearestOccupiedBuildingAt(this.buildings.occupied(), anchor.x, anchor.y)
      : undefined;
    if (!anchor || !anchorNode || !nearest) {
      this.incidents.recordUnansweredCrashResponse(crash.requiredResponse);
      return;
    }
    const severity = crashSeverityForIncident(crash);
    this.incidents.createIncident(
      crash.requiredResponse,
      nearest,
      severity ? crashServiceSeverity(severity) : 0.3,
      this.clock.tick,
      this.serviceDispatch,
      {
        crashId: crash.id,
        segmentId: crash.segmentId,
        anchorNodeId: anchorNode.id,
        laneIds: [...crash.laneIds],
      },
    );
  }

  /**
   * 3R.7: reconciles crash-response jobs against the roadway network after
   * the tick's crash generation (which prunes expired crash records). A job
   * whose crash record is gone, whose segment vanished in a rebuild (for
   * example a demolished road, whose incidents the rebuild has ended), or
   * whose recorded segment no longer matches the crash is cancelled cleanly
   * and its vehicle recalled home. Returning vehicles are left alone: they
   * already serviced the scene and are driving home. A crash that merely
   * expired on schedule keeps its responder, as before. Returns the
   * cancelled job ids in (sorted) job order; the tick-start caller leaves
   * linked-incident resolution to advance() later that tick, while the
   * synchronous road-change caller resolves them immediately.
   */
  private reconcileCrashResponses(): readonly string[] {
    const tick = this.clock.tick;
    const crashesById = new Map(
      this.transportation3R.incidents
        .snapshot()
        .incidents.map((incident) => [incident.id, incident] as const),
    );
    const segmentIds = new Set(
      this.transportation3R
        .networkSnapshot()
        .segments.map((segment) => segment.id),
    );
    const cancelledJobIds: string[] = [];
    for (const job of this.serviceDispatch.listActiveJobs()) {
      const target = job.roadwayTarget;
      if (!target) continue;
      if (
        job.status === "returning" ||
        job.status === "completed" ||
        job.status === "failed"
      )
        continue;
      const crash = crashesById.get(target.crashId);
      const roadwayGone =
        !crash ||
        crash.segmentId !== target.segmentId ||
        !segmentIds.has(target.segmentId);
      if (!roadwayGone) continue;
      if (job.assignedVehicleId) {
        this.serviceVehicles.recallToHome(
          job.assignedVehicleId,
          this.transportationGraph,
          this.pathfinding,
          (edge) => this.roadTravelTime(edge),
          tick,
          this.intersections,
        );
      }
      if (this.serviceDispatch.cancelJob(job.id, tick))
        cancelledJobIds.push(job.id);
    }
    return cancelledJobIds;
  }

  /**
   * Synchronous settle after the roads change (a built or demolished road):
   * refresh the rebuilt network first — which ends crashes on vanished
   * segments — then run the same reconcile as the tick start and resolve
   * each cancelled job's linked service incident as failed, in sorted job
   * order, in this same call. No intervening tick (and no save) can observe
   * an active targeted pair whose crash or anchor is gone. Finally every
   * service vehicle whose routes name a demolished edge is repaired in
   * sorted vehicle order (rerouted, or cleared to a valid leg) — this
   * covers returning responders the reconcile deliberately leaves alone,
   * and garbage/fire vehicles alike, so no service-vehicle save can name
   * a demolished edge either. Legacy traffic vehicles, surface transit
   * runs and freight vehicles are settled the same way
   * (`TrafficSystem.repairRoutesAfterRoadChange`,
   * `TransitOperationsSystem.repairRoutesAfterRoadChange` and
   * `EconomyScheduler.repairRoutesAfterRoadChange`, each in sorted vehicle
   * order): a car whose remaining route names a demolished edge looks for
   * another way, and one without another way, a transit run or a truck fails
   * with the outcome/event the next tick's step would produce (traffic and
   * transit outcomes are recorded at that tick; freight emits the
   * needs-replan/failed its economy step emits on reaching the edge), and
   * one naming only traversed edges keeps its trip or shipment with the
   * prefix pruned — so no vehicle save can name a demolished edge. The
   * traffic and transit repairs pass `clock.tick + 1` because the road
   * change happens between ticks, and `+1` is the tick the next step would
   * have run at. An
   * outbound vehicle whose destination is now unreachable
   * has its leg failed by the repair (vehicle reset home); its job is
   * then dispositioned here in sorted job order — a targeted crash job is
   * cancelled and its incident resolved as failed, any other job takes
   * the normal failed-event path back to waiting for redispatch. A road removal also settles
   * dynamic routing costs (`settleDynamicRouting`): built roads only grow
   * the topology, where source and restored cores rebuild identically on
   * the next tick, but a removal leaves stale carriageway keys that
   * hydration prunes without an epoch rebuild.
   */
  private settleCrashResponsesAfterRoadChange(
    settleDynamicRouting = false,
  ): void {
    this.transportation3R.refreshNetwork(this.roads, this.transportationGraph);
    this.mobility.pruneCrossings(this.transportationGraph);
    const cancelledJobIds = this.reconcileCrashResponses();
    for (const jobId of [...cancelledJobIds].sort((a, b) => a.localeCompare(b)))
      this.incidents.resolveFailedJobIncident(jobId, this.clock.tick);
    const failedOutboundJobIds =
      this.serviceVehicles.repairRoutesAfterRoadChange(
        this.transportationGraph,
        this.pathfinding,
        (edge) => this.roadTravelTime(edge),
        this.clock.tick,
        this.intersections,
      );
    for (const jobId of [...failedOutboundJobIds].sort((a, b) =>
      a.localeCompare(b),
    )) {
      const job = this.serviceDispatch.getJob(jobId);
      if (!job) continue;
      if (job.roadwayTarget) {
        // The responder can never reach the crash roadway: cancel the
        // targeted job and resolve its incident as failed, exactly like
        // a reconcile cancellation — never a teleport arrival that
        // shortens the crash or admits a patient.
        if (this.serviceDispatch.cancelJob(jobId, this.clock.tick))
          this.incidents.resolveFailedJobIncident(jobId, this.clock.tick);
      } else {
        // Untargeted jobs keep the normal failed-route path: the failed
        // vehicle event returns the job to waiting for redispatch.
        this.serviceDispatch.applyVehicleEvents(
          [{ type: "failed", vehicleId: job.assignedVehicleId ?? "", jobId }],
          this.clock.tick,
        );
      }
    }
    // Legacy traffic vehicles naming a demolished edge fail (or prune a
    // traversed prefix) in this same call, with the outcome the next tick's
    // traffic step would record — the road change happens between ticks, so
    // the repair runs at the next tick's number.
    this.traffic.repairRoutesAfterRoadChange(
      this.transportationGraph,
      this.intersections,
      this.clock.tick + 1,
      () => this.createRoutePlanner(this.clock.tick + 1),
    );
    // Surface transit runs naming a demolished road edge fail (or prune a
    // traversed prefix) in this same call, through the operations settle
    // that counts the failed run and releases its fleet unit — again at the
    // next tick's number, matching the step that would have failed it.
    this.mobility.operations.repairRoutesAfterRoadChange(
      this.transit,
      this.mobility.vehicles,
      this.mobility.passengers,
      this.transportationGraph,
      this.clock.tick + 1,
    );
    // Freight vehicles naming a demolished edge emit the needs-replan /
    // failed event their next economy step would produce on reaching it,
    // applied by the economy domain in this same call. This also settles
    // removed freight gates before a player can save the changed topology.
    this.economyDomain.repairRoutesAfterRoadChange(
      this.transportationGraph,
      this.terrain.width,
      this.terrain.height,
    );
    // On a removal, settle dynamic routing costs for the rebuilt topology
    // now, instead of leaving stale carriageway keys for the next tick's
    // updateCosts: hydration prunes those keys from a save and preserves
    // the epoch, so a restored core would skip the epoch rebuild the
    // source performs on its next tick and save -> load -> continue would
    // diverge by one epoch. Settling here makes the saved routing state
    // current for the new topology on both sides of the load.
    if (settleDynamicRouting)
      this.transportation3R.updateCosts(
        this.transportationGraph,
        this.traffic.edgeMetrics,
        this.clock.tick,
      );
  }

  /** One settlement of funded base utility and civic operating costs. */
  transitDepotOperatingReserve(): {
    cash: number;
    utilityCost: number;
    civicCost: number;
    required: number;
    headroom: number;
  } {
    const cash = this.treasury.balance;
    const utilityCost = this.utilities.operatingCost();
    const civicCost = this.services.totalOperatingCost();
    const required = utilityCost + civicCost;
    return {
      cash,
      utilityCost,
      civicCost,
      required,
      headroom: Math.max(0, cash - required),
    };
  }

  /**
   * 5R.4: a bus depot or rail yard stores the city's own vehicle units and
   * maintains them, replacing contract-operator units (and their cost premium).
   */
  placeTransitDepot(
    type: TransitDepotType,
    x: number,
    y: number,
  ): { ok: boolean; cost: number; reason?: string; id?: string } {
    const definition = TRANSIT_DEPOT_DEFINITIONS[type];
    if (!definition)
      return { ok: false, cost: 0, reason: "unknown depot type" };
    const cost = definition.constructionCost;
    if (!this.transitFleet.hasDepotIdSpace())
      return { ok: false, cost, reason: "transit depot ID space exhausted" };
    if (!this.terrain.isBuildable(x, y))
      return { ok: false, cost, reason: "unbuildable terrain" };
    if (this.roads.has(x, y))
      return { ok: false, cost, reason: "road occupies cell" };
    if (this.zoning.get(x, y))
      return { ok: false, cost, reason: "clear the zone first" };
    if (
      this.buildings.getAt(x, y) ||
      this.services.getAt(x, y) ||
      this.transit.getStopAt(x, y) ||
      this.transitFleet.getDepotAt(x, y) ||
      this.utilities
        .listFacilities()
        .some((facility) => facility.x === x && facility.y === y)
    )
      return { ok: false, cost, reason: "cell occupied" };
    const access = [
      [0, -1],
      [1, 0],
      [0, 1],
      [-1, 0],
    ].some(([dx, dy]) => this.roads.has(x + (dx ?? 0), y + (dy ?? 0)));
    if (!access) return { ok: false, cost, reason: "road access required" };
    const reserve = this.transitDepotOperatingReserve();
    if (reserve.cash < cost)
      return { ok: false, cost, reason: "insufficient funds" };
    if (reserve.cash < cost + reserve.required)
      return { ok: false, cost, reason: "would breach operating reserve" };
    if (!this.treasury.tryDebit(cost, `Build ${definition.label}`))
      return { ok: false, cost, reason: "insufficient funds" };
    const id = this.transitFleet.addDepot(type, x, y);
    return { ok: true, cost, id };
  }

  protected override extraOccupantAt(x: number, y: number): boolean {
    // Called from placement checks only; the fleet exists once construction ends.
    return this.transitFleet?.getDepotAt(x, y) !== undefined;
  }

  protected override extraOccupantCells(): readonly CellCoord[] {
    return (this.transitFleet?.listDepots() ?? []).map((depot) => ({
      x: depot.x,
      y: depot.y,
    }));
  }

  /** 4R.1: one operations shift per CIVIC_SHIFT_TICKS (staffing, condition, maintenance). */
  protected override advanceCivicInstitutions(): void {
    this.civicInstitutions.advance(this.clock.tick, {
      unemployedResidents: this.employmentSnapshot.unemployed,
      residents: this.population.population,
    });
    this.civicInstitutions.advanceIntake(this.clock.tick);
  }

  /** Keep live service state aligned with save cleanup when a target is removed. */
  protected override afterBuildingRemoved(buildingId: string): void {
    const orphanedJobIds =
      this.serviceDispatch.removeJobsForBuilding(buildingId);
    const orphanedJobSet = new Set(orphanedJobIds);
    this.serviceVehicles.removeJobs(orphanedJobIds, this.intersections);
    this.incidents.removeForBuilding(buildingId, orphanedJobSet);
    this.wasteCollection.removeBuilding(buildingId, orphanedJobIds);
  }

  /**
   * An ambulance back at its clinic or hospital hands its patient to intake.
   * applyVehicleEvents has already run for these events when this hook is
   * called, so a genuine arrival reads servicing and a genuine homecoming
   * reads completed. A cancelled (failed) job keeps its failed status
   * through both: its recalled vehicle still reports home arrival, and an
   * arrived event from a failed job must neither shorten a crash nor admit
   * a patient for a call that never serviced the scene.
   */
  protected override afterServiceVehicleEvents(
    events: readonly ServiceVehicleEvent[],
  ): void {
    for (const event of events) {
      const job = this.serviceDispatch.getJob(event.jobId);
      if (!job) continue;
      if (
        event.type === "arrived" &&
        job.status === "servicing" &&
        job.roadwayTarget
      ) {
        // 3R.7: the responder is on the crash roadway. Clearing the scene
        // takes the same scene-service time the vehicle system just started,
        // so the crash disruption ends at arrival plus that time (never
        // later than its unstopped duration).
        const vehicle = this.serviceVehicles.getVehicle(event.vehicleId);
        const facility = vehicle
          ? this.services.getFacility(vehicle.facilityId)
          : undefined;
        const sceneTicks = facility
          ? Math.max(
              1,
              Math.round(
                this.civicInstitutions.sceneServiceTicks(
                  facility,
                  job.type,
                  job.severity,
                ),
              ),
            )
          : 10;
        this.transportation3R.incidents.shortenIncident(
          job.roadwayTarget.crashId,
          this.clock.tick + sceneTicks,
        );
      }
      if (event.type !== "completed") continue;
      if (job.status !== "completed") continue;
      if (job.type !== "medical_response") continue;
      const vehicle = this.serviceVehicles.getVehicle(event.vehicleId);
      if (vehicle)
        this.civicInstitutions.admitAmbulancePatient(
          vehicle.facilityId,
          this.clock.tick,
          job.severity,
        );
    }
  }

  /**
   * CIV-03: the live core derives fire-risk assessments from the same inputs
   * as the fire load (prior-pass fire access included) for risk-adjusted
   * incident generation; the V7 oracle keeps the historical chance.
   */
  protected override fireRiskAssessmentsForGeneration(
    occupied: readonly Building[],
    unresolvedByBuilding: Readonly<Record<string, UnresolvedServiceInputs>>,
  ): ReadonlyMap<string, FireRiskAssessment> {
    return assessFireRisks(occupied, {
      tick: this.clock.tick,
      population: this.population.population,
      unresolvedByBuilding,
      accessByBuilding: this.serviceAccessByBuilding,
    });
  }

  protected override healthcareOutcomeScore(): number {
    return (
      super.healthcareOutcomeScore() *
      this.civicInstitutions.healthcareOutcomeFactor()
    );
  }

  private elementaryPupilCache: {
    revision: number;
    pupils: ReadonlyMap<string, number>;
  } | null = null;
  protected override elementaryPupilsByHome(): ReadonlyMap<string, number> {
    const revision = this.households.revision();
    if (this.elementaryPupilCache?.revision !== revision) {
      this.elementaryPupilCache = {
        revision,
        pupils: this.households.elementaryPupilsByHome(),
      };
    }
    return this.elementaryPupilCache.pupils;
  }

  protected override schoolQualityModel(): (
    schoolId: string,
    enrolled: number,
  ) => number {
    return (schoolId, enrolled) => {
      const school = this.services.getFacility(schoolId);
      return school
        ? this.civicInstitutions.schoolQuality(school, enrolled)
        : 1;
    };
  }

  /** The graph is a pure projection of roads, so the persisted road revision identifies it. */
  protected override economyGraphRevision(): number {
    return this.transportationGraph.sourceRoadRevision;
  }

  protected override roadTravelTime(edge: TransportationEdge): number {
    return this.transportation3R.incidentAdjustedEdgeCost(
      edge,
      this.traffic.getEdgeTravelTime(edge),
    );
  }

  protected override transportationCostEpoch(): number {
    return this.transportation3R.dynamicRouting.costEpoch;
  }

  protected override cycleRoutePlanner(): MobilityTickContext["routeCycle"] {
    const graph = this.transportationGraph;
    return (start, end) =>
      this.transportation3R.routeSharedStreetBicycle(graph, start, end);
  }

  protected override routeCarTrip(
    trip: MobilityPersonTrip,
    startNodeId: string,
    endNodeId: string,
  ): RouteResult | null {
    if (!this.carDestinationAvailable(trip.destinationBuildingId)) return null;
    const segments = this.travelerSegments(trip);
    const weights = segmentWeights(trip.travelerWeight, segments);
    const drivers = weights.reduce(
      (sum, weight, index) =>
        segments[index]?.carAvailable ? sum + weight : sum,
      0,
    );
    const planner = this.currentTravelPlanner();
    const start = { node: startNodeId };
    const ways = planner.bestWay(start, endNodeId, carMover(drivers));
    if (!ways) return null;
    const route = planner.routeOf(startNodeId, ways);
    const totalCost = this.transportation3R.legacyRouteCost(
      this.transportationGraph,
      route.edgeIds,
    );
    return Object.freeze({ ...route, totalCost });
  }

  /** Knows of all cars on their way, and of those that start in the same round. */
  private travelPlanner: RoutePlanner | null = null;

  private createRoutePlanner(tick: number): RoutePlanner {
    return this.transportation3R.createRoutePlanner(
      this.transportationGraph,
      this.mergeEdgeLoads(
        this.serviceVehicles.edgeLoads(),
        this.mobility.vehicles.edgeLoads(),
        this.economyDomain.freightVehicles.edgeLoads(),
      ),
      tick,
    );
  }

  private currentTravelPlanner(): RoutePlanner {
    if (this.travelPlanner) return this.travelPlanner;
    const planner = this.createRoutePlanner(this.clock.tick);
    this.traffic.forecast(planner);
    return (this.travelPlanner = planner);
  }

  protected override afterCarTripSubmitted(
    route: RouteResult,
    travelerWeight: number,
  ): void {
    const planner = this.currentTravelPlanner();
    const ways = planner.waysOf(route.edgeIds);
    const start = route.nodeIds[0];
    if (!ways || start === undefined) return;
    const mover = carMover(travelerWeight);
    planner.add(planner.follow({ node: start }, ways, mover), travelerWeight);
  }

  /** Everyone who drives and loses time looks for a better way, between two rounds of trips. */
  protected override divertVehicles(): void {
    this.travelPlanner = null;
    const { tick } = this.clock;
    if (tick % 20 !== 10) return;
    const planner = this.createRoutePlanner(tick);
    this.traffic.divertVehicles(planner);
    this.economyDomain.freightVehicles.divertVehicles(planner);
    this.serviceVehicles.divertVehicles(planner);
  }

  protected override strollPlanner(): NonNullable<
    MobilityTickContext["routeStroll"]
  > {
    // Called at the start of each tick of travel, before anyone has left.
    this.travelPlanner = null;
    const crossingControl = this.crossingControl();
    const { terrain } = this.world;
    const elevation = (nodeId: string): number => {
      const node = this.transportationGraph.getNode(nodeId);
      return node ? terrain.getPhysical(node.x, node.y).elevationMeters : 0;
    };
    return (mode, trip, start, end) => {
      const planner = this.currentTravelPlanner();
      const { streets } = planner.network;
      const isCycling = mode === "cycle";
      const ticks = isCycling
        ? ACTIVE_MODE_RULES.cycleTicksPerCell
        : ACTIVE_MODE_RULES.walkTicksPerCell;
      const isCalm = (nodeId: string): boolean =>
        this.transportationGraph.getNode(nodeId)?.roadType !== "arterial";
      const isOpen = (street: number): boolean => {
        const { edge } = streets[street]!;
        if (isCycling && !(isCalm(edge.from) && isCalm(edge.to))) return false;
        return planner.isOpen(street, isCycling);
      };
      const dislike = (street: number, at: number): number => {
        const { edge } = streets[street]!;
        const rise = elevation(edge.to) - elevation(edge.from);
        return strollDislike(
          rise / terrain.metersPerCell,
          edge.roadType === "arterial",
          planner.bustle(street, at),
          isCycling,
        );
      };
      const found = planner.search(
        { node: start },
        end,
        0,
        (turn, street, at) => {
          if (!isOpen(street)) return null;
          // People start in the middle of a cell.
          if (!turn) return { at: ticks / 2, dislike: dislike(street, 0) };
          if (isCycling && !turn.forBicycles) return null;
          const { edge, isHorizontal } = streets[turn.from]!;
          const wait = curbWait(
            crossingControl(edge.to),
            isHorizontal,
            trip.departureTick + at,
          );
          return { at: at + wait + ticks, dislike: dislike(street, at) };
        },
      );
      return found && planner.routeOf(start, found.ways).nodeIds;
    };
  }

  /**
   * 5R.2 + Phase 8: a trip's travelers split by the household cohorts housed
   * at its origin — income band, household type, car access within the band
   * and reduced mobility by age. With no households at the origin, or at a
   * legacy-mix home, buildTravelerSegments returns the exact 5R.2 split:
   * lower incomes weigh money more and own fewer cars.
   */
  protected override travelerSegments(
    trip: MobilityPersonTrip,
  ): readonly TravelerSegment[] {
    const demand = this.cachedTravelDemand().map.get(trip.originBuildingId);
    return buildTravelerSegments(
      demand,
      this.originIncomeMix(trip.originBuildingId),
    );
  }

  /** Phase 8: household-derived per-home demand for trip generation; none before anyone is housed. */
  protected override tripTravelDemand():
    ReadonlyMap<string, BuildingTravelDemand> | undefined {
    const { map } = this.cachedTravelDemand();
    return map.size > 0 ? map : undefined;
  }

  private incomeMixCache: {
    tick: number;
    byBuilding: Map<string, Record<"lower" | "middle" | "upper", number>>;
    city: Record<"lower" | "middle" | "upper", number>;
  } | null = null;

  /**
   * Phase 8: cached household-derived travel demand, recomputed only when the
   * registry actually changes. The key is the registry's cohort revision
   * (bumped by every reconcile that changes cohorts, every life-cycle month,
   * and every restore — see HouseholdRegistry.revision) paired with the
   * housing placements array identity (replaced, never edited, whenever
   * placements change). Neither alone covers every path: placements can be
   * replaced before the registry reconciles them, and households can be
   * restored or reconciled alone with placements untouched. Household money
   * settling moves neither key and does not invalidate. The cache is derived
   * state only: it is never checkpointed or saved (the revision is not
   * persisted either), and a restored core recomputes it from the restored
   * cohorts on first use — the restore itself bumps the revision, so no
   * stale entry can survive a load or a checkpoint rollback.
   */
  private travelDemandCache: {
    allocations: readonly unknown[];
    revision: number;
    map: ReadonlyMap<string, BuildingTravelDemand>;
    snapshot: TravelDemandSnapshot;
  } | null = null;

  private cachedTravelDemand(): {
    map: ReadonlyMap<string, BuildingTravelDemand>;
    snapshot: TravelDemandSnapshot;
  } {
    const allocations = this.housingRelocation.allocationsView();
    const revision = this.households.revision();
    const cache = this.travelDemandCache;
    if (
      cache &&
      cache.allocations === allocations &&
      cache.revision === revision
    )
      return cache;
    const map = deriveTravelDemand(this.households.snapshot().cohorts);
    const buildings: {
      buildingId: string;
      people: number;
      commuteMultiplier: number;
      shoppingMultiplier: number;
      carAvailableShare: number;
      reducedMobilityShare: number;
    }[] = [];
    let cityPeople = 0;
    let cityCar = 0;
    let cityReduced = 0;
    for (const [buildingId, demand] of map) {
      const reducedMobilityShare =
        demand.cohorts.reduce(
          (sum, cohort) => sum + cohort.people * cohort.reducedMobilityShare,
          0,
        ) / demand.people;
      const carAvailableShare =
        demand.cohorts.reduce(
          (sum, cohort) =>
            sum +
            cohort.people *
              ((1 - cohort.reducedMobilityShare) * cohort.carOwnership +
                cohort.reducedMobilityShare),
          0,
        ) / demand.people;
      buildings.push({
        buildingId,
        people: demand.people,
        commuteMultiplier: demand.commuteMultiplier,
        shoppingMultiplier: demand.shoppingMultiplier,
        carAvailableShare,
        reducedMobilityShare,
      });
      cityPeople += demand.people;
      cityCar += demand.people * carAvailableShare;
      cityReduced += demand.people * reducedMobilityShare;
    }
    const snapshot: TravelDemandSnapshot = Object.freeze({
      buildings: Object.freeze(buildings),
      citywide: Object.freeze({
        people: cityPeople,
        carAvailableShare: cityPeople > 0 ? cityCar / cityPeople : 0,
        reducedMobilityShare: cityPeople > 0 ? cityReduced / cityPeople : 0,
      }),
    });
    this.travelDemandCache = { allocations, revision, map, snapshot };
    return this.travelDemandCache;
  }

  /**
   * 7R.2: weighted housing units of every residential building, each unit in exactly one
   * occupancy state. Derived from housing allocations and tenure economics, cached per tick.
   */
  residentialUnitStock(): readonly BuildingUnits[] {
    if (this.unitStockCache?.tick === this.clock.tick)
      return this.unitStockCache.units;
    const tenure = this.housingTenureSnapshot.byBuilding;
    const relocation = this.housingRelocationSnapshot.byBuilding;
    const units: BuildingUnits[] = [];
    for (const building of this.buildings
      .list()
      .filter((item) => item.zone === "residential")
      .sort((a, b) => a.id.localeCompare(b.id))) {
      const definition = definitionForBuilding(building);
      const canonical = this.buildings.getV2At(building.x, building.y);
      const economics = tenure[building.id];
      const housed = relocation[building.id];
      const canonicalAvailable =
        !canonical ||
        canonical.status === "occupied" ||
        canonical.status === "vacant";
      units.push(
        residentialUnits({
          buildingId: building.id,
          intensity: definition.intensity,
          capacity: definition.residentCapacity,
          ownerResidents: housed?.ownerResidents ?? 0,
          renterResidents: housed?.renterResidents ?? 0,
          rentalShare:
            economics && economics.totalCapacity > 0
              ? economics.rentalCapacity / economics.totalCapacity
              : 1,
          available: building.status === "occupied" && canonicalAvailable,
          marketable: economics !== undefined,
          condition: canonical?.lifecycle.condition ?? 100,
        }),
      );
    }
    this.unitStockCache = {
      tick: this.clock.tick,
      units: Object.freeze(units),
    };
    return this.unitStockCache.units;
  }

  /**
   * 7R.1 owner kind at first registration. Developers are developers; an original parcel
   * owner (owner:<parcel>) is a household when its building is mostly owner-occupied, a
   * landlord (or an institutional investor, for large buildings) when mostly rented, and
   * a firm for commercial and industrial buildings. Every other holder carries its kind
   * in its id prefix (firm:, investor: and institutional: buyers are firms and
   * institutional investors respectively), and city/municipal* ids are government. No
   * production minter issues any other prefix, so an unknown id throws here instead of
   * being silently misclassified.
   */
  classifyOwner(ownerId: string): OwnerKind {
    if (this.developerMarket.getDeveloperState(ownerId)) return "developer";
    if (
      ownerId === "city" ||
      ownerId.startsWith("city:") ||
      ownerId.startsWith("municipal") ||
      ownerId.startsWith("government:")
    )
      return "government";
    if (ownerId.startsWith("firm:")) return "firm";
    if (ownerId.startsWith("landlord:")) return "landlord";
    if (ownerId.startsWith("investor:") || ownerId.startsWith("institutional:"))
      return "institutional";
    if (ownerId.startsWith("developer:")) return "developer";
    if (ownerId.startsWith("household:")) return "household";
    if (!ownerId.startsWith("owner:"))
      throw new Error(`unrecognized property owner id: ${ownerId}`);
    const parcelId = ownerId.slice("owner:".length);
    const canonical = this.buildings
      .listV2()
      .find((item) => item.parcelIds.includes(parcelId));
    const building = canonical
      ? this.buildings
          .list()
          .find(
            (item) =>
              this.buildings.getV2At(item.x, item.y)?.id === canonical.id,
          )
      : undefined;
    if (!building) return "household";
    if (building.zone === "commercial" || building.zone === "industrial")
      return "firm";
    const stock = this.residentialUnitStock().find(
      (item) => item.buildingId === building.id,
    );
    if (!stock) return "household";
    const owned = stock.states.owner_occupied + stock.states.listed_for_sale;
    const rented = stock.states.rented + stock.states.listed_for_rent;
    if (owned >= rented) return "household";
    return stock.units >= REAL_ESTATE_RULES.institutionalUnits
      ? "institutional"
      : "landlord";
  }

  private occupiedMortgagePropertyAt(
    x: number,
    y: number,
  ): { buildingId: string; appraisal: number; marketRate: number } | undefined {
    const building = this.buildings.getAt(x, y);
    if (
      !building ||
      building.zone !== "residential" ||
      building.status !== "occupied"
    )
      return;
    const housed = this.housingRelocationSnapshot.byBuilding[building.id];
    const terms = this.housingTenureSnapshot.byBuilding[building.id];
    if (!terms || !housed || housed.ownerResidents <= 0) return;
    const canonical = this.buildings.getV2At(building.x, building.y);
    if (
      canonical &&
      canonical.status !== "occupied" &&
      canonical.status !== "vacant"
    )
      return;
    return {
      buildingId: building.id,
      appraisal: terms.impliedPurchasePrice,
      marketRate: this.housingTenureSnapshot.marketInterestRate,
    };
  }

  /** Read live residential loans for the selected property, never municipal borrowing. */
  mortgageRefinancePageAt(
    x: number,
    y: number,
    page: number,
    expanded: boolean,
  ): MortgageRefinanceQuotePage {
    const property = this.occupiedMortgagePropertyAt(x, y);
    return property
      ? this.mortgages.refinanceQuotePage(
          property.buildingId,
          property.appraisal,
          property.marketRate,
          page,
          expanded,
        )
      : { total: 0, pageCount: 1, page: 0, quotes: [] };
  }

  /** Reject a stale or cross-property offer before it could alter lending state. */
  refinanceMortgageAt(
    x: number,
    y: number,
    offer: MortgageRefinanceOffer,
  ): MortgageRefinanceResult {
    const property = this.occupiedMortgagePropertyAt(x, y);
    if (!property || offer.buildingId !== property.buildingId)
      return {
        ok: false,
        reason: "The selected property is no longer eligible.",
      };
    return this.mortgages.refinance(
      offer,
      property.appraisal,
      property.marketRate,
      this.clock.tick,
      this.realEstate,
    );
  }

  /** Registers every current holder and posts committed property transfers to the ledger. */
  advanceRealEstate(): void {
    for (const holding of [...this.propertyMarket.snapshot().holdings].sort(
      (a, b) => a.parcelId.localeCompare(b.parcelId),
    ))
      if (this.realEstate.kindOf(holding.ownerId) === undefined)
        this.realEstate.registerOwner(
          holding.ownerId,
          this.classifyOwner(holding.ownerId),
        );
    this.realEstate.postTransactions(
      this.propertyMarket.listTransactions(),
      (ownerId) => this.classifyOwner(ownerId),
    );
    const liveAwards = new Set(
      this.developerMarket
        .listCommitments()
        .map((commitment) => commitment.awardId),
    );
    this.developmentFinance.advance(
      this.clock.tick,
      this.realEstate,
      liveAwards,
    );
    // Safety net only: commitments settle their projects at release time (see the
    // commitments-removed listener in the constructor), so this sweep finds nothing.
    this.developmentFinance.reconcile(
      liveAwards,
      this.clock.tick,
      this.realEstate,
    );
    this.planning.reconcile(liveAwards);
    this.planning.sweep(this.clock.tick);
    const sales = this.propertyMarkets.clear(
      this.marketBuildingInputs(),
      this.clock.tick,
      this.realEstate,
    );
    const bands = this.housingRelocationSnapshot.byBand;
    this.mortgages.cycle({
      tick: this.clock.tick,
      marketRate: this.housingTenureSnapshot.marketInterestRate,
      sales,
      ownedHomes: new Map(
        this.residentialUnitStock().map(
          (stock) => [stock.buildingId, stock.states.owner_occupied] as const,
        ),
      ),
      buyerMix: {
        lower: bands.lower?.ownerResidents ?? 0,
        middle: bands.middle?.ownerResidents ?? 0,
        upper: bands.upper?.ownerResidents ?? 0,
      },
      ledger: this.realEstate,
    });
  }

  /** 8.1: the share of the labor force in work, 1 before anyone is looking. */
  employmentRate(): number {
    const { employed, workforce } = this.employmentSnapshot;
    return workforce > 0 ? Math.min(1, employed / workforce) : 1;
  }

  /** The cell centre belongs to the lowest stable district ID on a shared boundary. */
  serviceDistrictIdAt(x: number, y: number): string | null {
    if (
      !Number.isInteger(x) ||
      !Number.isInteger(y) ||
      !this.terrain.inBounds(x, y)
    )
      return null;
    let id: string | null = null;
    for (const district of this.world.spatialIndex.entitiesAt(
      { x: x + 0.5, y: y + 0.5 },
      "district",
    )) {
      if (id === null || district.id < id) id = district.id;
    }
    return id;
  }

  protected override liveServiceReliability(): boolean {
    return true;
  }

  protected override retireExpiredFireJob(job: ServiceJob): void {
    if (job.assignedVehicleId) {
      this.serviceVehicles.recallToHome(
        job.assignedVehicleId,
        this.transportationGraph,
        this.pathfinding,
        (edge) => this.roadTravelTime(edge),
        this.clock.tick,
        this.intersections,
      );
    }
    this.serviceDispatch.cancelJob(job.id, this.clock.tick);
  }

  protected override serviceDemandUtilities(
    occupied: readonly Building[],
  ): UtilitySnapshot["perBuilding"] {
    // Derive from the conserved owner once at the current service cadence;
    // lastPass is deliberately transient and not restored from saves.
    const measured = this.waterSupply.preview(this.clock.tick, occupied);
    const availability: Record<string, { power: number; water: number }> = {};
    for (const building of occupied) {
      availability[building.id] = {
        power: this.utilitySnapshot.perBuilding[building.id]?.power ?? 0,
        water: measured.perBuilding[building.id]?.ratio ?? 0,
      };
    }
    return availability;
  }

  /**
   * 9.1: run the conserved integer water pass and write its totals into the
   * water half of `utilitySnapshot`, keeping the legacy tick's power ratios.
   * Runs after `legacy-v7-city` in the same tick, so end-of-tick readers see
   * the pass values; live service demand previews the allocation without
   * consuming storage. Rated suitability remains a separate legacy input.
   */
  advanceWaterSupply(tick: number): void {
    const occupied = this.buildings.occupied();
    const pass = this.waterSupply.advance(tick, occupied);
    const demand = occupied.reduce(
      (sum, building) => sum + definitionForBuilding(building).waterDemand,
      0,
    );
    const served = pass.deliveredUnits;
    const perBuilding: Record<string, { power: number; water: number }> = {};
    for (const building of occupied) {
      perBuilding[building.id] = {
        power: this.utilitySnapshot.perBuilding[building.id]?.power ?? 0,
        water: pass.perBuilding[building.id]?.ratio ?? 0,
      };
    }
    this.utilitySnapshot = {
      power: this.utilitySnapshot.power,
      water: {
        production: pass.productionUnits,
        demand,
        served,
        unserved: Math.max(0, demand - served),
        serviceRatio: demand === 0 ? 1 : served / demand,
      },
      perBuilding,
    };
  }

  /** 9.1: read-only water state for the facility at a cell, or null when none. */
  waterSupplyFacilityAt(x: number, y: number): WaterFacilityPassRow | null {
    const facility = this.utilities
      .listFacilities()
      .find((candidate) => candidate.x === x && candidate.y === y);
    if (!facility || facility.type !== "water") return null;
    return this.waterSupply.facilityView(facility.id);
  }

  /**
   * 9.2: run the conserved integer wastewater pass over the freshest water
   * pass. Runs after `water-supply` in the same tick. Writes nothing into
   * `utilitySnapshot`: in 9.2 wastewater has no legacy consumer, and
   * untreated discharge is a reported Phase 10 input only. The water pass
   * handed over is always either this tick's fresh pass or null (fresh
   * core, or just after a load/rollback cleared it — zero inflow); the
   * wastewater system throws on any stale (mismatched-tick) pass.
   */
  advanceWastewater(tick: number): void {
    this.wastewater.advance(
      tick,
      this.buildings.occupied(),
      this.waterSupply.lastPass(),
    );
  }

  /** 9.2: read-only wastewater state for the facility at a cell, or null when none. */
  wastewaterFacilityAt(x: number, y: number): WastewaterFacilityPassRow | null {
    const facility = this.utilities
      .listFacilities()
      .find((candidate) => candidate.x === x && candidate.y === y);
    if (!facility || facility.type !== "water") return null;
    return this.wastewater.facilityView(facility.id);
  }

  /** 8.1: households follow the residents the housing system has placed. */
  reconcileHouseholds(): void {
    this.households.reconcile(this.housingRelocation.allocationsView());
  }

  /** 8.1: one month of household income, living costs and housing costs. */
  settleHouseholds(): void {
    const tenure = this.housingTenureSnapshot.byBuilding;
    this.households.settleMonth({
      tick: this.clock.tick,
      employmentRate: this.employmentRate(),
      housingCost: (buildingId, kind) => {
        const economics = tenure[buildingId];
        if (!economics) return 0;
        return kind === "renter"
          ? economics.askingRent
          : economics.monthlyOwnerCost;
      },
    });
  }

  /**
   * 8.2: a month of the life cycle. Births and deaths change the residents placed in their
   * homes and the population by the same whole number, so housing has no one to add or remove.
   */
  advanceLifeCycle(): void {
    const assigned = new Map<string, number>();
    for (const item of this.housingRelocation.allocationsView())
      assigned.set(
        `${item.buildingId}|${item.tenure}`,
        (assigned.get(`${item.buildingId}|${item.tenure}`) ?? 0) +
          item.residents,
      );
    const capacity = new Map(
      this.housingTenureSnapshot.options.map(
        (option) =>
          [`${option.buildingId}|${option.tenure}`, option.capacity] as const,
      ),
    );
    const changes = this.households.lifeCycleMonth(
      this.clock.tick,
      (buildingId, tenure) =>
        (capacity.get(`${buildingId}|${tenure}`) ?? 0) -
        (assigned.get(`${buildingId}|${tenure}`) ?? 0),
      this.educationSnapshot.eligibleStudents > 0
        ? this.educationSnapshot.educationServiceRatio
        : 0,
    );
    if (changes.length === 0) return;
    const net = Math.round(
      changes.reduce((sum, change) => sum + change.residents, 0),
    );
    this.housingRelocation.adjustResidents(changes);
    this.population.restore(Math.max(0, this.population.population + net));
    this.households.reconcile(this.housingRelocation.allocationsView());
  }

  /** 8.1: the city's people, derived from household membership. */
  peopleSummary() {
    return {
      ...this.households.summary(
        this.employmentRate(),
        TRAVELER_RULES.carOwnership,
      ),
      lifeCycle: this.households.lifeCycleTotals(),
    };
  }

  /** Phase 8: household-derived travel demand per home and citywide; cached until the registry changes. */
  travelDemandSnapshot(): TravelDemandSnapshot {
    return this.cachedTravelDemand().snapshot;
  }

  /**
   * Personhood P1: the derived integer person read model (spec §6.2/§9), lazily
   * materialized per building from a citywide apportionment plan. `HouseholdRegistry`
   * remains the only authority; this cache is never checkpointed or saved, and reading
   * it changes no registered state. The plan is keyed exactly like travel demand —
   * cohort revision plus placements array identity — so a restore (which bumps the
   * revision and replaces the placements array) always recomputes, while bucket
   * windows materialize identically to the same slice of a citywide pass. Views are
   * rebuilt from durable per-person fields at the current tick/employment rate (the
   * rate quantum is part of the view memo key), so status/age changes never
   * re-materialize people. No kernel invariant is registered in P1 (spec §8).
   */
  personsInBuilding(buildingId: string): readonly PersonView[] {
    return this.personViewsInBuilding(buildingId);
  }

  /** Personhood P1: every unplaced resident as a full person with `homeBuildingId: null`. */
  unplacedPersons(): readonly PersonView[] {
    const cache = this.ensurePersonPlan();
    const memo = this.personViewsMemo();
    if (memo.unplaced) return memo.unplaced;
    const all: PersonView[] = [];
    for (const bucket of cache.plan.buckets) {
      if (bucket.kind === "unplaced" && bucket.integerPeople > 0)
        all.push(...this.personBucketViews(bucket.key));
    }
    memo.unplaced = Object.freeze(all);
    return memo.unplaced;
  }

  /** Personhood P1: one person by `person:<seq>` id, resolving its bucket window lazily. */
  personAt(personId: string): PersonView | undefined {
    const match = /^person:([1-9][0-9]*)$/.exec(personId);
    if (!match) return undefined;
    const seq = Number(match[1]);
    if (!Number.isSafeInteger(seq)) return undefined;
    const key = bucketKeyForSeq(this.ensurePersonPlan().plan, seq);
    if (!key) return undefined;
    this.personBucketViews(key);
    return this.personViewsMemo().bySeq.get(seq);
  }

  /** Personhood P1: the citywide read model (materializes every remaining window). */
  personReadModel(): PersonReadModel {
    const plan = this.ensurePersonPlan().plan;
    const persons: PersonView[] = [];
    for (const bucket of plan.buckets) {
      if (bucket.integerPeople > 0)
        persons.push(...this.personBucketViews(bucket.key));
    }
    const grouped = new Map<string, PersonView[]>();
    for (const person of persons) {
      if (person.homeBuildingId === null) continue;
      const list = grouped.get(person.homeBuildingId) ?? [];
      list.push(person);
      grouped.set(person.homeBuildingId, list);
    }
    const byBuilding = new Map<string, readonly PersonView[]>(
      [...grouped.entries()].map(
        ([buildingId, list]) => [buildingId, Object.freeze(list)] as const,
      ),
    );
    return Object.freeze({
      persons: Object.freeze(persons),
      byBuilding,
      diagnostics: this.personDiagnostics(),
    });
  }

  /**
   * Personhood P1 work counters, cumulative since construction: plan builds, bucket
   * windows materialized, and persons in those windows. Reading them builds nothing.
   */
  personDiagnostics(): PersonReadModelDiagnostics {
    return Object.freeze({
      personsMaterialised: this.personPersonsMaterialised,
      buildingsMaterialised: this.personBuildingsMaterialised,
      cacheBuilds: this.personCacheBuilds,
    });
  }

  private personPlanCache: {
    allocations: readonly unknown[];
    revision: number;
    plan: PersonPlan;
    windows: Map<string, readonly PersonInternalRecord[]>;
  } | null = null;
  private personViewMemo: {
    tick: number;
    rateQuantum: number;
    byBucket: Map<string, readonly PersonView[]>;
    bySeq: Map<number, PersonView>;
    byBuilding: Map<string, readonly PersonView[]>;
    unplaced: readonly PersonView[] | undefined;
  } | null = null;
  private personCacheBuilds = 0;
  private personBuildingsMaterialised = 0;
  private personPersonsMaterialised = 0;

  private ensurePersonPlan(): {
    allocations: readonly unknown[];
    revision: number;
    plan: PersonPlan;
    windows: Map<string, readonly PersonInternalRecord[]>;
  } {
    const allocations = this.housingRelocation.allocationsView();
    const revision = this.households.revision();
    const cache = this.personPlanCache;
    if (
      cache &&
      cache.allocations === allocations &&
      cache.revision === revision
    )
      return cache;
    const cohorts = this.households.snapshot().cohorts;
    const unplaced = this.housingRelocation.snapshotState().unplaced;
    // Pre-sync cores (housing not yet initialized, e.g. a hand-restored fixture before
    // the first tick) have no placements or cohorts to materialize from: the honest
    // read is an empty plan, rebuilt for real once housing syncs (the placements
    // identity and revision both change then). Inconsistent non-empty inputs still
    // throw from planPersons.
    const preSync =
      allocations.length === 0 && unplaced.length === 0 && cohorts.length === 0;
    const plan = preSync
      ? planPersons([], [], [], 0)
      : planPersons(cohorts, allocations, unplaced, this.population.population);
    this.personPlanCache = { allocations, revision, plan, windows: new Map() };
    this.personViewMemo = null;
    this.personCacheBuilds++;
    return this.personPlanCache;
  }

  private ensurePersonWindow(
    bucketKey: string,
  ): readonly PersonInternalRecord[] {
    const cache = this.ensurePersonPlan();
    const existing = cache.windows.get(bucketKey);
    if (existing) return existing;
    const bucket = cache.plan.bucketIndex.get(bucketKey)!;
    const views = materialisePersonBucket(cache.plan, bucketKey, {
      rootSeed: this.seed,
      tick: this.clock.tick,
      employmentRate: this.employmentRate(),
    });
    const records = Object.freeze(
      views.map((view) =>
        Object.freeze({
          seq: view.seq,
          householdId: view.householdId,
          householdType: view.householdType,
          band: view.band,
          tenure: view.tenure,
          homeBuildingId: view.homeBuildingId,
          birthTick: view.birthTick,
        }),
      ),
    );
    cache.windows.set(bucketKey, records);
    if (bucket.integerPeople > 0) {
      this.personBuildingsMaterialised++;
      this.personPersonsMaterialised += records.length;
    }
    return records;
  }

  private personViewsMemo(): {
    tick: number;
    rateQuantum: number;
    byBucket: Map<string, readonly PersonView[]>;
    bySeq: Map<number, PersonView>;
    byBuilding: Map<string, readonly PersonView[]>;
    unplaced: readonly PersonView[] | undefined;
  } {
    const tick = this.clock.tick;
    const rateQuantum = Math.round(this.employmentRate() * 10_000);
    const memo = this.personViewMemo;
    if (memo && memo.tick === tick && memo.rateQuantum === rateQuantum)
      return memo;
    const fresh = {
      tick,
      rateQuantum,
      byBucket: new Map<string, readonly PersonView[]>(),
      bySeq: new Map<number, PersonView>(),
      byBuilding: new Map<string, readonly PersonView[]>(),
      unplaced: undefined as readonly PersonView[] | undefined,
    };
    this.personViewMemo = fresh;
    return fresh;
  }

  private personBucketViews(bucketKey: string): readonly PersonView[] {
    const memo = this.personViewsMemo();
    const existing = memo.byBucket.get(bucketKey);
    if (existing) return existing;
    const records = this.ensurePersonWindow(bucketKey);
    const views = Object.freeze(
      records.map((record) =>
        buildPersonView(
          record,
          this.seed,
          this.clock.tick,
          this.employmentRate(),
        ),
      ),
    );
    memo.byBucket.set(bucketKey, views);
    for (const view of views) memo.bySeq.set(view.seq, view);
    return views;
  }

  private personViewsInBuilding(buildingId: string): readonly PersonView[] {
    const cache = this.ensurePersonPlan();
    const memo = this.personViewsMemo();
    const existing = memo.byBuilding.get(buildingId);
    if (existing) return existing;
    const buckets = cache.plan.buckets.filter(
      (bucket) => bucket.kind === "housed" && bucket.buildingId === buildingId,
    );
    let views: readonly PersonView[];
    if (buckets.length === 0) {
      views = EMPTY_PERSON_LIST;
    } else if (buckets.length === 1) {
      views = this.personBucketViews(buckets[0]!.key);
    } else {
      const all: PersonView[] = [];
      for (const bucket of buckets)
        all.push(...this.personBucketViews(bucket.key));
      views = Object.freeze(all);
    }
    memo.byBuilding.set(buildingId, views);
    return views;
  }

  /** The owner of a residential building's parcel, registered if it is not yet. */
  buildingOwnerId(buildingId: string): string | undefined {
    const building = this.buildings.getById(buildingId);
    const parcelId = building
      ? this.buildings.getV2At(building.x, building.y)?.parcelIds[0]
      : undefined;
    const ownerId = parcelId
      ? this.propertyMarket.ownerOf(parcelId)
      : undefined;
    if (ownerId && this.realEstate.kindOf(ownerId) === undefined)
      this.realEstate.registerOwner(ownerId, this.classifyOwner(ownerId));
    return ownerId;
  }

  private marketBuildingInputs(): MarketBuildingInput[] {
    const tenure = this.housingTenureSnapshot.byBuilding;
    const inputs: MarketBuildingInput[] = [];
    for (const stock of this.residentialUnitStock()) {
      const economics = tenure[stock.buildingId];
      if (!economics) continue;
      inputs.push({
        stock,
        postedRent: economics.askingRent,
        impliedPricePerUnit: economics.impliedPurchasePrice,
        ownerId: this.buildingOwnerId(stock.buildingId),
      });
    }
    return inputs;
  }

  /** The financed project behind a building under development. */
  developmentProjectAt(x: number, y: number) {
    const commitment = this.commitmentAt(x, y);
    return commitment
      ? this.developmentFinance.project(commitment.awardId)
      : undefined;
  }

  /**
   * Resolve the operating calendar for a tracked award, using its legacy lot
   * or the same primary lot that a canonical award uses to start construction.
   */
  developmentConstructionForCommitment(commitment: DeveloperCommitment) {
    const legacy = this.buildings.getById(commitment.buildingId);
    const parcel = legacy
      ? undefined
      : this.cadastre.getParcel(commitment.lotId);
    const lot = parcel
      ? this.compatibilityLotsForParcel(parcel, this.lots.list())[0]
      : undefined;
    const building =
      legacy ?? (lot ? this.buildings.getAt(lot.x, lot.y) : undefined);
    if (
      !building ||
      building.constructionStartedTick !== commitment.awardTick ||
      building.developerId !== commitment.developerId ||
      building.definitionId !== commitment.definitionId
    )
      return undefined;
    return Object.freeze({
      x: building.x,
      y: building.y,
      definitionId: building.definitionId,
      completionTick: building.completionTick,
      status: building.status,
    });
  }

  /** The planning approval behind a building under development. */
  developmentApprovalAt(x: number, y: number) {
    const commitment = this.commitmentAt(x, y);
    return commitment ? this.planning.approval(commitment.awardId) : undefined;
  }

  /** 7R.9: the displacement case settled for a building under redevelopment. */
  displacementCaseAt(x: number, y: number) {
    const commitment = this.commitmentAt(x, y);
    return commitment
      ? this.redevelopmentSafeguards.caseFor(commitment.awardId)
      : undefined;
  }

  /**
   * 7R.9: what redeveloping the occupied residential building on an award's lot would displace,
   * and what the rest of the city's housing units can absorb. Undefined for a vacant lot.
   */
  displacementCheck(
    award: Readonly<{ lotId: string; definitionId: string }>,
  ): Readonly<{ buildingId: string; check: DisplacementCheck }> | undefined {
    const existing = this.buildings
      .occupied()
      .find((building) => building.lotId === award.lotId);
    if (!existing || existing.zone !== "residential") return undefined;
    const stocks = this.residentialUnitStock();
    const target = stocks.find((stock) => stock.buildingId === existing.id);
    if (!target) return undefined;
    const lower = HOUSING_BAND_PROFILES.lower;
    const affordableRent = lower.monthlyIncome * lower.maxHousingBurden;
    let openHomesElsewhere = 0;
    let affordableRentalsElsewhere = 0;
    for (const stock of stocks) {
      if (stock.buildingId === existing.id) continue;
      openHomesElsewhere +=
        stock.states.listed_for_rent +
        stock.states.listed_for_sale +
        stock.states.vacant;
      const rent =
        this.housingTenureSnapshot.byBuilding[stock.buildingId]?.askingRent;
      if (rent !== undefined && rent <= affordableRent)
        affordableRentalsElsewhere += stock.states.listed_for_rent;
    }
    const bands = this.housingRelocationSnapshot.byBand;
    const renters =
      (bands.lower?.renterResidents ?? 0) +
      (bands.middle?.renterResidents ?? 0) +
      (bands.upper?.renterResidents ?? 0);
    const replacementCapacity =
      BUILDING_DEFINITION_BY_ID[award.definitionId]?.residentCapacity;
    return Object.freeze({
      buildingId: existing.id,
      check: Object.freeze({
        displacedRenters: target.states.rented,
        displacedOwners: target.states.owner_occupied,
        replacementUnits:
          replacementCapacity === undefined
            ? Number.POSITIVE_INFINITY
            : Math.max(
                1,
                Math.round(
                  replacementCapacity / REAL_ESTATE_RULES.residentsPerUnit,
                ),
              ),
        openHomesElsewhere,
        affordableRentalsElsewhere,
        lowerIncomeRenterShare:
          renters > 0 ? (bands.lower?.renterResidents ?? 0) / renters : 0,
        lowerIncomeProtection:
          this.developmentPolicy.snapshot().lowerIncomeRelocationProtection,
      }),
    });
  }

  developmentAuctionAt(x: number, y: number, parcelId?: string) {
    const canonical = this.buildings.getV2At(x, y);
    const lotId =
      this.buildings.getAt(x, y)?.lotId ??
      this.lots.list().find((item) => item.x === x && item.y === y)?.id;
    const candidateIds = [
      ...new Set([
        ...(canonical?.parcelIds ?? []),
        ...(parcelId ? [parcelId] : []),
        ...(lotId ? [lotId] : []),
      ]),
    ];
    const reports = candidateIds.map((id) => this.developerMarket.auditLot(id));
    return (
      reports.find(
        (report) => report.tentative || report.commitment || report.bidCount,
      ) ?? reports[0]
    );
  }

  protected override admitDevelopmentAwards(
    awards: DevelopmentAward[],
    opportunities: readonly DevelopmentFeasibilityResult[],
    marketInterestRate: number,
  ): DevelopmentAward[] {
    const admitted: DevelopmentAward[] = [];
    const tick = this.clock.tick;
    const policy = this.developmentPolicy.snapshot();
    this.planning.sweep(tick);
    for (const award of awards) {
      const opportunity = opportunities.find(
        (item) =>
          item.lotId === award.lotId &&
          item.definitionId === award.definitionId &&
          ((item as Partial<PhysicalDevelopmentFeasibilityResult>)
            .candidateId ?? "") === (award.physicalCandidateId ?? ""),
      );
      const developer = this.developerMarket.getDeveloperState(
        award.developerId,
      );
      if (!opportunity || !developer) {
        this.developerMarket.recordAdmission(award, {
          stage: "inputs",
          reason: "Award inputs disappeared.",
        });
        // Without its opportunity or developer an award cannot pass the
        // safeguards, planning or finance gates below, so cancel it with full
        // recovery like every other failed gate instead of admitting it.
        this.developerMarket.cancelProject(award.buildingId, 1);
        continue;
      }
      // 7R.9: a residential redevelopment must pass the unit-level displacement safeguards.
      const displacement = this.displacementCheck(award);
      const blockedDisplacement =
        displacement && this.redevelopmentSafeguards.screen(displacement.check);
      if (blockedDisplacement) {
        this.developerMarket.recordAdmission(award, {
          stage: "displacement",
          reason: blockedDisplacement,
        });
        this.developerMarket.cancelProject(award.buildingId, 1);
        continue;
      }
      // 7R.8: no construction without an issued permit for this lot and building type.
      const entitlement =
        this.planning.entitlement(award.lotId, award.definitionId, tick) ??
        this.planning.file({
          lotId: award.lotId,
          definitionId: award.definitionId,
          zone: award.zone,
          intensity: definitionIntensity(award.definitionId),
          tick,
          densityBonus: policy.densityBonus === 1,
          permittingReduction: policy.permittingCostReduction,
        });
      if (entitlement.stage !== "financing") {
        this.developerMarket.recordAdmission(award, {
          stage: "permit",
          reason: entitlement.stage,
        });
        this.developerMarket.cancelProject(award.buildingId, 1);
        continue;
      }
      const decision = this.developmentFinance.underwrite({
        award,
        opportunity,
        constructionTicks: award.completionTick - award.awardTick,
        marketRate: marketInterestRate,
        developerLeverage: Math.min(developer.maxLeverage, 0.75),
        developerCapital: developer.availableCapital,
      });
      if (decision.admitted) {
        this.planning.startConstruction(
          award.lotId,
          award.definitionId,
          award.awardId,
          tick,
        );
        if (displacement) {
          const economics =
            this.housingTenureSnapshot.byBuilding[displacement.buildingId];
          const impliedPrice = economics?.impliedPurchasePrice ?? 0;
          this.redevelopmentSafeguards.settle(
            {
              tick,
              buildingId: displacement.buildingId,
              awardId: award.awardId,
              developerId: award.developerId,
              displacedRenters: displacement.check.displacedRenters,
              displacedOwners: displacement.check.displacedOwners,
              postedRent: economics?.askingRent ?? 0,
              askingPrice:
                this.propertyMarkets.listingView(
                  displacement.buildingId,
                  impliedPrice,
                )?.askingPricePerUnit ?? impliedPrice,
            },
            this.realEstate,
            this.mortgages,
          );
        }
        this.developerMarket.recordAdmission(award, {
          stage: "cleared",
          reason: "Permit and funding cleared.",
        });
        admitted.push(award);
      } else {
        this.developerMarket.recordAdmission(award, {
          stage: "financing",
          reason: decision.reason,
        });
        this.planning.recordFinancingFailure();
        this.developerMarket.cancelProject(award.buildingId, 1);
      }
    }
    return admitted;
  }

  protected override scheduleAdmittedDevelopment(
    award: DevelopmentAward,
    compatibilityAward: DevelopmentAward,
  ): number {
    const project = this.developmentFinance.project(award.awardId);
    if (!project)
      throw new Error(
        `missing financing for admitted construction: ${award.awardId}`,
      );
    const { delayTicks, leaseUpTicks } = project.proForma;
    if (delayTicks === 0) return compatibilityAward.completionTick;
    // Canonical bids may finance a different square footage than the legacy
    // operating prefab represents. Share the delay, not the two baselines.
    const completionTick = compatibilityAward.completionTick + delayTicks;
    this.developerMarket.deferCommitmentRelease(
      award,
      Math.max(
        award.releaseTick,
        Math.max(project.completionTick, completionTick) + leaseUpTicks,
      ),
    );
    return completionTick;
  }

  protected override postedAskingRent(
    buildingId: string,
    appraisedRent: number,
  ): number {
    // Called from the legacy constructor too, before this field is initialized.
    const markets = this.propertyMarkets as PropertyMarkets | undefined;
    return appraisedRent * (markets ? markets.rentPremium(buildingId) : 1);
  }

  /** Residents housed in each building by income band, summed in canonical order. */
  private residencePools(): ResidencePool[] {
    const pools = new Map<
      string,
      {
        id: string;
        x: number | null;
        y: number | null;
        lower: number;
        middle: number;
        upper: number;
      }
    >();
    const allocations = [
      ...this.housingRelocation.snapshotState().allocations,
    ].sort(
      (a, b) =>
        a.buildingId.localeCompare(b.buildingId) ||
        a.band.localeCompare(b.band) ||
        a.tenure.localeCompare(b.tenure),
    );
    for (const allocation of allocations) {
      const building = this.buildings.getById(allocation.buildingId);
      if (!building || allocation.residents <= 0) continue;
      const pool = pools.get(building.id) ?? {
        id: building.id,
        x: building.x,
        y: building.y,
        lower: 0,
        middle: 0,
        upper: 0,
      };
      pool[allocation.band] += allocation.residents;
      pools.set(building.id, pool);
    }
    return [...pools.values()];
  }

  private originIncomeMix(
    buildingId: string,
  ): Readonly<Record<"lower" | "middle" | "upper", number>> {
    if (!this.incomeMixCache || this.incomeMixCache.tick !== this.clock.tick) {
      const byBuilding = new Map<
        string,
        Record<"lower" | "middle" | "upper", number>
      >();
      const city = { lower: 0, middle: 0, upper: 0 };
      // Sum in a canonical order: allocation order can differ after a load,
      // and float sums must not, or a resumed city would diverge.
      const allocations = [
        ...this.housingRelocation.snapshotState().allocations,
      ].sort(
        (a, b) =>
          a.buildingId.localeCompare(b.buildingId) ||
          a.band.localeCompare(b.band) ||
          a.tenure.localeCompare(b.tenure),
      );
      for (const allocation of allocations) {
        const entry = byBuilding.get(allocation.buildingId) ?? {
          lower: 0,
          middle: 0,
          upper: 0,
        };
        entry[allocation.band] += allocation.residents;
        city[allocation.band] += allocation.residents;
        byBuilding.set(allocation.buildingId, entry);
      }
      this.incomeMixCache = { tick: this.clock.tick, byBuilding, city };
    }
    const normalize = (mix: Record<"lower" | "middle" | "upper", number>) => {
      const total = mix.lower + mix.middle + mix.upper;
      // Shares are rounded to 1e-4 so float noise in housing state (for example
      // allocations rebuilt by a migration) cannot change a traveler's choice.
      const round = (value: number) =>
        Math.round((value / total) * 10_000) / 10_000;
      return total > 0
        ? {
            lower: round(mix.lower),
            middle: round(mix.middle),
            upper: round(mix.upper),
          }
        : null;
    };
    const local = this.incomeMixCache.byBuilding.get(buildingId);
    return (
      (local && normalize(local)) ??
      normalize(this.incomeMixCache.city) ??
      TRAVELER_RULES.defaultIncomeMix
    );
  }

  protected override generalizedTravelCost(
    mode: "car" | "transit",
    trip: MobilityPersonTrip,
    plan: JourneyPlan,
    segment?: TravelerSegment,
  ): number | null {
    const moneyWeight = segment?.moneyWeightTicksPerCurrency ?? 4;
    const reduced = segment?.reducedMobility === true;
    const reliabilityPenaltyTicks =
      mode === "car"
        ? this.trafficSnapshot.congestionIndex * 20
        : (1 - this.mobilitySnapshot.reliability) * 20;
    if (mode === "car") {
      const parking = this.parkingState(trip.destinationBuildingId);
      return (
        this.transportation3R.generalizedCosts.evaluate({
          mode,
          available: parking === null || parking.available > 0,
          inVehicleTimeTicks: plan.inVehicleTicks,
          waitTimeTicks: 0,
          accessEgressTicks: 0,
          transferCount: 0,
          transferPenaltyTicks: 0,
          reliabilityPenaltyTicks,
          parkingSearchTicks: parking?.searchPenaltyTicks ?? 0,
          moneyCost:
            (parking?.pricePerTrip ?? 0) +
            (segment
              ? Math.max(0, plan.nodeIds.length - 1) *
                TRAVELER_RULES.fuelCostPerCell
              : 0),
          moneyWeightTicksPerCurrency: moneyWeight,
        })?.totalTicks ?? null
      );
    }
    return (
      this.transportation3R.generalizedCosts.evaluate({
        mode,
        available: true,
        inVehicleTimeTicks: plan.inVehicleTicks,
        waitTimeTicks: plan.expectedWaitTicks * (reduced ? 1.5 : 1),
        accessEgressTicks: plan.walkingTicks * (reduced ? 2 : 1),
        transferCount: plan.transfers,
        transferPenaltyTicks:
          (plan.transfers > 0
            ? plan.transferPenaltyTicks / plan.transfers
            : 0) * (reduced ? 2 : 1),
        reliabilityPenaltyTicks,
        parkingSearchTicks: 0,
        moneyCost: plan.fare,
        moneyWeightTicksPerCurrency: moneyWeight,
      })?.totalTicks ?? null
    );
  }

  protected override reserveCarTrip(trip: MobilityPersonTrip): boolean {
    const parking = this.parkingState(trip.destinationBuildingId);
    if (parking === null) return true;
    return (
      this.transportation3R.parking.reserve(
        trip.destinationBuildingId,
        `trip:${trip.sourceTripId}`,
      ) !== null
    );
  }

  private parkingState(destinationBuildingId: string) {
    return this.transportation3R.parking.hasDestination(destinationBuildingId)
      ? this.transportation3R.parking.destinationState(destinationBuildingId)
      : null;
  }

  private carDestinationAvailable(destinationBuildingId: string): boolean {
    const parking = this.parkingState(destinationBuildingId);
    return parking === null || parking.available > 0;
  }

  private queuedOutgoingEdge(vehicleId: string): string | undefined {
    const trafficVehicle = this.traffic.getVehicle(vehicleId);
    if (trafficVehicle)
      return trafficVehicle.edgeIds[trafficVehicle.currentEdgeIndex + 1];
    const serviceVehicle = this.serviceVehicles.getVehicle(vehicleId);
    if (!serviceVehicle) return undefined;
    const route =
      serviceVehicle.state === "returning"
        ? serviceVehicle.returnEdgeIds
        : serviceVehicle.edgeIds;
    return route[serviceVehicle.currentEdgeIndex + 1];
  }

  protected override collectVacantDevelopmentOpportunities(
    lots: readonly Lot[],
    occupiedLots: ReadonlySet<string>,
  ): DevelopmentFeasibilityResult[] {
    const opportunities: DevelopmentFeasibilityResult[] = [];
    const parcels = [...this.cadastre.listParcels()].sort((left, right) =>
      left.id.localeCompare(right.id),
    );

    for (const parcel of parcels) {
      const zone = legacyZoneForParcel(parcel);
      if (!zone || this.demandSnapshot[zone] <= 0.05) continue;
      const parcelLots = this.compatibilityLotsForParcel(parcel, lots);
      if (
        parcelLots.length === 0 ||
        parcelLots.some((lot) => occupiedLots.has(lot.id))
      )
        continue;
      const compatibilityLot = parcelLots[0]!;
      const legacyEvaluations = super.collectVacantDevelopmentOpportunities(
        [compatibilityLot],
        occupiedLots,
      );
      if (legacyEvaluations.length === 0) continue;

      const legalDefinitionIds = new Set(
        legacyEvaluations
          .filter((evaluation) => evaluation.legal)
          .map((evaluation) => evaluation.definitionId),
      );
      const typologies = BUILDING_VARIANTS[zone]
        .filter((definition) => legalDefinitionIds.has(definition.id))
        .map((definition) => typologyForLegacyDefinition(definition.id));
      if (typologies.length === 0) continue;

      const district = districtForLegacyZone(zone);
      const envelope = this.buildableEnvelopes.evaluate(
        parcel.id,
        this.cadastre,
        district,
      );
      const candidates = this.buildingMassing.generate(
        parcel,
        envelope,
        typologies,
      );
      const legacyByDefinitionId = new Map(
        legacyEvaluations.map(
          (evaluation) => [evaluation.definitionId, evaluation] as const,
        ),
      );
      const marketContext = this.developmentContextForLot(compatibilityLot);
      const siteScale = parcel.areaM2 / LEGACY_CELL_AREA_M2;

      for (const candidate of candidates) {
        const typology = typologies.find(
          (item) => item.id === candidate.typologyId,
        );
        const legacyDefinitionId = typology?.legacyDefinitionId;
        if (!typology || !legacyDefinitionId) continue;
        const legacyEvaluation = legacyByDefinitionId.get(legacyDefinitionId);
        if (!legacyEvaluation) continue;
        const definition = getBuildingDefinition(legacyDefinitionId);
        const rentableCapacity = Math.max(
          1,
          definition.residentCapacity + definition.jobCapacity,
        );
        const prePolicyGrossPotentialRent =
          definition.baseRent *
          marketContext.marketRentMultiplier *
          rentableCapacity *
          siteScale;
        const averageMarketRentPerM2 =
          prePolicyGrossPotentialRent / candidate.usableFloorAreaM2;
        const marketRentPerM2ByUse = Object.freeze(
          Object.fromEntries(
            candidate.uses.map((use) => [use, averageMarketRentPerM2]),
          ),
        ) as PhysicalDevelopmentContext["marketRentPerM2ByUse"];
        const constructionCostIndex =
          legacyEvaluation.hardConstructionCost /
          Math.max(
            1,
            definition.baseConstructionCost * definition.complexityFactor,
          );
        const physicalContext: PhysicalDevelopmentContext = {
          taxRate: marketContext.taxRate,
          personAccessibility: marketContext.personAccessibility,
          freightAccessibility: marketContext.freightAccessibility,
          serviceQuality: marketContext.serviceQuality,
          neighborhoodQuality: marketContext.neighborhoodQuality,
          utilityRatio: marketContext.utilityRatio,
          constructionCostIndex,
          marketInterestRate: marketContext.marketInterestRate,
          marketVacancyRate: marketContext.marketVacancyRate,
          landValuePerM2: legacyEvaluation.landValue / LEGACY_CELL_AREA_M2,
          marketRentPerM2ByUse,
          demolitionCost: 0,
          relocationCost: 0,
          sitePreparationCost: legacyEvaluation.sitePreparationCost * siteScale,
          developerLeverage: 0.55,
          financingSpread: 0,
          policyAffordableHousingShare:
            marketContext.policyAffordableHousingShare,
          policyDevelopmentFeeRate: marketContext.policyDevelopmentFeeRate,
          policyPermittingCostReduction:
            marketContext.policyPermittingCostReduction,
        };
        opportunities.push(
          this.developmentFeasibility.evaluateCandidate(
            candidate,
            parcel,
            physicalContext,
            this.world.suitabilityAt(compatibilityLot.x, compatibilityLot.y),
          ),
        );
      }
    }

    return opportunities;
  }

  protected override developmentLotForAward(
    award: DevelopmentAward,
    lotsById: ReadonlyMap<string, Lot>,
  ): Lot | undefined {
    const direct = super.developmentLotForAward(award, lotsById);
    if (direct) return direct;
    if (!award.physicalCandidateId) return undefined;
    const parcel = this.cadastre.getParcel(award.lotId);
    if (!parcel) return undefined;
    return this.compatibilityLotsForParcel(parcel, [...lotsById.values()])[0];
  }

  protected override compatibilityAwardForLot(
    award: DevelopmentAward,
    lot: Lot,
  ): DevelopmentAward {
    if (award.lotId === lot.id) return award;
    if (!award.physicalCandidateId || !this.cadastre.getParcel(award.lotId))
      return award;
    const definition = getBuildingDefinition(award.definitionId);
    if (definition.zone !== lot.zone)
      throw new Error(
        `canonical award zone does not match compatibility lot: ${award.lotId}`,
      );
    const completionTick = this.clock.tick + definition.constructionTicks;
    return Object.freeze({
      ...award,
      lotId: lot.id,
      buildingId: `building:${lot.id}`,
      completionTick,
      releaseTick: completionTick + 100,
    });
  }

  runDesignStorm(event: DesignStormEvent): FloodResult {
    // The synchronous world owner validates and computes before publishing
    // diagnostics. A rejected model run cannot leave an unmatched start.
    const result = this.world.runDesignStorm(event);
    const started: FloodEventStartedPayload = {
      eventId: event.id,
      rainfallMm: event.rainfallMm,
      durationHours: event.durationHours,
    };
    this.kernel.events.append(this.clock.tick, {
      type: "FloodEventStarted",
      source: "world",
      payload: started,
    });
    const resolved: FloodEventResolvedPayload = {
      eventId: result.eventId,
      floodedCells: result.depthMeters.filter((depth) => depth > 0).length,
      balanceError: result.balanceError,
    };
    this.kernel.events.append(this.clock.tick, {
      type: "FloodEventResolved",
      source: "world",
      payload: resolved,
    });
    return result;
  }

  recordWorldMigrationDiagnostic(fromSaveVersion: number): void {
    if (!Number.isInteger(fromSaveVersion) || fromSaveVersion < 0)
      throw new Error(
        "migration source save version must be a non-negative integer",
      );
    const payload: WorldMigratedTo1RPayload = {
      fromSaveVersion,
      mode: "legacy-flat",
    };
    this.kernel.events.append(this.clock.tick, {
      type: "WorldMigratedTo1R",
      source: "world",
      payload,
    });
  }

  rebuildCadastreFromLegacyState(): void {
    this.cadastre.replaceSnapshot(
      this.parcelGeneration.rebuild(this.terrain, this.roads, this.zoning),
    );
    this.lots.rebuildFromCadastre(this.cadastre, legacyZoneForParcel);
    this.reconcileCanonicalBuildingProjection();
  }

  private compatibilityLotsForParcel(
    parcel: Parcel,
    lots: readonly Lot[],
  ): Lot[] {
    const polygon = this.cadastre.parcelPolygon(parcel.id);
    return lots
      .filter((lot) =>
        pointInPolygon(
          {
            x: (lot.x + 0.5) * LEGACY_CELL_SIZE_METERS,
            y: (lot.y + 0.5) * LEGACY_CELL_SIZE_METERS,
          },
          polygon,
        ),
      )
      .sort((left, right) => left.id.localeCompare(right.id));
  }

  private reconcileCanonicalBuildingProjection(): void {
    const canonical: BuildingV2[] = [];
    const existingBuildings = this.buildings
      .listV2()
      .sort((left, right) => left.id.localeCompare(right.id));
    const existingById = new Map(
      existingBuildings.map((building) => [building.id, building] as const),
    );
    const consumedExistingIds = new Set<string>();
    const parcels = [...this.cadastre.listParcels()].sort((left, right) =>
      left.id.localeCompare(right.id),
    );
    const legacyBuildings = this.buildings
      .list()
      .sort((left, right) => left.id.localeCompare(right.id));
    const compatibilityLots = this.lots.list();
    const primaryLotIdByParcel = new Map<string, string>();
    for (const parcel of parcels) {
      const primaryLot = this.compatibilityLotsForParcel(
        parcel,
        compatibilityLots,
      )[0];
      if (primaryLot) primaryLotIdByParcel.set(parcel.id, primaryLot.id);
    }
    const primaryAssignedParcels = new Set<string>();

    for (const building of legacyBuildings) {
      const center = {
        x: (building.x + 0.5) * LEGACY_CELL_SIZE_METERS,
        y: (building.y + 0.5) * LEGACY_CELL_SIZE_METERS,
      };
      const parcel = parcels.find((candidate) =>
        pointInPolygon(center, this.cadastre.parcelPolygon(candidate.id)),
      );
      if (!parcel) continue;
      const zone = legacyZoneForParcel(parcel);
      if (!zone) continue;
      const typology = typologyForLegacyDefinition(building.definitionId);
      const district = districtForLegacyZone(zone);
      const envelope = this.buildableEnvelopes.evaluate(
        parcel.id,
        this.cadastre,
        district,
      );
      const projection = projectLegacyBuildingCandidate(
        building,
        parcel,
        typology,
        envelope.frontageMeters,
      );
      const compliance = this.zoningCompliance.evaluate(projection, envelope);
      const preferredPrimary = primaryLotIdByParcel.get(parcel.id);
      const isPrimary =
        !primaryAssignedParcels.has(parcel.id) &&
        (building.lotId === preferredPrimary || preferredPrimary === undefined);
      const proposedCanonicalBuildingId = isPrimary
        ? `building:${parcel.id}`
        : `building:${parcel.id}:legacy:${building.lotId}`;
      if (isPrimary) primaryAssignedParcels.add(parcel.id);

      let existing = existingById.get(proposedCanonicalBuildingId);
      if (existing && consumedExistingIds.has(existing.id))
        existing = undefined;
      if (!existing) {
        existing = existingBuildings.find(
          (candidate) =>
            !consumedExistingIds.has(candidate.id) &&
            candidate.parcelIds.includes(parcel.id) &&
            candidate.typologyId === typology.id &&
            footprintsMatchWithinTolerance(
              candidate.footprint,
              projection.footprint,
            ),
        );
      }

      if (existing) {
        consumedExistingIds.add(existing.id);
        const legacyStatus =
          building.status === "occupied" ? "occupied" : "construction";
        const status =
          existing.status === "construction" && legacyStatus === "occupied"
            ? "occupied"
            : existing.status;
        canonical.push(Object.freeze({ ...existing, status }));
        continue;
      }

      canonical.push(
        Object.freeze({
          id: proposedCanonicalBuildingId,
          parcelIds: Object.freeze([parcel.id]),
          typologyId: typology.id,
          footprint: projection.footprint,
          grossFloorAreaM2: projection.grossFloorAreaM2,
          usableFloorAreaM2: projection.usableFloorAreaM2,
          heightMeters: projection.heightMeters,
          stories: projection.stories,
          realizedFAR: projection.realizedFAR,
          coverageRatio: projection.coverageRatio,
          floors: projection.floors,
          status: building.status === "occupied" ? "occupied" : "construction",
          yearBuilt: building.constructionStartedTick,
          ...(building.developerId
            ? { developerId: building.developerId }
            : {}),
          projectCost: building.projectCost ?? 0,
          entitlement: Object.freeze({
            approvalTick: building.constructionStartedTick,
            zoningDistrictId: district.id,
            approvedFAR: compliance.legal
              ? envelope.effectiveFAR
              : projection.realizedFAR,
            approvedHeightMeters: compliance.legal
              ? envelope.maxHeightMeters
              : projection.heightMeters,
            approvedUses: Object.freeze([
              ...(compliance.legal ? envelope.permittedUses : projection.uses),
            ]),
            ...(compliance.legal ? {} : { legalNonconforming: true }),
          }),
          lifecycle: NEW_BUILDING_LIFECYCLE,
        }),
      );
    }

    this.buildings.restoreV2(canonical);
  }
}

/** A building type's intensity: its legacy definition's, or by stories for a physical typology. */
function definitionIntensity(definitionId: string): BuildingIntensity {
  const legacy = BUILDING_DEFINITION_BY_ID[definitionId];
  if (legacy) return legacy.intensity;
  const stories = BUILDING_TYPOLOGY_BY_ID[definitionId]?.maxStories ?? 1;
  return stories >= 5 ? "high" : stories >= 3 ? "medium" : "low";
}
