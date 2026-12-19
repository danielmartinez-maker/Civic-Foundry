import test from 'node:test';
import assert from 'node:assert/strict';
import { TerrainGrid, type TerrainCell } from '../src/world/terrain/TerrainGrid.ts';
import { TreasurySystem } from '../src/simulation/treasury/TreasurySystem.ts';
import { RoadSystem } from '../src/world/roads/RoadSystem.ts';
import { TransportationGraph } from '../src/simulation/traffic/TransportationGraph.ts';
import { TransitNetworkSystem } from '../src/simulation/transit/TransitNetworkSystem.ts';
import { MultimodalRoutingGraph } from '../src/simulation/transit/MultimodalRoutingGraph.ts';
import { JourneyPlanner } from '../src/simulation/transit/JourneyPlanner.ts';
import { PathfindingSystem } from '../src/simulation/traffic/PathfindingSystem.ts';
import { MobilityScheduler } from '../src/simulation/mobility/MobilityScheduler.ts';
import { SimulationCore } from "../src/simulation/core/SimulationCore.ts";
import { hydrateCore, serializeCore } from "../src/save/save.ts";
import { inspectCell, inspectStopJourney } from "../src/ui/Inspector.ts";

function terrain(width = 14, height = 8): TerrainGrid {
  const cells: TerrainCell[] = Array.from({ length: width * height }, () => ({ elevation: 0.5, water: false, buildable: true, biome: 'grass' }));
  return new TerrainGrid(width, height, cells);
}
function corridor() {
  const map = terrain(); const treasury = new TreasurySystem(500_000); const roads = new RoadSystem(map);
  roads.placePath(Array.from({ length: 12 }, (_, i) => ({ x: i + 1, y: 4 })), 'collector', treasury);
  const roadGraph = new TransportationGraph(); roadGraph.rebuildIfNeeded(roads);
  return { map, treasury, roads, roadGraph, transit: new TransitNetworkSystem(map, roads) };
}
function stop(transit: TransitNetworkSystem, treasury: TreasurySystem, x: number, type: 'surface_stop' | 'metro_station' = 'surface_stop') { return transit.placeStop(type, x, 3, treasury).id!; }

test('direct transit journey exposes walking, waiting, ride, fare, and deterministic legs', () => {
  const { treasury, roadGraph, transit } = corridor(); const a = stop(transit, treasury, 2); const b = stop(transit, treasury, 10);
  const line = transit.createLine('bus', 'Fast 1'); transit.setLineStops(line, [a, b]); transit.setHeadway(line, 20); transit.setFare(line, 2); transit.setEnabled(line, true);
  const graph = new MultimodalRoutingGraph(); graph.rebuild(roadGraph, transit, () => 28);
  const plan = new JourneyPlanner().plan(graph, 'n:2,4', 'n:10,4', { mode: 'transit', fareWeightTicksPerCurrency: 4 });
  assert.ok(plan); assert.equal(plan!.boardings, 1); assert.equal(plan!.transfers, 0); assert.equal(plan!.fare, 2); assert.equal(plan!.expectedWaitTicks, 10);
  assert.ok(plan!.legs.some((leg) => leg.kind === 'ride' && leg.lineId === line)); assert.ok(plan!.totalGeneralizedCost > plan!.inVehicleTicks);
});

test('a two-line journey counts one transfer and applies a transfer penalty', () => {
  const { treasury, roadGraph, transit } = corridor(); const a = stop(transit, treasury, 2); const mid = stop(transit, treasury, 6); const b = stop(transit, treasury, 10);
  const l1 = transit.createLine('bus', 'A'); const l2 = transit.createLine('bus', 'B');
  transit.setLineStops(l1, [a, mid]); transit.setHeadway(l1, 20); transit.setFare(l1, 0); transit.setEnabled(l1, true);
  transit.setLineStops(l2, [mid, b]); transit.setHeadway(l2, 20); transit.setFare(l2, 0); transit.setEnabled(l2, true);
  const graph = new MultimodalRoutingGraph(); graph.rebuild(roadGraph, transit, () => 15);
  const plan = new JourneyPlanner().plan(graph, 'n:2,4', 'n:10,4', { mode: 'transit', transferPenaltyTicks: 25 });
  assert.ok(plan); assert.equal(plan!.boardings, 2); assert.equal(plan!.transfers, 1); assert.equal(plan!.transferPenaltyTicks, 25);
});

