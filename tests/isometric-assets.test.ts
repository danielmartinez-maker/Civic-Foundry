import test from 'node:test';
import assert from 'node:assert/strict';
import { atlasFrameForEntry, normalizedSpriteAnchor, planManifestFrames, validateAssetManifest } from '../src/rendering/assets/AssetManifestValidation.ts';
import { AssetRegistry } from '../src/rendering/assets/AssetRegistry.ts';
import { PASS_A_ASSET_MANIFEST, PASS_A_BUILDING_VARIANTS, PASS_A_VEHICLE_FAMILIES, TRANSPORT_MARKER_TYPES } from '../src/rendering/assets/PassAAssetManifest.ts';
import { SimulationCore } from '../src/simulation/core/SimulationCore.ts';
import { objectCommands, staticSceneSignature } from '../src/rendering/passes/ObjectRenderPass.ts';
import type { AssetManifest } from '../src/rendering/assets/AssetTypes.ts';

function validManifest(): AssetManifest {
  return {
    schemaVersion: 1,
    atlases: [{ atlasId: 'a', url: './a.png', width: 128, height: 64 }],
    entries: [{ assetId: 'terrain_grass_01', variantKey: 'terrain_grass_01', atlasId: 'a', sourceRect: { x: 0, y: 0, width: 128, height: 64 }, footprint: { width: 1, height: 1 }, anchor: { x: 64, y: 32 }, category: 'terrain', subcategory: 'grass', orientation: 0, weight: 1, tags: ['symmetric'] }],
  };
}

test('valid manifest has no validation errors', () => assert.deepEqual(validateAssetManifest(validManifest()), []));

test('transient atlas-not-ready fallback does not pollute diagnostics', () => {
  const registry = new AssetRegistry(validManifest());
  assert.equal(registry.resolveAssetId('terrain_grass_01').kind, 'fallback');
  assert.deepEqual(registry.diagnostics(), []);
});

test('manifest validation reports duplicate IDs and invalid geometry', () => {
  const base = validManifest(); const entry = base.entries[0]!;
  const manifest: AssetManifest = { ...base, entries: [entry, { ...entry, sourceRect: { x: 120, y: 0, width: 128, height: 64 }, weight: 0 }] };
  const errors = validateAssetManifest(manifest).join('\n');
  assert.match(errors, /duplicate assetId/); assert.match(errors, /sourceRect exceeds atlas/); assert.match(errors, /weight must be positive/);
});

test('Pass A manifest validates and contains complete Tier 1 coverage', () => {
  assert.deepEqual(validateAssetManifest(PASS_A_ASSET_MANIFEST), []);
  const entries = PASS_A_ASSET_MANIFEST.entries;
  assert.equal(entries.filter((e) => e.category === 'terrain').length, 8);
  assert.equal(entries.filter((e) => e.category === 'road').length, 48);
  assert.equal(new Set(entries.filter((e) => e.category === 'building').map((e) => e.variantKey)).size, 27);
  assert.equal(PASS_A_BUILDING_VARIANTS.length, 27);
  assert.equal(entries.filter((e) => e.category === 'construction').length, 12);
  assert.equal(entries.filter((e) => e.category === 'civic').length, 9);
  assert.equal(entries.filter((e) => e.category === 'utility').length, 3);
  assert.equal(entries.filter((e) => e.category === 'vegetation').length, 9);
  assert.equal(entries.filter((e) => e.category === 'vehicle').length, PASS_A_VEHICLE_FAMILIES.length * 4);
});

test('each zone and intensity has at least three building variant families', () => {
  for (const zone of ['residential','commercial','industrial'] as const) {
    for (const intensity of ['low','medium','high'] as const) {
      const keys = new Set(PASS_A_ASSET_MANIFEST.entries.filter((e) => e.category === 'building' && e.zone === zone && e.intensity === intensity).map((e) => e.variantKey));
      assert.ok(keys.size >= 3, `${zone}/${intensity} has ${keys.size} variants`);
    }
  }
});

test('all 16 road masks exist exactly once for each current class', () => {
  for (const roadType of ['local','collector','arterial']) {
    const entries = PASS_A_ASSET_MANIFEST.entries.filter((e) => e.category === 'road' && e.subcategory === roadType);
    assert.equal(entries.length, 16);
    assert.deepEqual(entries.map((e) => Number(e.tags?.find((tag) => tag.startsWith('mask:'))?.split(':')[1])).sort((a,b) => a-b), Array.from({length:16},(_,i)=>i));
  }
});

