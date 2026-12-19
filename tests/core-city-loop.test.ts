import { captureAuthoritativeTransactionCheckpoint, restoreAuthoritativeTransactionCheckpoint } from "../src/simulation/core/AuthoritativeTransactionCheckpoint.ts";
import { serializeCoreV33 } from "../src/save/save.ts";
import test from 'node:test';
import assert from 'node:assert/strict';
import { EmploymentSystem } from '../src/simulation/employment/EmploymentSystem.ts';
import { TaxSystem, reconciledTaxCollection } from '../src/simulation/tax/TaxSystem.ts';
import { DemandSystem } from '../src/simulation/demand/DemandSystem.ts';
import { UtilitySystem, WaterSupplySystem, WastewaterSystem, apportionWaterUnits, validateWaterSupply, validateWastewater, type WaterSupplyPass } from '../src/simulation/utilities/UtilitySystem.ts';
import { GarbageSystem } from '../src/simulation/garbage/GarbageSystem.ts';
import { EconomySystem } from '../src/simulation/economy/EconomySystem.ts';
import { TerrainGrid, type TerrainCell } from '../src/world/terrain/TerrainGrid.ts';
import { TreasurySystem } from '../src/simulation/treasury/TreasurySystem.ts';
import { RoadSystem } from '../src/world/roads/RoadSystem.ts';
import type { Building } from '../src/simulation/buildings/BuildingSystem.ts';
import { UTILITY_DEFINITIONS, WASTEWATER_RULES, WATER_SUPPLY_RULES } from '../src/data/utilities.ts';

function flatTerrain(width = 16, height = 10): TerrainGrid {
  const cells: TerrainCell[] = Array.from({ length: width * height }, () => ({ elevation: 0.5, water: false, buildable: true, biome: 'grass' as const }));
  return new TerrainGrid(width, height, cells);
}

function building(id: string, x: number, y: number, zone: Building['zone']): Building {
  return { id, lotId: `lot:${id}`, x, y, zone, definitionId: `${zone}_fixture`, status: 'occupied', constructionStartedTick: 0, completionTick: 0 };
}

test('employment derives workforce, employed workers, unemployment, and vacancies', () => {
  const system = new EmploymentSystem();
  assert.deepEqual(system.evaluate(20, 8), { workforce: 10, totalJobs: 8, employed: 8, unemployed: 2, vacancies: 0, unemploymentRate: 0.2 });
  assert.deepEqual(system.evaluate(10, 20), { workforce: 5, totalJobs: 20, employed: 5, unemployed: 0, vacancies: 15, unemploymentRate: 0 });
});

test('tax system clamps rates and derives revenue from occupied building tax bases', () => {
  const taxes = new TaxSystem();
  taxes.setRate('residential', 0.5);
  assert.equal(taxes.getRate('residential'), 0.25);
  taxes.setRate('commercial', 0.12);
  const revenue = taxes.calculateRevenue([building('r', 2, 2, 'residential'), building('c', 3, 2, 'commercial')]);
  assert.equal(revenue.residential, 30);
  assert.equal(revenue.commercial, 26.4);
  assert.equal(revenue.total, 56.4);
});

test('utility service is zero without capacity and full when connected capacity is sufficient', () => {
  const terrain = flatTerrain();
  const treasury = new TreasurySystem(100_000);
  const roads = new RoadSystem(terrain);
  roads.placePath(Array.from({ length: 10 }, (_, i) => ({ x: i + 2, y: 5 })), 'local', treasury);
  const utilities = new UtilitySystem(terrain, roads);
  const buildings = [building('r', 4, 4, 'residential'), building('c', 5, 4, 'commercial')];
  const empty = utilities.evaluate(buildings);
  assert.equal(empty.power.serviceRatio, 0);
  assert.equal(empty.water.serviceRatio, 0);
  assert.equal(utilities.placeFacility('power', 3, 6, treasury).ok, true);
  assert.equal(utilities.placeFacility('water', 6, 6, treasury).ok, true);
  const served = utilities.evaluate(buildings);
  assert.equal(served.power.serviceRatio, 1);
  assert.equal(served.water.serviceRatio, 1);
});

test('water supply tuning defaults to one pass of production in storage', () => {
  assert.deepEqual(WATER_SUPPLY_RULES, { passIntervalTicks: 10, storageCapacityPerFacility: 150 });
  assert.equal(UTILITY_DEFINITIONS.water.capacity, 150);
});

test('wastewater tuning defaults to an 80 percent return and one pass of queueing', () => {
  assert.deepEqual(WASTEWATER_RULES, {
    passIntervalTicks: 10,
    returnNumerator: 4,
    returnDenominator: 5,
    queueCapacityPerFacility: 150,
  });
});

test('wastewater inflow basis pins: delivered water today is the only legal inflow source', () => {
  // Characterization for 9.2 Task 3 hand computations: with the shared
  // fixture (road row y=5, water at (6,6)), surplus demand 12 delivers
  // exactly 12, and the 350-demand deficit delivers 300 on the first pass
  // (150 storage + 150 production) then 150 steady-state. Wastewater
  // inflow must be floor(delivered * 4 / 5) of these delivered volumes —
  // never demand or production.
  const surplus = waterFixture();
  const surplusPass = surplus.system.advance(10, [building('r', 4, 4, 'residential'), building('c', 5, 4, 'commercial')]);
  assert.equal(surplusPass.deliveredUnits, 12);
  assert.equal(Math.floor((surplusPass.perBuilding['r']?.deliveredUnits ?? 0) * 4 / 5), 4);
  assert.equal(Math.floor((surplusPass.perBuilding['c']?.deliveredUnits ?? 0) * 4 / 5), 5);

  const deficit = waterFixture();
  const buildings = Array.from({ length: 70 }, (_, i) => building(`r${i}`, 2 + (i % 36), 4, 'residential'));
  const first = deficit.system.advance(10, buildings);
  assert.equal(first.deliveredUnits, 300);
  assert.equal(first.deliveredUnits, Object.values(first.perBuilding).reduce((sum, row) => sum + row.deliveredUnits, 0));
});

test('legacy water evaluation pins pro-rata shortfall, orphan facility, and unconnected building', () => {
  const terrain = flatTerrain(40, 10);
  const treasury = new TreasurySystem(100_000);
  const roads = new RoadSystem(terrain);
  roads.placePath(Array.from({ length: 34 }, (_, i) => ({ x: i + 2, y: 5 })), 'local', treasury);
  const utilities = new UtilitySystem(terrain, roads);
  assert.equal(utilities.placeFacility('water', 6, 6, treasury).ok, true);
  // 31 residential fixtures fall back to residential_cottage waterDemand 5 => 155 total.
  const buildings = Array.from({ length: 31 }, (_, i) => building(`r${i}`, 2 + i, 4, 'residential'));
  const shortfall = utilities.evaluate(buildings);
  assert.equal(shortfall.water.demand, 155);
  assert.equal(shortfall.water.production, 150);
  assert.equal(shortfall.water.served + shortfall.water.unserved, shortfall.water.demand);
  for (const b of buildings) assert.equal(shortfall.perBuilding[b.id]?.water, 150 / 155);

  const disconnected = utilities.evaluate([...buildings, building('far', 2, 0, 'residential')]);
  assert.equal(disconnected.perBuilding['far']?.water, 0);

  assert.ok(roads.remove(6, 5));
  const orphaned = utilities.evaluate(buildings);
  assert.equal(orphaned.water.production, 0);
  for (const b of buildings) assert.equal(orphaned.perBuilding[b.id]?.water, 0);
});

function buildingWithDefinition(id: string, x: number, y: number, zone: Building['zone'], definitionId: string): Building {
  return { ...building(id, x, y, zone), definitionId };
}

function waterFixture(waterCount = 1) {
  const terrain = flatTerrain(40, 10);
  const treasury = new TreasurySystem(1_000_000);
  const roads = new RoadSystem(terrain);
  roads.placePath(Array.from({ length: 36 }, (_, i) => ({ x: i + 2, y: 5 })), 'local', treasury);
  const utilities = new UtilitySystem(terrain, roads);
  for (let i = 0; i < waterCount; i++) assert.equal(utilities.placeFacility('water', 6 + i * 3, 6, treasury).ok, true);
  return { terrain, treasury, roads, utilities, system: new WaterSupplySystem(roads, utilities) };
}

type WaterPassRow = WaterSupplyPass['facilities'][number];
type MutableWaterPass = {
  tick: number;
  perBuilding: Record<string, { demandUnits: number; deliveredUnits: number; alternateDeliveredUnits: number; ratio: number }>;
  facilities: Array<{ -readonly [Key in keyof WaterPassRow]: WaterPassRow[Key] }>;
  productionUnits: number; deliveredUnits: number; alternateDeliveredUnits: number; unservedUnits: number; spilledUnits: number;
};

function mutablePass(pass: ReturnType<WaterSupplySystem['advance']>): MutableWaterPass {
  return structuredClone(pass) as unknown as MutableWaterPass;
}

function assertWaterConservation(pass: ReturnType<WaterSupplySystem['advance']>, storageBefore: ReadonlyMap<string, number>) {
  for (const row of pass.facilities) {
    const before = storageBefore.get(row.facilityId) ?? 0;
    assert.equal(before + row.productionUnits, row.deliveredUnits + row.storageUnits + row.spilledUnits, `conservation for ${row.facilityId}`);
  }
  assert.equal(pass.productionUnits, pass.facilities.reduce((s, r) => s + r.productionUnits, 0));
  assert.equal(pass.deliveredUnits, pass.facilities.reduce((s, r) => s + r.deliveredUnits, 0));
  assert.equal(pass.spilledUnits, pass.facilities.reduce((s, r) => s + r.spilledUnits, 0));
}

function waterBackupFixture() {
  const terrain = flatTerrain(40, 12);
  const treasury = new TreasurySystem(1_000_000);
  const roads = new RoadSystem(terrain);
  for (const y of [5, 7]) {
    assert.equal(roads.placePath(Array.from({ length: 34 }, (_, i) => ({ x: i + 2, y })), 'local', treasury).ok, true);
  }
  const utilities = new UtilitySystem(terrain, roads);
  assert.equal(utilities.placeFacility('water', 8, 4, treasury).ok, true);
  assert.equal(utilities.placeFacility('water', 31, 8, treasury).ok, true);
  const system = new WaterSupplySystem(roads, utilities);
  const zeroReserves = { facilities: utilities.listFacilities().map(({ id: facilityId }) => ({ facilityId, storageUnits: 0 })) };
  system.restore(zeroReserves, utilities.listFacilities());
  const cottages = (prefix: string, y: number, count: number, offset = 2) =>
    Array.from({ length: count }, (_, i) => building(`${prefix}-${i}`, i + offset, y, 'residential'));
  const buildings = [
    ...cottages('north-east', 4, 27, 9),
    ...cottages('north-west', 4, 3),
    ...cottages('dual', 6, 10),
    ...cottages('south', 8, 28),
    building('isolated', 2, 0, 'residential'),
  ];
  return { roads, treasury, utilities, system, zeroReserves, buildings };
}

test('water backup fills a deficit from another frontage without diverting primary service', () => {
  const { utilities, roads, system, buildings } = waterBackupFixture();
  const before = new Map(system.snapshot().facilities.map((item) => [item.facilityId, item.storageUnits]));
  const pass = system.advance(10, buildings);
  assert.equal(pass.alternateDeliveredUnits, 10, 'only the south plant’s spare ten units may be reassigned');
  assert.equal(pass.deliveredUnits, 300);
  assert.equal(pass.unservedUnits, 45);
  assert.equal(pass.perBuilding['isolated']?.deliveredUnits, 0);
  assert.equal(pass.perBuilding['dual-0']?.deliveredUnits, 5);
  assert.equal(pass.perBuilding['dual-0']?.alternateDeliveredUnits, 1);
  assert.equal(pass.perBuilding['south-0']?.deliveredUnits, 5);
  assert.equal(pass.perBuilding['south-0']?.alternateDeliveredUnits, 0);
  assert.deepEqual(pass.facilities.map((row) => [row.zoneDemandUnits, row.zoneDeliveredUnits, row.deliveredUnits, row.alternateDeliveredUnits]), [
    [200, 150, 150, 0],
    [140, 140, 150, 10],
  ]);
  assertWaterConservation(pass, before);
  assert.doesNotThrow(() => validateWaterSupply({ facilities: utilities.listFacilities(), snapshot: system.snapshot(), lastPass: pass }));
  const wastewater = new WastewaterSystem(roads, utilities).advance(10, buildings, pass);
  assert.equal(wastewater.perBuilding['dual-0']?.deliveredWaterUnits, 5);
  assert.equal(wastewater.perBuilding['dual-0']?.inflowUnits, 4, 'fallback water returns through the existing delivered-volume basis');
});

