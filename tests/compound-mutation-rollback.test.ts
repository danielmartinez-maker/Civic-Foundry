import test from 'node:test';
import assert from 'node:assert/strict';
import { SimulationCore } from '../src/simulation/core/SimulationCore.ts';
import { serializeCoreV9 } from '../src/save/saveV9.ts';
import { hydrateCore, serializeCore } from '../src/save/save.ts';
import { TerrainGrid, type TerrainCell } from '../src/world/terrain/TerrainGrid.ts';
import { captureAuthoritativeTransactionCheckpoint, restoreAuthoritativeTransactionCheckpoint } from '../src/simulation/core/AuthoritativeTransactionCheckpoint.ts';

function flatTerrain(width = 20, height = 12): TerrainGrid {
  const cells: TerrainCell[] = Array.from({ length: width * height }, () => ({
    elevation: 0.5,
    water: false,
    buildable: true,
    biome: 'grass' as const,
  }));
  return new TerrainGrid(width, height, cells);
}

function servicedVacantCore(): SimulationCore {
  const core = new SimulationCore({ terrain: flatTerrain(), startingFunds: 300_000, seed: 7 });
  assert.equal(core.buildRoad(Array.from({ length: 14 }, (_, index) => ({ x: index + 2, y: 6 })), 'local').ok, true);
  assert.equal(core.paintZone([
    { x: 3, y: 5 },
    { x: 4, y: 5 },
    { x: 5, y: 5 },
  ], 'residential').painted, 3);
  assert.equal(core.placeUtility('power', 4, 7).ok, true);
  assert.equal(core.placeUtility('water', 8, 7).ok, true);
  return core;
}

function occupiedResidentialCore(): SimulationCore {
  const core = new SimulationCore({ terrain: flatTerrain(10, 8), startingFunds: 300_000, seed: 73 });
  assert.equal(core.buildRoad([
    { x: 1, y: 4 },
    { x: 2, y: 4 },
    { x: 3, y: 4 },
    { x: 4, y: 4 },
  ], 'local').ok, true);
  assert.equal(core.paintZone([{ x: 2, y: 3 }], 'residential').painted, 1);
  const lot = core.lots.list().find((item) => item.zone === 'residential');
  assert.ok(lot);
  core.buildings.restore([{
    id: `building:${lot.id}`,
    lotId: lot.id,
    x: lot.x,
    y: lot.y,
    zone: 'residential',
    definitionId: 'residential_cottage',
    status: 'occupied',
    constructionStartedTick: 0,
    completionTick: 0,
  }]);
  core.rebuildCadastreFromLegacyState();
  return core;
}

test('development award failure rolls back the entire authoritative tick', () => {
  const core = servicedVacantCore();
  const originalStartDevelopment = core.buildings.startDevelopment.bind(core.buildings);
  core.buildings.startDevelopment = (tick, lot, award) => {
    originalStartDevelopment(tick, lot, award);
    throw new Error('forced development award failure');
  };

  let observedFailure = false;
  for (let attempt = 0; attempt < 600 && !observedFailure; attempt++) {
    const before = serializeCoreV9(core);
    const beforeTick = core.clock.tick;
    try {
      core.step(1);
    } catch (error) {
      assert.match(error instanceof Error ? error.message : String(error), /forced development award failure/);
      assert.equal(core.clock.tick, beforeTick);
      assert.deepEqual(serializeCoreV9(core), before);
      observedFailure = true;
    }
  }

  assert.equal(observedFailure, true, 'expected a development award to exercise the forced failure path');
});

