import test from 'node:test';
import assert from 'node:assert/strict';
import { BuildingSystem } from '../src/simulation/buildings/BuildingSystem.ts';
import { TaxSystem } from '../src/simulation/tax/TaxSystem.ts';
import { UtilitySystem } from '../src/simulation/utilities/UtilitySystem.ts';
import { GarbageSystem } from '../src/simulation/garbage/GarbageSystem.ts';
import { WasteCollectionSystem } from '../src/simulation/services/WasteCollectionSystem.ts';
import { SimulationCore } from '../src/simulation/core/SimulationCore.ts';
import { hydrateCore, serializeCore } from '../src/save/save.ts';
import { RealEstateFinancePanel, collectRealEstateFinance } from '../src/ui/LandHousingPanel.ts';
import { DemandSystem } from '../src/simulation/demand/DemandSystem.ts';
import { HousingChoiceSystem } from '../src/simulation/housing/HousingChoiceSystem.ts';
import { TerrainGrid, type TerrainCell } from '../src/world/terrain/TerrainGrid.ts';
import { RoadSystem } from '../src/world/roads/RoadSystem.ts';
import { TreasurySystem } from '../src/simulation/treasury/TreasurySystem.ts';
import type { Lot } from '../src/world/lots/LotSystem.ts';
import type { DevelopmentAward } from '../src/simulation/development/DevelopmentTypes.ts';

const lot: Lot = { id: 'lot:2,2', x: 2, y: 2, zone: 'residential', frontageRoadKey: '2,3' };

function award(overrides: Partial<DevelopmentAward> = {}): DevelopmentAward {
  return {
    id: 'bid:100:lot:2,2:residential_rowhouse:local_builder',
    awardId: 'development:100:lot:2,2:residential_rowhouse:local_builder',
    buildingId: 'building:lot:2,2',
    lotId: lot.id,
    definitionId: 'residential_rowhouse',
    zone: 'residential',
    developerId: 'local_builder',
    expectedReturn: 0.2,
    expectedReturnMargin: 0.1,
    requiredEquity: 30_000,
    financingCost: 2_000,
    totalDevelopmentCost: 82_000,
    preferenceBonus: 0.05,
    capitalEfficiencyBonus: 0.01,
    residualValueBonus: 0.01,
    riskPenalty: 0,
    rankScore: 0.17,
    residualLandValue: 40_000,
    awardTick: 100,
    completionTick: 170,
    releaseTick: 270,
    ...overrides,
  };
}

function flatTerrain(width = 8, height = 8): TerrainGrid {
  const cells: TerrainCell[] = Array.from({ length: width * height }, () => ({
    elevation: 0.5, water: false, buildable: true, biome: 'grass' as const,
  }));
  return new TerrainGrid(width, height, cells);
}

function buildDevelopmentCore(withUtilities = true): SimulationCore {
  const core = new SimulationCore({ terrain: flatTerrain(20, 12), startingFunds: 300_000, seed: 41 });
  assert.equal(core.buildRoad(Array.from({ length: 14 }, (_, i) => ({ x: i + 2, y: 6 })), 'local').ok, true);
  core.paintZone([{ x: 3, y: 5 }, { x: 4, y: 5 }, { x: 5, y: 5 }], 'residential');
  core.paintZone([{ x: 7, y: 5 }, { x: 8, y: 5 }], 'commercial');
  core.paintZone([{ x: 10, y: 5 }, { x: 11, y: 5 }], 'industrial');
  if (withUtilities) {
    assert.equal(core.placeUtility('power', 4, 7).ok, true);
    assert.equal(core.placeUtility('water', 8, 7).ok, true);
  }
  return core;
}

function buildOccupiedResidentialCore(withUtilities = true): SimulationCore {
  const core = buildDevelopmentCore(withUtilities);
  const residentialLot = core.lots.list().find((item) => item.zone === 'residential');
  assert.ok(residentialLot);
  core.buildings.restore([{
    id: `building:${residentialLot.id}`,
    lotId: residentialLot.id,
    x: residentialLot.x,
    y: residentialLot.y,
    zone: 'residential',
    definitionId: 'residential_cottage',
    status: 'occupied',
    constructionStartedTick: 0,
    completionTick: 0,
  }]);
  core.population.restore(8);
  return core;
}