test('water backup disappears when alternate frontage is removed and resumes deterministically after restore', () => {
  const { utilities, system, roads, treasury, buildings } = waterBackupFixture();
  const pass = system.advance(10, buildings);
  assert.equal(pass.alternateDeliveredUnits, 10);
  for (let x = 2; x <= 11; x++) assert.ok(roads.remove(x, 7));
  const cutoff = system.advance(20, buildings);
  assert.equal(cutoff.alternateDeliveredUnits, 0);
  assert.equal(cutoff.perBuilding['dual-0']?.deliveredUnits, 4);
  assert.equal(cutoff.perBuilding['south-10']?.deliveredUnits, 5);
  assert.equal(system.diagnostics().componentIndexBuilds, 2);
  assert.equal(roads.placePath(Array.from({ length: 10 }, (_, i) => ({ x: i + 2, y: 7 })), 'local', treasury).ok, true);
  const saved = system.snapshot();
  const restored = new WaterSupplySystem(roads, utilities);
  restored.restore(saved, [...utilities.listFacilities()].reverse());
  assert.equal(restored.lastPass(), null);
  const resumed = system.advance(30, buildings);
  assert.equal(resumed.alternateDeliveredUnits, 10);
  assert.deepEqual(restored.advance(30, [...buildings].reverse()), resumed);
  assert.deepEqual(restored.snapshot(), system.snapshot());
});

test('water backup reroutes a flexible property to avoid stranding a constrained property', () => {
  const terrain = flatTerrain(90, 12);
  const treasury = new TreasurySystem(1_000_000);
  const roads = new RoadSystem(terrain);
  for (const [y, start, count] of [[4, 2, 85], [7, 2, 33], [7, 36, 35]] as const) {
    assert.equal(roads.placePath(Array.from({ length: count }, (_, i) => ({ x: start + i, y })), 'local', treasury).ok, true);
  }
  for (const [x, y] of [[10, 5], [35, 5], [34, 6], [36, 6]] as const) {
    assert.equal(roads.placePath([{ x, y }], 'local', treasury).ok, true);
  }
  const utilities = new UtilitySystem(terrain, roads);
  for (const [x, y] of [[3, 3], [31, 8], [65, 8]] as const) {
    assert.equal(utilities.placeFacility('water', x, y, treasury).ok, true);
  }
  const system = new WaterSupplySystem(roads, utilities);
  const facilities = utilities.listFacilities();
  system.restore({ facilities: facilities.map(({ id: facilityId }) => ({ facilityId, storageUnits: 0 })) }, facilities);
  const buildings = [
    ...Array.from({ length: 58 }, (_, i) => building(`north-${i}`, i + 4, 3, 'residential')),
    building('a-flexible', 35, 6, 'residential'),
    building('b-constrained', 10, 6, 'residential'),
    ...[2, 36].flatMap((start) => Array.from({ length: 28 }, (_, i) =>
      building(`south-${start}-${i}`, start + i, 8, i < 24 ? 'residential' : 'commercial'))),
  ];
  const pass = system.advance(10, buildings);
  assert.equal(pass.alternateDeliveredUnits, 4, 'spare capacity in both secondary grids is useful');
  assert.deepEqual(pass.facilities.map((row) => row.alternateDeliveredUnits), [0, 2, 2]);
  assert.deepEqual(pass.perBuilding['a-flexible'], { demandUnits: 5, deliveredUnits: 5, alternateDeliveredUnits: 2, ratio: 1 });
  assert.deepEqual(pass.perBuilding['b-constrained'], { demandUnits: 5, deliveredUnits: 5, alternateDeliveredUnits: 2, ratio: 1 });
  assertWaterConservation(pass, new Map(facilities.map(({ id }) => [id, 0])));
});

test('water backup evidence cannot be duplicated or claimed by a disconnected plant', () => {
  const { system, utilities, buildings } = waterBackupFixture();
  const pass = system.advance(10, buildings);
  const facilities = utilities.listFacilities();
  const snapshot = system.snapshot();
  const wrongBuildingTotal = mutablePass(pass);
  const row = wrongBuildingTotal.perBuilding['dual-0'];
  assert.ok(row);
  row.alternateDeliveredUnits = 2;
  assert.throws(() => validateWaterSupply({ facilities, snapshot, lastPass: wrongBuildingTotal }), /building alternate delivery does not reconcile/);
  const badFacilityTotal = mutablePass(pass);
  const backupPlant = badFacilityTotal.facilities[1];
  assert.ok(backupPlant);
  backupPlant.alternateDeliveredUnits = 9;
  assert.throws(() => validateWaterSupply({ facilities, snapshot, lastPass: badFacilityTotal }), /facility alternate delivery does not reconcile/);
  backupPlant.alternateDeliveredUnits = 10;
  backupPlant.productionUnits = 0;
  assert.throws(() => validateWaterSupply({ facilities, snapshot, lastPass: badFacilityTotal }), /non-producing facility/);
});

test('water pass surplus delivers all demand, keeps storage full, and spills the excess', () => {
  const { system, utilities } = waterFixture();
  const buildings = [building('r', 4, 4, 'residential'), building('c', 5, 4, 'commercial')]; // 5 + 7
  const pass = system.advance(10, buildings);
  assert.equal(pass.deliveredUnits, 12);
  assert.equal(pass.unservedUnits, 0);
  assert.equal(pass.productionUnits, 150);
  assert.equal(pass.spilledUnits, 138);
  assert.equal(pass.perBuilding['r']?.ratio, 1);
  assert.equal(pass.perBuilding['c']?.ratio, 1);
  assert.equal(pass.facilities[0]?.storageUnits, 150);
  assert.equal(utilities.listFacilities()[0]?.id, pass.facilities[0]?.facilityId);
  assertWaterConservation(pass, new Map([[pass.facilities[0]!.facilityId, 150]]));
});

test('water pass deficit drains storage, then settles at production per pass', () => {
  const { system } = waterFixture();
  // 70 residential cottages (5 each) = 350 demand in one zone.
  const buildings = Array.from({ length: 70 }, (_, i) => building(`r${i}`, 2 + (i % 36), 4, 'residential'));
  const facilityId = system.snapshot().facilities[0]!.facilityId;
  let before = new Map([[facilityId, 150]]);
  const first = system.advance(10, buildings);
  assert.equal(first.deliveredUnits, 300); // 150 storage + 150 production
  assert.ok(Object.values(first.perBuilding).some((row) => row.ratio < 1));
  assert.ok(Object.values(first.perBuilding).every((row) => row.deliveredUnits <= row.demandUnits));
  assert.equal(first.facilities[0]?.storageUnits, 0);
  assertWaterConservation(first, before);
  before = new Map([[facilityId, 0]]);
  const second = system.advance(20, buildings);
  assert.equal(second.deliveredUnits, 150);
  assert.equal(second.facilities[0]?.storageUnits, 0);
  assertWaterConservation(second, before);
  const third = system.advance(30, buildings);
  assert.equal(third.deliveredUnits, 150);
  assert.equal(third.unservedUnits, 350 - 150);
});

test('apportionment is largest-remainder exact in integers', () => {
  const delivered = apportionWaterUnits([
    { buildingId: 'a', demandUnits: 5 },
    { buildingId: 'b', demandUnits: 14 },
    { buildingId: 'c', demandUnits: 34 },
  ], 30);
  // floors 2,7,19 (remainders 44,49,13 over 53); leftover 2 to b then a.
  assert.deepEqual([...delivered.entries()].sort(), [['a', 3], ['b', 8], ['c', 19]]);
  assert.throws(() => apportionWaterUnits([{ buildingId: 'a', demandUnits: 1.5 }], 1));
  assert.throws(() => apportionWaterUnits([{ buildingId: 'a', demandUnits: -1 }], 0));
  assert.throws(() => apportionWaterUnits([{ buildingId: 'a', demandUnits: 5 }], 0.5));
  assert.throws(() => apportionWaterUnits([{ buildingId: 'a', demandUnits: 5 }], 6));
  assert.throws(() => apportionWaterUnits([{ buildingId: 'a', demandUnits: 5 }, { buildingId: 'a', demandUnits: 5 }], 5));
  assert.deepEqual([...apportionWaterUnits([], 0).entries()], []);
});

test('water pass draws zone delivery from facilities in id order', () => {
  const { system } = waterFixture(2);
  const buildings = Array.from({ length: 70 }, (_, i) => building(`r${i}`, 2 + (i % 36), 4, 'residential')); // 350
  const pass = system.advance(10, buildings);
  assert.equal(pass.deliveredUnits, 350);
  assert.equal(pass.facilities.length, 2);
  assert.equal(pass.facilities[0]?.deliveredUnits, 300);
  assert.equal(pass.facilities[0]?.storageUnits, 0);
  assert.equal(pass.facilities[1]?.deliveredUnits, 50);
  assert.equal(pass.facilities[1]?.storageUnits, 150);
  assert.equal(pass.facilities[1]?.spilledUnits, 100);
});

test('orphan water facility freezes storage and produces nothing', () => {
  const { system, roads } = waterFixture();
  // Drain a little first so frozen storage is observable below capacity.
  const big = Array.from({ length: 40 }, (_, i) => building(`r${i}`, 2 + (i % 36), 4, 'residential')); // 200
  system.advance(10, big);
  const frozen = system.snapshot().facilities[0]!.storageUnits;
  assert.ok(frozen < 150);
  assert.ok(roads.remove(6, 5));
  const pass = system.advance(20, big);
  assert.equal(pass.productionUnits, 0);
  assert.equal(pass.deliveredUnits, 0);
  assert.equal(pass.facilities[0]?.storageUnits, frozen);
  assert.equal(pass.facilities[0]?.spilledUnits, 0);
  for (const b of big) assert.equal(pass.perBuilding[b.id]?.ratio, 0);
});

test('new water facility syncs full in snapshot before any pass', () => {
  const { system, utilities } = waterFixture();
  const snapshot = system.snapshot();
  assert.equal(snapshot.facilities.length, 1);
  assert.equal(snapshot.facilities[0]?.facilityId, utilities.listFacilities()[0]?.id);
  assert.equal(snapshot.facilities[0]?.storageUnits, 150);
  assert.equal(system.facilityView(snapshot.facilities[0]!.facilityId)?.storageUnits, 150);
  assert.equal(system.facilityView('utility:999'), null);
  assert.equal(system.lastPass(), null);
});

test('water snapshot restore round-trips and rejects corrupt input atomically', () => {
  const { system, utilities } = waterFixture();
  assert.equal(utilities.placeFacility('power', 12, 6, new TreasurySystem(100_000)).ok, true);
  const buildings = Array.from({ length: 40 }, (_, i) => building(`r${i}`, 2 + (i % 36), 4, 'residential'));
  system.advance(10, buildings);
  const saved = system.snapshot();
  assert.ok((saved.facilities[0]?.storageUnits ?? 150) < 150);
  system.restore(saved, utilities.listFacilities());
  assert.deepEqual(system.snapshot(), saved);

  const waterId = saved.facilities[0]!.facilityId;
  const powerId = utilities.listFacilities().find((f) => f.type === 'power')!.id;
  const corrupt: unknown[] = [
    { facilities: [{ facilityId: 'utility:999', storageUnits: 10 }] },
    { facilities: [{ facilityId: waterId, storageUnits: 10 }, { facilityId: waterId, storageUnits: 20 }] },
    { facilities: [{ facilityId: powerId, storageUnits: 10 }] },
    { facilities: [{ facilityId: waterId, storageUnits: 1.5 }] },
    { facilities: [{ facilityId: waterId, storageUnits: -1 }] },
    { facilities: [{ facilityId: waterId, storageUnits: 151 }] },
    { facilities: 'none' },
    { facilities: [42] },
    { facilities: [] },
    null,
  ];
  for (const bad of corrupt) {
    const before = system.snapshot();
    assert.throws(() => system.restore(bad as never, utilities.listFacilities()));
    assert.deepEqual(system.snapshot(), before);
  }
});

