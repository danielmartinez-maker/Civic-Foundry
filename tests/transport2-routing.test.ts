import assert from "node:assert/strict";
import test, { describe } from "node:test";
import { ROAD_DEFINITIONS } from "../src/data/roads.ts";
import { type Building } from "../src/simulation/buildings/BuildingSystem.ts";
import { LegacySimulationCore } from "../src/simulation/core/LegacySimulationCore.ts";
import { SimulationCore } from "../src/simulation/core/SimulationCore.ts";
import {
  type MobilityPersonTrip,
  MobilityScheduler,
} from "../src/simulation/mobility/MobilityScheduler.ts";
import {
  IntersectionControlSystem,
  IntersectionSystem,
  MovementAwareIntersectionAdapter,
} from "../src/simulation/traffic/IntersectionSystem.ts";
import { PathfindingSystem } from "../src/simulation/traffic/PathfindingSystem.ts";
import {
  type TransportationEdge,
  TransportationGraph,
} from "../src/simulation/traffic/TransportationGraph.ts";
import { TripGenerationSystem } from "../src/simulation/traffic/TripGenerationSystem.ts";
import { TransitNetworkSystem } from "../src/simulation/transit/TransitNetworkSystem.ts";
import { buildLaneGroups } from "../src/simulation/transportation/LaneGroupBuilder.ts";
import { LegacyRoadNetworkAdapter } from "../src/simulation/transportation/LegacyRoadNetworkAdapter.ts";
import { LegacyTransportationGraphAdapter } from "../src/simulation/transportation/LegacyTransportationGraphAdapter.ts";
import {
  DynamicRoutingSystem,
  GeneralizedTravelCostSystem,
  MovementAwarePathfindingSystem,
} from "../src/simulation/transportation/MovementAwarePathfindingSystem.ts";
import {
  buildRoutingTopology,
  type RoutingArc,
  type RoutingState,
  routingStateKey,
  type RoutingTopology,
} from "../src/simulation/transportation/RoutingTopology.ts";
import {
  crashSeverityForIncident,
  deriveParkingFacilities,
  MANAGED_PARKING_PREFIX,
  ParkingAuthoritySystem,
  Transportation3RRuntime,
  TransportationIncidentSystem,
  transportationWeatherWetness,
  TransportNetworkStore,
  validateTransportAuthority,
} from "../src/simulation/transportation/TransportNetworkStore.ts";
import {
  ALL_VEHICLE_PERMISSIONS,
  hasPermission,
  intersectPermissions,
  type Lane,
  LEGACY_LANE_COUNT,
  permissionMask,
  ROAD_CLASSES,
  type TransportNetworkAuthority,
  type TransportNetworkSnapshot,
  VEHICLE_PERMISSION,
} from "../src/simulation/transportation/TransportNetworkTypes.ts";
import {
  buildTurnMovements,
  movementEffectivePermissions,
} from "../src/simulation/transportation/TurnMovementBuilder.ts";
import { TreasurySystem } from "../src/simulation/treasury/TreasurySystem.ts";
import { type RoadCell, RoadSystem } from "../src/world/roads/RoadSystem.ts";
import {
  type TerrainCell,
  TerrainGrid,
} from "../src/world/terrain/TerrainGrid.ts";

function flatTerrain(width = 10, height = 10): TerrainGrid {
  const cells: TerrainCell[] = Array.from({ length: width * height }, () => ({
    elevation: 0.5,
    water: false,
    buildable: true,
    biome: "grass" as const,
  }));
  return new TerrainGrid(width, height, cells);
}

function carriageway(
  authority: TransportNetworkAuthority,
  from: string,
  to: string,
): string {
  const match = authority.carriageways.find(
    (item) => item.fromJunctionId === from && item.toJunctionId === to,
  );
  assert.ok(match, `missing carriageway ${from} -> ${to}`);
  return match.id;
}

