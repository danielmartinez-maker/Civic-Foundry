import test from 'node:test';
import * as noiseAnalytics from '../src/simulation/traffic/TrafficAnalytics.ts';
import { serializeCore as serializeCurrentCore } from '../src/save/save.ts';
import assert from 'node:assert/strict';
import { performance } from 'node:perf_hooks';
import { TerrainGrid, type TerrainCell } from '../src/world/terrain/TerrainGrid.ts';
import { SimulationCore } from '../src/simulation/core/SimulationCore.ts';
import type { RoadType } from '../src/data/roads.ts';
import { serializeCoreV4 as serializeCore } from '../src/save/save.ts';
import { seedOccupiedParcelSites } from './support/parcelTrafficFixture.ts';

function flatTerrain(width = 40, height = 24): TerrainGrid {
  const cells: TerrainCell[] = Array.from({ length: width * height }, () => ({ elevation: 0.5, water: false, buildable: true, biome: 'grass' as const }));
  return new TerrainGrid(width, height, cells);
}

function buildComparisonCity(roadType: RoadType, seed = 123): SimulationCore {
  const core = new SimulationCore({ terrain: flatTerrain(), startingFunds: 1_000_000, seed });
  assert.equal(core.buildRoad(Array.from({ length: 40 }, (_, x) => ({ x, y: 12 })), roadType).ok, true);
  for (const x of [3, 5, 7, 9, 11]) core.paintZone([{ x, y: 11 }], 'residential');
  for (const x of [24, 26, 28]) core.paintZone([{ x, y: 11 }], 'commercial');
  for (const x of [29, 31, 33]) core.paintZone([{ x, y: 11 }], 'industrial');
  for (const [x, y] of [[5, 13], [8, 13], [11, 13]] as const) assert.equal(core.placeUtility('power', x, y).ok, true);
  for (const [x, y] of [[14, 13], [17, 13], [20, 13]] as const) assert.equal(core.placeUtility('water', x, y).ok, true);
  for (const [x, y] of [[23, 13], [26, 13], [29, 13]] as const) assert.equal(core.placeUtility('landfill', x, y).ok, true);
  core.taxes.setRate('residential', 0.12);
  core.taxes.setRate('commercial', 0.12);
  core.taxes.setRate('industrial', 0.12);
  assert.equal(core.cadastre.listParcels().length, 11, 'comparison fixture must represent eleven independent canonical development sites');
  seedOccupiedParcelSites(core, [
    { x: 3, y: 11, zone: 'residential' },
    { x: 5, y: 11, zone: 'residential' },
    { x: 7, y: 11, zone: 'residential' },
    { x: 9, y: 11, zone: 'residential' },
    { x: 11, y: 11, zone: 'residential' },
    { x: 24, y: 11, zone: 'commercial' },
    { x: 26, y: 11, zone: 'commercial' },
    { x: 28, y: 11, zone: 'commercial' },
    { x: 29, y: 11, zone: 'industrial' },
    { x: 31, y: 11, zone: 'industrial' },
    { x: 33, y: 11, zone: 'industrial' },
  ], 40);
  assert.equal(core.buildings.occupied().length, 11, 'transport comparison must start from identical occupied parcel-backed buildings');
  return core;
}

function sampleTraffic(core: SimulationCore, warmupTicks = 5_000, sampleTicks = 5_000) {
  core.step(warmupTicks);
  let congestion = 0;
  let speed = 0;
  let jobAccessibility = 0;
  let samples = 0;
  for (let elapsed = 0; elapsed < sampleTicks; elapsed += 10) {
    core.step(10);
    congestion += core.trafficSnapshot.congestionIndex;
    speed += core.trafficSnapshot.averageNetworkSpeed;
    jobAccessibility += core.trafficSnapshot.jobAccessibility;
    samples++;
  }
  return {
    averageCongestion: congestion / samples,
    averageSpeed: speed / samples,
    averageJobAccessibility: jobAccessibility / samples,
    averageCommuteTicks: core.trafficSnapshot.averageCommuteTicks,
    residentialDemand: core.demandSnapshot.residential,
    completedTrips: core.traffic.completedTrips,
  };
}