test('water snapshot and facilityView are pure reads: no seeding or pruning on read paths', () => {
  const { system, utilities } = waterFixture();
  const buildings = Array.from({ length: 40 }, (_, i) => building(`r${i}`, 2 + (i % 36), 4, 'residential'));
  system.advance(10, buildings);
  const drained = system.snapshot().facilities[0]!.storageUnits;
  assert.ok(drained < 150);
  const facilities = utilities.listFacilities();
  const nextId = utilities.getNextId();

  // Snapshot/view during a facilities-list absence must not prune the
  // stored level: reads derive their answer, only the advance pass syncs.
  utilities.restore([], nextId);
  assert.deepEqual(system.snapshot().facilities, []);
  assert.equal(system.facilityView(facilities[0]!.id), null);
  utilities.restore(facilities, nextId);
  assert.equal(system.snapshot().facilities[0]!.storageUnits, drained, 'read paths neither seeded nor pruned storage');
  assert.equal(system.facilityView(facilities[0]!.id)?.storageUnits, drained);

  // A facility placed since the last pass reads as full without being seeded:
  // removing it again and restoring the list still derives the drained level
  // for the original facility, and a second placed facility derives full.
  const second = waterFixture();
  assert.equal(second.system.snapshot().facilities[0]!.storageUnits, 150);
  assert.equal(second.system.facilityView(second.utilities.listFacilities()[0]!.id)?.storageUnits, 150);
});

test('water component index caches by revision and rebuilds once after road change', () => {
  const { system, roads, treasury } = waterFixture();
  const buildings = [building('r', 4, 4, 'residential')];
  system.advance(10, buildings);
  system.advance(20, buildings);
  assert.equal(system.diagnostics().componentIndexBuilds, 1);
  assert.equal(system.diagnostics().passes, 2);
  assert.equal(system.diagnostics().lastPassTick, 20);
  assert.equal(roads.placePath([{ x: 38, y: 5 }], 'local', treasury).ok, true);
  system.advance(30, buildings);
  assert.equal(system.diagnostics().componentIndexBuilds, 2);
  system.snapshot();
  assert.equal(system.diagnostics().componentIndexBuilds, 2);
});

function wastewaterFixture(waterCount = 1) {
  const base = waterFixture(waterCount);
  return { ...base, wastewater: new WastewaterSystem(base.roads, base.utilities) };
}

function fakeWaterPass(deliveredByBuilding: Readonly<Record<string, number>>, tick = 10): WaterSupplyPass {
  const perBuilding: Record<string, WaterSupplyPass['perBuilding'][string]> = {};
  let deliveredUnits = 0;
  for (const [buildingId, deliveredUnitsValue] of Object.entries(deliveredByBuilding)) {
    perBuilding[buildingId] = { demandUnits: deliveredUnitsValue, deliveredUnits: deliveredUnitsValue, alternateDeliveredUnits: 0, ratio: deliveredUnitsValue > 0 ? 1 : 0 };
    deliveredUnits += deliveredUnitsValue;
  }
  return {
    tick, perBuilding, facilities: [], productionUnits: 0, deliveredUnits, alternateDeliveredUnits: 0, unservedUnits: 0, spilledUnits: 0,
  };
}

test('wastewater surplus collects and treats all inflow and queues nothing', () => {
  const { wastewater, utilities } = wastewaterFixture();
  const buildings = [building('r', 4, 4, 'residential'), building('c', 5, 4, 'commercial')];
  const pass = wastewater.advance(10, buildings, fakeWaterPass({ r: 5, c: 7 }));
  // inflow = floor(delivered * 4 / 5): r 4, c 5.
  assert.equal(pass.inflowUnits, 9);
  assert.equal(pass.collectedUnits, 9);
  assert.equal(pass.treatedUnits, 9);
  assert.equal(pass.dischargedUnits, 9);
  assert.equal(pass.untreatedDischargeUnits, 0);
  assert.equal(pass.uncollectedUnits, 0);
  assert.equal(pass.pendingUnits, 0);
  assert.equal(pass.perBuilding['r']?.inflowUnits, 4);
  assert.equal(pass.perBuilding['c']?.inflowUnits, 5);
  assert.equal(pass.perBuilding['r']?.collectedUnits, 4);
  assert.equal(pass.perBuilding['c']?.treatedUnits, 5);
  assert.equal(pass.facilities[0]?.zoneInflowUnits, 9);
  assert.equal(pass.facilities[0]?.facilityId, utilities.listFacilities()[0]?.id);
  assert.equal('untreatedOverflowUnits' in (pass.facilities[0] ?? {}), false, 'no always-zero facility overflow field');
  const before = new Map([[pass.facilities[0]!.facilityId, 0]]);
  for (const row of pass.facilities) {
    assert.equal((before.get(row.facilityId) ?? 0) + row.collectedUnits, row.treatedUnits + row.pendingUnits);
    assert.equal(row.dischargedUnits, row.treatedUnits);
  }
});

test('wastewater deficit queues pending wastewater then drains it when inflow stops', () => {
  const { wastewater } = wastewaterFixture();
  const buildings = Array.from({ length: 40 }, (_, i) => building(`b${i}`, 2 + (i % 36), 4, 'residential'));
  const delivered = Object.fromEntries(buildings.map((b) => [b.id, 5]));
  const facilityId = wastewater.snapshot().facilities[0]!.facilityId;
  // inflow 4 each = 160; treatment 150/pass queues 10.
  const first = wastewater.advance(10, buildings, fakeWaterPass(delivered, 10));
  assert.equal(first.inflowUnits, 160);
  assert.equal(first.collectedUnits, 160);
  assert.equal(first.treatedUnits, 150);
  assert.equal(first.facilities[0]?.pendingUnits, 10);
  assert.equal(first.untreatedDischargeUnits, 0);
  // No delivered water next pass: inflow 0, the queue drains through treatment.
  const second = wastewater.advance(20, buildings, fakeWaterPass(Object.fromEntries(buildings.map((b) => [b.id, 0])), 20));
  assert.equal(second.inflowUnits, 0);
  assert.equal(second.collectedUnits, 0);
  assert.equal(second.treatedUnits, 10);
  assert.equal(second.facilities[0]?.pendingUnits, 0);
  assert.equal(wastewater.snapshot().facilities[0]?.facilityId, facilityId);
});

test('wastewater zone excess beyond treatment plus queue discharges untreated', () => {
  const { wastewater } = wastewaterFixture();
  const buildings = Array.from({ length: 100 }, (_, i) => building(`b${i}`, 2 + (i % 36), 4, 'residential'));
  const delivered = Object.fromEntries(buildings.map((b) => [b.id, 5]));
  const pass = wastewater.advance(10, buildings, fakeWaterPass(delivered));
  // inflow 400; one facility accepts treatment 150 + queue 150 = 300.
  assert.equal(pass.inflowUnits, 400);
  assert.equal(pass.collectedUnits, 300);
  assert.equal(pass.treatedUnits, 150);
  assert.equal(pass.facilities[0]?.pendingUnits, 150);
  assert.equal(pass.uncollectedUnits, 100);
  assert.equal(pass.untreatedDischargeUnits, 100);
  assert.equal(pass.untreatedDischargeUnits, pass.uncollectedUnits, 'zone excess is reported only as uncollected');
  assert.equal(pass.dischargedUnits, 150);
  // Per-building collected apportions 300 over inflow 4 each: exactly 3 each.
  for (const b of buildings) assert.equal(pass.perBuilding[b.id]?.collectedUnits, 3);
  assert.equal(Object.values(pass.perBuilding).reduce((s, r) => s + r.treatedUnits, 0), 150);
});

test('wastewater per-building apportionment is largest-remainder exact over inflow', () => {
  // Independent derivation, from first principles in integer arithmetic:
  // floor shares of `total` over the weights, then one leftover unit each
  // to the largest remainders (ties by building id). Nothing here calls
  // the production apportionment helper.
  const largestRemainder = (weights: Readonly<Record<string, number>>, total: number): Record<string, number> => {
    const ids = Object.keys(weights).sort();
    const totalWeight = ids.reduce((sum, id) => sum + (weights[id] ?? 0), 0);
    const expected: Record<string, number> = {};
    const remainders: Array<{ id: string; remainder: number }> = [];
    let assigned = 0;
    for (const id of ids) {
      const weight = weights[id] ?? 0;
      const numerator = weight * total;
      const floor = Math.floor(numerator / totalWeight);
      expected[id] = floor;
      assigned += floor;
      remainders.push({ id, remainder: numerator - floor * totalWeight });
    }
    remainders.sort((left, right) => right.remainder - left.remainder || (left.id < right.id ? -1 : 1));
    for (let i = 0; i < total - assigned; i++) {
      const target = remainders[i]!;
      expected[target.id] = (expected[target.id] ?? 0) + 1;
    }
    return expected;
  };

  const { wastewater } = wastewaterFixture();
  const buildings = [
    building('a', 4, 4, 'residential'),
    building('b', 5, 4, 'residential'),
    building('c', 6, 4, 'residential'),
  ];
  // delivered chosen so inflow = floor(delivered*4/5) is 50 / 140 / 340 (=530).
  const pass = wastewater.advance(10, buildings, fakeWaterPass({ a: 63, b: 175, c: 425 }));
  assert.equal(pass.inflowUnits, 530);
  assert.equal(pass.collectedUnits, 300);
  assert.equal(pass.treatedUnits, 150);
  const weights = { a: 50, b: 140, c: 340 };
  const expectedCollected = largestRemainder(weights, pass.collectedUnits);
  const expectedTreated = largestRemainder(weights, pass.treatedUnits);
  assert.equal(Object.values(expectedCollected).reduce((sum, value) => sum + value, 0), 300);
  assert.equal(Object.values(expectedTreated).reduce((sum, value) => sum + value, 0), 150);
  for (const b of buildings) {
    assert.equal(pass.perBuilding[b.id]?.inflowUnits, weights[b.id as keyof typeof weights]);
    assert.equal(pass.perBuilding[b.id]?.collectedUnits, expectedCollected[b.id], `collected for ${b.id}`);
    assert.equal(pass.perBuilding[b.id]?.treatedUnits, expectedTreated[b.id], `treated for ${b.id}`);
  }
});

test('wastewater allocates zone collection treatment-first in facility id order', () => {
  const { wastewater } = wastewaterFixture(2);
  const buildings = Array.from({ length: 100 }, (_, i) => building(`b${i}`, 2 + (i % 36), 4, 'residential'));
  const delivered = Object.fromEntries(buildings.map((b) => [b.id, 5]));
  const pass = wastewater.advance(10, buildings, fakeWaterPass(delivered));
  assert.equal(pass.inflowUnits, 400);
  assert.equal(pass.facilities.length, 2);
  // Round 1 fills treatment space (150 each); round 2 queues the remaining
  // 100 at the first facility (its queue space comes first in id order).
  assert.equal(pass.facilities[0]?.collectedUnits, 250);
  assert.equal(pass.facilities[0]?.treatedUnits, 150);
  assert.equal(pass.facilities[0]?.pendingUnits, 100);
  assert.equal(pass.facilities[1]?.collectedUnits, 150);
  assert.equal(pass.facilities[1]?.treatedUnits, 150);
  assert.equal(pass.facilities[1]?.pendingUnits, 0);
  assert.equal(pass.untreatedDischargeUnits, 0);
});

test('orphan wastewater facility freezes its queue and collects nothing', () => {
  const { wastewater, roads } = wastewaterFixture();
  const buildings = Array.from({ length: 40 }, (_, i) => building(`b${i}`, 2 + (i % 36), 4, 'residential'));
  const delivered = Object.fromEntries(buildings.map((b) => [b.id, 5]));
  wastewater.advance(10, buildings, fakeWaterPass(delivered, 10));
  assert.equal(wastewater.snapshot().facilities[0]?.pendingUnits, 10);
  assert.ok(roads.remove(6, 5));
  const pass = wastewater.advance(20, buildings, fakeWaterPass(delivered, 20));
  assert.equal(pass.collectedUnits, 0);
  assert.equal(pass.treatedUnits, 0);
  assert.equal(pass.facilities[0]?.pendingUnits, 10);
  assert.equal(pass.inflowUnits, 160);
  assert.equal(pass.untreatedDischargeUnits, 160);
});

