import assert from "node:assert/strict";
import { performance } from "node:perf_hooks";
import test, { describe } from "node:test";
import { type RoadType } from "../src/data/roads.ts";
import { SimulationCore } from "../src/simulation/core/SimulationCore.ts";
import { DemandSystem } from "../src/simulation/demand/DemandSystem.ts";
import { IntersectionSystem } from "../src/simulation/traffic/IntersectionSystem.ts";
import { PathfindingSystem } from "../src/simulation/traffic/PathfindingSystem.ts";
import { TrafficAnalytics } from "../src/simulation/traffic/TrafficAnalytics.ts";
import { TrafficSystem } from "../src/simulation/traffic/TrafficSystem.ts";
import { TransportationGraph } from "../src/simulation/traffic/TransportationGraph.ts";
import { type TripRequest } from "../src/simulation/traffic/TripGenerationSystem.ts";
import { TreasurySystem } from "../src/simulation/treasury/TreasurySystem.ts";
import { RoadSystem } from "../src/world/roads/RoadSystem.ts";
import {
  type TerrainCell,
  TerrainGrid,
} from "../src/world/terrain/TerrainGrid.ts";
import {
  buildComparisonCity,
  seedOccupiedParcelSites,
} from "./support/parcelTrafficFixture.ts";

describe("phase3-headless: pathfinding cache", () => {
  test("pathfinding cache handles 10,000 repeated real graph route requests", () => {
    const core = buildComparisonCity("collector", 333);
    core.step(100);
    core.transportationGraph.rebuildIfNeeded(core.roads);
    const start = core.transportationGraph.findNodeAt(3, 12);
    const end = core.transportationGraph.findNodeAt(33, 12);
    assert.ok(start && end);

    const beforeRequests = core.pathfinding.diagnostics.requests;
    const beforeHits = core.pathfinding.diagnostics.cacheHits;
    const started = performance.now();
    for (let i = 0; i < 10_000; i++) {
      const route = core.pathfinding.findRoute(
        core.transportationGraph,
        start.id,
        end.id,
        {
          edgeCost: (edge) => edge.freeFlowTicks,
          costKey: "headless-benchmark",
        },
      );
      assert.ok(route);
    }
    const elapsedMs = performance.now() - started;
    const requests = core.pathfinding.diagnostics.requests - beforeRequests;
    const hits = core.pathfinding.diagnostics.cacheHits - beforeHits;
    assert.equal(requests, 10_000);
    assert.ok(hits >= 9_999);
    assert.ok(Number.isFinite(elapsedMs) && elapsedMs >= 0);
    console.log(
      "PHASE3_PATHFINDING_BENCHMARK",
      JSON.stringify({
        elapsedMs: Number(elapsedMs.toFixed(2)),
        requests,
        hits,
        hitRatio: hits / requests,
      }),
    );
  });
});

