import { coastInfluence, waterTerrainTint } from "../src/rendering/gpu/GpuWorldRenderer.ts";
import test from 'node:test';
import assert from 'node:assert/strict';
import { PASS_A_ASSET_MANIFEST } from '../src/rendering/assets/PassAAssetManifest.ts';
import { resolveVariantEntry, selectBuildingVariantEntry, selectWeightedVariantKey, stableHash32 } from '../src/rendering/assets/VariantSelector.ts';
import type { AssetManifestEntry } from '../src/rendering/assets/AssetTypes.ts';
import { freightVehicleVariantKey, privateVehicleVariantKey, serviceVehicleVariantKey, transitVehicleVariantKey } from '../src/rendering/assets/VehicleVisuals.ts';
import type { Building } from '../src/simulation/buildings/BuildingSystem.ts';

const variants = [{ variantKey: 'house-a', weight: 1 }, { variantKey: 'house-b', weight: 1 }, { variantKey: 'house-c', weight: 1 }] as const;

test('stable hash and weighted choice are deterministic and distributed', () => {
  assert.equal(stableHash32('building:lot-8'), stableHash32('building:lot-8'));
  const chosen = selectWeightedVariantKey('building:lot-8', variants);
  assert.equal(chosen, selectWeightedVariantKey('building:lot-8', variants));
  const selected = new Set(Array.from({ length: 100 }, (_, i) => selectWeightedVariantKey(`building:${i}`, variants)));
  assert.deepEqual([...selected].sort(), ['house-a', 'house-b', 'house-c']);
});

test('orientation resolution preserves a selected family and symmetric fallback', () => {
  const entries: AssetManifestEntry[] = [0,1,2,3].map((orientation) => ({ assetId: `house-a-o${orientation}`, variantKey: 'house-a', atlasId: 'buildings', sourceRect: { x: 0, y: 0, width: 128, height: 128 }, footprint: { width: 1, height: 1 }, anchor: { x: 64, y: 96 }, category: 'building', orientation: orientation as 0|1|2|3 }));
  for (const orientation of [0,1,2,3] as const) assert.equal(resolveVariantEntry(entries, 'house-a', orientation)?.variantKey, 'house-a');
  const symmetric: AssetManifestEntry = { ...entries[0]!, assetId: 'tree-a-o0', variantKey: 'tree-a', tags: ['symmetric'] };
  assert.equal(resolveVariantEntry([symmetric], 'tree-a', 3)?.assetId, 'tree-a-o0');
});

test('building visual identity is stable across camera rotation', () => {
  const entries = PASS_A_ASSET_MANIFEST.entries.filter((e) => e.category === 'building');
  const building: Building = { id: 'building:lot:8', lotId: 'lot:8', x: 8, y: 4, zone: 'residential', definitionId: 'residential_rowhouse', status: 'occupied', constructionStartedTick: 0, completionTick: 70 };
  const keys = ([0,1,2,3] as const).map((orientation) => selectBuildingVariantEntry(building, orientation, entries)?.variantKey);
  assert.ok(keys[0]);
  assert.deepEqual(keys, [keys[0], keys[0], keys[0], keys[0]]);
});

test('dense residential selection uses all 30 looks and remains repeatable', () => {
  const entries = PASS_A_ASSET_MANIFEST.entries.filter((e) => e.category === 'building');
  const run = () => Array.from({ length: 1400 }, (_, i) => {
    const building: Building = { id: `building:lot:${i}`, lotId: `lot:${i}`, x: i % 12, y: Math.floor(i / 12), zone: 'residential', definitionId: 'residential_cottage', status: 'occupied', constructionStartedTick: 0, completionTick: 50 };
    return selectBuildingVariantEntry(building, 0, entries)?.variantKey;
  });
  const first = run(); const second = run();
  assert.deepEqual(first, second);
  assert.equal(new Set(first).size, 30);
});

test('vehicle identifiers select every livery while preserving vehicle classes', () => {
  const ids = Array.from({ length: 400 }, (_, index) => `vehicle:${index}`);
  const privateLooks = new Set(ids.map(privateVehicleVariantKey));
  assert.equal(privateLooks.size, 20);
  for (const select of [
    (id: string) => serviceVehicleVariantKey('fire_engine', id),
    (id: string) => transitVehicleVariantKey('tram', id),
    (id: string) => freightVehicleVariantKey(id, 1),
    (id: string) => freightVehicleVariantKey(id, 2),
    (id: string) => freightVehicleVariantKey(id, 4),
  ]) {
    const looks = new Set(ids.map(select));
    assert.equal(looks.size, 10);
    for (const look of looks) {
      assert.equal(PASS_A_ASSET_MANIFEST.entries.filter((entry) => entry.variantKey === look).length, 4);
    }
  }
});

test("GFX-05 flat water has bounded shore bands without map-edge artifacts", () => {
  const isLand = (x: number, y: number) => y >= 0 && y < 5 && x === 0;
  assert.equal(coastInfluence(1, 2, isLand), 2);
  assert.equal(coastInfluence(2, 2, isLand), 1);
  assert.equal(coastInfluence(3, 2, isLand), 0);
  assert.equal(coastInfluence(4, 0, () => false), 0);
  assert.equal(coastInfluence(17, 2, (x, y) => x === 15 && y === 2), 1);
  const open = waterTerrainTint(0.25, 0);
  const middle = waterTerrainTint(0.25, 1);
  const near = waterTerrainTint(0.25, 2);
  assert.ok((open >> 16) < (middle >> 16));
  assert.ok((middle >> 16) < (near >> 16));
  assert.notEqual(waterTerrainTint(0.15, 0), waterTerrainTint(0.29, 0));
});
