import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import test, { describe } from "node:test";
import { BUILDING_DEFINITIONS } from "../src/data/buildings.ts";
import {
  hydrateCore as hydrateCurrent,
  hydrateCore,
  serializeCore as serializeCurrent,
  serializeCore,
} from "../src/save/save.ts";
import {
  hydrateCore as hydrateLegacy,
  serializeCore as serializeLegacy,
} from "../src/save/saveLegacy.ts";
import {
  hydrateCoreV6,
  type SaveV6,
  serializeCoreV6,
} from "../src/save/saveV6.ts";
import { serializeCoreV9 } from "../src/save/saveV9.ts";
import { type Building } from "../src/simulation/buildings/BuildingSystem.ts";
import { SimulationClock } from "../src/simulation/core/SimulationClock.ts";
import { SimulationCore } from "../src/simulation/core/SimulationCore.ts";
import { type Firm } from "../src/simulation/economy/FirmSystem.ts";
import { InventorySystem } from "../src/simulation/economy/InventorySystem.ts";
import { ProductionSystem } from "../src/simulation/economy/ProductionSystem.ts";
import { GarbageSystem } from "../src/simulation/garbage/GarbageSystem.ts";
import { SimulationKernel } from "../src/simulation/kernel/SimulationKernel.ts";
import { SystemScheduler } from "../src/simulation/kernel/SystemScheduler.ts";
import {
  type MobilityPersonTrip,
  MobilityScheduler,
} from "../src/simulation/mobility/MobilityScheduler.ts";
import { EducationSystem } from "../src/simulation/services/EducationSystem.ts";
import { IncidentSystem } from "../src/simulation/services/IncidentSystem.ts";
import { ServiceAccessibilitySystem } from "../src/simulation/services/ServiceAccessibilitySystem.ts";
import { ServiceDemandSystem } from "../src/simulation/services/ServiceDemandSystem.ts";
import { ServiceDispatchSystem } from "../src/simulation/services/ServiceDispatchSystem.ts";
import { ServiceFacilitySystem } from "../src/simulation/services/ServiceFacilitySystem.ts";
import { ServiceVehicleSystem } from "../src/simulation/services/ServiceVehicleSystem.ts";
import { WasteCollectionSystem } from "../src/simulation/services/WasteCollectionSystem.ts";
import { IntersectionSystem } from "../src/simulation/traffic/IntersectionSystem.ts";
import {
  PathfindingSystem,
  type RouteResult,
} from "../src/simulation/traffic/PathfindingSystem.ts";
import { TrafficSystem } from "../src/simulation/traffic/TrafficSystem.ts";
import { TransportationGraph } from "../src/simulation/traffic/TransportationGraph.ts";
import { TripGenerationSystem } from "../src/simulation/traffic/TripGenerationSystem.ts";
import {
  PassengerQueueSystem,
  type TransitPassengerCohort,
} from "../src/simulation/transit/PassengerQueueSystem.ts";
import { TransitNetworkSystem } from "../src/simulation/transit/TransitNetworkSystem.ts";
import { TransitOperationsSystem } from "../src/simulation/transit/TransitOperationsSystem.ts";
import { TransitVehicleSystem } from "../src/simulation/transit/TransitVehicleSystem.ts";
import { TreasurySystem } from "../src/simulation/treasury/TreasurySystem.ts";
import { TransitPanelController } from "../src/ui/TransitPanel.ts";
import { RoadSystem } from "../src/world/roads/RoadSystem.ts";
import {
  type TerrainCell,
  TerrainGrid,
} from "../src/world/terrain/TerrainGrid.ts";