test('wastewater advance is atomic: a late throw leaves queues, lastPass and counter unchanged', () => {
  const { wastewater } = wastewaterFixture();
  const buildings = [building('r', 4, 4, 'residential')];
  const baseline = wastewater.advance(10, buildings, fakeWaterPass({ r: 5 }, 10));
  const snapshotBefore = wastewater.snapshot();
  assert.equal(wastewater.diagnostics().passes, 1);

  // Injected late throw: the building's id getter throws on the read during
  // per-building assembly, after facility processing has computed new
  // queues. With a single building, id reads before assembly are the sort
  // (1), the seen loop (3), the info loop (2) and the zone entry (1); the
  // assembly read is the 8th.
  let idReads = 0;
  const evil = new Proxy(building('r', 4, 4, 'residential'), {
    get(target, property, receiver) {
      if (property === 'id') {
        idReads += 1;
        if (idReads >= 8) throw new Error('injected late throw');
      }
      return Reflect.get(target, property, receiver);
    },
  });
  // Delivered 500 => inflow 400, which would queue 150 if the pass committed.
  assert.throws(() => wastewater.advance(20, [evil], fakeWaterPass({ r: 500 }, 20)), /injected late throw/);
  assert.deepEqual(wastewater.snapshot(), snapshotBefore, 'queues unchanged after a failed advance');
  assert.equal(wastewater.lastPass(), baseline, 'lastPass unchanged after a failed advance');
  assert.equal(wastewater.diagnostics().passes, 1, 'pass counter unchanged after a failed advance');
  assert.equal(wastewater.diagnostics().lastPassTick, 10);
});

test('wastewater with no water pass yet has zero inflow', () => {
  const { wastewater } = wastewaterFixture();
  const buildings = [building('r', 4, 4, 'residential')];
  const pass = wastewater.advance(10, buildings, null);
  assert.equal(pass.inflowUnits, 0);
  assert.equal(pass.treatedUnits, 0);
  assert.equal(pass.perBuilding['r']?.deliveredWaterUnits, 0);
  assert.equal(pass.perBuilding['r']?.inflowUnits, 0);
});

test('wastewater advance rejects a stale water pass and leaves state unchanged', () => {
  const { wastewater } = wastewaterFixture();
  const buildings = [building('r', 4, 4, 'residential')];
  const snapshotBefore = wastewater.snapshot();
  // Earlier pass tick, later pass tick, and fractional pass tick all throw.
  assert.throws(() => wastewater.advance(20, buildings, fakeWaterPass({ r: 5 }, 10)), /stale water pass/);
  assert.throws(() => wastewater.advance(20, buildings, fakeWaterPass({ r: 5 }, 30)), /stale water pass/);
  const fractional = { ...fakeWaterPass({ r: 5 }, 20), tick: 20.5 } as unknown as WaterSupplyPass;
  assert.throws(() => wastewater.advance(20, buildings, fractional), /safe integer/);
  assert.deepEqual(wastewater.snapshot(), snapshotBefore);
  assert.equal(wastewater.lastPass(), null);
  assert.equal(wastewater.diagnostics().passes, 0);
  // A matching pass tick is accepted.
  const pass = wastewater.advance(20, buildings, fakeWaterPass({ r: 5 }, 20));
  assert.equal(pass.tick, 20);
  assert.equal(pass.inflowUnits, 4);
});

test('rolled-back core shape: wastewater advance with a null water pass runs with zero inflow', () => {
  const core = buildDeficitCore(SimulationCore);
  core.step(50);
  // Checkpoint/hydration restore clears the water lastPass; simulate that
  // shape directly: advanceWastewater must tolerate null (zero inflow),
  // which is the documented rule beside the stale-pass throw.
  core.waterSupply.restore(core.waterSupply.snapshot(), core.utilities.listFacilities());
  assert.equal(core.waterSupply.lastPass(), null);
  core.advanceWastewater(50);
  const pass = core.wastewater.lastPass();
  assert.ok(pass);
  assert.equal(pass.tick, 50);
  assert.equal(pass.inflowUnits, 0);
  assert.equal(pass.treatedUnits, 0);
});

test('wastewater inflow follows real delivered water: unconnected building returns nothing', () => {
  const { wastewater, system } = wastewaterFixture();
  const buildings = [building('r', 4, 4, 'residential'), building('far', 2, 0, 'residential')];
  const waterPass = system.advance(10, buildings);
  assert.equal(waterPass.perBuilding['far']?.deliveredUnits, 0);
  const pass = wastewater.advance(10, buildings, waterPass);
  assert.equal(pass.perBuilding['r']?.inflowUnits, 4);
  assert.equal(pass.perBuilding['far']?.inflowUnits, 0);
  assert.equal(pass.inflowUnits, 4);
});

test('new wastewater facility syncs an empty queue in snapshot before any pass', () => {
  const { wastewater, utilities } = wastewaterFixture();
  const snapshot = wastewater.snapshot();
  assert.equal(snapshot.facilities.length, 1);
  assert.equal(snapshot.facilities[0]?.facilityId, utilities.listFacilities()[0]?.id);
  assert.equal(snapshot.facilities[0]?.pendingUnits, 0);
  assert.equal(wastewater.facilityView(snapshot.facilities[0]!.facilityId)?.pendingUnits, 0);
  assert.equal(wastewater.facilityView('utility:999'), null);
  assert.equal(wastewater.lastPass(), null);
});

test('wastewater snapshot restore round-trips and rejects corrupt input atomically', () => {
  const { wastewater, utilities } = wastewaterFixture();
  assert.equal(utilities.placeFacility('power', 12, 6, new TreasurySystem(100_000)).ok, true);
  const buildings = Array.from({ length: 40 }, (_, i) => building(`b${i}`, 2 + (i % 36), 4, 'residential'));
  wastewater.advance(10, buildings, fakeWaterPass(Object.fromEntries(buildings.map((b) => [b.id, 5]))));
  const saved = wastewater.snapshot();
  assert.equal(saved.facilities[0]?.pendingUnits, 10);
  wastewater.restore(saved, utilities.listFacilities());
  assert.deepEqual(wastewater.snapshot(), saved);

  const waterId = saved.facilities[0]!.facilityId;
  const powerId = utilities.listFacilities().find((f) => f.type === 'power')!.id;
  const corrupt: unknown[] = [
    { facilities: [{ facilityId: 'utility:999', pendingUnits: 10 }] },
    { facilities: [{ facilityId: waterId, pendingUnits: 10 }, { facilityId: waterId, pendingUnits: 20 }] },
    { facilities: [{ facilityId: powerId, pendingUnits: 10 }] },
    { facilities: [{ facilityId: waterId, pendingUnits: 1.5 }] },
    { facilities: [{ facilityId: waterId, pendingUnits: -1 }] },
    { facilities: [{ facilityId: waterId, pendingUnits: 151 }] },
    { facilities: 'none' },
    { facilities: [42] },
    { facilities: [] },
    null,
  ];
  for (const bad of corrupt) {
    const before = wastewater.snapshot();
    assert.throws(() => wastewater.restore(bad as never, utilities.listFacilities()));
    assert.deepEqual(wastewater.snapshot(), before);
  }
});

test('wastewater restore preserves V27 compatibility with reordered records and extra keys', () => {
  const { wastewater, utilities } = wastewaterFixture(2);
  const valid = wastewater.snapshot();
  assert.equal(valid.facilities.length, 2);
  const facilityRecords = valid.facilities as Array<{ facilityId: string; pendingUnits: number }>;
  const first = facilityRecords[0]!;
  const second = facilityRecords[1]!;

  const legacyCompatible = {
    facilities: [
      { facilityId: second.facilityId, pendingUnits: 7, legacyExtra: 'accepted' },
      { facilityId: first.facilityId, pendingUnits: 3 },
    ],
  };
  wastewater.restore(legacyCompatible as never, utilities.listFacilities());
  assert.deepEqual(wastewater.snapshot().facilities, [
    { facilityId: first.facilityId, pendingUnits: 3 },
    { facilityId: second.facilityId, pendingUnits: 7 },
  ]);

  const missingKey = {
    facilities: [
      { facilityId: first.facilityId },
      { facilityId: second.facilityId, pendingUnits: 0 },
    ],
  };
  const beforeMissing = wastewater.snapshot();
  assert.throws(() => wastewater.restore(missingKey as never, utilities.listFacilities()), /pending/);
  assert.deepEqual(wastewater.snapshot(), beforeMissing);

  wastewater.restore(valid, utilities.listFacilities());
  assert.deepEqual(wastewater.snapshot(), valid);
});

test('wastewater snapshot and facilityView are pure reads: no seeding or pruning on read paths', () => {
  const { wastewater, utilities } = wastewaterFixture();
  const buildings = Array.from({ length: 40 }, (_, i) => building(`b${i}`, 2 + (i % 36), 4, 'residential'));
  wastewater.advance(10, buildings, fakeWaterPass(Object.fromEntries(buildings.map((b) => [b.id, 5]))));
  assert.equal(wastewater.snapshot().facilities[0]?.pendingUnits, 10);
  const facilities = utilities.listFacilities();
  const nextId = utilities.getNextId();

  utilities.restore([], nextId);
  assert.deepEqual(wastewater.snapshot().facilities, []);
  assert.equal(wastewater.facilityView(facilities[0]!.id), null);
  utilities.restore(facilities, nextId);
  assert.equal(wastewater.snapshot().facilities[0]?.pendingUnits, 10, 'read paths neither seeded nor pruned the queue');
  assert.equal(wastewater.facilityView(facilities[0]!.id)?.pendingUnits, 10);
});

test('wastewater component index caches by revision and rebuilds once after road change', () => {
  const { wastewater, roads, treasury } = wastewaterFixture();
  const buildings = [building('r', 4, 4, 'residential')];
  wastewater.advance(10, buildings, fakeWaterPass({ r: 5 }, 10));
  wastewater.advance(20, buildings, fakeWaterPass({ r: 5 }, 20));
  assert.equal(wastewater.diagnostics().componentIndexBuilds, 1);
  assert.equal(wastewater.diagnostics().passes, 2);
  assert.equal(wastewater.diagnostics().lastPassTick, 20);
  assert.equal(roads.placePath([{ x: 38, y: 5 }], 'local', treasury).ok, true);
  wastewater.advance(30, buildings, fakeWaterPass({ r: 5 }, 30));
  assert.equal(wastewater.diagnostics().componentIndexBuilds, 2);
  wastewater.snapshot();
  assert.equal(wastewater.diagnostics().componentIndexBuilds, 2);
});

type MutableWastewaterPass = {
  tick: number;
  perBuilding: Record<string, { deliveredWaterUnits: number; inflowUnits: number; collectedUnits: number; treatedUnits: number }>;
  facilities: Array<{
    facilityId: string; collectedUnits: number; treatedUnits: number; dischargedUnits: number;
    pendingUnits: number;
    zoneInflowUnits: number; zoneCollectedUnits: number; zoneTreatedUnits: number;
  }>;
  inflowUnits: number; collectedUnits: number; treatedUnits: number; dischargedUnits: number;
  untreatedDischargeUnits: number; uncollectedUnits: number; pendingUnits: number;
};

function mutableWastewaterPass(pass: ReturnType<WastewaterSystem['advance']>): MutableWastewaterPass {
  return structuredClone(pass) as unknown as MutableWastewaterPass;
}

test('validateWastewater accepts valid surplus, queueing, and draining passes and a null pass', () => {
  const { wastewater, utilities } = wastewaterFixture();
  const buildings = Array.from({ length: 40 }, (_, i) => building(`b${i}`, 2 + (i % 36), 4, 'residential'));
  const delivered = Object.fromEntries(buildings.map((b) => [b.id, 5]));
  const queued = wastewater.advance(10, buildings, fakeWaterPass(delivered, 10));
  assert.doesNotThrow(() => validateWastewater({ facilities: utilities.listFacilities(), snapshot: wastewater.snapshot(), lastPass: queued }));
  const drained = wastewater.advance(20, buildings, fakeWaterPass(Object.fromEntries(buildings.map((b) => [b.id, 0])), 20));
  assert.equal(drained.treatedUnits, 10);
  assert.equal(Object.values(drained.perBuilding).reduce((s, r) => s + r.treatedUnits, 0), 0, 'backlog treatment is not attributed to current inflow');
  assert.doesNotThrow(() => validateWastewater({ facilities: utilities.listFacilities(), snapshot: wastewater.snapshot(), lastPass: drained }));
  assert.doesNotThrow(() => validateWastewater({ facilities: utilities.listFacilities(), snapshot: wastewater.snapshot(), lastPass: null }));
});

