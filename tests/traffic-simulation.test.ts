import test from 'node:test';
import assert from 'node:assert/strict';
import { TerrainGrid, type TerrainCell } from '../src/world/terrain/TerrainGrid.ts';
import { TreasurySystem } from '../src/simulation/treasury/TreasurySystem.ts';
import { RoadSystem } from '../src/world/roads/RoadSystem.ts';
import { TransportationGraph } from '../src/simulation/traffic/TransportationGraph.ts';
import { PathfindingSystem } from '../src/simulation/traffic/PathfindingSystem.ts';
import { IntersectionSystem } from '../src/simulation/traffic/IntersectionSystem.ts';
import { TrafficSystem } from '../src/simulation/traffic/TrafficSystem.ts';
import { TrafficAnalytics } from '../src/simulation/traffic/TrafficAnalytics.ts';
import type { TripRequest } from '../src/simulation/traffic/TripGenerationSystem.ts';
import type { RoadType } from '../src/data/roads.ts';
import { DemandSystem } from '../src/simulation/demand/DemandSystem.ts';
import { seedOccupiedParcelSites } from './support/parcelTrafficFixture.ts';

function flatTerrain(width = 20, height = 14): TerrainGrid {
  const cells: TerrainCell[] = Array.from({ length: width * height }, () => ({ elevation: 0.5, water: false, buildable: true, biome: 'grass' as const }));
  return new TerrainGrid(width, height, cells);
}

function linearGraph(type: RoadType): { graph: TransportationGraph; roads: RoadSystem } {
  const terrain = flatTerrain();
  const treasury = new TreasurySystem(100_000);
  const roads = new RoadSystem(terrain);
  roads.placePath(Array.from({ length: 8 }, (_, i) => ({ x: i + 2, y: 6 })), type, treasury);
  const graph = new TransportationGraph();
  graph.rebuildIfNeeded(roads);
  return { graph, roads };
}

function trip(id: string, weight = 1, purpose: TripRequest['purpose'] = 'commute'): TripRequest {
  return { id, originBuildingId: 'home', destinationBuildingId: 'job', departureTick: 0, travelerWeight: weight, purpose };
}

test('traffic vehicle progresses along a real route and records a completed outcome', () => {
  const { graph } = linearGraph('collector');
  const pathfinding = new PathfindingSystem();
  const intersections = new IntersectionSystem();
  const traffic = new TrafficSystem();
  const route = pathfinding.findRoute(graph, graph.findNodeAt(2, 6)!.id, graph.findNodeAt(9, 6)!.id)!;
  const vehicleId = traffic.submitTrip(trip('t1'), route, 0);
  assert.ok(vehicleId);
  for (let tick = 1; tick <= 200 && traffic.activeVehicles.length > 0; tick++) traffic.step(graph, intersections, tick);
  assert.equal(traffic.activeVehicles.length, 0);
  const outcome = traffic.recentOutcomes.at(-1);
  assert.ok(outcome);
  assert.equal(outcome.tripId, 't1');
  assert.equal(outcome.success, true);
  assert.ok(outcome.actualTravelTicks >= outcome.freeFlowTicks);
});

test('same weighted traffic produces more congestion on local roads than arterials', () => {
  function loaded(type: RoadType): number {
    const { graph } = linearGraph(type);
    const pathfinding = new PathfindingSystem();
    const intersections = new IntersectionSystem();
    const traffic = new TrafficSystem();
    const route = pathfinding.findRoute(graph, graph.findNodeAt(2, 6)!.id, graph.findNodeAt(9, 6)!.id)!;
    for (let i = 0; i < 10; i++) traffic.submitTrip(trip(`t${i}`, 6), route, 0);
    traffic.step(graph, intersections, 1);
    return Math.max(...traffic.edgeMetrics.map((metric) => metric.congestion));
  }
  assert.ok(loaded('local') > loaded('arterial'));
});