function stableHash(value: unknown): string {
  const text = JSON.stringify(value);
  let hash = 0x811c9dc5;
  for (let i = 0; i < text.length; i++) {
    hash ^= text.charCodeAt(i);
    hash = Math.imul(hash, 0x01000193) >>> 0;
  }
  return hash.toString(16).padStart(8, '0');
}

test('road hierarchy produces measurable transportation consequences in otherwise-equivalent cities', () => {
  const local = sampleTraffic(buildComparisonCity('local'));
  const arterial = sampleTraffic(buildComparisonCity('arterial'));

  assert.ok(local.completedTrips > 100, 'local-road city should produce completed real trips');
  assert.ok(arterial.completedTrips > 100, 'arterial city should produce completed real trips');
  assert.ok(local.averageCongestion > arterial.averageCongestion * 10, `${local.averageCongestion} should materially exceed ${arterial.averageCongestion}`);
  assert.ok(local.averageSpeed < arterial.averageSpeed);
  assert.ok(local.averageCommuteTicks > arterial.averageCommuteTicks);
  assert.ok(local.averageJobAccessibility < arterial.averageJobAccessibility);
  assert.ok(local.residentialDemand < arterial.residentialDemand);

  console.log('PHASE3_COMPARISON', JSON.stringify({ local, arterial }));
});

test('same seed and commands produce identical final V3 authoritative state hash', () => {
  const first = buildComparisonCity('collector', 777);
  const second = buildComparisonCity('collector', 777);
  first.step(8_000);
  second.step(8_000);
  const firstHash = stableHash(serializeCore(first));
  const secondHash = stableHash(serializeCore(second));
  assert.equal(firstHash, secondHash);
  console.log('PHASE3_DETERMINISTIC_HASH', firstHash);
});

test('pathfinding cache handles 10,000 repeated real graph route requests', () => {
  const core = buildComparisonCity('collector', 333);
  core.step(100);
  core.transportationGraph.rebuildIfNeeded(core.roads);
  const start = core.transportationGraph.findNodeAt(3, 12);
  const end = core.transportationGraph.findNodeAt(33, 12);
  assert.ok(start && end);

  const beforeRequests = core.pathfinding.diagnostics.requests;
  const beforeHits = core.pathfinding.diagnostics.cacheHits;
  const started = performance.now();
  for (let i = 0; i < 10_000; i++) {
    const route = core.pathfinding.findRoute(core.transportationGraph, start.id, end.id, {
      edgeCost: (edge) => edge.freeFlowTicks,
      costKey: 'headless-benchmark',
    });
    assert.ok(route);
  }
  const elapsedMs = performance.now() - started;
  const requests = core.pathfinding.diagnostics.requests - beforeRequests;
  const hits = core.pathfinding.diagnostics.cacheHits - beforeHits;
  assert.equal(requests, 10_000);
  assert.ok(hits >= 9_999);
  assert.ok(Number.isFinite(elapsedMs) && elapsedMs >= 0);
  console.log('PHASE3_PATHFINDING_BENCHMARK', JSON.stringify({ elapsedMs: Number(elapsedMs.toFixed(2)), requests, hits, hitRatio: hits / requests }));
});

test('5,000 active simulation ticks remain finite and report traffic timing', () => {
  const core = buildComparisonCity('collector', 444);
  const started = performance.now();
  core.step(5_000);
  const elapsedMs = performance.now() - started;
  const save = serializeCore(core);
  assert.ok(Number.isFinite(core.population.population));
  assert.ok(Number.isFinite(core.trafficSnapshot.congestionIndex));
  assert.ok(Number.isFinite(core.treasury.balance));
  assert.ok(core.treasury.balance >= 0);
  assert.equal(save.saveVersion, 4);
  console.log('PHASE3_TICK_BENCHMARK', JSON.stringify({ elapsedMs: Number(elapsedMs.toFixed(2)), msPer1000Ticks: Number((elapsedMs / 5).toFixed(2)), activeVehicles: core.traffic.activeVehicles.length }));
});

