import test from 'node:test';
import assert from 'node:assert/strict';
import { TerrainGrid, type TerrainCell } from '../src/world/terrain/TerrainGrid.ts';
import { SimulationCore } from '../src/simulation/core/SimulationCore.ts';
import { collectHudMetrics } from '../src/ui/Hud.ts';
import {
  applyCurbRegulationDraft,
  applySignalTimingDraft,
  curbRegulationDraftAt,
  inspectCell,
  inspectPerson,
  renderCurbRegulationEditor,
  renderSignalTimingEditor,
  resetCurbRegulationDraft,
  resetSignalTimingDraft,
  signalTimingDraftAt,
  type SignalTimingDraft,
} from '../src/ui/Inspector.ts';
import { mapTrafficOverlay, type TrafficOverlayMode } from '../src/rendering/TrafficOverlayLayer.ts';
import { hydrateCore, serializeCore } from '../src/save/save.ts';
import { collectTransitOperations, collectTransitPanelState, TransitOperationsPanel, transitLineHint, type TransitOperationsLineView, type TransitOperationsView } from '../src/ui/TransitPanel.ts';
import { HouseholdsPeoplePanel, RealEstateFinancePanel, buildHouseholdsPeopleView, buildRealEstateFinanceView, collectHouseholdsPeople, collectRealEstateFinance, type HouseholdsPeopleView } from '../src/ui/LandHousingPanel.ts';
import { DEVELOPMENT_FINANCE_RULES } from '../src/data/economy.ts';
import { forecastMunicipalCashFlow } from '../src/simulation/economy/EconomySystem.ts';
import type { TransitPassengerCohort } from '../src/simulation/transit/PassengerQueueSystem.ts';
import { ageYearsOf } from '../src/simulation/population/PopulationSystem.ts';
import { seedOccupiedParcelSites } from './support/parcelTrafficFixture.ts';

function flatTerrain(width = 24, height = 14): TerrainGrid {
  const cells: TerrainCell[] = Array.from({ length: width * height }, () => ({ elevation: 0.5, water: false, buildable: true, biome: 'grass' as const }));
  return new TerrainGrid(width, height, cells);
}

function managedCore(): SimulationCore {
  const core = new SimulationCore({ terrain: flatTerrain(), startingFunds: 300_000, seed: 73 });
  core.buildRoad(Array.from({ length: 18 }, (_, i) => ({ x: i + 2, y: 7 })), 'collector');
  core.paintZone([{ x: 3, y: 6 }, { x: 4, y: 6 }, { x: 5, y: 6 }], 'residential');
  core.paintZone([{ x: 10, y: 6 }, { x: 11, y: 6 }], 'commercial');
  core.paintZone([{ x: 15, y: 6 }, { x: 16, y: 6 }], 'industrial');
  assert.equal(core.placeUtility('power', 4, 8).ok, true);
  assert.equal(core.placeUtility('water', 9, 8).ok, true);
  assert.equal(core.placeUtility('landfill', 14, 8).ok, true);
  core.step(500);
  return core;
}

test('HUD metrics mirror authoritative simulation snapshots', () => {
  const core = managedCore();
  const metrics = collectHudMetrics(core);
  assert.equal(metrics.treasury, core.treasury.balance);
  assert.equal(metrics.population, core.population.population);
  assert.equal(metrics.employed, core.employmentSnapshot.employed);
  assert.equal(metrics.jobs, core.employmentSnapshot.totalJobs);
  assert.equal(metrics.powerRatio, core.utilitySnapshot.power.serviceRatio);
  assert.equal(metrics.waterRatio, core.utilitySnapshot.water.serviceRatio);
  assert.equal(metrics.garbageRatio, core.garbageSnapshot.serviceRatio);
  assert.equal(metrics.activeVehicles, core.trafficSnapshot.activeVehicleCount);
  assert.equal(metrics.congestionIndex, core.trafficSnapshot.congestionIndex);
  assert.equal(metrics.jobAccessibility, core.trafficSnapshot.jobAccessibility);
  assert.deepEqual(metrics.taxRates, core.taxes.getRates());
});

test('cell inspector explains road and building state from authoritative systems', () => {
  const core = managedCore();
  const road = inspectCell(core, 8, 7);
  assert.equal(road.kind, 'road');
  assert.match(road.title, /collector/i);
  assert.ok(road.lines.some((line) => /capacity/i.test(line)));
  assert.ok(road.lines.some((line) => /congestion/i.test(line)));

  const building = core.buildings.occupied().find((item) => item.zone === 'residential');
  assert.ok(building);
  const inspected = inspectCell(core, building.x, building.y);
  assert.equal(inspected.kind, 'building');
  assert.ok(inspected.lines.some((line) => /power/i.test(line)));
  assert.ok(inspected.lines.some((line) => /water/i.test(line)));
});

test('cell inspector shows water facility storage and flows read-only', () => {
  const core = managedCore();
  const before = serializeCore(core);
  const water = inspectCell(core, 9, 8);
  assert.equal(water.kind, 'utility');
  assert.ok(water.lines.some((line) => /storage/i.test(line) && line.includes('150')), water.lines.join('\n'));
  assert.ok(water.lines.some((line) => /production/i.test(line)), water.lines.join('\n'));
  assert.ok(water.lines.some((line) => /delivered/i.test(line)), water.lines.join('\n'));
  assert.ok(water.lines.some((line) => /zone demand/i.test(line)), water.lines.join('\n'));

  const power = inspectCell(core, 4, 8);
  assert.equal(power.kind, 'utility');
  assert.ok(!power.lines.some((line) => /storage/i.test(line)), power.lines.join('\n'));

  assert.deepEqual(serializeCore(core), before, 'inspection mutates nothing');
});

test('cell inspector labels water flows pending before the first pass and mutates nothing', () => {
  const core = new SimulationCore({ terrain: flatTerrain(), startingFunds: 300_000, seed: 73 });
  core.buildRoad(Array.from({ length: 18 }, (_, i) => ({ x: i + 2, y: 7 })), 'collector');
  assert.equal(core.placeUtility('water', 9, 8).ok, true);

  const before = serializeCore(core);
  const pending = inspectCell(core, 9, 8);
  assert.equal(pending.kind, 'utility');
  assert.ok(pending.lines.some((line) => /storage/i.test(line) && line.includes('150')), pending.lines.join('\n'));
  assert.ok(pending.lines.some((line) => /pending next pass/i.test(line)), pending.lines.join('\n'));
  assert.ok(!pending.lines.some((line) => /Delivered: 0/.test(line)), pending.lines.join('\n'));
  assert.deepEqual(serializeCore(core), before, 'inspection and snapshot reads mutate nothing');

  const restored = hydrateCore(structuredClone(serializeCore(core)));
  const afterLoad = inspectCell(restored, 9, 8);
  assert.ok(afterLoad.lines.some((line) => /pending next pass/i.test(line)), afterLoad.lines.join('\n'));
});

test('cell inspector shows wastewater pending and flows on the water facility read-only', () => {
  const core = managedCore();
  const before = serializeCore(core);
  const water = inspectCell(core, 9, 8);
  assert.equal(water.kind, 'utility');
  assert.ok(water.lines.some((line) => /wastewater pending/i.test(line) && line.includes('/ 150 units')), water.lines.join('\n'));
  assert.ok(water.lines.some((line) => /wastewater collected/i.test(line) && /treated/i.test(line)), water.lines.join('\n'));
  assert.ok(water.lines.some((line) => /zone wastewater inflow/i.test(line)), water.lines.join('\n'));

  const power = inspectCell(core, 4, 8);
  assert.equal(power.kind, 'utility');
  assert.ok(!power.lines.some((line) => /wastewater/i.test(line)), power.lines.join('\n'));

  assert.deepEqual(serializeCore(core), before, 'inspection mutates nothing');
});

