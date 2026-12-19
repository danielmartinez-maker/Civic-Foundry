import { BUILDING_DEFINITIONS } from '../../data/buildings.ts';
import { SimulationCore as SimulationCoreBase } from './SimulationCoreBase.ts';
import type { Parcel } from '../../world/cadastre/CadastralTypes.ts';
import { LegacyCadastreRebuildService } from '../land/LegacyCadastreRebuildService.ts';
import type { CellCoord, ZoneType } from './types.ts';
import type { RoadType } from '../../data/roads.ts';
import { SERVICE_DEFINITIONS } from '../../data/services.ts';
import { deriveServiceDistrictReports, type ServiceDistrictReport } from '../services/ServiceAccessibilitySystem.ts';
import type { ServiceRenewalAssessment, ServiceRenewalAsset } from '../services/ServiceFacilitySystem.ts';
import { HOUSEHOLD_RULES, LIFE_CYCLE_RULES, REAL_ESTATE_RULES } from '../../data/economy.ts';
import { WASTEWATER_RULES, WATER_SUPPLY_RULES } from '../../data/utilities.ts';
import {
  captureAuthoritativeTransactionCheckpoint,
  restoreAuthoritativeTransactionCheckpoint,
} from './AuthoritativeTransactionCheckpoint.ts';
import type { Building } from '../buildings/BuildingSystem.ts';
import type { BuildingTypology, BuildingV2, BuildingV2Status } from '../buildings/BuildingTypes.ts';
import { conditionRentFactor, requiredMaintenanceCost } from '../buildings/BuildingLifecycleSystem.ts';
import { RENOVATION_SCOPES, type RenovationEvaluation, type RenovationMarketContext, type RenovationProposal, type RenovationScope } from '../buildings/RenovationSystem.ts';
import { ZONE_BASE_LAND_VALUE } from '../development/DevelopmentFeasibilitySystem.ts';
import type { DevelopmentParcelContext } from '../development/DevelopmentTypes.ts';
import type { HighestBestUseResult } from '../development/HighestBestUseSystem.ts';
import type { SiteAssemblyCandidate, SiteAssemblyEnvelopeResolution } from '../development/SiteAssemblySystem.ts';
import type { CadastralRuntimeMutationResult } from '../land/CadastralRuntimeMutationService.ts';
import { districtForLegacyZone } from '../zoning/ZoningDistrictCatalog.ts';
import type { UseType } from '../zoning/ZoningTypes.ts';
import { BUILDING_TYPOLOGIES, BUILDING_TYPOLOGY_BY_ID, getBuildingTypology } from '../../data/buildingTypologies.ts';
import { getBuildingDefinition } from '../../data/buildings.ts';
import { CadastralGraph } from '../../world/cadastre/CadastralGraph.ts';
import { CadastralMutationSystem } from '../../world/cadastre/CadastralMutationSystem.ts';
import { LEGACY_CELL_SIZE_METERS, pointInPolygon } from '../../world/cadastre/Geometry.ts';
import type { Lot } from '../../world/lots/LotSystem.ts';
import { validateHouseholdsAgainstHousing } from '../population/PopulationSystem.ts';
import type { TerrainSculptRequest, TerrainSculptQuote } from '../../world/foundation/WorldFoundation.ts';

export { withSimulationCoreHydrationOverride } from './SimulationCoreBase.ts';
export type { SimulationCoreOptions } from './SimulationCoreBase.ts';

export type ServiceRenewalQuote = ServiceRenewalAssessment & Readonly<{ affordable: boolean }>;
type ServiceRenewalResult =
  | Readonly<{ ok: true; cost: number; reason?: never }>
  | Readonly<{ ok: false; cost: number; reason: 'asset unavailable' | 'renewal not needed' | 'quote changed' | 'insufficient funds' }>;

function sameServiceRenewalImpact(a: ServiceRenewalQuote['before'], b: ServiceRenewalQuote['before']): boolean {
  return a.effectiveCapacity === b.effectiveCapacity && a.vehiclesInService === b.vehiclesInService && a.recoveryTicks === b.recoveryTicks;
}


const rebuildServices = new WeakMap<SimulationCoreBase, LegacyCadastreRebuildService>();

class ProtectedCanonicalParcelMutationError extends Error {
  constructor() {
    super('legacy land edit would change protected canonical parcel topology');
    this.name = 'ProtectedCanonicalParcelMutationError';
  }
}

function legacyZoneForParcel(parcel: Parcel): ZoneType | undefined {
  const zone = parcel.zoningDistrictId;
  return zone === 'residential' || zone === 'commercial' || zone === 'industrial' ? zone : undefined;
}

function rebuildServiceFor(core: SimulationCoreBase): LegacyCadastreRebuildService {
  let service = rebuildServices.get(core);
  if (!service) {
    service = new LegacyCadastreRebuildService({
      cadastre: core.cadastre,
      lots: core.lots,
      zoning: core.zoning,
      buildings: core.buildings,
      propertyMarket: core.propertyMarket,
      legacyZoneResolver: legacyZoneForParcel,
    });
    rebuildServices.set(core, service);
  }
  return service;
}

function reconcileCanonicalBuildingProjection(core: SimulationCoreBase): void {
  // Compatibility bridge for the PR #104 extraction: this is the existing canonical
  // reconciliation algorithm, still TypeScript-private on the extracted base class.
  const target = core as unknown as { reconcileCanonicalBuildingProjection: () => void };
  target.reconcileCanonicalBuildingProjection();
}

export class SimulationCore extends SimulationCoreBase {
  private readonly urbanFabricLoop: UrbanFabricLiveLoop;

  quoteTerrainSculpt(request: TerrainSculptRequest): TerrainSculptQuote & Readonly<{ affordable: boolean }> {
    const quote = this.world.quoteTerrainSculpt(request);
    const reject = (reason: string) => Object.freeze({ ...quote, ok: false, reason, affordable: false });
    if (!quote.ok) return reject(quote.reason ?? 'invalid earthworks');
    const facilities = this.utilities.listFacilities();
    const polygons = [...this.cadastre.listParcels().map(parcel => this.cadastre.parcelPolygon(parcel.id)), ...this.buildings.listV2().map(building => building.footprint)];
    for (const { x, y } of quote.impacts) {
      if (this.roads.has(x, y) || this.buildings.getAt(x, y) || this.services.getAt(x, y) || this.transit.getStopAt(x, y) || this.transitFleet.getDepotAt(x, y) || facilities.some(facility => facility.x === x && facility.y === y)) return reject('infrastructure or buildings occupy the work area or its grade neighbors');
      for (const polygon of polygons) {
        let minX = Infinity, minY = Infinity, maxX = -Infinity, maxY = -Infinity;
        for (const point of polygon) { minX = Math.min(minX, point.x); minY = Math.min(minY, point.y); maxX = Math.max(maxX, point.x); maxY = Math.max(maxY, point.y); }
        const left = x * LEGACY_CELL_SIZE_METERS, top = y * LEGACY_CELL_SIZE_METERS;
        if (left < maxX && left + LEGACY_CELL_SIZE_METERS > minX && top < maxY && top + LEGACY_CELL_SIZE_METERS > minY) return reject('legal parcel or canonical building occupies the work area');
      }
    }
    return Object.freeze({ ...quote, affordable: quote.cost <= this.treasury.balance });
  }
  sculptTerrain(request: TerrainSculptRequest, expected: Readonly<{ revision: number; cost: number }>): Readonly<{ ok: boolean; cost: number; reason?: string }> {
    const quote = this.quoteTerrainSculpt(request);
    if (!quote.ok) return { ok: false, cost: 0, reason: quote.reason ?? 'earthworks unavailable' };
    if (!expected || expected.revision !== quote.revision || expected.cost !== quote.cost) return { ok: false, cost: 0, reason: 'earthworks quote changed' };
    if (!quote.affordable) return { ok: false, cost: 0, reason: 'insufficient funds' };
    const checkpoint = captureAuthoritativeTransactionCheckpoint(this);
    try {
      if (!this.treasury.tryDebit(quote.cost, 'Terrain earthworks')) return { ok: false, cost: 0, reason: 'insufficient funds' };
      const result = this.world.sculptTerrain(request);
      if (!result.ok) throw new Error(result.reason ?? 'terrain edit rejected after validation');
      this.terrain.replaceStateFrom(this.world.legacyTerrain());
      return { ok: true, cost: quote.cost };
    } catch (error) { restoreAuthoritativeTransactionCheckpoint(this, checkpoint); throw error; }
  }