test('road demolition invalidates a queued vehicle and removes its intersection queue entry', () => {
  const terrain = flatTerrain();
  const treasury = new TreasurySystem(100_000);
  const roads = new RoadSystem(terrain);
  roads.placePath([{ x: 2, y: 6 }, { x: 3, y: 6 }, { x: 4, y: 6 }, { x: 5, y: 6 }, { x: 6, y: 6 }], 'local', treasury);
  roads.placePath([{ x: 4, y: 5 }, { x: 4, y: 6 }, { x: 4, y: 7 }], 'local', treasury);
  const graph = new TransportationGraph();
  graph.rebuildIfNeeded(roads);
  const pathfinding = new PathfindingSystem();
  const intersections = new IntersectionSystem();
  const traffic = new TrafficSystem();
  const route = pathfinding.findRoute(graph, graph.findNodeAt(2, 6)!.id, graph.findNodeAt(6, 6)!.id)!;
  const vehicleId = traffic.submitTrip(trip('queued', 1), route, 0)!;
  for (let tick = 1; tick <= 100; tick++) {
    traffic.step(graph, intersections, tick);
    if (traffic.getVehicle(vehicleId)?.status === 'queued') break;
  }
  assert.equal(traffic.getVehicle(vehicleId)?.status, 'queued');
  assert.equal(intersections.queueLength(), 1);
  roads.remove(3, 6);
  graph.rebuildIfNeeded(roads);
  traffic.step(graph, intersections, 101);
  assert.equal(traffic.getVehicle(vehicleId), undefined);
  assert.equal(intersections.queueLength(), 0);
  assert.equal(traffic.recentOutcomes.at(-1)?.success, false);
});

test('synchronous traffic route repair fails a queued vehicle naming a demolished edge exactly as the next traffic step would', () => {
  const make = () => {
    const terrain = flatTerrain();
    const treasury = new TreasurySystem(100_000);
    const roads = new RoadSystem(terrain);
    roads.placePath([{ x: 2, y: 6 }, { x: 3, y: 6 }, { x: 4, y: 6 }, { x: 5, y: 6 }, { x: 6, y: 6 }], 'local', treasury);
    roads.placePath([{ x: 4, y: 5 }, { x: 4, y: 6 }, { x: 4, y: 7 }], 'local', treasury);
    const graph = new TransportationGraph();
    graph.rebuildIfNeeded(roads);
    const pathfinding = new PathfindingSystem();
    const intersections = new IntersectionSystem();
    const traffic = new TrafficSystem();
    const route = pathfinding.findRoute(graph, graph.findNodeAt(2, 6)!.id, graph.findNodeAt(6, 6)!.id)!;
    const vehicleId = traffic.submitTrip(trip('queued', 1), route, 0)!;
    for (let tick = 1; tick <= 100; tick++) {
      traffic.step(graph, intersections, tick);
      if (traffic.getVehicle(vehicleId)?.status === 'queued') break;
    }
    assert.equal(traffic.getVehicle(vehicleId)?.status, 'queued');
    assert.equal(intersections.queueLength(), 1);
    return { roads, graph, intersections, traffic, vehicleId };
  };
  const stepped = make();
  const repaired = make();
  for (const fixture of [stepped, repaired]) {
    assert.ok(fixture.roads.remove(3, 6));
    fixture.graph.rebuildIfNeeded(fixture.roads);
  }
  stepped.traffic.step(stepped.graph, stepped.intersections, 101);
  repaired.traffic.repairRoutesAfterRoadChange(repaired.graph, repaired.intersections, 101);

  assert.equal(repaired.traffic.getVehicle(repaired.vehicleId), undefined, 'repair fails the queued vehicle synchronously');
  assert.equal(repaired.intersections.queueLength(), 0, 'repair removes the intersection queue entry');
  assert.deepEqual(repaired.traffic.recentOutcomes, stepped.traffic.recentOutcomes, 'repair records the outcome the next traffic step would have recorded');
  assert.equal(repaired.traffic.failedTrips, stepped.traffic.failedTrips);
  assert.equal(repaired.traffic.recentOutcomes.at(-1)?.success, false);
});

