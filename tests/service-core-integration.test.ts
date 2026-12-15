import assert from "node:assert/strict";
import { performance } from "node:perf_hooks";
import test, { describe } from "node:test";
import { type RoadType } from "../src/data/roads.ts";
import { SERVICE_DEFINITIONS } from "../src/data/services.ts";
import { mapServiceOverlay } from "../src/rendering/ServiceOverlayLayer.ts";
import { locateServiceVehicle } from "../src/rendering/ServiceVehicleRenderer.ts";
import {
  hydrateCore,
  serializeCore as serializeCore__service_core_integration,
  serializeCoreV4 as serializeCore,
} from "../src/save/save.ts";
import { type Building } from "../src/simulation/buildings/BuildingSystem.ts";
import { SimulationCore } from "../src/simulation/core/SimulationCore.ts";
import { DemandSystem } from "../src/simulation/demand/DemandSystem.ts";
import { EconomySystem } from "../src/simulation/economy/EconomySystem.ts";
import { GarbageSystem } from "../src/simulation/garbage/GarbageSystem.ts";
import { EducationSystem } from "../src/simulation/services/EducationSystem.ts";
import { IncidentSystem } from "../src/simulation/services/IncidentSystem.ts";
import { NeighborhoodQualitySystem } from "../src/simulation/services/NeighborhoodQualitySystem.ts";
import { ServiceAccessibilitySystem } from "../src/simulation/services/ServiceAccessibilitySystem.ts";
import {
  type ServiceDemandSnapshot,
  ServiceDemandSystem,
} from "../src/simulation/services/ServiceDemandSystem.ts";
import {
  ServiceDispatchSystem,
  type ServiceJob,
} from "../src/simulation/services/ServiceDispatchSystem.ts";
import { ServiceFacilitySystem } from "../src/simulation/services/ServiceFacilitySystem.ts";
import { ServiceVehicleSystem } from "../src/simulation/services/ServiceVehicleSystem.ts";
import { WasteCollectionSystem } from "../src/simulation/services/WasteCollectionSystem.ts";
import { IntersectionSystem } from "../src/simulation/traffic/IntersectionSystem.ts";
import { PathfindingSystem } from "../src/simulation/traffic/PathfindingSystem.ts";
import { TransportationGraph } from "../src/simulation/traffic/TransportationGraph.ts";
import { TreasurySystem } from "../src/simulation/treasury/TreasurySystem.ts";
import { collectHudMetrics } from "../src/ui/Hud.ts";
import { inspectCell } from "../src/ui/Inspector.ts";
import { ToolController } from "../src/ui/ToolController.ts";
import { RoadSystem } from "../src/world/roads/RoadSystem.ts";
import {
  type TerrainCell,
  TerrainGrid,
} from "../src/world/terrain/TerrainGrid.ts";

function flatTerrain(width = 24, height = 14): TerrainGrid {
  const cells: TerrainCell[] = Array.from({ length: width * height }, () => ({
    elevation: 0.5,
    water: false,
    buildable: true,
    biome: "grass" as const,
  }));
  return new TerrainGrid(width, height, cells);
}