test('disconnected stops provide no transit journey', () => {
  const { map, treasury, roads, roadGraph, transit } = corridor(); const otherTreasury = new TreasurySystem(100_000);
  roads.placePath([{ x: 1, y: 6 }, { x: 2, y: 6 }], 'local', otherTreasury); roadGraph.rebuildIfNeeded(roads);
  const a = transit.placeStop('surface_stop', 2, 3, treasury).id!; const b = transit.placeStop('surface_stop', 2, 5, treasury).id!;
  const line = transit.createLine('bus', 'Disconnected'); transit.setLineStops(line, [a, b]); transit.setEnabled(line, true);
  const graph = new MultimodalRoutingGraph(); graph.rebuild(roadGraph, transit, () => 20);
  assert.equal(new JourneyPlanner().plan(graph, 'n:10,4', 'n:2,6', { mode: 'transit' }), null); void map;
});

test('equal-cost alternatives tie-break deterministically by edge and line ID', () => {
  const { treasury, roadGraph, transit } = corridor(); const a = stop(transit, treasury, 2); const b = stop(transit, treasury, 10);
  const first = transit.createLine('bus', 'First'); const second = transit.createLine('bus', 'Second');
  for (const line of [first, second]) { transit.setLineStops(line, [a, b]); transit.setHeadway(line, 20); transit.setFare(line, 0); transit.setEnabled(line, true); }
  const graph = new MultimodalRoutingGraph(); graph.rebuild(roadGraph, transit, () => 20);
  const plan = new JourneyPlanner().plan(graph, 'n:2,4', 'n:10,4', { mode: 'transit' }); assert.ok(plan);
  assert.equal(plan!.legs.find((leg) => leg.kind === 'ride')?.lineId, first);
});

test('route cache hits on stable topology and invalidates after transit revision changes', () => {
  const { treasury, roadGraph, transit } = corridor(); const a = stop(transit, treasury, 2); const b = stop(transit, treasury, 10);
  const line = transit.createLine('bus', 'Cache'); transit.setLineStops(line, [a, b]); transit.setEnabled(line, true);
  const graph = new MultimodalRoutingGraph(); graph.rebuild(roadGraph, transit, () => 20); const planner = new JourneyPlanner();
  assert.ok(planner.plan(graph, 'n:2,4', 'n:10,4', { mode: 'transit' })); assert.ok(planner.plan(graph, 'n:2,4', 'n:10,4', { mode: 'transit' })); assert.equal(planner.diagnostics.cacheHits, 1);
  transit.setHeadway(line, 180); assert.equal(graph.rebuild(roadGraph, transit, () => 20), true); assert.ok(planner.plan(graph, 'n:2,4', 'n:10,4', { mode: 'transit' })); assert.equal(planner.diagnostics.cacheMisses, 2);
});

test('planner chooses the lower generalized-cost transit alternative', () => {
  const { treasury, roadGraph, transit } = corridor(); const a = stop(transit, treasury, 2); const b = stop(transit, treasury, 10);
  const frequent = transit.createLine('bus', 'Frequent'); const slow = transit.createLine('bus', 'Slow');
  transit.setLineStops(frequent, [a, b]); transit.setHeadway(frequent, 20); transit.setFare(frequent, 2); transit.setEnabled(frequent, true);
  transit.setLineStops(slow, [a, b]); transit.setHeadway(slow, 200); transit.setFare(slow, 0); transit.setEnabled(slow, true);
  const graph = new MultimodalRoutingGraph(); graph.rebuild(roadGraph, transit, (lineId) => lineId === frequent ? 30 : 35);
  const plan = new JourneyPlanner().plan(graph, 'n:2,4', 'n:10,4', { mode: 'transit', fareWeightTicksPerCurrency: 4 }); assert.ok(plan);
  assert.equal(plan!.legs.find((leg) => leg.kind === 'ride')?.lineId, frequent);
});

