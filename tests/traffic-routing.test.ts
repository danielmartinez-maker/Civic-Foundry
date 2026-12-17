import test from 'node:test';
import assert from 'node:assert/strict';
import { type TerrainCell, TerrainGrid } from '../src/world/terrain/TerrainGrid.ts';
import { TreasurySystem } from '../src/simulation/treasury/TreasurySystem.ts';
import { RoadSystem } from '../src/world/roads/RoadSystem.ts';
import { type TransportationEdge, TransportationGraph } from '../src/simulation/traffic/TransportationGraph.ts';
import { PathfindingSystem } from '../src/simulation/traffic/PathfindingSystem.ts';
import { TripGenerationSystem } from '../src/simulation/traffic/TripGenerationSystem.ts';
import { IntersectionSystem } from '../src/simulation/traffic/IntersectionSystem.ts';
import type { Building } from '../src/simulation/buildings/BuildingSystem.ts';
import { type MobilityPersonTrip, MobilityScheduler } from '../src/simulation/mobility/MobilityScheduler.ts';
import { TransitNetworkSystem } from '../src/simulation/transit/TransitNetworkSystem.ts';

function flatTerrain(width = 16, height = 12): TerrainGrid {
  const cells: TerrainCell[] = Array.from({ length: width * height }, () => ({
    elevation: 0.5,
    water: false,
    buildable: true,
    biome: 'grass' as const,
  }));
  return new TerrainGrid(width, height, cells);
}

function makeGraph(): { graph: TransportationGraph; roads: RoadSystem; treasury: TreasurySystem } {
  const terrain = flatTerrain();
  const treasury = new TreasurySystem(100_000);
  const roads = new RoadSystem(terrain);
  // Two routes from (2,5) to (6,5): direct local corridor and a collector detour.
  roads.placePath([
    { x: 2, y: 5 }, { x: 3, y: 5 }, { x: 4, y: 5 }, { x: 5, y: 5 }, { x: 6, y: 5 },
  ], 'local', treasury);
  roads.placePath([
    { x: 2, y: 4 }, { x: 3, y: 4 }, { x: 4, y: 4 }, { x: 5, y: 4 }, { x: 6, y: 4 },
    { x: 2, y: 5 }, { x: 6, y: 5 },
  ], 'collector', treasury);
  const graph = new TransportationGraph();
  graph.rebuildIfNeeded(roads);
  return { graph, roads, treasury };
}

test('A* finds deterministic free-flow route and returns null when unreachable', () => {
  const { graph, roads } = makeGraph();
  const pathfinding = new PathfindingSystem();
  const start = graph.findNodeAt(2, 5)!;
  const end = graph.findNodeAt(6, 5)!;
  const route = pathfinding.findRoute(graph, start.id, end.id);
  assert.ok(route);
  assert.equal(route.nodeIds[0], start.id);
  assert.equal(route.nodeIds.at(-1), end.id);
  assert.equal(route.edgeIds.length, route.nodeIds.length - 1);
  assert.ok(route.totalCost > 0);

  roads.remove(4, 5);
  roads.remove(4, 4);
  graph.rebuildIfNeeded(roads);
  assert.equal(pathfinding.findRoute(graph, start.id, end.id), null);
});

test('A* generalized cost can prefer a longer but lower-cost route', () => {
  const { graph } = makeGraph();
  const pathfinding = new PathfindingSystem();
  const start = graph.findNodeAt(2, 5)!;
  const end = graph.findNodeAt(6, 5)!;
  const localPenalty = (edge: TransportationEdge): number => edge.roadType === 'local' ? 100 : edge.freeFlowTicks;
  const route = pathfinding.findRoute(graph, start.id, end.id, { edgeCost: localPenalty, costKey: 'avoid-local' });
  assert.ok(route);
  assert.ok(route.edgeIds.some((id) => graph.getEdge(id)?.roadType === 'collector'));
  assert.ok(route.edgeIds.every((id) => graph.getEdge(id)?.roadType !== 'local' || id.includes('n:2,5>n:2,4') || id.includes('n:6,4>n:6,5')));
});

test('pathfinding caches revision-stable routes and invalidates after graph rebuild', () => {
  const { graph, roads } = makeGraph();
  const pathfinding = new PathfindingSystem();
  const start = graph.findNodeAt(2, 5)!.id;
  const end = graph.findNodeAt(6, 5)!.id;
  assert.ok(pathfinding.findRoute(graph, start, end));
  assert.ok(pathfinding.findRoute(graph, start, end));
  assert.equal(pathfinding.diagnostics.requests, 2);
  assert.equal(pathfinding.diagnostics.cacheHits, 1);
  assert.equal(pathfinding.diagnostics.cacheMisses, 1);
  roads.remove(4, 5);
  graph.rebuildIfNeeded(roads);
  pathfinding.findRoute(graph, start, end);
  assert.equal(pathfinding.diagnostics.cacheMisses, 2);
});