test('bulldoze failure rolls back building, housing, economy, and cadastral state', () => {
  const core = occupiedResidentialCore();
  const building = core.buildings.list()[0];
  assert.ok(building);
  const before = serializeCoreV9(core);
  const originalRemoveBuilding = core.economyDomain.removeBuilding.bind(core.economyDomain);
  core.economyDomain.removeBuilding = (buildingId, tick) => {
    originalRemoveBuilding(buildingId, tick);
    throw new Error('forced bulldoze failure');
  };

  assert.throws(() => core.bulldozeAt(building.x, building.y), /forced bulldoze failure/);
  assert.deepEqual(serializeCoreV9(core), before);
});
test('a failed tick rolls back Transportation 3R and civic institution state with everything else', () => {
  const core = servicedVacantCore();
  assert.equal(core.placeServiceFacility('clinic', 12, 7).ok, true);
  core.civicInstitutions.admitAmbulancePatient(core.services.listFacilities()[0]!.id, 0, 0.5);
  core.step(25); // the first shift runs at tick 1; the failing tick 26 is the next one
  const originalAdvance = core.incidents.advance.bind(core.incidents);
  core.incidents.advance = () => {
    throw new Error('forced late tick failure');
  };
  const before = serializeCore(core);
  assert.throws(() => core.step(1), /forced late tick failure/);
  core.incidents.advance = originalAdvance;
  const after = serializeCore(core);
  assert.deepEqual(after.civicInstitutions, before.civicInstitutions, 'the staffing shift of tick 26 is undone');
  assert.deepEqual(after.transportation3R, before.transportation3R);
  assert.deepEqual(after, before);
  assert.equal(core.civicInstitutions.snapshot().lastShiftTick, 1, 'the tick-26 shift did not survive the rollback');
});

test('transaction checkpoint captures and restores signal timing exactly', () => {
  const core = new SimulationCore({ terrain: flatTerrain(14, 12), startingFunds: 300_000, seed: 5 });
  core.buildRoad(Array.from({ length: 14 }, (_, x) => ({ x, y: 6 })), 'collector');
  core.buildRoad(Array.from({ length: 12 }, (_, y) => ({ x: 7, y })), 'collector');
  assert.deepEqual(core.setIntersectionControl(7, 6, 'signal'), { ok: true });
  const custom = {
    cycleTicks: 40,
    horizontalThroughTicks: 15,
    horizontalLeftTicks: 5,
    verticalThroughTicks: 15,
    verticalLeftTicks: 5,
    phaseOffsetTicks: 3,
  };
  assert.deepEqual(core.setIntersectionSignalTiming(7, 6, custom), { ok: true });
  const checkpoint = captureAuthoritativeTransactionCheckpoint(core);

  // The legacy-shaped intersections restore inside a checkpoint rollback must
  // not wipe 3R timing on its own either.
  core.intersections.restore({});
  assert.deepEqual(core.signalTimingAt(7, 6), custom);

  assert.deepEqual(core.setIntersectionSignalTiming(7, 6, null), { ok: true });
  restoreAuthoritativeTransactionCheckpoint(core, checkpoint);
  assert.deepEqual(core.signalTimingAt(7, 6), custom, 'cleared timing rolls back to the captured timing');
  assert.equal(core.intersectionControlAt(7, 6), 'signal');

  const other = { ...custom, phaseOffsetTicks: 0 };
  assert.deepEqual(core.setIntersectionSignalTiming(7, 6, other), { ok: true });
  restoreAuthoritativeTransactionCheckpoint(core, checkpoint);
  assert.deepEqual(core.signalTimingAt(7, 6), custom, 'changed timing rolls back to the captured timing');
});

