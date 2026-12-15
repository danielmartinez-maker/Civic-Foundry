import assert from "node:assert/strict";
import { performance } from "node:perf_hooks";
import test, { describe } from "node:test";
import {
  hydrateCore,
  hydrateCoreV6,
  type SaveV3,
  serializeCore as serializeCore__save_v3,
  serializeCore as serializeCore__save_v4,
  serializeCore as serializeCore__save_v5,
  serializeCoreV4 as serializeCore,
  serializeCoreV4,
  serializeCoreV5 as serializeCoreV5__save_v6,
  serializeCoreV6,
} from "../src/save/save.ts";
import { hydrateCoreV5, serializeCoreV5 } from "../src/save/saveV5.ts";
import { type Building } from "../src/simulation/buildings/BuildingSystem.ts";
import { SimulationCore } from "../src/simulation/core/SimulationCore.ts";
import { type TransitPassengerCohort } from "../src/simulation/transit/PassengerQueueSystem.ts";
import {
  type TerrainCell,
  TerrainGrid,
} from "../src/world/terrain/TerrainGrid.ts";
import {
  buildComparisonCity,
  fixtureBuildingId,
  seedOccupiedParcelSites,
} from "./support/parcelTrafficFixture.ts";

describe("phase3-headless: tick budget", () => {
  test("5,000 active simulation ticks remain finite and report traffic timing", () => {
    const core = buildComparisonCity("collector", 444);
    const started = performance.now();
    core.step(5_000);
    const elapsedMs = performance.now() - started;
    const save = serializeCore(core);
    assert.ok(Number.isFinite(core.population.population));
    assert.ok(Number.isFinite(core.trafficSnapshot.congestionIndex));
    assert.ok(Number.isFinite(core.treasury.balance));
    assert.ok(core.treasury.balance >= 0);
    assert.equal(save.saveVersion, 4);
    console.log(
      "PHASE3_TICK_BENCHMARK",
      JSON.stringify({
        elapsedMs: Number(elapsedMs.toFixed(2)),
        msPer1000Ticks: Number((elapsedMs / 5).toFixed(2)),
        activeVehicles: core.traffic.activeVehicles.length,
      }),
    );
  });
});