describe("audit-hardening", () => {
  function flatTerrain(width = 12, height = 8): TerrainGrid {
    const cells: TerrainCell[] = Array.from({ length: width * height }, () => ({
      elevation: 0.5,
      water: false,
      buildable: true,
      biome: "grass" as const,
    }));
    return new TerrainGrid(width, height, cells);
  }

  function roadGraph(): { graph: TransportationGraph; roads: RoadSystem } {
    const terrain = flatTerrain();
    const treasury = new TreasurySystem(100_000);
    const roads = new RoadSystem(terrain);
    roads.placePath(
      [
        { x: 2, y: 3 },
        { x: 3, y: 3 },
        { x: 4, y: 3 },
        { x: 5, y: 3 },
      ],
      "collector",
      treasury,
    );
    roads.placePath(
      [
        { x: 4, y: 2 },
        { x: 4, y: 3 },
        { x: 4, y: 4 },
      ],
      "local",
      treasury,
    );
    const graph = new TransportationGraph();
    graph.rebuildIfNeeded(roads);
    return { graph, roads };
  }

  test("intersection snapshots preserve durable released travelers until acknowledged", () => {
    const { graph } = roadGraph();
    const node = graph.findNodeAt(4, 3)!;
    const incoming = graph.outgoingEdges(node.id)[0]!;
    const original = new IntersectionSystem();
    original.enqueue(node.id, incoming.id, {
      vehicleId: "vehicle:pending",
      travelerWeight: 1,
      queuedTick: 1,
    });
    assert.deepEqual(original.stepNode(graph, node.id, 2), ["vehicle:pending"]);
    const restored = new IntersectionSystem();
    restored.restore(original.snapshot());
    assert.deepEqual(restored.stepNode(graph, node.id, 3), ["vehicle:pending"]);
    restored.removeVehicle("vehicle:pending");
    assert.deepEqual(restored.stepNode(graph, node.id, 4), []);
  });

  test("legacy hydration cannot leave a queued traffic vehicle permanently orphaned from intersection state", () => {
    const core = new SimulationCore({ terrain: flatTerrain(), seed: 13 });
    core.buildRoad(
      [
        { x: 2, y: 3 },
        { x: 3, y: 3 },
        { x: 4, y: 3 },
      ],
      "collector",
    );
    core.transportationGraph.rebuildIfNeeded(core.roads);
    const edge = core.transportationGraph.edges[0]!;
    const save = structuredClone(serializeLegacy(core));
    save.traffic.vehicles.push({
      id: "vehicle:corrupt",
      tripId: "trip:corrupt",
      purpose: "commute",
      travelerWeight: 1,
      originBuildingId: "origin",
      destinationBuildingId: "destination",
      edgeIds: [edge.id],
      currentEdgeIndex: 0,
      edgeProgressTicks: 0,
      departureTick: 0,
      accumulatedDelayTicks: 0,
      freeFlowTicks: edge.freeFlowTicks,
      status: "queued",
      queuedNodeId: edge.to,
    });
    const restored = hydrateLegacy(save);
    assert.ok(restored.traffic.getVehicle("vehicle:corrupt"));
    restored.step();
    assert.equal(restored.traffic.getVehicle("vehicle:corrupt"), undefined);
    assert.equal(restored.traffic.failedTrips, 1);
  });

  test("V6 hydration rejects a live firm that references a missing building", () => {
    const core = new SimulationCore({ terrain: flatTerrain(), seed: 19 });
    const base = structuredClone(serializeCoreV6(core));
    const fakeFirm: Firm = {
      id: "firm:corrupt",
      buildingId: "building:missing",
      zone: "commercial",
      archetype: "retail_local",
      status: "operating",
      jobCapacity: 8,
      filledJobs: 1,
      vacancies: 7,
      productivity: 1,
      cashHealth: 1,
      consecutiveLossCycles: 0,
      consecutiveRecoveryCycles: 0,
      formationTick: 0,
      lastOperatingMargin: 0,
    };
    const corrupt = {
      ...base,
      economyDomain: {
        ...base.economyDomain,
        firms: {
          ...base.economyDomain.firms,
          firms: [...base.economyDomain.firms.firms, fakeFirm],
        },
      },
    } satisfies SaveV6;
    assert.throws(
      () => hydrateCoreV6(corrupt),
      /economy firm building reference/i,
    );
  });

  test("V6 hydration rejects a financial row that references a missing firm", () => {
    const core = new SimulationCore({ terrain: flatTerrain(), seed: 20 });
    const base = structuredClone(serializeCoreV6(core));
    const corrupt = {
      ...base,
      economyDomain: {
        ...base.economyDomain,
        financials: [
          ...base.economyDomain.financials,
          {
            firmId: "firm:missing-financial",
            values: {
              revenue: 0,
              inputCost: 0,
              wageCost: 0,
              utilityCost: 0,
              taxCost: 0,
              logisticsCost: 0,
              shortagePenalty: 0,
              operatingMargin: 0,
            },
          },
        ],
      },
    } satisfies SaveV6;
    assert.throws(
      () => hydrateCoreV6(corrupt),
      /economy financial firm reference/i,
    );
  });

  test("transit line configuration validates the full patch before mutating any field", () => {
    const core = new SimulationCore({ terrain: flatTerrain(), seed: 23 });
    const controller = new TransitPanelController(core);
    const lineId = controller.createLine("bus", "Atomic");
    const beforeLine = core.transit.getLine(lineId)!;
    const beforeFleet =
      core.mobility.operations.snapshotLine(lineId).fleetLimit;
    const result = controller.applyLineConfig(lineId, {
      headwayTicks: 200,
      fare: 3.25,
      fleetLimit: 9,
      enabled: true,
    });
    assert.equal(result.ok, false);
    const afterLine = core.transit.getLine(lineId)!;
    assert.equal(afterLine.headwayTicks, beforeLine.headwayTicks);
    assert.equal(afterLine.fare, beforeLine.fare);
    assert.equal(afterLine.enabled, beforeLine.enabled);
    assert.equal(
      core.mobility.operations.snapshotLine(lineId).fleetLimit,
      beforeFleet,
    );
  });

  test("HTML escaping neutralizes user-controlled transit names", async () => {
    const modulePath = "../src/ui/escapeHtml.ts";
    const module = (await import(modulePath)) as {
      escapeHtml(value: string): string;
    };
    assert.equal(
      module.escapeHtml(`<img src=x onerror="boom()"> O'Reilly & Co.`),
      "&lt;img src=x onerror=&quot;boom()&quot;&gt; O&#39;Reilly &amp; Co.",
    );
  });

  test("GameApp retains historical save slots while presenting the current Save V11 contract", async () => {
    const source = await readFile(
      new URL("../src/app/GameApp.ts", import.meta.url),
      "utf8",
    );
    assert.match(source, /civic-foundry-save-v7/);
    assert.match(source, /civic-foundry-save-v6/);
    assert.match(source, /title="Save city \(Save V11 format\)"/);
    assert.match(source, /Saved V11 at tick/);
    assert.match(source, /Loaded V11 at tick/);
    assert.doesNotMatch(source, />Save V7<|Save V7 format|Save V9 format/);
    assert.doesNotMatch(source, /Saved V7|Loaded V7/);
  });

  test("fatal kernel tick errors put the kernel into fail-stop mode instead of allowing continued mutation", () => {
    const clock = new SimulationClock();
    const kernel = new SimulationKernel({ clock, seed: 31 });
    let mutations = 0;
    kernel.registerSystem({
      id: "faulting-system",
      reads: [],
      writes: ["state"],
      cadence: { every: 1 },
      execute: () => {
        mutations++;
        throw new Error("fatal tick");
      },
    });
    assert.throws(() => kernel.step(), /fatal tick/);
    assert.equal(mutations, 1);
    assert.throws(() => kernel.step(), /faulted/i);
    assert.equal(mutations, 1);
  });

  test("terrain dimensions must be finite positive integers", () => {
    const cell: TerrainCell = {
      elevation: 0.5,
      water: false,
      buildable: true,
      biome: "grass",
    };
    assert.throws(
      () =>
        new TerrainGrid(
          2.5,
          2,
          Array.from({ length: 5 }, () => cell),
        ),
      /invalid terrain dimensions/,
    );
    assert.throws(
      () => TerrainGrid.generate(Number.POSITIVE_INFINITY, 2, 1),
      /invalid terrain dimensions/,
    );
  });

  test("lint is an independent source-quality gate rather than a duplicate typecheck command", async () => {
    const raw = await readFile(
      new URL("../package.json", import.meta.url),
      "utf8",
    );
    const pkg = JSON.parse(raw) as { scripts: Record<string, string> };
    assert.ok(pkg.scripts.lint);
    assert.notEqual(pkg.scripts.lint, pkg.scripts.typecheck);
  });

  test("an immediate save after bulldozing an incident target sanitizes orphaned service state", () => {
    const core = new SimulationCore({ terrain: flatTerrain(), seed: 41 });
    const building = {
      id: "building:lot:test",
      lotId: "lot:test",
      x: 6,
      y: 4,
      zone: "residential" as const,
      definitionId: BUILDING_DEFINITIONS.residential.id,
      status: "occupied" as const,
      constructionStartedTick: 0,
      completionTick: 0,
    };
    core.buildings.restore([building]);
    const incidentId = core.incidents.createIncident(
      "fire",
      building,
      0.8,
      core.clock.tick,
      core.serviceDispatch,
    );
    const incident = core.incidents.getIncident(incidentId)!;
    core.wasteCollection.restore(
      [
        {
          buildingId: building.id,
          currentCollectibleWaste: 8,
          wasteGenerationRate: 1,
          lastCollectionTick: 0,
          missedCollectionCount: 0,
        },
      ],
      0,
      0,
      [],
      [[building.id, incident.serviceJobId]],
    );

    assert.equal(core.bulldozeAt(building.x, building.y).ok, true);
    const saved = serializeCurrent(core);
    assert.ok(
      !saved.services.jobs.some((job) => job.targetBuildingId === building.id),
    );
    assert.ok(
      !saved.services.incidents.some(
        (item) => item.targetBuildingId === building.id,
      ),
    );
    assert.ok(
      !saved.services.waste.buildings.some(
        (state) => state.buildingId === building.id,
      ),
    );
    const restored = hydrateCurrent(structuredClone(saved));
    assert.equal(restored.buildings.getById(building.id), undefined);
  });
});