function building(id: string, x: number, y: number, zone: Building['zone']): Building {
  return {
    id,
    lotId: `lot:${id}`,
    x,
    y,
    zone,
    definitionId: `${zone}_fixture`,
    status: 'occupied',
    constructionStartedTick: 0,
    completionTick: 0,
  };
}

test('trip generation deterministically derives commute and shopping cohorts from occupied buildings', () => {
  const generator = new TripGenerationSystem(77);
  const buildings = [
    building('home-a', 2, 2, 'residential'),
    building('home-b', 3, 2, 'residential'),
    building('shop-a', 7, 2, 'commercial'),
    building('job-a', 8, 2, 'industrial'),
  ];
  const first = generator.generate(500, buildings, 14, 7);
  const secondGenerator = new TripGenerationSystem(77);
  const second = secondGenerator.generate(500, buildings, 14, 7);
  assert.deepEqual(first, second);
  assert.ok(first.some((trip) => trip.purpose === 'commute' && trip.destinationBuildingId === 'job-a'));
  assert.ok(first.some((trip) => trip.purpose === 'shopping' && trip.destinationBuildingId === 'shop-a'));
  assert.ok(first.every((trip) => trip.travelerWeight > 0 && trip.departureTick === 500));
  assert.ok(first.every((trip) => trip.originBuildingId.startsWith('home-')));
});

test('intersection queues are FIFO and bounded by deterministic service capacity', () => {
  const { graph } = makeGraph();
  const intersections = new IntersectionSystem();
  const node = graph.findNodeAt(2, 5)!;
  const incoming = graph.outgoingEdges(node.id)[0]!;
  intersections.enqueue(node.id, incoming.id, { vehicleId: 'v1', travelerWeight: 4, queuedTick: 10 });
  intersections.enqueue(node.id, incoming.id, { vehicleId: 'v2', travelerWeight: 4, queuedTick: 11 });
  intersections.enqueue(node.id, incoming.id, { vehicleId: 'v3', travelerWeight: 1, queuedTick: 12 });
  const released = intersections.stepNode(graph, node.id);
  assert.deepEqual(released, ['v1']);
  assert.equal(intersections.queueLength(node.id), 2);
  intersections.removeVehicle('v1');
  intersections.removeVehicle('v2');
  assert.equal(intersections.queueLength(node.id), 1);
  assert.deepEqual(intersections.stepNode(graph, node.id), ['v3']);
});

// Folded from transport3r-mode-choice-integration.test.ts: block-scoped so its helpers stay local.
{
  function fixture() {
    const cells: TerrainCell[] = Array.from({ length: 6 * 5 }, () => ({
      elevation: 0.5,
      water: false,
      buildable: true,
      biome: "grass",
    }));
    const terrain = new TerrainGrid(6, 5, cells);
    const roads = new RoadSystem(terrain);
    const treasury = new TreasurySystem(100_000);
    assert.equal(
      roads.placePath(
        [
          { x: 1, y: 2 },
          { x: 2, y: 2 },
          { x: 3, y: 2 },
          { x: 4, y: 2 },
        ],
        "local",
        treasury,
      ).ok,
      true,
    );
    const graph = new TransportationGraph();
    graph.rebuildIfNeeded(roads);
    const transit = new TransitNetworkSystem(terrain, roads, () => false);
    return { graph, transit };
  }

  const trip: MobilityPersonTrip = Object.freeze({
    id: "person-trip:1",
    sourceTripId: "trip:1",
    originBuildingId: "building:a",
    destinationBuildingId: "building:b",
    originRoadNodeId: "n:1,2",
    destinationRoadNodeId: "n:4,2",
    departureTick: 1,
    travelerWeight: 1,
    purpose: "commute",
  });

  test("mobility rejects a car alternative when generalized-cost authority marks it unavailable", () => {
    const { graph, transit } = fixture();
    const pathfinding = new PathfindingSystem();
    const scheduler = new MobilityScheduler();
    let submitted = 0;
    const snapshot = scheduler.tick({
      tick: 1,
      roadGraph: graph,
      transit,
      pathfinding,
      roadTravelTime: (edge) => edge.freeFlowTicks,
      routeCar: (_trip, start, end) => pathfinding.findRoute(graph, start, end),
      generalizedCost: (mode, _trip, plan) =>
        mode === "car" ? null : plan.totalGeneralizedCost,
      generateTrips: () => [trip],
      submitCarTrip: () => {
        submitted++;
      },
    });

    assert.equal(submitted, 0);
    assert.equal(snapshot.carModeShare, 0);
    assert.equal(snapshot.unmetShare, 1);
  });

  test("mobility refuses a chosen car trip when parking reservation loses the final space", () => {
    const { graph, transit } = fixture();
    const pathfinding = new PathfindingSystem();
    const scheduler = new MobilityScheduler();
    let submitted = 0;
    const snapshot = scheduler.tick({
      tick: 1,
      roadGraph: graph,
      transit,
      pathfinding,
      roadTravelTime: (edge) => edge.freeFlowTicks,
      routeCar: (_trip, start, end) => pathfinding.findRoute(graph, start, end),
      generalizedCost: (_mode, _trip, plan) => plan.totalGeneralizedCost,
      reserveCarTrip: () => false,
      generateTrips: () => [trip],
      submitCarTrip: () => {
        submitted++;
      },
    });

    assert.equal(submitted, 0);
    assert.equal(snapshot.carModeShare, 0);
    assert.equal(snapshot.unmetShare, 1);
  });
}