test('BuildingSystem starts only an awarded project and preserves developer finance metadata', () => {
  const buildings = new BuildingSystem();
  const started = buildings.startDevelopment(100, lot, award());
  assert.equal(started.id, 'building:lot:2,2');
  assert.equal(started.developerId, 'local_builder');
  assert.equal(started.definitionId, 'residential_rowhouse');
  assert.equal(started.projectCost, 82_000);
  assert.equal(started.requiredEquity, 30_000);
  assert.equal(started.awardScore, 0.17);
  assert.equal(started.status, 'construction');
  assert.equal(started.completionTick, 170);
  assert.throws(() => buildings.startDevelopment(101, lot, award()), /already developed|occupied/i);
});

test('BuildingSystem rejects an award for the wrong parcel zone or building definition', () => {
  const buildings = new BuildingSystem();
  assert.throws(
    () => buildings.startDevelopment(100, lot, award({ zone: 'commercial' })),
    /zone/i,
  );
  assert.throws(
    () => buildings.startDevelopment(100, lot, award({ lotId: 'lot:wrong' })),
    /lot/i,
  );
});

test('variant definition drives occupied capacity utilities taxes and garbage', () => {
  const terrain = flatTerrain();
  const treasury = new TreasurySystem(100_000);
  const roads = new RoadSystem(terrain);
  assert.equal(roads.placePath([{ x: 1, y: 3 }, { x: 2, y: 3 }, { x: 3, y: 3 }], 'local', treasury).ok, true);
  const utilities = new UtilitySystem(terrain, roads);
  const garbage = new GarbageSystem();
  const taxes = new TaxSystem();
  const buildings = new BuildingSystem();
  buildings.startDevelopment(100, lot, award());
  buildings.tick(170);

  assert.equal(buildings.residentialCapacity(), 28);
  assert.equal(buildings.jobCapacity(), 0);
  const occupied = buildings.occupied();
  assert.equal(utilities.evaluate(occupied).power.demand, 16);
  assert.equal(utilities.evaluate(occupied).water.demand, 14);
  assert.equal(taxes.calculateRevenue(occupied).residential, 25);
  assert.equal(garbage.evaluate(occupied, roads, []).generated, 5);
});

test('routed waste collection also uses the awarded project variant', () => {
  const buildings = new BuildingSystem();
  buildings.startDevelopment(100, lot, award());
  buildings.tick(170);
  const waste = new WasteCollectionSystem();
  assert.equal(waste.generate(buildings.occupied(), 200), 5);
  assert.equal(waste.getBuildingWaste('building:lot:2,2')?.wasteGenerationRate, 5);
});

test('legacy fixture definition IDs retain zone-default compatibility', () => {
  const buildings = new BuildingSystem();
  buildings.restore([{
    id: 'legacy:r', lotId: 'lot:legacy', x: 2, y: 2, zone: 'residential', definitionId: 'residential_fixture',
    status: 'occupied', constructionStartedTick: 0, completionTick: 0,
  }]);
  assert.equal(buildings.residentialCapacity(), 10);
});

test('SimulationCore exposes deterministic derived land and housing market metrics', () => {
  const first = buildDevelopmentCore(true);
  const second = buildDevelopmentCore(true);
  first.step(100);
  second.step(100);

  assert.ok(first.landHousingMarketSnapshot.housingPressure >= 0);
  assert.ok(first.landHousingMarketSnapshot.housingRentIndex > 0);
  assert.ok(first.landHousingMarketSnapshot.housingVacancyRate >= 0.03);
  assert.ok(first.landHousingMarketSnapshot.housingVacancyRate <= 0.35);
  assert.deepEqual(first.landHousingMarketSnapshot, second.landHousingMarketSnapshot);
});