test('synchronous traffic route repair prunes only traversed edges demolished behind a moving vehicle', () => {
  const { graph, roads } = linearGraph('collector');
  const pathfinding = new PathfindingSystem();
  const intersections = new IntersectionSystem();
  const traffic = new TrafficSystem();
  const route = pathfinding.findRoute(graph, graph.findNodeAt(2, 6)!.id, graph.findNodeAt(9, 6)!.id)!;
  const vehicleId = traffic.submitTrip(trip('moving', 1), route, 0)!;
  let tick = 0;
  while (tick < 100 && (traffic.getVehicle(vehicleId)?.currentEdgeIndex ?? 0) < 3) {
    tick++;
    traffic.step(graph, intersections, tick);
  }
  const before = traffic.getVehicle(vehicleId)!;
  assert.ok(before.currentEdgeIndex >= 3, 'fixture vehicle is part-way along its route');
  const currentCells = parseEdgeCells(before.edgeIds[before.currentEdgeIndex]!)!;
  const behind = { x: currentCells[0].x - Math.sign(currentCells[1].x - currentCells[0].x), y: currentCells[0].y };
  assert.ok(roads.remove(behind.x, behind.y));
  graph.rebuildIfNeeded(roads);
  assert.ok(before.edgeIds.slice(before.currentEdgeIndex).every((edgeId) => graph.getEdge(edgeId)), 'fixture: only traversed edges are missing');

  traffic.repairRoutesAfterRoadChange(graph, intersections, tick);

  const repaired = traffic.getVehicle(vehicleId);
  assert.ok(repaired, 'repair does not fail a vehicle whose remaining route is intact');
  assert.equal(traffic.failedTrips, 0);
  assert.equal(repaired.currentEdgeIndex, 0, 'repair restarts indexing at the first remaining edge');
  assert.equal(repaired.edgeIds.length, before.edgeIds.length - before.currentEdgeIndex, 'repair keeps exactly the remaining edges');
  assert.ok(repaired.edgeIds.every((edgeId) => graph.getEdge(edgeId)), 'repaired vehicle names only live edges');
  for (let next = tick + 1; next <= tick + 300 && traffic.getVehicle(vehicleId); next++) traffic.step(graph, intersections, next);
  assert.equal(traffic.getVehicle(vehicleId), undefined);
  assert.equal(traffic.recentOutcomes.at(-1)?.success, true, 'the pruned vehicle completes its trip as it would have without the repair');
});

test('legacy intersection restore is atomic when a later entry is invalid', () => {
  const intersections = new IntersectionSystem();
  intersections.enqueue('n:1,1', 'e:n:0,1>n:1,1', {
    vehicleId: 'vehicle:live',
    travelerWeight: 1,
    queuedTick: 0,
  });
  const before = intersections.snapshot();
  assert.throws(
    () =>
      intersections.restore({
        'n:1,1': [
          {
            incomingEdgeId: 'e:n:0,1>n:1,1',
            entries: [
              { vehicleId: 'vehicle:forged', travelerWeight: 1, queuedTick: 1 },
            ],
          },
          {
            incomingEdgeId: 'e:n:1,0>n:1,1',
            entries: [
              { vehicleId: 'vehicle:dup', travelerWeight: 0, queuedTick: 0, released: true },
              { vehicleId: 'vehicle:dup', travelerWeight: 0, queuedTick: 0, released: true },
            ],
          },
        ],
      }),
    /duplicate released/,
  );
  assert.deepEqual(intersections.snapshot(), before);
});

test('traffic analytics turn delays and failures into lower purpose accessibility', () => {
  const analytics = new TrafficAnalytics();
  const healthy = analytics.evaluate([], [
    { tripId: 'c1', purpose: 'commute', travelerWeight: 10, success: true, freeFlowTicks: 20, actualTravelTicks: 22 },
    { tripId: 's1', purpose: 'shopping', travelerWeight: 5, success: true, freeFlowTicks: 10, actualTravelTicks: 11 },
  ], 0);
  const failing = analytics.evaluate([], [
    { tripId: 'c2', purpose: 'commute', travelerWeight: 10, success: false, freeFlowTicks: 20, actualTravelTicks: 100 },
    { tripId: 's2', purpose: 'shopping', travelerWeight: 5, success: true, freeFlowTicks: 10, actualTravelTicks: 50 },
  ], 0);
  assert.ok(healthy.jobAccessibility > failing.jobAccessibility);
  assert.ok(healthy.commercialAccessibility > failing.commercialAccessibility);
  assert.ok(failing.delayedTripShare > healthy.delayedTripShare);
});

test('accessibility penalizes objectively longer successful trips even without relative congestion', () => {
  const analytics = new TrafficAnalytics();
  const slow = analytics.evaluate([], [
    { tripId: 'c-slow', purpose: 'commute', travelerWeight: 10, success: true, freeFlowTicks: 140, actualTravelTicks: 140 },
    { tripId: 's-slow', purpose: 'shopping', travelerWeight: 5, success: true, freeFlowTicks: 110, actualTravelTicks: 110 },
  ], 0);
  const fast = analytics.evaluate([], [
    { tripId: 'c-fast', purpose: 'commute', travelerWeight: 10, success: true, freeFlowTicks: 60, actualTravelTicks: 60 },
    { tripId: 's-fast', purpose: 'shopping', travelerWeight: 5, success: true, freeFlowTicks: 45, actualTravelTicks: 45 },
  ], 0);
  assert.ok(fast.jobAccessibility > slow.jobAccessibility);
  assert.ok(fast.commercialAccessibility > slow.commercialAccessibility);
});