describe("audit-regressions", () => {
  function flatTerrain(width = 12, height = 8): TerrainGrid {
    const cells: TerrainCell[] = Array.from({ length: width * height }, () => ({
      elevation: 0.5,
      water: false,
      buildable: true,
      biome: "grass" as const,
    }));
    return new TerrainGrid(width, height, cells);
  }

  function occupiedBuilding(
    id: string,
    x: number,
    y: number,
    definitionId = "residential_cottage",
  ): Building {
    const zone = definitionId.startsWith("commercial_")
      ? "commercial"
      : definitionId.startsWith("industrial_")
        ? "industrial"
        : "residential";
    return {
      id,
      lotId: `lot:${x},${y}`,
      x,
      y,
      zone,
      definitionId,
      status: "occupied",
      constructionStartedTick: 0,
      completionTick: 0,
    };
  }

  function roadLine(
    terrain: TerrainGrid,
    y: number,
    fromX = 1,
    toX = 10,
  ): {
    roads: RoadSystem;
    treasury: TreasurySystem;
    graph: TransportationGraph;
  } {
    const roads = new RoadSystem(terrain);
    const treasury = new TreasurySystem(1_000_000);
    assert.equal(
      roads.placePath(
        Array.from({ length: toX - fromX + 1 }, (_, i) => ({
          x: fromX + i,
          y,
        })),
        "local",
        treasury,
      ).ok,
      true,
    );
    const graph = new TransportationGraph();
    graph.rebuildIfNeeded(roads);
    return { roads, treasury, graph };
  }

  function intersectionFixture(): {
    graph: TransportationGraph;
    nodeId: string;
    incomingEdgeId: string;
  } {
    const terrain = flatTerrain(7, 7);
    const roads = new RoadSystem(terrain);
    const treasury = new TreasurySystem(1_000_000);
    assert.equal(
      roads.placePath(
        [
          { x: 1, y: 3 },
          { x: 2, y: 3 },
          { x: 3, y: 3 },
          { x: 4, y: 3 },
          { x: 5, y: 3 },
        ],
        "local",
        treasury,
      ).ok,
      true,
    );
    assert.equal(roads.placePath([{ x: 3, y: 2 }], "local", treasury).ok, true);
    assert.equal(roads.placePath([{ x: 3, y: 4 }], "local", treasury).ok, true);
    const graph = new TransportationGraph();
    graph.rebuildIfNeeded(roads);
    const node = graph.findNodeAt(3, 3);
    assert.ok(node);
    const incoming = graph.edges.find((edge) => edge.to === node.id);
    assert.ok(incoming);
    return { graph, nodeId: node.id, incomingEdgeId: incoming.id };
  }

  function developedCore(): SimulationCore {
    const core = new SimulationCore({
      terrain: flatTerrain(),
      startingFunds: 1_000_000,
      seed: 31,
    });
    assert.equal(
      core.buildRoad(
        [
          { x: 2, y: 4 },
          { x: 3, y: 4 },
          { x: 4, y: 4 },
        ],
        "local",
      ).ok,
      true,
    );
    assert.equal(core.paintZone([{ x: 2, y: 3 }], "residential").painted, 1);
    assert.equal(core.placeUtility("power", 2, 5).ok, true);
    assert.equal(core.placeUtility("water", 3, 5).ok, true);
    core.step(140);
    assert.equal(core.buildings.occupied().length, 1);
    return core;
  }

  test("intersection releases survive an unrelated consumer pass", () => {
    const { graph, nodeId, incomingEdgeId } = intersectionFixture();
    const intersections = new IntersectionSystem();
    intersections.enqueue(nodeId, incomingEdgeId, {
      vehicleId: "vehicle:1",
      travelerWeight: 1,
      queuedTick: 1,
    });
    intersections.enqueue(nodeId, incomingEdgeId, {
      vehicleId: "service-vehicle:1",
      travelerWeight: 1,
      queuedTick: 1,
      priority: "emergency",
    });
    const firstPass = intersections.stepNode(graph, nodeId);
    assert.ok(firstPass.includes("vehicle:1"));
    intersections.removeVehicle("service-vehicle:1");
    const secondPass = intersections.stepNode(graph, nodeId);
    assert.ok(secondPass.includes("vehicle:1"));
  });

  test("intersection services cohorts heavier than one-tick capacity over multiple ticks", () => {
    const { graph, nodeId, incomingEdgeId } = intersectionFixture();
    const intersections = new IntersectionSystem();
    intersections.enqueue(nodeId, incomingEdgeId, {
      vehicleId: "vehicle:heavy",
      travelerWeight: 100,
      queuedTick: 0,
    });
    let released = false;
    for (let tick = 0; tick < 100 && !released; tick++)
      released = intersections
        .stepNode(graph, nodeId)
        .includes("vehicle:heavy");
    assert.equal(released, true);
  });

  test("roads cannot be built through occupied buildings", () => {
    const core = developedCore();
    const building = core.buildings.occupied()[0]!;
    assert.equal(
      core.buildRoad([{ x: building.x, y: building.y }], "local").ok,
      false,
    );
  });

  test("occupied building cells cannot be rezoned or occupied by utilities", () => {
    const core = developedCore();
    const building = core.buildings.occupied()[0]!;
    assert.equal(
      core.paintZone([{ x: building.x, y: building.y }], "commercial").painted,
      0,
    );
    assert.equal(core.placeUtility("power", building.x, building.y).ok, false);
  });

  test("removing sole frontage cannot orphan an existing building from its lot", () => {
    const core = developedCore();
    const building = core.buildings.occupied()[0]!;
    const lot = core.lots
      .list()
      .find((candidate) => candidate.id === building.lotId)!;
    const [x, y] = lot.frontageRoadKey.split(",").map(Number);
    const result = core.bulldozeAt(x!, y!);
    assert.equal(result.ok, false);
    assert.ok(
      core.lots.list().some((candidate) => candidate.id === building.lotId),
    );
    assert.ok(core.buildings.getById(building.id));
  });

  test("service demand uses the instantiated building definition", () => {
    const cottage = occupiedBuilding(
      "building:cottage",
      2,
      2,
      "residential_cottage",
    );
    const apartment = occupiedBuilding(
      "building:apartment",
      3,
      2,
      "residential_apartment",
    );
    const system = new ServiceDemandSystem();
    const snapshot = system.evaluate([cottage, apartment], {
      population: 82,
      workforce: 50,
      unemployed: 0,
      utilityByBuilding: {
        [cottage.id]: { power: 1, water: 1 },
        [apartment.id]: { power: 1, water: 1 },
      },
      wasteByBuilding: {},
      unresolvedByBuilding: {},
      priorAccessByBuilding: {},
    });
    assert.equal(snapshot.perBuilding[cottage.id]?.garbage, 2);
    assert.equal(snapshot.perBuilding[apartment.id]?.garbage, 12);
    assert.ok(
      (snapshot.perBuilding[apartment.id]?.educationStudents ?? 0) >
        (snapshot.perBuilding[cottage.id]?.educationStudents ?? 0),
    );
  });

  test("education uses all reachable school capacity instead of only the nearest school", () => {
    const terrain = flatTerrain(12, 6);
    const { roads, treasury, graph } = roadLine(terrain, 3);
    const facilities = new ServiceFacilitySystem(terrain, roads);
    assert.equal(
      facilities.placeFacility("elementary_school", 2, 2, treasury).ok,
      true,
    );
    assert.equal(
      facilities.placeFacility("elementary_school", 8, 2, treasury).ok,
      true,
    );
    const home = occupiedBuilding(
      "building:home",
      5,
      2,
      "residential_apartment",
    );
    const snapshot = new EducationSystem().evaluate(
      [home],
      200,
      facilities,
      graph,
      new PathfindingSystem(),
      (edge) => edge.freeFlowTicks,
    );
    assert.equal(snapshot.enrolledStudents, 200);
    assert.equal(snapshot.overcrowdedStudents, 0);
  });

  test("one assigned service job does not imply one hundred percent facility utilization", () => {
    const terrain = flatTerrain(12, 6);
    const { roads, treasury, graph } = roadLine(terrain, 3);
    const facilities = new ServiceFacilitySystem(terrain, roads);
    const placed = facilities.placeFacility("fire_station", 2, 2, treasury);
    assert.equal(placed.ok, true);
    const facility = facilities.listFacilities()[0]!;
    const target = occupiedBuilding("building:target", 8, 2);
    const result = new ServiceAccessibilitySystem().evaluateBuilding(
      "fire",
      target,
      1,
      facilities,
      graph,
      new PathfindingSystem(),
      (edge) => edge.freeFlowTicks,
      { utilizationByFacility: { [facility.id]: 1 } },
    );
    assert.ok(result.serviceAccess > 0);
  });

  test("enabling a transit line late does not replay departures from tick zero", () => {
    const terrain = flatTerrain(12, 5);
    const { roads, treasury, graph } = roadLine(terrain, 2);
    const transit = new TransitNetworkSystem(terrain, roads);
    const a = transit.placeStop("surface_stop", 2, 1, treasury).id!;
    const b = transit.placeStop("surface_stop", 8, 1, treasury).id!;
    const lineId = transit.createLine("bus", "Late Line");
    assert.equal(transit.setLineStops(lineId, [a, b]).ok, true);
    transit.setHeadway(lineId, 20);
    transit.setEnabled(lineId, true);
    const operations = new TransitOperationsSystem();
    const vehicles = new TransitVehicleSystem();
    operations.step(
      1000,
      transit,
      vehicles,
      new PassengerQueueSystem(),
      graph,
      new PathfindingSystem(),
      (edge) => edge.freeFlowTicks,
    );
    const snapshot = operations.snapshotLineWithVehicles(lineId, vehicles);
    assert.equal(snapshot.dispatchedRuns, 1);
    assert.equal(snapshot.missedRuns, 0);
  });

  test("transit passenger direction follows route order rather than lexical stop ids", () => {
    const terrain = flatTerrain(12, 5);
    const { roads, treasury, graph } = roadLine(terrain, 2);
    const transit = new TransitNetworkSystem(terrain, roads);
    const a = transit.placeStop("metro_station", 2, 1, treasury).id!;
    const b = transit.placeStop("metro_station", 8, 1, treasury).id!;
    const lineId = transit.createLine("metro", "Reverse IDs");
    assert.equal(transit.setLineStops(lineId, [b, a]).ok, true);
    transit.setHeadway(lineId, 20);
    transit.setFare(lineId, 0);
    transit.setEnabled(lineId, true);
    const trip: MobilityPersonTrip = {
      id: "person:reverse-id",
      sourceTripId: "trip:reverse-id",
      originBuildingId: "origin",
      destinationBuildingId: "destination",
      originRoadNodeId: graph.findNodeAt(8, 2)!.id,
      destinationRoadNodeId: graph.findNodeAt(2, 2)!.id,
      departureTick: 20,
      travelerWeight: 5,
      purpose: "commute",
    };
    const mobility = new MobilityScheduler();
    const snapshot = mobility.tick({
      tick: 20,
      roadGraph: graph,
      transit,
      pathfinding: new PathfindingSystem(),
      roadTravelTime: (edge) => edge.freeFlowTicks * 100,
      costEpoch: 1,
      generateTrips: () => [trip],
      submitCarTrip: () => {},
    });
    assert.equal(snapshot.transitModeShare, 1);
    const queued = mobility.passengers
      .snapshot()
      .queues.flatMap((queue) => queue.cohorts);
    assert.equal(queued.length, 1);
    assert.equal(queued[0]!.directionKey, "forward");
  });

  test("same-node person trips are treated as successful zero-cost travel", () => {
    const terrain = flatTerrain(4, 4);
    const { roads, graph } = roadLine(terrain, 2, 1, 1);
    const transit = new TransitNetworkSystem(terrain, roads);
    const nodeId = graph.findNodeAt(1, 2)!.id;
    const trip: MobilityPersonTrip = {
      id: "person:local",
      sourceTripId: "trip:local",
      originBuildingId: "a",
      destinationBuildingId: "b",
      originRoadNodeId: nodeId,
      destinationRoadNodeId: nodeId,
      departureTick: 1,
      travelerWeight: 3,
      purpose: "commute",
    };
    const mobility = new MobilityScheduler();
    const snapshot = mobility.tick({
      tick: 1,
      roadGraph: graph,
      transit,
      pathfinding: new PathfindingSystem(),
      roadTravelTime: (edge) => edge.freeFlowTicks,
      generateTrips: () => [trip],
      submitCarTrip: () => {},
    });
    assert.equal(snapshot.unmetShare, 0);
    assert.equal(snapshot.carModeShare, 1);
    assert.equal(snapshot.personAccessibility, 1);
  });

  test("traffic records a same-node trip as completed without spawning a vehicle", () => {
    const traffic = new TrafficSystem();
    const route: RouteResult = {
      nodeIds: ["n:1,1"],
      edgeIds: [],
      totalCost: 0,
    };
    const id = traffic.submitTrip(
      {
        id: "trip:local",
        originBuildingId: "a",
        destinationBuildingId: "b",
        departureTick: 5,
        travelerWeight: 2,
        purpose: "commute",
      },
      route,
      5,
      0,
    );
    assert.equal(id, null);
    assert.equal(traffic.completedTrips, 1);
    assert.equal(traffic.recentOutcomes.at(-1)?.success, true);
  });

  test("garbage metrics purge removed buildings and current backlog is not masked by lifetime processing", () => {
    const garbage = new GarbageSystem();
    garbage.restoreBacklog([["building:gone", 50]]);
    const terrain = flatTerrain(4, 4);
    const roads = new RoadSystem(terrain);
    assert.equal(garbage.evaluate([], roads, []).backlog, 0);
    const current = garbage.snapshotDetailed(10, 10_000, 100);
    assert.ok(current.serviceRatio < 0.5);
  });

  test("completed garbage cargo reaches processing even if its source building was demolished", () => {
    const waste = new WasteCollectionSystem();
    waste.restore(
      [],
      0,
      0,
      [["service-job:1", 10]],
      [["building:gone", "service-job:1"]],
    );
    const terrain = flatTerrain(4, 4);
    const roads = new RoadSystem(terrain);
    const facilities = new ServiceFacilitySystem(terrain, roads);
    waste.applyJobs(
      [
        {
          id: "service-job:1",
          type: "garbage_collection",
          department: "garbage",
          targetBuildingId: "building:gone",
          createdTick: 0,
          severity: 1,
          status: "completed",
          accumulatedDelayTicks: 0,
        },
      ],
      facilities,
      10,
    );
    assert.equal(waste.processingQueue, 10);
  });

  test("orphaned service jobs and incidents resolve as failures after demolition", () => {
    const terrain = flatTerrain(4, 4);
    const roads = new RoadSystem(terrain);
    const graph = new TransportationGraph();
    graph.rebuildIfNeeded(roads);
    const facilities = new ServiceFacilitySystem(terrain, roads);
    const vehicles = new ServiceVehicleSystem();
    const dispatch = new ServiceDispatchSystem();
    const incidents = new IncidentSystem(5);
    const target = occupiedBuilding("building:gone", 1, 1);
    const incidentId = incidents.createIncident(
      "police",
      target,
      1,
      0,
      dispatch,
    );
    dispatch.assignWaiting(
      [],
      facilities,
      vehicles,
      graph,
      new PathfindingSystem(),
      (edge) => edge.freeFlowTicks,
      10,
    );
    assert.equal(dispatch.listJobs()[0]?.status, "failed");
    incidents.advance(10, dispatch.listJobs(), [], dispatch);
    assert.equal(incidents.getIncident(incidentId)?.status, "resolved");
  });

  test("full output storage is not misreported as an input shortage", () => {
    const firm: Firm = {
      id: "firm:1",
      buildingId: "building:1",
      zone: "industrial",
      archetype: "light_manufacturing",
      status: "operating",
      jobCapacity: 14,
      filledJobs: 14,
      vacancies: 0,
      productivity: 1,
      cashHealth: 1,
      consecutiveLossCycles: 0,
      consecutiveRecoveryCycles: 0,
      formationTick: 0,
      lastOperatingMargin: 0,
    };
    const inventories = new InventorySystem();
    inventories.syncFirm(firm);
    inventories.seed(firm.id, "industrial_inputs", 50);
    inventories.seed(firm.id, "manufactured_goods", 90);
    const result = new ProductionSystem().runFirmCycle(firm, inventories, {
      utilityRatio: 1,
      serviceRatio: 1,
      localDemand: 1,
    });
    assert.equal(result.throughput, 0);
    assert.equal(result.lostOutputFromInputShortage, 0);
  });

  test("scheduler rejects unordered writer-reader conflicts on overlapping cadences", () => {
    const scheduler = new SystemScheduler();
    scheduler.register({
      id: "writer",
      reads: [],
      writes: ["population"],
      cadence: { every: 1 },
      execute: () => {},
    });
    scheduler.register({
      id: "reader",
      reads: ["population"],
      writes: [],
      cadence: { every: 1 },
      execute: () => {},
    });
    assert.throws(() => scheduler.compile(), /ambiguous .* conflict/i);
  });

  test("same-node pathfinding participates in cache diagnostics", () => {
    const terrain = flatTerrain(4, 4);
    const { graph } = roadLine(terrain, 2, 1, 1);
    const nodeId = graph.findNodeAt(1, 2)!.id;
    const pathfinding = new PathfindingSystem();
    assert.ok(pathfinding.findRoute(graph, nodeId, nodeId));
    assert.equal(pathfinding.diagnostics.requests, 1);
    assert.equal(pathfinding.diagnostics.cacheMisses, 1);
    assert.equal(pathfinding.diagnostics.cacheHits, 0);
  });
});

