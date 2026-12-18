import test from 'node:test';
import assert from 'node:assert/strict';
import { TerrainGrid, type TerrainCell } from '../src/world/terrain/TerrainGrid.ts';
import { RoadSystem } from '../src/world/roads/RoadSystem.ts';
import { ZoningSystem } from '../src/simulation/zoning/ZoningSystem.ts';
import { ParcelGenerationSystem } from '../src/world/cadastre/ParcelGenerationSystem.ts';
import { CadastralGraph } from '../src/world/cadastre/CadastralGraph.ts';
import { LotSystem } from '../src/world/lots/LotSystem.ts';
import { SimulationCore } from '../src/simulation/core/SimulationCore.ts';
import { hydrateCore, serializeCore } from '../src/save/save.ts';
import { captureAuthoritativeTransactionCheckpoint, restoreAuthoritativeTransactionCheckpoint } from '../src/simulation/core/AuthoritativeTransactionCheckpoint.ts';

function flatTerrain(width = 8, height = 6): TerrainGrid {
  const cells: TerrainCell[] = Array.from({ length: width * height }, () => ({
    elevation: 0.5,
    water: false,
    buildable: true,
    biome: 'grass' as const,
  }));
  return new TerrainGrid(width, height, cells);
}

test('parcel generator converts road-fronting zoned land into cadastral parcels', () => {
  const terrain = flatTerrain();
  const roads = new RoadSystem(terrain);
  roads.restore([
    { x: 0, y: 2, type: 'local' },
    { x: 1, y: 2, type: 'local' },
    { x: 2, y: 2, type: 'local' },
    { x: 3, y: 2, type: 'local' },
  ], 1);
  const zoning = new ZoningSystem(terrain, roads);
  zoning.paint([{ x: 1, y: 1 }, { x: 2, y: 1 }], 'residential');

  const snapshot = new ParcelGenerationSystem().rebuild(terrain, roads, zoning);
  assert.equal(snapshot.blocks.length, 1);
  assert.equal(snapshot.parcels.length, 1, 'adjacent compatible frontage cells should form one parcel');
  assert.equal(snapshot.parcels[0]!.areaM2, 800);
  assert.ok(snapshot.parcels[0]!.frontageEdgeIds.length > 0);
  assert.doesNotThrow(() => new CadastralGraph(snapshot));
});

test('parcel generation shares topology across adjacent parcel boundaries', () => {
  const terrain = flatTerrain();
  const roads = new RoadSystem(terrain);
  roads.restore([
    { x: 1, y: 2, type: 'local' },
    { x: 2, y: 2, type: 'local' },
  ], 1);
  const zoning = new ZoningSystem(terrain, roads);
  zoning.paint([{ x: 1, y: 1 }], 'residential');
  zoning.paint([{ x: 2, y: 1 }], 'commercial');

  const graph = new CadastralGraph(new ParcelGenerationSystem().rebuild(terrain, roads, zoning));
  assert.equal(graph.listParcels().length, 2);
  const [left, right] = graph.listParcels();
  assert.deepEqual(graph.adjacentParcelIds(left!.id), [right!.id]);
  assert.deepEqual(graph.adjacentParcelIds(right!.id), [left!.id]);
});

test('LotSystem compatibility lots preserve legacy identity while deriving from parcel state', () => {
  const terrain = flatTerrain();
  const roads = new RoadSystem(terrain);
  roads.restore([{ x: 1, y: 2, type: 'local' }], 1);
  const zoning = new ZoningSystem(terrain, roads);
  zoning.paint([{ x: 1, y: 1 }], 'residential');

  const graph = new CadastralGraph(new ParcelGenerationSystem().rebuild(terrain, roads, zoning));
  const parcel = graph.listParcels()[0]!;
  assert.equal(parcel.id, 'parcel:1,1', 'cadastre keeps canonical parcel identity');

  const lots = new LotSystem();
  lots.rebuildFromCadastre(graph, () => 'residential');

  assert.deepEqual(lots.list(), [
    { id: 'lot:1,1', x: 1, y: 1, zone: 'residential', frontageRoadKey: '1,2' },
  ]);
});