describe("save-v3", () => {
  const serializeCore = serializeCore__save_v3;

  function flatTerrain(width = 24, height = 14): TerrainGrid {
    const cells: TerrainCell[] = Array.from({ length: width * height }, () => ({
      elevation: 0.5,
      water: false,
      buildable: true,
      biome: "grass" as const,
    }));
    return new TerrainGrid(width, height, cells);
  }

  function managedCore(): SimulationCore {
    const core = new SimulationCore({
      terrain: flatTerrain(),
      startingFunds: 300_000,
      seed: 91,
    });
    core.buildRoad(
      Array.from({ length: 18 }, (_, i) => ({ x: i + 2, y: 7 })),
      "collector",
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
        { x: 15, y: 6 },
        { x: 17, y: 6 },
      ],
      "industrial",
    );
    assert.equal(core.placeUtility("power", 4, 8).ok, true);
    assert.equal(core.placeUtility("water", 9, 8).ok, true);
    assert.equal(core.placeUtility("landfill", 14, 8).ok, true);
    core.taxes.setRate("residential", 0.12);
    assert.ok(
      core.cadastre.listParcels().length >= 7,
      "save fixture must retain distinct canonical trip origins and destinations",
    );

    seedOccupiedParcelSites(
      core,
      [
        { x: 3, y: 6, zone: "residential" },
        { x: 5, y: 6, zone: "residential" },
        { x: 7, y: 6, zone: "residential" },
        { x: 10, y: 6, zone: "commercial" },
        { x: 12, y: 6, zone: "commercial" },
        { x: 15, y: 6, zone: "industrial" },
        { x: 17, y: 6, zone: "industrial" },
      ],
      24,
    );
    core.step(200);

    core.transportationGraph.rebuildIfNeeded(core.roads);
    const start = core.transportationGraph.findNodeAt(3, 7);
    const end = core.transportationGraph.findNodeAt(17, 7);
    assert.ok(start, "save fixture origin must resolve to the road graph");
    assert.ok(end, "save fixture destination must resolve to the road graph");
    const route = core.pathfinding.findRoute(
      core.transportationGraph,
      start.id,
      end.id,
    );
    assert.ok(route, "save fixture must have a routable active traffic path");
    const vehicleId = core.traffic.submitTrip(
      {
        id: "save-fixture-active-trip",
        originBuildingId: fixtureBuildingId(3, 6),
        destinationBuildingId: fixtureBuildingId(17, 6),
        departureTick: core.clock.tick,
        travelerWeight: 3,
        purpose: "commute",
      },
      route,
      core.clock.tick,
    );
    assert.ok(
      vehicleId,
      "save fixture must contain an explicit in-flight traffic vehicle",
    );
    return core;
  }

  test("current Save V9 round-trips authoritative city and active traffic state", () => {
    const core = managedCore();
    assert.ok(core.traffic.activeVehicles.length > 0);
    const save = serializeCore(core);
    assert.equal(save.saveVersion, 12);
    const hydrated = hydrateCore(JSON.parse(JSON.stringify(save)));
    assert.deepEqual(serializeCore(hydrated), save);
  });

  test("current save deterministic continuation produces identical authoritative state", () => {
    const original = managedCore();
    const hydrated = hydrateCore(serializeCore(original));
    original.step(500);
    hydrated.step(500);
    assert.deepEqual(serializeCore(hydrated), serializeCore(original));
  });

  test("hydrate rejects corrupt active traffic edge references before returning a live core", () => {
    const save = serializeCore(managedCore());
    assert.ok(save.traffic.vehicles.length > 0);
    const corrupt: SaveV3 = JSON.parse(JSON.stringify(save));
    const first = corrupt.traffic.vehicles[0]!;
    first.edgeIds[0] = "e:missing>edge";
    assert.throws(() => hydrateCore(corrupt), /traffic edge/i);
  });

  test("V2 migration initializes empty traffic state without inventing successful history", () => {
    const v3 = serializeCore(managedCore());
    const {
      traffic: _traffic,
      intersections: _intersections,
      tripGeneration: _tripGeneration,
      ...base
    } = v3;
    const v2 = { ...base, saveVersion: 2 };
    const hydrated = hydrateCore(v2);
    assert.equal(hydrated.traffic.activeVehicles.length, 0);
    assert.equal(hydrated.traffic.recentOutcomes.length, 0);
    assert.equal(hydrated.traffic.completedTrips, 0);
    assert.equal(hydrated.traffic.failedTrips, 0);
    assert.equal(hydrated.intersections.queueLength(), 0);
  });
});