test('cell inspector shows empty wastewater queue before the first pass and mutates nothing on read', () => {
  const core = new SimulationCore({ terrain: flatTerrain(), startingFunds: 300_000, seed: 73 });
  core.buildRoad(Array.from({ length: 18 }, (_, i) => ({ x: i + 2, y: 7 })), 'collector');
  assert.equal(core.placeUtility('water', 9, 8).ok, true);

  const before = serializeCore(core);
  const inspected = inspectCell(core, 9, 8);
  assert.equal(inspected.kind, 'utility');
  assert.ok(inspected.lines.some((line) => /wastewater pending/i.test(line) && line.includes('0 / 150 units')), inspected.lines.join('\n'));
  assert.ok(!inspected.lines.some((line) => /wastewater collected/i.test(line)), inspected.lines.join('\n'));
  assert.deepEqual(serializeCore(core), before, 'inspection derives the empty queue without creating a record');
  assert.deepEqual(core.wastewater.snapshot().facilities, [{ facilityId: core.utilities.listFacilities()[0]!.id, pendingUnits: 0 }]);

  const restored = hydrateCore(structuredClone(serializeCore(core)));
  const afterLoad = inspectCell(restored, 9, 8);
  assert.ok(afterLoad.lines.some((line) => /wastewater pending/i.test(line)), afterLoad.lines.join('\n'));
});

test('cell inspector shows effective signal timing without mutating', () => {
  const core = new SimulationCore({ terrain: flatTerrain(14, 12), startingFunds: 300_000, seed: 5 });
  core.buildRoad(Array.from({ length: 14 }, (_, x) => ({ x, y: 6 })), 'collector');
  core.buildRoad(Array.from({ length: 12 }, (_, y) => ({ x: 7, y })), 'collector');
  const timingLine = (x: number, y: number): string | undefined =>
    inspectCell(core, x, y).lines.find((line) => line.startsWith('Signal cycle:'));

  assert.equal(timingLine(7, 6), undefined, 'stop-controlled junction shows no timing line');
  assert.deepEqual(core.setIntersectionControl(7, 6, 'signal'), { ok: true });
  assert.equal(
    timingLine(7, 6),
    'Signal cycle: 80 ticks (H through 30 · H left 10 · V through 30 · V left 10 · offset 0)',
  );
  assert.equal(timingLine(3, 6), undefined, 'non-junction road cell shows no timing line');

  assert.deepEqual(core.setIntersectionSignalTiming(7, 6, {
    cycleTicks: 40,
    horizontalThroughTicks: 15,
    horizontalLeftTicks: 5,
    verticalThroughTicks: 15,
    verticalLeftTicks: 5,
    phaseOffsetTicks: 3,
  }), { ok: true });
  assert.equal(
    timingLine(7, 6),
    'Signal cycle: 40 ticks (H through 15 · H left 5 · V through 15 · V left 5 · offset 3)',
  );

  const before = serializeCore(core);
  inspectCell(core, 7, 6);
  assert.deepEqual(serializeCore(core), before, 'inspection mutates nothing');

  assert.deepEqual(core.setIntersectionControl(7, 6, 'stop'), { ok: true });
  assert.equal(timingLine(7, 6), undefined, 'stored timing on a stop junction stays hidden and inert');
});

test('inspector signal-timing editor edits through the typed core command only', () => {
  const core = new SimulationCore({ terrain: flatTerrain(14, 12), startingFunds: 300_000, seed: 5 });
  core.buildRoad(Array.from({ length: 14 }, (_, x) => ({ x, y: 6 })), 'collector');
  core.buildRoad(Array.from({ length: 12 }, (_, y) => ({ x: 7, y })), 'collector');

  assert.equal(signalTimingDraftAt(core, 7, 6), null, 'stop-controlled junction has no timing draft');
  assert.equal(renderSignalTimingEditor(core, 7, 6), '', 'stop-controlled junction renders no editor');

  assert.deepEqual(core.setIntersectionControl(7, 6, 'signal'), { ok: true });
  assert.deepEqual(signalTimingDraftAt(core, 7, 6), {
    cycleTicks: '80',
    horizontalThroughTicks: '30',
    horizontalLeftTicks: '10',
    verticalThroughTicks: '30',
    verticalLeftTicks: '10',
    phaseOffsetTicks: '0',
  });
  const editor = renderSignalTimingEditor(core, 7, 6);
  for (const field of [
    'cycleTicks', 'horizontalThroughTicks', 'horizontalLeftTicks',
    'verticalThroughTicks', 'verticalLeftTicks', 'phaseOffsetTicks',
  ]) {
    assert.ok(editor.includes(`data-testid="signal-timing-${field}"`), `editor exposes ${field}`);
    assert.ok(editor.includes(`data-signal-timing-field="${field}"`), `editor binds ${field}`);
  }
  assert.ok(editor.includes('value="80"'), 'editor shows the effective cycle');
  assert.ok(editor.includes('data-testid="signal-timing-apply"'));
  assert.ok(editor.includes('data-testid="signal-timing-reset"'));

  const custom: SignalTimingDraft = {
    cycleTicks: '40',
    horizontalThroughTicks: '15',
    horizontalLeftTicks: '5',
    verticalThroughTicks: '15',
    verticalLeftTicks: '5',
    phaseOffsetTicks: '3',
  };
  assert.deepEqual(applySignalTimingDraft(core, 7, 6, custom), { ok: true });
  assert.deepEqual(core.signalTimingAt(7, 6), {
    cycleTicks: 40,
    horizontalThroughTicks: 15,
    horizontalLeftTicks: 5,
    verticalThroughTicks: 15,
    verticalLeftTicks: 5,
    phaseOffsetTicks: 3,
  });
  assert.deepEqual(signalTimingDraftAt(core, 7, 6), custom);
  assert.ok(
    inspectCell(core, 7, 6).lines.some((line) => line.startsWith('Signal cycle: 40 ticks')),
    'inspector line reflects the edited timing',
  );

  const restored = hydrateCore(structuredClone(serializeCore(core)));
  assert.deepEqual(restored.signalTimingAt(7, 6), core.signalTimingAt(7, 6), 'edited timing round-trips the save');
  assert.deepEqual(signalTimingDraftAt(restored, 7, 6), custom);

  const invalid: ReadonlyArray<readonly [string, SignalTimingDraft, RegExp]> = [
    ['non-integer cycle', { ...custom, cycleTicks: '40.5' }, /safe integer/],
    ['splits do not sum to cycle', { ...custom, verticalLeftTicks: '4' }, /sum/],
    ['offset outside the cycle', { ...custom, phaseOffsetTicks: '40' }, /phaseOffsetTicks/],
  ];
  for (const [label, draft, reason] of invalid) {
    const before = serializeCore(core);
    const result = applySignalTimingDraft(core, 7, 6, draft);
    assert.equal(result.ok, false, `${label} is rejected`);
    assert.match(result.reason ?? '', reason, `${label} surfaces the core reason`);
    assert.deepEqual(serializeCore(core), before, `${label} changes nothing`);
  }
  assert.deepEqual(signalTimingDraftAt(core, 7, 6), custom, 'rejected edits keep the previous timing');

  assert.deepEqual(resetSignalTimingDraft(core, 7, 6), { ok: true });
  assert.deepEqual(core.signalTimingAt(7, 6), {
    cycleTicks: 80,
    horizontalThroughTicks: 30,
    horizontalLeftTicks: 10,
    verticalThroughTicks: 30,
    verticalLeftTicks: 10,
    phaseOffsetTicks: 0,
  });
  assert.equal(
    serializeCore(core).transportation3R.intersections.signalTimings,
    undefined,
    'reset posts null, so no override is stored',
  );
  assert.ok(renderSignalTimingEditor(core, 7, 6).includes('value="80"'), 'editor shows the default again');

  assert.deepEqual(core.setIntersectionControl(7, 6, 'stop'), { ok: true });
  assert.equal(renderSignalTimingEditor(core, 7, 6), '', 'editor disappears for stop control');
});