test('validateWastewater throws on every corrupt shape', () => {
  const { wastewater, utilities } = wastewaterFixture();
  const buildings = Array.from({ length: 40 }, (_, i) => building(`b${i}`, 2 + (i % 36), 4, 'residential'));
  const pass = wastewater.advance(10, buildings, fakeWaterPass(Object.fromEntries(buildings.map((b) => [b.id, 5]))));
  const facilities = utilities.listFacilities();
  const snapshot = wastewater.snapshot();
  const facilityId = snapshot.facilities[0]!.facilityId;
  const tamper = (mutate: (forged: MutableWastewaterPass) => void): MutableWastewaterPass => {
    const forged = mutableWastewaterPass(pass);
    mutate(forged);
    return forged;
  };
  const corruptInputs: Array<Parameters<typeof validateWastewater>[0]> = [
    { facilities, snapshot: { facilities: [{ facilityId: 'utility:999', pendingUnits: 1 }] }, lastPass: null },
    { facilities, snapshot: { facilities: [{ facilityId, pendingUnits: 1 }, { facilityId, pendingUnits: 2 }] }, lastPass: null },
    { facilities, snapshot: { facilities: [{ facilityId, pendingUnits: 151 }] }, lastPass: null },
    { facilities, snapshot: { facilities: [{ facilityId, pendingUnits: 1.5 }] }, lastPass: null },
    { facilities, snapshot: { facilities: [] }, lastPass: null },
    { facilities, snapshot, lastPass: tamper((f) => { f.untreatedDischargeUnits += 1; }) },
    { facilities, snapshot, lastPass: tamper((f) => { f.perBuilding['b0'] = { ...f.perBuilding['b0']!, inflowUnits: 99 }; }) },
    { facilities, snapshot, lastPass: tamper((f) => { f.perBuilding['b0'] = { ...f.perBuilding['b0']!, collectedUnits: 99 }; }) },
    { facilities, snapshot, lastPass: tamper((f) => { f.facilities[0] = { ...f.facilities[0]!, pendingUnits: 3 }; }) },
    { facilities, snapshot, lastPass: tamper((f) => { f.facilities[0] = { ...f.facilities[0]!, dischargedUnits: 1 }; }) },
    { facilities, snapshot, lastPass: tamper((f) => { f.facilities[0] = { ...f.facilities[0]!, treatedUnits: 151, dischargedUnits: 151 }; f.treatedUnits = 151; f.dischargedUnits = 151; }) },
    { facilities, snapshot, lastPass: tamper((f) => { f.facilities[0] = { ...f.facilities[0]!, collectedUnits: f.facilities[0]!.collectedUnits - 1 }; }) },
  ];
  for (const input of corruptInputs) assert.throws(() => validateWastewater(input));
});

test('validateWaterSupply accepts valid surplus and deficit passes and a null pass', () => {
  const { system, utilities } = waterFixture();
  const small = [building('r', 4, 4, 'residential')];
  const surplus = system.advance(10, small);
  assert.doesNotThrow(() => validateWaterSupply({ facilities: utilities.listFacilities(), snapshot: system.snapshot(), lastPass: surplus }));
  const big = Array.from({ length: 40 }, (_, i) => building(`r${i}`, 2 + (i % 36), 4, 'residential'));
  const deficit = system.advance(20, big);
  assert.doesNotThrow(() => validateWaterSupply({ facilities: utilities.listFacilities(), snapshot: system.snapshot(), lastPass: deficit }));
  assert.doesNotThrow(() => validateWaterSupply({ facilities: utilities.listFacilities(), snapshot: system.snapshot(), lastPass: null }));
});

test('validateWaterSupply throws on every corrupt shape', () => {
  const { system, utilities } = waterFixture();
  const buildings = [building('r', 4, 4, 'residential'), building('c', 5, 4, 'commercial')];
  const pass = system.advance(10, buildings);
  const facilities = utilities.listFacilities();
  const snapshot = system.snapshot();
  const facilityId = snapshot.facilities[0]!.facilityId;
  const corruptInputs: Array<Parameters<typeof validateWaterSupply>[0]> = [
    { facilities, snapshot: { facilities: [{ facilityId: 'utility:999', storageUnits: 1 }] }, lastPass: null },
    { facilities, snapshot: { facilities: [{ facilityId, storageUnits: 1 }, { facilityId, storageUnits: 2 }] }, lastPass: null },
    { facilities, snapshot: { facilities: [{ facilityId, storageUnits: 151 }] }, lastPass: null },
    { facilities, snapshot: { facilities: [{ facilityId, storageUnits: 1.5 }] }, lastPass: null },
    { facilities, snapshot: { facilities: [] }, lastPass: null },
    { facilities, snapshot, lastPass: { ...mutablePass(pass), spilledUnits: pass.spilledUnits + 1 } },
    { facilities, snapshot, lastPass: (() => { const forged = mutablePass(pass); forged.perBuilding['r'] = { demandUnits: 5, deliveredUnits: 6, alternateDeliveredUnits: 0, ratio: 6 / 5 }; return forged; })() },
    { facilities, snapshot, lastPass: (() => { const forged = mutablePass(pass); forged.facilities[0] = { ...forged.facilities[0]!, spilledUnits: 10_000 }; return forged; })() },
    { facilities, snapshot, lastPass: (() => { const forged = mutablePass(pass); forged.facilities[0] = { ...forged.facilities[0]!, storageUnits: 3 }; return forged; })() },
  ];
  for (const input of corruptInputs) assert.throws(() => validateWaterSupply(input));
});

test('validateWaterSupply throws when an unserved-zone building shows delivered units', () => {
  const { system, utilities, roads } = waterFixture();
  assert.ok(roads.remove(6, 5));
  const buildingRow = building('r', 4, 4, 'residential');
  const pass = system.advance(10, [buildingRow]);
  const forged = mutablePass(pass);
  forged.perBuilding['r'] = { demandUnits: 5, deliveredUnits: 1, alternateDeliveredUnits: 0, ratio: 1 / 5 };
  forged.deliveredUnits = 1;
  forged.unservedUnits = 4;
  assert.throws(() => validateWaterSupply({ facilities: utilities.listFacilities(), snapshot: system.snapshot(), lastPass: forged }));
});

test('live deficit core steps past many water invariants without throwing', () => {
  const core = buildDeficitCore(SimulationCore);
  assert.doesNotThrow(() => core.step(500));
  assert.doesNotThrow(() => serializeCore(core));
  assert.ok(core.waterSupply.lastPass());
});

test('water pass performance budget: topology rebuilds only on revision change', () => {
  const budgetRun = (passCount: number): void => {
    const terrain = flatTerrain(100, 100);
    const treasury = new TreasurySystem(1_000_000);
    const roads = new RoadSystem(terrain);
    assert.equal(roads.placePath(Array.from({ length: 100 }, (_, i) => ({ x: i, y: 50 })), 'local', treasury).ok, true);
    const utilities = new UtilitySystem(terrain, roads);
    for (const x of [10, 20, 30]) assert.equal(utilities.placeFacility('water', x, 51, treasury).ok, true);
    const system = new WaterSupplySystem(roads, utilities);
    // 80 residential cottages (5 units each) = 400 demand; 3 facilities produce 450/pass.
    const buildings = Array.from({ length: 80 }, (_, i) => building(`b${i}`, i, 49, 'residential'));
    for (let i = 0; i < passCount; i++) {
      const pass = system.advance((i + 1) * 10, buildings);
      assert.equal(pass.deliveredUnits, 400, 'steady surplus meets all demand');
      assert.equal(pass.unservedUnits, 0);
      system.snapshot();
    }
    assert.equal(system.diagnostics().passes, passCount);
    assert.equal(system.diagnostics().componentIndexBuilds, 1, 'no topology rebuilds in steady state');
    assert.equal(roads.placePath([{ x: 0, y: 51 }], 'local', treasury).ok, true);
    const afterExtension = system.advance((passCount + 1) * 10, buildings);
    assert.equal(afterExtension.deliveredUnits, 400);
    assert.equal(system.diagnostics().componentIndexBuilds, 2, 'exactly one rebuild after road extension');
    assert.equal(system.diagnostics().passes, passCount + 1);
  };
  budgetRun(10);
  budgetRun(100);
});

test('water backup handles 2,700 homes competing over independent spare grids without rebuilding topology', () => {
  const districts = 12;
  const roadsPerDistrict = 140;
  const terrain = flatTerrain(145, districts * 5);
  const treasury = new TreasurySystem(20_000_000);
  const roads = new RoadSystem(terrain);
  const utilities = new UtilitySystem(terrain, roads);
  const buildings: Building[] = [];
  for (let district = 0; district < districts; district++) {
    const base = district * 5;
    for (const y of [base + 1, base + 3]) {
      assert.equal(roads.placePath(Array.from({ length: roadsPerDistrict }, (_, i) => ({ x: i + 2, y })), 'local', treasury).ok, true);
    }
    assert.equal(utilities.placeFacility('water', 141, base, treasury).ok, true);
    assert.equal(utilities.placeFacility('water', 141, base + 4, treasury).ok, true);
    for (const [y, count] of [[base, 100], [base + 2, 100], [base + 4, 25]] as const) {
      for (let i = 0; i < count; i++) buildings.push(building(`${y}/${i}`, i + 2, y, 'residential'));
    }
  }
  const system = new WaterSupplySystem(roads, utilities);
  const facilities = utilities.listFacilities();
  system.restore({ facilities: facilities.map(({ id: facilityId }) => ({ facilityId, storageUnits: 0 })) }, facilities);
  assert.equal(buildings.length, 2_700);
  for (let i = 1; i <= 8; i++) {
    const pass = system.advance(i * 10, buildings);
    assert.equal(pass.deliveredUnits, districts * 300);
    assert.equal(pass.alternateDeliveredUnits, districts * 25);
    assert.equal(pass.unservedUnits, districts * 825);
    assert.equal(pass.spilledUnits, 0);
  }
  assert.equal(system.diagnostics().componentIndexBuilds, 1);
});

test('wastewater pass performance budget: topology rebuilds only on revision change', () => {
  const budgetRun = (passCount: number): void => {
    const terrain = flatTerrain(100, 100);
    const treasury = new TreasurySystem(1_000_000);
    const roads = new RoadSystem(terrain);
    assert.equal(roads.placePath(Array.from({ length: 100 }, (_, i) => ({ x: i, y: 50 })), 'local', treasury).ok, true);
    const utilities = new UtilitySystem(terrain, roads);
    for (const x of [10, 20, 30]) assert.equal(utilities.placeFacility('water', x, 51, treasury).ok, true);
    const system = new WastewaterSystem(roads, utilities);
    // 80 residential cottages delivered 5 each => inflow 4 each = 320;
    // 3 facilities treat 450/pass, so steady surplus treats all inflow.
    const buildings = Array.from({ length: 80 }, (_, i) => building(`b${i}`, i, 49, 'residential'));
    const delivered = Object.fromEntries(buildings.map((b) => [b.id, 5]));
    for (let i = 0; i < passCount; i++) {
      const pass = system.advance((i + 1) * 10, buildings, fakeWaterPass(delivered, (i + 1) * 10));
      assert.equal(pass.inflowUnits, 320, 'steady return flow');
      assert.equal(pass.collectedUnits, 320);
      assert.equal(pass.treatedUnits, 320, 'steady surplus treats all inflow');
      assert.equal(pass.dischargedUnits, 320);
      assert.equal(pass.pendingUnits, 0);
      assert.equal(pass.untreatedDischargeUnits, 0);
      system.snapshot();
    }
    assert.equal(system.diagnostics().passes, passCount);
    assert.equal(system.diagnostics().componentIndexBuilds, 1, 'no topology rebuilds in steady state');
    assert.equal(roads.placePath([{ x: 0, y: 51 }], 'local', treasury).ok, true);
    const afterExtension = system.advance((passCount + 1) * 10, buildings, fakeWaterPass(delivered, (passCount + 1) * 10));
    assert.equal(afterExtension.treatedUnits, 320);
    assert.equal(system.diagnostics().componentIndexBuilds, 2, 'exactly one rebuild after road extension');
    assert.equal(system.diagnostics().passes, passCount + 1);
  };
  budgetRun(10);
  budgetRun(100);
});