test("ANA-05 distinguishes occupied parcels across components and never mutates a save", async () => {
  const { collectRoadAccessAudit } =
    await import("../src/simulation/traffic/TrafficAnalytics.ts");
  const { serializeCore: currentSave } = await import("../src/save/save.ts");
  const core = new SimulationCore({
    terrain: flatTerrain(),
    startingFunds: 1_000_000,
  });
  assert.ok(
    core.buildRoad(
      Array.from({ length: 8 }, (_, x) => ({ x, y: 5 })),
      "local",
    ).ok,
  );
  assert.ok(
    core.buildRoad(
      Array.from({ length: 4 }, (_, i) => ({ x: 15 + i, y: 5 })),
      "local",
    ).ok,
  );
  for (const x of [4, 16]) core.paintZone([{ x, y: 4 }], "residential");
  seedOccupiedParcelSites(
    core,
    [
      { x: 4, y: 4, zone: "residential" },
      { x: 16, y: 4, zone: "residential" },
    ],
    4,
  );
  const before = currentSave(core);
  const audit = collectRoadAccessAudit(core);
  assert.deepEqual(audit.counts, {
    connected: 1,
    disconnected: 1,
    missing: 0,
    noBaseline: 0,
  });
  assert.equal(audit.alerts.length, 1);
  assert.equal(audit.alerts[0]?.reason, "disconnected");
  assert.deepEqual(currentSave(core), before);
  assert.equal(core.bulldozeAt(0, 5).ok, true);
  const absent = collectRoadAccessAudit(core);
  assert.deepEqual(absent.counts, {
    connected: 0,
    disconnected: 0,
    missing: 0,
    noBaseline: 2,
  });
  assert.equal(absent.alerts.length, 0);
});


test('ENV-02 relative road noise is local, deterministic and does not alter saves', () => {
  const core = buildComparisonCity('collector');
  const graph = core.transportationGraph;
  graph.rebuildIfNeeded(core.roads);
  const node = graph.findNodeAt(5, 12);
  assert.ok(node);
  const loud = graph.outgoingEdges(node.id)[0];
  assert.ok(loud);
  const metrics = graph.edges.map(edge => ({
    edgeId: edge.id, weightedVehicles: edge.id === loud.id ? 20 : 0,
    utilization: 0, congestion: 0, averageSpeedCellsPerSecond: 2, travelTimeTicks: 1,
  }));
  const read = noiseAnalytics.roadNoiseExposureAt;
  assert.equal(typeof read, 'function', 'road noise exposure helper is implemented');
  const before = serializeCurrentCore(core);
  const near = read(graph, metrics, 5, 11);
  const far = read(graph, metrics, 5, 10);
  assert.equal(near.status, 'ready');
  assert.equal(far.status, 'ready');
  assert.ok(near.index > far.index && near.index <= 100);
  assert.equal(near.dominantEdgeId, loud.id);
  assert.deepEqual(read(graph, [...metrics].reverse(), 5, 11), near);
  assert.equal(read(graph, [], 5, 11).status, 'pending');
  assert.equal(read(graph, metrics, 5, 1).status, 'no-nearby-roads');
  assert.equal(read(graph, metrics, 5, 11, graph.sourceRoadRevision + 1).status, 'pending');
  const quiet = read(graph, metrics.map(metric => ({ ...metric, edgeId: metric.edgeId === loud.id ? 'removed-edge' : metric.edgeId })), 5, 11);
  assert.equal(quiet.index, 0);
  assert.equal(quiet.dominantEdgeId, null);
  assert.deepEqual(serializeCurrentCore(core), before);
});