  constructor(...args: ConstructorParameters<typeof SimulationCoreBase>) {
    super(...args);
    this.tripGeneration.setDemandWeightMode('exact');
    this.kernel.registerTransactionParticipant({
      id: 'civic-foundry-authoritative-state',
      snapshot: () => captureAuthoritativeTransactionCheckpoint(this),
      restore: (snapshot) => restoreAuthoritativeTransactionCheckpoint(this, snapshot),
    });
    this.urbanFabricLoop = new UrbanFabricLiveLoop({
      core: this,
      reconcile: () => reconcileCanonicalBuildingProjection(this),
      marketContextForLot: (lot) => this.developmentContextForLot(lot),
    });
    this.registerUrbanFabricSystems();
  }

  /** New-game setup only. Save hydration always supplies its own world and roads. */
  static createStarterCity(): SimulationCore {
    return SimulationCore.createRoadGrid(250_000);
  }

  /** A second new-game scenario. Existing sites predate the first simulation tick. */
  static createLivingCity(): SimulationCore {
    const core = SimulationCore.createRoadGrid(500_000);
    for (const [type, x] of [
      ['power', 49], ['water', 51], ['landfill', 53], ['power', 57],
      ['water', 59], ['landfill', 61], ['power', 63], ['water', 50],
    ] as const) {
      const result = core.placeUtility(type, x, 30);
      if (!result.ok) throw new Error(`Cannot place ${type}: ${result.reason}`);
    }
    // Leave gaps between sites for stops and municipal facilities.
    for (const y of [32, 35, 37, 40, 42]) {
      for (const x of [49, 51, 53, 55, 57, 59, 61, 63]) {
        const zone = x % 4 === 1 ? 'residential' : y <= 35 ? 'commercial' : 'industrial';
        if (!core.paintZone([{ x, y }], zone).painted)
          throw new Error(`Cannot zone populated site at ${x},${y}`);
      }
    }
    // Reconcile the same lot, parcel and household projections used at load.
    core.buildings.restore(core.lots.list().map(({ id, x, y, zone }) => ({
      id: `building:${id}`, lotId: id, x, y, zone,
      definitionId: BUILDING_DEFINITIONS[zone].id, status: 'occupied',
      constructionStartedTick: 0, completionTick: 0,
    })));
    core.rebuildCadastreFromLegacyState();
    core.population.restore(160);
    core.restoreHousingState();
    for (const [type, x] of [['fire_station', 50], ['clinic', 60], ['elementary_school', 54]] as const) {
      const result = core.placeServiceFacility(type, x, 42);
      if (!result.ok) throw new Error(`Cannot place ${type}: ${result.reason}`);
    }
    const stops = [50, 54, 58, 62].map(x => {
      const stop = core.transit.placeStop('surface_stop', x, 35, core.treasury);
      if (!stop.ok || !stop.id) throw new Error(`Cannot place bus stop: ${stop.reason}`);
      return stop.id;
    });
    const line = core.transit.createLine('bus', 'Market Street');
    if (!core.setTransitLineStops(line, stops).ok || !core.transit.setEnabled(line, true))
      throw new Error('Cannot start Market Street service');
    // Let the ordinary scheduler generate the opening commute and shopping trips.
    core.step(110);
    return core;
  }

  private static createRoadGrid(funds: number): SimulationCore {
    const width = 120;
    const height = 72;
    const core = new SimulationCore({
      width,
      height,
      seed: 42,
      startingFunds: funds,
      worldConfig: { preset: "coastal_lowland" },
    });
    const spineX = 56;
    const mainStreetY = 36;
    const line = (
      x: number,
      y: number,
      length: number,
      vertical = false,
    ): CellCoord[] =>
      Array.from({ length }, (_, i) =>
        vertical ? { x, y: y + i } : { x: x + i, y },
      );
    const roads: ReadonlyArray<readonly [RoadType, readonly CellCoord[]]> = [
      ["arterial", line(spineX, 0, height, true)],
      ["collector", line(44, mainStreetY, 26)],
      ["local", line(48, 31, 17)],
      ["local", line(48, 41, 17)],
      ["local", line(48, 31, 11, true)],
      ["local", line(64, 31, 11, true)],
    ];
    for (const [type, path] of roads) {
      const result = core.buildRoad(path, type);
      if (!result.ok)
        throw new Error(
          `Starter ${type} road could not be placed: ${result.reason}`,
        );
    }
    // Existing construction transactions are retained; the starter grant pays
    // their actual terrain-adjusted cost, leaving the existing player budget.
    core.treasury.credit(
      funds - core.treasury.balance,
      "Regional starter roads grant",
    );
    core.refreshTransportationGraph();
    core.economyDomain.trade.rebuildGateways(
      core.transportationGraph,
      width,
      height,
    );
    return core;
  }

  /** Non-persisted diagnostics of the live Urban Fabric passes (see `UrbanFabricLiveSnapshot`). */
  get urbanFabricLive(): UrbanFabricLiveSnapshot {
    return this.urbanFabricLoop.snapshot();
  }

  /** Live site-assembly candidates for a held seed parcel, ranked by net assembly uplift. */
  siteAssemblyCandidates(seedParcelId: string): readonly SiteAssemblyCandidate[] {
    return this.urbanFabricLoop.siteAssemblyCandidates(seedParcelId);
  }

  /**
   * Executes a site-assembly candidate through property acquisition plus the cadastral
   * runtime mutation boundary. The live tick evaluates assembly but does not call this
   * automatically; see docs/wiki/Known-Issues-and-Technical-Debt.md.
   */
  executeSiteAssembly(candidate: SiteAssemblyCandidate): UrbanFabricSiteAssemblyResult {
    const checkpoint = captureAuthoritativeTransactionCheckpoint(this);
    try {
      const result = this.urbanFabricLoop.executeSiteAssembly(candidate, this.clock.tick);
      // The assembly merged parcels between ticks; households follow any
      // placement change in the same call, inside this checkpoint.
      if (result.committed) this.reconcileHouseholds();
      return result;
    } catch (error) {
      restoreAuthoritativeTransactionCheckpoint(this, checkpoint);
      throw error;
    }
  }