test('required civic, utility, and vehicle families resolve in the manifest', () => {
  for (const type of ['fire_station','police_station','clinic','elementary_school','landfill','recycling_center','hospital','bus_depot','rail_yard']) assert.ok(PASS_A_ASSET_MANIFEST.entries.some((e) => e.category === 'civic' && e.subcategory === type));
  for (const type of ['power','water','landfill']) assert.ok(PASS_A_ASSET_MANIFEST.entries.some((e) => e.category === 'utility' && e.subcategory === type));
  for (const variantKey of PASS_A_VEHICLE_FAMILIES) {
    const orientations = PASS_A_ASSET_MANIFEST.entries.filter((e) => e.variantKey === variantKey).map((e) => e.orientation).sort();
    assert.deepEqual(orientations, [0,1,2,3]);
  }
});

test('atlas frame planning maps every Pass A entry to an in-bounds sub-rectangle with its anchor', () => {
  const plan = planManifestFrames(PASS_A_ASSET_MANIFEST);
  assert.deepEqual(plan.errors, []);
  assert.equal(plan.frames.size, PASS_A_ASSET_MANIFEST.entries.length);
  const road = plan.frames.get('road_collector_mask_05');
  assert.deepEqual(road, { atlasId: 'roads', frame: { x: 5 * 128, y: 64, width: 128, height: 64 }, anchor: { x: 0.5, y: 0.5 } });
  const vehicle = plan.frames.get('vehicle_suv_01_o3');
  assert.deepEqual(vehicle?.frame, { x: (1 * 4 + 3) * 80, y: 0, width: 80, height: 64 });
  assert.deepEqual(vehicle?.anchor, { x: 40 / 80, y: 43 / 64 });
  const building = PASS_A_ASSET_MANIFEST.entries.find((entry) => entry.category === 'building')!;
  assert.deepEqual(normalizedSpriteAnchor(building), { x: 64 / 128, y: 160 / 192 });
});

test('atlas frame planning reports out-of-bounds, degenerate and orphaned frames', () => {
  const base = validManifest();
  const entry = base.entries[0]!;
  assert.match(String(atlasFrameForEntry({ ...entry, sourceRect: { x: 64, y: 0, width: 128, height: 64 } }, base.atlases[0]!)), /exceeds atlas a/);
  assert.match(String(atlasFrameForEntry({ ...entry, sourceRect: { x: 0, y: 0, width: 0, height: 64 } }, base.atlases[0]!)), /invalid source rect/);
  const plan = planManifestFrames({ ...base, entries: [entry, { ...entry, assetId: 'orphan', atlasId: 'missing' }] });
  assert.deepEqual(plan.errors, ['orphan: unknown atlas missing']);
  assert.equal(plan.frames.size, 1);
});

test('3R transport props live in free utilities-atlas slots and mark junctions and crashes', () => {
  const utilities = PASS_A_ASSET_MANIFEST.atlases.find((atlas) => atlas.atlasId === 'utilities')!;
  const transport = PASS_A_ASSET_MANIFEST.entries.filter((e) => e.category === 'transport');
  assert.deepEqual(transport.map((e) => e.subcategory), [...TRANSPORT_MARKER_TYPES]);
  const utilityRects = PASS_A_ASSET_MANIFEST.entries.filter((e) => e.atlasId === 'utilities').map((e) => e.sourceRect.x);
  assert.equal(new Set(utilityRects).size, utilityRects.length, 'utilities atlas slots must not overlap');
  for (const entry of transport) assert.ok(entry.sourceRect.x + entry.sourceRect.width <= utilities.width);

  const core = new SimulationCore({ width: 12, height: 12, seed: 3, startingFunds: 1_000_000 });
  core.buildRoad(Array.from({ length: 12 }, (_, x) => ({ x, y: 6 })), 'collector');
  core.buildRoad(Array.from({ length: 12 }, (_, y) => ({ x: 6, y })), 'collector');
  const assets = new AssetRegistry(PASS_A_ASSET_MANIFEST);
  const before = staticSceneSignature(core, 0);
  const stop = objectCommands(core, assets, 0).find((command) => command.key === 'junction:6,6');
  assert.equal(stop?.assetId, 'transport_stop_01_o0');
  assert.deepEqual(core.setIntersectionControl(6, 6, 'signal'), { ok: true });
  assert.equal(objectCommands(core, assets, 0).find((command) => command.key === 'junction:6,6')?.assetId, 'transport_signal_01_o0');
  assert.notEqual(staticSceneSignature(core, 0), before, 'control changes must rebuild the retained object layer');
  assert.equal(core.setIntersectionControl(2, 6, 'signal').ok, false, 'mid-block cells are not intersections');
});