test('inspector curb-regulation editor edits through the typed core command only', () => {
  const core = new SimulationCore({ terrain: flatTerrain(14, 12), startingFunds: 300_000, seed: 5 });
  core.buildRoad(Array.from({ length: 14 }, (_, x) => ({ x, y: 6 })), 'collector');

  assert.equal(curbRegulationDraftAt(core, 1, 1), null, 'non-road cell has no curb draft');
  assert.equal(renderCurbRegulationEditor(core, 1, 1), '', 'non-road cell renders no editor');
  assert.equal(curbRegulationDraftAt(core, 3, 6), '', 'a fresh segment drafts the derived default');
  assert.equal(core.curbRegulationOverrideAt(3, 6), null);

  const editor = renderCurbRegulationEditor(core, 3, 6);
  assert.ok(editor.includes('data-testid="curb-regulation-editor"'), 'editor renders for a curb segment');
  assert.ok(editor.includes('data-curb-regulation-field="regulation"'), 'editor binds the regulation select');
  assert.ok(editor.includes('data-testid="curb-regulation-select"'), 'editor exposes the select');
  for (const value of ['', 'none', 'metered', 'permit', 'no-parking', 'time-limited', 'loading'])
    assert.ok(editor.includes(`value="${value}"`), `editor offers regulation "${value}"`);
  assert.ok(editor.includes('value="" selected'), 'editor preselects the derived default');
  assert.ok(editor.includes('data-testid="curb-regulation-apply"'));
  assert.ok(editor.includes('data-testid="curb-regulation-reset"'));
  assert.equal(
    inspectCell(core, 3, 6).lines.some((line) => line.startsWith('Curb parking:')),
    false,
    'no override means no curb line in the road inspection',
  );

  assert.deepEqual(applyCurbRegulationDraft(core, 3, 6, 'metered'), { ok: true });
  assert.equal(core.curbRegulationOverrideAt(3, 6), 'metered');
  assert.equal(curbRegulationDraftAt(core, 3, 6), 'metered');
  assert.ok(renderCurbRegulationEditor(core, 3, 6).includes('value="metered" selected'), 'editor shows the set regulation');
  assert.ok(
    inspectCell(core, 3, 6).lines.some((line) => line.startsWith('Curb parking: metered')),
    'inspector line reflects the set regulation',
  );

  const restored = hydrateCore(structuredClone(serializeCore(core)));
  assert.equal(restored.curbRegulationOverrideAt(3, 6), 'metered', 'edited regulation round-trips the save');
  assert.equal(curbRegulationDraftAt(restored, 3, 6), 'metered');

  const before = serializeCore(core);
  const invalid = applyCurbRegulationDraft(core, 3, 6, 'sometimes');
  assert.equal(invalid.ok, false, 'an unknown regulation is rejected');
  assert.match(invalid.reason ?? '', /unknown curb regulation/, 'the core reason surfaces');
  assert.deepEqual(serializeCore(core), before, 'a rejected edit changes nothing');
  assert.equal(curbRegulationDraftAt(core, 3, 6), 'metered', 'rejected edits keep the previous regulation');

  // The empty draft posts null: applying "Default" clears the override.
  assert.deepEqual(applyCurbRegulationDraft(core, 3, 6, ''), { ok: true });
  assert.equal(core.curbRegulationOverrideAt(3, 6), null);
  assert.deepEqual(applyCurbRegulationDraft(core, 3, 6, 'permit'), { ok: true });
  assert.deepEqual(resetCurbRegulationDraft(core, 3, 6), { ok: true });
  assert.equal(core.curbRegulationOverrideAt(3, 6), null, 'reset posts null, so no override is stored');
  assert.equal(
    serializeCore(core).transportation3R.parking.curbRegulationOverrides,
    undefined,
    'reset leaves no override in the save',
  );
  assert.ok(renderCurbRegulationEditor(core, 3, 6).includes('value="" selected'), 'editor shows the default again');

  const arterial = new SimulationCore({ terrain: flatTerrain(14, 12), startingFunds: 300_000, seed: 5 });
  arterial.buildRoad(Array.from({ length: 14 }, (_, x) => ({ x, y: 6 })), 'arterial');
  assert.equal(curbRegulationDraftAt(arterial, 3, 6), null, 'arterial segment has no curb draft');
  assert.equal(renderCurbRegulationEditor(arterial, 3, 6), '', 'arterial segment renders no editor');
});

test('traffic overlay mapping is deterministic and mode-specific', () => {
  const core = managedCore();
  const modes: TrafficOverlayMode[] = ['congestion', 'speed', 'volume', 'bottlenecks'];
  for (const mode of modes) {
    const snapshot = mapTrafficOverlay(core.transportationGraph, core.traffic.edgeMetrics, core.trafficSnapshot, mode);
    assert.equal(snapshot.mode, mode);
    assert.equal(snapshot.edges.length, core.transportationGraph.edges.length);
    assert.ok(snapshot.legend.length > 0);
    assert.ok(snapshot.edges.every((edge) => Number.isFinite(edge.value) && edge.value >= 0));
  }
});

import { ToolController } from '../src/ui/ToolController.ts';

function transitOperationsCore(options: { headwayTicks?: number; fleetLimit?: number; enabled?: boolean } = {}): { core: SimulationCore; lineId: string; stopA: string; stopB: string; stopC: string } {
  const core = new SimulationCore({ terrain: flatTerrain(20, 10), startingFunds: 1_000_000, seed: 501 });
  assert.equal(core.buildRoad(Array.from({ length: 16 }, (_, i) => ({ x: i + 2, y: 5 })), 'collector').ok, true);
  const stopA = core.transit.placeStop('surface_stop', 3, 4, core.treasury).id!;
  const stopB = core.transit.placeStop('surface_stop', 9, 4, core.treasury).id!;
  const stopC = core.transit.placeStop('surface_stop', 15, 4, core.treasury).id!;
  assert.ok(stopA && stopB && stopC, 'all three stops placed');
  const lineId = core.transit.createLine('bus', 'Crosstown');
  assert.equal(core.transit.setLineStops(lineId, [stopA, stopB, stopC]).ok, true);
  core.transit.setHeadway(lineId, options.headwayTicks ?? 30);
  core.transit.setFare(lineId, 2);
  if (options.enabled ?? true) assert.equal(core.transit.setEnabled(lineId, true), true);
  core.mobility.operations.setFleetLimit(lineId, options.fleetLimit ?? 2);
  return { core, lineId, stopA, stopB, stopC };
}

test('transit operations view-model mirrors authoritative operations, fleet and queues', () => {
  const { core, lineId, stopA, stopC } = transitOperationsCore();
  core.step(300);

  const waitingAt = (id: string, cohort: TransitPassengerCohort): void => {
    assert.equal(core.mobility.passengers.enqueue(cohort.boardingStopId, lineId, cohort.directionKey, cohort), true, `enqueue at ${id}`);
  };
  waitingAt(stopA, Object.freeze({
    id: 'operations-passenger:1', personTripId: 'operations-trip:1', travelerWeight: 25,
    lineId, directionKey: 'forward', boardingStopId: stopA, alightingStopId: stopC,
    destinationRoadNodeId: 'n:15,5', enqueuedTick: core.clock.tick, transferLegs: Object.freeze([]),
  }));
  waitingAt(stopC, Object.freeze({
    id: 'operations-passenger:2', personTripId: 'operations-trip:2', travelerWeight: 10,
    lineId, directionKey: 'backward', boardingStopId: stopC, alightingStopId: stopA,
    destinationRoadNodeId: 'n:3,5', enqueuedTick: core.clock.tick, transferLegs: Object.freeze([]),
  }));

  const operations = core.mobility.operations.snapshotLineWithVehicles(lineId, core.mobility.vehicles);
  const fleet = core.transitFleet.lineView(lineId);
  const network = core.transit.getLine(lineId)!;
  const view = collectTransitOperations(core);

  assert.equal(view.lines.length, 1);
  const line = view.lines[0]!;
  assert.equal(line.lineId, lineId);
  assert.equal(line.name, network.name);
  assert.equal(line.mode, network.mode);
  assert.equal(line.enabled, network.enabled);
  assert.equal(line.stopCount, network.stopIds.length);
  assert.equal(line.fleetInService, fleet.inService);
  assert.equal(line.fleetReady, fleet.ready);
  assert.equal(line.fleetInMaintenance, fleet.inMaintenance);
  assert.equal(line.fleetCondition, fleet.meanCondition);
  assert.equal(line.fleetUnits, fleet.units);
  assert.equal(line.fleetLimit, operations.fleetLimit);
  assert.equal(line.activeVehicles, operations.activeVehicles);
  assert.equal(line.dispatchedRuns, operations.dispatchedRuns);
  assert.equal(line.missedRuns, operations.missedRuns);
  assert.equal(line.failedRuns, operations.failedRuns);
  assert.equal(line.onTimeShare, fleet.onTimeShare);
  assert.equal(line.bunchedArrivals, fleet.bunchedArrivals);
  assert.equal(line.boardings, operations.boardings);
  assert.equal(line.fareRevenue, operations.fareRevenue);
  assert.equal(line.operatingCost, operations.operatingCost);
  assert.equal(line.net, operations.fareRevenue - operations.operatingCost);
  assert.ok(operations.dispatchedRuns > 0, 'fixture line dispatched runs while ticking');

  const expectedWaiting = new Map<string, number>();
  for (const queue of core.mobility.passengers.snapshot().queues) {
    if (queue.lineId !== lineId) continue;
    expectedWaiting.set(queue.stopId, (expectedWaiting.get(queue.stopId) ?? 0) + queue.cohorts.reduce((sum, cohort) => sum + cohort.travelerWeight, 0));
  }
  const expectedTop = [...expectedWaiting.entries()]
    .filter(([, weight]) => weight > 0)
    .map(([stopId, waitingWeight]) => ({ stopId, waitingWeight }))
    .sort((a, b) => b.waitingWeight - a.waitingWeight || a.stopId.localeCompare(b.stopId))
    .slice(0, 3);
  assert.deepEqual(line.waiting, expectedTop);
  assert.ok(line.waiting.length > 0, 'enqueued riders are reported as waiting');
  assert.ok(line.hint.length > 0, 'every line carries a plain-language hint');

  assert.equal(view.network.lineCount, 1);
  assert.equal(view.network.totalFareRevenue, operations.fareRevenue);
  assert.equal(view.network.totalOperatingCost, operations.operatingCost);
  assert.equal(view.network.totalNet, line.net);
  assert.equal(view.network.worstLineId, lineId);
  assert.equal(view.network.worstLineName, network.name);
  assert.equal(view.network.worstLineNet, line.net);

  const html = new TransitOperationsPanel().render(view);
  assert.ok(html.includes('Crosstown'), 'panel names the line');
  assert.ok(html.includes(`${operations.dispatchedRuns} dispatched`), 'panel reports dispatched runs');
  assert.ok(html.includes(line.hint), 'panel shows the health hint');
});