test("BUG-02 bounds epoch cache retention and keeps route/cost identity by graph and price", () => {
  const { graph } = makeGraph();
  const pathfinder = new PathfindingSystem();
  const start = graph.findNodeAt(2, 5)!.id;
  const end = graph.findNodeAt(6, 5)!.id;
  const low = (edge: TransportationEdge) => edge.freeFlowTicks;
  const high = (edge: TransportationEdge) => edge.freeFlowTicks * 2;
  for (let epoch = 0; epoch < 4096; epoch++) {
    const route = pathfinder.findRoute(graph, start, end, {
      edgeCost: low,
      costKey: `service:fire:${epoch}`,
    });
    assert.ok(route);
  }
  assert.ok(pathfinder.cachedRouteCount() <= 128);
  const cheap = pathfinder.findRoute(graph, start, end, {
    edgeCost: low,
    costKey: "service:fire:4095",
  });
  assert.equal(pathfinder.diagnostics.cacheHits, 1);
  const expensive = pathfinder.findRoute(graph, start, end, {
    edgeCost: high,
    costKey: "service:fire:4096",
  });
  assert.equal(expensive?.totalCost, cheap!.totalCost * 2);
  const unrelated = makeGraph();
  unrelated.graph.loadProjection({
    nodes: unrelated.graph.nodes,
    edges: [],
    sourceRoadRevision: 100,
  });
  const blank = new TransportationGraph();
  blank.loadProjection({
    nodes: unrelated.graph.nodes,
    edges: [],
    sourceRoadRevision: 100,
  });
  assert.equal(blank.revision, graph.revision);
  assert.equal(
    pathfinder.findRoute(blank, start, end, {
      edgeCost: high,
      costKey: "service:fire:4096",
    }),
    null,
  );
});

test("BUG-02 multi-target routing matches independent weighted routes and shares edge pricing", () => {
  const { graph, roads } = makeGraph();
  const reference = new PathfindingSystem();
  const batch = new PathfindingSystem();
  const start = graph.findNodeAt(2, 5)!.id;
  const ends = [...graph.nodes.map((node) => node.id), "n:unknown"];
  const free = (edge: TransportationEdge) => edge.freeFlowTicks;
  const dynamic = (edge: TransportationEdge) =>
    edge.from === "n:3,5" ? Infinity : 1 + (edge.freeFlowTicks % 1);
  for (const cost of [free, dynamic]) {
    let pricing = 0;
    const routeTo = batch.createWeightedRouteBatch(graph, ends, (edge) => {
      pricing++;
      return cost(edge);
    });
    for (const id of ends) {
      assert.deepEqual(
        routeTo(start, id),
        reference.findRoute(graph, start, id, { edgeCost: cost }),
      );
    }
    assert.ok(pricing <= graph.edges.length);
  }
  const stale = batch.createWeightedRouteBatch(graph, ends, free);
  assert.ok(
    stale(
      start,
      ends.find((id) => id !== start)!,
    ),
  );
  roads.remove(4, 5);
  assert.ok(graph.rebuildIfNeeded(roads));
  assert.throws(() => stale(start, start), /graph changed/);
});