test('effective affordable capacity makes unaffordable physical stock create more residential demand', () => {
  const cheap = new HousingChoiceSystem().evaluate(30, [
    { buildingId: 'building:a', capacity: 20, monthlyRent: 400, personAccessibility: 0.8, serviceQuality: 0.8, neighborhoodQuality: 0.8, utilityRatio: 1 },
    { buildingId: 'building:b', capacity: 20, monthlyRent: 450, personAccessibility: 0.8, serviceQuality: 0.8, neighborhoodQuality: 0.8, utilityRatio: 1 },
  ]);
  const expensive = new HousingChoiceSystem().evaluate(30, [
    { buildingId: 'building:a', capacity: 20, monthlyRent: 1_050, personAccessibility: 0.8, serviceQuality: 0.8, neighborhoodQuality: 0.8, utilityRatio: 1 },
    { buildingId: 'building:b', capacity: 20, monthlyRent: 1_150, personAccessibility: 0.8, serviceQuality: 0.8, neighborhoodQuality: 0.8, utilityRatio: 1 },
  ]);
  assert.equal(cheap.physicalCapacity, expensive.physicalCapacity);
  assert.ok(expensive.effectiveAffordableCapacity < cheap.effectiveAffordableCapacity);

  const demand = new DemandSystem();
  const common = {
    population: 30,
    workforce: 20,
    employed: 18,
    totalJobs: 24,
    powerRatio: 1,
    waterRatio: 1,
    garbageRatio: 1,
    taxRates: new TaxSystem().getRates(),
    trafficJobAccessibility: 0.8,
    trafficCommercialAccessibility: 0.8,
    personAccessibility: 0.8,
    serviceQuality: 0.8,
    commercialServiceQuality: 0.8,
  } as const;
  const cheapDemand = demand.evaluate({ ...common, housingCapacity: cheap.effectiveAffordableCapacity });
  const expensiveDemand = demand.evaluate({ ...common, housingCapacity: expensive.effectiveAffordableCapacity });
  assert.ok(expensiveDemand.residential > cheapDemand.residential);
});

test('SimulationCore exposes deterministic aggregate housing allocation without replacing the physical cap', () => {
  const first = buildOccupiedResidentialCore();
  const second = buildOccupiedResidentialCore();
  first.step(50);
  second.step(50);

  const housing = first.housingChoiceSnapshot;
  assert.equal(housing.physicalCapacity, first.buildings.residentialCapacity());
  assert.ok(housing.physicalCapacity > 0);
  assert.ok(housing.effectiveAffordableCapacity >= 0);
  assert.ok(housing.effectiveAffordableCapacity <= housing.physicalCapacity);
  assert.ok(housing.affordabilityIndex >= 0 && housing.affordabilityIndex <= 1);
  assert.ok(housing.housedResidents <= first.population.population);
  assert.ok(first.population.population <= first.buildings.residentialCapacity());
  assert.deepEqual(first.housingChoiceSnapshot, second.housingChoiceSnapshot);
});

test('SimulationCore exposes deterministic residential redevelopment pressure without mutating the occupied building', () => {
  const first = buildOccupiedResidentialCore(true);
  const second = buildOccupiedResidentialCore(true);
  const targetId = first.buildings.occupied()[0]!.id;
  const targetDefinition = first.buildings.occupied()[0]!.definitionId;

  first.step(50);
  second.step(50);

  const snapshot = first.redevelopmentPressureSnapshot;
  const target = snapshot.parcels.find((parcel) => parcel.buildingId === targetId);
  assert.ok(target);
  assert.ok(target.pressure >= 0 && target.pressure <= 1.25);
  assert.ok(Number.isFinite(snapshot.averagePressure));
  assert.deepEqual(first.redevelopmentPressureSnapshot, second.redevelopmentPressureSnapshot);
  const stillOccupied = first.buildings.occupied().find((building) => building.id === targetId);
  assert.ok(stillOccupied);
  assert.equal(stillOccupied.definitionId, targetDefinition);
});