test('traffic accessibility causally changes demand through the existing demand system', () => {
  const demand = new DemandSystem();
  const base = {
    population: 20, housingCapacity: 20, workforce: 10, employed: 10, totalJobs: 12,
    powerRatio: 1, waterRatio: 1, garbageRatio: 1,
    taxRates: { residential: 0.1, commercial: 0.1, industrial: 0.1 },
  } as const;
  const accessible = demand.evaluate({ ...base, trafficJobAccessibility: 1, trafficCommercialAccessibility: 1 });
  const isolated = demand.evaluate({ ...base, trafficJobAccessibility: 0, trafficCommercialAccessibility: 0 });
  assert.ok(accessible.residential > isolated.residential);
  assert.ok(accessible.commercial > isolated.commercial);
});

import { SimulationCore } from '../src/simulation/core/SimulationCore.ts';
import { hydrateCore, serializeCore } from '../src/save/save.ts';

function parseEdgeCells(edgeId: string): readonly [{ x: number; y: number }, { x: number; y: number }] | null {
  const match = /^e:n:(-?\d+),(-?\d+)>n:(-?\d+),(-?\d+)$/.exec(edgeId);
  return match ? [{ x: Number(match[1]), y: Number(match[2]) }, { x: Number(match[3]), y: Number(match[4]) }] : null;
}

function trafficCityCore(): SimulationCore {
  const core = new SimulationCore({ terrain: flatTerrain(22, 14), startingFunds: 250_000, seed: 33 });
  assert.equal(core.buildRoad(Array.from({ length: 16 }, (_, i) => ({ x: i + 2, y: 7 })), 'collector').ok, true);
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
  return core;
}

function bulldozeCellNamedByAnyRoute(core: SimulationCore, routes: readonly (readonly string[])[]): boolean {
  for (const edgeIds of routes) {
    for (const edgeId of edgeIds) {
      for (const cell of parseEdgeCells(edgeId) ?? []) {
        const result = core.bulldozeAt(cell.x, cell.y);
        if (result.ok && result.kind === 'road') return true;
      }
    }
  }
  return false;
}

test('SimulationCore generates, routes, and advances traffic from the managed city loop', () => {
  const core = new SimulationCore({ terrain: flatTerrain(22, 14), startingFunds: 250_000, seed: 33 });
  assert.equal(core.buildRoad(Array.from({ length: 16 }, (_, i) => ({ x: i + 2, y: 7 })), 'collector').ok, true);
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
  assert.ok(core.cadastre.listParcels().length >= 7, 'fixture must retain distinct canonical trip origins and destinations');
  assert.ok(core.transportationGraph.edges.length > 0);
  // Car trips route through the 3R movement-aware dynamic router, not the legacy pathfinder.
  assert.ok(core.transportation3R.dynamicRouting.diagnostics.requests > 0);
  assert.ok(core.traffic.completedTrips + core.traffic.activeVehicles.length > 0);
  assert.ok(core.trafficSnapshot.jobAccessibility >= 0 && core.trafficSnapshot.jobAccessibility <= 1);
  assert.ok(core.trafficSnapshot.commercialAccessibility >= 0 && core.trafficSnapshot.commercialAccessibility <= 1);
});

test('bulldozing a road under moving traffic settles the named vehicles so an immediate save reloads and continues identically', () => {
  const core = trafficCityCore();
  for (let tick = 0; tick < 400 && core.traffic.activeVehicles.length === 0; tick++) core.step(1);
  assert.ok(core.traffic.activeVehicles.length > 0, 'fixture has traffic vehicles on the road');
  const failedBefore = core.traffic.failedTrips;

  assert.ok(
    bulldozeCellNamedByAnyRoute(core, core.traffic.activeVehicles.map((vehicle) => vehicle.edgeIds)),
    'fixture demolishes a road cell named by a moving vehicle',
  );

  // The settle happens in the bulldoze call itself, before any further tick:
  // the failed vehicles are gone, and every survivor names only live edges.
  assert.ok(core.traffic.failedTrips > failedBefore, 'vehicles naming the demolished edge fail in the bulldoze call');
  for (const vehicle of core.traffic.activeVehicles)
    assert.ok(vehicle.edgeIds.every((edgeId) => core.transportationGraph.getEdge(edgeId)), `surviving vehicle ${vehicle.id} names only live edges`);

  const save = serializeCore(core);
  const restored = hydrateCore(structuredClone(save));
  assert.deepEqual(serializeCore(restored), save, 'a save taken right after the demolition round-trips');
  core.step(120);
  restored.step(120);
  assert.deepEqual(serializeCore(restored), serializeCore(core), 'save -> load -> continue matches the unsaved run');
});