test("stop journey preview separates routes, walking-only and missing stops without touching live mobility", () => {
  const { treasury, roads, roadGraph, transit } = corridor();
  const a = stop(transit, treasury, 2);
  const middle = stop(transit, treasury, 6);
  const b = stop(transit, treasury, 10);
  const nearby = transit.placeStop("surface_stop", 2, 5, treasury).id;
  assert.ok(nearby);
  const first = transit.createLine("bus", "Red");
  const second = transit.createLine("bus", "Blue");
  transit.setLineStops(first, [a, middle]);
  transit.setLineStops(second, [middle, b]);
  transit.setHeadway(first, 20);
  transit.setHeadway(second, 40);
  transit.setFare(first, 1.25);
  transit.setFare(second, 2.5);
  transit.setEnabled(first, true);
  transit.setEnabled(second, true);
  const mobility = new MobilityScheduler();
  const context = {
    tick: 0,
    roadGraph,
    transit,
    roadTravelTime: (edge: (typeof roadGraph.edges)[number]) =>
      edge.freeFlowTicks,
  };
  const liveBefore = mobility.snapshot();
  const plan = mobility.previewStopJourney(context, a, b);
  assert.ok(plan);
  assert.equal(plan.transfers, 1);
  assert.equal(plan.expectedWaitTicks, 30);
  assert.equal(plan.fare, 3.75);
  assert.deepEqual(
    plan.legs.filter((leg) => leg.kind === "board").map((leg) => leg.lineId),
    [first, second],
  );
  assert.deepEqual(mobility.previewStopJourney(context, a, b), plan);
  assert.equal(
    mobility.previewStopJourney(context, a, nearby)?.walkingTicks,
    16,
  );
  assert.equal(mobility.previewStopJourney(context, a, nearby)?.boardings, 0);
  assert.equal(mobility.previewStopJourney(context, a, a), null);
  assert.equal(mobility.previewStopJourney(context, a, "missing"), null);
  transit.setEnabled(second, false);
  assert.equal(mobility.previewStopJourney(context, a, b), null);
  transit.setEnabled(second, true);
  assert.ok(mobility.previewStopJourney(context, a, b));
  const closed = {
    ...context,
    costEpoch: 1,
    roadTravelTime: (edge: (typeof roadGraph.edges)[number]) =>
      edge.from === "n:8,4" || edge.to === "n:8,4"
        ? Number.POSITIVE_INFINITY
        : edge.freeFlowTicks,
  };
  assert.equal(mobility.previewStopJourney(closed, a, b), null);
  assert.ok(mobility.previewStopJourney({ ...context, costEpoch: 2 }, a, b));
  roads.remove(8, 4);
  roadGraph.rebuildIfNeeded(roads);
  assert.equal(mobility.previewStopJourney({ ...context, costEpoch: 2 }, a, b), null);
  assert.deepEqual(mobility.snapshot(), liveBefore);
  assert.equal(mobility.journeyPlanner.diagnostics.requests, 0);
  assert.equal(mobility.multimodalGraph.revision, 0);
});

test('TRN-07 parcel road-node preview walks connected streets without altering live routing', () => {
  const { roads, roadGraph, transit } = corridor();
  const mobility = new MobilityScheduler();
  const context = { tick: 0, roadGraph, transit, roadTravelTime: (edge: (typeof roadGraph.edges)[number]) => edge.freeFlowTicks };
  const before = mobility.snapshot();
  const plan = mobility.previewRoadJourney(context, ['n:2,4'], ['n:10,4']);
  assert.ok(plan);
  assert.equal(plan.boardings, 0);
  assert.equal(plan.walkingTicks, 8 * 18);
  assert.deepEqual(mobility.snapshot(), before);
  assert.equal(mobility.multimodalGraph.revision, 0);
  roads.remove(6, 4); roadGraph.rebuildIfNeeded(roads);
  assert.equal(mobility.previewRoadJourney(context, ['n:2,4'], ['n:10,4']), null);
  assert.equal(mobility.previewRoadJourney(context, ['missing'], ['n:10,4']), null);
});

test('TRN-07 frontage alternatives choose the cheapest reachable pair deterministically', () => {
  const { roadGraph, transit } = corridor();
  const mobility = new MobilityScheduler();
  const context = { tick: 0, roadGraph, transit, roadTravelTime: (edge: (typeof roadGraph.edges)[number]) => edge.freeFlowTicks };
  const plan = mobility.previewRoadJourney(context, ['n:1,4', 'n:4,4'], ['n:12,4', 'n:7,4']);
  assert.ok(plan);
  assert.deepEqual([plan.nodeIds[0], plan.nodeIds.at(-1)], ['n:4,4', 'n:7,4']);
  assert.equal(plan.walkingTicks, 54);
  assert.deepEqual(mobility.previewRoadJourney(context, ['n:4,4', 'n:1,4'], ['n:7,4', 'n:12,4']), plan);
});