test('residential redevelopment pressure is zero when utilities make higher intensity replacement infeasible', () => {
  const core = buildOccupiedResidentialCore(false);
  const targetId = core.buildings.occupied()[0]!.id;
  core.step(50);
  const target = core.redevelopmentPressureSnapshot.parcels.find((parcel) => parcel.buildingId === targetId);
  assert.ok(target);
  assert.equal(target.pressure, 0);
});

test('SimulationCore routes feasible parcels through deterministic developer awards', () => {
  const first = buildDevelopmentCore(true);
  const second = buildDevelopmentCore(true);
  first.step(600);
  second.step(600);

  assert.ok(first.buildings.list().length > 0);
  assert.ok(first.buildings.list().some((building) => building.developerId));
  assert.deepEqual(first.buildings.list(), second.buildings.list());
  assert.deepEqual(first.developerMarket.snapshotState(), second.developerMarket.snapshotState());
});

test('city development is blocked when infrastructure eligibility fails', () => {
  const core = buildDevelopmentCore(false);
  core.step(300);
  assert.equal(core.buildings.list().length, 0);
  assert.equal(core.developerMarket.lastAwards().length, 0);
});

test('city development is blocked when every developer hurdle is above expected returns', () => {
  const core = buildDevelopmentCore(true);
  const state = core.developerMarket.snapshotState();
  core.developerMarket.restoreState({
    developers: state.developers.map((developer) => ({ ...developer, hurdleRate: 5 })),
    commitments: state.commitments,
  });
  core.step(300);
  assert.equal(core.buildings.list().length, 0);
  assert.equal(core.developerMarket.lastAwards().length, 0);
});


// A fully admitted mixed-use district reaches the contractor boom without
// bypassing development bids, permits, or lender underwriting.
function buildConstructionBoomCore(): SimulationCore {
  const width = 68;
  const core = new SimulationCore({ terrain: flatTerrain(width, 30), startingFunds: 8_000_000, seed: 77 });
  core.setDevelopmentPolicy({ densityBonus: 1, permittingCostReduction: 0.5 });
  assert.equal(core.buildRoad(Array.from({ length: width }, (_, x) => ({ x, y: 12 })), 'arterial').ok, true);
  for (const x of [4, 10, 16, 22, 28, 34, 40, 46, 52, 58, 64]) {
    assert.equal(core.placeUtility(x % 4 === 0 ? 'water' : 'power', x, 13).ok, true);
    assert.equal(core.placeUtility('landfill', x + 1, 13).ok, true);
  }
  for (let x = 3; x < width - 3; x += 1) {
    core.paintZone([{ x, y: 11 }], x % 4 !== 1 ? 'residential' : x % 8 === 1 ? 'industrial' : 'commercial');
  }
  const initial = core.developerMarket.snapshotState();
  core.developerMarket.restoreState({
    commitments: initial.commitments,
    developers: initial.developers.map((developer) => ({
      ...developer, availableCapital: 20_000_000, maxConcurrentProjects: 30, hurdleRate: 0.01,
    })),
  });
  core.step(50);
  return core;
}

function delayedRowhouse(core: SimulationCore) {
  const building = core.buildings.getAt(62, 11);
  const canonical = core.buildings.getV2At(62, 11);
  const project = core.developmentProjectAt(62, 11);
  assert.ok(building && canonical && project, 'real approved and financed rowhouse');
  const commitment = core.developerMarket.listCommitments().find((item) =>
    item.buildingId === canonical.id || item.buildingId === building.id,
  );
  assert.ok(commitment, 'the award retains its commitment under either saved alias');
  return { building, commitment, project };
}

