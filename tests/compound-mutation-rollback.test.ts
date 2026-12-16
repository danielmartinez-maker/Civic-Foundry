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

function liveTransitFleetCore(): SimulationCore {
  const core = new SimulationCore({ terrain: flatTerrain(), startingFunds: 1_000_000, seed: 11 });
  assert.equal(core.buildRoad(Array.from({ length: 14 }, (_, index) => ({ x: index + 2, y: 6 })), 'collector').ok, true);
  const stopA = core.transit.placeStop('surface_stop', 3, 5, core.treasury);
  const stopB = core.transit.placeStop('surface_stop', 14, 5, core.treasury);
  assert.ok(stopA.ok && stopA.id && stopB.ok && stopB.id, 'fixture: both stops placed');
  const lineId = core.transit.createLine('bus', 'Rollback Line');
  assert.equal(core.transit.setLineStops(lineId, [stopA.id, stopB.id]).ok, true);
  assert.equal(core.transit.setHeadway(lineId, 20), 20);
  assert.equal(core.transit.setFare(lineId, 2), 2);
  assert.equal(core.transit.setEnabled(lineId, true), true);
  assert.equal(core.placeTransitDepot('bus_depot', 8, 7).ok, true, 'fixture: depot placed');
  core.mobility.operations.setFleetLimit(lineId, 2);
  const cohort = (id: string, weight: number, from: string, to: string, directionKey: string) => ({
    id, personTripId: id, travelerWeight: weight, lineId, directionKey,
    boardingStopId: from, alightingStopId: to, destinationRoadNodeId: 'n:14,6',
    enqueuedTick: core.clock.tick, transferLegs: [],
  });
  assert.equal(core.mobility.passengers.enqueue(stopA.id, lineId, 'forward', cohort('transit-passenger:rollback-a', 150, stopA.id, stopB.id, 'forward')), true, 'fixture: forward cohort queued');
  assert.equal(core.mobility.passengers.enqueue(stopB.id, lineId, 'reverse', cohort('transit-passenger:rollback-b', 40, stopB.id, stopA.id, 'reverse')), true, 'fixture: reverse cohort queued');
  let busy = false;
  for (let waited = 0; waited < 600 && !busy; waited++) {
    core.step(1);
    busy = core.mobility.vehicles.listVehicles().some((v) => v.state === 'moving' && v.onboard.length > 0)
      && core.transitFleet.listUnits().some((u) => u.state === 'in_service')
      && core.mobility.passengers.totalWaitingWeight() > 0;
  }
  assert.ok(busy, 'fixture: a vehicle is moving with riders, a unit is in service, and riders are still waiting');
  return core;
}

function transitStateOf(core: SimulationCore) {
  return {
    fleet: core.transitFleet.snapshot(),
    passengers: core.mobility.passengers.snapshot(),
    vehicles: core.mobility.vehicles.snapshotState(),
    operations: core.mobility.operations.snapshotState(),
    mobility: core.mobility.snapshotState(),
  };
}