test('garbage backlog grows without landfill and clears with connected processing capacity', () => {
  const terrain = flatTerrain();
  const treasury = new TreasurySystem(100_000);
  const roads = new RoadSystem(terrain);
  roads.placePath(Array.from({ length: 10 }, (_, i) => ({ x: i + 2, y: 5 })), 'local', treasury);
  const utilities = new UtilitySystem(terrain, roads);
  const garbage = new GarbageSystem();
  const buildings = [building('r', 4, 4, 'residential')];
  const first = garbage.evaluate(buildings, roads, utilities.listFacilities());
  assert.equal(first.generated, 2);
  assert.equal(first.processed, 0);
  assert.equal(first.backlog, 2);
  utilities.placeFacility('landfill', 8, 6, treasury);
  const second = garbage.evaluate(buildings, roads, utilities.listFacilities());
  assert.equal(second.serviceRatio, 1);
  assert.equal(second.backlog, 0);
});

test('demand responds to housing/jobs/services/taxes rather than arbitrary values', () => {
  const demand = new DemandSystem();
  const healthy = demand.evaluate({ population: 10, housingCapacity: 10, workforce: 5, employed: 5, totalJobs: 8, powerRatio: 1, waterRatio: 1, garbageRatio: 1, taxRates: { residential: 0.1, commercial: 0.1, industrial: 0.1 }, trafficJobAccessibility: 1, trafficCommercialAccessibility: 1 });
  const failing = demand.evaluate({ population: 10, housingCapacity: 20, workforce: 5, employed: 1, totalJobs: 1, powerRatio: 0, waterRatio: 0, garbageRatio: 0, taxRates: { residential: 0.25, commercial: 0.25, industrial: 0.25 }, trafficJobAccessibility: 1, trafficCommercialAccessibility: 1 });
  assert.ok(healthy.residential > failing.residential);
  assert.ok(healthy.commercial > failing.commercial);
  assert.ok(healthy.industrial > failing.industrial);
  for (const value of Object.values(healthy)) assert.ok(value >= -1 && value <= 1);
});

test('economy settles taxes and operating costs without making treasury negative', () => {
  const treasury = new TreasurySystem(50);
  const economy = new EconomySystem();
  const settlement = economy.settle(treasury, { total: 30, residential: 10, commercial: 10, industrial: 10 }, 120);
  assert.equal(settlement.taxRevenue, 30);
  assert.equal(settlement.paidOperatingCost, 80);
  assert.equal(settlement.unpaidOperatingCost, 40);
  assert.equal(treasury.balance, 0);
});

import { SimulationCore } from '../src/simulation/core/SimulationCore.ts';
import { LegacySimulationCore } from '../src/simulation/core/LegacySimulationCore.ts';
import { hydrateCore, serializeCore } from '../src/save/save.ts';
import { inspectCell } from '../src/ui/Inspector.ts';
import { collectHudMetrics } from '../src/ui/Hud.ts';
import { normalizePolygon } from '../src/world/geometry/PolygonMath.ts';

function buildManagedCore(withUtilities: boolean): SimulationCore {
  const core = new SimulationCore({ terrain: flatTerrain(20, 12), startingFunds: 150_000, seed: 17 });
  core.buildRoad(Array.from({ length: 14 }, (_, i) => ({ x: i + 2, y: 6 })), 'local');
  core.paintZone([{ x: 3, y: 5 }, { x: 4, y: 5 }, { x: 5, y: 5 }], 'residential');
  core.paintZone([{ x: 7, y: 5 }, { x: 8, y: 5 }], 'commercial');
  core.paintZone([{ x: 10, y: 5 }, { x: 11, y: 5 }], 'industrial');
  if (withUtilities) {
    assert.equal(core.placeUtility('power', 4, 7).ok, true);
    assert.equal(core.placeUtility('water', 8, 7).ok, true);
    assert.equal(core.placeUtility('landfill', 12, 7).ok, true);
  }
  return core;
}

function buildDeficitCore<T extends SimulationCore | LegacySimulationCore>(CoreClass: new (options: ConstructorParameters<typeof SimulationCore>[0]) => T): T {
  const core = new CoreClass({ terrain: flatTerrain(48, 12), startingFunds: 500_000, seed: 23 });
  core.buildRoad(Array.from({ length: 44 }, (_, i) => ({ x: i + 2, y: 6 })), 'local');
  const residentialCells = Array.from({ length: 40 }, (_, i) => ({ x: 3 + i, y: 5 }));
  core.paintZone(residentialCells, 'residential');
  assert.equal(core.placeUtility('water', 10, 7).ok, true);
  const lots = core.lots.list().filter((lot) => lot.zone === 'residential');
  assert.equal(lots.length, 40);
  core.buildings.restore(lots.map((lot) => ({
    id: `building:${lot.id}`, lotId: lot.id, x: lot.x, y: lot.y, zone: 'residential' as const,
    definitionId: 'residential_cottage', status: 'occupied' as const,
    constructionStartedTick: 0, completionTick: 0,
  })));
  return core;
}

test('water backup reaches the inspector and continues after a normal V28 reload', () => {
  const core = new SimulationCore({ terrain: flatTerrain(40, 12), startingFunds: 500_000, seed: 95492 });
  const fixture = waterBackupFixture();
  for (const y of [5, 7]) assert.equal(core.buildRoad(fixture.roads.list().filter((road) => road.y === y), 'local').ok, true);
  assert.equal(core.placeUtility('water', 8, 4).ok, true);
  assert.equal(core.placeUtility('water', 31, 8).ok, true);
  const cells = fixture.buildings.filter((row) => row.id !== 'isolated').map(({ x, y }) => ({ x, y }));
  assert.equal(core.paintZone(cells, 'residential').painted, cells.length);
  core.buildings.restore(core.lots.list().map((lot) => ({
    id: `building:${lot.id}`, lotId: lot.id, x: lot.x, y: lot.y, zone: 'residential' as const,
    definitionId: 'residential_cottage', status: 'occupied' as const, constructionStartedTick: 0, completionTick: 0,
  })));
  core.waterSupply.restore(fixture.zeroReserves, core.utilities.listFacilities());
  assert.ok(inspectCell(core, 31, 8).lines.includes('Water flows: pending next pass'));
  core.step(10);
  const water = core.waterSupply.lastPass();
  assert.ok(water);
  assert.equal(water.alternateDeliveredUnits, 10);
  let meteredBackup = 0;
  for (const home of core.buildings.occupied()) {
    const meter = core.waterSupply.meterView(home.id);
    assert.ok(meter);
    assert.equal(
      meter.primaryDeliveredUnits + meter.alternateDeliveredUnits,
      meter.deliveredUnits,
    );
    assert.equal(meter.deliveredUnits + meter.unmetUnits, meter.demandUnits);
    meteredBackup += meter.alternateDeliveredUnits;
  }
  assert.equal(meteredBackup, 10);
  assert.equal(core.utilitySnapshot.water.served, 300);
  assert.equal(core.utilitySnapshot.water.unserved, 40);
  const beforeInspect = serializeCore(core);
  assert.ok(inspectCell(core, 31, 8).lines.includes('Backup water supplied: 10 units (tick 10)'));
  assert.ok(inspectCell(core, 8, 4).lines.includes('Backup water supplied: 0 units (tick 10)'));
  assert.deepEqual(serializeCore(core), beforeInspect, 'inspecting backup flows must not mutate the city');

  const saved = JSON.parse(JSON.stringify(beforeInspect)) as unknown;
  const loaded = hydrateCore(saved);
  assert.equal(loaded.waterSupply.lastPass(), null);
  assert.ok(inspectCell(loaded, 31, 8).lines.includes('Water flows: pending next pass'));
  core.step(10);
  loaded.step(10);
  assert.deepEqual(loaded.waterSupply.lastPass(), core.waterSupply.lastPass());
  assert.deepEqual(loaded.waterSupply.snapshot(), core.waterSupply.snapshot());
  assert.deepEqual(loaded.wastewater.lastPass(), core.wastewater.lastPass());
  assert.deepEqual(loaded.wastewater.snapshot(), core.wastewater.snapshot());
});

test('live core water pass drains storage under deficit and writes the freshest snapshot ratios', () => {
  const core = buildDeficitCore(SimulationCore);
  core.step(50);
  const pass = core.waterSupply.lastPass();
  assert.ok(pass, 'water pass ran');
  assert.ok(core.waterSupply.snapshot().facilities[0]!.storageUnits < 150, 'storage drained below capacity');
  assert.equal(core.utilitySnapshot.water.served, pass.deliveredUnits);
  assert.equal(core.utilitySnapshot.water.demand, 200);
  assert.equal(core.utilitySnapshot.water.production, pass.productionUnits);
  for (const building of core.buildings.occupied()) {
    assert.equal(core.utilitySnapshot.perBuilding[building.id]?.water, pass.perBuilding[building.id]?.ratio);
  }
});

test('legacy twin keeps legacy water ratios with the same seed and inputs', () => {
  const legacy = buildDeficitCore(LegacySimulationCore);
  legacy.step(50);
  assert.equal(legacy.utilitySnapshot.water.demand, 200);
  assert.equal(legacy.utilitySnapshot.water.serviceRatio, 150 / 200);
});

test('two live cores with the same seed and inputs stay deep-equal', () => {
  const a = buildDeficitCore(SimulationCore);
  const b = buildDeficitCore(SimulationCore);
  a.step(500);
  b.step(500);
  assert.deepEqual(serializeCore(a), serializeCore(b));
});

test('waterSupplyFacilityAt returns the water view and null elsewhere', () => {
  const core = buildManagedCore(true);
  const waterFacility = core.utilities.listFacilities().find((facility) => facility.type === 'water');
  assert.ok(waterFacility);
  const view = core.waterSupplyFacilityAt(waterFacility.x, waterFacility.y);
  assert.equal(view?.facilityId, waterFacility.id);
  assert.equal(view?.storageUnits, 150);
  assert.equal(core.waterSupplyFacilityAt(4, 7), null);
  assert.equal(core.waterSupplyFacilityAt(0, 0), null);
});

test('live core wastewater consumes the freshest water pass and leaves utilitySnapshot untouched', () => {
  const core = buildDeficitCore(SimulationCore);
  let sawPending = false;
  for (let i = 0; i < 30; i++) {
    core.step(1);
    if ((core.wastewater.lastPass()?.pendingUnits ?? 0) > 0) sawPending = true;
  }
  assert.ok(sawPending, 'first-pass inflow above treatment queued pending wastewater');
  core.step(20);
  const waterPass = core.waterSupply.lastPass();
  const wastewaterPass = core.wastewater.lastPass();
  assert.ok(waterPass && wastewaterPass, 'both passes ran');
  assert.equal(wastewaterPass.tick, waterPass.tick, 'wastewater ran after water-supply in the same tick');
  const expectedInflow = Object.values(waterPass.perBuilding)
    .reduce((sum, row) => sum + Math.floor(row.deliveredUnits * 4 / 5), 0);
  assert.equal(wastewaterPass.inflowUnits, expectedInflow);
  assert.equal(
    wastewaterPass.inflowUnits,
    Object.values(wastewaterPass.perBuilding).reduce((sum, row) => sum + row.inflowUnits, 0),
  );

  const snapshotBefore = structuredClone(core.utilitySnapshot);
  core.advanceWastewater(waterPass.tick);
  assert.deepEqual(core.utilitySnapshot, snapshotBefore, 'wastewater writes nothing into utilitySnapshot');
});

test('legacy twin has no wastewater system and keeps legacy ratios', () => {
  const legacy = buildDeficitCore(LegacySimulationCore);
  legacy.step(50);
  assert.equal('wastewater' in legacy, false);
  assert.equal(legacy.utilitySnapshot.water.serviceRatio, 150 / 200);
});

test('two live cores agree on wastewater snapshots', () => {
  const a = buildDeficitCore(SimulationCore);
  const b = buildDeficitCore(SimulationCore);
  a.step(500);
  b.step(500);
  assert.deepEqual(a.wastewater.snapshot(), b.wastewater.snapshot());
  assert.deepEqual(a.wastewater.lastPass(), b.wastewater.lastPass());
});