function waterDeficitCore(): SimulationCore {
  const core = new SimulationCore({ terrain: flatTerrain(48, 12), startingFunds: 500_000, seed: 23 });
  assert.equal(core.buildRoad(Array.from({ length: 44 }, (_, i) => ({ x: i + 2, y: 6 })), 'local').ok, true);
  assert.equal(core.paintZone(Array.from({ length: 40 }, (_, i) => ({ x: 3 + i, y: 5 })), 'residential').painted, 40);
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

test('transaction checkpoint captures and restores water storage and ratios exactly', () => {
  const core = waterDeficitCore();
  core.step(11);
  const capturedWater = core.waterSupply.snapshot();
  const capturedStorage = capturedWater.facilities[0]!.storageUnits;
  assert.ok(capturedStorage < 150 && capturedStorage > 0, 'storage partly drained before capture');
  const capturedUtilitySnapshot = structuredClone(core.utilitySnapshot);
  const checkpoint = captureAuthoritativeTransactionCheckpoint(core);

  core.step(60);
  assert.notDeepEqual(core.waterSupply.snapshot(), capturedWater, 'storage changed after capture');

  restoreAuthoritativeTransactionCheckpoint(core, checkpoint);
  assert.deepEqual(core.waterSupply.snapshot(), capturedWater);
  assert.deepEqual(core.utilitySnapshot, capturedUtilitySnapshot);

  let pass = core.waterSupply.lastPass();
  for (let i = 0; i < 20 && pass === null; i++) {
    core.step(1);
    pass = core.waterSupply.lastPass();
  }
  assert.ok(pass, 'water pass runs after rollback');
  const row = pass.facilities[0]!;
  assert.equal(capturedStorage + row.productionUnits, row.deliveredUnits + row.storageUnits + row.spilledUnits);
});

test('transaction checkpoint captures and restores curb regulation overrides exactly', () => {
  const core = new SimulationCore({ terrain: flatTerrain(14, 12), startingFunds: 300_000, seed: 5 });
  core.buildRoad(Array.from({ length: 14 }, (_, x) => ({ x, y: 6 })), 'collector');
  assert.deepEqual(core.setCurbRegulationAt(3, 6, 'metered'), { ok: true });
  assert.deepEqual(core.setCurbRegulationAt(9, 6, 'no-parking'), { ok: true });
  const checkpoint = captureAuthoritativeTransactionCheckpoint(core);

  assert.deepEqual(core.setCurbRegulationAt(3, 6, null), { ok: true });
  assert.deepEqual(core.setCurbRegulationAt(9, 6, 'permit'), { ok: true });
  assert.deepEqual(core.setCurbRegulationAt(11, 6, 'none'), { ok: true });
  restoreAuthoritativeTransactionCheckpoint(core, checkpoint);
  assert.equal(core.curbRegulationOverrideAt(3, 6), 'metered', 'cleared override rolls back to the captured override');
  assert.equal(core.curbRegulationOverrideAt(9, 6), 'no-parking', 'changed override rolls back to the captured override');
  assert.equal(core.curbRegulationOverrideAt(11, 6), null, 'overrides added after capture roll back away');
  assert.deepEqual(serializeCore(core).transportation3R.parking.curbRegulationOverrides, [
    { segmentId: '3,6', regulation: 'metered' },
    { segmentId: '9,6', regulation: 'no-parking' },
  ]);

  assert.deepEqual(core.setCurbRegulationAt(3, 6, 'permit'), { ok: true });
  restoreAuthoritativeTransactionCheckpoint(core, checkpoint);
  assert.equal(core.curbRegulationOverrideAt(3, 6), 'metered', 'second restore rolls back again');
});

test('water component index rebuilds after rollback instead of serving a stale post-change index', () => {
  const core = waterDeficitCore();
  const stepToNextPass = (): void => {
    const passes = core.waterSupply.diagnostics().passes;
    for (let i = 0; i < 30 && core.waterSupply.diagnostics().passes === passes; i++) core.step(1);
    assert.ok(core.waterSupply.diagnostics().passes > passes, 'a water pass ran');
  };
  stepToNextPass();
  assert.ok((core.waterSupply.lastPass()?.deliveredUnits ?? 0) > 0, 'connected facility delivers');
  const checkpoint = captureAuthoritativeTransactionCheckpoint(core);
  const buildsAtCapture = core.waterSupply.diagnostics().componentIndexBuilds;

  // Orphan the facility by demolishing its only adjacent road cell, then
  // let a pass observe the orphaned topology (one rebuild).
  assert.ok(core.roads.remove(10, 6));
  stepToNextPass();
  assert.equal(core.waterSupply.lastPass()?.deliveredUnits, 0, 'orphaned facility delivers nothing');
  assert.equal(core.waterSupply.diagnostics().componentIndexBuilds, buildsAtCapture + 1);

  // Rollback restores the road cells but road/facility revisions only move
  // forward (monotonic), so the cache key cannot alias the orphaned build:
  // the next pass must rebuild and deliver again.
  restoreAuthoritativeTransactionCheckpoint(core, checkpoint);
  stepToNextPass();
  assert.ok((core.waterSupply.lastPass()?.deliveredUnits ?? 0) > 0, 'restored road delivers again, no stale orphan index');
  assert.equal(core.waterSupply.diagnostics().componentIndexBuilds, buildsAtCapture + 2);
});

function populatedCoreJustBeforeLifeCycleCadence(): SimulationCore {
  const core = servicedVacantCore();
  for (let ticks = 0; ticks < 600 && core.households.people() === 0; ticks += 20) core.step(20);
  assert.ok(core.households.people() > 0, 'expected the serviced city to gain residents');
  while ((core.clock.tick + 1) % 50 !== 0) core.step(1);
  return core;
}

test('a failed cadence-50 tick rolls back populated household, life-cycle, and population state', () => {
  const core = populatedCoreJustBeforeLifeCycleCadence();
  const twin = populatedCoreJustBeforeLifeCycleCadence();
  assert.deepEqual(serializeCore(twin), serializeCore(core), 'twins start identical');
  const cadenceTick = core.clock.tick + 1;
  assert.equal(cadenceTick % 50, 0);
  const beforeHouseholds = core.households.snapshot();
  const beforeLifeCycle = core.households.lifeCycleSnapshot();
  const beforePopulation = core.population.population;
  const beforeTick = core.clock.tick;
  const before = serializeCore(core);
  assert.ok(beforeHouseholds.cohorts.length > 0, 'households are populated before the cadence tick');
  assert.ok(beforeHouseholds.lastSettledTick < cadenceTick, 'household finance has not run for the cadence tick yet');
  assert.ok(beforeLifeCycle.lastMonthTick < cadenceTick, 'the life cycle has not run for the cadence tick yet');

  // Fail inside households.life-cycle, the last cadence-50 system: household finance has
  // settled and lifeCycleMonth has already shifted the populated cohorts when the failure
  // is thrown, so the rollback assertions below cannot pass vacuously. (Failing earlier,
  // e.g. in incidents.advance inside the legacy tick, would leave the household systems
  // of this tick unrun.) The at-failure captures start at the before-state, so a wrapper
  // that never runs fails the assertions instead of passing silently.
  let householdsAtFailure = beforeHouseholds;
  let lifeCycleAtFailure = beforeLifeCycle;
  let populationAtFailure = beforePopulation;
  const originalLifeCycleMonth = core.households.lifeCycleMonth.bind(core.households);
  core.households.lifeCycleMonth = (tick, room) => {
    if (room === undefined) originalLifeCycleMonth(tick);
    else originalLifeCycleMonth(tick, room);
    householdsAtFailure = core.households.snapshot();
    lifeCycleAtFailure = core.households.lifeCycleSnapshot();
    populationAtFailure = core.population.population;
    throw new Error('forced cadence-50 life-cycle failure');
  };
  assert.throws(() => core.step(1), /forced cadence-50 life-cycle failure/);
  core.households.lifeCycleMonth = originalLifeCycleMonth;

  assert.equal(householdsAtFailure.lastSettledTick, cadenceTick, 'household finance ran before the failure');
  assert.equal(lifeCycleAtFailure.lastMonthTick, cadenceTick, 'the life cycle ran before the failure');
  assert.notDeepEqual(householdsAtFailure, beforeHouseholds, 'populated cohorts changed before the failure');
  assert.notDeepEqual(lifeCycleAtFailure, beforeLifeCycle, 'life-cycle state changed before the failure');
  assert.notEqual(populationAtFailure, beforePopulation, 'the aggregate population changed before the failure');

  assert.equal(core.clock.tick, beforeTick);
  assert.deepEqual(core.households.snapshot(), beforeHouseholds, 'populated household registry is rolled back');
  assert.deepEqual(core.households.lifeCycleSnapshot(), beforeLifeCycle, 'life-cycle snapshots are rolled back');
  assert.equal(core.population.population, beforePopulation, 'aggregate population is rolled back');
  assert.deepEqual(serializeCore(core), before);

  // The kernel is fail-stop after a rollback, so the next successful tick runs on a core
  // hydrated from the rolled-back state; it must match the uninterrupted twin exactly.
  twin.step(1);
  const continued = hydrateCore(structuredClone(serializeCore(core)));
  continued.step(1);
  assert.equal(continued.clock.tick, cadenceTick);
  assert.deepEqual(serializeCore(continued), serializeCore(twin), 'the tick after rollback matches the uninterrupted twin');
});