test('TRN-07 route preview uses transit when it is faster and respects closures', () => {
  const { treasury, roadGraph, transit } = corridor();
  const a = stop(transit, treasury, 2); const b = stop(transit, treasury, 10);
  const line = transit.createLine('bus', 'Express');
  transit.setLineStops(line, [a, b]); transit.setHeadway(line, 10); transit.setFare(line, 0); transit.setEnabled(line, true);
  const mobility = new MobilityScheduler();
  const open = { tick: 0, roadGraph, transit, costEpoch: 0, roadTravelTime: (edge: (typeof roadGraph.edges)[number]) => edge.freeFlowTicks };
  const journey = mobility.previewRoadJourney(open, ['n:2,4'], ['n:10,4']);
  assert.ok(journey);
  assert.equal(journey.boardings, 1);
  assert.ok(journey.legs.some(leg => leg.kind === 'ride' && leg.lineId === line));
  const closed = { ...open, costEpoch: 1, roadTravelTime: (edge: (typeof roadGraph.edges)[number]) => edge.from === 'n:6,4' || edge.to === 'n:6,4' ? Infinity : edge.freeFlowTicks };
  assert.equal(mobility.previewRoadJourney(closed, ['n:2,4'], ['n:10,4']), null);
  assert.deepEqual(mobility.previewRoadJourney({ ...open, costEpoch: 2 }, ['n:2,4'], ['n:10,4']), journey);
});

test('BRT dispatch and ETA choose the fastest BRT path rather than the auto detour (#429)', () => {
  const map = terrain(9, 8);
  const treasury = new TreasurySystem(100_000);
  const roads = new RoadSystem(map);
  for (const y of [3, 4]) {
    assert.equal(roads.placePath(Array.from({ length: 5 }, (_, i) => ({ x: i + 2, y })), 'arterial', treasury).ok, true);
  }
  const roadGraph = new TransportationGraph();
  roadGraph.rebuildIfNeeded(roads);
  const transit = new TransitNetworkSystem(map, roads);
  const a = transit.placeStop('surface_stop', 2, 2, treasury).id!;
  const b = transit.placeStop('surface_stop', 6, 2, treasury).id!;
  const traffic = (edge: (typeof roadGraph.edges)[number]): number => roadGraph.getNode(edge.from)?.y === 3 && roadGraph.getNode(edge.to)?.y === 3 ? 9 : 5.5;
  const freeFlow = (edge: (typeof roadGraph.edges)[number]) => edge.freeFlowTicks;
  const previewAndRun = (mode: 'bus' | 'brt', roadTravelTime: typeof traffic) => {
    const id = transit.createLine(mode, mode);
    assert.equal(transit.setLineStops(id, [a, b]).ok, true);
    assert.equal(transit.setEnabled(id, true), true);
    const mobility = new MobilityScheduler();
    const eta = mobility.previewStopJourney({ tick: 0, roadGraph, transit, roadTravelTime }, a, b);
    assert.ok(eta);
    const vehicleId = mobility.vehicles.dispatchRun(transit.getLine(id)!, 0)!;
    let departure = -1;
    let arrival = -1;
    let path: readonly string[] = [];
    for (let tick = 0; tick < 100; tick++) {
      mobility.vehicles.step(tick, transit, mobility.passengers, roadGraph, new PathfindingSystem(), roadTravelTime);
      const current = mobility.vehicles.getVehicle(vehicleId);
      if (departure === -1 && current?.state === 'moving') {
        departure = tick;
        path = current.roadEdgeIds;
      }
      if (current?.stopIndex === 1) {
        arrival = tick;
        break;
      }
    }
    assert.equal(transit.setEnabled(id, false), false);
    assert.ok(arrival > departure && departure >= 0);
    return { eta: eta.inVehicleTicks, path, movementTicks: arrival - departure };
  };
  const optimalAuto = new PathfindingSystem().findRoute(roadGraph, 'n:2,3', 'n:6,3', { edgeCost: traffic });
  const direct = new PathfindingSystem().findRoute(roadGraph, 'n:2,3', 'n:6,3');
  assert.ok(optimalAuto && direct);
  assert.equal(optimalAuto.edgeIds.length, 6);
  assert.equal(direct.edgeIds.length, 4);
  const brt = previewAndRun('brt', traffic);
  assert.deepEqual(brt.path, direct.edgeIds);
  assert.ok(Math.abs(brt.eta - 19.1) < 1e-9, String(brt.eta));
  assert.equal(brt.movementTicks, 20);
  const bus = previewAndRun('bus', traffic);
  assert.deepEqual(bus.path, optimalAuto.edgeIds);
  assert.equal(bus.eta, 33);
  const freeBrt = previewAndRun('brt', freeFlow);
  const freeBus = previewAndRun('bus', freeFlow);
  assert.deepEqual(freeBrt.path, direct.edgeIds);
  assert.deepEqual(freeBus, freeBrt);
});

