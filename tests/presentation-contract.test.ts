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
  renderCurbRegulationEditor,
  renderSignalTimingEditor,
  resetCurbRegulationDraft,
  resetSignalTimingDraft,
  signalTimingDraftAt,
  type SignalTimingDraft,
} from '../src/ui/Inspector.ts';
import { mapTrafficOverlay, type TrafficOverlayMode } from '../src/rendering/TrafficOverlayLayer.ts';
import { hydrateCore, serializeCore } from '../src/save/save.ts';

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