describe("save-v4", () => {
  const serializeCore = serializeCore__save_v4;

  function flatTerrain(width = 30, height = 18): TerrainGrid {
    const cells: TerrainCell[] = Array.from({ length: width * height }, () => ({
      elevation: 0.5,
      water: false,
      buildable: true,
      biome: "grass" as const,
    }));
    return new TerrainGrid(width, height, cells);
  }

  function b(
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

  function serviceCore(): SimulationCore {
    const core = new SimulationCore({
      terrain: flatTerrain(),
      startingFunds: 900_000,
      seed: 44,
    });
    core.buildRoad(
      Array.from({ length: 22 }, (_, i) => ({ x: i + 2, y: 9 })),
      "collector",
    );
    core.buildings.restore([b("home", 19, 8), b("shop", 18, 8, "commercial")]);
    core.population.restore(9);
    core.placeUtility("power", 14, 8);
    core.placeUtility("water", 15, 8);
    core.placeServiceFacility("fire_station", 3, 8);
    core.placeServiceFacility("police_station", 5, 8);
    core.placeServiceFacility("clinic", 7, 8);
    core.placeServiceFacility("elementary_school", 9, 8);
    core.placeServiceFacility("landfill", 11, 8);
    core.setServiceFunding("fire", 125);
    core.step(100);
    core.incidents.createIncident(
      "fire",
      core.buildings.getById("home")!,
      0.9,
      core.clock.tick,
      core.serviceDispatch,
    );
    core.step(10);
    return core;
  }

  test("current Save V9 round-trips authoritative public-service state and active service vehicles", () => {
    const core = serviceCore();
    const save = serializeCore(core);
    assert.equal(save.saveVersion, 12);
    assert.ok(save.services.facilities.length >= 5);
    assert.ok(save.services.jobs.length > 0);
    assert.ok(save.services.vehicles.length > 0);
    const loaded = hydrateCore(JSON.parse(JSON.stringify(save)));
    assert.deepEqual(serializeCore(loaded), save);
  });

  test("current save deterministic continuation reproduces identical authoritative state", () => {
    const a = serviceCore();
    const bCore = hydrateCore(JSON.parse(JSON.stringify(serializeCore(a))));
    a.step(180);
    bCore.step(180);
    assert.deepEqual(serializeCore(bCore), serializeCore(a));
  });

  test("V3 migration initializes public-service state at defaults without invented outcomes", () => {
    const core = new SimulationCore({
      terrain: flatTerrain(),
      seed: 9,
      startingFunds: 100_000,
    });
    core.buildRoad(
      [
        { x: 2, y: 5 },
        { x: 3, y: 5 },
      ],
      "local",
    );
    const v4 = serializeCore(core) as any;
    const v3: any = { ...v4, saveVersion: 3, gameVersion: "0.3.0-rebuild" };
    delete v3.services;
    delete v3.serviceCached;
    const loaded = hydrateCore(v3);
    assert.equal(loaded.services.listFacilities().length, 0);
    assert.deepEqual(loaded.services.fundingSnapshot(), {
      fire: 100,
      police: 100,
      healthcare: 100,
      education: 100,
      garbage: 100,
    });
    assert.equal(loaded.serviceDispatch.listJobs().length, 0);
    assert.equal(loaded.incidents.listIncidents().length, 0);
    assert.equal(loaded.serviceVehicles.listVehicles().length, 0);
  });

  test("hydrate rejects corrupt service-vehicle road references before returning a live core", () => {
    const save: any = serializeCore(serviceCore());
    const moving = save.services.vehicles.find(
      (vehicle: any) =>
        vehicle.edgeIds.length > 0 || vehicle.returnEdgeIds.length > 0,
    );
    assert.ok(moving);
    if (moving.edgeIds.length > 0) moving.edgeIds[0] = "edge:missing";
    else moving.returnEdgeIds[0] = "edge:missing";
    assert.throws(() => hydrateCore(save), /service vehicle edge reference/);
  });

  test("active service state survives save/load and road demolition without stale intersection deadlock", () => {
    const loaded = hydrateCore(
      JSON.parse(JSON.stringify(serializeCore(serviceCore()))),
    );
    const road = loaded.roads
      .list()
      .find((cell) => cell.x === 10 && cell.y === 9)!;
    loaded.roads.remove(road.x, road.y);
    loaded.step(25);
    assert.equal(loaded.intersections.queueLength() >= 0, true);
    for (const vehicle of loaded.serviceVehicles.listVehicles()) {
      const route =
        vehicle.state === "returning" ? vehicle.returnEdgeIds : vehicle.edgeIds;
      if (vehicle.state === "outbound" || vehicle.state === "returning") {
        assert.equal(
          route
            .slice(vehicle.currentEdgeIndex)
            .some((edgeId) => !loaded.transportationGraph.getEdge(edgeId)),
          false,
        );
      }
    }
  });
});

describe("save-v5", () => {
  const serializeCore = serializeCore__save_v5;

  function flatTerrain(width = 16, height = 6): TerrainGrid {
    const cells: TerrainCell[] = Array.from({ length: width * height }, () => ({
      elevation: 0.5,
      water: false,
      buildable: true,
      biome: "grass",
    }));
    return new TerrainGrid(width, height, cells);
  }

  function transitCore(): SimulationCore {
    const core = new SimulationCore({
      terrain: flatTerrain(),
      seed: 55,
      startingFunds: 1_000_000,
    });
    core.buildRoad(
      Array.from({ length: 12 }, (_, i) => ({ x: i + 1, y: 3 })),
      "local",
    );
    core.transportationGraph.rebuildIfNeeded(core.roads);
    const a = core.transit.placeStop("surface_stop", 2, 2, core.treasury).id!;
    const b = core.transit.placeStop("surface_stop", 10, 2, core.treasury).id!;
    const line = core.transit.createLine("bus", "V5 Line");
    assert.equal(core.transit.setLineStops(line, [a, b]).ok, true);
    core.transit.setHeadway(line, 20);
    core.transit.setFare(line, 2);
    core.transit.setEnabled(line, true);
    core.mobility.operations.setFleetLimit(line, 1);
    const passenger: TransitPassengerCohort = {
      id: "save-passenger:1",
      personTripId: "save-trip:1",
      travelerWeight: 25,
      lineId: line,
      directionKey: "forward",
      boardingStopId: a,
      alightingStopId: b,
      destinationRoadNodeId: "n:10,3",
      enqueuedTick: 0,
      transferLegs: [],
    };
    core.mobility.passengers.enqueue(a, line, "forward", passenger);
    core.step(14);
    assert.ok(core.mobility.vehicles.listVehicles().length > 0);
    return core;
  }

  test("default save API is V9 while explicit V5 round-trips authoritative transit state exactly", () => {
    const core = transitCore();
    const save = serializeCore(core);
    assert.equal(save.saveVersion, 12);
    const defaultRestored = hydrateCore(save);
    assert.deepEqual(serializeCore(defaultRestored), save);
    const saveV5 = serializeCoreV5(core);
    assert.equal(saveV5.saveVersion, 5);
    const restored = hydrateCoreV5(saveV5);
    assert.deepEqual(serializeCoreV5(restored), saveV5);
  });

  test("Save V5 active transit continuation is deterministic", () => {
    const uninterrupted = transitCore();
    const save = serializeCoreV5(uninterrupted);
    const restored = hydrateCoreV5(save);
    uninterrupted.step(120);
    restored.step(120);
    assert.deepEqual(serializeCoreV5(restored), serializeCoreV5(uninterrupted));
  });

  test("Save V5 rejects corrupt transit references before returning a core", () => {
    const save = structuredClone(serializeCoreV5(transitCore()));
    const first = save.transit.mobility.vehicles.vehicles[0];
    assert.ok(first);
    if (first) (first as { lineId: string }).lineId = "transit-line:missing";
    assert.throws(
      () => hydrateCoreV5(save),
      /invalid transit vehicle line reference/,
    );
  });

  test("V4 migrates honestly to empty V5 transit state", () => {
    const legacyCore = new SimulationCore({
      terrain: flatTerrain(),
      seed: 99,
      startingFunds: 100_000,
    });
    legacyCore.buildRoad(
      [
        { x: 1, y: 3 },
        { x: 2, y: 3 },
        { x: 3, y: 3 },
      ],
      "local",
    );
    const v4 = serializeCoreV4(legacyCore);
    assert.equal(v4.saveVersion, 4);
    const migrated = hydrateCoreV5(v4);
    assert.deepEqual(migrated.transit.listStops(), []);
    assert.deepEqual(migrated.transit.listLines(), []);
    assert.equal(migrated.mobility.vehicles.listVehicles().length, 0);
    assert.equal(serializeCoreV5(migrated).saveVersion, 5);
  });
});

describe("save-v6", () => {
  const serializeCoreV5 = serializeCoreV5__save_v6;

  function flat(width = 40, height = 24) {
    const cells: TerrainCell[] = Array.from({ length: width * height }, () => ({
      elevation: 0.5,
      water: false,
      buildable: true,
      biome: "grass" as const,
    }));
    return new TerrainGrid(width, height, cells);
  }

  function buildCity(): SimulationCore {
    const core = new SimulationCore({
      terrain: flat(),
      startingFunds: 1_000_000,
      seed: 77,
    });
    core.buildRoad(
      Array.from({ length: 40 }, (_, x) => ({ x, y: 12 })),
      "collector",
    );
    for (let x = 4; x <= 12; x++) core.paintZone([{ x, y: 11 }], "residential");
    for (let x = 22; x <= 27; x++) core.paintZone([{ x, y: 11 }], "commercial");
    for (let x = 28; x <= 34; x++) core.paintZone([{ x, y: 11 }], "industrial");
    for (const [x, y] of [
      [6, 13],
      [10, 13],
      [14, 13],
    ] as const)
      core.placeUtility("power", x, y);
    for (const [x, y] of [
      [18, 13],
      [22, 13],
      [26, 13],
    ] as const)
      core.placeUtility("water", x, y);
    for (const [x, y] of [
      [30, 13],
      [33, 13],
      [36, 13],
    ] as const)
      core.placeUtility("landfill", x, y);
    return core;
  }

  function advanceUntilFreight(core: SimulationCore, max = 3500): void {
    for (
      let i = 0;
      i < max && core.economyDomain.freightVehicles.activeCount() === 0;
      i++
    )
      core.step(1);
    assert.ok(
      core.economyDomain.freightVehicles.activeCount() > 0,
      "expected active freight before save",
    );
  }

  test("explicit Save V6 serializer preserves the Phase 6 economy envelope", () => {
    const core = buildCity();
    core.step(1200);
    const save = serializeCoreV6(core);
    assert.equal(save.saveVersion, 6);
    assert.equal(save.gameVersion, "0.6.0-metropolitan");
    assert.ok("economyDomain" in save);
  });

  test("loading V5 through the V6 hydrator does not fabricate Phase 6 economic history", () => {
    const core = buildCity();
    core.step(800);
    const v5 = serializeCoreV5(core);
    const loaded = hydrateCoreV6(v5);
    const economy = loaded.economyDomain.snapshot(loaded.clock.tick);
    assert.equal(economy.activeFirms, 0);
    assert.equal(economy.cumulativeImports, 0);
    assert.equal(economy.cumulativeExports, 0);
    assert.equal(economy.businessFormations, 0);
    assert.equal(economy.businessClosures, 0);
  });

  test("Save V6 resumes active firms freight and financial accruals identically", () => {
    const uninterrupted = buildCity();
    advanceUntilFreight(uninterrupted);
    const save = serializeCoreV6(uninterrupted);
    const loaded = hydrateCoreV6(structuredClone(save));
    assert.deepEqual(serializeCoreV6(loaded), save);
    // V6 predates Transportation 3R: loading it starts parking occupancy and crash
    // history neutrally (Save V10 is the format that carries them). Mirror that
    // migration on the reference so the comparison isolates what V6 does encode.
    uninterrupted.transportation3R.parking.restore(
      loaded.transportation3R.parking.snapshot(),
    );
    uninterrupted.transportation3R.incidents.restore(
      loaded.transportation3R.incidents.snapshot(),
    );
    uninterrupted.step(700);
    loaded.step(700);
    assert.deepEqual(serializeCoreV6(loaded), serializeCoreV6(uninterrupted));
  });

  test("Save V6 rejects freight routes referencing missing road edges", () => {
    const core = buildCity();
    advanceUntilFreight(core);
    const save = structuredClone(serializeCoreV6(core));
    const [vehicle, ...remainingVehicles] =
      save.economyDomain.freightVehicles.vehicles;
    assert.ok(vehicle);
    const corrupted = {
      ...save,
      economyDomain: {
        ...save.economyDomain,
        freightVehicles: {
          ...save.economyDomain.freightVehicles,
          vehicles: [
            { ...vehicle, routeEdgeIds: ["missing-edge"] },
            ...remainingVehicles,
          ],
        },
      },
    };
    assert.throws(
      () => hydrateCoreV6(corrupted),
      /freight.*road|road.*freight/i,
    );
  });
});