test('active trips require a real connected path independent of car access (#430)', () => {
  const flat = { elevation: 0.5, water: false, buildable: true, biome: 'grass' } as const;
  const water = { elevation: 0.1, water: true, buildable: false, biome: 'water' } as const;
  const map = new TerrainGrid(9, 7, Array.from({ length: 63 }, (_, i) => i % 9 === 4 ? water : flat));
  const treasury = new TreasurySystem(100_000);
  const roads = new RoadSystem(map);
  for (const xs of [[1, 2, 3], [5, 6]]) {
    assert.equal(roads.placePath(xs.map(x => ({ x, y: 3 })), 'local', treasury).ok, true);
  }
  const roadGraph = new TransportationGraph();
  roadGraph.rebuildIfNeeded(roads);
  const transit = new TransitNetworkSystem(map, roads);
  const pathfinding = new PathfindingSystem();
  const mobility = new MobilityScheduler();
  const trips = ['n:5,3', 'n:1,3'].map((destinationRoadNodeId, index) => ({
    id: `trip:${index}`, sourceTripId: `trip:${index}`, originBuildingId: 'home:1',
    destinationBuildingId: `job:${index}`, originRoadNodeId: 'n:3,3', destinationRoadNodeId,
    departureTick: 100, travelerWeight: 20, purpose: 'commute' as const,
  }));
  assert.equal(pathfinding.findRoute(roadGraph, 'n:3,3', 'n:5,3'), null);
  const stats = mobility.tick({
    tick: 100, roadGraph, transit, pathfinding, roadTravelTime: edge => edge.freeFlowTicks,
    generateTrips: () => trips, routeCar: () => null,
    submitCarTrip: () => assert.fail('no car is available'),
    travelerSegments: () => [{ key: 'carless', share: 1, carAvailable: false, reducedMobility: true, moneyWeightTicksPerCurrency: 5 }],
  });
  assert.deepEqual(mobility.snapshotState().decisions.map(d => [d.mode, d.travelerWeight]), [['unmet', 20], ['walk', 20]]);
  assert.equal(mobility.snapshotState().decisions[1]?.chosenCost, 36);
  assert.equal(stats.unmetShare, 0.5);
  assert.equal(stats.activeModeShare, 0.5);
  assert.deepEqual(mobility.streetJourneys().map(trace => trace.path), [[{ x: 3, y: 3 }, { x: 2, y: 3 }, { x: 1, y: 3 }]]);
});

test('local trips on a shared frontage account for all travelers without a car (#437)', () => {
  const { roadGraph, transit } = corridor();
  const mobility = new MobilityScheduler();
  const stats = mobility.tick({
    tick: 100, roadGraph, transit, pathfinding: new PathfindingSystem(), roadTravelTime: edge => edge.freeFlowTicks,
    generateTrips: () => [{
      id: 'trip:local', sourceTripId: 'trip:local', originBuildingId: 'home:1', destinationBuildingId: 'shops:1',
      originRoadNodeId: 'n:2,4', destinationRoadNodeId: 'n:2,4', departureTick: 100,
      travelerWeight: 20, purpose: 'shopping',
    }],
    submitCarTrip: () => assert.fail('local trip cannot dispatch a car'),
    travelerSegments: () => [
      { key: 'carless', share: 0.4, carAvailable: false, reducedMobility: true, moneyWeightTicksPerCurrency: 5 },
      { key: 'car-available', share: 0.6, carAvailable: true, reducedMobility: false, moneyWeightTicksPerCurrency: 3 },
    ],
  });
  assert.deepEqual(mobility.snapshotState().decisions.map(d => [d.mode, d.travelerWeight, d.chosenCost]), [['walk', 20, 0]]);
  assert.equal(stats.carModeShare, 0);
  assert.equal(stats.activeModeShare, 1);
  assert.deepEqual(mobility.streetJourneys(), []);
});