function building(
  id: string,
  x: number,
  y: number,
  zone: Building["zone"] = "residential",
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

describe("phase4-headless", () => {
  function flatTerrain(width = 30, height = 18): TerrainGrid {
    const cells: TerrainCell[] = Array.from({ length: width * height }, () => ({
      elevation: 0.5,
      water: false,
      buildable: true,
      biome: "grass" as const,
    }));
    return new TerrainGrid(width, height, cells);
  }

  function buildServiceCity(roadType: RoadType, seed = 123): SimulationCore {
    const core = new SimulationCore({
      terrain: flatTerrain(),
      seed,
      startingFunds: 2_000_000,
    });
    assert.equal(
      core.buildRoad(
        Array.from({ length: 25 }, (_, i) => ({ x: i + 2, y: 9 })),
        roadType,
      ).ok,
      true,
    );
    const buildings = [] as Parameters<typeof core.buildings.restore>[0];
    const mutable = [] as Array<
      Parameters<typeof core.buildings.restore>[0][number]
    >;
    for (let i = 0; i < 8; i++)
      mutable.push({
        id: `home:${i}`,
        lotId: `lot:home:${i}`,
        x: 14 + i,
        y: 8,
        zone: "residential",
        definitionId: "residential_cottage",
        status: "occupied",
        constructionStartedTick: 0,
        completionTick: 0,
      });
    mutable.push({
      id: "shop:1",
      lotId: "lot:shop:1",
      x: 22,
      y: 10,
      zone: "commercial",
      definitionId: "commercial_shop",
      status: "occupied",
      constructionStartedTick: 0,
      completionTick: 0,
    });
    mutable.push({
      id: "factory:1",
      lotId: "lot:factory:1",
      x: 23,
      y: 10,
      zone: "industrial",
      definitionId: "industrial_workshop",
      status: "occupied",
      constructionStartedTick: 0,
      completionTick: 0,
    });
    core.buildings.restore(mutable);
    core.population.restore(70);
    core.utilities.restore(
      [
        { id: "utility:1", type: "power", x: 8, y: 10 },
        { id: "utility:2", type: "water", x: 9, y: 10 },
      ],
      3,
    );
    core.services.restore(
      [
        {
          id: "service:1",
          type: "fire_station",
          department: "fire",
          x: 2,
          y: 10,
        },
        {
          id: "service:2",
          type: "police_station",
          department: "police",
          x: 3,
          y: 10,
        },
        {
          id: "service:3",
          type: "clinic",
          department: "healthcare",
          x: 4,
          y: 10,
        },
        {
          id: "service:4",
          type: "elementary_school",
          department: "education",
          x: 5,
          y: 10,
        },
        {
          id: "service:5",
          type: "landfill",
          department: "garbage",
          x: 6,
          y: 10,
        },
      ],
      {},
      6,
      1,
    );
    core.serviceVehicles.syncFleet(core.services);
    core.incidents.createIncident(
      "fire",
      mutable[0]!,
      0.85,
      0,
      core.serviceDispatch,
    );
    return core;
  }

  function stableHash(value: unknown): string {
    const text = JSON.stringify(value);
    let hash = 0x811c9dc5;
    for (let i = 0; i < text.length; i++) {
      hash ^= text.charCodeAt(i);
      hash = Math.imul(hash, 0x01000193) >>> 0;
    }
    return hash.toString(16).padStart(8, "0");
  }

  function runServiceScenario(roadType: RoadType) {
    const core = buildServiceCity(roadType);
    let fireArrivalTick = 0;
    for (let i = 0; i < 1_200; i++) {
      core.step(1);
      const fireJob = core.serviceDispatch
        .listJobs()
        .find((job) => job.type === "fire_response");
      if (!fireArrivalTick && fireJob?.arrivalTick)
        fireArrivalTick = fireJob.arrivalTick;
    }
    return {
      fireArrivalTick,
      serviceQuality: core.neighborhoodSnapshot.citywideServiceQuality,
      educationQuality: core.educationSnapshot.educationServiceRatio,
      garbageBacklog: core.garbageSnapshot.backlog,
      processedWaste: core.wasteCollection.processedTotal,
      waitingJobs: core.serviceDispatch
        .listJobs()
        .filter((job) => job.status === "waiting").length,
      completedJobs: core.serviceDispatch
        .listJobs()
        .filter((job) => job.status === "completed").length,
      residentialDemand: core.demandSnapshot.residential,
      commercialDemand: core.demandSnapshot.commercial,
    };
  }

  test("otherwise-equivalent neighborhoods with better roads receive materially better public-service outcomes", () => {
    const local = runServiceScenario("local");
    const arterial = runServiceScenario("arterial");
    assert.ok(
      local.fireArrivalTick > arterial.fireArrivalTick,
      `${local.fireArrivalTick} should exceed ${arterial.fireArrivalTick}`,
    );
    assert.ok(arterial.processedWaste > local.processedWaste);
    assert.ok(arterial.garbageBacklog < local.garbageBacklog);
    assert.ok(arterial.completedJobs > local.completedJobs);
    assert.ok(arterial.waitingJobs <= local.waitingJobs);
    assert.ok(arterial.serviceQuality > local.serviceQuality + 0.1);
    assert.ok(arterial.educationQuality > local.educationQuality);
    assert.ok(arterial.residentialDemand > local.residentialDemand);
    assert.ok(arterial.commercialDemand > local.commercialDemand);
    console.log("PHASE4_COMPARISON", JSON.stringify({ local, arterial }));
  });

  test("same Phase 4 city, seed, incidents, and commands produce identical V4 state hashes", () => {
    const first = buildServiceCity("collector", 777);
    const second = buildServiceCity("collector", 777);
    first.step(1_500);
    second.step(1_500);
    const firstHash = stableHash(serializeCore(first));
    const secondHash = stableHash(serializeCore(second));
    assert.equal(firstHash, secondHash);
    console.log("PHASE4_DETERMINISTIC_HASH", firstHash);
  });

  test("service accessibility reuses the Phase 3 route cache under repeated real network requests", () => {
    const core = buildServiceCity("collector", 444);
    core.step(20);
    const home = core.buildings.getById("home:0")!;
    const beforeRequests = core.pathfinding.diagnostics.requests;
    const beforeHits = core.pathfinding.diagnostics.cacheHits;
    const started = performance.now();
    for (let i = 0; i < 5_000; i++) {
      const result = core.serviceAccessibility.evaluateBuilding(
        "fire",
        home,
        1,
        core.services,
        core.transportationGraph,
        core.pathfinding,
        (edge) => edge.freeFlowTicks,
        { costKey: "phase4-service-benchmark" },
      );
      assert.equal(result.reachable, true);
    }
    const elapsedMs = performance.now() - started;
    const requests = core.pathfinding.diagnostics.requests - beforeRequests;
    const hits = core.pathfinding.diagnostics.cacheHits - beforeHits;
    assert.equal(requests, 5_000);
    assert.ok(hits >= 4_999);
    console.log(
      "PHASE4_PATHFINDING_BENCHMARK",
      JSON.stringify({
        elapsedMs: Number(elapsedMs.toFixed(2)),
        requests,
        hits,
        hitRatio: hits / requests,
      }),
    );
  });

  test("2,000 active public-service ticks remain finite and expose agent/queue diagnostics", () => {
    const core = buildServiceCity("collector", 999);
    const started = performance.now();
    core.step(2_000);
    const elapsedMs = performance.now() - started;
    const serviceVehicles = core.serviceVehicles.listVehicles();
    const jobs = core.serviceDispatch.listJobs();
    assert.ok(
      Number.isFinite(core.neighborhoodSnapshot.citywideServiceQuality),
    );
    assert.ok(Number.isFinite(core.garbageSnapshot.backlog));
    assert.ok(Number.isFinite(core.educationSnapshot.educationServiceRatio));
    assert.ok(serviceVehicles.length > 0);
    assert.ok(jobs.length > 0);
    assert.equal(serializeCore(core).saveVersion, 4);
    console.log(
      "PHASE4_SERVICE_BENCHMARK",
      JSON.stringify({
        elapsedMs: Number(elapsedMs.toFixed(2)),
        msPer1000Ticks: Number((elapsedMs / 2).toFixed(2)),
        serviceVehicles: serviceVehicles.length,
        activeServiceVehicles: serviceVehicles.filter(
          (vehicle) => !["idle", "unavailable"].includes(vehicle.state),
        ).length,
        jobs: jobs.length,
        waitingJobs: jobs.filter((job) => job.status === "waiting").length,
        intersectionQueues: Object.values(core.intersections.snapshot()).reduce(
          (sum, approaches) =>
            sum +
            approaches.reduce(
              (inner, approach) => inner + approach.entries.length,
              0,
            ),
          0,
        ),
      }),
    );
  });
});

describe("service-accessibility", () => {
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

  test("service demand derives deterministic fire, police, healthcare, education, and waste loads from real city state", () => {
    const system = new ServiceDemandSystem();
    const buildings = [
      building("home-a", 3, 5, "residential"),
      building("home-b", 4, 5, "residential"),
      building("shop", 8, 5, "commercial"),
      building("factory", 10, 5, "industrial"),
    ];
    const input = {
      population: 20,
      workforce: 10,
      unemployed: 4,
      utilityByBuilding: {
        "home-a": { power: 1, water: 1 },
        "home-b": { power: 1, water: 0.5 },
        shop: { power: 1, water: 1 },
        factory: { power: 1, water: 1 },
      },
      wasteByBuilding: { "home-a": 0, "home-b": 5, shop: 1, factory: 8 },
      unresolvedByBuilding: {},
      priorAccessByBuilding: {},
    };
    const first = system.evaluate(buildings, input);
    const second = system.evaluate(buildings, input);
    assert.deepEqual(second, first);
    assert.equal(first.eligibleStudents, 4);
    assert.equal(
      Object.values(first.perBuilding).reduce(
        (sum, item) => sum + item.educationStudents,
        0,
      ),
      4,
    );
    assert.ok(
      first.perBuilding.factory!.fire > first.perBuilding["home-a"]!.fire,
    );
    assert.ok(
      first.perBuilding.shop!.police > first.perBuilding["home-a"]!.police,
    );
    assert.ok(
      first.perBuilding["home-b"]!.healthcare >
        first.perBuilding["home-a"]!.healthcare,
    );
    assert.equal(first.perBuilding.factory!.garbage, 8);
  });

  function accessibilityFixture() {
    const terrain = flatTerrain();
    const treasury = new TreasurySystem(500_000);
    const roads = new RoadSystem(terrain);
    const services = new ServiceFacilitySystem(terrain, roads);
    const graph = new TransportationGraph();
    const pathfinding = new PathfindingSystem();
    const accessibility = new ServiceAccessibilitySystem();
    return {
      terrain,
      treasury,
      roads,
      services,
      graph,
      pathfinding,
      accessibility,
    };
  }

  test("network accessibility ignores a closer disconnected facility and selects a farther reachable facility", () => {
    const { treasury, roads, services, graph, pathfinding, accessibility } =
      accessibilityFixture();
    roads.placePath(
      Array.from({ length: 10 }, (_, i) => ({ x: i + 2, y: 6 })),
      "collector",
      treasury,
    );
    roads.placePath(
      [
        { x: 14, y: 5 },
        { x: 15, y: 5 },
      ],
      "collector",
      treasury,
    );
    graph.rebuildIfNeeded(roads);
    services.restore(
      [
        {
          id: "service:1",
          type: "fire_station",
          department: "fire",
          x: 14,
          y: 4,
        },
        {
          id: "service:2",
          type: "fire_station",
          department: "fire",
          x: 10,
          y: 5,
        },
      ],
      {},
      3,
    );
    const target = building("home", 3, 5, "residential");
    const result = accessibility.evaluateBuilding(
      "fire",
      target,
      1,
      services,
      graph,
      pathfinding,
      (edge) => edge.freeFlowTicks,
    );
    assert.equal(result.reachable, true);
    assert.equal(result.facilityId, "service:2");
    assert.ok(result.travelTicks > 0);
    assert.ok(result.serviceAccess > 0);
  });

  test("service candidate selection uses travel time before straight-line distance", () => {
    const { treasury, roads, services, graph, pathfinding, accessibility } =
      accessibilityFixture();
    // target frontage at (2,7); nearer station on slow local branch, farther station along arterial branch.
    roads.placePath(
      [
        { x: 2, y: 7 },
        { x: 3, y: 7 },
        { x: 4, y: 7 },
        { x: 5, y: 7 },
        { x: 6, y: 7 },
      ],
      "local",
      treasury,
    );
    roads.placePath(
      [
        { x: 2, y: 7 },
        { x: 2, y: 8 },
        { x: 3, y: 8 },
        { x: 4, y: 8 },
        { x: 5, y: 8 },
        { x: 6, y: 8 },
        { x: 7, y: 8 },
      ],
      "arterial",
      treasury,
    );
    graph.rebuildIfNeeded(roads);
    services.restore(
      [
        {
          id: "service:1",
          type: "clinic",
          department: "healthcare",
          x: 6,
          y: 6,
        },
        {
          id: "service:2",
          type: "clinic",
          department: "healthcare",
          x: 7,
          y: 9,
        },
      ],
      {},
      3,
    );
    const target = building("home", 2, 6, "residential");
    const result = accessibility.evaluateBuilding(
      "healthcare",
      target,
      2,
      services,
      graph,
      pathfinding,
      (edge) => edge.freeFlowTicks,
    );
    assert.equal(result.facilityId, "service:2");
  });

  test("service accessibility is zero when no compatible facility has a road route", () => {
    const { treasury, roads, services, graph, pathfinding, accessibility } =
      accessibilityFixture();
    roads.placePath(
      [
        { x: 2, y: 6 },
        { x: 3, y: 6 },
      ],
      "local",
      treasury,
    );
    roads.placePath(
      [
        { x: 10, y: 6 },
        { x: 11, y: 6 },
      ],
      "local",
      treasury,
    );
    graph.rebuildIfNeeded(roads);
    services.restore(
      [
        {
          id: "service:1",
          type: "police_station",
          department: "police",
          x: 10,
          y: 5,
        },
      ],
      {},
      2,
    );
    const result = accessibility.evaluateBuilding(
      "police",
      building("home", 2, 5, "residential"),
      1,
      services,
      graph,
      pathfinding,
      (edge) => edge.freeFlowTicks,
    );
    assert.equal(result.reachable, false);
    assert.equal(result.facilityId, null);
    assert.equal(result.accessibility, 0);
    assert.equal(result.serviceAccess, 0);
  });
});

describe("service-core-integration", () => {
  const serializeCore = serializeCore__service_core_integration;

  function flatTerrain(width = 32, height = 18): TerrainGrid {
    const cells: TerrainCell[] = Array.from({ length: width * height }, () => ({
      elevation: 0.5,
      water: false,
      buildable: true,
      biome: "grass" as const,
    }));
    return new TerrainGrid(width, height, cells);
  }

  function home(id: string, x: number, y: number): Building {
    return {
      id,
      lotId: `lot:${id}`,
      x,
      y,
      zone: "residential",
      definitionId: "residential_fixture",
      status: "occupied",
      constructionStartedTick: 0,
      completionTick: 0,
    };
  }

  test("neighborhood quality uses the documented weighted service formula and bounded modifiers", () => {
    const quality = new NeighborhoodQualitySystem();
    const snapshot = quality.evaluate([home("h", 3, 3)], {
      accessByBuilding: {
        h: {
          fire: 1,
          police: 0.8,
          healthcare: 0.6,
          education: 0.5,
          garbage: 0.4,
        },
      },
      incidentOutcome: { fire: 1, police: 0.5, healthcare: 0.75 },
      wasteByBuilding: { h: 6 },
    });
    const h = snapshot.perBuilding.h!;
    const expected =
      0.22 * h.fireSafety +
      0.22 * h.policeSafety +
      0.22 * h.healthcareAccess +
      0.2 * h.educationAccess +
      0.14 * h.garbageCleanliness;
    assert.ok(Math.abs(h.combinedServiceQuality - expected) < 1e-9);
    assert.equal(snapshot.citywideServiceQuality, h.combinedServiceQuality);
    assert.ok(quality.residentialDemandModifier(0) >= -0.25);
    assert.ok(quality.residentialDemandModifier(1) <= 0.15);
    assert.ok(
      quality.commercialDemandModifier(0, 0) <
        quality.commercialDemandModifier(1, 1),
    );
  });

  test("demand consumes service quality as a bounded explicit modifier", () => {
    const demand = new DemandSystem();
    const base = {
      population: 30,
      housingCapacity: 40,
      workforce: 15,
      employed: 12,
      totalJobs: 16,
      powerRatio: 1,
      waterRatio: 1,
      garbageRatio: 1,
      taxRates: { residential: 0.1, commercial: 0.1, industrial: 0.1 },
      trafficJobAccessibility: 1,
      trafficCommercialAccessibility: 1,
    } as const;
    const poor = demand.evaluate({
      ...base,
      serviceQuality: 0.2,
      commercialServiceQuality: 0.2,
    });
    const strong = demand.evaluate({
      ...base,
      serviceQuality: 0.95,
      commercialServiceQuality: 0.95,
    });
    assert.ok(strong.residential > poor.residential);
    assert.ok(strong.commercial > poor.commercial);
  });

  test("economy reports utility and public-service operating costs separately without negative cash", () => {
    const treasury = new TreasurySystem(100);
    const economy = new EconomySystem();
    const result = economy.settle(
      treasury,
      { total: 20, residential: 10, commercial: 5, industrial: 5 },
      60,
      80,
    );
    assert.equal(result.utilityOperatingCost, 60);
    assert.equal(result.serviceOperatingCost, 80);
    assert.equal(result.facilityOperatingCost, 140);
    assert.equal(result.paidOperatingCost, 120);
    assert.equal(result.unpaidOperatingCost, 20);
    assert.equal(treasury.balance, 0);
  });

  test("unpaid service obligations reduce facility operational effectiveness rather than disappearing", () => {
    const core = new SimulationCore({
      terrain: flatTerrain(),
      startingFunds: 500_000,
      seed: 4,
    });
    core.buildRoad(
      [
        { x: 2, y: 8 },
        { x: 3, y: 8 },
        { x: 4, y: 8 },
      ],
      "local",
    );
    assert.equal(core.placeServiceFacility("fire_station", 3, 7).ok, true);
    const station = core.services.listFacilities()[0]!;
    const funded = core.services.effectiveCapacity(station.id);
    // 4R institutions: a fiscal shortfall works through the operating budget, so
    // staff attrition and deferred maintenance cut output over the next shifts.
    core.services.setFiscalPaymentRatio(0.5);
    for (let shift = 0; shift < 12; shift++)
      core.civicInstitutions.advance(shift * 25, { unemployedResidents: 0 });
    assert.ok(core.services.effectiveCapacity(station.id) < funded);
    assert.ok(core.services.activeVehicleCount(station.id) <= 1);
    assert.ok(
      core.services.legacyFundingEffectiveness("fire") < 1,
      "legacy funding formula still reflects the shortfall",
    );
  });

  test("congestion raises service route cost while emergency priority still reduces the congestion penalty", () => {
    const core = new SimulationCore({
      terrain: flatTerrain(),
      startingFunds: 500_000,
      seed: 5,
    });
    core.buildRoad(
      Array.from({ length: 18 }, (_, i) => ({ x: i + 2, y: 8 })),
      "local",
    );
    core.transportationGraph.rebuildIfNeeded(core.roads);
    const edge = core.transportationGraph.edges[0]!;
    const free = edge.freeFlowTicks;
    core.traffic.restoreState({
      vehicles: Array.from({ length: 8 }, (_, i) => ({
        id: `v${i}`,
        tripId: `t${i}`,
        purpose: "commute" as const,
        travelerWeight: 8,
        originBuildingId: "a",
        destinationBuildingId: "b",
        edgeIds: [edge.id],
        currentEdgeIndex: 0,
        edgeProgressTicks: 0,
        departureTick: 0,
        accumulatedDelayTicks: 0,
        freeFlowTicks: free,
        status: "moving" as const,
      })),
      outcomes: [],
      nextVehicleId: 9,
      completedTrips: 0,
      failedTrips: 0,
      congestionEpoch: 0,
    });
    core.traffic.refreshMetrics(core.transportationGraph);
    const congested = core.traffic.getEdgeTravelTime(edge);
    assert.ok(congested > free);
    const emergencyCost = free + (congested - free) * 0.55;
    assert.ok(emergencyCost > free && emergencyCost < congested);
  });

  test("SimulationCore advances the full public-service loop and exposes real service snapshots", () => {
    const core = new SimulationCore({
      terrain: flatTerrain(),
      startingFunds: 800_000,
      seed: 11,
    });
    core.buildRoad(
      Array.from({ length: 22 }, (_, i) => ({ x: i + 2, y: 9 })),
      "collector",
    );
    core.buildings.restore([
      home("home", 18, 8),
      { ...home("shop", 17, 8), zone: "commercial" },
    ]);
    core.population.restore(20);
    core.transportationGraph.rebuildIfNeeded(core.roads);
    assert.equal(core.placeUtility("power", 13, 8).ok, true);
    assert.equal(core.placeUtility("water", 14, 8).ok, true);
    for (const [type, x] of [
      ["fire_station", 3],
      ["police_station", 5],
      ["clinic", 7],
      ["elementary_school", 9],
      ["landfill", 11],
    ] as const) {
      assert.equal(core.placeServiceFacility(type, x, 8).ok, true);
    }
    core.step(220);
    assert.equal(core.serviceVehicles.listVehicles().length > 0, true);
    assert.equal(
      core.serviceDemandSnapshot.eligibleStudents,
      Math.round(core.population.population * 0.18),
    );
    assert.ok(core.serviceDemandSnapshot.eligibleStudents > 0);
    assert.ok(core.educationSnapshot.educationServiceRatio > 0);
    assert.ok(core.neighborhoodSnapshot.citywideServiceQuality > 0);
    assert.ok(core.wasteCollection.totalBacklog() >= 0);
    assert.ok(Number.isFinite(core.demandSnapshot.residential));
    assert.ok(core.economySnapshot.serviceOperatingCost > 0);
  });

  test("routed garbage backlog does not hard-stop initial migration before the first collection route can complete", () => {
    const core = new SimulationCore({
      terrain: flatTerrain(40, 24),
      startingFunds: 1_500_000,
      seed: 2026,
    });
    core.buildRoad(
      Array.from({ length: 34 }, (_, i) => ({ x: i + 2, y: 12 })),
      "collector",
    );
    for (const x of [3, 5, 7, 9, 11, 13, 15, 17, 19, 21])
      core.paintZone([{ x, y: 11 }], "residential");
    for (const x of [24, 26, 28]) core.paintZone([{ x, y: 11 }], "commercial");
    for (const x of [29, 31, 33]) core.paintZone([{ x, y: 11 }], "industrial");
    for (const x of [22, 25])
      assert.equal(core.placeUtility("power", x, 13).ok, true);
    for (const x of [28, 31])
      assert.equal(core.placeUtility("water", x, 13).ok, true);
    for (const [type, x] of [
      ["fire_station", 4],
      ["police_station", 7],
      ["clinic", 10],
      ["elementary_school", 13],
      ["landfill", 16],
      ["recycling_center", 19],
    ] as const) {
      assert.equal(core.placeServiceFacility(type, x, 13).ok, true);
    }
    assert.equal(
      core.cadastre.listParcels().length,
      16,
      "garbage fixture must retain independent canonical development sites",
    );
    core.step(250);
    assert.ok(core.buildings.occupied().length >= 10);
    assert.ok(
      core.garbageSnapshot.backlog > 0,
      "collection should have real in-flight backlog",
    );
    assert.ok(
      core.population.population > 0,
      "temporary routed waste backlog must not make a serviced city permanently uninhabitable",
    );
  });

  test("routed waste preserves the inherited 50-tick building generation cadence", () => {
    const core = new SimulationCore({
      terrain: flatTerrain(),
      startingFunds: 500_000,
      seed: 88,
    });
    core.buildRoad(
      [
        { x: 2, y: 9 },
        { x: 3, y: 9 },
        { x: 4, y: 9 },
      ],
      "local",
    );
    core.buildings.restore([home("cadence-home", 3, 8)]);
    core.step(49);
    assert.equal(
      core.wasteCollection.getBuildingWaste("cadence-home")
        ?.currentCollectibleWaste ?? 0,
      0,
    );
    core.step(1);
    assert.equal(
      core.wasteCollection.getBuildingWaste("cadence-home")
        ?.currentCollectibleWaste,
      2,
    );
  });

  // ---- 4R Civic Institutions acceptance.
  {
    function stationCity(): { core: SimulationCore; stationId: string } {
      const core = new SimulationCore({
        terrain: flatTerrain(),
        startingFunds: 2_000_000,
        seed: 21,
      });
      core.buildRoad(
        Array.from({ length: 20 }, (_, i) => ({ x: i + 2, y: 8 })),
        "local",
      );
      assert.equal(core.placeServiceFacility("fire_station", 3, 7).ok, true);
      return { core, stationId: core.services.listFacilities()[0]!.id };
    }

    function withStaff(
      core: SimulationCore,
      facilityId: string,
      staff: number,
      condition = 100,
      fleetCondition = 100,
    ): void {
      core.civicInstitutions.syncFacilities();
      const snapshot = core.civicInstitutions.snapshot();
      core.civicInstitutions.restore({
        lastShiftTick: snapshot.lastShiftTick,
        facilities: snapshot.facilities.map((record) =>
          record.facilityId === facilityId
            ? { facilityId, staff, condition, fleetCondition }
            : record,
        ),
      });
      core.serviceVehicles.syncFleet(core.services);
    }

    test("4R: facility capacity and vehicles cannot exist without staff, and scale with staffing", () => {
      const { core, stationId } = stationCity();
      const opening = core.civicInstitutions.view(
        core.services.getFacility(stationId)!,
      );
      assert.equal(
        opening.staff,
        6,
        "a new station opens with its regional opening crew",
      );
      withStaff(core, stationId, 0);
      assert.equal(core.services.effectiveCapacity(stationId), 0);
      assert.equal(core.services.activeVehicleCount(stationId), 0);
      assert.equal(
        core.serviceVehicles.availableVehicleIds(stationId).length,
        0,
      );
      withStaff(core, stationId, 4);
      const partial = core.services.effectiveCapacity(stationId);
      assert.equal(core.services.activeVehicleCount(stationId), 1);
      withStaff(core, stationId, 12);
      assert.ok(core.services.effectiveCapacity(stationId) > partial);
      assert.equal(core.services.activeVehicleCount(stationId), 2);
      assert.ok(core.services.fundingEffectiveness("fire") > 0.99);
    });

    test("4R: hiring is bounded by the labor pool and funding; maintenance budget drives condition", () => {
      const { core, stationId } = stationCity();
      const station = () =>
        core.civicInstitutions.view(core.services.getFacility(stationId)!);
      for (let shift = 0; shift < 10; shift++)
        core.civicInstitutions.advance(shift * 25, { unemployedResidents: 0 });
      assert.equal(
        station().staff,
        6,
        "without unemployed residents only the regional share can be recruited",
      );
      for (let shift = 10; shift < 20; shift++)
        core.civicInstitutions.advance(shift * 25, {
          unemployedResidents: 500,
        });
      assert.equal(
        station().staff,
        12,
        "a local labor pool fills the funded target",
      );
      core.setServiceFunding("fire", 150);
      for (let shift = 20; shift < 30; shift++)
        core.civicInstitutions.advance(shift * 25, {
          unemployedResidents: 500,
        });
      assert.equal(
        station().staff,
        15,
        "overfunding staffs up to 125% of the requirement",
      );

      core.setServiceFunding("fire", 50);
      for (let shift = 30; shift < 230; shift++)
        core.civicInstitutions.advance(shift * 25, {
          unemployedResidents: 500,
        });
      const neglected = station();
      assert.equal(neglected.staff, 6);
      assert.ok(
        neglected.condition < 90,
        `condition ${neglected.condition} should decay when underfunded`,
      );
      assert.ok(neglected.fleetCondition < 40);
      assert.ok(
        neglected.vehiclesInService < 2,
        "a worn-out fleet takes vehicles out of service",
      );
      assert.ok(
        ["staff", "condition", "fleet"].includes(neglected.limitingFactor),
      );
    });

    test("4R: staffing measurably changes dispatch outcomes and a unit is never double-booked", () => {
      const run = (staff: number) => {
        const { core, stationId } = stationCity();
        withStaff(core, stationId, staff);
        const targets: Building[] = [16, 18, 20].map((x, index) => ({
          id: `b${index}`,
          lotId: `l${index}`,
          x,
          y: 9,
          zone: "residential",
          definitionId: "residential_fixture",
          status: "occupied",
          constructionStartedTick: 0,
          completionTick: 0,
        }));
        for (const target of targets)
          core.serviceDispatch.createJob("fire_response", target.id, 1, 0.8);
        core.transportationGraph.rebuildIfNeeded(core.roads);
        core.serviceDispatch.assignWaiting(
          targets,
          core.services,
          core.serviceVehicles,
          core.transportationGraph,
          core.pathfinding,
          (edge) => edge.freeFlowTicks,
          1,
        );
        const assigned = core.serviceDispatch
          .listJobs()
          .filter((job) => job.assignedVehicleId);
        return {
          assigned,
          vehicles: core.services.activeVehicleCount(stationId),
          turnaround: core.services.fundingEffectiveness("fire"),
        };
      };
      const thin = run(4);
      const full = run(12);
      assert.equal(
        thin.assigned.length,
        1,
        "one crewed engine answers one call",
      );
      assert.equal(full.assigned.length, 2);
      for (const result of [thin, full]) {
        const units = result.assigned.map((job) => job.assignedVehicleId);
        assert.equal(
          new Set(units).size,
          units.length,
          "no unit is assigned to two incidents",
        );
        assert.ok(units.length <= result.vehicles);
      }
      assert.ok(
        full.turnaround > thin.turnaround,
        "better staffing shortens dispatch turnaround",
      );
    });

    test("4R: hospitals are healthcare institutions with beds, staff and an ambulance fleet", () => {
      const core = new SimulationCore({
        terrain: flatTerrain(),
        startingFunds: 2_000_000,
        seed: 22,
      });
      core.buildRoad(
        Array.from({ length: 10 }, (_, i) => ({ x: i + 2, y: 8 })),
        "local",
      );
      assert.equal(core.placeServiceFacility("hospital", 5, 7).ok, true);
      const hospital = core.services.listFacilities()[0]!;
      assert.equal(hospital.department, "healthcare");
      const view = core.civicInstitutions.view(hospital);
      assert.equal(view.physicalCapacity, 80);
      assert.equal(view.fleetSize, 3);
      assert.ok(view.vehiclesInService >= 1);
    });
  }

  // ---- 4R.2 healthcare intake and 4R.3 school classrooms.
  {
    function institutionCity(
      type: "clinic" | "elementary_school",
      staff: number,
    ): { core: SimulationCore; facilityId: string } {
      const core = new SimulationCore({
        terrain: flatTerrain(),
        startingFunds: 2_000_000,
        seed: 23,
      });
      core.buildRoad(
        Array.from({ length: 12 }, (_, i) => ({ x: i + 2, y: 8 })),
        "local",
      );
      assert.equal(core.placeServiceFacility(type, 5, 7).ok, true);
      const facilityId = core.services.listFacilities()[0]!.id;
      core.civicInstitutions.restore({
        lastShiftTick: -1,
        facilities: [
          { facilityId, staff, condition: 100, fleetCondition: 100 },
        ],
      });
      return { core, facilityId };
    }

    test("4R.3: school seats need teachers, and crowded classes lower teaching quality", () => {
      const seats = (staff: number) => {
        const { core, facilityId } = institutionCity(
          "elementary_school",
          staff,
        );
        const school = core.services.getFacility(facilityId)!;
        return {
          view: core.civicInstitutions.view(school),
          quality: (enrolled: number) =>
            core.civicInstitutions.schoolQuality(school, enrolled),
        };
      };
      assert.equal(seats(0).view.effectiveCapacity, 0, "no teachers, no seats");
      const half = seats(6);
      assert.deepEqual(
        [half.view.classrooms, half.view.teachers, half.view.effectiveCapacity],
        [5, 2, 64],
      );
      const full = seats(12);
      assert.deepEqual(
        [full.view.teachers, full.view.effectiveCapacity],
        [5, 160],
      );
      assert.equal(full.quality(120), 1, "design class size of 24");
      assert.equal(full.quality(160), 0.75, "every class at the maximum of 32");
      assert.ok(
        half.quality(64) < full.quality(64),
        "fewer teachers means bigger classes for the same pupils",
      );
    });

    test("4R.2: patients wait for staffed beds, long waits cut the healthcare outcome, and the queue is bounded", () => {
      const { core, facilityId } = institutionCity("clinic", 14);
      const clinic = core.services.getFacility(facilityId)!;
      assert.equal(core.civicInstitutions.intakeView(clinic).beds, 20);
      for (let i = 0; i < 25; i++)
        assert.equal(
          core.civicInstitutions.admitAmbulancePatient(facilityId, 0, 0),
          true,
        );
      core.civicInstitutions.advanceIntake(0);
      assert.deepEqual(core.civicInstitutions.intakeView(clinic), {
        beds: 20,
        occupiedBeds: 20,
        waitingPatients: 5,
      });
      assert.equal(core.civicInstitutions.healthcareOutcomeFactor(), 1);
      core.civicInstitutions.advanceIntake(100);
      assert.deepEqual(
        core.civicInstitutions.intakeView(clinic),
        { beds: 20, occupiedBeds: 5, waitingPatients: 0 },
        "discharges free beds for the queue",
      );
      assert.ok(core.civicInstitutions.healthcareTotals().recentWaitTicks > 0);
      assert.ok(core.civicInstitutions.healthcareOutcomeFactor() < 1);

      const unstaffed = institutionCity("clinic", 0);
      const empty = unstaffed.core.services.getFacility(unstaffed.facilityId)!;
      unstaffed.core.civicInstitutions.admitAmbulancePatient(
        unstaffed.facilityId,
        0,
        1,
      );
      unstaffed.core.civicInstitutions.advanceIntake(0);
      assert.deepEqual(unstaffed.core.civicInstitutions.intakeView(empty), {
        beds: 0,
        occupiedBeds: 0,
        waitingPatients: 1,
      });
      unstaffed.core.civicInstitutions.advanceIntake(240);
      assert.equal(
        unstaffed.core.civicInstitutions.healthcareTotals().turnedAway,
        1,
        "patients give up after the maximum wait",
      );
      assert.equal(
        unstaffed.core.civicInstitutions.healthcareTotals().waitingPatients,
        0,
      );
      assert.equal(
        unstaffed.core.civicInstitutions.admitAmbulancePatient(
          "service:missing",
          0,
          1,
        ),
        false,
      );
    });

    test("4R.2: walk-in patients arrive each shift in proportion to residents", () => {
      const { core, facilityId } = institutionCity("clinic", 14);
      core.civicInstitutions.advance(0, {
        unemployedResidents: 0,
        residents: 2000,
      });
      const clinic = core.services.getFacility(facilityId)!;
      assert.equal(
        core.civicInstitutions.intakeView(clinic).waitingPatients,
        6,
      );
      core.civicInstitutions.advanceIntake(0);
      assert.equal(core.civicInstitutions.intakeView(clinic).occupiedBeds, 6);
    });
  }

  // ---- 4R.4 dispatch chain: triage, scene service, transport, resource recovery.
  {
    function oneEngineCity(staff: number): {
      core: SimulationCore;
      stationId: string;
    } {
      const core = new SimulationCore({
        terrain: flatTerrain(),
        startingFunds: 2_000_000,
        seed: 41,
      });
      core.buildRoad(
        Array.from({ length: 20 }, (_, i) => ({ x: i + 2, y: 8 })),
        "local",
      );
      assert.equal(core.placeServiceFacility("fire_station", 3, 7).ok, true);
      const stationId = core.services.listFacilities()[0]!.id;
      core.civicInstitutions.restore({
        lastShiftTick: -1,
        facilities: [
          { facilityId: stationId, staff, condition: 100, fleetCondition: 100 },
        ],
      });
      core.serviceVehicles.syncFleet(core.services);
      core.transportationGraph.rebuildIfNeeded(core.roads);
      return { core, stationId };
    }
    const targets = [home("mild", 12, 9), home("severe", 18, 9)];
    const dispatch = (core: SimulationCore, tick: number) =>
      core.serviceDispatch.assignWaiting(
        targets,
        core.services,
        core.serviceVehicles,
        core.transportationGraph,
        core.pathfinding,
        (edge) => edge.freeFlowTicks,
        tick,
      );
    const runUntil = (
      core: SimulationCore,
      from: number,
      done: () => boolean,
      limit = 400,
    ): number => {
      for (let tick = from; tick < from + limit; tick++) {
        const events = core.serviceVehicles.step(
          core.transportationGraph,
          core.intersections,
          core.pathfinding,
          (edge) => edge.freeFlowTicks,
          tick,
        );
        core.serviceDispatch.applyVehicleEvents(events, tick);
        if (done()) return tick;
      }
      throw new Error("chain did not finish");
    };

    test("4R.4: with one free engine the most severe call is dispatched first", () => {
      const { core } = oneEngineCity(4);
      core.serviceDispatch.createJob("fire_response", "mild", 0, 0.2);
      core.serviceDispatch.createJob("fire_response", "severe", 0, 0.9);
      dispatch(core, 0);
      const assigned = core.serviceDispatch
        .listJobs()
        .filter((job) => job.assignedVehicleId);
      assert.equal(assigned.length, 1);
      assert.equal(assigned[0]!.targetBuildingId, "severe");
    });

    test("4R.4: scene time scales with severity and crew strength; units recover at base before the next call", () => {
      const { core, stationId } = oneEngineCity(12);
      const station = core.services.getFacility(stationId)!;
      const scene = (severity: number) =>
        core.civicInstitutions.sceneServiceTicks(
          station,
          "fire_response",
          severity,
        );
      assert.ok(scene(0.9) > scene(0.2));
      const thin = oneEngineCity(6);
      assert.ok(
        thin.core.civicInstitutions.sceneServiceTicks(
          thin.core.services.getFacility(thin.stationId)!,
          "fire_response",
          0.9,
        ) > scene(0.9),
        "a thin crew works a scene longer",
      );
      assert.ok(
        thin.core.civicInstitutions.recoveryTicks(
          thin.core.services.getFacility(thin.stationId)!,
        ) > core.civicInstitutions.recoveryTicks(station),
      );

      const jobId = core.serviceDispatch.createJob(
        "fire_response",
        "severe",
        0,
        0.9,
      );
      dispatch(core, 0);
      const unit = core.serviceDispatch.getJob(jobId)!.assignedVehicleId!;
      let servicingTicks = 0;
      const completedAt = runUntil(core, 1, () => {
        if (core.serviceVehicles.getVehicle(unit)!.state === "servicing")
          servicingTicks++;
        return core.serviceDispatch.getJob(jobId)!.status === "completed";
      });
      assert.equal(servicingTicks, scene(0.9));
      assert.equal(core.serviceVehicles.getVehicle(unit)!.state, "recovering");
      assert.equal(
        core.serviceVehicles.availableVehicleIds(stationId).includes(unit),
        false,
        "a recovering unit cannot be booked",
      );
      core.serviceVehicles.syncFleet(core.services);
      assert.equal(
        core.serviceVehicles.getVehicle(unit)!.state,
        "recovering",
        "fleet sync does not cut recovery short",
      );

      const restored = hydrateCore(structuredClone(serializeCore(core)));
      assert.equal(
        restored.serviceVehicles.getVehicle(unit)!.state,
        "recovering",
        "recovery persists through a save",
      );
      const readyAt = runUntil(
        core,
        completedAt + 1,
        () => core.serviceVehicles.getVehicle(unit)!.state === "idle",
      );
      assert.equal(
        readyAt - completedAt,
        core.civicInstitutions.recoveryTicks(station),
      );
    });
  }

  // ---- 4R.5 linked waste logistics.
  {
    function wasteCity(
      types: ReadonlyArray<"landfill" | "recycling_center">,
      staff = 12,
    ): { core: SimulationCore; ids: string[] } {
      const core = new SimulationCore({
        terrain: flatTerrain(),
        startingFunds: 2_000_000,
        seed: 43,
      });
      core.buildRoad(
        Array.from({ length: 24 }, (_, i) => ({ x: i + 2, y: 8 })),
        "local",
      );
      types.forEach((type, index) =>
        assert.equal(
          core.placeServiceFacility(type, 4 + index * 4, 7).ok,
          true,
        ),
      );
      const ids = core.services.listFacilities().map((facility) => facility.id);
      core.civicInstitutions.restore({
        lastShiftTick: -1,
        facilities: ids.map((facilityId) => ({
          facilityId,
          staff,
          condition: 100,
          fleetCondition: 100,
        })),
      });
      return { core, ids };
    }

    test("4R.5: each facility processes only its own intake, at its staffed rate", () => {
      const { core, ids } = wasteCity(["landfill", "landfill"]);
      core.civicInstitutions.restore({
        lastShiftTick: -1,
        facilities: [
          {
            facilityId: ids[0]!,
            staff: 0,
            condition: 100,
            fleetCondition: 100,
          },
          {
            facilityId: ids[1]!,
            staff: 8,
            condition: 100,
            fleetCondition: 100,
          },
        ],
      });
      assert.equal(core.civicInstitutions.deliverWaste(ids[0]!, 30), true);
      assert.equal(core.civicInstitutions.deliverWaste(ids[1]!, 30), true);
      assert.equal(
        core.civicInstitutions.processWaste(),
        30,
        "the unstaffed depot processes nothing",
      );
      const unstaffed = core.civicInstitutions.wasteView(
        core.services.getFacility(ids[0]!)!,
      );
      assert.equal(unstaffed.intake, 30);
      assert.equal(
        core.civicInstitutions.wasteView(core.services.getFacility(ids[1]!)!)
          .landfillUsed,
        30,
      );
      assert.equal(
        core.wasteCollection.totalBacklog() >= 30,
        true,
        "unprocessed intake counts as backlog",
      );
    });

    test("4R.5: recycling diverts 60% and its residue is hauled to a landfill with room", () => {
      const { core, ids } = wasteCity(["recycling_center", "landfill"]);
      const [recycler, depot] = ids.map((id) => core.services.getFacility(id)!);
      core.civicInstitutions.deliverWaste(recycler!.id, 50);
      core.civicInstitutions.processWaste();
      assert.ok(
        Math.abs(core.civicInstitutions.wasteTotals().recycled - 30) < 1e-9,
      );
      assert.ok(
        Math.abs(core.civicInstitutions.wasteView(recycler!).residue - 14) <
          1e-9,
        "20 residue, 6 hauled this tick",
      );
      for (let tick = 0; tick < 10; tick++)
        core.civicInstitutions.processWaste();
      assert.ok(core.civicInstitutions.wasteView(recycler!).residue < 1e-9);
      assert.ok(
        Math.abs(core.civicInstitutions.wasteView(depot!).landfillUsed - 20) <
          1e-9,
      );
      assert.ok(core.civicInstitutions.queuedWaste() < 1e-9);

      const alone = wasteCity(["recycling_center"]);
      alone.core.civicInstitutions.deliverWaste(alone.ids[0]!, 50);
      for (let tick = 0; tick < 10; tick++)
        alone.core.civicInstitutions.processWaste();
      assert.ok(
        Math.abs(alone.core.civicInstitutions.queuedWaste() - 20) < 1e-9,
        "without a landfill the residue piles up",
      );
    });

    test("4R.5: a full landfill stops accepting and transfers its intake to a depot with room", () => {
      const { core, ids } = wasteCity(["landfill", "landfill"]);
      const snapshot = core.civicInstitutions.snapshot();
      core.civicInstitutions.restore({
        ...snapshot,
        waste: {
          facilities: [
            {
              facilityId: ids[0]!,
              intake: 0,
              residue: 0,
              landfillUsed: 150_000,
            },
          ],
          recycled: 0,
          landfilled: 150_000,
        },
      });
      core.civicInstitutions.deliverWaste(ids[0]!, 12);
      core.civicInstitutions.processWaste();
      core.civicInstitutions.processWaste();
      const [full, open] = ids.map((id) =>
        core.civicInstitutions.wasteView(core.services.getFacility(id)!),
      );
      assert.equal(full!.landfillUsed, 150_000);
      assert.equal(full!.intake, 0);
      assert.equal(
        open!.landfillUsed,
        6,
        "hauled 6 per tick and landfilled on arrival",
      );
      assert.equal(open!.intake, 6);
      assert.throws(
        () =>
          core.civicInstitutions.restore({
            ...snapshot,
            waste: {
              facilities: [
                {
                  facilityId: ids[0]!,
                  intake: 0,
                  residue: 0,
                  landfillUsed: 150_001,
                },
              ],
              recycled: 0,
              landfilled: 0,
            },
          }),
        /landfillUsed/,
      );
    });
  }
});

describe("service-dispatch", () => {
  function building(id: string, x: number, y: number): Building {
    return {
      id,
      lotId: `lot:${id}`,
      x,
      y,
      zone: "residential",
      definitionId: "residential_fixture",
      status: "occupied",
      constructionStartedTick: 0,
      completionTick: 0,
    };
  }

  function serviceFixture() {
    const terrain = flatTerrain();
    const treasury = new TreasurySystem(500_000);
    const roads = new RoadSystem(terrain);
    roads.placePath(
      Array.from({ length: 16 }, (_, i) => ({ x: i + 2, y: 7 })),
      "collector",
      treasury,
    );
    const graph = new TransportationGraph();
    graph.rebuildIfNeeded(roads);
    const facilities = new ServiceFacilitySystem(terrain, roads);
    facilities.restore(
      [
        {
          id: "service:1",
          type: "fire_station",
          department: "fire",
          x: 3,
          y: 6,
        },
      ],
      {},
      2,
    );
    const vehicles = new ServiceVehicleSystem();
    vehicles.syncFleet(facilities);
    return {
      terrain,
      treasury,
      roads,
      graph,
      facilities,
      vehicles,
      dispatch: new ServiceDispatchSystem(),
      pathfinding: new PathfindingSystem(),
      intersections: new IntersectionSystem(),
    };
  }

  test("service job follows waiting -> responding -> servicing -> returning -> completed with an explicit routed vehicle", () => {
    const f = serviceFixture();
    const target = building("home", 14, 6);
    const jobId = f.dispatch.createJob("fire_response", target.id, 0, 0.8);
    f.dispatch.assignWaiting(
      [target],
      f.facilities,
      f.vehicles,
      f.graph,
      f.pathfinding,
      (edge) => edge.freeFlowTicks,
      1,
    );
    assert.equal(f.dispatch.getJob(jobId)?.status, "responding");
    assert.ok(f.dispatch.getJob(jobId)?.assignedVehicleId);
    const seen = new Set<string>();
    for (
      let tick = 2;
      tick < 400 && f.dispatch.getJob(jobId)?.status !== "completed";
      tick++
    ) {
      const events = f.vehicles.step(
        f.graph,
        f.intersections,
        f.pathfinding,
        (edge) => edge.freeFlowTicks,
        tick,
      );
      f.dispatch.applyVehicleEvents(events, tick);
      const status = f.dispatch.getJob(jobId)?.status;
      if (status) seen.add(status);
    }
    assert.ok(seen.has("servicing"));
    assert.ok(seen.has("returning"));
    assert.equal(f.dispatch.getJob(jobId)?.status, "completed");
    assert.equal(f.vehicles.listVehicles()[0]?.state, "idle");
  });

  test("dispatch selects the eligible facility with the lowest predicted response cost and an available vehicle", () => {
    const f = serviceFixture();
    f.facilities.restore(
      [
        {
          id: "service:1",
          type: "fire_station",
          department: "fire",
          x: 3,
          y: 6,
        },
        {
          id: "service:2",
          type: "fire_station",
          department: "fire",
          x: 13,
          y: 6,
        },
      ],
      {},
      3,
    );
    f.vehicles.syncFleet(f.facilities);
    const target = building("home", 16, 6);
    const jobId = f.dispatch.createJob("fire_response", target.id, 0, 1);
    f.dispatch.assignWaiting(
      [target],
      f.facilities,
      f.vehicles,
      f.graph,
      f.pathfinding,
      (edge) => edge.freeFlowTicks,
      1,
    );
    assert.equal(f.dispatch.getJob(jobId)?.assignedFacilityId, "service:2");
  });

  test("unreachable service job stays waiting and never teleports", () => {
    const f = serviceFixture();
    const target = building("isolated", 22, 2);
    const jobId = f.dispatch.createJob("fire_response", target.id, 0, 1);
    f.dispatch.assignWaiting(
      [target],
      f.facilities,
      f.vehicles,
      f.graph,
      f.pathfinding,
      (edge) => edge.freeFlowTicks,
      1,
    );
    const job = f.dispatch.getJob(jobId)!;
    assert.equal(job.status, "waiting");
    assert.equal(job.assignedVehicleId, undefined);
  });

  test("intersection service releases emergency vehicles before older normal traffic while normal jobs remain FIFO", () => {
    const f = serviceFixture();
    // Add a crossing so node 8,7 is an intersection.
    f.roads.placePath(
      [
        { x: 8, y: 5 },
        { x: 8, y: 6 },
        { x: 8, y: 7 },
        { x: 8, y: 8 },
      ],
      "local",
      f.treasury,
    );
    f.graph.rebuildIfNeeded(f.roads);
    const node = f.graph.findNodeAt(8, 7)!;
    const incoming = f.graph.outgoingEdges(node.id)[0]!;
    f.intersections.enqueue(node.id, incoming.id, {
      vehicleId: "normal-old",
      travelerWeight: 10,
      queuedTick: 1,
      priority: "normal",
    });
    f.intersections.enqueue(node.id, incoming.id, {
      vehicleId: "emergency-new",
      travelerWeight: 1,
      queuedTick: 2,
      priority: "emergency",
    });
    const released = f.intersections.stepNode(f.graph, node.id);
    assert.deepEqual(released, ["emergency-new"]);
    f.intersections.removeVehicle("emergency-new");
    f.intersections.removeVehicle("normal-old");
    f.intersections.enqueue(node.id, incoming.id, {
      vehicleId: "garbage-old",
      travelerWeight: 1,
      queuedTick: 3,
      priority: "normal",
    });
    f.intersections.enqueue(node.id, incoming.id, {
      vehicleId: "commuter-new",
      travelerWeight: 1,
      queuedTick: 4,
      priority: "normal",
    });
    assert.deepEqual(f.intersections.stepNode(f.graph, node.id).slice(0, 2), [
      "garbage-old",
      "commuter-new",
    ]);
  });

  test("road demolition reroutes or fails a service vehicle without leaving a stale queue entry", () => {
    const f = serviceFixture();
    const target = building("home", 14, 6);
    const jobId = f.dispatch.createJob("fire_response", target.id, 0, 1);
    f.dispatch.assignWaiting(
      [target],
      f.facilities,
      f.vehicles,
      f.graph,
      f.pathfinding,
      (edge) => edge.freeFlowTicks,
      1,
    );
    assert.equal(f.dispatch.getJob(jobId)?.status, "responding");
    f.roads.remove(8, 7);
    f.graph.rebuildIfNeeded(f.roads);
    const events = f.vehicles.step(
      f.graph,
      f.intersections,
      f.pathfinding,
      (edge) => edge.freeFlowTicks,
      2,
    );
    f.dispatch.applyVehicleEvents(events, 2);
    assert.equal(f.dispatch.getJob(jobId)?.status, "waiting");
    assert.equal(f.intersections.queueLength(), 0);
    assert.equal(f.vehicles.listVehicles()[0]?.state, "idle");
  });
});

describe("service-facilities", () => {
  function flatTerrain(width = 18, height = 12): TerrainGrid {
    const cells: TerrainCell[] = Array.from({ length: width * height }, () => ({
      elevation: 0.5,
      water: false,
      buildable: true,
      biome: "grass" as const,
    }));
    return new TerrainGrid(width, height, cells);
  }

  function fixture() {
    const terrain = flatTerrain();
    const treasury = new TreasurySystem(200_000);
    const roads = new RoadSystem(terrain);
    roads.placePath(
      Array.from({ length: 12 }, (_, i) => ({ x: i + 2, y: 6 })),
      "collector",
      treasury,
    );
    const occupied = new Set<string>();
    const services = new ServiceFacilitySystem(terrain, roads, (x, y) =>
      occupied.has(`${x},${y}`),
    );
    return { terrain, treasury, roads, occupied, services };
  }

  test("service definitions are data-driven and include all Phase 4 facility families", () => {
    assert.equal(SERVICE_DEFINITIONS.fire_station.department, "fire");
    assert.equal(SERVICE_DEFINITIONS.police_station.vehicleType, "patrol_car");
    assert.equal(SERVICE_DEFINITIONS.clinic.vehicleType, "ambulance");
    assert.equal(SERVICE_DEFINITIONS.elementary_school.studentCapacity, 120);
    assert.equal(SERVICE_DEFINITIONS.landfill.vehicleType, "garbage_truck");
    assert.equal(SERVICE_DEFINITIONS.recycling_center.department, "garbage");
    assert.ok(Object.isFrozen(SERVICE_DEFINITIONS));
    assert.ok(Object.isFrozen(SERVICE_DEFINITIONS.fire_station));
  });

  test("service facility placement validates road access, occupancy, funds, and deterministic IDs atomically", () => {
    const { services, treasury, occupied } = fixture();
    const starting = treasury.balance;
    const noRoad = services.placeFacility("fire_station", 1, 1, treasury);
    assert.equal(noRoad.ok, false);
    assert.match(noRoad.reason ?? "", /road access/i);
    assert.equal(treasury.balance, starting);

    occupied.add("4,5");
    const blocked = services.placeFacility("fire_station", 4, 5, treasury);
    assert.equal(blocked.ok, false);
    assert.match(blocked.reason ?? "", /occupied/i);
    assert.equal(treasury.balance, starting);

    const first = services.placeFacility("fire_station", 5, 5, treasury);
    const second = services.placeFacility("police_station", 7, 5, treasury);
    assert.equal(first.ok, true);
    assert.equal(second.ok, true);
    assert.deepEqual(
      services.listFacilities().map((facility) => facility.id),
      ["service:1", "service:2"],
    );
    assert.equal(
      treasury.balance,
      starting -
        SERVICE_DEFINITIONS.fire_station.constructionCost -
        SERVICE_DEFINITIONS.police_station.constructionCost,
    );

    const duplicate = services.placeFacility("clinic", 5, 5, treasury);
    assert.equal(duplicate.ok, false);
    assert.equal(services.listFacilities().length, 2);
  });

  test("department budgets clamp to 50..150 and affect staffing, capacity, vehicles, and operating cost", () => {
    const { services, treasury } = fixture();
    assert.equal(
      services.placeFacility("fire_station", 5, 5, treasury).ok,
      true,
    );
    assert.equal(services.getFunding("fire"), 100);
    assert.equal(services.fundingEffectiveness("fire"), 1);
    assert.equal(services.activeVehicleCount("service:1"), 2);

    services.setFunding("fire", 10);
    assert.equal(services.getFunding("fire"), 50);
    assert.equal(services.fundingEffectiveness("fire"), 0.675);
    assert.equal(services.activeVehicleCount("service:1"), 1);
    assert.ok(
      services.effectiveStaffing("service:1") <
        SERVICE_DEFINITIONS.fire_station.staffingRequired,
    );

    services.setFunding("fire", 200);
    assert.equal(services.getFunding("fire"), 150);
    assert.equal(services.fundingEffectiveness("fire"), 1.25);
    assert.ok(
      services.effectiveCapacity("service:1") >
        SERVICE_DEFINITIONS.fire_station.baseCapacity,
    );
    assert.equal(
      services.operatingCostByDepartment().fire,
      SERVICE_DEFINITIONS.fire_station.monthlyOperatingCost * 1.5,
    );
  });

  test("SimulationCore exposes public-service placement and department funding without bypassing treasury", () => {
    const core = new SimulationCore({
      terrain: flatTerrain(),
      startingFunds: 250_000,
      seed: 91,
    });
    assert.equal(
      core.buildRoad(
        Array.from({ length: 10 }, (_, i) => ({ x: i + 3, y: 6 })),
        "collector",
      ).ok,
      true,
    );
    const before = core.treasury.balance;
    const placed = core.placeServiceFacility("clinic", 6, 5);
    assert.equal(placed.ok, true);
    assert.equal(core.services.listFacilities()[0]?.type, "clinic");
    assert.equal(
      core.treasury.balance,
      before - SERVICE_DEFINITIONS.clinic.constructionCost,
    );
    core.setServiceFunding("healthcare", 125);
    assert.equal(core.services.getFunding("healthcare"), 125);
  });
});

describe("service-garbage-education", () => {
  function flatTerrain(width = 28, height = 16): TerrainGrid {
    const cells: TerrainCell[] = Array.from({ length: width * height }, () => ({
      elevation: 0.5,
      water: false,
      buildable: true,
      biome: "grass" as const,
    }));
    return new TerrainGrid(width, height, cells);
  }

  test("building waste accumulates deterministically and creates one collection target after threshold", () => {
    const waste = new WasteCollectionSystem();
    const buildings = [
      building("home", 4, 5),
      building("shop", 5, 5, "commercial"),
    ];
    waste.syncBuildings(buildings, 0);
    for (let tick = 10; tick <= 30; tick += 10) waste.generate(buildings, tick);
    assert.equal(waste.getBuildingWaste("home")?.currentCollectibleWaste, 6);
    assert.equal(waste.getBuildingWaste("shop")?.currentCollectibleWaste, 12);
    assert.deepEqual(waste.pendingCollectionTargets(), ["home", "shop"]);
    const first = waste.snapshot();
    const repeat = new WasteCollectionSystem();
    repeat.syncBuildings(buildings, 0);
    for (let tick = 10; tick <= 30; tick += 10)
      repeat.generate(buildings, tick);
    assert.deepEqual(repeat.snapshot(), first);
  });

  test("garbage truck physically routes to a building, collects waste, returns, and unloads into processing capacity", () => {
    const terrain = flatTerrain();
    const treasury = new TreasurySystem(500_000);
    const roads = new RoadSystem(terrain);
    roads.placePath(
      Array.from({ length: 20 }, (_, i) => ({ x: i + 2, y: 8 })),
      "collector",
      treasury,
    );
    const graph = new TransportationGraph();
    graph.rebuildIfNeeded(roads);
    const facilities = new ServiceFacilitySystem(terrain, roads);
    facilities.restore(
      [
        {
          id: "service:1",
          type: "landfill",
          department: "garbage",
          x: 3,
          y: 7,
        },
      ],
      {},
      2,
    );
    const vehicles = new ServiceVehicleSystem();
    vehicles.syncFleet(facilities);
    const dispatch = new ServiceDispatchSystem();
    const waste = new WasteCollectionSystem();
    const target = building("factory", 18, 7, "industrial");
    waste.syncBuildings([target], 0);
    waste.generate([target], 10);
    const jobIds = waste.createCollectionJobs(10, dispatch);
    assert.equal(jobIds.length, 1);
    dispatch.assignWaiting(
      [target],
      facilities,
      vehicles,
      graph,
      new PathfindingSystem(),
      (edge) => edge.freeFlowTicks,
      11,
    );

    const pathfinding = new PathfindingSystem();
    const intersections = new IntersectionSystem();
    for (
      let tick = 12;
      tick < 500 && dispatch.getJob(jobIds[0]!)?.status !== "completed";
      tick++
    ) {
      const events = vehicles.step(
        graph,
        intersections,
        pathfinding,
        (edge) => edge.freeFlowTicks,
        tick,
      );
      dispatch.applyVehicleEvents(events, tick);
      waste.applyJobs(dispatch.listJobs(), facilities, tick);
    }
    const state = waste.getBuildingWaste("factory")!;
    assert.equal(state.currentCollectibleWaste, 0);
    assert.ok(waste.processedTotal > 0);
    assert.equal(waste.processingQueue, 0);
    assert.equal(dispatch.getJob(jobIds[0]!)?.status, "completed");
  });

  test("finite garbage processing capacity leaves excess unloaded waste queued and raises compatibility backlog", () => {
    const terrain = flatTerrain();
    const roads = new RoadSystem(terrain);
    const facilities = new ServiceFacilitySystem(terrain, roads);
    facilities.restore(
      [
        {
          id: "service:1",
          type: "recycling_center",
          department: "garbage",
          x: 2,
          y: 2,
        },
      ],
      { garbage: 50 },
      2,
    );
    const waste = new WasteCollectionSystem();
    waste.restore([], 100, 0, []);
    waste.processQueue(facilities);
    assert.ok(waste.processingQueue > 0);
    assert.ok(waste.processedTotal > 0);
    const compatibility = new GarbageSystem().snapshotDetailed(
      0,
      waste.processedTotal,
      waste.totalBacklog(),
    );
    assert.equal(compatibility.backlog, waste.totalBacklog());
    assert.ok(compatibility.serviceRatio < 1);
  });

  test("education quality derives from reachable effective seats, access time, and funding", () => {
    const terrain = flatTerrain();
    const treasury = new TreasurySystem(500_000);
    const roads = new RoadSystem(terrain);
    roads.placePath(
      Array.from({ length: 14 }, (_, i) => ({ x: i + 2, y: 8 })),
      "collector",
      treasury,
    );
    const graph = new TransportationGraph();
    graph.rebuildIfNeeded(roads);
    const facilities = new ServiceFacilitySystem(terrain, roads);
    facilities.restore(
      [
        {
          id: "service:1",
          type: "elementary_school",
          department: "education",
          x: 10,
          y: 7,
        },
      ],
      {},
      2,
    );
    const homes = [building("home-a", 3, 7), building("home-b", 4, 7)];
    const education = new EducationSystem();
    const full = education.evaluate(
      homes,
      100,
      facilities,
      graph,
      new PathfindingSystem(),
      (edge) => edge.freeFlowTicks,
    );
    assert.equal(full.eligibleStudents, 100);
    assert.equal(full.reachableStudents, 100);
    assert.equal(full.enrolledStudents, 100);
    assert.equal(full.overcrowdedStudents, 0);
    assert.ok(full.averageSchoolAccessTicks > 0);
    assert.ok(full.educationServiceRatio > 0.5);

    facilities.setFunding("education", 50);
    const lowFunding = education.evaluate(
      homes,
      100,
      facilities,
      graph,
      new PathfindingSystem(),
      (edge) => edge.freeFlowTicks,
    );
    assert.ok(lowFunding.effectiveSeats < full.effectiveSeats);
    assert.ok(lowFunding.overcrowdedStudents > 0);
    assert.ok(lowFunding.educationServiceRatio < full.educationServiceRatio);
  });

  test("disconnected school seats do not count as education coverage", () => {
    const terrain = flatTerrain();
    const treasury = new TreasurySystem(500_000);
    const roads = new RoadSystem(terrain);
    roads.placePath(
      [
        { x: 2, y: 8 },
        { x: 3, y: 8 },
        { x: 4, y: 8 },
      ],
      "local",
      treasury,
    );
    roads.placePath(
      [
        { x: 18, y: 8 },
        { x: 19, y: 8 },
      ],
      "local",
      treasury,
    );
    const graph = new TransportationGraph();
    graph.rebuildIfNeeded(roads);
    const facilities = new ServiceFacilitySystem(terrain, roads);
    facilities.restore(
      [
        {
          id: "service:1",
          type: "elementary_school",
          department: "education",
          x: 18,
          y: 7,
        },
      ],
      {},
      2,
    );
    const snapshot = new EducationSystem().evaluate(
      [building("home", 3, 7)],
      20,
      facilities,
      graph,
      new PathfindingSystem(),
      (edge) => edge.freeFlowTicks,
    );
    assert.equal(snapshot.reachableStudents, 0);
    assert.equal(snapshot.enrolledStudents, 0);
    assert.equal(snapshot.educationServiceRatio, 0);
  });
});

describe("service-incidents", () => {
  function job(id: string, status: ServiceJob["status"]): ServiceJob {
    return {
      id,
      type: "fire_response",
      department: "fire",
      targetBuildingId: "target",
      createdTick: 0,
      severity: 1,
      status,
      accumulatedDelayTicks: 0,
    };
  }

  test("seeded incident generation is deterministic and higher real exposure produces incidents", () => {
    const buildings = [building("target", 4, 4, "industrial")];
    const demand: ServiceDemandSnapshot = {
      eligibleStudents: 0,
      perBuilding: {
        target: {
          fire: 12,
          police: 0,
          healthcare: 0,
          educationStudents: 0,
          garbage: 0,
        },
      },
    };
    const dispatchA = new ServiceDispatchSystem();
    const dispatchB = new ServiceDispatchSystem();
    const a = new IncidentSystem(77);
    const b = new IncidentSystem(77);
    for (let tick = 1; tick <= 100; tick++) {
      a.generateFromDemand(tick, buildings, demand, dispatchA);
      b.generateFromDemand(tick, buildings, demand, dispatchB);
    }
    assert.deepEqual(a.listIncidents(), b.listIncidents());
    assert.ok(a.listIncidents().some((incident) => incident.kind === "fire"));
  });

  test("fire intensity grows before responder arrival and declines during service", () => {
    const dispatch = new ServiceDispatchSystem();
    const incidents = new IncidentSystem(1);
    const id = incidents.createIncident(
      "fire",
      building("target", 4, 4),
      1,
      0,
      dispatch,
    );
    const linkedJob = incidents.getIncident(id)!.serviceJobId;
    const initial = incidents.getIncident(id)!.intensity;
    for (let tick = 1; tick <= 10; tick++)
      incidents.advance(
        tick,
        [job(linkedJob, "waiting")],
        [building("target", 4, 4)],
      );
    const grown = incidents.getIncident(id)!.intensity;
    assert.ok(grown > initial);
    for (let tick = 11; tick <= 20; tick++)
      incidents.advance(
        tick,
        [job(linkedJob, "servicing")],
        [building("target", 4, 4)],
      );
    assert.ok(incidents.getIncident(id)!.intensity < grown);
  });

  test("fire spread is bounded to cardinal adjacent occupied buildings", () => {
    const dispatch = new ServiceDispatchSystem();
    const incidents = new IncidentSystem(2);
    const center = building("center", 5, 5, "industrial");
    const cardinal = building("cardinal", 6, 5);
    const diagonal = building("diagonal", 6, 6);
    const id = incidents.createIncident("fire", center, 1, 0, dispatch);
    const linked = incidents.getIncident(id)!.serviceJobId;
    for (let tick = 1; tick <= 12; tick++)
      incidents.advance(
        tick,
        [job(linked, "waiting")],
        [center, cardinal, diagonal],
        dispatch,
      );
    const targets = incidents
      .listIncidents()
      .filter((incident) => incident.kind === "fire")
      .map((incident) => incident.targetBuildingId);
    assert.ok(targets.includes("cardinal"));
    assert.equal(targets.includes("diagonal"), false);
  });

  test("resolved police response reduces unresolved safety load and records a successful outcome", () => {
    const dispatch = new ServiceDispatchSystem();
    const incidents = new IncidentSystem(3);
    const id = incidents.createIncident(
      "police",
      building("shop", 5, 5, "commercial"),
      0.8,
      0,
      dispatch,
    );
    const before = incidents.unresolvedLoad("police");
    const linked = incidents.getIncident(id)!.serviceJobId;
    const resolvedJob: ServiceJob = {
      id: linked,
      type: "police_response",
      department: "police",
      targetBuildingId: "shop",
      createdTick: 0,
      severity: 0.8,
      status: "completed",
      completionTick: 30,
      accumulatedDelayTicks: 30,
    };
    incidents.advance(
      30,
      [resolvedJob],
      [building("shop", 5, 5, "commercial")],
    );
    assert.ok(incidents.unresolvedLoad("police") < before);
    assert.ok(incidents.recentOutcomeScore("police") > 0.5);
  });

  test("one-ambulance clinic leaves excess medical incidents waiting", () => {
    const terrainCells: TerrainCell[] = Array.from({ length: 20 * 12 }, () => ({
      elevation: 0.5,
      water: false,
      buildable: true,
      biome: "grass" as const,
    }));
    const terrain = new TerrainGrid(20, 12, terrainCells);
    const treasury = new TreasurySystem(300_000);
    const roads = new RoadSystem(terrain);
    roads.placePath(
      Array.from({ length: 14 }, (_, i) => ({ x: i + 2, y: 6 })),
      "collector",
      treasury,
    );
    const graph = new TransportationGraph();
    graph.rebuildIfNeeded(roads);
    const facilities = new ServiceFacilitySystem(terrain, roads);
    facilities.restore(
      [
        {
          id: "service:1",
          type: "clinic",
          department: "healthcare",
          x: 3,
          y: 5,
        },
      ],
      {},
      2,
    );
    const vehicles = new ServiceVehicleSystem();
    vehicles.syncFleet(facilities);
    const dispatch = new ServiceDispatchSystem();
    const incidents = new IncidentSystem(4);
    const targets = [building("a", 10, 5), building("b", 12, 5)];
    incidents.createIncident("medical", targets[0]!, 0.7, 0, dispatch);
    incidents.createIncident("medical", targets[1]!, 0.7, 0, dispatch);
    dispatch.assignWaiting(
      targets,
      facilities,
      vehicles,
      graph,
      new PathfindingSystem(),
      (edge) => edge.freeFlowTicks,
      1,
    );
    const statuses = dispatch
      .listJobs()
      .filter((entry) => entry.department === "healthcare")
      .map((entry) => entry.status)
      .sort();
    assert.deepEqual(statuses, ["responding", "waiting"]);
  });
});

describe("service-presentation", () => {
  function flatTerrain(width = 24, height = 16): TerrainGrid {
    const cells: TerrainCell[] = Array.from({ length: width * height }, () => ({
      elevation: 0.5,
      water: false,
      buildable: true,
      biome: "grass" as const,
    }));
    return new TerrainGrid(width, height, cells);
  }

  function seededCore(): SimulationCore {
    const core = new SimulationCore({
      terrain: flatTerrain(),
      seed: 77,
      startingFunds: 500_000,
    });
    core.buildRoad(
      Array.from({ length: 18 }, (_, i) => ({ x: i + 2, y: 8 })),
      "collector",
    );
    core.buildings.restore([
      {
        id: "building:home",
        lotId: "lot:home",
        x: 6,
        y: 7,
        zone: "residential",
        definitionId: "residential_fixture",
        status: "occupied",
        constructionStartedTick: 0,
        completionTick: 0,
      },
    ]);
    core.population.restore(10);
    core.services.restore(
      [
        {
          id: "service:1",
          type: "fire_station",
          department: "fire",
          x: 3,
          y: 7,
        },
        {
          id: "service:2",
          type: "elementary_school",
          department: "education",
          x: 10,
          y: 7,
        },
      ],
      { fire: 120, education: 80 },
      3,
      0.9,
    );
    core.serviceVehicles.syncFleet(core.services);
    core.serviceAccessByBuilding = Object.freeze({
      "building:home": Object.freeze({
        fire: 0.8,
        police: 0.4,
        healthcare: 0.6,
        education: 0.7,
        garbage: 0.5,
      }),
    });
    core.neighborhoodSnapshot = Object.freeze({
      perBuilding: Object.freeze({
        "building:home": Object.freeze({
          buildingId: "building:home",
          fireSafety: 0.82,
          policeSafety: 0.38,
          healthcareAccess: 0.6,
          educationAccess: 0.7,
          garbageCleanliness: 0.45,
          combinedServiceQuality: 0.61,
          primaryIssue: "police",
        }),
      }),
      citywideServiceQuality: 0.61,
      commercialServiceQuality: 0.415,
    });
    core.educationSnapshot = Object.freeze({
      eligibleStudents: 2,
      reachableStudents: 2,
      enrolledStudents: 2,
      effectiveSeats: 96,
      overcrowdedStudents: 0,
      averageSchoolAccessTicks: 33,
      educationServiceRatio: 0.74,
    });
    core.wasteCollection.restore(
      [
        {
          buildingId: "building:home",
          currentCollectibleWaste: 9,
          wasteGenerationRate: 2,
          lastCollectionTick: 0,
          missedCollectionCount: 1,
        },
      ],
      0,
      0,
      [],
    );
    const jobId = core.serviceDispatch.createJob(
      "fire_response",
      "building:home",
      10,
      0.8,
    );
    core.serviceDispatch.restore(
      [{ ...core.serviceDispatch.getJob(jobId)!, status: "waiting" }],
      2,
    );
    return core;
  }

  test("HUD mirrors authoritative public-service quality, education, fleet, jobs, and fiscal state", () => {
    const core = seededCore();
    const metrics = collectHudMetrics(core);
    assert.equal(metrics.serviceQuality, 0.61);
    assert.equal(metrics.educationServiceRatio, 0.74);
    assert.equal(
      metrics.activeServiceVehicles,
      core.serviceVehicles
        .listVehicles()
        .filter((vehicle) => vehicle.state !== "unavailable").length,
    );
    assert.equal(metrics.waitingServiceJobs, 1);
    assert.equal(
      metrics.serviceOperatingCost,
      core.services.totalOperatingCost(),
    );
    assert.equal(metrics.serviceFiscalRatio, 0.9);
  });

  test("building inspector explains service access, quality issue, and detailed waste", () => {
    const core = seededCore();
    const inspection = inspectCell(core, 6, 7);
    assert.equal(inspection.kind, "building");
    assert.ok(inspection.lines.includes("Service quality: 61%"));
    assert.ok(inspection.lines.includes("Primary service issue: police"));
    assert.ok(inspection.lines.includes("Fire access: 80%"));
    assert.ok(inspection.lines.includes("Education access: 70%"));
    assert.ok(inspection.lines.includes("Collectible waste: 9.0"));
  });

  test("service facility inspector exposes department funding, staffing, capacity, vehicles, jobs, and operating cost", () => {
    const core = seededCore();
    const inspection = inspectCell(core, 3, 7);
    assert.equal(inspection.kind, "service");
    assert.ok(inspection.lines.includes("Department: fire"));
    assert.ok(inspection.lines.includes("Funding: 120%"));
    assert.ok(
      inspection.lines.some((line) => line.startsWith("Effective staffing: ")),
    );
    assert.ok(
      inspection.lines.some((line) => line.startsWith("Effective capacity: ")),
    );
    assert.ok(
      inspection.lines.some((line) => line.startsWith("Active vehicles: ")),
    );
    assert.ok(inspection.lines.some((line) => line.startsWith("Open jobs: ")));
    assert.ok(
      inspection.lines.some((line) => line.startsWith("Operating cost: $")),
    );
  });

  test("service overlay maps authoritative building scores and always includes a numeric legend", () => {
    const core = seededCore();
    const fire = mapServiceOverlay(core, "fire");
    const quality = mapServiceOverlay(core, "quality");
    assert.equal(fire.cells.length, 1);
    assert.equal(fire.cells[0]?.buildingId, "building:home");
    assert.equal(fire.cells[0]?.value, 0.82);
    assert.match(fire.cells[0]?.label ?? "", /82%/);
    assert.match(fire.legend, /0%/);
    assert.match(fire.legend, /100%/);
    assert.equal(quality.cells[0]?.value, 0.61);
  });

  test("service build tools invoke typed service placement instead of utility placement", () => {
    const core = new SimulationCore({
      terrain: flatTerrain(),
      startingFunds: 500_000,
    });
    core.buildRoad(
      [
        { x: 4, y: 8 },
        { x: 5, y: 8 },
      ],
      "local",
    );
    const tools = new ToolController();
    tools.setTool("service-fire");
    const fire = tools.applyCell(core, 4, 7);
    assert.equal(fire.ok, true);
    assert.equal(core.services.getAt(4, 7)?.type, "fire_station");
    tools.setTool("service-recycling");
    const recycling = tools.applyCell(core, 5, 7);
    assert.equal(recycling.ok, true);
    assert.equal(core.services.getAt(5, 7)?.type, "recycling_center");
  });

  test("service vehicle render position is derived from its authoritative route progress", () => {
    const core = seededCore();
    core.transportationGraph.rebuildIfNeeded(core.roads);
    const edge = core.transportationGraph.edges.find(
      (candidate) => candidate.from !== candidate.to,
    )!;
    const fireVehicle = core.serviceVehicles
      .listVehicles()
      .find((vehicle) => vehicle.vehicleType === "fire_engine")!;
    core.serviceVehicles.restore([
      {
        ...fireVehicle,
        state: "outbound",
        edgeIds: [edge.id],
        returnEdgeIds: [edge.id],
        currentEdgeIndex: 0,
        edgeProgressTicks: edge.freeFlowTicks / 2,
        currentJobId: "service-job:1",
        currentNodeId: edge.from,
        destinationNodeId: edge.to,
        homeNodeId: edge.from,
      },
    ]);
    const position = locateServiceVehicle(
      core.serviceVehicles.listVehicles()[0]!,
      core.transportationGraph,
      new Map([[edge.id, edge.freeFlowTicks]]),
    );
    const from = core.transportationGraph.getNode(edge.from)!;
    const to = core.transportationGraph.getNode(edge.to)!;
    assert.ok(position);
    assert.equal(position!.x, (from.x + to.x) / 2);
    assert.equal(position!.y, (from.y + to.y) / 2);
  });
});