describe("compound-mutation-rollback", () => {
  function flatTerrain(width = 20, height = 12): TerrainGrid {
    const cells: TerrainCell[] = Array.from({ length: width * height }, () => ({
      elevation: 0.5,
      water: false,
      buildable: true,
      biome: "grass" as const,
    }));
    return new TerrainGrid(width, height, cells);
  }

  function servicedVacantCore(): SimulationCore {
    const core = new SimulationCore({
      terrain: flatTerrain(),
      startingFunds: 300_000,
      seed: 7,
    });
    assert.equal(
      core.buildRoad(
        Array.from({ length: 14 }, (_, index) => ({ x: index + 2, y: 6 })),
        "local",
      ).ok,
      true,
    );
    assert.equal(
      core.paintZone(
        [
          { x: 3, y: 5 },
          { x: 4, y: 5 },
          { x: 5, y: 5 },
        ],
        "residential",
      ).painted,
      3,
    );
    assert.equal(core.placeUtility("power", 4, 7).ok, true);
    assert.equal(core.placeUtility("water", 8, 7).ok, true);
    return core;
  }

  function occupiedResidentialCore(): SimulationCore {
    const core = new SimulationCore({
      terrain: flatTerrain(10, 8),
      startingFunds: 300_000,
      seed: 73,
    });
    assert.equal(
      core.buildRoad(
        [
          { x: 1, y: 4 },
          { x: 2, y: 4 },
          { x: 3, y: 4 },
          { x: 4, y: 4 },
        ],
        "local",
      ).ok,
      true,
    );
    assert.equal(core.paintZone([{ x: 2, y: 3 }], "residential").painted, 1);
    const lot = core.lots.list().find((item) => item.zone === "residential");
    assert.ok(lot);
    core.buildings.restore([
      {
        id: `building:${lot.id}`,
        lotId: lot.id,
        x: lot.x,
        y: lot.y,
        zone: "residential",
        definitionId: "residential_cottage",
        status: "occupied",
        constructionStartedTick: 0,
        completionTick: 0,
      },
    ]);
    core.rebuildCadastreFromLegacyState();
    return core;
  }

  test("development award failure rolls back the entire authoritative tick", () => {
    const core = servicedVacantCore();
    const originalStartDevelopment = core.buildings.startDevelopment.bind(
      core.buildings,
    );
    core.buildings.startDevelopment = (tick, lot, award) => {
      originalStartDevelopment(tick, lot, award);
      throw new Error("forced development award failure");
    };

    let observedFailure = false;
    for (let attempt = 0; attempt < 600 && !observedFailure; attempt++) {
      const before = serializeCoreV9(core);
      const beforeTick = core.clock.tick;
      try {
        core.step(1);
      } catch (error) {
        assert.match(
          error instanceof Error ? error.message : String(error),
          /forced development award failure/,
        );
        assert.equal(core.clock.tick, beforeTick);
        assert.deepEqual(serializeCoreV9(core), before);
        observedFailure = true;
      }
    }

    assert.equal(
      observedFailure,
      true,
      "expected a development award to exercise the forced failure path",
    );
  });

  test("bulldoze failure rolls back building, housing, economy, and cadastral state", () => {
    const core = occupiedResidentialCore();
    const building = core.buildings.list()[0];
    assert.ok(building);
    const before = serializeCoreV9(core);
    const originalRemoveBuilding = core.economyDomain.removeBuilding.bind(
      core.economyDomain,
    );
    core.economyDomain.removeBuilding = (buildingId, tick) => {
      originalRemoveBuilding(buildingId, tick);
      throw new Error("forced bulldoze failure");
    };

    assert.throws(
      () => core.bulldozeAt(building.x, building.y),
      /forced bulldoze failure/,
    );
    assert.deepEqual(serializeCoreV9(core), before);
  });
  test("a failed tick rolls back Transportation 3R and civic institution state with everything else", () => {
    const core = servicedVacantCore();
    assert.equal(core.placeServiceFacility("clinic", 12, 7).ok, true);
    core.civicInstitutions.admitAmbulancePatient(
      core.services.listFacilities()[0]!.id,
      0,
      0.5,
    );
    core.step(25); // the first shift runs at tick 1; the failing tick 26 is the next one
    const originalAdvance = core.incidents.advance.bind(core.incidents);
    core.incidents.advance = () => {
      throw new Error("forced late tick failure");
    };
    const before = serializeCore(core);
    assert.throws(() => core.step(1), /forced late tick failure/);
    core.incidents.advance = originalAdvance;
    const after = serializeCore(core);
    assert.deepEqual(
      after.civicInstitutions,
      before.civicInstitutions,
      "the staffing shift of tick 26 is undone",
    );
    assert.deepEqual(after.transportation3R, before.transportation3R);
    assert.deepEqual(after, before);
    assert.equal(
      core.civicInstitutions.snapshot().lastShiftTick,
      1,
      "the tick-26 shift did not survive the rollback",
    );
  });
});