function mobilityGradeFixture(onlyExpress = false) {
  const width = 16;
  const terrain = new TerrainGrid(width, 7, Array.from({length: width * 7}, (_, n) => ({
    elevation: n === width + 2 ? 0.53 : n === width * 3 + 2 ? 0.524 : 0.5,
    water: false, buildable: true, biome: "grass",
  })));
  const core = new SimulationCore({ terrain, seed: 108, startingFunds: 1_000_000 });
  assert.ok(core.buildRoad(Array.from({length: 14}, (_, n) => ({ x: n + 1, y: 2 })), "local").ok);
  const route = (name: string, y: number, headway: number, fare: number, enabled: boolean) => {
    const origin = core.transit.placeStop("surface_stop", 2, y, core.treasury).id;
    const destination = core.transit.placeStop("surface_stop", 13, y, core.treasury).id;
    assert.ok(origin && destination);
    const line = core.transit.createLine("bus", name);
    assert.equal(core.transit.setLineStops(line, [origin, destination]).ok, true);
    assert.equal(core.transit.setHeadway(line, headway), headway);
    assert.equal(core.transit.setFare(line, fare), fare);
    assert.equal(core.transit.setEnabled(line, enabled), enabled);
    return { origin, destination, line };
  };
  return { core, express: route("Express", 1, 20, 2, true), local: route("Local", 3, 60, 2.5, !onlyExpress) };
}

function issueMixedMobilityTrip(core: SimulationCore, reverse = false) {
  const start = reverse ? "n:13,2" : "n:2,2";
  const end = reverse ? "n:2,2" : "n:13,2";
  core.mobility.tick({
    tick: core.clock.tick,
    roadGraph: core.transportationGraph,
    transit: core.transit,
    pathfinding: new PathfindingSystem(),
    roadTravelTime: (edge) => edge.freeFlowTicks,
    generateTrips: () => [{
      id: "trip:1", sourceTripId: "trip:1", originBuildingId: "home:1", destinationBuildingId: "work:1",
      originRoadNodeId: start, destinationRoadNodeId: end, departureTick: core.clock.tick,
      travelerWeight: 40, purpose: "commute",
    }],
    travelerSegments: () => [
      { key: "ordinary", share: 0.6, moneyWeightTicksPerCurrency: 4, carAvailable: false, reducedMobility: false },
      { key: "reduced", share: 0.4, moneyWeightTicksPerCurrency: 4, carAvailable: false, reducedMobility: true },
    ],
    generalizedCost: (mode) => mode === "transit" ? 0 : null,
    submitCarTrip: () => assert.fail("no car is available"),
  });
}

test("MOB-05: a steep connector selects two feasible routes without dropping, duplicating or charging unboarded riders", () => {
  for (const reverse of [false, true]) {
    const { core, express, local } = mobilityGradeFixture();
    issueMixedMobilityTrip(core, reverse);
    const cohorts = core.mobility.passengers.snapshot().queues.flatMap((queue) => queue.cohorts);
    assert.deepEqual(cohorts.map((cohort) => [cohort.lineId, cohort.travelerWeight]), [
      [express.line, 24], [local.line, 16],
    ]);
    assert.equal(new Set(cohorts.map((cohort) => cohort.id)).size, 2);
    assert.ok(cohorts.every((cohort) => cohort.personTripId === "trip:1" && cohort.paidFare === undefined));
    assert.equal(core.mobility.snapshotState().decisions.at(-1)?.expectedWaitTicks, 18);
    const saved = serializeCore(core);
    const restored = hydrateCore(structuredClone(saved));
    assert.deepEqual(serializeCore(restored), saved);
    // The alternate route and distinct cohort IDs continue through the ordinary fleet and save path.
    core.step(15);
    restored.step(15);
    assert.deepEqual(serializeCore(restored), serializeCore(core));
  }
});

test("MOB-05: a steep-only approach leaves only the constrained group unmet", () => {
  const { core, express } = mobilityGradeFixture(true);
  issueMixedMobilityTrip(core);
  assert.deepEqual(core.mobility.snapshotState().decisions.map((d) => [d.mode, d.travelerWeight]),
    [["transit", 24], ["unmet", 16]]);
  assert.equal(core.mobility.passengers.totalWaitingWeight(), 24);
  assert.equal(core.mobility.passengers.snapshot().queues[0]?.lineId, express.line);
});

test("MOB-05: inspection agrees with the physical 8% boundary and stays read-only", () => {
  const { core, express, local } = mobilityGradeFixture();
  const before = serializeCore(core);
  assert.match(inspectStopJourney(core, express.origin, express.destination).join(" "), /Board Express/);
  assert.match(inspectStopJourney(core, express.origin, express.destination, true).join(" "), /No low-gradient street connection/);
  assert.match(inspectStopJourney(core, local.origin, local.destination, true).join(" "), /Board Local/);
  assert.match(inspectStopJourney(core, local.destination, local.origin, true).join(" "), /station interiors/);
  assert.match(inspectCell(core, 2, 1).lines.join(" "), /Low-gradient approaches: 0 of 1/);
  assert.match(inspectCell(core, 2, 3).lines.join(" "), /Low-gradient approaches: 1 of 1/);
  assert.deepEqual(serializeCore(core), before);
});