test('transit operations panel never mutates the serialized core, even for a line that has never ticked', () => {
  const { core, lineId } = transitOperationsCore({ enabled: false });

  const before = serializeCore(core);
  const view = collectTransitOperations(core);
  const html = new TransitOperationsPanel().render(view);
  assert.deepEqual(serializeCore(core), before, 'building and rendering the panel changes nothing');

  const line = view.lines[0]!;
  assert.equal(line.enabled, false);
  assert.equal(line.hint, 'line is switched off');
  assert.equal(line.fleetInService, 0);
  assert.equal(line.fleetReady, 0);
  assert.equal(line.fleetInMaintenance, 0);
  assert.equal(line.dispatchedRuns, 0);
  assert.equal(line.missedRuns, 0);
  assert.equal(line.failedRuns, 0);
  assert.equal(line.boardings, 0);
  assert.equal(line.net, 0);
  assert.equal(view.network.worstLineId, lineId);
  assert.equal(view.network.worstLineNet, 0);
  assert.ok(html.includes('line is switched off'));

  // Authoritative getters agree with the peeked defaults (asserted after the
  // no-mutation captures above, because the ensuring getters may create rows).
  const operations = core.mobility.operations.snapshotLineWithVehicles(lineId, core.mobility.vehicles);
  const fleet = core.transitFleet.lineView(lineId);
  assert.equal(line.fareRevenue, operations.fareRevenue);
  assert.equal(line.operatingCost, operations.operatingCost);
  assert.equal(line.onTimeShare, fleet.onTimeShare);
  assert.equal(line.fleetCondition, fleet.meanCondition);
});

test('transit operations hint calls out missed slots when no unit can run', () => {
  const { core, lineId } = transitOperationsCore({ headwayTicks: 20, fleetLimit: 0 });
  core.step(120);

  const operations = core.mobility.operations.snapshotLine(lineId);
  assert.ok(operations.missedRuns > 0, 'slots expired unserved with a zero fleet limit');
  const view = collectTransitOperations(core);
  assert.equal(view.lines[0]!.missedRuns, operations.missedRuns);
  assert.equal(view.lines[0]!.hint, 'missed slots: add vehicles');
  assert.ok(new TransitOperationsPanel().render(view).includes('missed slots: add vehicles'));
});

test('transit operations network summary breaks worst-line ties by line id', () => {
  const { core, lineId } = transitOperationsCore({ enabled: false });
  const secondId = core.transit.createLine('bus', 'Second');
  assert.ok(secondId > lineId, 'second line sorts after the first');

  const view = collectTransitOperations(core);
  assert.equal(view.network.lineCount, 2);
  assert.equal(view.network.totalNet, 0);
  assert.equal(view.network.worstLineId, lineId, 'equal nets keep the earliest line id');
  assert.equal(view.network.worstLineName, 'Crosstown');
});

test('transit line hint names the most urgent problem first', () => {
  const healthy = {
    enabled: true, stopCount: 3, missedRuns: 0, unitShortfall: 0, failedRuns: 0,
    fleetReady: 2, fleetInService: 1, fleetInMaintenance: 0, leftBehindWeight: 0,
    bunchedArrivals: 0, onTimeShare: 1, net: 10, dispatchedRuns: 5,
  } as const;
  assert.equal(transitLineHint(healthy), 'running well');
  assert.equal(transitLineHint({ ...healthy, stopCount: 1 }), 'needs at least two stops to run');
  assert.equal(transitLineHint({ ...healthy, enabled: false, missedRuns: 3 }), 'line is switched off');
  assert.equal(transitLineHint({ ...healthy, missedRuns: 3, failedRuns: 2 }), 'missed slots: add vehicles');
  assert.equal(transitLineHint({ ...healthy, unitShortfall: 1 }), 'missed slots: add vehicles');
  assert.equal(transitLineHint({ ...healthy, failedRuns: 2 }), 'failed runs: check the route for closed roads');
  assert.equal(transitLineHint({ ...healthy, fleetReady: 0, fleetInService: 0, fleetInMaintenance: 2 }), 'all units in maintenance: wait for repairs or add vehicles');
  assert.equal(transitLineHint({ ...healthy, leftBehindWeight: 4 }), 'riders left behind: add capacity or shorten the headway');
  assert.equal(transitLineHint({ ...healthy, bunchedArrivals: 2 }), 'bunched arrivals: space the vehicles out');
  assert.equal(transitLineHint({ ...healthy, onTimeShare: 0.5 }), 'late arrivals: check for congestion on the route');
  assert.equal(transitLineHint({ ...healthy, net: -5 }), 'operating at a loss: raise the fare or carry more riders');
});

test('rendering the whole transit dock never mutates serialized state', () => {
  // The exact read entries GameApp's transit dock rendering calls, in order:
  // renderTransitStatus collects the panel state, then the operations board.
  const renderTransitDock = (core: SimulationCore): string => {
    const panelState = collectTransitPanelState(core);
    assert.ok(panelState.lines.length > 0, 'dock render sees the line');
    return new TransitOperationsPanel().render(collectTransitOperations(core));
  };

  const fresh = new SimulationCore({ terrain: flatTerrain(20, 10), startingFunds: 1_000_000, seed: 501 });
  assert.equal(fresh.buildRoad(Array.from({ length: 16 }, (_, i) => ({ x: i + 2, y: 5 })), 'collector').ok, true);
  const stopA = fresh.transit.placeStop('surface_stop', 3, 4, fresh.treasury).id!;
  const stopB = fresh.transit.placeStop('surface_stop', 15, 4, fresh.treasury).id!;
  const freshLineId = fresh.transit.createLine('bus', 'Crosstown');
  assert.equal(fresh.transit.setLineStops(freshLineId, [stopA, stopB]).ok, true);
  assert.equal(fresh.transit.setEnabled(freshLineId, true), true);

  const freshBefore = serializeCore(fresh);
  const freshHtml = renderTransitDock(fresh);
  assert.deepEqual(serializeCore(fresh), freshBefore, 'never-ticked line: dock render creates no ledger or schedule rows');
  assert.ok(freshHtml.includes('Crosstown'), 'dock render shows the never-ticked line');
  assert.ok(freshHtml.includes('no fleet'), 'an empty fleet renders as no fleet, not 100% condition');
  assert.ok(!freshHtml.includes('100% condition'));

  const { core, lineId } = transitOperationsCore();
  core.step(120);
  const tickedBefore = serializeCore(core);
  const tickedHtml = renderTransitDock(core);
  assert.deepEqual(serializeCore(core), tickedBefore, 'ticked line: dock render changes nothing');
  assert.ok(tickedHtml.includes('Crosstown'));
  assert.ok(lineId.length > 0);
});