test('wastewaterFacilityAt returns the wastewater view at water cells and null elsewhere', () => {
  const core = buildManagedCore(true);
  const waterFacility = core.utilities.listFacilities().find((facility) => facility.type === 'water');
  assert.ok(waterFacility);
  const view = core.wastewaterFacilityAt(waterFacility.x, waterFacility.y);
  assert.equal(view?.facilityId, waterFacility.id);
  assert.equal(view?.pendingUnits, 0);
  assert.equal(core.wastewaterFacilityAt(4, 7), null);
  assert.equal(core.wastewaterFacilityAt(0, 0), null);
});

test('SimulationCore city grows with managed services and stalls without them', () => {
  const managed = buildManagedCore(true);
  const unmanaged = buildManagedCore(false);
  managed.step(1200);
  unmanaged.step(1200);
  assert.ok(managed.population.population > 0);
  assert.equal(managed.utilitySnapshot.power.serviceRatio, 1);
  assert.equal(managed.utilitySnapshot.water.serviceRatio, 1);
  assert.equal(managed.garbageSnapshot.serviceRatio, 1);
  assert.equal(unmanaged.population.population, 0);
  assert.equal(unmanaged.buildings.list().length, 0);
  assert.equal(unmanaged.utilities.listFacilities().length, 0);
  assert.equal(unmanaged.garbageSnapshot.backlog, 0);
});

function mappedWaterCore(): SimulationCore {
  const width = 18;
  const height = 12;
  const sources = [{ x: 4, y: 8, elevationMeters: 50 }, { x: 13, y: 8, elevationMeters: 0 }];
  const core = new SimulationCore({
    width, height, seed: 17, startingFunds: 300_000,
    worldConfig: { preset: 'plain', metersPerCell: 100 },
    scenarioWorld: {
      id: 'utl03-intake-fixture',
      elevationOverrides: Array.from({ length: width * height }, (_, index) => {
        const x = index % width;
        const y = Math.floor(index / width);
        return { x, y, elevationMeters: sources.find((source) => source.x === x && source.y === y)?.elevationMeters ?? 50 };
      }),
      permanentWaterPolygons: sources.map(({ x, y }) => ({
        class: 'lake',
        polygon: normalizePolygon([{ x, y }, { x: x + 1, y }, { x: x + 1, y: y + 1 }, { x, y: y + 1 }]),
      })),
    },
  });
  for (const start of [1, 10]) {
    assert.equal(core.buildRoad(Array.from({ length: 7 }, (_, i) => ({ x: start + i, y: 5 })), 'local').ok, true);
  }
  assert.equal(core.placeUtility('water', 4, 6).ok, true);
  assert.equal(core.placeUtility('water', 3, 6).ok, true);
  assert.equal(core.placeUtility('water', 13, 6).ok, true);
  assert.equal(core.paintZone([{ x: 10, y: 4 }], 'residential').painted, 1);
  const lot = core.lots.list()[0];
  assert.ok(lot);
  core.buildings.restore([{
    id: `building:${lot.id}`, lotId: lot.id, x: lot.x, y: lot.y, zone: 'residential',
    definitionId: 'residential_cottage', status: 'occupied', constructionStartedTick: 0, completionTick: 0,
  }]);
  return core;
}

test('UTL-03 mapped intake shares a poor source cap, and a shutoff pump can draw reserve', () => {
  const core = mappedWaterCore();
  assert.equal(core.world.hydrology.sampleAt(4, 8).flowAccumulation, 26);
  core.step(10);
  const pass = core.waterSupply.lastPass();
  assert.ok(pass);
  const [first, sameIntake, lift] = pass.facilities;
  assert.ok(first && sameIntake && lift);
  assert.deepEqual(pass.facilities.map((row) => row.productionUnits), [50, 0, 0]);
  assert.equal(first.intake?.kind, 'lake');
  assert.equal(first.intake?.sourceYieldUnits, 50);
  assert.equal(sameIntake.intake?.x, first.intake?.x);
  assert.equal(sameIntake.intake?.y, first.intake?.y);
  assert.equal(lift.connected, true);
  assert.equal(lift.intake?.liftMeters, 50);
  assert.equal(lift.intake?.pumpLimitUnits, 0);
  assert.equal(lift.deliveredUnits, 5);
  assert.equal(lift.storageUnits, 145);
  assert.equal(core.utilitySnapshot.water.served, 5);
  const before = serializeCore(core);
  assert.deepEqual(collectHudMetrics(core).waterIntake, {
    productionUnits: 50, ratedUnits: 450, mapped: 3, legacyRated: 0, offline: 0,
  });
  assert.deepEqual(serializeCore(core), before, 'reading water intake metrics does not change a save');
  const forged = mutablePass(pass);
  const competing = forged.facilities[1];
  assert.ok(competing);
  competing.productionUnits = 50;
  assert.throws(() => validateWaterSupply({ facilities: core.utilities.listFacilities(), snapshot: core.waterSupply.snapshot(), lastPass: forged }), /intake budget/);
});

test("UTL-03 reads actual intake allocation from a completed pass without changing saves", () => {
  const core = mappedWaterCore();
  const [firstId, peerId, liftId] = core.utilities
    .listFacilities()
    .filter((facility) => facility.type === "water")
    .map((facility) => facility.id);
  assert.ok(firstId && peerId && liftId);
  assert.equal(core.waterSupply.sourceAllocationView(firstId), null);
  core.step(10);
  const saved = serializeCore(core);
  const first = core.waterSupply.sourceAllocationView(firstId);
  const peer = core.waterSupply.sourceAllocationView(peerId);
  const lift = core.waterSupply.sourceAllocationView(liftId);
  assert.ok(
    first?.kind === "mapped" &&
      peer?.kind === "mapped" &&
      lift?.kind === "mapped",
  );
  assert.deepEqual(
    [
      first.capUnits,
      first.usedUnits,
      first.remainingUnits,
      first.connectedPumps,
    ],
    [50, 50, 0, 2],
  );
  assert.deepEqual(
    [
      first.productionUnits,
      first.availableBeforeUnits,
      first.sourceLimited,
      first.liftDerated,
    ],
    [50, 50, true, false],
  );
  assert.deepEqual(
    [
      peer.productionUnits,
      peer.availableBeforeUnits,
      peer.sourceLimited,
      peer.liftDerated,
    ],
    [0, 0, true, false],
  );
  assert.deepEqual(
    [lift.productionUnits, lift.sourceLimited, lift.liftDerated],
    [0, false, true],
  );
  assert.equal(first.tick, core.waterSupply.lastPass()?.tick);
  assert.ok(
    inspectCell(core, 3, 6).lines.some(
      (line) => line.includes("50 / 50") && line.includes("2 connected pumps"),
    ),
  );
  assert.equal(
    hydrateCore(saved).waterSupply.sourceAllocationView(firstId),
    null,
  );
  assert.equal(core.waterSupply.sourceAllocationView("missing"), null);
  assert.deepEqual(serializeCore(core), saved);
  assert.ok(core.roads.remove(4, 5));
  assert.deepEqual(
    core.waterSupply.sourceAllocationView(firstId),
    first,
    "a current edit does not rewrite the completed pass",
  );
  core.step(10);
  const disconnected = core.waterSupply.sourceAllocationView(firstId);
  const remainingPump = core.waterSupply.sourceAllocationView(peerId);
  assert.ok(
    disconnected?.kind === "mapped" && remainingPump?.kind === "mapped",
  );
  assert.deepEqual(
    [
      disconnected.connected,
      disconnected.productionUnits,
      disconnected.usedUnits,
      disconnected.connectedPumps,
    ],
    [false, 0, 50, 1],
  );
  assert.deepEqual(
    [remainingPump.productionUnits, remainingPump.availableBeforeUnits],
    [50, 50],
  );
});

test('UTL-03 mapped production and stored reserve resume from an unchanged save envelope', () => {
  const core = mappedWaterCore();
  core.step(10);
  const saved = serializeCore(core);
  assert.deepEqual(Object.keys(saved.waterSupply.facilities[0] ?? {}).sort(), ['facilityId', 'storageUnits']);
  const loaded = hydrateCore(structuredClone(saved));
  assert.deepEqual(serializeCore(loaded), saved);
  core.step(10);
  loaded.step(10);
  assert.deepEqual(loaded.waterSupply.lastPass(), core.waterSupply.lastPass());
  assert.deepEqual(serializeCore(loaded), serializeCore(core));
  // The public city command can break distribution without removing the
  // protected sole frontage of either the plant or the building.
  const reserve = loaded.waterSupplyFacilityAt(13, 6)?.storageUnits;
  assert.equal(loaded.bulldozeAt(13, 5).reason, 'road is required frontage');
  assert.equal(loaded.bulldozeAt(11, 5).ok, true);
  loaded.step(10);
  assert.equal(loaded.waterSupplyFacilityAt(13, 6)?.connected, true);
  assert.equal(loaded.waterSupplyFacilityAt(13, 6)?.storageUnits, reserve);
  assert.equal(loaded.utilitySnapshot.water.served, 0);
  // Exercise the orphan compatibility path through the road owner's API.
  assert.ok(loaded.roads.remove(13, 5));
  loaded.step(10);
  assert.equal(loaded.waterSupplyFacilityAt(13, 6)?.connected, false);
  assert.equal(loaded.waterSupplyFacilityAt(13, 6)?.storageUnits, reserve);
});


test("BUG-02 live healthcare sees conserved water through depletion, hydration, and restoration", () => {
  const shortage = mappedWaterCore();
  const healthy = mappedWaterCore();
  assert.ok(shortage.placeUtility("power", 16, 6).ok);
  assert.ok(healthy.placeUtility("power", 16, 6).ok);
  assert.ok(
    healthy.buildRoad(
      [
        { x: 8, y: 5 },
        { x: 9, y: 5 },
      ],
      "local",
    ).ok,
  );
  shortage.step(310);
  healthy.step(310);
  const loaded = hydrateCore(structuredClone(serializeCore(shortage)));
  const id = shortage.buildings.occupied()[0]!.id;
  shortage.step(10);
  healthy.step(10);
  loaded.step(10);
  assert.equal(shortage.utilitySnapshot.perBuilding[id]?.water, 0);
  assert.equal(healthy.utilitySnapshot.perBuilding[id]?.water, 1);
  assert.ok(
    shortage.serviceDemandSnapshot.perBuilding[id]!.healthcare >
      healthy.serviceDemandSnapshot.perBuilding[id]!.healthcare,
  );
  assert.deepEqual(
    loaded.serviceDemandSnapshot,
    shortage.serviceDemandSnapshot,
  );
  assert.deepEqual(serializeCore(loaded), serializeCore(shortage));
  assert.ok(
    shortage.buildRoad(
      [
        { x: 8, y: 5 },
        { x: 9, y: 5 },
      ],
      "local",
    ).ok,
  );
  shortage.step(10);
  healthy.step(10);
  assert.equal(shortage.utilitySnapshot.perBuilding[id]?.water, 1);
  assert.equal(
    shortage.serviceDemandSnapshot.perBuilding[id]?.healthcare,
    healthy.serviceDemandSnapshot.perBuilding[id]?.healthcare,
  );
});

test("property water meter reports only measured, current topology readings", () => {
  const { system, roads } = waterFixture();
  const served = building("meter", 6, 4, "residential");
  const unserved = building("dry", 1, 0, "residential");
  assert.equal(system.meterView(served.id), null);
  system.preview(10, [served, unserved]);
  assert.equal(system.meterView(served.id), null);
  system.advance(10, [served, unserved]);
  assert.deepEqual(system.meterView(served.id), {
    tick: 10,
    demandUnits: 5,
    deliveredUnits: 5,
    alternateDeliveredUnits: 0,
    primaryDeliveredUnits: 5,
    unmetUnits: 0,
  });
  assert.equal(system.meterView(unserved.id)?.deliveredUnits, 0);
  assert.equal(system.meterView(unserved.id)?.unmetUnits, 5);
  assert.equal(system.meterView("constructor"), null);
  assert.ok(roads.remove(6, 5));
  assert.equal(system.meterView(served.id), null);
  system.advance(20, [served, unserved]);
  assert.equal(system.meterView(served.id)?.unmetUnits, 5);
});