test("MOB-05: only a street transfer crosses a graded connector; cache separates both route profiles", () => {
  const { roadGraph, transit, treasury } = corridor();
  const a = stop(transit, treasury, 2);
  const firstTransfer = stop(transit, treasury, 6);
  const secondTransfer = transit.placeStop("surface_stop", 6, 5, treasury).id;
  const b = stop(transit, treasury, 10);
  assert.ok(secondTransfer);
  transit.setApproachGradeReader((station) => station.x === 6 && station.y === 3 ? 0.1 : 0);
  const red = transit.createLine("bus", "Red");
  const blue = transit.createLine("bus", "Blue");
  assert.ok(transit.setLineStops(red, [a, firstTransfer]).ok);
  assert.ok(transit.setLineStops(blue, [secondTransfer, b]).ok);
  assert.ok(transit.setEnabled(red, true));
  assert.ok(transit.setEnabled(blue, true));
  const graph = new MultimodalRoutingGraph();
  assert.ok(graph.rebuild(roadGraph, transit, () => 15));
  const planner = new JourneyPlanner();
  const unrestricted = { mode: "transit" as const };
  const constrained = { mode: "transit" as const, lowGradientStopApproaches: true };
  const from = "n:2,4", to = "n:10,4";
  assert.equal(planner.plan(graph, from, to, unrestricted)?.transfers, 1);
  assert.equal(planner.plan(graph, from, to, constrained), null);
  assert.equal(planner.plan(graph, from, to, unrestricted)?.transfers, 1);
  assert.equal(planner.plan(graph, from, to, constrained), null);
  assert.equal(planner.diagnostics.cacheHits, 2);
  assert.ok(transit.setLineStops(blue, [firstTransfer, b]).ok);
  assert.ok(graph.rebuild(roadGraph, transit, () => 15));
  assert.equal(planner.plan(graph, from, to, constrained)?.transfers, 1);
  assert.ok(transit.setLineStops(blue, [secondTransfer, b]).ok);
  assert.ok(graph.rebuild(roadGraph, transit, () => 15));
  assert.equal(planner.plan(graph, from, to, constrained), null);
  transit.setApproachGradeReader(() => 0);
  assert.ok(graph.rebuild(roadGraph, transit, () => 15));
  assert.equal(planner.plan(graph, from, to, constrained)?.transfers, 1);
});

test("MOB-05: two itineraries sharing one boarding queue retain both IDs and charge the exact fare once", () => {
  const width = 16;
  const terrain = new TerrainGrid(width, 7, Array.from({ length: width * 7 }, (_, index) => ({
    elevation: index === width + 13 ? 0.53 : 0.5,
    water: false, buildable: true, biome: "grass",
  })));
  const core = new SimulationCore({ terrain, seed: 106, startingFunds: 1_000_000 });
  assert.ok(core.buildRoad(Array.from({ length: 14 }, (_, n) => ({ x: n + 1, y: 2 })), "local").ok);
  assert.ok(core.placeTransitDepot("rail_yard", 7, 3).ok);
  const origin = core.transit.placeStop("metro_station", 2, 1, core.treasury).id;
  const steepExit = core.transit.placeStop("metro_station", 13, 1, core.treasury).id;
  const levelExit = core.transit.placeStop("metro_station", 13, 3, core.treasury).id;
  assert.ok(origin && steepExit && levelExit);
  const line = core.transit.createLine("metro", "Harbor");
  assert.ok(core.transit.setLineStops(line, [origin, steepExit, levelExit]).ok);
  assert.equal(core.transit.setFare(line, 3), 3);
  core.mobility.operations.setFleetLimit(line, 1);
  assert.equal(core.transit.setEnabled(line, true), true);
  issueMixedMobilityTrip(core);
  const { queues } = core.mobility.passengers.snapshot();
  assert.equal(queues.length, 1);
  const queue = queues[0];
  assert.ok(queue);
  assert.deepEqual([queue.stopId, queue.lineId, queue.directionKey], [origin, line, "forward"]);
  assert.equal(new Set(queue.cohorts.map((cohort) => cohort.id)).size, 2);
  assert.deepEqual(
    queue.cohorts.map((cohort) => [cohort.alightingStopId, cohort.travelerWeight]).sort(),
    [[steepExit, 24], [levelExit, 16]],
  );
  assert.equal(core.mobility.operations.snapshotLine(line).fareRevenue, 0);
  const restored = hydrateCore(structuredClone(serializeCore(core)));
  for (const city of [core, restored]) {
    city.step(15);
    const boarded = city.mobility.operations.snapshotLine(line);
    assert.equal(boarded.boardings, 40);
    assert.equal(boarded.fareRevenue, 120);
    assert.equal(city.mobility.passengers.totalWaitingWeight(), 0);
  }
  assert.deepEqual(serializeCore(restored), serializeCore(core));
});