describe("conservation-regressions", () => {
  test("receiving freight preserves the full cargo quantity when destination storage filled in transit", () => {
    const inventories = new InventorySystem();
    inventories.seed("firm:destination", "manufactured_goods", 95);
    const cargo = inventories.createExternalCargo(
      "manufactured_goods",
      10,
      "shipment:receive-overflow",
    );

    inventories.receiveCargo("firm:destination", cargo);

    assert.equal(
      inventories.get("firm:destination", "manufactured_goods").onHand,
      105,
    );
    assert.equal(inventories.getCargo(cargo.shipmentId), undefined);
  });

  test("cancelling freight preserves the full cargo quantity when source storage refilled in transit", () => {
    const inventories = new InventorySystem();
    inventories.seed("firm:source", "manufactured_goods", 100);
    const cargo = inventories.dispatchCargo(
      "firm:source",
      "manufactured_goods",
      10,
      "shipment:cancel-overflow",
    );
    assert.equal(inventories.add("firm:source", "manufactured_goods", 10), 10);

    inventories.cancelCargo(cargo);

    assert.equal(
      inventories.get("firm:source", "manufactured_goods").onHand,
      110,
    );
    assert.equal(inventories.getCargo(cargo.shipmentId), undefined);
  });
});

describe("phase1r-headless", () => {
  type Cell = Readonly<{ x: number; y: number }>;
  type AcceptancePlacement = Readonly<{
    road: readonly Cell[];
    zone: Cell;
    power: Cell;
    water: Cell;
  }>;

  const CARDINAL = Object.freeze([
    Object.freeze([0, -1] as const),
    Object.freeze([1, 0] as const),
    Object.freeze([0, 1] as const),
    Object.freeze([-1, 0] as const),
  ]);

  function cellKey(cell: Cell): string {
    return `${cell.x},${cell.y}`;
  }

  function findAcceptancePlacement(core: SimulationCore): AcceptancePlacement {
    for (let y = 1; y < core.terrain.height - 1; y += 1) {
      for (let x = 1; x < core.terrain.width - 3; x += 1) {
        const road = Object.freeze([
          Object.freeze({ x, y }),
          Object.freeze({ x: x + 1, y }),
          Object.freeze({ x: x + 2, y }),
        ]);
        if (!road.every((cell) => core.terrain.isBuildable(cell.x, cell.y)))
          continue;

        const roadKeys = new Set(road.map(cellKey));
        const adjacentByKey = new Map<string, Cell>();
        for (const roadCell of road) {
          for (const [dx, dy] of CARDINAL) {
            const candidate = Object.freeze({
              x: roadCell.x + dx,
              y: roadCell.y + dy,
            });
            if (
              candidate.x < 0 ||
              candidate.y < 0 ||
              candidate.x >= core.terrain.width ||
              candidate.y >= core.terrain.height
            )
              continue;
            if (
              roadKeys.has(cellKey(candidate)) ||
              !core.terrain.isBuildable(candidate.x, candidate.y)
            )
              continue;
            adjacentByKey.set(cellKey(candidate), candidate);
          }
        }

        const adjacent = [...adjacentByKey.values()].sort(
          (a, b) => a.y - b.y || a.x - b.x,
        );
        if (adjacent.length < 3) continue;
        const zone = adjacent[0];
        const power = adjacent[1];
        const water = adjacent[2];
        if (!zone || !power || !water) continue;
        return Object.freeze({ road, zone, power, water });
      }
    }
    throw new Error("no deterministic 1R acceptance placement found");
  }

  test("Phase 1R generates, plays, floods, saves, restores, and continues deterministically", () => {
    const core = new SimulationCore({
      width: 48,
      height: 32,
      seed: 20260825,
      worldConfig: { preset: "river_valley" },
    });

    assert.equal(core.world.mode, "generated-1r");
    assert.equal(core.world.geography.list("region").length, 1);
    assert.ok(core.world.geography.list("municipality").length > 0);
    assert.ok(core.world.geography.list("district").length > 0);
    assert.ok(core.world.geography.list("neighborhood").length > 0);
    assert.ok(core.world.geography.list("block").length > 0);
    assert.ok(core.world.hydrology.channels().length >= 1);

    const placement = findAcceptancePlacement(core);
    const roadResult = core.buildRoad(placement.road, "local");
    assert.equal(roadResult.ok, true);
    assert.ok(roadResult.cost > 0);

    const zoneResult = core.paintZone([placement.zone], "residential");
    assert.equal(zoneResult.painted, 1);

    const powerResult = core.placeUtility(
      "power",
      placement.power.x,
      placement.power.y,
    );
    const waterResult = core.placeUtility(
      "water",
      placement.water.x,
      placement.water.y,
    );
    assert.equal(powerResult.ok, true);
    assert.equal(waterResult.ok, true);

    core.step(250);
    assert.equal(core.clock.tick, 250);

    const flood = core.runDesignStorm({
      id: "acceptance-storm",
      rainfallMm: 80,
      durationHours: 2,
    });
    assert.ok(
      flood.depthMeters.every((depth) => Number.isFinite(depth) && depth >= 0),
    );
    assert.ok(
      Math.abs(flood.balanceError) <=
        Math.max(1e-9, flood.rainfallVolume * 1e-9),
    );

    const saved = serializeCore(core);
    assert.equal(saved.saveVersion, 12);
    assert.equal(saved.gameVersion, "0.12.0-mobility-transit");

    const loaded = hydrateCore(structuredClone(saved));
    assert.deepEqual(
      loaded.world.snapshotAuthoritative(),
      core.world.snapshotAuthoritative(),
    );
    assert.deepEqual(serializeCore(loaded), saved);

    core.step(300);
    loaded.step(300);
    assert.deepEqual(serializeCore(loaded), serializeCore(core));

    console.log("PHASE1R_HEADLESS_ACCEPTANCE", {
      road: placement.road,
      zone: placement.zone,
      power: placement.power,
      water: placement.water,
      floodedCells: flood.depthMeters.filter((depth) => depth > 0).length,
      balanceError: flood.balanceError,
      finalTick: core.clock.tick,
    });
  });
});