test('unfrontaged parcels remain cadastral but do not leak into legacy lots', () => {
  const terrain = flatTerrain();
  const roads = new RoadSystem(terrain);
  const zoning = new ZoningSystem(terrain, roads);
  zoning.paint([{ x: 5, y: 1 }], 'industrial');

  const graph = new CadastralGraph(new ParcelGenerationSystem().rebuild(terrain, roads, zoning));
  assert.equal(graph.listParcels().length, 1);
  assert.equal(graph.listParcels()[0]!.frontageEdgeIds.length, 0);

  const lots = new LotSystem();
  lots.rebuildFromCadastre(graph, () => 'industrial');
  assert.deepEqual(lots.list(), []);
});
test('URB-01 reuses exactly unchanged geometry, and refreshes every frontage or land-use change', () => {
  const terrain = flatTerrain();
  const roads = new RoadSystem(terrain);
  const frontage = { x: 1, y: 2, type: 'local' } as const;
  const other = { x: 6, y: 4, type: 'arterial' } as const;
  roads.restore([frontage], 1);
  const zoning = new ZoningSystem(terrain, roads);
  zoning.paint([{ x: 2, y: 1 }, { x: 1, y: 1 }], 'residential');
  const generator = new ParcelGenerationSystem();
  const parity = (grid = terrain) => {
    const live = generator.rebuild(grid, roads, zoning);
    assert.deepEqual(live, new ParcelGenerationSystem().rebuild(grid, roads, zoning));
    return live;
  };
  const original = parity();
  roads.restore([{ ...frontage, type: 'collector' }, other], 2);
  assert.equal(parity(), original, 'far edits and same-tile road upgrades preserve geometry');
  zoning.restore([...zoning.list()].reverse());
  assert.equal(parity(), original, 'restore order must not cause misses');
  roads.restore([frontage, other, { x: 2, y: 2, type: 'local' }], 3);
  const extended = parity();
  assert.notEqual(extended, original);
  assert.ok(extended.edges.some((edge) => edge.roadRef === '2,2'));
  zoning.paint([{ x: 2, y: 1 }], 'commercial');
  const rezoned = parity();
  assert.notEqual(rezoned, extended);
  assert.ok(rezoned.parcels.some((parcel) => parcel.zoningDistrictId === 'commercial'));
  const flooded = TerrainGrid.fromCells(terrain.width, terrain.height, terrain.snapshot().map((cell, index) =>
    index === terrain.width + 2 ? { ...cell, water: true, buildable: false, biome: 'water' } : cell,
  ));
  assert.notEqual(parity(flooded), rezoned);
  assert.deepEqual(parity(), rezoned, 'terrain rollback returns the exact geometry without stale fields');
  roads.restore([frontage, { x: 2, y: 1, type: 'local' }], 4);
  assert.equal(parity().parcels.length, 1, 'a road built on a zoned cell removes it from the footprint');
  zoning.clear(1, 1);
  zoning.clear(2, 1);
  const empty = parity();
  assert.equal(empty.parcels.length, 0);
  assert.equal(parity(), empty);
});

test('URB-01 live edits and rollback match a city that always regenerates', (t) => {
  const cached = new SimulationCore({ terrain: flatTerrain(18, 12), seed: 85319, startingFunds: 500_000 });
  assert.ok(cached.buildRoad(Array.from({ length: 18 }, (_, x) => ({ x, y: 4 })), 'arterial').ok);
  assert.equal(cached.paintZone([{ x: 4, y: 3 }, { x: 5, y: 3 }], 'residential').painted, 2);
  assert.equal(cached.paintZone([{ x: 8, y: 5 }], 'commercial').painted, 1);
  cached.step(600);
  const restored = hydrateCore(serializeCore(cached));
  t.mock.method(restored.parcelGeneration, 'rebuild', (terrain: TerrainGrid, roads: RoadSystem, zones: ZoningSystem) =>
    new ParcelGenerationSystem().rebuild(terrain, roads, zones),
  );

  const initialGeometry = cached.parcelGeneration.rebuild(cached.terrain, cached.roads, cached.zoning);
  const initial = serializeCore(cached);
  const pair = [cached, restored] as const;
  const checkpoints = pair.map(captureAuthoritativeTransactionCheckpoint);
  assert.deepEqual(serializeCore(restored), initial);
  for (const city of pair) assert.ok(city.buildRoad([{ x: 10, y: 10 }, { x: 11, y: 10 }], 'local').ok);
  assert.equal(cached.parcelGeneration.rebuild(cached.terrain, cached.roads, cached.zoning), initialGeometry);
  // The snapshot includes the same titles, development/loan ownership, people and road costs.
  assert.deepEqual(serializeCore(cached), serializeCore(restored));
  for (const city of pair) assert.ok(city.buildRoad([{ x: 4, y: 2 }, { x: 5, y: 2 }], 'local').ok);
  assert.notEqual(cached.parcelGeneration.rebuild(cached.terrain, cached.roads, cached.zoning), initialGeometry);
  assert.deepEqual(serializeCore(cached), serializeCore(restored));

  pair.forEach((city, index) => restoreAuthoritativeTransactionCheckpoint(city, checkpoints[index]!));
  for (const city of pair) city.rebuildCadastreFromLegacyState();
  assert.deepEqual(serializeCore(cached), initial);
  assert.deepEqual(serializeCore(restored), initial);
  assert.deepEqual(serializeCore(hydrateCore(initial)), initial);
});