describe("phase3-headless: road hierarchy", () => {
  function sampleTraffic(
    core: SimulationCore,
    warmupTicks = 5_000,
    sampleTicks = 5_000,
  ) {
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

  test("road hierarchy produces measurable transportation consequences in otherwise-equivalent cities", () => {
    const local = sampleTraffic(buildComparisonCity("local"));
    const arterial = sampleTraffic(buildComparisonCity("arterial"));

    assert.ok(
      local.completedTrips > 100,
      "local-road city should produce completed real trips",
    );
    assert.ok(
      arterial.completedTrips > 100,
      "arterial city should produce completed real trips",
    );
    assert.ok(
      local.averageCongestion > arterial.averageCongestion * 10,
      `${local.averageCongestion} should materially exceed ${arterial.averageCongestion}`,
    );
    assert.ok(local.averageSpeed < arterial.averageSpeed);
    assert.ok(local.averageCommuteTicks > arterial.averageCommuteTicks);
    assert.ok(local.averageJobAccessibility < arterial.averageJobAccessibility);
    assert.ok(local.residentialDemand < arterial.residentialDemand);

    console.log("PHASE3_COMPARISON", JSON.stringify({ local, arterial }));
  });
});

describe("traffic-simulation", () => {
  function flatTerrain(width = 20, height = 14): TerrainGrid {
    const cells: TerrainCell[] = Array.from({ length: width * height }, () => ({
      elevation: 0.5,
      water: false,
      buildable: true,
      biome: "grass" as const,
    }));
    return new TerrainGrid(width, height, cells);
  }

  function linearGraph(type: RoadType): {
    graph: TransportationGraph;
    roads: RoadSystem;
  } {
    const terrain = flatTerrain();
    const treasury = new TreasurySystem(100_000);
    const roads = new RoadSystem(terrain);
    roads.placePath(
      Array.from({ length: 8 }, (_, i) => ({ x: i + 2, y: 6 })),
      type,
      treasury,
    );
    const graph = new TransportationGraph();
    graph.rebuildIfNeeded(roads);
    return { graph, roads };
  }

  function trip(
    id: string,
    weight = 1,
    purpose: TripRequest["purpose"] = "commute",
  ): TripRequest {
    return {
      id,
      originBuildingId: "home",
      destinationBuildingId: "job",
      departureTick: 0,
      travelerWeight: weight,
      purpose,
    };
  }

  test("traffic vehicle progresses along a real route and records a completed outcome", () => {
    const { graph } = linearGraph("collector");
    const pathfinding = new PathfindingSystem();
    const intersections = new IntersectionSystem();
    const traffic = new TrafficSystem();
    const route = pathfinding.findRoute(
      graph,
      graph.findNodeAt(2, 6)!.id,
      graph.findNodeAt(9, 6)!.id,
    )!;
    const vehicleId = traffic.submitTrip(trip("t1"), route, 0);
    assert.ok(vehicleId);
    for (let tick = 1; tick <= 200 && traffic.activeVehicles.length > 0; tick++)
      traffic.step(graph, intersections, tick);
    assert.equal(traffic.activeVehicles.length, 0);
    const outcome = traffic.recentOutcomes.at(-1);
    assert.ok(outcome);
    assert.equal(outcome.tripId, "t1");
    assert.equal(outcome.success, true);
    assert.ok(outcome.actualTravelTicks >= outcome.freeFlowTicks);
  });

  test("same weighted traffic produces more congestion on local roads than arterials", () => {
    function loaded(type: RoadType): number {
      const { graph } = linearGraph(type);
      const pathfinding = new PathfindingSystem();
      const intersections = new IntersectionSystem();
      const traffic = new TrafficSystem();
      const route = pathfinding.findRoute(
        graph,
        graph.findNodeAt(2, 6)!.id,
        graph.findNodeAt(9, 6)!.id,
      )!;
      for (let i = 0; i < 10; i++)
        traffic.submitTrip(trip(`t${i}`, 6), route, 0);
      traffic.step(graph, intersections, 1);
      return Math.max(
        ...traffic.edgeMetrics.map((metric) => metric.congestion),
      );
    }
    assert.ok(loaded("local") > loaded("arterial"));
  });

  test("road demolition invalidates a queued vehicle and removes its intersection queue entry", () => {
    const terrain = flatTerrain();
    const treasury = new TreasurySystem(100_000);
    const roads = new RoadSystem(terrain);
    roads.placePath(
      [
        { x: 2, y: 6 },
        { x: 3, y: 6 },
        { x: 4, y: 6 },
        { x: 5, y: 6 },
        { x: 6, y: 6 },
      ],
      "local",
      treasury,
    );
    roads.placePath(
      [
        { x: 4, y: 5 },
        { x: 4, y: 6 },
        { x: 4, y: 7 },
      ],
      "local",
      treasury,
    );
    const graph = new TransportationGraph();
    graph.rebuildIfNeeded(roads);
    const pathfinding = new PathfindingSystem();
    const intersections = new IntersectionSystem();
    const traffic = new TrafficSystem();
    const route = pathfinding.findRoute(
      graph,
      graph.findNodeAt(2, 6)!.id,
      graph.findNodeAt(6, 6)!.id,
    )!;
    const vehicleId = traffic.submitTrip(trip("queued", 1), route, 0)!;
    for (let tick = 1; tick <= 100; tick++) {
      traffic.step(graph, intersections, tick);
      if (traffic.getVehicle(vehicleId)?.status === "queued") break;
    }
    assert.equal(traffic.getVehicle(vehicleId)?.status, "queued");
    assert.equal(intersections.queueLength(), 1);
    roads.remove(3, 6);
    graph.rebuildIfNeeded(roads);
    traffic.step(graph, intersections, 101);
    assert.equal(traffic.getVehicle(vehicleId), undefined);
    assert.equal(intersections.queueLength(), 0);
    assert.equal(traffic.recentOutcomes.at(-1)?.success, false);
  });

  test("traffic analytics turn delays and failures into lower purpose accessibility", () => {
    const analytics = new TrafficAnalytics();
    const healthy = analytics.evaluate(
      [],
      [
        {
          tripId: "c1",
          purpose: "commute",
          travelerWeight: 10,
          success: true,
          freeFlowTicks: 20,
          actualTravelTicks: 22,
        },
        {
          tripId: "s1",
          purpose: "shopping",
          travelerWeight: 5,
          success: true,
          freeFlowTicks: 10,
          actualTravelTicks: 11,
        },
      ],
      0,
    );
    const failing = analytics.evaluate(
      [],
      [
        {
          tripId: "c2",
          purpose: "commute",
          travelerWeight: 10,
          success: false,
          freeFlowTicks: 20,
          actualTravelTicks: 100,
        },
        {
          tripId: "s2",
          purpose: "shopping",
          travelerWeight: 5,
          success: true,
          freeFlowTicks: 10,
          actualTravelTicks: 50,
        },
      ],
      0,
    );
    assert.ok(healthy.jobAccessibility > failing.jobAccessibility);
    assert.ok(
      healthy.commercialAccessibility > failing.commercialAccessibility,
    );
    assert.ok(failing.delayedTripShare > healthy.delayedTripShare);
  });

  test("accessibility penalizes objectively longer successful trips even without relative congestion", () => {
    const analytics = new TrafficAnalytics();
    const slow = analytics.evaluate(
      [],
      [
        {
          tripId: "c-slow",
          purpose: "commute",
          travelerWeight: 10,
          success: true,
          freeFlowTicks: 140,
          actualTravelTicks: 140,
        },
        {
          tripId: "s-slow",
          purpose: "shopping",
          travelerWeight: 5,
          success: true,
          freeFlowTicks: 110,
          actualTravelTicks: 110,
        },
      ],
      0,
    );
    const fast = analytics.evaluate(
      [],
      [
        {
          tripId: "c-fast",
          purpose: "commute",
          travelerWeight: 10,
          success: true,
          freeFlowTicks: 60,
          actualTravelTicks: 60,
        },
        {
          tripId: "s-fast",
          purpose: "shopping",
          travelerWeight: 5,
          success: true,
          freeFlowTicks: 45,
          actualTravelTicks: 45,
        },
      ],
      0,
    );
    assert.ok(fast.jobAccessibility > slow.jobAccessibility);
    assert.ok(fast.commercialAccessibility > slow.commercialAccessibility);
  });

  test("traffic accessibility causally changes demand through the existing demand system", () => {
    const demand = new DemandSystem();
    const base = {
      population: 20,
      housingCapacity: 20,
      workforce: 10,
      employed: 10,
      totalJobs: 12,
      powerRatio: 1,
      waterRatio: 1,
      garbageRatio: 1,
      taxRates: { residential: 0.1, commercial: 0.1, industrial: 0.1 },
    } as const;
    const accessible = demand.evaluate({
      ...base,
      trafficJobAccessibility: 1,
      trafficCommercialAccessibility: 1,
    });
    const isolated = demand.evaluate({
      ...base,
      trafficJobAccessibility: 0,
      trafficCommercialAccessibility: 0,
    });
    assert.ok(accessible.residential > isolated.residential);
    assert.ok(accessible.commercial > isolated.commercial);
  });

  test("SimulationCore generates, routes, and advances traffic from the managed city loop", () => {
    const core = new SimulationCore({
      terrain: flatTerrain(22, 14),
      startingFunds: 250_000,
      seed: 33,
    });
    assert.equal(
      core.buildRoad(
        Array.from({ length: 16 }, (_, i) => ({ x: i + 2, y: 7 })),
        "collector",
      ).ok,
      true,
    );
    core.paintZone(
      [
        { x: 3, y: 6 },
        { x: 5, y: 6 },
        { x: 7, y: 6 },
      ],
      "residential",
    );
    core.paintZone(
      [
        { x: 10, y: 6 },
        { x: 12, y: 6 },
      ],
      "commercial",
    );
    core.paintZone(
      [
        { x: 14, y: 6 },
        { x: 16, y: 6 },
      ],
      "industrial",
    );
    assert.equal(core.placeUtility("power", 4, 8).ok, true);
    assert.equal(core.placeUtility("water", 8, 8).ok, true);
    assert.equal(core.placeUtility("landfill", 13, 8).ok, true);
    seedOccupiedParcelSites(
      core,
      [
        { x: 3, y: 6, zone: "residential" },
        { x: 5, y: 6, zone: "residential" },
        { x: 7, y: 6, zone: "residential" },
        { x: 10, y: 6, zone: "commercial" },
        { x: 12, y: 6, zone: "commercial" },
        { x: 14, y: 6, zone: "industrial" },
        { x: 16, y: 6, zone: "industrial" },
      ],
      24,
    );
    core.step(1600);
    assert.ok(
      core.cadastre.listParcels().length >= 7,
      "fixture must retain distinct canonical trip origins and destinations",
    );
    assert.ok(core.transportationGraph.edges.length > 0);
    // Car trips route through the 3R movement-aware dynamic router, not the legacy pathfinder.
    assert.ok(core.transportation3R.dynamicRouting.diagnostics.requests > 0);
    assert.ok(
      core.traffic.completedTrips + core.traffic.activeVehicles.length > 0,
    );
    assert.ok(
      core.trafficSnapshot.jobAccessibility >= 0 &&
        core.trafficSnapshot.jobAccessibility <= 1,
    );
    assert.ok(
      core.trafficSnapshot.commercialAccessibility >= 0 &&
        core.trafficSnapshot.commercialAccessibility <= 1,
    );
  });
});