describe("stack0-kernel-rollback", () => {
  test("failed kernel ticks restore authoritative participants and kernel sequencing exactly", () => {
    const clock = new SimulationClock();
    const kernel = new SimulationKernel({ clock, seed: 91 });
    const domain = { value: 7 };

    kernel.registerTransactionParticipant({
      id: "test-domain",
      snapshot: () => domain.value,
      restore: (snapshot) => {
        domain.value = snapshot;
      },
    });
    kernel.commands.registerHandler("Mutate", (_command, context) => {
      domain.value = 11;
      context.events.append(context.tick, {
        type: "CommandMutation",
        source: "test",
        payload: { value: domain.value },
      });
      context.random.stream("rollback").next();
    });
    kernel.commands.enqueue({ type: "Mutate", payload: null }, 1);
    kernel.registerSystem({
      id: "forced-failure",
      reads: [],
      writes: ["test-domain"],
      cadence: { every: 1 },
      execute: (context) => {
        domain.value = 19;
        context.events.append(context.tick, {
          type: "SystemMutation",
          source: "test",
          payload: { value: domain.value },
        });
        context.random.stream("rollback").next();
        throw new Error("forced stack0 rollback failure");
      },
    });

    const commandsBefore = kernel.commands.snapshot();
    const eventsBefore = kernel.events.snapshot();
    const randomBefore = kernel.random.snapshot();

    assert.throws(() => kernel.step(1), /forced stack0 rollback failure/);
    assert.equal(clock.tick, 0);
    assert.equal(domain.value, 7);
    assert.deepEqual(kernel.commands.snapshot(), commandsBefore);
    assert.deepEqual(kernel.events.snapshot(), eventsBefore);
    assert.deepEqual(kernel.random.snapshot(), randomBefore);
    assert.equal(kernel.diagnosticSnapshot().faulted, true);
  });
});