  private registerUrbanFabricSystems(): void {
    this.kernel.registerSystem({
      id: 'urban-fabric.renovation',
      reads: ['legacy-v7-city'],
      writes: ['urban-fabric.buildings'],
      cadence: { every: URBAN_FABRIC_RENOVATION_CADENCE },
      after: ['legacy-v7-city'],
      execute: ({ tick }) => this.urbanFabricLoop.advanceRenovations(tick),
    });
    this.kernel.registerSystem({
      id: 'urban-fabric.lifecycle',
      reads: ['legacy-v7-city'],
      writes: ['urban-fabric.buildings'],
      cadence: { every: URBAN_FABRIC_LIFECYCLE_CADENCE },
      after: ['urban-fabric.renovation'],
      execute: ({ tick }) => this.urbanFabricLoop.advanceLifecycle(tick),
    });
    this.kernel.registerSystem({
      id: 'urban-fabric.market',
      reads: ['legacy-v7-city'],
      writes: ['urban-fabric.buildings', 'urban-fabric.property'],
      cadence: { every: URBAN_FABRIC_MARKET_CADENCE },
      after: ['urban-fabric.lifecycle'],
      execute: ({ tick }) => this.urbanFabricLoop.advanceMarket(tick),
    });
    this.kernel.registerSystem({
      id: 'real-estate.registry',
      reads: ['legacy-v7-city', 'urban-fabric.property'],
      writes: ['real-estate.ledger'],
      cadence: { every: REAL_ESTATE_RULES.cadenceTicks },
      after: ['urban-fabric.market'],
      execute: () => this.advanceRealEstate(),
    });
    this.kernel.invariants.register({
      id: 'real-estate-units-and-ledger',
      cadence: { every: REAL_ESTATE_RULES.cadenceTicks },
      check: () => this.assertRealEstate(),
    });
    this.kernel.registerSystem({
      id: 'households.registry',
      reads: ['legacy-v7-city'],
      writes: ['households'],
      cadence: { every: 1 },
      after: ['legacy-v7-city'],
      execute: () => this.reconcileHouseholds(),
    });
    this.kernel.registerSystem({
      id: 'households.finance',
      reads: ['legacy-v7-city'],
      writes: ['households'],
      cadence: { every: HOUSEHOLD_RULES.cadenceTicks },
      after: ['households.registry', 'real-estate.registry'],
      execute: () => this.settleHouseholds(),
    });
    this.kernel.registerSystem({
      id: 'households.life-cycle',
      reads: ['legacy-v7-city'],
      writes: ['households'],
      cadence: { every: LIFE_CYCLE_RULES.cadenceTicks },
      after: ['households.finance'],
      execute: () => this.advanceLifeCycle(),
    });
    this.kernel.registerSystem({
      id: 'water-supply',
      reads: ['legacy-v7-city'],
      writes: ['water-supply'],
      cadence: { every: WATER_SUPPLY_RULES.passIntervalTicks },
      after: ['legacy-v7-city'],
      execute: ({ tick }) => this.advanceWaterSupply(tick),
    });
    this.kernel.registerSystem({
      id: 'wastewater',
      reads: ['water-supply'],
      writes: ['wastewater'],
      cadence: { every: WASTEWATER_RULES.passIntervalTicks },
      after: ['water-supply'],
      execute: ({ tick }) => this.advanceWastewater(tick),
    });
    this.kernel.invariants.register({
      id: 'crossing-priority-junctions',
      cadence: { every: 1 },
      check: () => {
        for (const window of this.mobility.crossingWindows())
          if (window.end <= this.clock.tick || this.transportationGraph.outgoingEdges(window.node).length < 3)
            throw new Error('stale crossing priority');
      },
    });
    this.kernel.invariants.register({
      id: 'households-match-housing',
      cadence: { every: HOUSEHOLD_RULES.cadenceTicks },
      check: () => this.assertHouseholds(),
    });
    this.kernel.invariants.register({
      id: 'urban-fabric-live-references',
      cadence: { every: URBAN_FABRIC_LIFECYCLE_CADENCE },
      check: () => this.assertUrbanFabricReferences(),
    });
  }

  /** 8 acceptance: household cohorts account for every placed resident, per building, and housed plus unplaced residents equal the population. */
  private assertHouseholds(): void {
    const housing = this.housingRelocation.snapshotState();
    validateHouseholdsAgainstHousing({
      allocations: housing.allocations,
      cohorts: this.households.snapshot().cohorts,
      population: this.population.population,
      unplacedResidents: housing.unplaced.reduce((sum, item) => sum + item.residents, 0),
    });
  }

  /** 7R acceptance: every unit has exactly one state and the property ledger balances. */
  private assertRealEstate(): void {
    for (const stock of this.residentialUnitStock()) {
      const total = Object.values(stock.states).reduce((sum, count) => sum + count, 0);
      if (total !== stock.units || Object.values(stock.states).some((count) => !Number.isInteger(count) || count < 0)) throw new Error(`residential units of ${stock.buildingId} are not each in exactly one state`);
    }
    if (this.realEstate.ledgerTotalCents() !== 0) throw new Error('real estate ledger does not balance');
    // Construction debt is a separate persisted sub-account from general ledger debt
    // (which also carries property purchase shortfalls and financed redevelopment
    // assistance, and is what sale and rent proceeds repay). It must therefore equal,
    // exactly and with no tolerance, the posted balances of the developer's open
    // projects: draws and capitalized interest post to it alone, and only closing a
    // project repays it, by exactly what was posted to that project.
    const postedByDeveloper = new Map<string, number>();
    for (const project of this.developmentFinance.snapshot().projects)
      postedByDeveloper.set(project.developerId, (postedByDeveloper.get(project.developerId) ?? 0) + project.postedDrawCents + project.postedInterestCents);
    for (const owner of this.realEstate.snapshot().owners) {
      const posted = postedByDeveloper.get(owner.ownerId) ?? 0;
      if (owner.constructionDebtCents !== posted) throw new Error(`developer ${owner.ownerId} construction debt ${owner.constructionDebtCents} cents does not equal posted construction balances ${posted} cents`);
    }
    for (const [developerId, posted] of postedByDeveloper) {
      const constructionDebt = this.realEstate.ownerView(developerId)?.constructionDebtCents ?? 0;
      if (constructionDebt !== posted) throw new Error(`developer ${developerId} construction debt ${constructionDebt} cents does not equal posted construction balances ${posted} cents`);
    }
  }

  private assertUrbanFabricReferences(): void {
    for (const building of this.buildings.listV2()) {
      for (const parcelId of building.parcelIds) {
        if (!this.cadastre.getParcel(parcelId)) throw new Error(`canonical building ${building.id} references missing parcel ${parcelId}`);
      }
      const lifecycle = building.lifecycle;
      for (const value of [lifecycle.condition, lifecycle.structuralCondition, lifecycle.systemsCondition, lifecycle.exteriorCondition, lifecycle.distressScore]) {
        if (!Number.isFinite(value) || value < 0 || value > 100) throw new Error(`canonical building ${building.id} has an out-of-range lifecycle score`);
      }
      if (!Number.isFinite(lifecycle.maintenanceBacklog) || lifecycle.maintenanceBacklog < 0) throw new Error(`canonical building ${building.id} has an invalid maintenance backlog`);
    }
    for (const holding of this.propertyMarket.snapshot().holdings) {
      if (!this.cadastre.getParcel(holding.parcelId)) throw new Error(`property holding references missing parcel ${holding.parcelId}`);
    }
  }

  override buildRoad(cells: readonly CellCoord[], type: RoadType) {
    const checkpoint = captureAuthoritativeTransactionCheckpoint(this);
    try {
      return super.buildRoad(cells, type);
    } catch (error) {
      restoreAuthoritativeTransactionCheckpoint(this, checkpoint);
      if (error instanceof ProtectedCanonicalParcelMutationError) {
        return { ok: false, cost: 0, reason: error.message };
      }
      throw error;
    }
  }

  setTransitLineStops(lineId: string, stopIds: readonly string[]) {
    const checkpoint = captureAuthoritativeTransactionCheckpoint(this);
    try {
      return this.transit.setLineStops(lineId, stopIds);
    } catch (error) {
      restoreAuthoritativeTransactionCheckpoint(this, checkpoint);
      throw error;
    }
  }

  override paintZone(cells: readonly CellCoord[], zone: ZoneType): { painted: number } {
    const checkpoint = captureAuthoritativeTransactionCheckpoint(this);
    try {
      return super.paintZone(cells, zone);
    } catch (error) {
      restoreAuthoritativeTransactionCheckpoint(this, checkpoint);
      if (error instanceof ProtectedCanonicalParcelMutationError) return { painted: 0 };
      throw error;
    }
  }

  override resurfaceRoadAt(x: number, y: number): { ok: boolean; cost: number; reason?: string } {
    const checkpoint = captureAuthoritativeTransactionCheckpoint(this);
    try {
      return super.resurfaceRoadAt(x, y);
    } catch (error) {
      restoreAuthoritativeTransactionCheckpoint(this, checkpoint);
      throw error;
    }
  }

  /** Derived only on demand from geography, the latest service pass and dispatch. */
  serviceDistrictReports(): readonly ServiceDistrictReport[] {
    return deriveServiceDistrictReports({
      districtIds: this.world.geography
        .list("district")
        .map((district) => district.id),
      districtAt: (x, y) => this.serviceDistrictIdAt(x, y),
      buildings: this.buildings.occupied(),
      facilities: this.services.listFacilities().map((facility) => {
        const { staff, effectiveCapacity } = this.civicInstitutions.view(facility);
        return { ...facility, staff, effectiveCapacity };
      }),
      activeJobs: this.serviceDispatch.listActiveJobs(),
      demand: this.serviceDemandSnapshot.perBuilding,
      access: this.serviceAccessByBuilding,
    });
  }