test('peek transit getters equal the ensuring getters for absent and present rows', () => {
  const assertEquivalent = (core: SimulationCore, lineId: string): void => {
    const peekOperations = core.mobility.operations.peekLineWithVehicles(lineId, core.mobility.vehicles);
    const peekFleet = core.transitFleet.peekLineView(lineId);
    const operations = core.mobility.operations.snapshotLineWithVehicles(lineId, core.mobility.vehicles);
    const fleet = core.transitFleet.lineView(lineId);
    assert.deepEqual(peekOperations, operations);
    assert.deepEqual(peekFleet, fleet);
    assert.equal(peekOperations.fleetLimit, operations.fleetLimit);
    assert.equal(peekOperations.activeVehicles, operations.activeVehicles);
    assert.equal(peekFleet.shortfall, fleet.shortfall);
    assert.equal(peekFleet.leftBehindWeight, fleet.leftBehindWeight);
    assert.equal(peekFleet.units, fleet.units);
  };

  const absent = new SimulationCore({ terrain: flatTerrain(20, 10), startingFunds: 1_000_000, seed: 501 });
  assert.equal(absent.buildRoad(Array.from({ length: 16 }, (_, i) => ({ x: i + 2, y: 5 })), 'collector').ok, true);
  const stopA = absent.transit.placeStop('surface_stop', 3, 4, absent.treasury).id!;
  const stopB = absent.transit.placeStop('surface_stop', 15, 4, absent.treasury).id!;
  const absentLineId = absent.transit.createLine('bus', 'Dormant');
  assert.equal(absent.transit.setLineStops(absentLineId, [stopA, stopB]).ok, true);
  assertEquivalent(absent, absentLineId);

  const { core, lineId } = transitOperationsCore();
  core.step(120);
  assertEquivalent(core, lineId);
});

test('transit operations net is fare minus cost on a hand-computed ledger', () => {
  const { core, lineId } = transitOperationsCore({ enabled: false });
  core.mobility.operations.restoreState({
    lines: [Object.freeze({
      lineId, fleetLimit: 3, nextDispatchTick: 0, dispatchedRuns: 4, missedRuns: 1, failedRuns: 0,
      boardings: 15, completedPassengerWeight: 15, fareRevenue: 30, delayTicks: 0, vehicleTicks: 10, operatingCost: 12,
    })],
  });

  const view = collectTransitOperations(core);
  const line = view.lines[0]!;
  assert.equal(line.fareRevenue, 30);
  assert.equal(line.operatingCost, 12);
  assert.equal(line.net, 18, 'hand-computed: 30 fare - 12 cost = 18 net');
  assert.equal(line.boardings, 15);
  assert.equal(line.dispatchedRuns, 4);
  assert.equal(line.missedRuns, 1);
  assert.equal(line.fleetLimit, 3);
  assert.equal(line.activeVehicles, 0);
  assert.equal(view.network.totalNet, 18);
  assert.equal(view.network.worstLineNet, 18);
});

test('transit operations panel marks empty fleet and non-finite numbers instead of inventing values', () => {
  const baseLine: TransitOperationsLineView = Object.freeze({
    lineId: 'transit-line:1', name: 'Crosstown', mode: 'bus', enabled: true, stopCount: 3,
    fleetInService: 0, fleetReady: 0, fleetInMaintenance: 0, fleetCondition: 100, fleetUnits: 0,
    fleetLimit: 0, activeVehicles: 0, unitShortfall: 0,
    dispatchedRuns: 0, missedRuns: 0, failedRuns: 0, onTimeShare: 1, bunchedArrivals: 0,
    leftBehindWeight: 0, boardings: Number.NaN, fareRevenue: Number.POSITIVE_INFINITY,
    operatingCost: 12, net: Number.NaN, waiting: Object.freeze([]), hint: 'running well',
  });
  const view: TransitOperationsView = Object.freeze({
    lines: Object.freeze([baseLine]),
    roadDemand: Object.freeze({
      activeVehicleCount: 1,
      travelerWeight: 1,
      uniquePairCount: 1,
      omittedPairCount: 0,
      invalidVehicleCount: 0,
      cells: Object.freeze([Object.freeze({
        originBuildingId: '<img src=x onerror=1>',
        destinationBuildingId: 'b:target',
        vehicleCount: 1,
        travelerWeight: 1,
      })]),
    }),
    municipalSettlementTick: undefined,
    municipalCashFlowForecast: undefined,
    network: Object.freeze({
      lineCount: 1, totalFareRevenue: Number.NaN, totalOperatingCost: 12, totalNet: Number.POSITIVE_INFINITY,
      worstLineId: baseLine.lineId, worstLineName: baseLine.name, worstLineNet: Number.NaN,
    }),
  });

  const html = new TransitOperationsPanel().render(view);
  assert.ok(html.includes('no fleet'), 'empty fleet renders as no fleet');
  assert.ok(!html.includes('100% condition'), 'the no-units meanCondition default never reaches the panel');
  assert.ok(html.includes('—'), 'non-finite numbers render a visible marker');
  assert.ok(!html.includes('NaN'), 'panel never prints NaN');
  assert.ok(!html.includes('Infinity'), 'panel never prints Infinity');
  assert.ok(html.includes('&lt;img src=x onerror=1&gt;'), 'road building IDs are escaped before rendering');
  assert.ok(!html.includes('<img src=x onerror=1>'), 'road demand cannot inject markup');
});

// ---- City dashboards (Households & People, Real-estate finance): the read-only discipline
// mirrors Transit Operations — view-models are built through the collect entry points the
// housing dock controller calls, rendering never changes serializeCore, and every number
// below is either hand-computed from the fixture or mirrored from an authoritative getter.

function handPeopleView(): HouseholdsPeopleView {
  return buildHouseholdsPeopleView({
    people: Object.freeze({
      households: 10, people: 26, averageHouseholdSize: 2.6,
      byType: Object.freeze({ young_single: 2, single: 3, couple: 0, family: 5, single_parent: 0, senior_single: 0, senior_couple: 0 }),
      byAge: Object.freeze({ child: 4, youth: 2, adult: 16, senior: 4 }),
      byEducation: Object.freeze({ basic: 6, secondary: 12, tertiary: 4 }),
      byStatus: Object.freeze({ employed: 10, unemployed: 4, student: 7, retired: 5 }),
      laborForce: 14, vehicles: 7, averageSavings: 950, householdsInDebt: 2, totalDebt: 5000,
      lifeCycle: Object.freeze({ births: 3, deaths: 1, graduations: 2, cameOfAge: 4, retirements: 5, leftHome: 6 }),
    }),
    cohorts: Object.freeze([
      Object.freeze({ buildingId: 'b:family-lower', band: 'lower' as const, tenure: 'renter' as const, type: 'family' as const, households: 2, savings: 10_000, debt: 0 }),
      Object.freeze({ buildingId: 'b:family-upper', band: 'upper' as const, tenure: 'owner' as const, type: 'family' as const, households: 3, savings: 20_000, debt: 0 }),
      Object.freeze({ buildingId: 'b:single', band: 'middle' as const, tenure: 'renter' as const, type: 'single' as const, households: 3, savings: 5_000, debt: 0 }),
      Object.freeze({ buildingId: 'b:young', band: 'lower' as const, tenure: 'renter' as const, type: 'young_single' as const, households: 2, savings: 0, debt: 0 }),
    ]),
    unplacedResidents: 4,
  });
}