describe("traffic-routing", () => {
  function flatTerrain(width = 16, height = 12): TerrainGrid {
    const cells: TerrainCell[] = Array.from({ length: width * height }, () => ({
      elevation: 0.5,
      water: false,
      buildable: true,
      biome: "grass" as const,
    }));
    return new TerrainGrid(width, height, cells);
  }

  function makeGraph(): {
    graph: TransportationGraph;
    roads: RoadSystem;
    treasury: TreasurySystem;
  } {
    const terrain = flatTerrain();
    const treasury = new TreasurySystem(100_000);
    const roads = new RoadSystem(terrain);
    // Two routes from (2,5) to (6,5): direct local corridor and a collector detour.
    roads.placePath(
      [
        { x: 2, y: 5 },
        { x: 3, y: 5 },
        { x: 4, y: 5 },
        { x: 5, y: 5 },
        { x: 6, y: 5 },
      ],
      "local",
      treasury,
    );
    roads.placePath(
      [
        { x: 2, y: 4 },
        { x: 3, y: 4 },
        { x: 4, y: 4 },
        { x: 5, y: 4 },
        { x: 6, y: 4 },
        { x: 2, y: 5 },
        { x: 6, y: 5 },
      ],
      "collector",
      treasury,
    );
    const graph = new TransportationGraph();
    graph.rebuildIfNeeded(roads);
    return { graph, roads, treasury };
  }

  test("A* finds deterministic free-flow route and returns null when unreachable", () => {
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

  test("A* generalized cost can prefer a longer but lower-cost route", () => {
    const { graph } = makeGraph();
    const pathfinding = new PathfindingSystem();
    const start = graph.findNodeAt(2, 5)!;
    const end = graph.findNodeAt(6, 5)!;
    const localPenalty = (edge: TransportationEdge): number =>
      edge.roadType === "local" ? 100 : edge.freeFlowTicks;
    const route = pathfinding.findRoute(graph, start.id, end.id, {
      edgeCost: localPenalty,
      costKey: "avoid-local",
    });
    assert.ok(route);
    assert.ok(
      route.edgeIds.some((id) => graph.getEdge(id)?.roadType === "collector"),
    );
    assert.ok(
      route.edgeIds.every(
        (id) =>
          graph.getEdge(id)?.roadType !== "local" ||
          id.includes("n:2,5>n:2,4") ||
          id.includes("n:6,4>n:6,5"),
      ),
    );
  });

  test("pathfinding caches revision-stable routes and invalidates after graph rebuild", () => {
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

  function building(
    id: string,
    x: number,
    y: number,
    zone: Building["zone"],
  ): Building {
    return {
      id,
      lotId: `lot:${id}`,
      x,
      y,
      zone,
      definitionId: `${zone}_fixture`,
      status: "occupied",
      constructionStartedTick: 0,
      completionTick: 0,
    };
  }

  test("trip generation deterministically derives commute and shopping cohorts from occupied buildings", () => {
    const generator = new TripGenerationSystem(77);
    const buildings = [
      building("home-a", 2, 2, "residential"),
      building("home-b", 3, 2, "residential"),
      building("shop-a", 7, 2, "commercial"),
      building("job-a", 8, 2, "industrial"),
    ];
    const first = generator.generate(500, buildings, 14, 7);
    const secondGenerator = new TripGenerationSystem(77);
    const second = secondGenerator.generate(500, buildings, 14, 7);
    assert.deepEqual(first, second);
    assert.ok(
      first.some(
        (trip) =>
          trip.purpose === "commute" && trip.destinationBuildingId === "job-a",
      ),
    );
    assert.ok(
      first.some(
        (trip) =>
          trip.purpose === "shopping" &&
          trip.destinationBuildingId === "shop-a",
      ),
    );
    assert.ok(
      first.every(
        (trip) => trip.travelerWeight > 0 && trip.departureTick === 500,
      ),
    );
    assert.ok(first.every((trip) => trip.originBuildingId.startsWith("home-")));
  });

  test("intersection queues are FIFO and bounded by deterministic service capacity", () => {
    const { graph } = makeGraph();
    const intersections = new IntersectionSystem();
    const node = graph.findNodeAt(2, 5)!;
    const incoming = graph.outgoingEdges(node.id)[0]!;
    intersections.enqueue(node.id, incoming.id, {
      vehicleId: "v1",
      travelerWeight: 4,
      queuedTick: 10,
    });
    intersections.enqueue(node.id, incoming.id, {
      vehicleId: "v2",
      travelerWeight: 4,
      queuedTick: 11,
    });
    intersections.enqueue(node.id, incoming.id, {
      vehicleId: "v3",
      travelerWeight: 1,
      queuedTick: 12,
    });
    const released = intersections.stepNode(graph, node.id);
    assert.deepEqual(released, ["v1"]);
    assert.equal(intersections.queueLength(node.id), 2);
    intersections.removeVehicle("v1");
    intersections.removeVehicle("v2");
    assert.equal(intersections.queueLength(node.id), 1);
    assert.deepEqual(intersections.stepNode(graph, node.id), ["v3"]);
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
        routeCar: (_trip, start, end) =>
          pathfinding.findRoute(graph, start, end),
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
        routeCar: (_trip, start, end) =>
          pathfinding.findRoute(graph, start, end),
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
});

describe("transport-graph", () => {
  function flatTerrain(width = 14, height = 10): TerrainGrid {
    const cells: TerrainCell[] = Array.from({ length: width * height }, () => ({
      elevation: 0.5,
      water: false,
      buildable: true,
      biome: "grass" as const,
    }));
    return new TerrainGrid(width, height, cells);
  }

  test("road hierarchy has increasing capacity and speed with higher construction cost", () => {
    assert.ok(
      ROAD_DEFINITIONS.collector.weightedVehicleCapacityPerMinute >
        ROAD_DEFINITIONS.local.weightedVehicleCapacityPerMinute,
    );
    assert.ok(
      ROAD_DEFINITIONS.arterial.weightedVehicleCapacityPerMinute >
        ROAD_DEFINITIONS.collector.weightedVehicleCapacityPerMinute,
    );
    assert.ok(
      ROAD_DEFINITIONS.collector.freeFlowSpeedCellsPerSecond >
        ROAD_DEFINITIONS.local.freeFlowSpeedCellsPerSecond,
    );
    assert.ok(
      ROAD_DEFINITIONS.arterial.freeFlowSpeedCellsPerSecond >
        ROAD_DEFINITIONS.collector.freeFlowSpeedCellsPerSecond,
    );
    assert.ok(
      ROAD_DEFINITIONS.arterial.constructionCostPerCell >
        ROAD_DEFINITIONS.local.constructionCostPerCell,
    );
  });

  test("new road path may cross an existing road cell and only charges new cells", () => {
    const terrain = flatTerrain();
    const treasury = new TreasurySystem(10_000);
    const roads = new RoadSystem(terrain);
    assert.equal(
      roads.placePath(
        [
          { x: 4, y: 5 },
          { x: 5, y: 5 },
          { x: 6, y: 5 },
        ],
        "local",
        treasury,
      ).ok,
      true,
    );
    const before = treasury.balance;
    const crossing = roads.placePath(
      [
        { x: 5, y: 4 },
        { x: 5, y: 5 },
        { x: 5, y: 6 },
      ],
      "collector",
      treasury,
    );
    assert.equal(crossing.ok, true);
    assert.equal(
      crossing.cost,
      ROAD_DEFINITIONS.collector.constructionCostPerCell * 2,
    );
    assert.equal(before - treasury.balance, crossing.cost);
    assert.equal(roads.list().length, 5);
  });

  test("transportation graph derives deterministic road nodes and bidirectional edges", () => {
    const terrain = flatTerrain();
    const treasury = new TreasurySystem(10_000);
    const roads = new RoadSystem(terrain);
    roads.placePath(
      [
        { x: 2, y: 5 },
        { x: 3, y: 5 },
        { x: 4, y: 5 },
      ],
      "local",
      treasury,
    );
    const graph = new TransportationGraph();
    assert.equal(graph.rebuildIfNeeded(roads), true);
    assert.equal(graph.nodes.length, 3);
    assert.equal(graph.edges.length, 4);
    assert.ok(graph.findNodeAt(2, 5));
    const revision = graph.revision;
    assert.equal(graph.rebuildIfNeeded(roads), false);
    assert.equal(graph.revision, revision);
    roads.remove(3, 5);
    assert.equal(graph.rebuildIfNeeded(roads), true);
    assert.equal(graph.edges.length, 0);
  });
});

describe("transport2-compatibility", () => {
  function flatTerrain(width = 12, height = 12): TerrainGrid {
    const cells: TerrainCell[] = Array.from({ length: width * height }, () => ({
      elevation: 0.5,
      water: false,
      buildable: true,
      biome: "grass" as const,
    }));
    return new TerrainGrid(width, height, cells);
  }

  function roads(cells: readonly RoadCell[], revision = 11): RoadSystem {
    const system = new RoadSystem(flatTerrain());
    system.restore(cells, revision);
    return system;
  }

  function parity(
    roadSystem: RoadSystem,
    startNodeId: string,
    endNodeId: string,
  ): Readonly<{ direct: TransportationGraph; projected: TransportationGraph }> {
    const direct = new TransportationGraph();
    assert.equal(direct.rebuildIfNeeded(roadSystem), true);

    const legacyProjection =
      new LegacyRoadNetworkAdapter().projectAuthorityIfNeeded(roadSystem);
    const projection = new LegacyTransportationGraphAdapter().project(
      legacyProjection,
    );
    const projected = new TransportationGraph();
    assert.equal(projected.loadProjection(projection), true);
    assert.equal(
      projected.loadProjection(projection),
      false,
      "identical compatibility projection must be a no-op",
    );

    assert.deepEqual(projected.nodes, direct.nodes);
    assert.deepEqual(projected.edges, direct.edges);
    assert.equal(projected.sourceRoadRevision, direct.sourceRoadRevision);

    const directRoute = new PathfindingSystem().findRoute(
      direct,
      startNodeId,
      endNodeId,
    );
    const projectedRoute = new PathfindingSystem().findRoute(
      projected,
      startNodeId,
      endNodeId,
    );
    assert.deepEqual(projectedRoute, directRoute);
    return { direct, projected };
  }

  test("local-road 3R compatibility projection is field-for-field identical to V7 graph", () => {
    parity(
      roads([
        { x: 1, y: 1, type: "local" },
        { x: 2, y: 1, type: "local" },
        { x: 3, y: 1, type: "local" },
        { x: 4, y: 1, type: "local" },
      ]),
      "n:1,1",
      "n:4,1",
    );
  });

  test("isolated legacy road cell remains a valid V7-compatible isolated node", () => {
    const { direct, projected } = parity(
      roads([{ x: 8, y: 8, type: "arterial" }], 14),
      "n:8,8",
      "n:8,8",
    );
    assert.deepEqual(direct.nodes, [
      { id: "n:8,8", x: 8, y: 8, roadType: "arterial" },
    ]);
    assert.deepEqual(projected.nodes, direct.nodes);
    assert.deepEqual(projected.edges, []);
  });

  test("mixed local collector arterial projection preserves source-cell directional edge semantics", () => {
    const { direct } = parity(
      roads(
        [
          { x: 2, y: 2, type: "local" },
          { x: 3, y: 2, type: "collector" },
          { x: 4, y: 2, type: "arterial" },
          { x: 5, y: 2, type: "local" },
        ],
        12,
      ),
      "n:2,2",
      "n:5,2",
    );

    const forward = direct.getEdge("e:n:2,2>n:3,2");
    const reverse = direct.getEdge("e:n:3,2>n:2,2");
    assert.ok(forward && reverse);
    assert.equal(forward.roadType, "local");
    assert.equal(forward.capacityPerMinute, 60);
    assert.equal(reverse.roadType, "collector");
    assert.equal(reverse.capacityPerMinute, 120);
  });

  test("four-way intersection projection preserves every V7 node edge and route choice", () => {
    parity(
      roads(
        [
          { x: 5, y: 4, type: "collector" },
          { x: 4, y: 5, type: "local" },
          { x: 5, y: 5, type: "arterial" },
          { x: 6, y: 5, type: "collector" },
          { x: 5, y: 6, type: "local" },
        ],
        13,
      ),
      "n:5,4",
      "n:6,5",
    );
  });

  test("V7 compatibility capacity reconstruction does not enumerate turn movements", () => {
    const source = new LegacyRoadNetworkAdapter().projectAuthorityIfNeeded(
      roads(
        [
          { x: 5, y: 4, type: "collector" },
          { x: 4, y: 5, type: "local" },
          { x: 5, y: 5, type: "arterial" },
          { x: 6, y: 5, type: "collector" },
          { x: 5, y: 6, type: "local" },
        ],
        15,
      ),
    );
    let movementIterations = 0;
    const movements = new Proxy([...source.authority.movements], {
      get(target, property, receiver) {
        if (property === Symbol.iterator) movementIterations += 1;
        return Reflect.get(target, property, receiver);
      },
    });

    const projection = new LegacyTransportationGraphAdapter().project({
      ...source,
      authority: { ...source.authority, movements },
    });

    assert.ok(projection.edges.length > 0);
    assert.equal(
      movementIterations,
      0,
      "V7 graph capacity depends on lanes, not movement enumeration",
    );
  });

  test("road removal rebuilds both graphs to the same surviving topology and revision source", () => {
    const roadSystem = roads(
      [
        { x: 1, y: 7, type: "arterial" },
        { x: 2, y: 7, type: "arterial" },
        { x: 3, y: 7, type: "collector" },
        { x: 4, y: 7, type: "local" },
      ],
      20,
    );

    parity(roadSystem, "n:1,7", "n:4,7");
    assert.ok(roadSystem.remove(4, 7));
    const { direct, projected } = parity(roadSystem, "n:1,7", "n:3,7");
    assert.equal(direct.getNode("n:4,7"), undefined);
    assert.equal(projected.getNode("n:4,7"), undefined);
    assert.equal(direct.sourceRoadRevision, 21);
    assert.equal(projected.sourceRoadRevision, 21);
  });

  // Folded from transport3r-production-cutover.test.ts: block-scoped so its helpers stay local.
  {
    function flat(width = 9, height = 9): TerrainGrid {
      const cells: TerrainCell[] = Array.from(
        { length: width * height },
        () => ({
          elevation: 0.5,
          water: false,
          buildable: true,
          biome: "grass",
        }),
      );
      return new TerrainGrid(width, height, cells);
    }

    test("production SimulationCore cuts intersection authority over while legacy remains an oracle", () => {
      const core = new SimulationCore({
        terrain: flat(),
        startingFunds: 1_000_000,
      });
      const legacy = new LegacySimulationCore({
        terrain: flat(),
        startingFunds: 1_000_000,
      });

      assert.ok(core.intersections instanceof MovementAwareIntersectionAdapter);
      assert.equal(
        legacy.intersections instanceof MovementAwareIntersectionAdapter,
        false,
      );
      assert.ok(core.transportation3R);
    });

    test("production legacy-shaped intersection facade and 3R movement queues are the same live authority", () => {
      const core = new SimulationCore({
        terrain: flat(),
        startingFunds: 1_000_000,
      });
      assert.equal(
        core.buildRoad(
          [
            { x: 2, y: 4 },
            { x: 3, y: 4 },
            { x: 4, y: 4 },
            { x: 5, y: 4 },
            { x: 6, y: 4 },
          ],
          "local",
        ).ok,
        true,
      );
      assert.equal(
        core.buildRoad(
          [
            { x: 4, y: 2 },
            { x: 4, y: 3 },
            { x: 4, y: 4 },
            { x: 4, y: 5 },
            { x: 4, y: 6 },
          ],
          "local",
        ).ok,
        true,
      );
      core.transportation3R.refreshNetwork(
        core.roads,
        core.transportationGraph,
      );

      const movement = core.transportation3R
        .networkSnapshot()
        .movements.find(
          (candidate) => candidate.allowed && candidate.turnKind === "through",
        );
      assert.ok(movement);
      const nodeId = core.transportation3R.legacyNodeIdForJunction(
        movement.junctionId,
      );
      const incomingEdgeId = core.transportation3R.legacyEdgeIdForCarriageway(
        movement.fromCarriagewayId,
      );
      const outgoingEdgeId = core.transportation3R.legacyEdgeIdForCarriageway(
        movement.toCarriagewayId,
      );
      assert.ok(nodeId && incomingEdgeId && outgoingEdgeId);

      core.intersections.enqueue(
        nodeId,
        incomingEdgeId,
        {
          vehicleId: "vehicle:cutover",
          travelerWeight: 1,
          queuedTick: 10,
        },
        outgoingEdgeId,
      );

      assert.equal(
        core.transportation3R.intersections.queueLength(movement.junctionId),
        1,
      );
      assert.equal(core.intersections.queueLength(nodeId), 1);
      const legacyProjection = core.intersections.snapshot();
      assert.equal(
        legacyProjection[nodeId]?.[0]?.entries[0]?.vehicleId,
        "vehicle:cutover",
      );
    });
  }
});

describe("transport2-lane-groups", () => {
  function flatTerrain(width = 10, height = 10): TerrainGrid {
    const cells: TerrainCell[] = Array.from({ length: width * height }, () => ({
      elevation: 0.5,
      water: false,
      buildable: true,
      biome: "grass" as const,
    }));
    return new TerrainGrid(width, height, cells);
  }

  function straightAuthority(
    type: "local" | "collector" | "arterial",
  ): TransportNetworkAuthority {
    const roads = new RoadSystem(flatTerrain());
    roads.restore(
      [
        { x: 2, y: 4, type },
        { x: 3, y: 4, type },
        { x: 4, y: 4, type },
      ],
      1,
    );
    return new LegacyRoadNetworkAdapter().projectAuthorityIfNeeded(roads)
      .authority;
  }

  function inboundCarriageway(authority: TransportNetworkAuthority) {
    const item = authority.carriageways.find(
      (carriageway) =>
        carriageway.fromJunctionId === "j:legacy:2,4" &&
        carriageway.toJunctionId === "j:legacy:3,4",
    );
    assert.ok(item);
    return item;
  }

  test("legacy lane groups conserve aggregate local collector and arterial capacity", () => {
    const cases = [
      ["local", 60],
      ["collector", 120],
      ["arterial", 240],
    ] as const;
    for (const [roadType, expectedCapacity] of cases) {
      const authority = straightAuthority(roadType);
      const carriageway = inboundCarriageway(authority);
      const groups = buildLaneGroups(authority).filter(
        (group) => group.carriagewayId === carriageway.id,
      );
      assert.equal(groups.length, 1);
      assert.deepEqual(groups[0]?.laneIds, carriageway.laneIds);
      assert.equal(groups[0]?.capacityPerMinute, expectedCapacity);
    }
  });

  test("closed parking and shoulder lanes never contribute normal travel capacity", () => {
    const base = straightAuthority("arterial");
    const carriageway = inboundCarriageway(base);
    const laneIds = carriageway.laneIds;
    const extraParking: Lane = {
      ...base.lanes.find((lane) => lane.id === laneIds[0])!,
      id: `${carriageway.id}:parking`,
      ordinal: 3,
      kind: "parking",
      baseCapacityPerMinute: 999,
    };
    const extraShoulder: Lane = {
      ...base.lanes.find((lane) => lane.id === laneIds[0])!,
      id: `${carriageway.id}:shoulder`,
      ordinal: 4,
      kind: "shoulder",
      baseCapacityPerMinute: 999,
    };
    const authority: TransportNetworkAuthority = {
      ...base,
      carriageways: base.carriageways.map((item) =>
        item.id === carriageway.id
          ? {
              ...item,
              laneIds: [...item.laneIds, extraParking.id, extraShoulder.id],
            }
          : item,
      ),
      lanes: [
        ...base.lanes.map((lane) =>
          lane.id === laneIds[2]
            ? { ...lane, operatingState: "closed" as const }
            : lane,
        ),
        extraParking,
        extraShoulder,
      ],
    };
    const groups = buildLaneGroups(authority).filter(
      (group) => group.carriagewayId === carriageway.id,
    );
    assert.equal(
      groups.reduce((sum, group) => sum + group.capacityPerMinute, 0),
      160,
    );
    assert.equal(
      groups.flatMap((group) => group.laneIds).includes(laneIds[2]!),
      false,
    );
    assert.equal(
      groups.flatMap((group) => group.laneIds).includes(extraParking.id),
      false,
    );
    assert.equal(
      groups.flatMap((group) => group.laneIds).includes(extraShoulder.id),
      false,
    );
  });

  test("different downstream movement sets keep adjacent lanes in separate groups", () => {
    const base = straightAuthority("collector");
    const carriageway = inboundCarriageway(base);
    assert.equal(carriageway.laneIds.length, 2);
    const movement = base.movements.find(
      (item) => item.fromCarriagewayId === carriageway.id,
    );
    assert.ok(movement);
    const authority: TransportNetworkAuthority = {
      ...base,
      movements: base.movements.map((item) =>
        item.id === movement.id
          ? { ...item, fromLaneIds: [carriageway.laneIds[0]!] }
          : item,
      ),
    };
    const groups = buildLaneGroups(authority).filter(
      (group) => group.carriagewayId === carriageway.id,
    );
    assert.equal(groups.length, 2);
    assert.deepEqual(
      groups.map((group) => group.laneIds),
      [[carriageway.laneIds[0]!], [carriageway.laneIds[1]!]],
    );
    assert.notDeepEqual(groups[0]?.movementIds, groups[1]?.movementIds);
  });

  test("lane group IDs and output order are deterministic under shuffled authority arrays", () => {
    const authority = straightAuthority("arterial");
    const shuffled: TransportNetworkAuthority = {
      junctions: [...authority.junctions].reverse(),
      segments: [...authority.segments].reverse(),
      carriageways: [...authority.carriageways].reverse(),
      lanes: [...authority.lanes].reverse(),
      movements: [...authority.movements].reverse(),
    };
    assert.equal(
      JSON.stringify(buildLaneGroups(authority)),
      JSON.stringify(buildLaneGroups(shuffled)),
    );
  });
});

describe("transport2-legacy-projection", () => {
  function flatTerrain(width = 12, height = 12): TerrainGrid {
    const cells: TerrainCell[] = Array.from({ length: width * height }, () => ({
      elevation: 0.5,
      water: false,
      buildable: true,
      biome: "grass" as const,
    }));
    return new TerrainGrid(width, height, cells);
  }

  function laneCapacityFor(
    projected: ReturnType<LegacyRoadNetworkAdapter["projectIfNeeded"]>,
    carriagewayId: string,
  ): number {
    return projected.physical.lanes
      .filter((lane) => lane.carriagewayId === carriagewayId)
      .reduce((sum, lane) => sum + lane.baseCapacityPerMinute, 0);
  }

  test("legacy projection creates stable junction, segment, carriageway, and lane identities", () => {
    const roads = new RoadSystem(flatTerrain());
    roads.restore(
      [
        { x: 2, y: 5, type: "local" },
        { x: 3, y: 5, type: "local" },
        { x: 4, y: 5, type: "local" },
      ],
      7,
    );

    const projected = new LegacyRoadNetworkAdapter().projectIfNeeded(roads);
    assert.deepEqual(
      projected.physical.junctions.map((item) => item.id),
      ["j:legacy:2,5", "j:legacy:3,5", "j:legacy:4,5"],
    );
    assert.deepEqual(
      projected.physical.segments.map((item) => item.id),
      ["s:legacy:2,5>3,5", "s:legacy:3,5>4,5"],
    );
    assert.equal(projected.physical.carriageways.length, 4);
    assert.equal(projected.physical.lanes.length, 4);
    assert.equal(projected.sourceRoadRevision, 7);
  });

  test("legacy directional lane capacity exactly conserves existing aggregate capacity", () => {
    const roads = new RoadSystem(flatTerrain());
    roads.restore(
      [
        { x: 2, y: 5, type: "local" },
        { x: 3, y: 5, type: "collector" },
      ],
      3,
    );

    const projected = new LegacyRoadNetworkAdapter().projectIfNeeded(roads);
    const forward = projected.physical.carriageways.find(
      (item) =>
        item.fromJunctionId === "j:legacy:2,5" &&
        item.toJunctionId === "j:legacy:3,5",
    );
    const reverse = projected.physical.carriageways.find(
      (item) =>
        item.fromJunctionId === "j:legacy:3,5" &&
        item.toJunctionId === "j:legacy:2,5",
    );
    assert.ok(forward);
    assert.ok(reverse);
    assert.equal(forward.operatingClass, "local");
    assert.equal(reverse.operatingClass, "collector");
    assert.equal(forward.laneIds.length, 1);
    assert.equal(reverse.laneIds.length, 2);
    assert.equal(laneCapacityFor(projected, forward.id), 60);
    assert.equal(laneCapacityFor(projected, reverse.id), 120);
    assert.equal(projected.physical.segments[0]?.roadClass, "collector");
  });

  test("legacy projection preserves source-cell speed asymmetry", () => {
    const roads = new RoadSystem(flatTerrain());
    roads.restore(
      [
        { x: 5, y: 5, type: "collector" },
        { x: 6, y: 5, type: "arterial" },
      ],
      1,
    );
    const projected = new LegacyRoadNetworkAdapter().projectIfNeeded(roads);
    const forward = projected.physical.carriageways.find(
      (item) => item.fromJunctionId === "j:legacy:5,5",
    );
    const reverse = projected.physical.carriageways.find(
      (item) => item.fromJunctionId === "j:legacy:6,5",
    );
    assert.ok(forward);
    assert.ok(reverse);
    const forwardLanes = projected.physical.lanes.filter(
      (lane) => lane.carriagewayId === forward.id,
    );
    const reverseLanes = projected.physical.lanes.filter(
      (lane) => lane.carriagewayId === reverse.id,
    );
    assert.equal(forward.operatingClass, "collector");
    assert.equal(reverse.operatingClass, "arterial");
    assert.equal(forwardLanes[0]?.freeFlowSpeedKph, 90);
    assert.equal(reverseLanes[0]?.freeFlowSpeedKph, 144);
  });

  test("unchanged road revisions reuse the same projection and road removal invalidates it", () => {
    const roads = new RoadSystem(flatTerrain());
    roads.restore(
      [
        { x: 1, y: 1, type: "local" },
        { x: 2, y: 1, type: "local" },
        { x: 3, y: 1, type: "local" },
      ],
      10,
    );
    const adapter = new LegacyRoadNetworkAdapter();
    const first = adapter.projectIfNeeded(roads);
    const afterFirst = adapter.diagnostics;
    const second = adapter.projectIfNeeded(roads);
    assert.strictEqual(second, first);
    assert.deepEqual(adapter.diagnostics, afterFirst);

    roads.remove(2, 1);
    const rebuilt = adapter.projectIfNeeded(roads);
    assert.notStrictEqual(rebuilt, first);
    assert.equal(rebuilt.physical.segments.length, 0);
    assert.equal(adapter.diagnostics.builds, afterFirst.builds + 1);
  });
});

describe("transport2-network-store", () => {
  function baseAuthority(): TransportNetworkAuthority {
    return {
      junctions: [
        { id: "j:b", x: 1, y: 0 },
        { id: "j:a", x: 0, y: 0 },
        { id: "j:c", x: 2, y: 0 },
      ],
      segments: [
        {
          id: "s:b",
          roadClass: "local",
          geometryRef: "g:b",
          startJunctionId: "j:b",
          endJunctionId: "j:c",
          lengthMeters: 10,
          speedLimitKph: 30,
          condition: 1,
          accessPolicyId: "all",
          carriagewayIds: ["c:b"],
        },
        {
          id: "s:a",
          roadClass: "local",
          geometryRef: "g:a",
          startJunctionId: "j:a",
          endJunctionId: "j:b",
          lengthMeters: 10,
          speedLimitKph: 30,
          condition: 1,
          accessPolicyId: "all",
          carriagewayIds: ["c:a"],
        },
      ],
      carriageways: [
        {
          id: "c:b",
          segmentId: "s:b",
          direction: "forward",
          fromJunctionId: "j:b",
          toJunctionId: "j:c",
          operatingClass: "local",
          laneIds: ["l:b"],
        },
        {
          id: "c:a",
          segmentId: "s:a",
          direction: "forward",
          fromJunctionId: "j:a",
          toJunctionId: "j:b",
          operatingClass: "local",
          laneIds: ["l:a"],
        },
      ],
      lanes: [
        {
          id: "l:b",
          carriagewayId: "c:b",
          ordinal: 0,
          kind: "through",
          permissions: ALL_VEHICLE_PERMISSIONS,
          operatingState: "open",
          baseCapacityPerMinute: 60,
          freeFlowSpeedKph: 30,
        },
        {
          id: "l:a",
          carriagewayId: "c:a",
          ordinal: 0,
          kind: "through",
          permissions: ALL_VEHICLE_PERMISSIONS,
          operatingState: "open",
          baseCapacityPerMinute: 60,
          freeFlowSpeedKph: 30,
        },
      ],
      movements: [
        {
          id: "m:a",
          junctionId: "j:b",
          fromCarriagewayId: "c:a",
          toCarriagewayId: "c:b",
          fromLaneIds: ["l:a"],
          toLaneIds: ["l:b"],
          turnKind: "through",
          permissions: ALL_VEHICLE_PERMISSIONS,
          allowed: true,
          basePenaltyTicks: 0,
        },
      ],
    };
  }

  test("store canonicalizes snapshots and no-op mutations do not inflate topology revision", () => {
    const store = new TransportNetworkStore();
    assert.deepEqual(store.replaceAuthority(baseAuthority()), {
      ok: true,
      changed: true,
    });
    const first = store.snapshot();
    assert.deepEqual(
      first.junctions.map((item) => item.id),
      ["j:a", "j:b", "j:c"],
    );
    assert.deepEqual(
      first.segments.map((item) => item.id),
      ["s:a", "s:b"],
    );
    assert.deepEqual(
      first.carriageways.map((item) => item.id),
      ["c:a", "c:b"],
    );
    assert.deepEqual(
      first.lanes.map((item) => item.id),
      ["l:a", "l:b"],
    );
    const revision = first.topologyRevision;
    assert.deepEqual(store.setLaneOperatingState("l:a", "open"), {
      ok: true,
      changed: false,
    });
    assert.equal(store.snapshot().topologyRevision, revision);
    assert.deepEqual(store.replaceAuthority(baseAuthority()), {
      ok: true,
      changed: false,
    });
    assert.equal(store.snapshot().topologyRevision, revision);
  });

  test("invalid authoritative replacement is rejected atomically", () => {
    const store = new TransportNetworkStore();
    store.replaceAuthority(baseAuthority());
    const before = JSON.stringify(store.snapshot());
    const authority = baseAuthority();
    const invalid: TransportNetworkAuthority = {
      ...authority,
      lanes: authority.lanes.map((lane) =>
        lane.id === "l:a" ? { ...lane, carriagewayId: "missing" } : lane,
      ),
    };
    const result = store.replaceAuthority(invalid);
    assert.equal(result.ok, false);
    assert.equal(result.changed, false);
    assert.match(result.reason ?? "", /carriageway/i);
    assert.equal(JSON.stringify(store.snapshot()), before);
  });

  test("validator rejects duplicate lane ordinals and invalid movement lane ownership", () => {
    const duplicateOrdinal = baseAuthority();
    assert.throws(
      () =>
        validateTransportAuthority({
          ...duplicateOrdinal,
          lanes: [
            ...duplicateOrdinal.lanes,
            { ...duplicateOrdinal.lanes[0]!, id: "l:b2" },
          ],
          carriageways: duplicateOrdinal.carriageways.map((item) =>
            item.id === "c:b" ? { ...item, laneIds: ["l:b", "l:b2"] } : item,
          ),
        }),
      /ordinal/i,
    );

    const wrongMovementLane = baseAuthority();
    assert.throws(
      () =>
        validateTransportAuthority({
          ...wrongMovementLane,
          movements: [
            { ...wrongMovementLane.movements[0]!, fromLaneIds: ["l:b"] },
          ],
        }),
      /lane/i,
    );
  });

  test("validator rejects impossible movement geometry and invalid numeric capacity", () => {
    const wrongGeometry = baseAuthority();
    assert.throws(
      () =>
        validateTransportAuthority({
          ...wrongGeometry,
          movements: [{ ...wrongGeometry.movements[0]!, junctionId: "j:c" }],
        }),
      /junction|terminate|originate/i,
    );

    const invalidCapacity = baseAuthority();
    assert.throws(
      () =>
        validateTransportAuthority({
          ...invalidCapacity,
          lanes: invalidCapacity.lanes.map((lane) =>
            lane.id === "l:a" ? { ...lane, baseCapacityPerMinute: -1 } : lane,
          ),
        }),
      /capacity/i,
    );
  });

  test("topology mutations increment revision only on change and cost epoch is independent", () => {
    const store = new TransportNetworkStore();
    store.replaceAuthority(baseAuthority());
    const initialRevision = store.snapshot().topologyRevision;

    assert.deepEqual(store.setLaneOperatingState("l:a", "closed"), {
      ok: true,
      changed: true,
    });
    assert.equal(store.snapshot().topologyRevision, initialRevision + 1);
    assert.deepEqual(store.setLanePermissions("l:a", 1), {
      ok: true,
      changed: true,
    });
    assert.equal(store.snapshot().topologyRevision, initialRevision + 2);
    assert.deepEqual(store.setMovementAllowed("m:a", false), {
      ok: true,
      changed: true,
    });
    assert.equal(store.snapshot().topologyRevision, initialRevision + 3);
    assert.deepEqual(store.setMovementPermissions("m:a", 1), {
      ok: true,
      changed: true,
    });
    assert.equal(store.snapshot().topologyRevision, initialRevision + 4);

    const beforeEpochRevision = store.snapshot().topologyRevision;
    assert.equal(store.advanceCostEpoch(), 1);
    assert.equal(store.snapshot().costEpoch, 1);
    assert.equal(store.snapshot().topologyRevision, beforeEpochRevision);
  });

  test("snapshot restore preserves exact canonical bytes and revisions", () => {
    const original = new TransportNetworkStore();
    original.replaceAuthority(baseAuthority());
    original.setLaneOperatingState("l:a", "closed");
    original.advanceCostEpoch();
    const snapshot = original.snapshot();

    const restored = new TransportNetworkStore();
    restored.restore(snapshot);
    assert.equal(JSON.stringify(restored.snapshot()), JSON.stringify(snapshot));
  });

  // Folded from transport3r-runtime.test.ts: block-scoped so its helpers stay local.
  {
    function flat(width = 7, height = 5): TerrainGrid {
      const cells: TerrainCell[] = Array.from(
        { length: width * height },
        () => ({
          elevation: 0.5,
          water: false,
          buildable: true,
          biome: "grass",
        }),
      );
      return new TerrainGrid(width, height, cells);
    }

    function roadsWithDetour(): {
      roads: RoadSystem;
      graph: TransportationGraph;
    } {
      const roads = new RoadSystem(flat());
      const treasury = new TreasurySystem(100_000);
      assert.equal(
        roads.placePath(
          [
            { x: 1, y: 2 },
            { x: 2, y: 2 },
            { x: 3, y: 2 },
            { x: 4, y: 2 },
            { x: 5, y: 2 },
            { x: 2, y: 1 },
            { x: 3, y: 1 },
            { x: 4, y: 1 },
          ],
          "local",
          treasury,
        ).ok,
        true,
      );
      return { roads, graph: new TransportationGraph() };
    }

    test("3R runtime owns the network projection while preserving legacy route shape", () => {
      const { roads, graph } = roadsWithDetour();
      const runtime = new Transportation3RRuntime();
      assert.equal(runtime.refreshNetwork(roads, graph), true);
      assert.equal(runtime.refreshNetwork(roads, graph), false);
      assert.equal(graph.sourceRoadRevision, roads.revision);
      assert.ok(runtime.networkSnapshot().movements.length > 0);

      const route = runtime.findLegacyRoute(graph, "n:1,2", "n:5,2", {
        permissions: VEHICLE_PERMISSION.privateCar,
        destinationAccessible: true,
      });
      assert.ok(route);
      assert.deepEqual(route.nodeIds, [
        "n:1,2",
        "n:2,2",
        "n:3,2",
        "n:4,2",
        "n:5,2",
      ]);
      assert.equal(route.edgeIds.length, 4);
    });

    test("3R incidents feed routing state and deterministically divert around a closed segment", () => {
      const { roads, graph } = roadsWithDetour();
      const runtime = new Transportation3RRuntime();
      runtime.refreshNetwork(roads, graph);
      const directEdge = "e:n:2,2>n:3,2";
      const segmentId = runtime.segmentIdForLegacyEdge(directEdge);
      assert.ok(segmentId);
      runtime.incidents.upsert({
        id: "incident:closure",
        kind: "closure",
        segmentId,
        laneIds: [],
        startTick: 10,
        endTick: 30,
        capacityMultiplier: 0,
        traversalPenaltyTicks: 100,
        requiredResponse: "road-service",
      });
      runtime.updateCosts(graph, [], 10);

      const diverted = runtime.findLegacyRoute(graph, "n:1,2", "n:5,2", {
        permissions: VEHICLE_PERMISSION.privateCar,
        destinationAccessible: true,
      });
      assert.ok(diverted);
      assert.equal(diverted.edgeIds.includes(directEdge), false);
      assert.deepEqual(diverted.nodeIds, [
        "n:1,2",
        "n:2,2",
        "n:2,1",
        "n:3,1",
        "n:3,2",
        "n:4,2",
        "n:5,2",
      ]);
    });
  }

  // 3R.6 parking inventory and 3R.7 crash model: block-scoped helpers.
  {
    function grid(width: number, height: number): TerrainGrid {
      const cells: TerrainCell[] = Array.from(
        { length: width * height },
        () => ({
          elevation: 0.5,
          water: false,
          buildable: true,
          biome: "grass",
        }),
      );
      return new TerrainGrid(width, height, cells);
    }

    function crossroads(type: "local" | "arterial"): {
      runtime: Transportation3RRuntime;
      graph: TransportationGraph;
    } {
      const roads = new RoadSystem(grid(11, 11));
      const treasury = new TreasurySystem(1_000_000);
      roads.placePath(
        Array.from({ length: 11 }, (_, x) => ({ x, y: 5 })),
        type,
        treasury,
      );
      roads.placePath(
        Array.from({ length: 11 }, (_, y) => ({ x: 5, y })),
        type,
        treasury,
      );
      const graph = new TransportationGraph();
      const runtime = new Transportation3RRuntime();
      runtime.refreshNetwork(roads, graph);
      return { runtime, graph };
    }

    function loadedMetrics(
      graph: TransportationGraph,
      vehicles: number,
      onlyInto?: string,
    ) {
      return graph.edges
        .filter(
          (edge) => onlyInto === undefined || edge.id.endsWith(`>${onlyInto}`),
        )
        .map((edge) => ({
          edgeId: edge.id,
          weightedVehicles: vehicles,
          utilization: 0.5,
          congestion: 0.2,
          averageSpeedCellsPerSecond: 1,
          travelTimeTicks: edge.freeFlowTicks,
        }));
    }

    function crashCount(
      type: "local" | "arterial",
      vehicles: number,
      ticks: number,
      controlOverride?: "signal" | "stop",
    ): number {
      const { runtime, graph } = crossroads(type);
      if (controlOverride) {
        const centre = runtime.junctionIdForLegacyNode("n:5,5");
        assert.ok(centre);
        runtime.intersections.setControlType(centre, controlOverride);
      }
      const metrics = loadedMetrics(
        graph,
        vehicles,
        controlOverride ? "n:5,5" : undefined,
      );
      const ids = new Set<string>();
      for (let tick = 0; tick < ticks; tick += 1) {
        for (const crash of runtime.generateCrashes({
          seed: 9,
          tick,
          edgeMetrics: metrics,
        }))
          ids.add(crash.id);
        // Clear generated crashes so the active-crash cap does not mask risk differences.
        for (const incident of runtime.incidents.active())
          runtime.incidents.remove(incident.id);
      }
      return ids.size;
    }

    test("3R.6 parking inventory gives dense buildings fewer, pricier spaces per trip end", () => {
      const low = deriveParkingFacilities({
        id: "b:low",
        zone: "commercial",
        intensity: "low",
        residentCapacity: 0,
        jobCapacity: 40,
        curbFrontageCells: 2,
      });
      const high = deriveParkingFacilities({
        id: "b:high",
        zone: "commercial",
        intensity: "high",
        residentCapacity: 0,
        jobCapacity: 40,
        curbFrontageCells: 2,
      });
      const arterialOnly = deriveParkingFacilities({
        id: "b:art",
        zone: "residential",
        intensity: "low",
        residentCapacity: 10,
        jobCapacity: 0,
        curbFrontageCells: 0,
      });
      const spaces = (list: readonly { capacity: number }[]) =>
        list.reduce((sum, facility) => sum + facility.capacity, 0);
      assert.ok(spaces(high) < spaces(low));
      assert.equal(
        high.find((facility) => facility.id.startsWith("inv:curb:"))
          ?.curbRegulation,
        "metered",
      );
      assert.ok(
        high.some(
          (facility) =>
            facility.id.startsWith("inv:garage:") && facility.pricePerTrip > 0,
        ),
      );
      assert.equal(
        low.find((facility) => facility.id.startsWith("inv:curb:"))
          ?.curbRegulation,
        "none",
      );
      assert.equal(
        arterialOnly.some((facility) => facility.id.startsWith("inv:curb:")),
        false,
      );
    });

    test("3R.6 managed sync keeps held spaces, retires vanished facilities and ignores manual ones", () => {
      const parking = new ParkingAuthoritySystem();
      parking.upsert({
        id: "manual:lot",
        destinationId: "dest:m",
        capacity: 3,
        occupied: 1,
        legal: true,
        pricePerTrip: 0,
        baseSearchTicks: 1,
        curbRegulation: "none",
      });
      const inventory = deriveParkingFacilities({
        id: "dest:a",
        zone: "commercial",
        intensity: "medium",
        residentCapacity: 0,
        jobCapacity: 10,
        curbFrontageCells: 1,
      });
      assert.ok(parking.syncManaged(MANAGED_PARKING_PREFIX, inventory) > 0);
      assert.equal(parking.syncManaged(MANAGED_PARKING_PREFIX, inventory), 0);
      assert.equal(parking.hasDestination("dest:a"), true);
      const held = parking.reserve("dest:a", "trip:1");
      assert.ok(held);

      parking.syncManaged(MANAGED_PARKING_PREFIX, []);
      const retired = parking
        .snapshot()
        .facilities.find((facility) => facility.id === held);
      assert.equal(retired?.legal, false);
      assert.equal(retired?.occupied, 1);
      assert.equal(parking.reserve("dest:a", "trip:2"), null);
      assert.ok(
        parking
          .snapshot()
          .facilities.some((facility) => facility.id === "manual:lot"),
      );

      assert.equal(parking.scheduleRelease("trip:1", 50), true);
      assert.equal(parking.releaseDue(49), 0);
      assert.equal(parking.releaseDue(50), 1);
      parking.syncManaged(MANAGED_PARKING_PREFIX, []);
      assert.equal(parking.hasDestination("dest:a"), false);
      assert.equal(parking.hasDestination("dest:m"), true);
    });

    test("3R.6 parked dwell survives snapshot restore and scarcity raises generalized car cost", () => {
      const parking = new ParkingAuthoritySystem();
      parking.syncManaged(MANAGED_PARKING_PREFIX, [
        {
          id: "inv:curb:d",
          destinationId: "d",
          capacity: 2,
          occupied: 0,
          legal: true,
          pricePerTrip: 1.5,
          baseSearchTicks: 6,
          curbRegulation: "metered",
        },
      ]);
      const empty = parking.destinationState("d");
      parking.reserve("d", "trip:a");
      parking.scheduleRelease("trip:a", 400);
      const restored = new ParkingAuthoritySystem();
      restored.restore(structuredClone(parking.snapshot()));
      assert.deepEqual(restored.snapshot(), parking.snapshot());
      assert.equal(restored.isParked("trip:a"), true);

      const half = restored.destinationState("d");
      restored.reserve("d", "trip:b");
      const full = restored.destinationState("d");
      assert.ok(half.searchPenaltyTicks > empty.searchPenaltyTicks);
      assert.equal(full.available, 0);

      const costs = new GeneralizedTravelCostSystem();
      const carCost = (state: typeof empty) =>
        costs.evaluate({
          mode: "car",
          available: state.available > 0,
          inVehicleTimeTicks: 30,
          waitTimeTicks: 0,
          accessEgressTicks: 0,
          transferCount: 0,
          transferPenaltyTicks: 0,
          reliabilityPenaltyTicks: 0,
          parkingSearchTicks: state.searchPenaltyTicks,
          moneyCost: state.pricePerTrip,
          moneyWeightTicksPerCurrency: 4,
        })?.totalTicks ?? null;
      assert.ok((carCost(half) ?? 0) > (carCost(empty) ?? 0));
      assert.equal(carCost(full), null);
    });

    test("3R.7 crash generation is deterministic and responds to volume, speed and control", () => {
      assert.equal(crashCount("local", 4, 2000), crashCount("local", 4, 2000));
      const quiet = crashCount("local", 1, 4000);
      const busy = crashCount("local", 8, 4000);
      assert.ok(busy > quiet, `busy ${busy} quiet ${quiet}`);
      assert.ok(crashCount("arterial", 4, 4000) > crashCount("local", 4, 4000));
      assert.ok(
        crashCount("local", 20, 6000, "stop") >
          crashCount("local", 20, 6000, "signal"),
      );
      const dry = Array.from({ length: 200 }, (_, window) =>
        transportationWeatherWetness(3, window * 240),
      );
      assert.ok(
        dry.some((wetness) => wetness === 0) &&
          dry.some((wetness) => wetness > 0.5),
      );
    });

    test("3R.7 crashes cut capacity, request responders, cap concurrency and expire", () => {
      const { runtime, graph } = crossroads("arterial");
      const metrics = loadedMetrics(graph, 40);
      let tick = 0;
      while (runtime.incidents.active().length === 0 && tick < 2000) {
        runtime.generateCrashes({ seed: 4, tick, edgeMetrics: metrics });
        tick += 1;
      }
      const [crash] = runtime.incidents.active();
      assert.ok(crash);
      assert.equal(crash.kind, "crash");
      assert.ok(crashSeverityForIncident(crash));
      assert.ok(runtime.incidentCapacityMultipliers()[crash.segmentId]! < 1);
      assert.ok(
        runtime.incidents
          .serviceRequests()
          .some((request) => request.incidentId === crash.id),
      );
      for (let extra = 0; extra < 400; extra += 1)
        runtime.generateCrashes({
          seed: 4,
          tick: tick + extra,
          edgeMetrics: metrics,
        });
      assert.ok(
        runtime.incidents
          .active()
          .filter((incident) => incident.kind === "crash").length <= 6,
      );
      runtime.generateCrashes({
        seed: 4,
        tick: crash.endTick + 400,
        edgeMetrics: [],
      });
      assert.equal(
        runtime.incidents
          .snapshot()
          .incidents.some((incident) => incident.id === crash.id),
        false,
      );
    });
  }
});

describe("transport2-routing", () => {
  function state(
    junctionId: string,
    incomingCarriagewayId?: string,
  ): RoutingState {
    return incomingCarriagewayId
      ? { junctionId, incomingCarriagewayId }
      : { junctionId };
  }

  function arc(
    id: string,
    from: RoutingState,
    toJunctionId: string,
    carriagewayId: string,
    cost: number,
    permissions = VEHICLE_PERMISSION.privateCar | VEHICLE_PERMISSION.bus,
    movementId?: string,
  ): RoutingArc {
    return {
      id,
      fromStateKey: routingStateKey(from),
      toState: state(toJunctionId, carriagewayId),
      carriagewayId,
      laneGroupIds: [`lg:${carriagewayId}`],
      ...(movementId === undefined ? {} : { movementId }),
      permissions,
      traversalTicks: cost,
      movementPenaltyTicks: 0,
    };
  }

  function topology(
    revision: number,
    arcs: readonly RoutingArc[],
    extraStates: readonly RoutingState[] = [],
  ): RoutingTopology {
    const statesByKey = new Map<string, RoutingState>();
    for (const item of extraStates)
      statesByKey.set(routingStateKey(item), item);
    for (const item of arcs) {
      const [junctionId, incoming] = item.fromStateKey.split("|");
      statesByKey.set(
        item.fromStateKey,
        state(junctionId!, incoming === "-" ? undefined : incoming),
      );
      statesByKey.set(routingStateKey(item.toState), item.toState);
      statesByKey.set(
        routingStateKey(state(item.toState.junctionId)),
        state(item.toState.junctionId),
      );
    }
    const outgoing = new Map<string, RoutingArc[]>();
    for (const item of [...arcs].sort((a, b) => a.id.localeCompare(b.id))) {
      const list = outgoing.get(item.fromStateKey) ?? [];
      list.push(item);
      outgoing.set(item.fromStateKey, list);
    }
    const sortedArcs = [...arcs].sort((a, b) => a.id.localeCompare(b.id));
    return {
      revision,
      states: [...statesByKey.values()].sort((a, b) =>
        routingStateKey(a).localeCompare(routingStateKey(b)),
      ),
      arcs: sortedArcs,
      outgoingArcs(current: RoutingState): readonly RoutingArc[] {
        return outgoing.get(routingStateKey(current)) ?? [];
      },
    };
  }

  const CAR = VEHICLE_PERMISSION.privateCar;
  const BUS = VEHICLE_PERMISSION.bus;

  test("direct movement-aware route returns ordered junction carriageway and movement identity", () => {
    const a = state("A");
    const bEntered = state("B", "c:AB");
    const graph = topology(
      1,
      [
        arc("a:AB", a, "B", "c:AB", 3),
        arc("a:BD", bEntered, "D", "c:BD", 4, CAR | BUS, "m:B:c:AB>c:BD"),
      ],
      [state("D")],
    );
    const finder = new MovementAwarePathfindingSystem();

    const route = finder.findRoute(graph, "A", "D", {
      permissions: CAR,
      costEpoch: 0,
    });
    assert.deepEqual(route, {
      junctionIds: ["A", "B", "D"],
      carriagewayIds: ["c:AB", "c:BD"],
      movementIds: ["m:B:c:AB>c:BD"],
      totalCost: 7,
    });
  });

  test("missing prohibited left movement forces the legal detour", () => {
    const graph = topology(
      2,
      [
        arc("a:AB", state("A"), "B", "c:AB", 1),
        arc("a:BC", state("B", "c:AB"), "C", "c:BC", 1, CAR, "m:B:through"),
        arc("a:CD", state("C", "c:BC"), "D", "c:CD", 1, CAR, "m:C:right"),
      ],
      [state("D")],
    );
    const finder = new MovementAwarePathfindingSystem();

    assert.deepEqual(
      finder.findRoute(graph, "A", "D", { permissions: CAR, costEpoch: 0 })
        ?.junctionIds,
      ["A", "B", "C", "D"],
    );
  });

  test("one-way disconnected reverse request returns null", () => {
    const graph = topology(
      3,
      [arc("a:AB", state("A"), "B", "c:AB", 1)],
      [state("B")],
    );
    const finder = new MovementAwarePathfindingSystem();
    assert.equal(
      finder.findRoute(graph, "B", "A", { permissions: CAR, costEpoch: 0 }),
      null,
    );
  });

  test("bus-only shortcut is rejected for private cars and accepted for buses", () => {
    const graph = topology(
      4,
      [
        arc("a:AD-bus", state("A"), "D", "c:AD", 1, BUS),
        arc("a:AB", state("A"), "B", "c:AB", 4, CAR | BUS),
        arc(
          "a:BD",
          state("B", "c:AB"),
          "D",
          "c:BD",
          4,
          CAR | BUS,
          "m:B:c:AB>c:BD",
        ),
      ],
      [state("D")],
    );
    const finder = new MovementAwarePathfindingSystem();

    assert.deepEqual(
      finder.findRoute(graph, "A", "D", { permissions: CAR, costEpoch: 0 })
        ?.carriagewayIds,
      ["c:AB", "c:BD"],
    );
    assert.deepEqual(
      finder.findRoute(graph, "A", "D", { permissions: BUS, costEpoch: 0 })
        ?.carriagewayIds,
      ["c:AD"],
    );
  });

  test("equal-cost alternatives use deterministic state and arc tie breaking", () => {
    const graph = topology(
      5,
      [
        arc("a:AC", state("A"), "C", "c:AC", 1),
        arc("a:AB", state("A"), "B", "c:AB", 1),
        arc("a:CD", state("C", "c:AC"), "D", "c:CD", 1, CAR, "m:C"),
        arc("a:BD", state("B", "c:AB"), "D", "c:BD", 1, CAR, "m:B"),
      ],
      [state("D")],
    );
    const finder = new MovementAwarePathfindingSystem();

    const first = finder.findRoute(graph, "A", "D", {
      permissions: CAR,
      costEpoch: 0,
    });
    finder.clearCache();
    const second = finder.findRoute(graph, "A", "D", {
      permissions: CAR,
      costEpoch: 0,
    });
    assert.deepEqual(first, second);
    assert.deepEqual(first?.junctionIds, ["A", "B", "D"]);
  });

  test("origin equals destination is a zero-cost route", () => {
    const graph = topology(6, [], [state("A")]);
    const finder = new MovementAwarePathfindingSystem();
    assert.deepEqual(
      finder.findRoute(graph, "A", "A", { permissions: CAR, costEpoch: 0 }),
      {
        junctionIds: ["A"],
        carriagewayIds: [],
        movementIds: [],
        totalCost: 0,
      },
    );
  });

  test("cache keys separate topology revision cost epoch permissions and custom cost identity", () => {
    const graph = topology(
      10,
      [arc("a:AB", state("A"), "B", "c:AB", 2)],
      [state("B")],
    );
    const finder = new MovementAwarePathfindingSystem();
    const options = { permissions: CAR, costEpoch: 3 } as const;

    assert.ok(finder.findRoute(graph, "A", "B", options));
    assert.ok(finder.findRoute(graph, "A", "B", options));
    assert.equal(finder.diagnostics.cacheHits, 1);
    assert.equal(finder.diagnostics.cacheMisses, 1);

    assert.ok(finder.findRoute(graph, "A", "B", { ...options, costEpoch: 4 }));
    assert.equal(finder.diagnostics.cacheMisses, 2);

    assert.ok(
      finder.findRoute(graph, "A", "B", { permissions: BUS, costEpoch: 4 }),
    );
    assert.equal(finder.diagnostics.cacheMisses, 3);

    const custom = (item: RoutingArc) => item.traversalTicks + 1;
    assert.ok(
      finder.findRoute(graph, "A", "B", { ...options, arcCost: custom }),
    );
    assert.ok(
      finder.findRoute(graph, "A", "B", { ...options, arcCost: custom }),
    );
    assert.equal(
      finder.diagnostics.cacheHits,
      1,
      "unc keyed custom costs must not cache",
    );

    assert.ok(
      finder.findRoute(graph, "A", "B", {
        ...options,
        arcCost: custom,
        costKey: "plus-one",
      }),
    );
    assert.ok(
      finder.findRoute(graph, "A", "B", {
        ...options,
        arcCost: custom,
        costKey: "plus-one",
      }),
    );
    assert.equal(finder.diagnostics.cacheHits, 2);

    const nextRevision = topology(11, graph.arcs, [state("A"), state("B")]);
    assert.ok(finder.findRoute(nextRevision, "A", "B", options));
    assert.equal(finder.diagnostics.cacheMisses, 7);
  });

  test("negative and non-finite custom arc costs are not routable", () => {
    const graph = topology(
      12,
      [arc("a:AB", state("A"), "B", "c:AB", 2)],
      [state("B")],
    );
    const finder = new MovementAwarePathfindingSystem();
    assert.equal(
      finder.findRoute(graph, "A", "B", {
        permissions: CAR,
        costEpoch: 0,
        arcCost: () => -1,
      }),
      null,
    );
    assert.equal(
      finder.findRoute(graph, "A", "B", {
        permissions: CAR,
        costEpoch: 0,
        arcCost: () => Number.NaN,
      }),
      null,
    );
  });

  // Folded from transport3r-completion.test.ts: block-scoped so its helpers stay local.
  {
    function topology(arcs: readonly RoutingArc[]): RoutingTopology {
      const states: RoutingState[] = [
        { junctionId: "A" },
        { junctionId: "B", incomingCarriagewayId: "c1" },
        { junctionId: "C", incomingCarriagewayId: "c3" },
        { junctionId: "D" },
        { junctionId: "D", incomingCarriagewayId: "c2" },
        { junctionId: "D", incomingCarriagewayId: "c4" },
      ];
      return {
        revision: 1,
        states,
        arcs,
        outgoingArcs(state) {
          const key = `${state.junctionId}|${state.incomingCarriagewayId ?? "-"}`;
          return arcs.filter((arc) => arc.fromStateKey === key);
        },
      };
    }

    const ROUTING_TOPOLOGY = topology([
      {
        id: "a-c1",
        fromStateKey: "A|-",
        toState: { junctionId: "B", incomingCarriagewayId: "c1" },
        carriagewayId: "c1",
        laneGroupIds: ["lg1"],
        permissions: ALL_VEHICLE_PERMISSIONS,
        traversalTicks: 10,
        movementPenaltyTicks: 0,
      },
      {
        id: "b-c2",
        fromStateKey: "B|c1",
        toState: { junctionId: "D", incomingCarriagewayId: "c2" },
        carriagewayId: "c2",
        laneGroupIds: ["lg2"],
        movementId: "m1",
        permissions: ALL_VEHICLE_PERMISSIONS,
        traversalTicks: 10,
        movementPenaltyTicks: 0,
      },
      {
        id: "a-c3",
        fromStateKey: "A|-",
        toState: { junctionId: "C", incomingCarriagewayId: "c3" },
        carriagewayId: "c3",
        laneGroupIds: ["lg3"],
        permissions: ALL_VEHICLE_PERMISSIONS,
        traversalTicks: 15,
        movementPenaltyTicks: 0,
      },
      {
        id: "c-c4",
        fromStateKey: "C|c3",
        toState: { junctionId: "D", incomingCarriagewayId: "c4" },
        carriagewayId: "c4",
        laneGroupIds: ["lg4"],
        movementId: "m2",
        permissions: ALL_VEHICLE_PERMISSIONS,
        traversalTicks: 15,
        movementPenaltyTicks: 0,
      },
    ]);

    test("dynamic routing reacts deterministically to congestion, restrictions, incidents, and destination accessibility", () => {
      const routing = new DynamicRoutingSystem();
      const firstEpoch = routing.updateState({
        travelTimeTicksByCarriageway: { c1: 10, c2: 10, c3: 15, c4: 15 },
        blockedCarriagewayIds: [],
        incidentPenaltyTicksByCarriageway: {},
      });
      assert.equal(firstEpoch, 1);
      const fast = routing.findRoute(ROUTING_TOPOLOGY, "A", "D", {
        permissions: ALL_VEHICLE_PERMISSIONS,
        destinationAccessible: true,
      });
      assert.deepEqual(fast?.carriagewayIds, ["c1", "c2"]);
      const again = routing.findRoute(ROUTING_TOPOLOGY, "A", "D", {
        permissions: ALL_VEHICLE_PERMISSIONS,
        destinationAccessible: true,
      });
      assert.deepEqual(again, fast);
      assert.ok(routing.diagnostics.cacheHits >= 1);

      const unchangedEpoch = routing.updateState({
        travelTimeTicksByCarriageway: { c4: 15, c3: 15, c2: 10, c1: 10 },
        blockedCarriagewayIds: [],
        incidentPenaltyTicksByCarriageway: {},
      });
      assert.equal(unchangedEpoch, firstEpoch);

      const secondEpoch = routing.updateState({
        travelTimeTicksByCarriageway: { c1: 10, c2: 10, c3: 15, c4: 15 },
        blockedCarriagewayIds: ["c1"],
        incidentPenaltyTicksByCarriageway: { c2: 50 },
      });
      assert.equal(secondEpoch, firstEpoch + 1);
      const diverted = routing.findRoute(ROUTING_TOPOLOGY, "A", "D", {
        permissions: ALL_VEHICLE_PERMISSIONS,
        destinationAccessible: true,
      });
      assert.deepEqual(diverted?.carriagewayIds, ["c3", "c4"]);
      assert.equal(
        routing.findRoute(ROUTING_TOPOLOGY, "A", "D", {
          permissions: ALL_VEHICLE_PERMISSIONS,
          destinationAccessible: false,
        }),
        null,
      );
    });

    test("generalized travel cost produces an explainable causal breakdown and rejects non-finite inputs", () => {
      const costs = new GeneralizedTravelCostSystem();
      const result = costs.evaluate({
        mode: "car",
        available: true,
        inVehicleTimeTicks: 100,
        waitTimeTicks: 0,
        accessEgressTicks: 8,
        transferCount: 0,
        transferPenaltyTicks: 20,
        reliabilityPenaltyTicks: 12,
        parkingSearchTicks: 10,
        moneyCost: 3,
        moneyWeightTicksPerCurrency: 5,
      });
      assert.ok(result);
      assert.equal(result.totalTicks, 145);
      assert.deepEqual(result.breakdown, {
        inVehicleTimeTicks: 100,
        waitTimeTicks: 0,
        accessEgressTicks: 8,
        transferPenaltyTicks: 0,
        reliabilityPenaltyTicks: 12,
        parkingSearchTicks: 10,
        moneyImpedanceTicks: 15,
      });
      assert.equal(costs.evaluate({ ...result.input, available: false }), null);
      assert.throws(
        () =>
          costs.evaluate({ ...result.input, inVehicleTimeTicks: Number.NaN }),
        /finite/,
      );
    });

    test("transportation incidents own deterministic roadway effects without owning emergency dispatch", () => {
      const incidents = new TransportationIncidentSystem();
      incidents.upsert({
        id: "incident:1",
        kind: "crash",
        segmentId: "s1",
        laneIds: ["l1"],
        startTick: 5,
        endTick: 15,
        capacityMultiplier: 0.5,
        traversalPenaltyTicks: 30,
        requiredResponse: "police",
      });
      incidents.advance(4);
      assert.deepEqual(incidents.active(), []);
      incidents.advance(5);
      assert.equal(incidents.active().length, 1);
      assert.deepEqual(incidents.effectsForSegment("s1"), {
        capacityMultiplier: 0.5,
        closedLaneIds: ["l1"],
        traversalPenaltyTicks: 30,
      });
      assert.deepEqual(incidents.serviceRequests(), [
        { incidentId: "incident:1", requiredResponse: "police" },
      ]);
      const snapshot = incidents.snapshot();
      const restored = new TransportationIncidentSystem();
      restored.restore(snapshot);
      assert.deepEqual(restored.snapshot(), snapshot);
      restored.advance(15);
      assert.equal(restored.active().length, 0);
    });

    test("parking authority conserves capacity and exposes price, legality, availability, curb rules, and search impedance", () => {
      const parking = new ParkingAuthoritySystem();
      parking.upsert({
        id: "parking:dest:1",
        destinationId: "dest",
        capacity: 2,
        occupied: 0,
        legal: true,
        pricePerTrip: 4,
        baseSearchTicks: 6,
        curbRegulation: "metered",
      });
      assert.equal(parking.reserve("dest", "vehicle:b"), "parking:dest:1");
      assert.equal(parking.reserve("dest", "vehicle:a"), "parking:dest:1");
      assert.equal(parking.reserve("dest", "vehicle:c"), null);
      assert.deepEqual(parking.destinationState("dest"), {
        capacity: 2,
        occupied: 2,
        available: 0,
        legalCapacity: 2,
        pricePerTrip: 4,
        searchPenaltyTicks: 18,
        curbRegulations: ["metered"],
      });
      assert.equal(parking.release("vehicle:a"), true);
      assert.equal(parking.destinationState("dest").available, 1);
      const snapshot = parking.snapshot();
      const restored = new ParkingAuthoritySystem();
      restored.restore(snapshot);
      assert.deepEqual(restored.snapshot(), snapshot);
      assert.throws(
        () =>
          parking.upsert({
            id: "bad",
            destinationId: "dest",
            capacity: 1,
            occupied: 2,
            legal: true,
            pricePerTrip: 0,
            baseSearchTicks: 0,
            curbRegulation: "none",
          }),
        /occupancy/,
      );
    });
  }
});

describe("transport2-routing-topology", () => {
  function plusAuthority(): TransportNetworkAuthority {
    const roads = new RoadSystem(flatTerrain());
    roads.restore(
      [
        { x: 4, y: 3, type: "local" },
        { x: 3, y: 4, type: "local" },
        { x: 4, y: 4, type: "local" },
        { x: 5, y: 4, type: "local" },
        { x: 4, y: 5, type: "local" },
      ],
      1,
    );
    return new LegacyRoadNetworkAdapter().projectAuthorityIfNeeded(roads)
      .authority;
  }

  function snapshot(
    authority = plusAuthority(),
    topologyRevision = 7,
  ): TransportNetworkSnapshot {
    return { ...authority, topologyRevision, costEpoch: 0 };
  }

  test("origin states expose deterministic outgoing carriageway traversal arcs", () => {
    const state = snapshot();
    const topology = buildRoutingTopology(state, buildLaneGroups(state));
    const center = { junctionId: "j:legacy:4,4" } as const;
    const arcs = topology.outgoingArcs(center);

    assert.equal(topology.revision, 7);
    assert.equal(routingStateKey(center), "j:legacy:4,4|-");
    assert.equal(arcs.length, 4);
    assert.deepEqual(
      arcs.map((arc) => arc.id),
      [...arcs.map((arc) => arc.id)].sort(),
    );
    assert.equal(
      arcs.every(
        (arc) => arc.movementId === undefined && arc.movementPenaltyTicks === 0,
      ),
      true,
    );
    assert.equal(
      arcs.every(
        (arc) => arc.toState.incomingCarriagewayId === arc.carriagewayId,
      ),
      true,
    );
  });

  test("entered states expose only explicit non-u-turn movement-backed arcs", () => {
    const authority = plusAuthority();
    const state = snapshot(authority);
    const topology = buildRoutingTopology(state, buildLaneGroups(state));
    const incoming = carriageway(authority, "j:legacy:4,3", "j:legacy:4,4");
    const reverse = carriageway(authority, "j:legacy:4,4", "j:legacy:4,3");
    const arcs = topology.outgoingArcs({
      junctionId: "j:legacy:4,4",
      incomingCarriagewayId: incoming,
    });

    assert.equal(arcs.length, 3);
    assert.equal(
      arcs.every((arc) => arc.movementId !== undefined),
      true,
    );
    assert.equal(
      arcs.some((arc) => arc.carriagewayId === reverse),
      false,
    );
  });

  test("removing an authoritative movement removes connectivity despite physical adjacency", () => {
    const base = plusAuthority();
    const incoming = carriageway(base, "j:legacy:4,3", "j:legacy:4,4");
    const east = carriageway(base, "j:legacy:4,4", "j:legacy:5,4");
    const left = base.movements.find(
      (movement) =>
        movement.fromCarriagewayId === incoming &&
        movement.toCarriagewayId === east,
    );
    assert.ok(left);

    const authority: TransportNetworkAuthority = {
      ...base,
      movements: base.movements.filter((movement) => movement.id !== left.id),
    };
    const state = snapshot(authority);
    const topology = buildRoutingTopology(state, buildLaneGroups(state));
    const arcs = topology.outgoingArcs({
      junctionId: "j:legacy:4,4",
      incomingCarriagewayId: incoming,
    });

    assert.equal(
      arcs.some((arc) => arc.carriagewayId === east),
      false,
    );
    assert.equal(arcs.length, 2);
  });

  test("movement permissions narrow routing arcs without fabricating broader access", () => {
    const base = plusAuthority();
    const incoming = carriageway(base, "j:legacy:4,3", "j:legacy:4,4");
    const east = carriageway(base, "j:legacy:4,4", "j:legacy:5,4");
    const target = base.movements.find(
      (movement) =>
        movement.fromCarriagewayId === incoming &&
        movement.toCarriagewayId === east,
    );
    assert.ok(target);

    const authority: TransportNetworkAuthority = {
      ...base,
      movements: base.movements.map((movement) =>
        movement.id === target.id
          ? { ...movement, permissions: VEHICLE_PERMISSION.bus }
          : movement,
      ),
    };
    const state = snapshot(authority);
    const topology = buildRoutingTopology(state, buildLaneGroups(state));
    const arc = topology
      .outgoingArcs({
        junctionId: "j:legacy:4,4",
        incomingCarriagewayId: incoming,
      })
      .find((candidate) => candidate.carriagewayId === east);

    assert.ok(arc);
    assert.equal(arc.permissions, VEHICLE_PERMISSION.bus);
  });

  test("legacy traversal ticks reproduce current one-cell free-flow timing", () => {
    const state = snapshot();
    const topology = buildRoutingTopology(state, buildLaneGroups(state));
    const arc = topology.outgoingArcs({ junctionId: "j:legacy:4,4" })[0];
    assert.ok(arc);
    assert.ok(Math.abs(arc.traversalTicks - 10 / 1.5) < 1e-9);
  });

  test("routing topology indexes segment and lane authority once instead of rescanning per arc", () => {
    const base = snapshot();
    const groups = buildLaneGroups(base);
    const segments = [...base.segments];
    const lanes = [...base.lanes];
    let segmentFindCalls = 0;
    let laneMapCalls = 0;
    const nativeSegmentFind = segments.find.bind(segments);
    const nativeLaneMap = lanes.map.bind(lanes);

    segments.find = ((...args: Parameters<typeof segments.find>) => {
      segmentFindCalls += 1;
      return nativeSegmentFind(...args);
    }) as typeof segments.find;
    lanes.map = ((...args: Parameters<typeof lanes.map>) => {
      laneMapCalls += 1;
      return nativeLaneMap(...args);
    }) as typeof lanes.map;

    const instrumented: TransportNetworkSnapshot = { ...base, segments, lanes };
    const topology = buildRoutingTopology(instrumented, groups);
    assert.ok(topology.arcs.length > 1);
    assert.equal(
      segmentFindCalls,
      0,
      "segment lookup must use one prebuilt index, not Array.find per arc",
    );
    assert.equal(
      laneMapCalls,
      1,
      "lane authority must be indexed once, not remapped for every movement",
    );
  });
});

describe("transport2-scale-determinism", () => {
  function flatTerrain(width: number, height: number): TerrainGrid {
    const cells: TerrainCell[] = Array.from({ length: width * height }, () => ({
      elevation: 0.5,
      water: false,
      buildable: true,
      biome: "grass" as const,
    }));
    return new TerrainGrid(width, height, cells);
  }

  function reversedAuthority(
    authority: TransportNetworkAuthority,
  ): TransportNetworkAuthority {
    return {
      junctions: [...authority.junctions].reverse(),
      segments: [...authority.segments].reverse().map((segment) => ({
        ...segment,
        carriagewayIds: [...segment.carriagewayIds].reverse(),
        ...(segment.sourceLegacyCells
          ? { sourceLegacyCells: [...segment.sourceLegacyCells].reverse() }
          : {}),
      })),
      carriageways: [...authority.carriageways]
        .reverse()
        .map((carriageway) => ({
          ...carriageway,
          laneIds: [...carriageway.laneIds].reverse(),
        })),
      lanes: [...authority.lanes].reverse(),
      movements: [...authority.movements].reverse().map((movement) => ({
        ...movement,
        fromLaneIds: [...movement.fromLaneIds].reverse(),
        toLaneIds: [...movement.toLaneIds].reverse(),
      })),
    };
  }

  test("canonical authority snapshots and route results are byte-identical under shuffled input order", () => {
    const roads = new RoadSystem(flatTerrain(10, 10));
    roads.restore(
      [
        { x: 4, y: 3, type: "collector" },
        { x: 3, y: 4, type: "local" },
        { x: 4, y: 4, type: "arterial" },
        { x: 5, y: 4, type: "collector" },
        { x: 4, y: 5, type: "local" },
      ],
      8,
    );

    const authority = new LegacyRoadNetworkAdapter().projectAuthorityIfNeeded(
      roads,
    ).authority;
    const storeA = new TransportNetworkStore();
    const storeB = new TransportNetworkStore();
    assert.deepEqual(storeA.replaceAuthority(authority), {
      ok: true,
      changed: true,
    });
    assert.deepEqual(storeB.replaceAuthority(reversedAuthority(authority)), {
      ok: true,
      changed: true,
    });

    const snapshotA = storeA.snapshot();
    const snapshotB = storeB.snapshot();
    assert.equal(JSON.stringify(snapshotA), JSON.stringify(snapshotB));

    const topologyA = buildRoutingTopology(
      snapshotA,
      buildLaneGroups(snapshotA),
    );
    const topologyB = buildRoutingTopology(
      snapshotB,
      buildLaneGroups(snapshotB),
    );
    assert.equal(
      JSON.stringify(topologyA.states),
      JSON.stringify(topologyB.states),
    );
    assert.equal(
      JSON.stringify(topologyA.arcs),
      JSON.stringify(topologyB.arcs),
    );

    const routeA = new MovementAwarePathfindingSystem().findRoute(
      topologyA,
      "j:legacy:4,3",
      "j:legacy:5,4",
      {
        permissions: VEHICLE_PERMISSION.privateCar,
        costEpoch: snapshotA.costEpoch,
      },
    );
    const routeB = new MovementAwarePathfindingSystem().findRoute(
      topologyB,
      "j:legacy:4,3",
      "j:legacy:5,4",
      {
        permissions: VEHICLE_PERMISSION.privateCar,
        costEpoch: snapshotB.costEpoch,
      },
    );
    assert.ok(routeA);
    assert.equal(JSON.stringify(routeA), JSON.stringify(routeB));
  });

  test("10,000-road-cell legacy and compatibility projections stay bounded and reuse unchanged revisions", () => {
    const size = 100;
    const roadCells: RoadCell[] = [];
    for (let y = 0; y < size; y++) {
      for (let x = 0; x < size; x++) roadCells.push({ x, y, type: "local" });
    }

    const roads = new RoadSystem(flatTerrain(size, size));
    roads.restore(roadCells, 31);
    const adapter = new LegacyRoadNetworkAdapter();
    const started = performance.now();
    const first = adapter.projectIfNeeded(roads);
    const elapsedMs = performance.now() - started;

    assert.equal(first.physical.junctions.length, 10_000);
    assert.equal(first.physical.segments.length, 19_800);
    assert.equal(first.physical.carriageways.length, 39_600);
    assert.equal(first.physical.lanes.length, 39_600);
    assert.equal(adapter.diagnostics.roadCellsVisited, 10_000);
    assert.equal(adapter.diagnostics.adjacencyChecks, 40_000);
    assert.equal(adapter.diagnostics.builds, 1);

    const builds = adapter.diagnostics.builds;
    const second = adapter.projectIfNeeded(roads);
    assert.strictEqual(second, first);
    assert.equal(adapter.diagnostics.builds, builds);
    assert.equal(adapter.diagnostics.roadCellsVisited, 10_000);
    assert.equal(adapter.diagnostics.adjacencyChecks, 40_000);

    const directGraph = new TransportationGraph();
    const directStarted = performance.now();
    assert.equal(directGraph.rebuildIfNeeded(roads), true);
    const directElapsedMs = performance.now() - directStarted;

    const compatibilitySource = new LegacyRoadNetworkAdapter();
    const compatibilityStarted = performance.now();
    const authorityProjection =
      compatibilitySource.projectAuthorityIfNeeded(roads);
    const compatibilityProjection =
      new LegacyTransportationGraphAdapter().project(authorityProjection);
    const compatibilityElapsedMs = performance.now() - compatibilityStarted;

    assert.equal(authorityProjection.authority.movements.length, 117_608);
    assert.equal(
      compatibilityProjection.nodes.length,
      directGraph.nodes.length,
    );
    assert.equal(
      compatibilityProjection.edges.length,
      directGraph.edges.length,
    );
    assert.equal(compatibilityProjection.nodes.length, 10_000);
    assert.equal(compatibilityProjection.edges.length, 39_600);
    assert.equal(compatibilityProjection.sourceRoadRevision, 31);
    assert.equal(compatibilitySource.diagnostics.builds, 1);
    assert.equal(compatibilitySource.diagnostics.roadCellsVisited, 10_000);
    assert.equal(compatibilitySource.diagnostics.adjacencyChecks, 40_000);

    for (const index of [
      0,
      Math.floor(directGraph.nodes.length / 2),
      directGraph.nodes.length - 1,
    ]) {
      assert.deepEqual(
        compatibilityProjection.nodes[index],
        directGraph.nodes[index],
      );
    }
    for (const index of [
      0,
      Math.floor(directGraph.edges.length / 2),
      directGraph.edges.length - 1,
    ]) {
      assert.deepEqual(
        compatibilityProjection.edges[index],
        directGraph.edges[index],
      );
    }

    const authorityAgain = compatibilitySource.projectAuthorityIfNeeded(roads);
    assert.strictEqual(authorityAgain, authorityProjection);
    assert.equal(compatibilitySource.diagnostics.builds, 1);
    assert.equal(compatibilitySource.diagnostics.roadCellsVisited, 10_000);
    assert.equal(compatibilitySource.diagnostics.adjacencyChecks, 40_000);

    console.log(
      "# TRANSPORT3R_NETWORK_SCALE",
      JSON.stringify({
        roadCells: 10_000,
        segments: first.physical.segments.length,
        carriageways: first.physical.carriageways.length,
        movements: authorityProjection.authority.movements.length,
        adjacencyChecks: adapter.diagnostics.adjacencyChecks,
        physicalProjectionMs: Number(elapsedMs.toFixed(2)),
        directV7GraphMs: Number(directElapsedMs.toFixed(2)),
        compatibilityPathMs: Number(compatibilityElapsedMs.toFixed(2)),
        compatibilityToDirectRatio:
          directElapsedMs > 0
            ? Number((compatibilityElapsedMs / directElapsedMs).toFixed(2))
            : null,
      }),
    );
  });
});

describe("transport2-turn-movements", () => {
  function plusAuthority(): TransportNetworkAuthority {
    const roads = new RoadSystem(flatTerrain());
    roads.restore(
      [
        { x: 4, y: 3, type: "local" },
        { x: 3, y: 4, type: "local" },
        { x: 4, y: 4, type: "local" },
        { x: 5, y: 4, type: "local" },
        { x: 4, y: 5, type: "local" },
      ],
      1,
    );
    return new LegacyRoadNetworkAdapter().projectAuthorityIfNeeded(roads)
      .authority;
  }

  test("four-way legacy junction exposes twelve deterministic legal non-u-turn movements", () => {
    const authority = plusAuthority();
    const center = authority.movements.filter(
      (movement) => movement.junctionId === "j:legacy:4,4",
    );
    assert.equal(center.length, 12);
    assert.equal(
      center.every((movement) => movement.allowed),
      true,
    );
    assert.equal(
      center.some((movement) => movement.turnKind === "u-turn"),
      false,
    );
    assert.deepEqual(
      center.map((movement) => movement.id),
      [...center.map((movement) => movement.id)].sort(),
    );
  });

  test("turn classification respects the grid coordinate convention", () => {
    const authority = plusAuthority();
    const northToCenter = carriageway(
      authority,
      "j:legacy:4,3",
      "j:legacy:4,4",
    );
    const eastOut = carriageway(authority, "j:legacy:4,4", "j:legacy:5,4");
    const southOut = carriageway(authority, "j:legacy:4,4", "j:legacy:4,5");
    const westOut = carriageway(authority, "j:legacy:4,4", "j:legacy:3,4");

    const find = (toCarriagewayId: string) =>
      authority.movements.find(
        (movement) =>
          movement.junctionId === "j:legacy:4,4" &&
          movement.fromCarriagewayId === northToCenter &&
          movement.toCarriagewayId === toCarriagewayId,
      );

    assert.equal(find(eastOut)?.turnKind, "left");
    assert.equal(find(southOut)?.turnKind, "through");
    assert.equal(find(westOut)?.turnKind, "right");
  });

  test("default movement builder never fabricates reverse u-turn connectivity", () => {
    const authority = plusAuthority();
    const northToCenter = carriageway(
      authority,
      "j:legacy:4,3",
      "j:legacy:4,4",
    );
    const northOut = carriageway(authority, "j:legacy:4,4", "j:legacy:4,3");
    assert.equal(
      authority.movements.some(
        (movement) =>
          movement.fromCarriagewayId === northToCenter &&
          movement.toCarriagewayId === northOut,
      ),
      false,
    );
  });

  test("movement permissions are bounded by eligible incoming and outgoing lane permissions", () => {
    const base = plusAuthority();
    const movement = base.movements.find(
      (item) => item.junctionId === "j:legacy:4,4",
    );
    assert.ok(movement);
    const incomingLaneId = movement.fromLaneIds[0]!;
    const outgoingLaneId = movement.toLaneIds[0]!;
    const restricted: TransportNetworkAuthority = {
      ...base,
      lanes: base.lanes.map((lane) => {
        if (lane.id === incomingLaneId)
          return {
            ...lane,
            permissions: VEHICLE_PERMISSION.bus | VEHICLE_PERMISSION.emergency,
          };
        if (lane.id === outgoingLaneId)
          return { ...lane, permissions: VEHICLE_PERMISSION.bus };
        return lane;
      }),
      movements: base.movements.map((item) =>
        item.id === movement.id
          ? {
              ...item,
              permissions:
                VEHICLE_PERMISSION.bus | VEHICLE_PERMISSION.privateCar,
            }
          : item,
      ),
    };
    assert.equal(
      movementEffectivePermissions(
        restricted,
        restricted.movements.find((item) => item.id === movement.id)!,
      ),
      VEHICLE_PERMISSION.bus,
    );
  });

  test("movement generation is deterministic and independent of physical array order", () => {
    const authority = plusAuthority();
    const physical = {
      junctions: [...authority.junctions].reverse(),
      segments: [...authority.segments].reverse(),
      carriageways: [...authority.carriageways].reverse(),
      lanes: [...authority.lanes].reverse(),
    };
    assert.equal(
      JSON.stringify(buildTurnMovements(physical)),
      JSON.stringify(authority.movements),
    );
  });

  // Folded from transport3r-intersection-control.test.ts: block-scoped so its helpers stay local.
  {
    const NETWORK: TransportNetworkAuthority = {
      junctions: [
        { id: "j:center", x: 0, y: 0 },
        { id: "j:west", x: -1, y: 0 },
        { id: "j:east", x: 1, y: 0 },
        { id: "j:north", x: 0, y: -1 },
        { id: "j:south", x: 0, y: 1 },
      ],
      segments: [],
      carriageways: [
        {
          id: "c:west-in",
          segmentId: "s:west",
          direction: "forward",
          fromJunctionId: "j:west",
          toJunctionId: "j:center",
          operatingClass: "local",
          laneIds: ["l:west-in"],
        },
        {
          id: "c:east-out",
          segmentId: "s:east",
          direction: "forward",
          fromJunctionId: "j:center",
          toJunctionId: "j:east",
          operatingClass: "local",
          laneIds: ["l:east-out"],
        },
        {
          id: "c:north-in",
          segmentId: "s:north",
          direction: "forward",
          fromJunctionId: "j:north",
          toJunctionId: "j:center",
          operatingClass: "local",
          laneIds: ["l:north-in"],
        },
        {
          id: "c:south-out",
          segmentId: "s:south",
          direction: "forward",
          fromJunctionId: "j:center",
          toJunctionId: "j:south",
          operatingClass: "local",
          laneIds: ["l:south-out"],
        },
      ],
      lanes: [
        {
          id: "l:west-in",
          carriagewayId: "c:west-in",
          ordinal: 0,
          kind: "through",
          permissions: 127,
          operatingState: "open",
          baseCapacityPerMinute: 600,
          freeFlowSpeedKph: 30,
        },
        {
          id: "l:east-out",
          carriagewayId: "c:east-out",
          ordinal: 0,
          kind: "through",
          permissions: 127,
          operatingState: "open",
          baseCapacityPerMinute: 600,
          freeFlowSpeedKph: 30,
        },
        {
          id: "l:north-in",
          carriagewayId: "c:north-in",
          ordinal: 0,
          kind: "through",
          permissions: 127,
          operatingState: "open",
          baseCapacityPerMinute: 600,
          freeFlowSpeedKph: 30,
        },
        {
          id: "l:south-out",
          carriagewayId: "c:south-out",
          ordinal: 0,
          kind: "through",
          permissions: 127,
          operatingState: "open",
          baseCapacityPerMinute: 600,
          freeFlowSpeedKph: 30,
        },
      ],
      movements: [
        {
          id: "m:west-through",
          junctionId: "j:center",
          fromCarriagewayId: "c:west-in",
          toCarriagewayId: "c:east-out",
          fromLaneIds: ["l:west-in"],
          toLaneIds: ["l:east-out"],
          turnKind: "through",
          permissions: 127,
          allowed: true,
          basePenaltyTicks: 0,
        },
        {
          id: "m:north-right",
          junctionId: "j:center",
          fromCarriagewayId: "c:north-in",
          toCarriagewayId: "c:east-out",
          fromLaneIds: ["l:north-in"],
          toLaneIds: ["l:east-out"],
          turnKind: "right",
          permissions: 127,
          allowed: true,
          basePenaltyTicks: 0,
        },
        {
          id: "m:north-through",
          junctionId: "j:center",
          fromCarriagewayId: "c:north-in",
          toCarriagewayId: "c:south-out",
          fromLaneIds: ["l:north-in"],
          toLaneIds: ["l:south-out"],
          turnKind: "through",
          permissions: 127,
          allowed: true,
          basePenaltyTicks: 0,
        },
      ],
    };

    test("stop control owns deterministic per-movement queues and discharges one eligible movement at a time", () => {
      const control = new IntersectionControlSystem();
      control.configure(NETWORK);
      control.setControlType("j:center", "stop");
      control.enqueue("m:west-through", {
        vehicleId: "vehicle:b",
        travelerWeight: 1,
        queuedTick: 1,
        priority: "normal",
      });
      control.enqueue("m:north-through", {
        vehicleId: "vehicle:a",
        travelerWeight: 1,
        queuedTick: 1,
        priority: "normal",
      });

      assert.equal(control.queueDemand("m:west-through"), 1);
      assert.equal(control.queueDemand("m:north-through"), 1);
      // All-way stops discharge slowly (shared single-lane headway), so step until
      // the next release; the order and one-movement-at-a-time rule are what matter.
      let tick = 1;
      const nextRelease = (): string[] => {
        for (let guard = 0; guard < 200; guard++) {
          const released = control.stepJunction("j:center", ++tick);
          if (released.length > 0) return released;
        }
        return [];
      };
      assert.deepEqual(nextRelease(), ["vehicle:a"]);
      control.removeVehicle("vehicle:a");
      assert.deepEqual(nextRelease(), ["vehicle:b"]);
    });

    test("signal control exposes protected and permissive movement permissions and deterministic phase service", () => {
      const control = new IntersectionControlSystem();
      control.configure(NETWORK);
      control.setControlType("j:center", "signal");

      assert.equal(
        control.movementPermission("m:west-through", 5),
        "protected",
      );
      assert.equal(
        control.movementPermission("m:north-through", 5),
        "prohibited",
      );
      assert.equal(
        control.movementPermission("m:north-right", 5),
        "permissive",
      );

      control.enqueue("m:west-through", {
        vehicleId: "vehicle:h",
        travelerWeight: 1,
        queuedTick: 1,
        priority: "normal",
      });
      control.enqueue("m:north-through", {
        vehicleId: "vehicle:v",
        travelerWeight: 1,
        queuedTick: 1,
        priority: "normal",
      });
      assert.deepEqual(control.stepJunction("j:center", 5), ["vehicle:h"]);
      control.removeVehicle("vehicle:h");
      assert.deepEqual(control.stepJunction("j:center", 45), ["vehicle:v"]);
    });

    test("3R acceptance: heavy two-approach demand clears faster under signals than all-way stop", () => {
      const served = (controlType: "stop" | "signal"): number => {
        const control = new IntersectionControlSystem();
        control.configure(NETWORK);
        control.setControlType("j:center", controlType);
        for (let i = 0; i < 40; i++) {
          for (const movement of ["m:west-through", "m:north-through"]) {
            control.enqueue(movement, {
              vehicleId: `${movement}:${i}`,
              travelerWeight: 1,
              queuedTick: 0,
              priority: "normal",
            });
          }
        }
        let released = 0;
        for (let tick = 1; tick <= 120; tick++) {
          for (const vehicleId of control.stepJunction("j:center", tick)) {
            control.removeVehicle(vehicleId);
            released++;
          }
        }
        return released;
      };
      const stop = served("stop");
      const signal = served("signal");
      console.log(`3R intersection throughput stop=${stop} signal=${signal}`);
      assert.ok(
        signal > stop,
        `signal ${signal} should out-serve stop ${stop}`,
      );
    });

    test("intersection state round-trips deterministically with pending releases intact", () => {
      const control = new IntersectionControlSystem();
      control.configure(NETWORK);
      control.setControlType("j:center", "signal");
      control.enqueue("m:west-through", {
        vehicleId: "vehicle:1",
        travelerWeight: 1,
        queuedTick: 1,
        priority: "emergency",
      });
      assert.deepEqual(control.stepJunction("j:center", 5), ["vehicle:1"]);
      const snapshot = control.snapshot();

      const restored = new IntersectionControlSystem();
      restored.configure(NETWORK);
      restored.restore(snapshot);
      assert.deepEqual(restored.snapshot(), snapshot);
      assert.deepEqual(restored.stepJunction("j:center", 6), ["vehicle:1"]);
      restored.removeVehicle("vehicle:1");
      assert.equal(restored.queueLength(), 0);
    });
  }
});

describe("transport2-types", () => {
  test("3R hierarchy contains all six classes", () => {
    assert.deepEqual(ROAD_CLASSES, [
      "local",
      "collector",
      "arterial",
      "avenue",
      "expressway",
      "highway",
    ]);
  });

  test("legacy lane counts are fixed", () => {
    assert.deepEqual(LEGACY_LANE_COUNT, {
      local: 1,
      collector: 2,
      arterial: 3,
    });
  });

  test("permission masks compose deterministically", () => {
    const mask = permissionMask("privateCar", "bus");
    assert.equal(hasPermission(mask, "privateCar"), true);
    assert.equal(hasPermission(mask, "heavyFreight"), false);
    assert.equal(
      intersectPermissions(mask, VEHICLE_PERMISSION.bus),
      VEHICLE_PERMISSION.bus,
    );
  });
});