  /** On-demand city capital needs. No quote reserves money or schedules work. */
  serviceProcurementQueue(districtId?: string) {
    const candidates = this.services.listFacilities().flatMap((facility) => {
      if (districtId !== undefined && this.serviceDistrictIdAt(facility.x, facility.y) !== districtId) return [];
      return (["building", "fleet"] as const).flatMap((asset) => {
        const quote = this.facilityRenewalQuote(facility.id, asset);
        if (!quote?.eligible) return [];
        const { before, after } = quote;
        const operationalBenefit =
          after.effectiveCapacity > before.effectiveCapacity ||
          after.vehiclesInService > before.vehiclesInService ||
          (after.vehiclesInService > 0 && after.recoveryTicks < before.recoveryTicks);
        return [Object.freeze({
          facility: Object.freeze(facility),
          label: SERVICE_DEFINITIONS[facility.type].label,
          quote,
          operationalBenefit,
        })];
      });
    });
    // Compare condition, not unlike units of service capacity.
    candidates.sort((left, right) =>
      left.quote.condition - right.quote.condition ||
      left.quote.facilityId.localeCompare(right.quote.facilityId) ||
      left.quote.asset.localeCompare(right.quote.asset),
    );
    return Object.freeze({ total: candidates.length, items: Object.freeze(candidates.slice(0, 12)) });
  }

  landfillDecommissionReadiness(id: string): { ok: boolean; reason?: string } {
    const source = this.services.getFacility(id);
    if (source?.type !== "landfill")
      return { ok: false, reason: "Landfill unavailable." };
    const waste = this.civicInstitutions.wasteView(source);
    if (waste.intake > 0 || waste.residue > 0 || waste.landfillUsed > 0)
      return {
        ok: false,
        reason: "Queued or buried waste must remain on site.",
      };
    const vehicles = this.serviceVehicles
      .listVehicles()
      .filter((v) => v.facilityId === id);
    const vehicleIds = new Set(vehicles.map((v) => v.id));
    if (
      vehicles.some(
        (v) =>
          v.currentJobId !== null ||
          (v.state !== "idle" && v.state !== "unavailable"),
      )
    )
      return {
        ok: false,
        reason: "A landfill vehicle has not returned to idle service.",
      };
    if (this.serviceDispatch.referencesFacility(id, vehicleIds))
      return {
        ok: false,
        reason:
          "A current or retained service job still references this landfill.",
      };

    const graph = this.transportationGraph;
    const frontage = (x: number, y: number) =>
      [
        [x - 1, y],
        [x, y - 1],
        [x, y + 1],
        [x + 1, y],
      ].flatMap(([cx, cy]) =>
        cx === undefined || cy === undefined
          ? []
          : [graph.findNodeAt(cx, cy)?.id].filter(
              (node): node is string => node !== undefined,
            ),
      );
    const starts = frontage(source.x, source.y);
    // The processing-rate coefficient is identical for all landfills.
    const current = this.services.effectiveCapacity(source.id);
    let replacement = 0;
    for (const site of this.services.listFacilities()) {
      if (site.id === id || site.type !== "landfill") continue;
      const buffer = this.civicInstitutions.wasteView(site);
      const throughput = this.services.effectiveCapacity(site.id);
      if (
        throughput <= 0 ||
        this.services.activeVehicleCount(site.id) <= 0 ||
        buffer.landfillVolume -
          buffer.landfillUsed -
          buffer.intake -
          buffer.residue <=
          0
      )
        continue;
      const ends = frontage(site.x, site.y);
      if (
        !starts.some((from) =>
          ends.some(
            (to) =>
              this.pathfinding.findRoute(graph, from, to) &&
              this.pathfinding.findRoute(graph, to, from),
          ),
        )
      )
        continue;
      replacement += throughput;
    }
    if (replacement <= 0 || replacement + 1e-9 < current)
      return {
        ok: false,
        reason:
          "Reachable staffed replacement landfill throughput is insufficient.",
      };
    return { ok: true };
  }

  decommissionEmptyLandfill(id: string): { ok: boolean; reason?: string } {
    const readiness = this.landfillDecommissionReadiness(id);
    if (!readiness.ok) return readiness;
    const checkpoint = captureAuthoritativeTransactionCheckpoint(this);
    try {
      if (!this.services.removeLandfill(id))
        return { ok: false, reason: "Landfill unavailable." };
      this.civicInstitutions.syncFacilities();
      this.serviceVehicles.retireIdleFacility(id);
      return { ok: true };
    } catch (error) {
      restoreAuthoritativeTransactionCheckpoint(this, checkpoint);
      throw error;
    }
  }

  facilityRenewalQuote(facilityId: string, asset: ServiceRenewalAsset): ServiceRenewalQuote | null {
    const assessment = this.civicInstitutions.assessRenewal(facilityId, asset);
    return assessment && Object.freeze({...assessment, affordable: this.treasury.balance >= assessment.cost});
  }

  /** Synchronous typed player command: authorize the inspected quote, then debit and renew atomically. */
  renewServiceFacilityAsset(expected: ServiceRenewalQuote): ServiceRenewalResult {
    const quote = this.facilityRenewalQuote(expected.facilityId, expected.asset);
    const facility = this.services.getFacility(expected.facilityId);
    if (!quote || !facility) return {ok: false, cost: 0, reason: 'asset unavailable'};
    if (!quote.eligible) return {ok: false, cost: 0, reason: 'renewal not needed'};
    if (quote.condition !== expected.condition ||
        quote.cost !== expected.cost ||
        !sameServiceRenewalImpact(quote.before, expected.before) ||
        !sameServiceRenewalImpact(quote.after, expected.after)) {
      return {ok: false, cost: quote.cost, reason: 'quote changed'};
    }
    if (!quote.affordable) return {ok: false, cost: quote.cost, reason: 'insufficient funds'};
    const label = SERVICE_DEFINITIONS[facility.type].label;
    const reason = quote.asset === 'building' ? `Overhaul ${label} building` : `Replace ${label} fleet`;
    const checkpoint = captureAuthoritativeTransactionCheckpoint(this);
    try {
      if (!this.treasury.tryDebit(quote.cost, reason)) return {ok: false, cost: quote.cost, reason: 'insufficient funds'};
      this.civicInstitutions.renewAsset(facility.id, quote.asset);
      if (quote.asset === 'fleet') this.serviceVehicles.syncFacilityAvailability(facility.id, this.services);
      return {ok: true, cost: quote.cost};
    } catch (error) {
      restoreAuthoritativeTransactionCheckpoint(this, checkpoint);
      throw error;
    }
  }

  override bulldozeAt(x: number, y: number): { ok: boolean; kind?: 'road' | 'building' | 'zone'; reason?: string } {
    const checkpoint = captureAuthoritativeTransactionCheckpoint(this);
    try {
      const result = super.bulldozeAt(x, y);
      if (result.ok && result.kind === 'building') this.urbanFabricLoop.releaseOrphanedHoldings();
      return result;
    } catch (error) {
      restoreAuthoritativeTransactionCheckpoint(this, checkpoint);
      if (error instanceof ProtectedCanonicalParcelMutationError) return { ok: false, reason: error.message };
      throw error;
    }
  }

  override rebuildCadastreFromLegacyState(): void {
    const candidate = this.parcelGeneration.rebuild(this.terrain, this.roads, this.zoning);
    const result = rebuildServiceFor(this).rebuild(candidate, this.clock.tick);
    if (!result.committed) throw new ProtectedCanonicalParcelMutationError();
    reconcileCanonicalBuildingProjection(this);
  }
}

/** Kernel cadence (ticks) of the Urban Fabric renovation/adaptive-reuse project advance. */
export const URBAN_FABRIC_RENOVATION_CADENCE = 10;
/** Kernel cadence (ticks) of canonical building aging, maintenance, vacancy, and distress. */
export const URBAN_FABRIC_LIFECYCLE_CADENCE = 50;
/** Kernel cadence (ticks, one simulated year) of property, highest-and-best-use, and assembly analysis. */
export const URBAN_FABRIC_MARKET_CADENCE = 250;

