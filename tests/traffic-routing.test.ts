import test from 'node:test';
import assert from 'node:assert/strict';
import { type TerrainCell, TerrainGrid } from '../src/world/terrain/TerrainGrid.ts';
import { TreasurySystem } from '../src/simulation/treasury/TreasurySystem.ts';
import { RoadSystem } from '../src/world/roads/RoadSystem.ts';
import { type TransportationEdge, TransportationGraph } from '../src/simulation/traffic/TransportationGraph.ts';
import { carMover, PathfindingSystem, throughSignalAt } from '../src/simulation/traffic/PathfindingSystem.ts';
import { TrafficSystem } from '../src/simulation/traffic/TrafficSystem.ts';
import { Transportation3RRuntime } from '../src/simulation/transportation/TransportNetworkStore.ts';
import { TripGenerationSystem } from '../src/simulation/traffic/TripGenerationSystem.ts';
import { DEFAULT_SIGNAL_TIMING, IntersectionSystem } from '../src/simulation/traffic/IntersectionSystem.ts';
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

/** Two equal ways from (1,3) to (7,3): over row 1 and over row 5. */
function ringTown(kind: 'local' | 'arterial' = 'local') {
  const roads = new RoadSystem(flatTerrain());
  const row = (y: number) => Array.from({ length: 5 }, (_, i) => ({ x: 2 + i, y }));
  const column = (x: number) => Array.from({ length: 5 }, (_, i) => ({ x, y: 1 + i }));
  const treasury = new TreasurySystem(1_000_000);
  for (const cells of [row(1), row(5), column(2), column(6), [{ x: 1, y: 3 }, { x: 2, y: 3 }], [{ x: 6, y: 3 }, { x: 7, y: 3 }]])
    roads.placePath(cells, kind, treasury);
  const graph = new TransportationGraph();
  const runtime = new Transportation3RRuntime();
  const refresh = () => runtime.refreshNetwork(roads, graph);
  refresh();
  const planner = (tick = 0) => runtime.createRoutePlanner(graph, {}, tick);
  const isUpper = (edges: readonly string[]) => edges.some((id) => id.startsWith('e:n:4,1>'));
  return { roads, graph, runtime, refresh, planner, isUpper };
}
const RING_START = { node: 'n:1,3' };
const RING_END = 'n:7,3';

test('cars spread over equal ways before a street is full', () => {
  const { planner: create, isUpper } = ringTown();
  const planner = create();
  const mover = carMover(40);
  const start = { node: 'n:2,3' };
  const upper = [0, 1].map(() => {
    const ways = planner.bestWay(start, 'n:6,3', mover);
    assert.ok(ways);
    planner.add(planner.follow(start, ways, mover), 40);
    return isUpper(planner.edgesOf(ways));
  });
  assert.notEqual(upper[0], upper[1]);
});

test('a plan that is taken back leaves nothing, and sirens do not queue', () => {
  const planner = ringTown().planner();
  const mover = carMover(6);
  const ways = planner.bestWay(RING_START, RING_END, mover);
  assert.ok(ways);
  const plan = planner.follow(RING_START, ways, mover);
  assert.ok(plan.arrivals.length > 0);
  planner.add(plan, 6);
  assert.ok(planner.follow(RING_START, ways, mover).ticks > plan.ticks);
  const siren = planner.follow(RING_START, ways, { ...mover, hasSiren: true });
  assert.ok(siren.ticks < planner.follow(RING_START, ways, mover).ticks);
  planner.remove(plan, 6);
  const again = planner.follow(RING_START, ways, mover);
  assert.ok(Math.abs(again.ticks - plan.ticks) < 1e-6);
});

test('a planner avoids a street that a crash closes', () => {
  const { runtime, planner, isUpper } = ringTown('arterial');
  const mover = carMover(1);
  const before = planner();
  const usual = before.bestWay(RING_START, RING_END, mover);
  assert.ok(usual);
  const closed = before.edgesOf(usual)[Math.floor(usual.length / 2)]!;
  runtime.incidents.upsert({
    id: 'crash:0:test:severe',
    kind: 'crash',
    segmentId: runtime.segmentIdForLegacyEdge(closed)!,
    laneIds: [],
    capacityMultiplier: 0,
    traversalPenaltyTicks: 20,
    startTick: 0,
    endTick: 90,
    requiredResponse: 'medical',
  });
  const after = planner();
  assert.equal(after.follow(RING_START, usual, mover).ticks, Infinity);
  const other = after.bestWay(RING_START, RING_END, mover);
  assert.ok(other);
  assert.notEqual(isUpper(after.edgesOf(other)), isUpper(before.edgesOf(usual)));
});

test('a car whose street is demolished takes another way, and fails if there is none', () => {
  const { roads, graph, refresh, planner, isUpper } = ringTown();
  const start = planner();
  const ways = start.bestWay(RING_START, RING_END, carMover(1));
  assert.ok(ways);
  const traffic = new TrafficSystem();
  const route = { ...start.routeOf(RING_START.node, ways), totalCost: 1 };
  traffic.submitTrip(
    { id: 'trip', purpose: 'commute', originBuildingId: 'a', destinationBuildingId: 'b', travelerWeight: 1, departureTick: 0 },
    route, 0, 10,
  );
  const wasUpper = isUpper(route.edgeIds);
  const repair = () => {
    refresh();
    traffic.repairRoutesAfterRoadChange(graph, new IntersectionSystem(), 1, () => planner(1));
  };
  roads.remove(4, wasUpper ? 1 : 5);
  repair();
  const [car] = traffic.activeVehicles;
  assert.ok(car);
  assert.equal(car.edgeIds[0], route.edgeIds[0]);
  assert.equal(car.edgeIds.at(-1), route.edgeIds.at(-1));
  assert.notEqual(isUpper(car.edgeIds), wasUpper);
  roads.remove(4, wasUpper ? 5 : 1);
  repair();
  assert.equal(traffic.activeVehicles.length, 0);
});

test('a signal lets a queue through only while it is green', () => {
  const through = (at: number, work: number, kind: 'left' | 'through' | 'right' = 'through') =>
    throughSignalAt(DEFAULT_SIGNAL_TIMING, kind, true, at, work);
  const { cycleTicks: cycle, horizontalThroughTicks: green } = DEFAULT_SIGNAL_TIMING;
  assert.equal(through(0, 2), 2);
  assert.equal(through(green, 2), cycle + 2);
  assert.equal(through(green - 1, 3), cycle + 2);
  assert.equal(through(0, green + 1), cycle + 1);
  assert.equal(through(green, 2, 'right'), green + 2);
});
