import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { SimulationCore } from '../src/simulation/core/SimulationCore.ts';
import { TerrainGrid } from '../src/world/terrain/TerrainGrid.ts';
import { inspectCell, parseTerrainSculptRequest, renderTerrainSculptEditor } from '../src/ui/Inspector.ts';
import { serializeCore } from '../src/save/save.ts';

test('WLD-01 terrain editor quotes real costs read-only and rejects blank drafts', () => {
  const core = new SimulationCore({ terrain: new TerrainGrid(8, 6, Array.from({ length: 48 }, () => ({ elevation: 0.5, water: false, buildable: true, biome: 'grass' }))), startingFunds: 100_000 });
  const before = core.world.snapshotAuthoritative();
  const draft = { operation: 'raise', amountMeters: '1', radius: '0' };
  assert.deepEqual(parseTerrainSculptRequest(3, 3, draft), { x: 3, y: 3, radius: 0, operation: 'raise', amountMeters: 1 });
  const html = renderTerrainSculptEditor(core, 3, 3, draft);
  assert.match(html, /3700\.00/u);
  assert.match(html, /900\.000 m³ fill/u);
  assert.match(html, /data-action="apply-terrain-sculpt"/u);
  assert.deepEqual(core.world.snapshotAuthoritative(), before);
  assert.equal(core.treasury.balance, 100_000);
  for (const bad of [{ ...draft, amountMeters: '' }, { ...draft, amountMeters: ' ' }, { ...draft, radius: '' }, { ...draft, radius: 'NaN' }, { ...draft, operation: 'unknown' }]) assert.equal(parseTerrainSculptRequest(3, 3, bad), null);
  assert.deepEqual(parseTerrainSculptRequest(3, 3, { ...draft, operation: 'level', amountMeters: '' }), { x: 3, y: 3, radius: 0, operation: 'level' });
  const unsafe = renderTerrainSculptEditor(core, 3, 3, { ...draft, amountMeters: '<img src=x onerror=alert(1)>' });
  assert.ok(!unsafe.includes('<img'));
  assert.match(unsafe, /disabled/u);
});

const worldRenderer = readFileSync(new URL('../src/rendering/WorldRenderer.ts', import.meta.url), 'utf8');
const groundPass = readFileSync(new URL('../src/rendering/passes/GroundRenderPass.ts', import.meta.url), 'utf8');

test('presentation remains read-only and terrain-facade driven for world sizing and ground art', () => {
  assert.match(worldRenderer, /worldSize\(core\)/);
  assert.match(groundPass, /core\.terrain\.width/);
  assert.match(groundPass, /core\.terrain\.height/);
  assert.match(groundPass, /core\.terrain\.get\(x, y\)/);
  const source = `${worldRenderer}\n${groundPass}`;
  for (const forbidden of ['runDesignStorm(', 'serializeCore(', 'hydrateCore(', 'world.runDesignStorm(', 'world.snapshotAuthoritative(']) {
    assert.equal(source.includes(forbidden), false, `renderer must not call mutation/save API: ${forbidden}`);
  }
});

test('WLD-02 terrain inspection exposes physical material limits and real watershed routing read-only', () => {
  const core = new SimulationCore({ terrain: new TerrainGrid(8, 6, Array.from({ length: 48 }, () => ({ elevation: 0.5, water: false, buildable: true, biome: 'grass' }))), seed: 19 });
  const before = serializeCore(core), events = core.kernel.events.list();
  const view = inspectCell(core, 3, 3);
  assert.equal(view.kind, 'terrain');
  const text = view.lines.join('\n');
  assert.match(text, /Ground material: loam/);
  assert.match(text, /In-place upper stratum: 1800\.0 m³/);
  assert.match(text, /Dry excavation envelope: 1800\.0 m³ to 2\.000 m/);
  assert.match(text, /Groundwater: 5\.000 m/);
  assert.match(text, /Upstream contribution: \d+ m²/);
  assert.match(text, /Drainage outlet: \(\d+, \d+\)/);
  assert.match(text, /not proven reserves or extraction permission/);
  assert.deepEqual(serializeCore(core), before);
  assert.deepEqual(core.kernel.events.list(), events);
});