const URBAN_FABRIC_HURDLE_RATE = 0.10;
const URBAN_FABRIC_SOFT_COST_RATIO = 0.15;
const URBAN_FABRIC_DEMOLITION_COST_SHARE = 0.08;
const LEGACY_CELL_AREA_M2 = LEGACY_CELL_SIZE_METERS * LEGACY_CELL_SIZE_METERS;
const AGING_STATUSES: ReadonlySet<BuildingV2Status> = new Set(['occupied', 'vacant', 'abandoned']);
const RENOVATION_ORDER: readonly RenovationScope[] = Object.freeze(['light', 'major', 'gut']);
const RENOVATION_RISK: Readonly<Record<RenovationScope, number>> = Object.freeze({ light: 0.10, major: 0.18, gut: 0.25 });

export type UrbanFabricHighestBestUse = HighestBestUseResult & Readonly<{ buildingId: string }>;

/**
 * Non-persisted diagnostics of the live Urban Fabric loop. Every decision these
 * passes make is committed to Save V9 state (`buildingsV2` lifecycle/project,
 * `propertyMarket` holdings); this snapshot only explains the latest passes and is
 * empty again after hydration until the next pass runs.
 */
export type UrbanFabricLiveSnapshot = Readonly<{
  lastRenovationTick: number | null;
  lastLifecycleTick: number | null;
  lastMarketTick: number | null;
  agedBuildings: number;
  renovationsStarted: number;
  conversionsStarted: number;
  renovationsCompleted: number;
  holdingsRegistered: number;
  holdingsReleased: number;
  holdingsRevalued: number;
  assemblyCandidates: number;
  highestBestUse: readonly UrbanFabricHighestBestUse[];
}>;

export type UrbanFabricSiteAssemblyResult = Readonly<{
  committed: boolean;
  rejectionReasons: readonly string[];
  mutation?: CadastralRuntimeMutationResult;
}>;

type MarketContext = Pick<DevelopmentParcelContext, 'marketRentMultiplier' | 'marketVacancyRate' | 'landValueMultiplier' | 'marketInterestRate' | 'constructionCostIndex'>;

type CanonicalOccupancy = Readonly<{
  occupancyRatio: number;
  relocationComplete: boolean;
  lot?: Lot;
}>;

type UrbanFabricLiveLoopDependencies = Readonly<{
  core: SimulationCore;
  reconcile: () => void;
  marketContextForLot: (lot: Lot) => DevelopmentParcelContext;
}>;

type MutableLiveSnapshot = { -readonly [K in keyof UrbanFabricLiveSnapshot]: UrbanFabricLiveSnapshot[K] };

/**
 * Drives the Urban Fabric lifecycle, renovation/adaptive reuse, property-market,
 * highest-and-best-use, and site-assembly systems from the deterministic kernel tick.
 *
 * Determinism: every pass iterates canonical IDs in ordinal order and is a pure
 * function of authoritative state, so no random stream is drawn. Kernel random
 * streams are not part of Save V9; drawing from one here would make save → load →
 * continue diverge.
 *
 * Authority: canonical buildings are written through `BuildingSystem.restoreV2`,
 * holdings through `PropertyMarketSystem`, and any legal-land change through
 * `CadastralRuntimeMutationService`. The passes execute inside kernel systems, so
 * the kernel's authoritative transaction checkpoint rolls them back on failure.
 */
class UrbanFabricLiveLoop {
  private readonly deps: UrbanFabricLiveLoopDependencies;
  private readonly state: MutableLiveSnapshot = {
    lastRenovationTick: null,
    lastLifecycleTick: null,
    lastMarketTick: null,
    agedBuildings: 0,
    renovationsStarted: 0,
    conversionsStarted: 0,
    renovationsCompleted: 0,
    holdingsRegistered: 0,
    holdingsReleased: 0,
    holdingsRevalued: 0,
    assemblyCandidates: 0,
    highestBestUse: Object.freeze([]),
  };

  constructor(deps: UrbanFabricLiveLoopDependencies) {
    this.deps = deps;
  }

  snapshot(): UrbanFabricLiveSnapshot {
    return Object.freeze({ ...this.state });
  }

  /** Advances active renovation / adaptive-reuse projects to progress or completion. */
  advanceRenovations(tick: number): void {
    const { buildings, renovation } = this.deps.core;
    const current = buildings.listV2();
    let changed = false;
    const next = current.map((building) => {
      if (building.status !== 'renovation') return building;
      const advanced = renovation.tick(building, tick);
      if (advanced === building) return building;
      changed = true;
      if (advanced.status !== 'renovation') this.state.renovationsCompleted += 1;
      return advanced;
    });
    if (changed) buildings.restoreV2(next);
    this.state.lastRenovationTick = tick;
  }

  /** Ages every standing canonical building by one lifecycle cadence. */
  advanceLifecycle(tick: number): void {
    this.deps.reconcile();
    const { buildings, buildingLifecycle } = this.deps.core;
    const current = buildings.listV2();
    const occupancy = this.occupancyByCanonicalBuilding(current);
    const serviceStress = this.serviceStress();
    let aged = 0;
    const next = current.map((building) => {
      if (!AGING_STATUSES.has(building.status) || building.grossFloorAreaM2 <= 0) return building;
      const typology = getBuildingTypology(building.typologyId);
      const occupancyRatio = occupancy.get(building.id)?.occupancyRatio ?? 0;
      const fundingRatio = clamp(0.4 + 0.6 * occupancyRatio, 0, 1);
      const lifecycle = buildingLifecycle.tick(building, typology, {
        maintenanceSpend: requiredMaintenanceCost(building, typology) * fundingRatio,
        occupancyRatio,
        utilizationRatio: occupancyRatio,
        environmentalStress: this.environmentalStress(building),
        serviceStress,
        cadenceTicks: URBAN_FABRIC_LIFECYCLE_CADENCE,
      });
      aged += 1;
      return Object.freeze({ ...building, lifecycle });
    });
    if (aged > 0) buildings.restoreV2(next);
    this.state.agedBuildings = aged;
    this.state.lastLifecycleTick = tick;
  }

  /**
   * Annual market pass: establish/release/revalue property holdings, evaluate
   * highest-and-best-use for every stabilized canonical building, start feasible
   * renovations or adaptive reuse, and search site-assembly candidates.
   */
  advanceMarket(tick: number): void {
    this.deps.reconcile();
    const core = this.deps.core;
    const current = core.buildings.listV2();
    const occupancy = this.occupancyByCanonicalBuilding(current);
    this.syncHoldings(current, occupancy);

    const results: UrbanFabricHighestBestUse[] = [];
    let assemblyCandidates = 0;
    const next = current.map((building) => {
      if (building.status !== 'occupied' || (building.project && building.project.phase !== 'none')) return building;
      const tenancy = occupancy.get(building.id);
      const context = this.marketContextForBuilding(building, tenancy);
      if (!context) return building;
      const typology = getBuildingTypology(building.typologyId);
      const holdValue = assetValue(building, typology, context, building.lifecycle.condition, building.lifecycle.maintenanceBacklog);

      const renovation = this.bestRenovation(building, typology, context, holdValue, tenancy?.relocationComplete ?? false);
      const conversion = this.bestConversion(building, typology, context, holdValue, tenancy?.relocationComplete ?? false);
      const redevelopment = this.bestRedevelopment(tenancy?.lot);
      const assembly = this.bestAssembly(building, typology, context);
      if (assembly) assemblyCandidates += 1;

      const result = core.highestBestUse.evaluate({
        parcelIds: building.parcelIds,
        holdValue,
        buildingCondition: building.lifecycle.condition,
        developerHurdleRate: URBAN_FABRIC_HURDLE_RATE,
        renovationNetValue: renovation?.netValue ?? 0,
        renovationExpectedReturn: renovation ? unit(renovation.proposal.expectedReturn) : 0,
        renovationRiskScore: renovation?.risk ?? 1,
        conversionNetValue: conversion?.netValue ?? 0,
        conversionExpectedReturn: conversion ? unit(conversion.proposal.expectedReturn) : 0,
        conversionRiskScore: conversion?.risk ?? 1,
        redevelopmentNetValue: redevelopment?.netValue ?? 0,
        redevelopmentExpectedReturn: redevelopment?.expectedReturn ?? 0,
        redevelopmentRiskScore: redevelopment?.risk ?? 1,
        ...(assembly ? {
          assemblyNetValue: holdValue + assembly.netAssemblyUplift,
          assemblyExpectedReturn: unit(assembly.expectedReturn),
          assemblyRiskScore: unit(0.15 + 0.05 * assembly.addedParcelIds.length + typology.riskWeight * 0.2),
        } : {}),
      });
      results.push(Object.freeze({ ...result, buildingId: building.id }));

      if (result.bestStrategy === 'renovate' && renovation) {
        this.state.renovationsStarted += 1;
        return core.renovation.start(building, renovation.proposal, tick, tenancy?.relocationComplete ?? false);
      }
      if (result.bestStrategy === 'convert' && conversion) {
        this.state.conversionsStarted += 1;
        return core.renovation.start(building, conversion.proposal, tick, tenancy?.relocationComplete ?? false);
      }
      // 'redevelop' remains owned by the inherited redevelopment execution pipeline, and
      // an 'assemble' verdict is reported but not executed automatically (see
      // executeSiteAssembly) so legacy land edits are never locked out implicitly.
      return building;
    });
    core.buildings.restoreV2(next);
    this.state.highestBestUse = Object.freeze(results);
    this.state.assemblyCandidates = assemblyCandidates;
    this.state.lastMarketTick = tick;
  }