describe("stack0-transit-recovery", () => {
  function passenger(
    lineId: string,
    from: string,
    to: string,
  ): TransitPassengerCohort {
    return {
      id: "cohort:recovery",
      personTripId: "trip:recovery",
      travelerWeight: 7,
      lineId,
      directionKey: "forward",
      boardingStopId: from,
      alightingStopId: to,
      destinationRoadNodeId: "n:9,2",
      enqueuedTick: 0,
      transferLegs: [],
    };
  }

  test("failed transit runs requeue onboard passenger cohorts without loss or duplication", () => {
    const terrain = TerrainGrid.generate(12, 5, 4);
    const roads = new RoadSystem(terrain);
    const treasury = new TreasurySystem(1_000_000);
    roads.placePath(
      Array.from({ length: 10 }, (_, index) => ({ x: index + 1, y: 2 })),
      "local",
      treasury,
    );
    const graph = new TransportationGraph();
    graph.rebuildIfNeeded(roads);
    const network = new TransitNetworkSystem(terrain, roads);
    const firstStop = network.placeStop("surface_stop", 2, 1, treasury).id!;
    const secondStop = network.placeStop("surface_stop", 8, 1, treasury).id!;
    const lineId = network.createLine("bus", "Recovery line");
    assert.equal(
      network.setLineStops(lineId, [firstStop, secondStop]).ok,
      true,
    );
    network.setEnabled(lineId, true);

    const queues = new PassengerQueueSystem();
    assert.equal(
      queues.enqueue(
        firstStop,
        lineId,
        "forward",
        passenger(lineId, firstStop, secondStop),
      ),
      true,
    );
    const vehicles = new TransitVehicleSystem();
    const line = network.getLine(lineId)!;
    const vehicleId = vehicles.dispatchRun(line, 0)!;
    const pathfinding = new PathfindingSystem();

    vehicles.step(
      0,
      network,
      queues,
      graph,
      pathfinding,
      (edge) => edge.freeFlowTicks,
    );
    assert.equal(queues.waitingWeight(firstStop, lineId, "forward"), 0);
    assert.equal(
      vehicles
        .getVehicle(vehicleId)!
        .onboard.reduce((sum, cohort) => sum + cohort.travelerWeight, 0),
      7,
    );

    network.setEnabled(lineId, false);
    const failureEvents = vehicles.step(
      1,
      network,
      queues,
      graph,
      pathfinding,
      (edge) => edge.freeFlowTicks,
    );

    assert.equal(vehicles.getVehicle(vehicleId), undefined);
    assert.equal(queues.waitingWeight(firstStop, lineId, "forward"), 7);
    const recovered = queues.peek(firstStop, lineId, "forward");
    assert.equal(recovered.length, 1);
    assert.equal(recovered[0]!.id, "cohort:recovery");
    assert.equal(recovered[0]!.travelerWeight, 7);
    assert.equal(
      failureEvents.filter((event) => event.type === "run_failed").length,
      1,
    );
    assert.equal(
      failureEvents.find((event) => event.type === "run_failed")!.weight,
      7,
    );
  });
});