test('households dashboard view-model matches a hand-computed fixture', () => {
  const view = handPeopleView();
  assert.equal(view.population, 26);
  assert.equal(view.households, 10);
  assert.equal(view.averageHouseholdSize, 2.6);
  assert.equal(view.unplacedResidents, 4);
  const family = view.types.find((type) => type.type === 'family')!;
  assert.equal(family.households, 5);
  assert.equal(family.share, 0.5, 'hand-computed: 5 of 10 households are families');
  assert.deepEqual({ ...family.bandShares }, { lower: 0.4, middle: 0, upper: 0.6 }, 'hand-computed: 2 lower + 3 upper of 5 families');
  const single = view.types.find((type) => type.type === 'single')!;
  assert.equal(single.share, 0.3);
  assert.deepEqual({ ...single.bandShares }, { lower: 0, middle: 1, upper: 0 });
  // Hand-computed savings: 2*10000 + 3*20000 + 3*5000 + 2*0 = 95000 cents = $950.
  assert.equal(view.savings.total, 950);
  assert.equal(view.savings.average, 950);
  assert.equal(view.savings.debtShare, 0.2, 'hand-computed: 2 of 10 households in debt');
  assert.equal(view.savings.totalDebt, 5000);
  assert.equal(view.byAge.find((item) => item.label === 'Children')!.share, 4 / 26);
  assert.equal(view.byEducation.find((item) => item.label === 'Degree')!.share, 4 / 22, 'education shares use grown-ups (6+12+4) as the denominator');
  assert.equal(view.byActivity.find((item) => item.label === 'Working')!.share, 10 / 26);
  assert.equal(view.vehicles, 7);
  assert.deepEqual({ ...view.lifeCycle }, { births: 3, deaths: 1, graduations: 2, cameOfAge: 4, retirements: 5, leftHome: 6 });

  const html = new HouseholdsPeoplePanel().render(view);
  assert.ok(html.includes('Life events since founding'), 'cumulative life events are labelled as since founding, not a monthly trend');
  assert.ok(!html.includes('No households yet.'));
});

test('real-estate finance dashboard view-model matches a hand-computed fixture', () => {
  const lender = DEVELOPMENT_FINANCE_RULES.lenders[0]!;
  const contractor = DEVELOPMENT_FINANCE_RULES.contractors[0]!;
  const view = buildRealEstateFinanceView({
    tick: 100,
    development: Object.freeze({
      activeProjects: 2, constructionLoans: 300_000, crewsInUse: 15, crewCapacity: 18, escalation: 0.12,
      admitted: 2, completed: 1, cancelled: 0, deferredForContractors: 1, refusedFinancing: 1, refusedEquity: 0,
    }),
    projects: Object.freeze([
      Object.freeze({
        startTick: 0, completionTick: 400, lenderId: lender.id, contractorId: contractor.id,
        proForma: Object.freeze({ loan: 100_000, scheduleTicks: 400, delayTicks: 10 }),
      }),
      Object.freeze({
        startTick: 80, completionTick: 90, lenderId: lender.id, contractorId: contractor.id,
        proForma: Object.freeze({ loan: 200_000, scheduleTicks: 100, delayTicks: 30 }),
      }),
    ]),
    lenderExposure: new Map([[lender.id, lender.maxExposure / 2]]),
    crewsInUseByContractor: new Map([[contractor.id, 15]]),
    constructionDebt: 12_345.67,
    mortgages: Object.freeze({
      activeLoans: 2, outstanding: 50_000, averageRate: 0.05, originated: 3, originatedVolume: 90_000,
      cashPurchases: 1, rejectedApplications: Object.freeze({ lower: 1, middle: 0, upper: 0 }),
      interestPaid: 1000, principalRepaid: 2000, prepaid: 1,
    }),
    markets: Object.freeze({
      priceIndex: 1.25, averageRentPremium: 1.1, comparables: 4, leasesSigned: 5,
      homesSold: 2, rentCollected: 3000, saleVolume: 400_000,
    }),
    planning: Object.freeze({
      applications: 3,
      byStage: Object.freeze({ concept: 1, zoning: 0, variance: 0, 'planning-review': 0, permit: 2, financing: 0 }),
      variances: 1, expired: 2, started: 4, financingFailed: 1,
    }),
    developers: Object.freeze([
      Object.freeze({ cashCents: 100_000, debtCents: 30_000, constructionDebtCents: 100_000 }),
      Object.freeze({ cashCents: 150_000, debtCents: 70_000, constructionDebtCents: 234_500 }),
    ]),
  });

  // Hand-computed stages at tick 100: project 1 is 100/400 = 25% through (mid-build),
  // project 2 passed its completion tick 90 (past scheduled completion); delay 10+30 = 40.
  assert.deepEqual(view.development.byStage.map((stage) => stage.count), [0, 1, 0, 1]);
  assert.equal(view.development.delayTicks, 40);
  assert.equal(view.development.crewShare, 15 / 18);
  assert.equal(view.development.boomThreshold, DEVELOPMENT_FINANCE_RULES.boomThreshold);
  assert.equal(view.development.inBoom, true, 'hand-computed: 15/18 crew use exceeds the 60% boom threshold');
  assert.equal(view.development.constructionDebt, 12_345.67);
  const exposed = view.lenders.find((item) => item.id === lender.id)!;
  assert.equal(exposed.exposure, lender.maxExposure / 2);
  assert.equal(exposed.share, 0.5, 'hand-computed: exposure is half the lender limit');
  const crewed = view.contractors.find((item) => item.id === contractor.id)!;
  assert.equal(crewed.crewsInUse, 15);
  assert.equal(crewed.share, 15 / contractor.crews);
  // Hand-computed ledger aggregation: (100000+150000)/100 cash, (30000+70000)/100 debt,
  // (100000+234500)/100 construction debt.
  assert.deepEqual({ ...view.developers }, { count: 2, cash: 2500, debt: 1000, constructionDebt: 3345 });
  assert.equal(view.planning.lapsed, 2, 'lapsed mirrors the planning expired count');
  assert.equal(view.markets.priceIndex, 1.25);
  assert.equal(view.mortgages.outstanding, 50_000);

  const html = new RealEstateFinancePanel().render(view);
  assert.ok(html.includes('construction boom'));
  assert.ok(!html.includes('No real-estate finance data yet.'));
});

test('finance dashboard does not claim an empty history when a permit lapsed', () => {
  const core = new SimulationCore({ terrain: flatTerrain(24, 14), startingFunds: 300_000, seed: 73 });
  const view = collectRealEstateFinance(core);
  const html = new RealEstateFinancePanel().render({ ...view, planning: { ...view.planning, lapsed: 1 } });
  assert.ok(html.includes('1 lapsed'));
  assert.ok(!html.includes('No real-estate finance data yet.'));
});

test('rendering the city dashboards through the housing dock entry points never mutates a fresh core', () => {
  // The exact read entries LandHousingUiController.renderPanel calls for the dashboards.
  const renderDashboards = (core: SimulationCore): string =>
    new HouseholdsPeoplePanel().render(collectHouseholdsPeople(core))
    + new RealEstateFinancePanel().render(collectRealEstateFinance(core));

  const fresh = new SimulationCore({ terrain: flatTerrain(24, 14), startingFunds: 300_000, seed: 73 });
  const before = serializeCore(fresh);
  const html = renderDashboards(fresh);
  assert.match(html, /<h3 class="dashboard-heading">Households &amp; People<\/h3>/);
  assert.match(html, /<h3 class="dashboard-heading">Real estate &amp; construction finance<\/h3>/);
  assert.deepEqual(serializeCore(fresh), before, 'building and rendering both dashboards changes nothing on a fresh core');
  assert.ok(html.includes('No households yet.'), 'empty city shows the households empty state');
  assert.ok(html.includes('No real-estate finance data yet.'), 'empty city shows the finance empty state');

  // The peeked/collect defaults agree with the authoritative getters (checked after the
  // no-mutation capture above, mirroring the transit operations contract).
  const people = fresh.peopleSummary();
  assert.equal(collectHouseholdsPeople(fresh).households, people.households);
  assert.equal(collectHouseholdsPeople(fresh).population, people.people);
  assert.equal(collectRealEstateFinance(fresh).development.activeProjects, fresh.developmentFinance.summary(fresh.clock.tick).activeProjects);
  assert.equal(collectRealEstateFinance(fresh).development.constructionDebt, fresh.developmentFinance.outstandingCents() / 100);
});