  /**
   * Releases deterministic original-owner holdings whose parcel no longer carries a
   * canonical building and has no transaction history. Called after demolition so a
   * cleared parcel does not stay protected against legacy re-zoning.
   */
  releaseOrphanedHoldings(): void {
    const { buildings, propertyMarket } = this.deps.core;
    const builtParcelIds = new Set(buildings.listV2().flatMap((building) => building.parcelIds));
    for (const holding of propertyMarket.snapshot().holdings) {
      if (holding.ownerId !== originalOwnerId(holding.parcelId)) continue;
      if (builtParcelIds.has(holding.parcelId) || propertyMarket.hasTransactionHistory(holding.parcelId)) continue;
      propertyMarket.releaseHolding(holding.parcelId);
      this.state.holdingsReleased += 1;
    }
  }

  /** Site-assembly candidates for a held seed parcel, using the live envelope economics. */
  siteAssemblyCandidates(seedParcelId: string): readonly SiteAssemblyCandidate[] {
    const core = this.deps.core;
    const seed = core.cadastre.getParcel(seedParcelId);
    if (!seed || core.propertyMarket.ownerOf(seedParcelId) === undefined) return Object.freeze([]);
    const seedBuilding = core.buildings.listV2().find((building) => building.parcelIds.includes(seedParcelId));
    const context = this.marketContextForParcel(seedParcelId);
    if (!context) return Object.freeze([]);
    const typology = seedBuilding ? getBuildingTypology(seedBuilding.typologyId) : undefined;
    return core.siteAssembly.candidates(seedParcelId, core.cadastre, core.propertyMarket, this.envelopeResolver(seedParcelId, typology, context));
  }

  /**
   * Executes a site-assembly candidate atomically: the seed owner acquires every added
   * parcel it does not already own (`assembly` property transactions at reservation
   * value), then the parcels are merged through `CadastralRuntimeMutationService`.
   * A rejected mutation restores the property market; a thrown failure inside a kernel
   * tick is additionally rolled back by the kernel transaction checkpoint.
   */
  executeSiteAssembly(candidate: SiteAssemblyCandidate, tick: number): UrbanFabricSiteAssemblyResult {
    const core = this.deps.core;
    const buyerId = core.propertyMarket.ownerOf(candidate.seedParcelId);
    if (!buyerId) return Object.freeze({ committed: false, rejectionReasons: Object.freeze(['seed-parcel-not-held']) });
    const before = core.propertyMarket.snapshot();
    const restoreProperty = (): void => {
      const historical = new Set(core.cadastre.listLineage().flatMap((event) => event.sourceParcelIds));
      core.propertyMarket.restore(before, { isHistoricalParcelId: (parcelId) => historical.has(parcelId) });
    };
    try {
      for (const parcelId of [...candidate.addedParcelIds].sort(ordinalCompare)) {
        const sellerId = core.propertyMarket.ownerOf(parcelId);
        const price = core.propertyMarket.reservationValue(parcelId);
        if (!sellerId || price === undefined) {
          restoreProperty();
          return Object.freeze({ committed: false, rejectionReasons: Object.freeze([`parcel-not-held:${parcelId}`]) });
        }
        if (sellerId === buyerId) continue;
        const landValue = Math.min(price, this.parcelLandValue(parcelId));
        core.propertyMarket.transact({
          tick,
          parcelIds: [parcelId],
          buyerId,
          sellerId,
          purpose: 'assembly',
          price,
          landValue,
          improvementValue: price - landValue,
        });
      }
      const mutation = core.cadastralMutations.assembleParcels(candidate.parcelIds);
      if (!mutation.committed) {
        restoreProperty();
        return Object.freeze({ committed: false, rejectionReasons: mutation.rejectionReasons, mutation });
      }
      this.deps.reconcile();
      return Object.freeze({ committed: true, rejectionReasons: Object.freeze([]), mutation });
    } catch (error) {
      restoreProperty();
      throw error;
    }
  }

  private syncHoldings(current: readonly BuildingV2[], occupancy: ReadonlyMap<string, CanonicalOccupancy>): void {
    const { cadastre, propertyMarket } = this.deps.core;
    const improvementByParcel = new Map<string, number>();
    for (const building of current) {
      const context = this.marketContextForBuilding(building, occupancy.get(building.id));
      if (!context || building.parcelIds.length === 0) continue;
      const typology = getBuildingTypology(building.typologyId);
      const value = building.status === 'construction' || building.grossFloorAreaM2 <= 0
        ? 0
        : assetValue(building, typology, context, building.lifecycle.condition, building.lifecycle.maintenanceBacklog);
      const share = value / building.parcelIds.length;
      for (const parcelId of building.parcelIds) improvementByParcel.set(parcelId, (improvementByParcel.get(parcelId) ?? 0) + share);
    }

    for (const parcelId of [...new Set(current.flatMap((building) => building.parcelIds))].sort(ordinalCompare)) {
      if (!cadastre.getParcel(parcelId) || propertyMarket.ownerOf(parcelId) !== undefined) continue;
      propertyMarket.registerHolding({ parcelId, ownerId: originalOwnerId(parcelId), reservationValue: 0 });
      this.state.holdingsRegistered += 1;
    }
    this.releaseOrphanedHoldings();

    let revalued = 0;
    for (const holding of propertyMarket.snapshot().holdings) {
      if (!cadastre.getParcel(holding.parcelId)) continue;
      const value = cents(this.parcelLandValue(holding.parcelId) + (improvementByParcel.get(holding.parcelId) ?? 0));
      if (value !== holding.reservationValue) {
        propertyMarket.revalue(holding.parcelId, value);
        revalued += 1;
      }
    }
    this.state.holdingsRevalued = revalued;
  }

  private bestRenovation(
    building: BuildingV2,
    typology: BuildingTypology,
    context: MarketContext,
    holdValue: number,
    relocationComplete: boolean,
  ): { proposal: RenovationProposal; netValue: number; risk: number } | undefined {
    let best: { proposal: RenovationProposal; netValue: number; risk: number } | undefined;
    for (const scope of RENOVATION_ORDER) {
      const targetCondition = Math.max(building.lifecycle.condition, RENOVATION_SCOPES[scope].targetCondition);
      const projected = assetValue(building, typology, context, targetCondition, residualBacklog(building, typology, scope));
      const proposal = this.deps.core.renovation.propose(building, typology, renovationMarket(holdValue, projected, context), scope);
      if (!proposal.feasible || (proposal.requiresVacancy && !relocationComplete)) continue;
      const netValue = Math.max(0, projected - proposal.totalInvestment);
      if (!best || netValue > best.netValue) {
        best = { proposal, netValue, risk: unit(RENOVATION_RISK[scope] + typology.riskWeight * 0.2) };
      }
    }
    return best;
  }