test('REA-01 a signed crew delay gates physical capacity and the developer release', () => {
  const core = buildConstructionBoomCore();
  const { building, commitment, project } = delayedRowhouse(core);
  assert.equal(building.definitionId, 'residential_rowhouse');
  assert.equal(building.constructionStartedTick, 50);
  assert.equal(commitment.completionTick, 103, 'the original financing baseline stays immutable');
  assert.equal(project.completionTick, 122, 'lender and prefab clocks legitimately differ');
  assert.equal(project.proForma.delayTicks, 19);
  assert.equal(building.completionTick, 139, '70 prefab ticks plus the 19 underwritten delay ticks');
  assert.equal(commitment.releaseTick, 239, '100 stabilization ticks beyond the later of the two clocks');
  const onTime = core.buildings.list().find((item) =>
    core.developmentProjectAt(item.x, item.y)?.proForma.delayTicks === 0,
  );
  assert.ok(onTime, 'unaffected builds still exist in a boom');
  assert.equal(onTime.completionTick, onTime.constructionStartedTick + 70);

  core.step(88);
  assert.equal(core.clock.tick, 138);
  assert.equal(core.buildings.getById(building.id)?.status, 'construction');
  assert.ok(!core.buildings.occupied().some((item) => item.id === building.id));
  const pendingStock = core.residentialUnitStock().find((item) => item.buildingId === building.id);
  assert.ok(pendingStock);
  assert.equal(pendingStock.states.unavailable, pendingStock.units, 'not available for rent or sale during construction');

  const saved = serializeCore(core);
  const reloaded = hydrateCore(structuredClone(saved));
  assert.deepEqual(serializeCore(reloaded), saved, 'the new schedule persists without changing the save envelope');
  core.step(1);
  reloaded.step(1);
  assert.equal(core.buildings.getById(building.id)?.status, 'occupied');
  assert.ok(core.buildings.occupied().some((item) => item.id === building.id));
  assert.deepEqual(serializeCore(reloaded), serializeCore(core), 'opening happens on the same tick after reloading');
  core.step(11);
  reloaded.step(11);
  const opened = core.residentialUnitStock().find((item) => item.buildingId === building.id);
  assert.ok(opened);
  assert.equal(opened.states.unavailable, 0, 'the regular housing pass makes the completed units marketable');
  core.step(88);
  reloaded.step(88);
  assert.ok(core.developmentFinance.project(commitment.awardId), 'equity remains reserved at tick 238');
  core.step(1);
  reloaded.step(1);
  assert.equal(core.developmentFinance.project(commitment.awardId), undefined);
  assert.ok(!core.developerMarket.listCommitments().some((item) => item.awardId === commitment.awardId));
  assert.equal(core.realEstate.ledgerTotalCents(), 0);
  assert.deepEqual(serializeCore(reloaded), serializeCore(core), 'finance closure continues identically after load');
});

test('REA-01 a delayed building bulldozed after the lender finish is still an incomplete build', () => {
  const core = buildConstructionBoomCore();
  const { building, commitment } = delayedRowhouse(core);
  core.step(80);
  assert.equal(core.buildings.getById(building.id)?.status, 'construction');
  const reloaded = hydrateCore(structuredClone(serializeCore(core)));
  const before = core.developmentFinance.summary(core.clock.tick);
  assert.deepEqual(core.bulldozeAt(62, 11), { ok: true, kind: 'building' });
  assert.deepEqual(reloaded.bulldozeAt(62, 11), { ok: true, kind: 'building' });
  assert.deepEqual(serializeCore(reloaded), serializeCore(core), 'cancelling after load settles the same accounts and counters');
  const after = core.developmentFinance.summary(core.clock.tick);
  assert.equal(after.cancelled, before.cancelled + 1, 'a demolition before occupancy is a construction cancellation');
  assert.equal(after.completed, before.completed);
  assert.equal(core.developmentFinance.project(commitment.awardId), undefined);
  assert.equal(core.realEstate.ledgerTotalCents(), 0);
  const saved = serializeCore(core);
  assert.deepEqual(serializeCore(hydrateCore(structuredClone(saved))), saved);
});

