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

// ---- 6R audit F7: a failed lifecycle tick rolls back the whole economy,
// including firm accounts, the derived labor/supplier views and RNG streams.
function operatingEconomyCore(): SimulationCore {
  const core = new SimulationCore({ terrain: flatTerrain(40, 24), startingFunds: 1_000_000, seed: 77 });
  core.buildRoad(Array.from({ length: 40 }, (_, x) => ({ x, y: 12 })), 'collector');
  for (let x = 4; x <= 12; x++) core.paintZone([{ x, y: 11 }], 'residential');
  for (let x = 22; x <= 27; x++) core.paintZone([{ x, y: 11 }], 'commercial');
  for (let x = 28; x <= 34; x++) core.paintZone([{ x, y: 11 }], 'industrial');
  for (const [x, y] of [[6, 13], [10, 13], [14, 13]] as const) core.placeUtility('power', x, y);
  for (const [x, y] of [[18, 13], [22, 13], [26, 13]] as const) core.placeUtility('water', x, y);
  for (const [x, y] of [[30, 13], [33, 13], [36, 13]] as const) core.placeUtility('landfill', x, y);
  return core;
}

test('transaction checkpoint captures and restores the derived labor and supplier views exactly', () => {
  const core = operatingEconomyCore();
  core.step(600);
  const active = core.economyDomain.firms.list().filter((firm) => firm.status === 'operating' || firm.status === 'distressed');
  assert.ok(active.length > 0, 'an operating firm exists to key the derived views');
  const firmId = active[0]!.id;
  const beforeLatest = core.skilledLabor.latest();
  const beforeFirmView = core.skilledLabor.firmView(firmId);
  const beforeSupplier = core.supplierChoice.lastSupplier(firmId);
  assert.ok(beforeLatest, 'a labor clearing exists');
  assert.ok(beforeSupplier, 'a supplier choice was recorded by the tick-500 dispatch');
  const checkpoint = captureAuthoritativeTransactionCheckpoint(core);

  // Mutate both derived views after the capture.
  core.skilledLabor.allocateDetailed(core.economyDomain.firms.list(), 0, { accessibility: 1, utilityRatio: 1, tick: 999 });
  core.supplierChoice.recordChoice(
    { destinationKind: 'firm', destinationId: firmId, quantity: 7 } as never,
    'gateway',
    'gateway:0:0',
    123,
  );
  assert.notDeepEqual(core.skilledLabor.latest(), beforeLatest, 'the clearing changed after capture');
  assert.notDeepEqual(core.supplierChoice.lastSupplier(firmId), beforeSupplier, 'the supplier view changed after capture');

  restoreAuthoritativeTransactionCheckpoint(core, checkpoint);
  assert.deepEqual(core.skilledLabor.latest(), beforeLatest, 'the labor clearing rolls back to the capture');
  assert.deepEqual(core.skilledLabor.firmView(firmId), beforeFirmView, 'per-firm labor views roll back to the capture');
  assert.deepEqual(core.supplierChoice.lastSupplier(firmId), beforeSupplier, 'the supplier view rolls back to the capture');
});

test('a failed lifecycle tick rolls back economy, firm accounts, labor market and RNG streams byte-identically', () => {
  const core = operatingEconomyCore();
  core.step(499);
  const twin = operatingEconomyCore();
  twin.step(499);
  assert.deepEqual(serializeCore(twin), serializeCore(core), 'twins start identical');
  const cadenceTick = core.clock.tick + 1;
  assert.equal(cadenceTick % 250, 0, 'the failing tick is a lifecycle tick');
  const accountsBefore = core.firmAccounts.snapshot();
  assert.ok(accountsBefore.accounts.length > 0 && accountsBefore.accounts.every((account) => account.cycles === 0), 'accounts exist but have not settled yet');
  assert.equal(core.skilledLabor.latest()?.tick, 450, 'the last labor clearing is the tick-450 production clearing');

  const before = serializeCore(core);
  const beforeState = structuredClone(core.economyDomain.snapshotState());
  const beforeLatest = core.skilledLabor.latest();
  const beforeRandom = core.kernel.random.snapshot();
  const beforeLegacyRandom = core.random.getState();
  const firmIds = core.economyDomain.firms.list().map((firm) => firm.id);
  const beforeSuppliers = firmIds.map((firmId) => core.supplierChoice.lastSupplier(firmId));

  // Fail inside the first production cycle of the lifecycle tick: settlement
  // has already posted to the firm accounts and the labor clearing has already
  // allocated at tick 500 when the failure is thrown, so the rollback
  // assertions below cannot pass vacuously. The at-failure captures start at
  // the before-state, so a wrapper that never runs fails instead of passing.
  let accountsAtFailure = accountsBefore;
  let latestAtFailure = beforeLatest;
  let stateAtFailure = beforeState;
  const originalRunFirmCycle = core.economyDomain.production.runFirmCycle.bind(core.economyDomain.production);
  core.economyDomain.production.runFirmCycle = (firm, inventories, context) => {
    const result = originalRunFirmCycle(firm, inventories, context);
    accountsAtFailure = core.firmAccounts.snapshot();
    latestAtFailure = core.skilledLabor.latest();
    stateAtFailure = structuredClone(core.economyDomain.snapshotState());
    throw new Error('forced lifecycle production failure');
  };
  assert.throws(() => core.step(1), /forced lifecycle production failure/, 'the injected failure fires');
  core.economyDomain.production.runFirmCycle = originalRunFirmCycle;

  assert.ok(
    accountsAtFailure.accounts.some((account) => account.cycles > 0),
    'settlement ran before the failure',
  );
  assert.equal(latestAtFailure?.tick, cadenceTick, 'the tick-500 labor clearing ran before the failure');
  assert.notDeepEqual(stateAtFailure, beforeState, 'economy state changed before the failure');

  assert.equal(core.clock.tick, 499);
  assert.deepEqual(serializeCore(core), before, 'the whole serialized economy is byte-identical after rollback');
  assert.deepEqual(core.firmAccounts.snapshot(), accountsBefore, 'firm accounts roll back to the pre-tick state');
  assert.deepEqual(core.economyDomain.snapshotState(), beforeState, 'economy scheduler state rolls back');
  assert.deepEqual(core.skilledLabor.latest(), beforeLatest, 'the derived labor clearing rolls back');
  assert.deepEqual(
    firmIds.map((firmId) => core.supplierChoice.lastSupplier(firmId)),
    beforeSuppliers,
    'derived supplier views roll back',
  );
  assert.deepEqual(core.kernel.random.snapshot(), beforeRandom, 'kernel RNG streams roll back');
  assert.equal(core.random.getState(), beforeLegacyRandom, 'the legacy RNG stream rolls back');

  // The kernel is fail-stop after a rollback, so the next successful tick runs
  // on a core hydrated from the rolled-back state; it must match the
  // uninterrupted twin exactly, labor clearing included.
  twin.step(1);
  const continued = hydrateCore(structuredClone(serializeCore(core)));
  continued.step(1);
  assert.equal(continued.clock.tick, cadenceTick);
  assert.deepEqual(serializeCore(continued), serializeCore(twin), 'the tick after rollback matches the uninterrupted twin');
  assert.deepEqual(continued.skilledLabor.latest(), twin.skilledLabor.latest(), 'the post-rollback clearing matches the twin');
});