  private bestConversion(
    building: BuildingV2,
    typology: BuildingTypology,
    context: MarketContext,
    holdValue: number,
    relocationComplete: boolean,
  ): { proposal: RenovationEvaluation; netValue: number; risk: number } | undefined {
    if (!relocationComplete) return undefined;
    const parcelId = building.parcelIds[0];
    const parcel = parcelId ? this.deps.core.cadastre.getParcel(parcelId) : undefined;
    const zone = parcel ? legacyZoneForParcel(parcel) : undefined;
    if (!parcel || !zone) return undefined;
    const envelope = this.deps.core.buildableEnvelopes.evaluate(parcel.id, this.deps.core.cadastre, districtForLegacyZone(zone));
    const currentUses = new Set(building.floors.flatMap((floor) => floor.uses.map((allocation) => allocation.use)));
    const currentRent = rentPerGrossM2(typology);
    if (currentRent <= 0) return undefined;
    const gutTarget = Math.max(building.lifecycle.condition, RENOVATION_SCOPES.gut.targetCondition);
    const renovated = assetValue(building, typology, context, gutTarget, residualBacklog(building, typology, 'gut'));
    let best: { proposal: RenovationEvaluation; netValue: number; risk: number } | undefined;
    for (const use of [...envelope.permittedUses].sort(ordinalCompare)) {
      if (currentUses.has(use) || building.entitlement.approvedUses.includes(use)) continue;
      const destinationRent = USE_RENT_INDEX.get(use);
      if (destinationRent === undefined) continue;
      const suitability = typology.conversionSuitability ?? 0;
      const projected = renovated * Math.max(0, 1 + suitability * (destinationRent / currentRent - 1));
      const proposal = this.deps.core.renovation.evaluateAdaptiveReuse(building, use, envelope, renovationMarket(holdValue, projected, context));
      if (!proposal.feasible) continue;
      const netValue = Math.max(0, projected - proposal.totalInvestment);
      if (!best || netValue > best.netValue) {
        best = { proposal, netValue, risk: unit(RENOVATION_RISK.gut + 0.10 + typology.riskWeight * 0.2) };
      }
    }
    return best;
  }

  private bestRedevelopment(lot: Lot | undefined): { netValue: number; expectedReturn: number; risk: number } | undefined {
    if (!lot) return undefined;
    const opportunities = this.deps.core.redevelopmentExecutionSnapshot.opportunities
      .filter((opportunity) => opportunity.lotId === lot.id && opportunity.feasible && opportunity.residualLandValue > 0)
      .sort((left, right) => right.residualLandValue - left.residualLandValue || ordinalCompare(left.definitionId, right.definitionId));
    const best = opportunities[0];
    if (!best) return undefined;
    return { netValue: best.residualLandValue, expectedReturn: unit(best.returnOnCost), risk: unit(best.riskScore) };
  }

  private bestAssembly(building: BuildingV2, typology: BuildingTypology, context: MarketContext): SiteAssemblyCandidate | undefined {
    if (building.parcelIds.length !== 1) return undefined;
    const seedParcelId = building.parcelIds[0]!;
    const core = this.deps.core;
    if (core.propertyMarket.ownerOf(seedParcelId) === undefined) return undefined;
    return core.siteAssembly.candidates(seedParcelId, core.cadastre, core.propertyMarket, this.envelopeResolver(seedParcelId, typology, context))[0];
  }

  private envelopeResolver(seedParcelId: string, typology: BuildingTypology | undefined, context: MarketContext) {
    const core = this.deps.core;
    const cache = new Map<string, SiteAssemblyEnvelopeResolution>();
    return (parcelIds: readonly string[]): SiteAssemblyEnvelopeResolution => {
      const key = [...parcelIds].sort(ordinalCompare).join('|');
      const cached = cache.get(key);
      if (cached) return cached;
      let graph: CadastralGraph = core.cadastre;
      let parcelId = parcelIds[0];
      if (parcelIds.length > 1) {
        const staged = new CadastralGraph(core.cadastre.snapshot());
        const assembled = new CadastralMutationSystem(staged).assembleParcels(parcelIds);
        graph = staged;
        parcelId = assembled.committed ? assembled.resultingParcelIds[0] : undefined;
      }
      const parcel = parcelId ? graph.getParcel(parcelId) : undefined;
      const zone = parcel ? legacyZoneForParcel(parcel) : undefined;
      const effectiveTypology = typology ?? (zone ? BUILDING_TYPOLOGIES.find((item) => item.primaryUse === districtForLegacyZone(zone).permittedUses[0]) : undefined);
      let resolution: SiteAssemblyEnvelopeResolution = Object.freeze({
        bestFeasibleHbuValue: 0,
        expectedReturn: 0,
        developerHurdleRate: URBAN_FABRIC_HURDLE_RATE,
        incrementalDemolitionCost: 0,
      });
      if (parcel && zone && effectiveTypology) {
        const envelope = core.buildableEnvelopes.evaluate(parcel.id, graph, districtForLegacyZone(zone));
        const valuePerM2 = stabilizedValuePerGrossM2(effectiveTypology, context, 100);
        const costPerM2 = effectiveTypology.costPerM2 * context.constructionCostIndex * (1 + URBAN_FABRIC_SOFT_COST_RATIO);
        const marginPerM2 = Math.max(0, valuePerM2 - costPerM2);
        const demolition = core.buildings.listV2()
          .filter((building) => building.parcelIds.some((id) => id !== seedParcelId && parcelIds.includes(id)))
          .reduce((sum, building) => sum + building.grossFloorAreaM2 * getBuildingTypology(building.typologyId).costPerM2 * URBAN_FABRIC_DEMOLITION_COST_SHARE, 0);
        resolution = Object.freeze({
          bestFeasibleHbuValue: envelope.maxGrossFloorAreaM2 * marginPerM2,
          expectedReturn: costPerM2 > 0 ? marginPerM2 / costPerM2 : 0,
          developerHurdleRate: URBAN_FABRIC_HURDLE_RATE,
          incrementalDemolitionCost: parcelIds.length > 1 ? demolition : 0,
        });
      }
      cache.set(key, resolution);
      return resolution;
    };
  }

  private occupancyByCanonicalBuilding(current: readonly BuildingV2[]): Map<string, CanonicalOccupancy> {
    const core = this.deps.core;
    const lotsById = new Map(core.lots.list().map((lot) => [lot.id, lot] as const));
    const residents = new Map<string, number>();
    for (const allocation of core.housingRelocation.snapshotState().allocations) {
      residents.set(allocation.buildingId, (residents.get(allocation.buildingId) ?? 0) + allocation.residents);
    }
    const mapped = new Map<string, Building[]>();
    const legacy = core.buildings.list().sort((left, right) => ordinalCompare(left.id, right.id));
    for (const building of legacy) {
      const center = { x: (building.x + 0.5) * LEGACY_CELL_SIZE_METERS, y: (building.y + 0.5) * LEGACY_CELL_SIZE_METERS };
      const typologyId = `typology:${building.definitionId}`;
      if (!BUILDING_TYPOLOGY_BY_ID[typologyId]) continue;
      const canonical = current.find((item) => item.typologyId === typologyId && pointInPolygon(center, item.footprint))
        ?? current.find((item) => item.typologyId === typologyId && item.parcelIds.some((parcelId) => {
          const parcel = core.cadastre.getParcel(parcelId);
          return parcel !== undefined && pointInPolygon(center, core.cadastre.parcelPolygon(parcelId));
        }));
      if (!canonical) continue;
      const list = mapped.get(canonical.id) ?? [];
      list.push(building);
      mapped.set(canonical.id, list);
    }

    const housingCapacity = core.buildings.residentialCapacity();
    const citywideResidential = housingCapacity > 0 ? unit(core.population.population / housingCapacity) : 0;
    const employment = core.employmentSnapshot;
    const citywideJobs = employment.totalJobs > 0 ? unit(employment.employed / employment.totalJobs) : 0;

    const result = new Map<string, CanonicalOccupancy>();
    for (const building of current) {
      const legacyBuildings = mapped.get(building.id) ?? [];
      const lot = legacyBuildings.map((item) => lotsById.get(item.lotId)).find((item) => item !== undefined);
      const residential = getBuildingTypology(building.typologyId).primaryUse === 'residential';
      if (legacyBuildings.length === 0) {
        result.set(building.id, Object.freeze({ occupancyRatio: residential ? citywideResidential : citywideJobs, relocationComplete: false }));
        continue;
      }
      let capacity = 0;
      let occupied = 0;
      let tenantPresent = false;
      for (const item of legacyBuildings) {
        const definition = getBuildingDefinition(item.definitionId);
        if (item.status !== 'occupied') continue;
        if (residential) {
          capacity += definition.residentCapacity;
          const count = residents.get(item.id) ?? 0;
          occupied += count;
          tenantPresent ||= count > 0;
        } else {
          capacity += definition.jobCapacity;
          const firm = core.economyDomain.getFirmAtBuilding(item.id);
          occupied += firm?.filledJobs ?? 0;
          tenantPresent ||= firm !== undefined;
        }
      }
      result.set(building.id, Object.freeze({
        occupancyRatio: capacity > 0 ? unit(occupied / capacity) : 0,
        relocationComplete: !tenantPresent,
        ...(lot ? { lot } : {}),
      }));
    }
    return result;
  }