test("occupied property inspector shows a metered reading, then pending after hydration", () => {
  const core = buildDeficitCore(SimulationCore);
  const home = core.buildings.occupied()[0]!;
  assert.ok(
    inspectCell(core, home.x, home.y).lines.includes(
      "Water meter: pending next supply pass",
    ),
  );
  core.step(10);
  const saved = serializeCore(core);
  assert.ok(
    inspectCell(core, home.x, home.y).lines.some((line) =>
      line.startsWith("Water meter (tick 10):"),
    ),
  );
  assert.deepEqual(serializeCore(core), saved);
  const restored = hydrateCore(saved);
  assert.ok(
    inspectCell(restored, home.x, home.y).lines.includes(
      "Water meter: pending next supply pass",
    ),
  );
  core.step(10);
  restored.step(10);
  assert.deepEqual(
    inspectCell(restored, home.x, home.y).lines,
    inspectCell(core, home.x, home.y).lines,
  );
});

test('UTL-08 power feeder uses only real spare generation without bridging roads', () => {
  const terrain = flatTerrain();
  const roads = new RoadSystem(terrain);
  const treasury = new TreasurySystem(100_000);
  roads.placePath([{x:3,y:3},{x:4,y:3},{x:5,y:3}], 'local', treasury);
  roads.placePath([{x:3,y:5},{x:4,y:5},{x:5,y:5}], 'local', treasury);
  const utility = new UtilitySystem(terrain, roads);
  assert.equal(utility.placeFacility('power', 4, 4, treasury).ok, true);
  const homes = [building('primary', 4, 2, 'residential'), building('secondary', 4, 6, 'residential')];
  assert.equal(utility.evaluate(homes).perBuilding.secondary?.power, 0);
  const backup = utility.evaluate(homes, undefined, true);
  assert.equal(backup.perBuilding.primary?.power, 1);
  assert.equal(backup.perBuilding.secondary?.power, 1);
  assert.equal(backup.power.production, 180);
  assert.equal(backup.power.served, backup.power.demand);
  assert.equal(utility.powerBackupView('utility:1'), backup.power.demand / 2);
  const ceiling = utility.evaluate([...homes, ...Array.from({length:90}, (_,i) => building('load:'+i, 5, 2, 'residential'))], undefined, true);
  assert.equal(ceiling.perBuilding.secondary?.power, 0);
  assert.ok(Math.abs(ceiling.power.served - 180) < 1e-8);
  assert.ok(roads.remove(4, 5));
  assert.equal(utility.powerBackupView('utility:1'), null);
  assert.equal(utility.evaluate(homes, undefined, true).perBuilding.secondary?.power, 0);
});

test('UTL-08 live feeder holds across V31 reload and remains disabled in legacy', () => {
  const core = new SimulationCore({ terrain: flatTerrain(), seed: 25620, startingFunds: 500_000 });
  for (const y of [3, 5]) {
    assert.ok(core.buildRoad([{ x: 3, y }, { x: 4, y }, { x: 5, y }], 'local').ok);
  }
  assert.ok(core.placeUtility('power', 4, 4).ok);
  assert.equal(core.paintZone([{ x: 4, y: 2 }, { x: 4, y: 6 }], 'residential').painted, 2);
  core.buildings.restore(core.lots.list().map((lot) => ({
    ...building('building:' + lot.id, lot.x, lot.y, 'residential'),
    lotId: lot.id, definitionId: 'residential_cottage',
  })));
  core.step(10);
  const plant = core.utilities.listFacilities().find((row) => row.type === 'power');
  assert.ok(plant);
  const backup = core.utilities.powerBackupView(plant.id);
  assert.ok(backup !== null && backup > 0);
  const text = `Alternate feeder supply: ${backup.toFixed(2)} power units in the last utility pass`;
  assert.ok(inspectCell(core, 4, 4).lines.includes(text));

  const save = serializeCore(core);
  const restored = hydrateCore(save);
  assert.equal(restored.utilities.powerBackupView(plant.id), null);
  assert.deepEqual(serializeCore(restored), save);
  core.step(10);
  restored.step(10);
  assert.deepEqual(serializeCore(restored), serializeCore(core));
  assert.equal(restored.utilities.powerBackupView(plant.id), core.utilities.powerBackupView(plant.id));

  const legacy = new LegacySimulationCore({ terrain: flatTerrain(), seed: 25620, startingFunds: 500_000 });
  for (const y of [3, 5]) {
    assert.ok(legacy.buildRoad([{ x: 3, y }, { x: 4, y }, { x: 5, y }], 'local').ok);
  }
  assert.ok(legacy.placeUtility('power', 4, 4).ok);
  assert.equal(legacy.utilities.evaluate(core.buildings.occupied()).power.serviceRatio, 0.5);
  assert.equal(legacy.utilities.powerBackupView(plant.id), null);
});

test('UTL-08 siblings cannot count shared reserve twice, and backup cannot relay into a third grid', () => {
  const terrain = flatTerrain();
  const roads = new RoadSystem(terrain);
  const treasury = new TreasurySystem(100_000);
  for (const y of [3,5,7]) {
    roads.placePath([{x:3,y},{x:4,y},{x:5,y}], 'local', treasury);
  }
  const utility = new UtilitySystem(terrain, roads);
  for (const [x,y] of [[3,4],[4,4]] as const) {
    assert.ok(utility.placeFacility('power', x, y, treasury).ok);
  }
  const row = (prefix: string, count: number, y: number) =>
    Array.from({length:count}, (_,i) => building(prefix+i, 4, y, 'residential'));
  const primary = row('north', 50, 2);
  const spareReference = utility.evaluate(primary, undefined, true);
  const snapshot = utility.evaluate([...primary, ...row('mid', 100, 6), ...row('third', 100, 8)], undefined, true);
  assert.equal(snapshot.perBuilding.north0?.power, 1);
  assert.equal(snapshot.perBuilding.third0?.power, 0);
  assert.ok((snapshot.perBuilding.mid0?.power ?? 0) > 0);
  const reserve = (utility.powerBackupView('utility:1') ?? 0) + (utility.powerBackupView('utility:2') ?? 0);
  assert.equal(reserve, spareReference.power.production - spareReference.power.served);
  assert.ok(Math.abs(snapshot.power.served - snapshot.power.production) < 1e-7);
});

test('UTL-05 staggers live power maintenance while protecting sole feeder coverage', () => {
  const core = new SimulationCore({ terrain: flatTerrain(), seed: 13566, startingFunds: 500_000 });
  for (const y of [3, 5]) {
    assert.ok(core.buildRoad([{x:3,y},{x:4,y},{x:5,y}], 'local').ok);
  }
  assert.ok(core.placeUtility('power', 4, 4).ok);
  const loads = [building('north', 4, 2, 'residential'), building('south', 4, 6, 'residential')];
  core.clock.restore(2400, 0);
  assert.equal(core.utilities.evaluate(loads).power.production, 180);
  assert.ok(inspectCell(core, 4, 4).lines.some(line => line.includes('Maintenance deferred')));
  assert.ok(core.placeUtility('power', 5, 4).ok);
  const maintenance = core.utilities.evaluate(loads);
  assert.equal(maintenance.power.production, 180);
  assert.equal(maintenance.power.served, maintenance.power.demand);
  assert.equal(core.utilities.powerBackupView('utility:1'), 0);
  assert.ok(inspectCell(core, 4, 4).lines.some(line => line.includes('Offline for planned maintenance')));
  const saved = serializeCore(core);
  const restored = hydrateCore(saved);
  assert.deepEqual(restored.utilities.evaluate(loads), maintenance);
  assert.deepEqual(serializeCore(restored), saved);
  for (const city of [core, restored]) {
    city.clock.restore(2420, 0);
    assert.equal(city.utilities.evaluate(loads).power.production, 360);
    assert.ok(inspectCell(city, 4, 4).lines.some(line => line.includes('Online')));
  }
  assert.deepEqual(serializeCore(core), serializeCore(restored));
});

test('UTL-10 alternate isolation preserves primary generation, persists and reconnects', () => {
  const core = new SimulationCore({ terrain: flatTerrain(), seed: 51478, startingFunds: 500_000 });
  for (const y of [3, 5]) assert.ok(core.buildRoad([{x:3,y},{x:4,y},{x:5,y}], 'local').ok);
  assert.ok(core.placeUtility('power', 4, 4).ok);
  const homes = [building('primary', 4, 2, 'residential'), building('secondary', 4, 6, 'residential')];
  assert.equal(core.utilities.evaluate(homes).perBuilding.secondary?.power, 1);
  assert.equal(core.setAlternatePowerIsolationAt(1, 1, true).ok, false);
  assert.equal(core.setAlternatePowerIsolationAt(4, 4, true).ok, true);
  assert.equal(core.utilities.powerBackupView('utility:1'), null);
  const backupOff = core.utilities.evaluate(homes);
  assert.equal(backupOff.power.production, 180);
  assert.equal(backupOff.perBuilding.primary?.power, 1);
  assert.equal(backupOff.perBuilding.secondary?.power, 0);
  const checkpoint = captureAuthoritativeTransactionCheckpoint(core);
  assert.equal(core.setAlternatePowerIsolationAt(4, 4, false).ok, true);
  restoreAuthoritativeTransactionCheckpoint(core, checkpoint);
  assert.equal(core.utilities.evaluate(homes).perBuilding.secondary?.power, 0);
  assert.equal(hydrateCore({...serializeCoreV33(core), isolatedAlternatePowerPlantIds:['bad']}).utilities.evaluate(homes).perBuilding.secondary?.power, 1);
  const saved = serializeCore(core);
  assert.equal(saved.saveVersion, 34);
  const restored = hydrateCore(saved);
  assert.deepEqual(restored.utilities.evaluate(homes), backupOff);
  assert.deepEqual(serializeCore(restored), saved);
  assert.throws(() => hydrateCore({...saved, isolatedAlternatePowerPlantIds:['utility:999']}), /isolated alternate power/i);
  assert.throws(() => hydrateCore({...saved, isolatedAlternatePowerPlantIds:['utility:1','utility:1']}), /isolated alternate power/i);
  assert.ok(restored.bulldozeAt(4, 5).ok);
  assert.equal(restored.utilities.alternatePowerIsolationAt(4, 4)?.alternateCount, 0);
  assert.deepEqual(restored.utilities.alternatePowerIsolationSnapshot(), ['utility:1']);
  assert.ok(restored.buildRoad([{x:4,y:5}],'local').ok);
  assert.equal(restored.utilities.evaluate(homes).perBuilding.secondary?.power, 0);
  assert.equal(restored.setAlternatePowerIsolationAt(4, 4, false).ok, true);
  assert.equal(restored.utilities.evaluate(homes).perBuilding.secondary?.power, 1);
});

test("GOV-03 tax scenarios compare real occupied bases and apply all rates atomically", () => {
  const taxes = new TaxSystem();
  const buildings = [building("r", 1, 1, "residential"), building("c", 2, 1, "commercial"), building("i", 3, 1, "industrial"), {...building("pending", 4, 1, "industrial"),status:"construction" as const}];
  const baseline = taxes.calculateRevenue(buildings);
  const initial = taxes.getRates();
  const draft = {residential:0, commercial:0.25, industrial:0.125};
  const quote = taxes.previewScenario(buildings,draft);
  assert.ok(quote,"scenario exists");
  assert.deepEqual(quote.current,baseline);
  assert.deepEqual(quote.bases.residential,{occupied:1,taxBase:120});
  assert.deepEqual(quote.bases.commercial,{occupied:1,taxBase:220});
  assert.equal(quote.bases.industrial.occupied,1);
  assert.equal(quote.proposed.residential,0);
  assert.equal(quote.proposed.commercial,55);
  assert.deepEqual(taxes.getRates(),initial,"comparison never applies rates");
  for(const bad of [{...draft,commercial:0.251},{...draft,industrial:NaN},{...draft,residential:""},{residential:0}]) {
    assert.equal(taxes.previewScenario(buildings,bad),null);
    assert.equal(taxes.applyScenario(bad),false);
    assert.deepEqual(taxes.getRates(),initial);
  }
  assert.equal(taxes.applyScenario(draft),true);
  assert.deepEqual(taxes.calculateRevenue(buildings),quote.proposed);
});

test("GOV-03 historical zone figures are visible only if they reconcile to collected total", () => {
  const archived={residential:12,commercial:22,industrial:25,total:59};
  assert.deepEqual(reconciledTaxCollection(archived,59),archived);
  assert.equal(reconciledTaxCollection(archived,60),null);
  assert.equal(reconciledTaxCollection({...archived,industrial:20},59),null);
  assert.equal(reconciledTaxCollection({...archived,industrial:NaN},59),null);
});