test("MOB-07: simultaneous buses share one platform budget; FIFO, fare, and save continuation hold", () => {
  const core = new SimulationCore({ terrain: terrain(16, 7), seed:124, startingFunds:1e6 });
  assert.ok(core.buildRoad(Array.from({length:14},(_,n)=>({x:n+1,y:2})),"local").ok);
  assert.ok(core.placeTransitDepot("bus_depot",7,3).ok);
  const a=core.transit.placeStop("surface_stop",2,1,core.treasury).id;
  const b=core.transit.placeStop("surface_stop",13,1,core.treasury).id;
  assert.ok(a&&b);
  const lines=Array.from({length:3},(_,i)=>{
    const lineId=core.transit.createLine("bus",String(i+1));
    assert.ok(core.transit.setLineStops(lineId,[a,b]).ok);
    core.mobility.operations.setFleetLimit(lineId,1);
    core.transit.setFare(lineId,i+2);
    assert.ok(core.transit.setEnabled(lineId,true));
    for(const [j,travelerWeight] of (i===2?[25,35]:[60]).entries())
      assert.ok(core.mobility.passengers.enqueue(a,lineId,"forward",{
        id:`test:${i}:${j}`,personTripId:`sample:${i}:${j}`,travelerWeight,lineId,
        directionKey:"forward",boardingStopId:a,alightingStopId:b,
        destinationRoadNodeId:"n:13,2",enqueuedTick:0,transferLegs:[],
      }));
    return lineId;
  });
  const accounting=(city:SimulationCore)=>lines.map(line=>{
    const {boardings,fareRevenue}=city.mobility.operations.snapshotLine(line);
    return [boardings,fareRevenue];
  });
  core.step(1);
  assert.deepEqual(accounting(core),[[60,120],[60,180],[20,80]]);
  assert.deepEqual(core.mobility.passengers.snapshot().queues.flatMap(q=>q.cohorts.map(c=>[c.id,c.travelerWeight])),
    [["test:2:0",5],["test:2:1",35]]);
  assert.match(inspectCell(core,2,1).lines.join(" "),/140 passengers per tick/);
  const restored=hydrateCore(structuredClone(serializeCore(core)));
  core.step(1); restored.step(1);
  assert.deepEqual(accounting(core),[[60,120],[60,180],[60,240]]);
  assert.equal(core.mobility.passengers.totalWaitingWeight(),0);
  assert.deepEqual(serializeCore(restored),serializeCore(core));
});


test("MOB-08 intermodal interchange requires directional ride edges and a real shared access node", () => {
  const { treasury, roadGraph, transit } = corridor();
  const busStart = stop(transit, treasury, 2);
  const busHub = stop(transit, treasury, 6);
  const metroHub = transit.placeStop("metro_station", 6, 5, treasury).id!;
  const metroEnd = transit.placeStop("metro_station", 10, 5, treasury).id!;
  const bus = transit.createLine("bus", "Feeder");
  const metro = transit.createLine("metro", "Rapid");
  transit.setLineStops(bus, [busStart, busHub]);
  transit.setLineStops(metro, [metroHub, metroEnd]);
  transit.setEnabled(bus, true);
  transit.setEnabled(metro, true);
  const graph = new MultimodalRoutingGraph();
  graph.rebuild(roadGraph, transit, (line, from) => line === metro && from === metroEnd ? Infinity : 20);
  assert.equal(typeof graph.intermodalTransfersAt, "function", "the graph exposes a directional transfer preview");
  const forward = graph.intermodalTransfersAt(busHub);
  assert.equal(forward.length, 1);
  assert.deepEqual(forward.map((x) => [x.fromLineId, x.toLineId, x.toStopId, x.walkTicks]), [[bus, metro, metroHub, 16]]);
  assert.deepEqual(graph.intermodalTransfersAt(metroHub), [], "the reverse train ride is unavailable");
  transit.setEnabled(metro, false);
  graph.rebuild(roadGraph, transit, () => 20);
  assert.deepEqual(graph.intermodalTransfersAt(busHub), [], "a disabled line provides no onward leg");
});