  private marketContextForBuilding(building: BuildingV2, tenancy: CanonicalOccupancy | undefined): MarketContext | undefined {
    if (tenancy?.lot) return this.deps.marketContextForLot(tenancy.lot);
    const parcelId = building.parcelIds[0];
    return parcelId ? this.marketContextForParcel(parcelId) : undefined;
  }

  private marketContextForParcel(parcelId: string): MarketContext | undefined {
    const core = this.deps.core;
    if (!core.cadastre.getParcel(parcelId)) return undefined;
    const polygon = core.cadastre.parcelPolygon(parcelId);
    const lot = core.lots.list()
      .filter((item) => pointInPolygon({ x: (item.x + 0.5) * LEGACY_CELL_SIZE_METERS, y: (item.y + 0.5) * LEGACY_CELL_SIZE_METERS }, polygon))
      .sort((left, right) => ordinalCompare(left.id, right.id))[0];
    return lot ? this.deps.marketContextForLot(lot) : undefined;
  }

  private parcelLandValue(parcelId: string): number {
    const parcel = this.deps.core.cadastre.getParcel(parcelId);
    const zone = parcel ? legacyZoneForParcel(parcel) : undefined;
    const context = parcel ? this.marketContextForParcel(parcelId) : undefined;
    if (!parcel || !zone || !context) return 0;
    return ZONE_BASE_LAND_VALUE[zone] * clamp(context.landValueMultiplier, 0.40, 2.00) * parcel.areaM2 / LEGACY_CELL_AREA_M2;
  }

  private serviceStress(): number {
    const core = this.deps.core;
    const utility = core.utilities.listFacilities().length > 0
      ? Math.min(core.utilitySnapshot.power.serviceRatio, core.utilitySnapshot.water.serviceRatio)
      : 0;
    const quality = core.services.listFacilities().length > 0 ? core.neighborhoodSnapshot.citywideServiceQuality : 0.7;
    return unit(1 - (0.6 * unit(utility) + 0.4 * unit(quality)));
  }

  private environmentalStress(building: BuildingV2): number {
    const core = this.deps.core;
    const parcelId = building.parcelIds[0];
    const parcel = parcelId ? core.cadastre.getParcel(parcelId) : undefined;
    if (!parcel) return 0.05;
    const x = clamp(Math.floor(parcel.centroid.x / LEGACY_CELL_SIZE_METERS), 0, core.terrain.width - 1);
    const y = clamp(Math.floor(parcel.centroid.y / LEGACY_CELL_SIZE_METERS), 0, core.terrain.height - 1);
    const sample = core.world.terrainSampleAt(x, y);
    return unit(0.05 + 0.5 * unit(sample.floodSusceptibility) + 0.25 * Math.min(1, core.world.floodDepthAt(x, y)));
  }
}

const USE_RENT_INDEX: ReadonlyMap<UseType, number> = (() => {
  const totals = new Map<UseType, { sum: number; count: number }>();
  for (const typology of BUILDING_TYPOLOGIES) {
    if (!typology.legacyDefinitionId) continue;
    const rent = rentPerGrossM2(typology);
    const entry = totals.get(typology.primaryUse) ?? { sum: 0, count: 0 };
    entry.sum += rent;
    entry.count += 1;
    totals.set(typology.primaryUse, entry);
  }
  return new Map([...totals.entries()].map(([use, entry]) => [use, entry.sum / entry.count] as const));
})();

/**
 * Annual gross rent per gross m² on the legacy pro-forma scale: the legacy definition's
 * per-capacity rent spread over the typology's reference floor area. Typologies without
 * a legacy definition fall back to a replacement-cost-anchored stabilized rent.
 */
function rentPerGrossM2(typology: BuildingTypology): number {
  if (typology.legacyDefinitionId) {
    const definition = getBuildingDefinition(typology.legacyDefinitionId);
    const referenceAreaM2 = typology.costPerM2 > 0 ? definition.baseConstructionCost / typology.costPerM2 : 0;
    const capacity = definition.residentCapacity + definition.jobCapacity;
    return referenceAreaM2 > 0 ? definition.baseRent * capacity / referenceAreaM2 : 0;
  }
  const netShare = (1 - typology.baseVacancy) * (1 - typology.operatingExpenseRatio);
  return netShare > 0 ? typology.costPerM2 * typology.baseCapRate * 1.75 / netShare : 0;
}

function stabilizedValuePerGrossM2(typology: BuildingTypology, context: MarketContext, condition: number): number {
  const vacancy = clamp(context.marketVacancyRate + (typology.baseVacancy - 0.10), 0.03, 0.35);
  const capRate = clamp(typology.baseCapRate + typology.riskWeight * 0.015, 0.045, 0.11);
  const netOperatingIncome = rentPerGrossM2(typology)
    * context.marketRentMultiplier
    * conditionRentFactor(condition)
    * (1 - vacancy)
    * (1 - typology.operatingExpenseRatio);
  return Math.max(0, netOperatingIncome) / capRate;
}

/** Stabilized asset value net of the deferred-maintenance backlog. */
function assetValue(building: BuildingV2, typology: BuildingTypology, context: MarketContext, condition: number, backlog: number): number {
  return Math.max(0, stabilizedValuePerGrossM2(typology, context, condition) * building.grossFloorAreaM2 - backlog);
}

/**
 * Deferred maintenance a renovation scope does not pay for. Scope spending retires the
 * backlog only up to its own cost, so clearing deferred maintenance is never valued as
 * free uplift; the renovation must earn its return from restored condition.
 */
function residualBacklog(building: BuildingV2, typology: BuildingTypology, scope: RenovationScope): number {
  const scopeCost = building.grossFloorAreaM2 * typology.costPerM2 * RENOVATION_SCOPES[scope].replacementCostShare;
  return Math.max(0, building.lifecycle.maintenanceBacklog - scopeCost);
}

function renovationMarket(currentValue: number, projectedValue: number, context: MarketContext): RenovationMarketContext {
  return {
    currentPropertyValue: currentValue,
    projectedPropertyValue: projectedValue,
    hurdleRate: URBAN_FABRIC_HURDLE_RATE,
    financingRate: clamp(context.marketInterestRate, 0, 1),
  };
}

function originalOwnerId(parcelId: string): string {
  return `owner:${parcelId}`;
}

function cents(value: number): number {
  return Math.round(value * 100) / 100;
}

function unit(value: number): number {
  return Number.isFinite(value) ? clamp(value, 0, 1) : 0;
}

function clamp(value: number, minimum: number, maximum: number): number {
  return Math.max(minimum, Math.min(maximum, value));
}

function ordinalCompare(left: string, right: string): number {
  return left < right ? -1 : left > right ? 1 : 0;
}