describe("trip-demand-conservation", () => {
  function occupiedBuilding(id: string, zone: Building["zone"]): Building {
    const definitionId =
      zone === "residential"
        ? "residential_cottage"
        : zone === "commercial"
          ? "commercial_shop"
          : "industrial_factory";
    return {
      id,
      lotId: `lot:${id}`,
      x: 0,
      y: 0,
      zone,
      definitionId,
      status: "occupied",
      constructionStartedTick: 0,
      completionTick: 0,
    };
  }

  function totalWeight(
    trips: readonly Readonly<{ travelerWeight: number }>[],
  ): number {
    return trips.reduce((sum, trip) => sum + trip.travelerWeight, 0);
  }

  test("commute generation conserves the employed traveler pool across many homes", () => {
    const homes = Array.from({ length: 100 }, (_, index) =>
      occupiedBuilding(`home:${String(index).padStart(3, "0")}`, "residential"),
    );
    const job = occupiedBuilding("job:1", "industrial");
    const trips = new TripGenerationSystem(17).generate(
      10,
      [...homes, job],
      100,
      1,
    );
    const commutes = trips.filter((trip) => trip.purpose === "commute");

    assert.equal(commutes.length, homes.length);
    assert.ok(Math.abs(totalWeight(commutes) - 1) < 1e-9);
  });

  test("shopping generation conserves the shopper pool across many homes", () => {
    const homes = Array.from({ length: 100 }, (_, index) =>
      occupiedBuilding(`home:${String(index).padStart(3, "0")}`, "residential"),
    );
    const shop = occupiedBuilding("shop:1", "commercial");
    const population = 10;
    const shopperPool = Math.round(population * 0.25);
    const trips = new TripGenerationSystem(23).generate(
      10,
      [...homes, shop],
      population,
      0,
    );
    const shopping = trips.filter((trip) => trip.purpose === "shopping");

    assert.equal(shopping.length, homes.length);
    assert.ok(Math.abs(totalWeight(shopping) - shopperPool) < 1e-9);
  });
});