test('REA-01 a previously recorded in-flight schedule is not rewritten when loading it', () => {
  const core = buildConstructionBoomCore();
  const { building, commitment } = delayedRowhouse(core);
  const saved = structuredClone(serializeCore(core));
  const previous = {
    ...saved,
    buildings: {
      ...saved.buildings,
      items: saved.buildings.items.map((item) => item.id === building.id ? { ...item, completionTick: 120 } : item),
    },
    developmentMarket: {
      ...saved.developmentMarket,
      commitments: saved.developmentMarket.commitments.map((item) =>
        item.awardId === commitment.awardId ? { ...item, releaseTick: 203 } : item,
      ),
    },
  };
  const reloaded = hydrateCore(previous);
  const recovered = delayedRowhouse(reloaded);
  assert.equal(recovered.building.completionTick, 120);
  assert.equal(recovered.commitment.releaseTick, 203);
  reloaded.step(70);
  assert.equal(reloaded.buildings.getById(building.id)?.status, 'occupied', 'in-flight old saves retain the written operational date');
});

test('REA-01 repeated and stale holds never shorten or extend the recorded release again', () => {
  const core = buildConstructionBoomCore();
  const { commitment } = delayedRowhouse(core);
  const original = core.developerMarket.snapshotState();
  core.developerMarket.deferCommitmentRelease(commitment, 239);
  core.developerMarket.deferCommitmentRelease(commitment, 239);
  core.developerMarket.deferCommitmentRelease(commitment, 203);
  assert.deepEqual(core.developerMarket.snapshotState(), original);
});

test('REA-01 an older extended hold does not change whether demolished construction finished', () => {
  const old = buildConstructionBoomCore();
  const { building, commitment } = delayedRowhouse(old);
  const envelope = structuredClone(serializeCore(old));
  const reloaded = hydrateCore({
    ...envelope,
    buildings: {
      ...envelope.buildings,
      items: envelope.buildings.items.map((item) => item.id === building.id ? { ...item, completionTick: 120 } : item),
    },
    developmentMarket: {
      ...envelope.developmentMarket,
      commitments: envelope.developmentMarket.commitments.map((item) =>
        item.awardId === commitment.awardId ? { ...item, releaseTick: 400 } : item,
      ),
    },
  });
  reloaded.step(80);
  assert.equal(reloaded.buildings.getById(building.id)?.status, 'occupied');
  assert.equal(delayedRowhouse(reloaded).commitment.releaseTick, 400);
  const before = reloaded.developmentFinance.summary(reloaded.clock.tick);
  assert.deepEqual(reloaded.bulldozeAt(62, 11), { ok: true, kind: 'building' });
  const after = reloaded.developmentFinance.summary(reloaded.clock.tick);
  assert.equal(after.completed, before.completed + 1, 'physical and lender construction finished despite the unrelated hold');
  assert.equal(after.cancelled, before.cancelled);
  assert.equal(reloaded.realEstate.ledgerTotalCents(), 0);
});

test('REA-01 the finance board explains both dates without changing a live save', () => {
  const core = buildConstructionBoomCore();
  const saved = serializeCore(core);
  const html = new RealEstateFinancePanel().render(collectRealEstateFinance(core));
  assert.match(html, /Construction calendar/);
  assert.match(html, /62, 11/);
  assert.match(html, /Occupancy ETA tick 139/);
  assert.match(html, /Lender schedule tick 122/);
  assert.match(html, /19 crew-delay ticks/);
  assert.deepEqual(serializeCore(core), saved);
});

test('REA-06 shows the actual financed parcel award and preserves save state', () => {
  const core = buildConstructionBoomCore();
  const { building, commitment } = delayedRowhouse(core);
  const before = serializeCore(core);
  const report = core.developmentAuctionAt(building.x, building.y);
  assert.equal(report?.tick, 50);
  assert.equal(report?.tentative?.awardId, commitment.awardId);
  assert.equal(report?.outcome?.stage, 'cleared');
  assert.equal(report?.commitment?.awardId, commitment.awardId);
  assert.ok(report.bidCount > 0);
  assert.deepEqual(serializeCore(core), before);
  const resumed = hydrateCore(structuredClone(before));
  const restored = resumed.developmentAuctionAt(building.x, building.y);
  assert.equal(restored?.tick, null);
  assert.equal(restored?.outcome, undefined);
  assert.equal(restored?.commitment?.awardId, commitment.awardId);
  assert.deepEqual(serializeCore(resumed), before);
});