test('rendering the city dashboards through the housing dock entry points never mutates a ticked core and mirrors authoritative getters', () => {
  const renderDashboards = (core: SimulationCore): string =>
    new HouseholdsPeoplePanel().render(collectHouseholdsPeople(core))
    + new RealEstateFinancePanel().render(collectRealEstateFinance(core));

  const core = managedCore();
  const tick = core.clock.tick;
  const before = serializeCore(core);
  const html = renderDashboards(core);
  assert.deepEqual(serializeCore(core), before, 'building and rendering both dashboards changes nothing after ticks');

  const people = core.peopleSummary();
  const peopleView = collectHouseholdsPeople(core);
  assert.equal(peopleView.households, people.households);
  assert.equal(peopleView.population, people.people);
  assert.equal(peopleView.averageHouseholdSize, people.averageHouseholdSize);
  assert.equal(peopleView.unplacedResidents, core.housingChoiceSnapshot.unplacedResidents);
  assert.deepEqual({ ...peopleView.lifeCycle }, { ...core.households.lifeCycleTotals() });
  assert.equal(peopleView.savings.average, people.averageSavings);
  assert.equal(peopleView.savings.totalDebt, people.totalDebt);
  assert.equal(peopleView.savings.householdsInDebt, people.householdsInDebt);

  const finance = collectRealEstateFinance(core);
  const summary = core.developmentFinance.summary(tick);
  assert.equal(finance.development.activeProjects, summary.activeProjects);
  assert.equal(finance.development.constructionLoans, summary.constructionLoans);
  assert.equal(finance.development.crewsInUse, summary.crewsInUse);
  assert.equal(finance.development.crewCapacity, summary.crewCapacity);
  assert.equal(finance.development.escalation, summary.escalation);
  assert.equal(finance.development.constructionDebt, core.developmentFinance.outstandingCents() / 100);
  assert.deepEqual({ ...finance.mortgages }, { ...core.mortgages.summary() });
  assert.equal(finance.markets.priceIndex, core.propertyMarkets.summary().priceIndex);
  assert.equal(finance.markets.comparables, core.propertyMarkets.summary().comparables);
  assert.equal(finance.planning.applications, core.planning.summary(tick).applications);
  const ledgerConstructionDebt = core.realEstate.snapshot().owners
    .filter((owner) => owner.kind === 'developer')
    .reduce((sum, owner) => sum + owner.constructionDebtCents, 0) / 100;
  assert.equal(finance.developers.constructionDebt, ledgerConstructionDebt);
  assert.equal(html.includes('No households yet.'), !(people.households > 0), 'empty text appears exactly when there are no households');
});

test('city dashboard panels escape interpolated labels and render non-finite values as a dash', () => {
  const peopleBase = handPeopleView();
  const badPeople: HouseholdsPeopleView = Object.freeze({
    ...peopleBase,
    averageHouseholdSize: Number.NaN,
    types: Object.freeze(peopleBase.types.map((type) => type.type === 'family'
      ? Object.freeze({ ...type, label: '<script>alert(1)</script>' })
      : type)),
    savings: Object.freeze({ ...peopleBase.savings, total: Number.NaN, average: Number.POSITIVE_INFINITY }),
    lifeCycle: Object.freeze({ ...peopleBase.lifeCycle, births: Number.NaN }),
  });
  const peopleHtml = new HouseholdsPeoplePanel().render(badPeople);
  assert.ok(peopleHtml.includes('&lt;script&gt;'), 'household type labels are escaped');
  assert.ok(!peopleHtml.includes('<script>'), 'no raw script tag reaches the panel');
  assert.ok(peopleHtml.includes('—'), 'non-finite household values render a visible dash');
  assert.ok(!peopleHtml.includes('NaN'), 'panel never prints NaN');
  assert.ok(!peopleHtml.includes('Infinity'), 'panel never prints Infinity');

  const financeBase = buildRealEstateFinanceView({
    tick: 0,
    development: Object.freeze({
      activeProjects: 1, constructionLoans: 1000, crewsInUse: 3, crewCapacity: 18, escalation: 0.1,
      admitted: 1, completed: 0, cancelled: 0, deferredForContractors: 0, refusedFinancing: 0, refusedEquity: 0,
    }),
    projects: Object.freeze([]),
    lenderExposure: new Map(),
    crewsInUseByContractor: new Map(),
    constructionDebt: 0,
    mortgages: Object.freeze({
      activeLoans: 1, outstanding: 1000, averageRate: 0.05, originated: 1, originatedVolume: 1000,
      cashPurchases: 0, rejectedApplications: Object.freeze({ lower: 0, middle: 0, upper: 0 }),
      interestPaid: 0, principalRepaid: 0, prepaid: 0,
    }),
    markets: Object.freeze({
      priceIndex: 1, averageRentPremium: 1, comparables: 1, leasesSigned: 0, homesSold: 0, rentCollected: 0, saleVolume: 0,
    }),
    planning: Object.freeze({
      applications: 0,
      byStage: Object.freeze({ concept: 0, zoning: 0, variance: 0, 'planning-review': 0, permit: 0, financing: 0 }),
      variances: 0, expired: 0, started: 0, financingFailed: 0,
    }),
    developers: Object.freeze([]),
  });
  const badFinance = Object.freeze({
    ...financeBase,
    development: Object.freeze({ ...financeBase.development, constructionDebt: Number.NaN, escalation: Number.NaN, delayTicks: Number.POSITIVE_INFINITY }),
    lenders: Object.freeze(financeBase.lenders.map((lender, index) => index === 0
      ? Object.freeze({ ...lender, label: '<img src=x onerror=alert(1)>' })
      : lender)),
    mortgages: Object.freeze({ ...financeBase.mortgages, averageRate: Number.NaN }),
    markets: Object.freeze({ ...financeBase.markets, priceIndex: Number.POSITIVE_INFINITY, averageRentPremium: Number.NaN }),
  });
  const financeHtml = new RealEstateFinancePanel().render(badFinance);
  assert.ok(financeHtml.includes('&lt;img'), 'lender labels are escaped');
  assert.ok(!financeHtml.includes('<img'), 'no raw img tag reaches the panel');
  assert.ok(financeHtml.includes('—'), 'non-finite finance values render a visible dash');
  assert.ok(!financeHtml.includes('NaN'), 'panel never prints NaN');
  assert.ok(!financeHtml.includes('Infinity'), 'panel never prints Infinity');
});

test('tool controller routes player mutations through SimulationCore and bulldoze refreshes city geometry', () => {
  const core = new SimulationCore({ terrain: flatTerrain(12, 10), startingFunds: 100_000, seed: 9 });
  const tools = new ToolController();
  tools.setTool('road-collector');
  const built = tools.applyPath(core, [{ x: 2, y: 5 }, { x: 3, y: 5 }, { x: 4, y: 5 }]);
  assert.equal(built.ok, true);
  assert.equal(core.roads.list().length, 3);
  tools.setTool('zone-residential');
  assert.equal(tools.applyCell(core, 3, 4).ok, true);
  assert.equal(core.zoning.get(3, 4), 'residential');
  tools.setTool('bulldoze');
  assert.equal(tools.applyCell(core, 3, 5).ok, true);
  assert.equal(core.roads.has(3, 5), false);
});