test('bulldozing a road already traversed behind a traffic vehicle prunes its traversed edges without failing the trip', () => {
  const core = trafficCityCore();
  let vehicle = core.traffic.getVehicle('vehicle:1');
  for (let tick = 0; tick < 600 && (vehicle?.currentEdgeIndex ?? 0) < 4; tick++) {
    core.step(1);
    vehicle = core.traffic.getVehicle('vehicle:1');
  }
  assert.ok(vehicle && vehicle.currentEdgeIndex >= 4, 'fixture vehicle is well part-way along its route');
  const before = vehicle;
  const failedBefore = core.traffic.failedTrips;
  const currentCells = parseEdgeCells(before.edgeIds[before.currentEdgeIndex]!)!;
  const behind = { x: currentCells[0].x - Math.sign(currentCells[1].x - currentCells[0].x), y: currentCells[0].y };
  assert.equal(core.bulldozeAt(behind.x, behind.y).kind, 'road', 'fixture demolishes a road cell behind the vehicle');

  const repaired = core.traffic.getVehicle(before.id);
  assert.ok(repaired, 'the vehicle is not failed for a road it already traversed');
  assert.equal(core.traffic.failedTrips, failedBefore);
  assert.ok(repaired.edgeIds.every((edgeId) => core.transportationGraph.getEdge(edgeId)), 'repaired vehicle names only live edges');
  assert.equal(repaired.edgeIds.length, before.edgeIds.length - before.currentEdgeIndex, 'repair keeps exactly the remaining edges');

  const save = serializeCore(core);
  const restored = hydrateCore(structuredClone(save));
  assert.deepEqual(serializeCore(restored), save, 'a save taken right after the demolition round-trips');
  core.step(120);
  restored.step(120);
  assert.deepEqual(serializeCore(restored), serializeCore(core), 'save -> load -> continue matches the unsaved run');
  assert.equal(
    core.traffic.recentOutcomes.find((outcome) => outcome.tripId === before.tripId)?.success,
    true,
    'the pruned vehicle completes its trip',
  );
});


test('origin-destination analytics aggregates active trips, orders ties deterministically, and rejects invalid rows', () => {
  const analytics = new TrafficAnalytics();
  const snapshot = analytics.evaluateOriginDestination([
    { originBuildingId: 'b:a', destinationBuildingId: 'b:b', travelerWeight: 2 },
    { originBuildingId: 'b:a', destinationBuildingId: 'b:b', travelerWeight: 3 },
    { originBuildingId: 'b:a', destinationBuildingId: 'b:c', travelerWeight: 4 },
    { originBuildingId: 'b:b', destinationBuildingId: 'b:a', travelerWeight: 4 },
    { originBuildingId: '', destinationBuildingId: 'b:c', travelerWeight: 100 },
    { originBuildingId: 'b:c', destinationBuildingId: 'b:d', travelerWeight: Number.POSITIVE_INFINITY },
  ]);

  assert.deepEqual(snapshot, {
    activeVehicleCount: 4,
    travelerWeight: 13,
    uniquePairCount: 3,
    omittedPairCount: 0,
    invalidVehicleCount: 2,
    cells: [
      { originBuildingId: 'b:a', destinationBuildingId: 'b:b', vehicleCount: 2, travelerWeight: 5 },
      { originBuildingId: 'b:a', destinationBuildingId: 'b:c', vehicleCount: 1, travelerWeight: 4 },
      { originBuildingId: 'b:b', destinationBuildingId: 'b:a', vehicleCount: 1, travelerWeight: 4 },
    ],
  });
  assert.ok(Object.isFrozen(snapshot));
  assert.ok(Object.isFrozen(snapshot.cells));
  assert.ok(snapshot.cells.every(Object.isFrozen));
});

test('origin-destination analytics bounds its sorted display while retaining full totals', () => {
  const trips = Array.from({ length: 30 }, (_, index) => ({
    originBuildingId: `origin-${String(index).padStart(2, '0')}`,
    destinationBuildingId: 'destination',
    travelerWeight: 1,
  }));
  const snapshot = new TrafficAnalytics().evaluateOriginDestination(trips);

  assert.equal(snapshot.activeVehicleCount, 30);
  assert.equal(snapshot.travelerWeight, 30);
  assert.equal(snapshot.uniquePairCount, 30);
  assert.equal(snapshot.omittedPairCount, 5);
  assert.equal(snapshot.cells.length, 25);
  assert.deepEqual(snapshot.cells.map((cell) => cell.originBuildingId), trips.slice(0, 25).map((trip) => trip.originBuildingId));
});