test('a failed tick rolls back a live transit fleet, queues, vehicles, operations, mobility, and fares', () => {
  const donor = liveTransitFleetCore();
  let rolledBack = false;
  for (let attempt = 0; attempt < 800 && !rolledBack; attempt++) {
    const beforeSave = serializeCore(donor);
    const clone = hydrateCore(structuredClone(beforeSave));
    const before = transitStateOf(clone);
    const beforeTick = clone.clock.tick;
    const waitingBefore = before.passengers.queues.reduce((sum, queue) => sum + queue.cohorts.reduce((inner, cohort) => inner + cohort.travelerWeight, 0), 0);
    const busyBefore = before.vehicles.vehicles.some((v) => v.state === 'moving' && v.onboard.length > 0)
      && before.fleet.units.some((u) => u.state === 'in_service')
      && waitingBefore > 0;
    // Fail after the operations step has mutated this tick's transit state: the
    // fleet dispatches/releases in there, vehicles board and move, fares accrue.
    // The at-failure capture starts at the before-state, so a wrapper that never
    // runs (or a tick in which the fleet did not change) cannot pass silently.
    const captured: { state: ReturnType<typeof transitStateOf> | null } = { state: null };
    const originalStep = clone.mobility.operations.step.bind(clone.mobility.operations);
    clone.mobility.operations.step = (tick, network, vehicles, queues, graph, pathfinding, roadTravelTime) => {
      originalStep(tick, network, vehicles, queues, graph, pathfinding, roadTravelTime);
      captured.state = transitStateOf(clone);
      throw new Error('forced transit tick failure');
    };
    assert.throws(() => clone.step(1), /forced transit tick failure/);
    const atFailure = captured.state;
    const fleetChanged = atFailure !== null && JSON.stringify(atFailure.fleet) !== JSON.stringify(before.fleet);
    const movingAtFailure = atFailure?.vehicles.vehicles.some((v) => v.state === 'moving') ?? false;
    if (!busyBefore || !fleetChanged || !movingAtFailure) {
      donor.step(1);
      continue;
    }
    rolledBack = true;
    assert.ok(atFailure, 'the transit operations step ran before the forced failure');
    assert.notDeepEqual(atFailure.fleet, before.fleet, 'the fleet changed during the failing tick (a dispatch or release)');
    assert.notDeepEqual(atFailure.operations, before.operations, 'operations counters changed during the failing tick');
    assert.notDeepEqual(atFailure.vehicles, before.vehicles, 'vehicles changed during the failing tick');
    assert.notDeepEqual(atFailure.mobility, before.mobility, 'mobility state changed during the failing tick');
    assert.ok(atFailure.fleet.units.some((u) => u.state === 'in_service'), 'a unit is in service at the failure');
    assert.ok(atFailure.vehicles.vehicles.some((v) => v.state === 'moving'), 'a vehicle is moving at the failure');
    assert.ok(waitingBefore > 0, 'riders were waiting when the tick began');

    assert.equal(clone.clock.tick, beforeTick, 'the failed tick did not advance the clock');
    const after = transitStateOf(clone);
    assert.deepEqual(after.fleet, before.fleet, 'transit fleet is rolled back');
    assert.deepEqual(after.passengers, before.passengers, 'passenger queues are rolled back');
    assert.deepEqual(after.vehicles, before.vehicles, 'transit vehicles are rolled back');
    assert.deepEqual(after.operations, before.operations, 'transit operations are rolled back');
    assert.deepEqual(after.mobility, before.mobility, 'mobility scheduler state is rolled back');
    assert.equal(
      after.operations.lines[0]?.fareRevenue,
      before.operations.lines[0]?.fareRevenue,
      'the fare ledger is rolled back',
    );
    assert.deepEqual(serializeCore(clone), beforeSave, 'the whole authoritative save is byte-identical after rollback');
  }
  assert.equal(rolledBack, true, 'expected a tick where the live fleet mutates before the forced failure');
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

test('transaction checkpoint captures and restores wastewater pending queues exactly', () => {
  const core = waterDeficitCore();
  for (let i = 0; i < 30 && (core.wastewater.snapshot().facilities[0]?.pendingUnits ?? 0) === 0; i++) core.step(1);
  const capturedWastewater = core.wastewater.snapshot();
  const capturedPending = capturedWastewater.facilities[0]!.pendingUnits;
  assert.ok(capturedPending > 0, 'first-pass inflow above treatment queued pending wastewater before capture');
  const checkpoint = captureAuthoritativeTransactionCheckpoint(core);

  core.step(60);
  assert.notDeepEqual(core.wastewater.snapshot(), capturedWastewater, 'pending queue changed after capture');

  restoreAuthoritativeTransactionCheckpoint(core, checkpoint);
  assert.deepEqual(core.wastewater.snapshot(), capturedWastewater);

  let pass = core.wastewater.lastPass();
  for (let i = 0; i < 20 && pass === null; i++) {
    core.step(1);
    pass = core.wastewater.lastPass();
  }
  assert.ok(pass, 'wastewater pass runs after rollback');
  const row = pass.facilities[0]!;
  assert.equal(capturedPending + row.collectedUnits, row.treatedUnits + row.pendingUnits + row.untreatedOverflowUnits);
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