test('Personhood P1 inspector lists residents capped at 25 and a read-only person card, mutating nothing', () => {
  const core = managedCore();
  const building = core.buildings.occupied().find((item) => item.zone === 'residential' && core.personsInBuilding(item.id).length > 0);
  assert.ok(building, 'fixture residential building has derived persons');
  const residents = core.personsInBuilding(building.id);
  const before = serializeCore(core);
  const inspected = inspectCell(core, building.x, building.y);
  assert.ok(inspected.lines.some((line) => line === `Residents: ${residents.length} people`), inspected.lines.join('\n'));
  const rowPattern = /· (child|youth|adult|senior) · (student|employed|unemployed|retired)$/;
  const rows = inspected.lines.filter((line) => rowPattern.test(line));
  assert.equal(rows.length, Math.min(25, residents.length), 'resident rows capped at 25');
  const first = residents[0]!;
  const expectedFirstRow = `${first.displayName} · ${ageYearsOf(first.birthTick, core.clock.tick)} · ${first.ageGroup} · ${first.status}`;
  assert.ok(rows.includes(expectedFirstRow), `first row ${expectedFirstRow} present`);
  if (residents.length > 25) {
    assert.ok(inspected.lines.some((line) => line === `and ${residents.length - 25} more`), 'overflow line names the hidden count');
  }
  const card = inspectPerson(core, first.id);
  assert.equal(card.kind, 'person');
  assert.equal(card.title, first.displayName);
  assert.ok(card.lines.some((line) => line === `ID: ${first.id}`));
  assert.ok(card.lines.some((line) => line === `Age: ${ageYearsOf(first.birthTick, core.clock.tick)} · ${first.ageGroup}`));
  const housemates = residents.filter((member) => member.householdId === first.householdId);
  const membersLine = card.lines.find((line) => line.startsWith('Household members:'));
  assert.ok(membersLine, 'person card lists household members');
  for (const member of housemates) assert.ok(membersLine.includes(member.displayName), `card names housemate ${member.displayName}`);
  assert.equal(core.personAt(first.id)?.displayName, first.displayName, 'card agrees with the typed getter');
  const unknown = inspectPerson(core, 'person:999999');
  assert.equal(unknown.kind, 'person');
  assert.ok(unknown.lines.some((line) => line.startsWith('Unknown person:')), 'unknown persons report instead of throwing');
  assert.deepEqual(serializeCore(core), before, 'inspection mutates nothing');
});

test('Personhood P1 inspector on a pre-sync core shows no residents instead of throwing', () => {
  const core = new SimulationCore({ terrain: flatTerrain(), startingFunds: 100_000, seed: 3 });
  core.buildRoad(Array.from({ length: 18 }, (_, i) => ({ x: i + 2, y: 8 })), 'collector');
  core.buildings.restore([
    { id: 'building:home', lotId: 'lot:home', x: 6, y: 7, zone: 'residential', definitionId: 'residential_fixture', status: 'occupied', constructionStartedTick: 0, completionTick: 0 },
  ]);
  core.population.restore(10);
  const before = serializeCore(core);
  const inspected = inspectCell(core, 6, 7);
  assert.equal(inspected.kind, 'building');
  assert.ok(!inspected.lines.some((line) => line.startsWith('Residents:')), 'no placements/cohorts yet, so no residents lines');
  assert.deepEqual(core.personsInBuilding('building:home'), []);
  assert.deepEqual(core.personReadModel().persons, [], 'pre-sync read model is empty, not an apportionment error');
  assert.deepEqual(serializeCore(core), before, 'inspection mutates nothing');
});


test('transit operations exposes read-only road demand and a conditional fiscal forecast without requiring a transit line', () => {
  const core = new SimulationCore({ terrain: flatTerrain(), startingFunds: 100_000, seed: 41 });
  const before = serializeCore(core);
  const initialView = collectTransitOperations(core);
  const initialHtml = new TransitOperationsPanel().render(initialView);
  assert.deepEqual(serializeCore(core), before, 'collecting and rendering analytics does not mutate the city');
  assert.equal(initialView.roadDemand.activeVehicleCount, 0);
  assert.equal(initialView.municipalSettlementTick, undefined);
  assert.equal(initialView.municipalCashFlowForecast, undefined);
  assert.ok(initialHtml.includes('Road demand'), 'the road matrix is visible without transit lines');
  assert.ok(initialHtml.includes('No active road trips'), 'empty road demand has an explicit state');
  assert.ok(initialHtml.includes('No municipal settlement has been posted yet'), 'initial cash flow is not presented as a forecast');

  core.step(50);
  const afterTick = serializeCore(core);
  const settledView = collectTransitOperations(core);
  const settledHtml = new TransitOperationsPanel().render(settledView);
  assert.deepEqual(serializeCore(core), afterTick, 'settled analytics remain read-only');
  assert.equal(settledView.municipalSettlementTick, 50);
  assert.ok(settledView.municipalCashFlowForecast);
  assert.deepEqual(
    settledView.roadDemand,
    core.trafficAnalytics.evaluateOriginDestination(core.traffic.activeVehicles),
    'the panel uses current in-flight road trips, not completed-trip history',
  );
  assert.ok(settledHtml.includes('Conditional cash-flow forecast'));
  assert.ok(settledHtml.includes('12 settlement periods'));
  assert.ok(settledHtml.includes('Latest settlement at tick 50'));
});

test('municipal cash-flow forecast repeats current liquidity rules and does not carry unpaid costs as arrears', () => {
  const forecast = forecastMunicipalCashFlow(100, {
    taxRevenue: 40,
    facilityOperatingCost: 80,
    utilityOperatingCost: 40,
    serviceOperatingCost: 30,
    transitOperatingCost: 10,
    transitFareRevenue: 10,
    paidOperatingCost: 80,
    unpaidOperatingCost: 0,
    netRecurringBalance: -30,
    cashBalance: 70,
  });

  assert.ok(forecast);
  assert.deepEqual(forecast.projections, [
    { settlementPeriods: 1, cashBalance: 70, unpaidOperatingCost: 0 },
    { settlementPeriods: 3, cashBalance: 10, unpaidOperatingCost: 0 },
    { settlementPeriods: 12, cashBalance: 0, unpaidOperatingCost: 30 },
  ]);
  assert.equal(forecast.netRecurringBalance, -30);
  assert.equal(forecast.carriesUnpaidOperatingCostForward, false);
  assert.ok(Object.isFrozen(forecast));
  assert.ok(Object.isFrozen(forecast.projections));
  assert.ok(forecast.projections.every(Object.isFrozen));
  assert.equal(forecastMunicipalCashFlow(100, { ...forecastFixtureSettlement(), facilityOperatingCost: Number.NaN }), undefined);
});

function forecastFixtureSettlement() {
  return {
    taxRevenue: 40,
    facilityOperatingCost: 80,
    utilityOperatingCost: 40,
    serviceOperatingCost: 30,
    transitOperatingCost: 10,
    transitFareRevenue: 10,
    paidOperatingCost: 80,
    unpaidOperatingCost: 0,
    netRecurringBalance: -30,
    cashBalance: 70,
  };
}

test('transit operations derives its road matrix from active road vehicles in a live city', () => {
  const core = new SimulationCore({ terrain: flatTerrain(22, 14), startingFunds: 250_000, seed: 33 });
  core.buildRoad(Array.from({ length: 16 }, (_, i) => ({ x: i + 2, y: 7 })), 'collector');
  core.paintZone([{ x: 3, y: 6 }, { x: 5, y: 6 }, { x: 7, y: 6 }], 'residential');
  core.paintZone([{ x: 10, y: 6 }, { x: 12, y: 6 }], 'commercial');
  core.paintZone([{ x: 14, y: 6 }, { x: 16, y: 6 }], 'industrial');
  assert.equal(core.placeUtility('power', 4, 8).ok, true);
  assert.equal(core.placeUtility('water', 8, 8).ok, true);
  assert.equal(core.placeUtility('landfill', 13, 8).ok, true);
  seedOccupiedParcelSites(core, [
    { x: 3, y: 6, zone: 'residential' },
    { x: 5, y: 6, zone: 'residential' },
    { x: 7, y: 6, zone: 'residential' },
    { x: 10, y: 6, zone: 'commercial' },
    { x: 12, y: 6, zone: 'commercial' },
    { x: 14, y: 6, zone: 'industrial' },
    { x: 16, y: 6, zone: 'industrial' },
  ], 24);
  core.step(1600);
  for (let tick = 0; tick < 500 && core.traffic.activeVehicles.length === 0; tick++) core.step(1);
  const activeVehicles = core.traffic.activeVehicles;
  assert.ok(activeVehicles.length > 0, 'fixture has in-flight road trips');

  const before = serializeCore(core);
  const view = collectTransitOperations(core);
  const html = new TransitOperationsPanel().render(view);
  assert.deepEqual(serializeCore(core), before, 'collecting and rendering active road demand does not mutate the city');
  assert.deepEqual(view.roadDemand, core.trafficAnalytics.evaluateOriginDestination(activeVehicles));
  assert.equal(view.roadDemand.activeVehicleCount, activeVehicles.length);
  assert.ok(view.roadDemand.cells.length > 0);
  assert.ok(html.includes('In-flight origin-destination matrix'));
});
