import test from "node:test";
import assert from "node:assert/strict";
import {
  TransportNetworkStore,
  validateTransportAuthority,
} from "../src/simulation/transportation/TransportNetworkStore.ts";
import {
  ALL_VEHICLE_PERMISSIONS,
  type TransportNetworkAuthority,
  VEHICLE_PERMISSION,
} from "../src/simulation/transportation/TransportNetworkTypes.ts";
import { TreasurySystem } from "../src/simulation/treasury/TreasurySystem.ts";
import { TransportationGraph } from "../src/simulation/traffic/TransportationGraph.ts";
import { GeneralizedTravelCostSystem } from "../src/simulation/transportation/MovementAwarePathfindingSystem.ts";
import {
  CRASH_EVALUATION_INTERVAL_TICKS,
  MANAGED_PARKING_PREFIX,
  PARKING_METER_RATE_RANGE,
  ParkingAuthoritySystem,
  Transportation3RRuntime,
  TRANSPORTATION_3R_INVARIANT_INTERVAL_TICKS,
  crashSeverityForIncident,
  deriveParkingFacilities,
  transportationWeatherWetness,
  validateTransportation3R,
  type Transportation3RConsistencyInput,
} from "../src/simulation/transportation/TransportNetworkStore.ts";
import { LegacySimulationCore } from "../src/simulation/core/LegacySimulationCore.ts";
import { hydrateCore, serializeCore } from "../src/save/save.ts";
import { serializeCoreV22, serializeCoreV31 } from "../src/save/saveV9.ts";
import { IncidentSystem } from "../src/simulation/services/IncidentSystem.ts";
import {
  ServiceDispatchSystem,
  validateCrashResponses,
} from "../src/simulation/services/ServiceDispatchSystem.ts";
import { ServiceFacilitySystem } from "../src/simulation/services/ServiceFacilitySystem.ts";
import { ServiceVehicleSystem } from "../src/simulation/services/ServiceVehicleSystem.ts";
import { PathfindingSystem } from "../src/simulation/traffic/PathfindingSystem.ts";
import {
  DEFAULT_SIGNAL_TIMING,
  IntersectionSystem,
} from "../src/simulation/traffic/IntersectionSystem.ts";
import type { Building } from "../src/simulation/buildings/BuildingSystem.ts";
import { RoadSystem } from "../src/world/roads/RoadSystem.ts";
import {
  type TerrainCell,
  TerrainGrid,
} from "../src/world/terrain/TerrainGrid.ts";
import { SimulationCore } from "../src/simulation/core/SimulationCore.ts";
import {
  captureAuthoritativeTransactionCheckpoint,
  restoreAuthoritativeTransactionCheckpoint,
} from "../src/simulation/core/AuthoritativeTransactionCheckpoint.ts";
import { seedOccupiedParcelSites } from "./support/parcelTrafficFixture.ts";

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
    const cells: TerrainCell[] = Array.from({ length: width * height }, () => ({
      elevation: 0.5,
      water: false,
      buildable: true,
      biome: "grass",
    }));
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
    const cells: TerrainCell[] = Array.from({ length: width * height }, () => ({
      elevation: 0.5,
      water: false,
      buildable: true,
      biome: "grass",
    }));
    return new TerrainGrid(width, height, cells);
  }

  function crossroads(type: "local" | "arterial"): {
    runtime: Transportation3RRuntime;
    graph: TransportationGraph;
    roads: RoadSystem;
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
    return { runtime, graph, roads };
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

  function crashCountInWeatherWindows(
    windows: readonly number[],
    vehicles: number,
  ): number {
    const { runtime, graph } = crossroads("arterial");
    const metrics = loadedMetrics(graph, vehicles);
    let count = 0;
    for (const window of windows) {
      for (
        let offset = 0;
        offset < 240;
        offset += CRASH_EVALUATION_INTERVAL_TICKS
      ) {
        const tick = window * 240 + offset;
        count += runtime.generateCrashes({
          seed: 9,
          tick,
          edgeMetrics: metrics,
        }).length;
        // Clear generated crashes so the active-crash cap does not mask risk differences.
        for (const incident of runtime.incidents.active())
          runtime.incidents.remove(incident.id);
      }
    }
    return count;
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
    // Low-intensity commercial is the retail shop definition: its curb is metered
    // (maintainer decision, see the priced-lots tests below), not free.
    assert.equal(
      low.find((facility) => facility.id.startsWith("inv:curb:"))
        ?.curbRegulation,
      "metered",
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

  // Live-core parking-price mode shift (3R audit F4 follow-up): the same seeded city
  // at meter rate 1 vs the range maximum. Break this catches: the meter rate stops
  // reaching the car generalized cost (e.g. the parking price term removed from
  // SimulationCoreBase.generalizedTravelCost), leaving both cores' choices identical.
  // Geometry matters: stops sit opposite the road from each building at the
  // building's x, so each trip end's road node is a stop access node (the only
  // origins/destinations the journey planner can reach by transit). Destinations
  // are high-intensity commercial: their cheapest legal space is the metered curb
  // at 3 currency at rate 1 (4x at the maximum), so the price term is live.
  function parkingModeShiftCore(meterRate: number): SimulationCore {
    const core = new SimulationCore({
      terrain: grid(48, 12),
      startingFunds: 2_000_000,
      seed: 33,
    });
    assert.ok(
      core.buildRoad(
        Array.from({ length: 48 }, (_, x) => ({ x, y: 6 })),
        "collector",
      ).ok,
    );
    for (const x of [3, 6, 9]) core.paintZone([{ x, y: 5 }], "residential");
    for (const x of [41, 44]) core.paintZone([{ x, y: 5 }], "commercial");
    assert.ok(core.placeUtility("power", 13, 7).ok);
    assert.ok(core.placeUtility("water", 20, 7).ok);
    assert.ok(core.placeUtility("landfill", 30, 7).ok);
    const stopIds = [3, 6, 9, 41, 44].map((x) => {
      const stop = core.transit.placeStop("surface_stop", x, 7, core.treasury);
      const stopId = stop.id;
      if (!stop.ok || !stopId)
        throw new Error(
          `transit stop at ${x},7 failed: ${stop.reason ?? "no id"}`,
        );
      return stopId;
    });
    const line = core.transit.createLine("bus", "Crosstown");
    core.transit.setLineStops(line, stopIds);
    core.transit.setHeadway(line, 60);
    core.transit.setFare(line, 0);
    core.transit.setEnabled(line, true);
    seedOccupiedParcelSites(
      core,
      [
        { x: 3, y: 5, zone: "residential" },
        { x: 6, y: 5, zone: "residential" },
        { x: 9, y: 5, zone: "residential" },
        { x: 41, y: 5, zone: "commercial", definitionId: "commercial_office" },
        { x: 44, y: 5, zone: "commercial", definitionId: "commercial_office" },
      ],
      24,
    );
    if (meterRate !== 1) core.setParkingMeterRate(meterRate);
    return core;
  }

  function decisionWeight(
    core: SimulationCore,
    mode: "car" | "transit" | "cycle",
  ): number {
    let weight = 0;
    for (const decision of core.mobility.snapshotState().decisions)
      if (decision.mode === mode) weight += decision.travelerWeight;
    return weight;
  }

  test("3R.6 raising the parking meter rate to its maximum shifts live-core trips from car to transit", () => {
    const baseline = parkingModeShiftCore(1);
    const repriced = parkingModeShiftCore(PARKING_METER_RATE_RANGE.max);
    assert.equal(baseline.transportation3R.parking.meterRateMultiplier, 1);
    assert.equal(
      repriced.transportation3R.parking.meterRateMultiplier,
      PARKING_METER_RATE_RANGE.max,
    );

    baseline.step(700);
    repriced.step(700);

    // Precondition: the commercial destinations really are priced, 3 at rate 1 and
    // 12 (3 x maximum) once repriced, so any choice difference is attributable to price.
    const destinationPrices = (core: SimulationCore) =>
      core.buildings
        .occupied()
        .filter((building) => building.zone === "commercial")
        .map(
          (building) =>
            core.transportation3R.parking.destinationState(building.id)
              .pricePerTrip,
        )
        .sort((a, b) => a - b);
    assert.deepEqual(destinationPrices(baseline), [3, 3]);
    assert.deepEqual(destinationPrices(repriced), [12, 12]);

    // Exact decision weights and completed ridership for this seed (deterministic;
    // re-derive only when a tuning change is intended to move mode choice).
    // Re-derived for Phase 8 household travel demand: as life-cycle drift moves
    // homes away from the legacy household mix, trip weights and traveler
    // segments follow the cohorts, so decision weights shift slightly.
    // Re-derived again for the Phase 8 audit F1/F5 fix (births claim death
    // vacancies; every life-cycle move drawn from start-of-month weights),
    // which changes that drift slightly and therefore these exact weights.
    const baselineCar = decisionWeight(baseline, "car");
    const baselineTransit = decisionWeight(baseline, "transit");
    const repricedCar = decisionWeight(repriced, "car");
    const repricedTransit = decisionWeight(repriced, "transit");
    assert.equal(baselineCar, 36.614617756511734);
    assert.equal(baselineTransit, 14.84894891015493);
    assert.equal(repricedCar, 9.676596729825656);
    assert.equal(repricedTransit, 41.78696993684101);
    assert.equal(baseline.mobilitySnapshot.ridership, 2.8157638828005815);
    assert.equal(repriced.mobilitySnapshot.ridership, 9.86917648720602);
    assert.ok(
      repriced.mobilitySnapshot.carModeShare <
        baseline.mobilitySnapshot.carModeShare,
    );

    // Direction: trips move car -> transit; none appear or vanish.
    assert.ok(
      repricedCar < baselineCar,
      `car weight ${repricedCar} should fall below ${baselineCar}`,
    );
    assert.ok(
      repricedTransit > baselineTransit,
      `transit weight ${repricedTransit} should rise above ${baselineTransit}`,
    );
    assert.ok(
      repriced.mobilitySnapshot.ridership > baseline.mobilitySnapshot.ridership,
    );
    assert.ok(
      Math.abs(
        baselineCar + baselineTransit - (repricedCar + repricedTransit),
      ) < 1e-9,
      "total trip weight is conserved",
    );
  });

  // Maintainer decision: parking prices apply in parking lots and in shopping
  // malls. Every off-street lot/garage charges a positive base price scaled by
  // the meter rate, and retail (shop) destinations meter their curb too, so a
  // free legal space no longer makes those destinations ignore the meter rate.
  // Residential and industrial curb parking stays free (see the third test).
  test("3R.6 off-street lots and garages are priced at every zone and density", () => {
    const zones = ["residential", "commercial", "industrial"] as const;
    const expectedLotPrice = { low: 1, medium: 1, high: 4 } as const;
    for (const zone of zones) {
      for (const intensity of ["low", "medium", "high"] as const) {
        const building = {
          id: "b:x",
          zone,
          intensity,
          residentCapacity: 20,
          jobCapacity: 20,
          curbFrontageCells: 0,
        } as const;
        const atOne = deriveParkingFacilities(building);
        assert.equal(
          atOne.length,
          1,
          `${zone}/${intensity} with no curb frontage has only its off-street facility`,
        );
        const lot = atOne[0]!;
        assert.ok(
          lot.id.startsWith("inv:lot:") || lot.id.startsWith("inv:garage:"),
          `${zone}/${intensity} facility is off-street`,
        );
        assert.equal(
          lot.pricePerTrip,
          expectedLotPrice[intensity],
          `${zone}/${intensity} off-street base price`,
        );
        const atFour = deriveParkingFacilities(
          building,
          PARKING_METER_RATE_RANGE.max,
        );
        assert.equal(
          atFour[0]?.pricePerTrip,
          expectedLotPrice[intensity] * PARKING_METER_RATE_RANGE.max,
          `${zone}/${intensity} off-street price scales with the meter rate`,
        );
      }
    }
  });

  test("3R.6 retail destinations have no free legal parking", () => {
    const shop = (meterRate: number, retail?: boolean) =>
      deriveParkingFacilities(
        {
          id: "b:shop",
          zone: "commercial",
          intensity: "low",
          residentCapacity: 0,
          jobCapacity: 8,
          curbFrontageCells: 2,
          ...(retail === undefined ? {} : { retail }),
        },
        meterRate,
      );
    const curbOf = (facilities: ReturnType<typeof shop>) =>
      facilities.find((facility) => facility.id.startsWith("inv:curb:"));

    // Explicit retail flag (the live core passes it from the shop typology) and
    // the intensity fallback both meter the shop curb at the medium metered rate.
    for (const facilities of [shop(1, true), shop(1)]) {
      const curb = curbOf(facilities);
      assert.ok(curb);
      assert.equal(curb.curbRegulation, "metered");
      assert.equal(curb.pricePerTrip, 1.5);
      assert.ok(
        facilities.length > 0 &&
          facilities.every((facility) => facility.pricePerTrip > 0),
        "no free legal facility at a retail destination",
      );
    }
    // An explicitly non-retail low commercial building keeps free curb parking.
    const nonRetailCurb = curbOf(shop(1, false));
    assert.equal(nonRetailCurb?.curbRegulation, "none");
    assert.equal(nonRetailCurb?.pricePerTrip, 0);

    // The cheapest legal space (the lot at base 1) scales with the meter rate.
    assert.equal(
      Math.min(...shop(1, true).map((facility) => facility.pricePerTrip)),
      1,
    );
    assert.equal(
      Math.min(
        ...shop(PARKING_METER_RATE_RANGE.max, true).map(
          (facility) => facility.pricePerTrip,
        ),
      ),
      PARKING_METER_RATE_RANGE.max,
    );
    const parking = new ParkingAuthoritySystem();
    parking.syncManaged(
      MANAGED_PARKING_PREFIX,
      shop(PARKING_METER_RATE_RANGE.max, true),
    );
    assert.equal(
      parking.destinationState("b:shop").pricePerTrip,
      PARKING_METER_RATE_RANGE.max,
    );
  });

  test("3R.6 residential and industrial curb parking stays as it was", () => {
    const curbAt = (
      building: Parameters<typeof deriveParkingFacilities>[0],
      meterRate = 1,
    ) => {
      const curb = deriveParkingFacilities(building, meterRate).find(
        (facility) => facility.id.startsWith("inv:curb:"),
      );
      assert.ok(
        curb,
        `${building.zone}/${building.intensity} has curb facilities`,
      );
      return curb;
    };
    const home = (intensity: "low" | "medium" | "high") => ({
      id: "b:home",
      zone: "residential" as const,
      intensity,
      residentCapacity: 20,
      jobCapacity: 0,
      curbFrontageCells: 2,
    });
    assert.equal(curbAt(home("low")).curbRegulation, "none");
    assert.equal(curbAt(home("low")).pricePerTrip, 0);
    assert.equal(curbAt(home("medium")).pricePerTrip, 0);
    assert.equal(curbAt(home("high")).curbRegulation, "permit");
    assert.equal(curbAt(home("high")).pricePerTrip, 0.5);
    assert.equal(
      curbAt(home("high"), PARKING_METER_RATE_RANGE.max).pricePerTrip,
      2,
    );
    // A residential destination still has a free legal curb space, so its
    // cheapest legal price stays zero even though its lot is now priced.
    const homeFacilities = deriveParkingFacilities(home("low"));
    assert.equal(
      Math.min(...homeFacilities.map((facility) => facility.pricePerTrip)),
      0,
    );

    for (const intensity of ["low", "medium", "high"] as const) {
      const works = {
        id: "b:works",
        zone: "industrial" as const,
        intensity,
        residentCapacity: 0,
        jobCapacity: 20,
        curbFrontageCells: 2,
      };
      assert.equal(curbAt(works).curbRegulation, "time-limited");
      assert.equal(curbAt(works).pricePerTrip, 0);
      assert.equal(curbAt(works, PARKING_METER_RATE_RANGE.max).pricePerTrip, 0);
    }
  });

  test("3R.6 a per-segment curb override reprices only its own frontage spaces", () => {
    const home = {
      id: "b:home",
      zone: "residential" as const,
      intensity: "low" as const,
      residentCapacity: 20,
      jobCapacity: 0,
      curbFrontageCells: 2,
    };
    // One frontage cell metered by the player, the other left at the derived
    // default (free for low residential): two curb groups, same total spaces.
    const mixed = deriveParkingFacilities({
      ...home,
      curbFrontageRegulations: ["metered", undefined],
    });
    const curbGroups = mixed
      .filter((facility) => facility.id.startsWith("inv:curb:"))
      .sort((a, b) => a.id.localeCompare(b.id));
    assert.equal(
      curbGroups.length,
      2,
      "mixed frontage regulation splits the curb inventory",
    );
    assert.deepEqual(
      curbGroups.map((facility) => [
        facility.id,
        facility.capacity,
        facility.curbRegulation,
        facility.pricePerTrip,
      ]),
      [
        ["inv:curb:b:home#metered", 2, "metered", 1.5],
        ["inv:curb:b:home#none", 2, "none", 0],
      ],
    );
    // A uniform override keeps the single aggregate facility (and its id), so
    // snapshots without mixed frontage stay byte-identical to the old shape.
    const uniform = deriveParkingFacilities({
      ...home,
      curbFrontageRegulations: ["metered", "metered"],
    });
    const uniformCurb = uniform.filter((facility) =>
      facility.id.startsWith("inv:curb:"),
    );
    assert.equal(uniformCurb.length, 1);
    assert.equal(uniformCurb[0]?.id, "inv:curb:b:home");
    assert.equal(uniformCurb[0]?.capacity, 4);
    assert.equal(uniformCurb[0]?.curbRegulation, "metered");
    assert.equal(uniformCurb[0]?.pricePerTrip, 1.5);
    // No-parking on every frontage cell removes the curb from legal parking;
    // the priced lot is then the destination's only legal price.
    const banned = deriveParkingFacilities({
      ...home,
      curbFrontageRegulations: ["no-parking", "no-parking"],
    });
    const parking = new ParkingAuthoritySystem();
    parking.syncManaged(MANAGED_PARKING_PREFIX, banned);
    const state = parking.destinationState("b:home");
    assert.equal(
      state.curbRegulations.includes("no-parking"),
      false,
      "no-parking curb is not legal parking",
    );
    assert.equal(
      state.pricePerTrip,
      1,
      "destination falls back to the priced lot",
    );
    assert.equal(parking.reserve("b:home", "trip:curb"), "inv:lot:b:home");
    // Permit pricing follows the meter rate like the derived permit curb.
    const permitted = deriveParkingFacilities(
      { ...home, curbFrontageRegulations: ["permit", "permit"] },
      PARKING_METER_RATE_RANGE.max,
    );
    assert.equal(
      permitted.find((facility) => facility.id.startsWith("inv:curb:"))
        ?.pricePerTrip,
      0.5 * PARKING_METER_RATE_RANGE.max,
    );
  });

  test("3R.6 ParkingAuthoritySystem owns curb overrides: snapshot, atomic restore, purge", () => {
    const parking = new ParkingAuthoritySystem();
    assert.equal(
      parking.snapshot().curbRegulationOverrides,
      undefined,
      "no overrides stay out of the snapshot",
    );
    parking.setCurbRegulationOverride("9,6", "metered");
    parking.setCurbRegulationOverride("3,6", "no-parking");
    assert.equal(parking.curbRegulationOverride("3,6"), "no-parking");
    assert.equal(parking.curbRegulationOverride("4,6"), undefined);
    assert.deepEqual(parking.snapshot().curbRegulationOverrides, [
      { segmentId: "3,6", regulation: "no-parking" },
      { segmentId: "9,6", regulation: "metered" },
    ]);

    const restored = new ParkingAuthoritySystem();
    restored.restore(structuredClone(parking.snapshot()));
    assert.deepEqual(
      restored.snapshot(),
      parking.snapshot(),
      "overrides round-trip through snapshot/restore",
    );

    // Clearing with null removes the override entirely.
    parking.setCurbRegulationOverride("9,6", null);
    assert.deepEqual(parking.snapshot().curbRegulationOverrides, [
      { segmentId: "3,6", regulation: "no-parking" },
    ]);

    // An unknown regulation is rejected and changes nothing.
    const before = parking.snapshot();
    assert.throws(
      () => parking.setCurbRegulationOverride("3,6", "free-form" as never),
      /unknown curb regulation/,
    );
    assert.throws(
      () => parking.setCurbRegulationOverride("", "metered"),
      /segmentId/,
    );
    assert.deepEqual(
      parking.snapshot(),
      before,
      "rejected overrides change nothing",
    );

    // Corrupt snapshots fail whole: the previous state survives untouched.
    const corrupt: ReadonlyArray<readonly [string, unknown]> = [
      ["not an array", { segmentId: "3,6", regulation: "metered" }],
      ["null field", null],
      ["unknown regulation", [{ segmentId: "3,6", regulation: "sometimes" }]],
      [
        "duplicate segment",
        [
          { segmentId: "3,6", regulation: "metered" },
          { segmentId: "3,6", regulation: "permit" },
        ],
      ],
      ["empty segmentId", [{ segmentId: "", regulation: "metered" }]],
      ["entry not an object", ["3,6"]],
    ];
    const restoredBefore = restored.snapshot();
    for (const [label, overrides] of corrupt) {
      const payload = structuredClone(parking.snapshot()) as unknown as Record<
        string,
        unknown
      >;
      payload["curbRegulationOverrides"] = overrides;
      assert.throws(() => restored.restore(payload as never), Error, label);
      assert.deepEqual(
        restored.snapshot(),
        restoredBefore,
        `${label}: failed restore keeps prior overrides`,
      );
    }

    // Purging against the surviving segments drops vanished streets only.
    parking.setCurbRegulationOverride("9,6", "permit");
    assert.equal(parking.purgeCurbRegulationOverrides(new Set(["9,6"])), 1);
    assert.deepEqual(parking.snapshot().curbRegulationOverrides, [
      { segmentId: "9,6", regulation: "permit" },
    ]);
    assert.equal(
      parking.purgeCurbRegulationOverrides(new Set(["9,6"])),
      0,
      "a second purge drops nothing",
    );
  });

  // Organic-city meter effect: no hand-placed buildings. Homes and a far-away
  // plant develop first; their long commute drops city accessibility enough
  // that later arterial parcels can only pencil out as low workshops. Those
  // parcels front only the arterial, so they have no curb spaces at all: their
  // lot is the only parking a workshop trip end can use. Before the priced-lot
  // decision that lot was free, so both meter rates produced identical choices.
  function organicParkingCity(meterRate: number): SimulationCore {
    const core = new SimulationCore({
      terrain: grid(56, 24),
      startingFunds: 3_000_000,
      seed: 77,
    });
    assert.ok(
      core.buildRoad(
        Array.from({ length: 56 }, (_, x) => ({ x, y: 12 })),
        "collector",
      ).ok,
    );
    core.buildRoad(
      Array.from({ length: 24 }, (_, y) => ({ x: 28, y })),
      "arterial",
    );
    for (let x = 4; x <= 11; x++) core.paintZone([{ x, y: 11 }], "residential");
    for (let x = 42; x <= 49; x++) core.paintZone([{ x, y: 11 }], "industrial");
    for (const x of [6, 12]) assert.ok(core.placeUtility("power", x, 13).ok);
    assert.ok(core.placeUtility("water", 18, 13).ok);
    for (const x of [44, 50])
      assert.ok(core.placeUtility("landfill", x, 13).ok);
    // Keep this small organic city workforce-large enough for the workshop
    // scenario now that civic employees draw from the resident labor pool.
    assert.ok(core.placeServiceFacility("fire_station", 4, 13).ok);
    core.step(1200);
    const homes = core.buildings
      .occupied()
      .filter((building) => building.zone === "residential");
    assert.ok(homes.length > 0, "phase-1 homes developed organically");

    // An industrial tax holiday and fast permitting let low workshops pencil
    // out on the arterial parcels; two cells per parcel meet the industrial
    // district's minimum parcel area.
    core.taxes.setRate("industrial", 0);
    core.setDevelopmentPolicy({ permittingCostReduction: 0.5 });
    if (meterRate !== 1) core.setParkingMeterRate(meterRate);
    const parcelYs = [4, 7, 14, 17, 20];
    for (const y of parcelYs) {
      core.paintZone([{ x: 27, y }], "industrial");
      core.paintZone([{ x: 27, y: y + 1 }], "industrial");
    }
    const stopIds: string[] = [];
    for (const home of homes) {
      const stop = core.transit.placeStop(
        "surface_stop",
        home.x,
        13,
        core.treasury,
      );
      assert.ok(
        stop.ok && stop.id,
        `home stop at ${home.x},13: ${stop.reason ?? "no id"}`,
      );
      stopIds.push(stop.id);
    }
    for (const y of parcelYs) {
      const stop = core.transit.placeStop("surface_stop", 29, y, core.treasury);
      assert.ok(
        stop.ok && stop.id,
        `arterial stop at 29,${y}: ${stop.reason ?? "no id"}`,
      );
      stopIds.push(stop.id);
    }
    const line = core.transit.createLine("bus", "Arterial");
    assert.ok(core.transit.setLineStops(line, stopIds).ok);
    // Frequent service keeps transit close enough to car that the lot price
    // (1 -> 4 currency) tips the marginal income segments.
    core.transit.setHeadway(line, 20);
    core.transit.setFare(line, 0);
    core.transit.setEnabled(line, true);
    core.step(1500);
    return core;
  }

  test("3R.6 meter rate shifts trips in an organic city with lot-only workshops", () => {
    const baseline = organicParkingCity(1);
    const repriced = organicParkingCity(PARKING_METER_RATE_RANGE.max);

    const workshopsOf = (core: SimulationCore) =>
      core.buildings
        .occupied()
        .filter((building) => building.definitionId === "industrial_workshop");
    const plantOf = (core: SimulationCore) =>
      core.buildings
        .occupied()
        .find((building) => building.definitionId === "industrial_plant");
    assert.equal(
      workshopsOf(baseline).length,
      5,
      "five arterial workshops developed organically",
    );
    assert.equal(
      workshopsOf(repriced).length,
      5,
      "five arterial workshops developed organically at the maximum rate",
    );
    const plant = plantOf(baseline);
    assert.ok(plant);
    assert.ok(plantOf(repriced));

    // Workshop trip ends have only their lot: priced 1 at rate 1, 4 at the
    // maximum. The plant keeps its free time-limited curb at both rates.
    const workshopPrices = (core: SimulationCore) =>
      workshopsOf(core)
        .map(
          (building) =>
            core.transportation3R.parking.destinationState(building.id)
              .pricePerTrip,
        )
        .sort((a, b) => a - b);
    assert.deepEqual(workshopPrices(baseline), [1, 1, 1, 1, 1]);
    assert.deepEqual(workshopPrices(repriced), [4, 4, 4, 4, 4]);
    assert.equal(
      baseline.transportation3R.parking.destinationState(plant.id).pricePerTrip,
      0,
    );
    assert.equal(
      repriced.transportation3R.parking.destinationState(plant.id).pricePerTrip,
      0,
    );

    const baselineCar = decisionWeight(baseline, "car");
    const baselineTransit = decisionWeight(baseline, "transit");
    const repricedCar = decisionWeight(repriced, "car");
    const repricedTransit = decisionWeight(repriced, "transit");
    assert.ok(
      baselineCar > 0 && baselineTransit > 0,
      "both modes carry organic-city trips at rate 1",
    );

    // Exact decision weights and completed ridership for this seed (deterministic;
    // re-derive only when a tuning change is intended to move mode choice).
    // Re-derived for Phase 8 household travel demand: as life-cycle drift moves
    // homes away from the legacy household mix, trip weights and traveler
    // segments follow the cohorts, so decision weights shift slightly.
    // Re-derived after civic employees began reserving resident workforce:
    // this fixture retains one civic institution so the private workshops can
    // still develop organically from the small initial population.
    assert.equal(baselineCar, 158.06369067682098);
    assert.equal(baselineTransit, 39.86277221389577);
    assert.equal(repricedCar, 142.89211011318872);
    assert.equal(repricedTransit, 52.03435277752802);
    assert.equal(decisionWeight(baseline, "cycle"), 15.073537109283283);
    assert.equal(decisionWeight(repriced, "cycle"), 15.073537109283283);
    assert.equal(baseline.mobilitySnapshot.ridership, 30.476436016329306);
    assert.equal(repriced.mobilitySnapshot.ridership, 34.50773055833886);
    assert.equal(baseline.mobilitySnapshot.carModeShare, 0.7420830548207558);
    assert.equal(repriced.mobilitySnapshot.carModeShare, 0.6804386195866129);
    assert.ok(
      repricedCar < baselineCar,
      `car weight ${repricedCar} should fall below ${baselineCar} at the maximum meter rate`,
    );
    assert.ok(
      repricedTransit > baselineTransit,
      `transit weight ${repricedTransit} should rise above ${baselineTransit} at the maximum meter rate`,
    );
    assert.ok(
      repriced.mobilitySnapshot.ridership > baseline.mobilitySnapshot.ridership,
    );
    assert.ok(
      repriced.mobilitySnapshot.carModeShare <
        baseline.mobilitySnapshot.carModeShare,
    );
  });

  test("3R.6 a pre-change save loads and picks up priced lots at the next inventory sync", () => {
    const core = new SimulationCore({
      terrain: grid(48, 12),
      startingFunds: 2_000_000,
      seed: 33,
    });
    assert.ok(
      core.buildRoad(
        Array.from({ length: 48 }, (_, x) => ({ x, y: 6 })),
        "collector",
      ).ok,
    );
    for (const x of [41, 44]) core.paintZone([{ x, y: 5 }], "commercial");
    assert.ok(core.placeUtility("power", 13, 7).ok);
    assert.ok(core.placeUtility("water", 20, 7).ok);
    assert.ok(core.placeUtility("landfill", 30, 7).ok);
    seedOccupiedParcelSites(
      core,
      [
        { x: 41, y: 5, zone: "commercial", definitionId: "commercial_shop" },
        { x: 44, y: 5, zone: "commercial", definitionId: "commercial_shop" },
      ],
      24,
    );
    core.step(100);
    const shops = core.buildings
      .occupied()
      .filter((building) => building.definitionId === "commercial_shop");
    assert.equal(shops.length, 2);
    const shop = shops[0]!;
    assert.equal(
      core.transportation3R.parking.destinationState(shop.id).pricePerTrip,
      1,
    );

    // Rewrite the facilities to their pre-change values (free lot, unregulated
    // free curb) as an older save would carry them. Values only: the save
    // version and field meanings are unchanged by this decision.
    const save = serializeCore(core);
    const tampered = structuredClone(save) as unknown as {
      transportation3R: {
        parking: {
          facilities: {
            id: string;
            pricePerTrip: number;
            curbRegulation: string;
          }[];
        };
      };
    };
    for (const facility of tampered.transportation3R.parking.facilities) {
      facility.pricePerTrip = 0;
      if (facility.id.startsWith("inv:curb:")) facility.curbRegulation = "none";
    }
    const restored = hydrateCore(tampered);
    assert.equal(serializeCore(restored).saveVersion, save.saveVersion);
    assert.equal(
      restored.transportation3R.parking.destinationState(shop.id).pricePerTrip,
      0,
      "the old free prices load verbatim",
    );

    const toNextSync = 20 - (restored.clock.tick % 20) || 20;
    restored.step(toNextSync + 20);
    const synced = restored.transportation3R.parking.snapshot().facilities;
    const curb = synced.find(
      (facility) => facility.id === `inv:curb:${shop.id}`,
    );
    const lot = synced.find((facility) => facility.id === `inv:lot:${shop.id}`);
    assert.ok(curb && lot);
    assert.equal(curb.curbRegulation, "metered");
    assert.equal(curb.pricePerTrip, 1.5);
    assert.equal(lot.pricePerTrip, 1);
    assert.equal(
      restored.transportation3R.parking.destinationState(shop.id).pricePerTrip,
      1,
    );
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

  test("3R.7 wet weather raises crash counts under identical arterial load", () => {
    const dryWindows: number[] = [];
    const wetWindows: number[] = [];
    for (
      let window = 0;
      window < 1000 && (dryWindows.length < 40 || wetWindows.length < 40);
      window += 1
    ) {
      const wetness = transportationWeatherWetness(9, window * 240);
      if (wetness === 0 && dryWindows.length < 40) dryWindows.push(window);
      else if (wetness > 0.5 && wetWindows.length < 40) wetWindows.push(window);
    }
    assert.equal(dryWindows.length, 40);
    assert.equal(wetWindows.length, 40);
    assert.ok(
      dryWindows.every(
        (window) => transportationWeatherWetness(9, window * 240) === 0,
      ),
    );
    assert.ok(
      wetWindows.every(
        (window) => transportationWeatherWetness(9, window * 240) > 0.5,
      ),
    );

    const dry = crashCountInWeatherWindows(dryWindows, 8);
    const wet = crashCountInWeatherWindows(wetWindows, 8);
    assert.ok(dry > 0, `dry ${dry}`);
    assert.ok(wet > dry, `wet ${wet} > dry ${dry}`);
  });

  test("TRN-01 carries deterministic traffic wear, amplified by the existing wetness model", () => {
    const tick = 50;
    const seeds = Array.from({ length: 100 }, (_, seed) => seed);
    const drySeed = seeds.find(
      (seed) => transportationWeatherWetness(seed, tick) === 0,
    )!;
    const wetSeed = seeds.find(
      (seed) => transportationWeatherWetness(seed, tick) > 0.5,
    )!;
    const dry = crossroads("arterial");
    const wet = crossroads("arterial");
    const first = dry.runtime.networkSnapshot().segments[0]!;
    const metrics = loadedMetrics(dry.graph, 8);
    assert.equal(dry.runtime.pavementCondition(first.id), 1);
    dry.runtime.advancePavement({
      seed: drySeed,
      tick: tick - 1,
      edgeMetrics: metrics,
    });
    assert.deepEqual(dry.runtime.pavementSnapshot(), []);
    dry.runtime.advancePavement({ seed: drySeed, tick, edgeMetrics: metrics });
    wet.runtime.advancePavement({
      seed: wetSeed,
      tick,
      edgeMetrics: [...metrics].reverse(),
    });
    assert.ok(dry.runtime.pavementCondition(first.id) < 1);
    assert.ok(
      wet.runtime.pavementCondition(first.id) <
        dry.runtime.pavementCondition(first.id),
    );
    const identical = crossroads("arterial");
    identical.runtime.advancePavement({
      seed: wetSeed,
      tick,
      edgeMetrics: metrics,
    });
    assert.deepEqual(
      identical.runtime.pavementSnapshot(),
      wet.runtime.pavementSnapshot(),
    );
    assert.equal(
      wet.runtime.networkSnapshot().topologyRevision,
      dry.runtime.networkSnapshot().topologyRevision,
    );
  });

  test("TRN-01 validates wear rows atomically and clears only demolished segments", () => {
    const { runtime, graph, roads } = crossroads("local");
    const first = runtime.networkSnapshot().segments[0]!;
    const other = runtime.networkSnapshot().segments.at(-1)!;
    const rows = [
      { segmentId: first.id, wearBasisPoints: 450 },
      { segmentId: other.id, wearBasisPoints: 120 },
    ];
    runtime.restorePavement(rows);
    const saved = runtime.pavementSnapshot();
    assert.throws(
      () => runtime.restorePavement([...rows, rows[0]]),
      /duplicate.*pavement/i,
    );
    assert.throws(
      () =>
        runtime.restorePavement([
          { segmentId: "missing", wearBasisPoints: 20 },
        ]),
      /unknown.*segment/i,
    );
    assert.throws(
      () =>
        runtime.restorePavement([
          { segmentId: first.id, wearBasisPoints: 10001 },
        ]),
      /wear/i,
    );
    assert.deepEqual(runtime.pavementSnapshot(), saved);
    const endpoint = runtime
      .networkSnapshot()
      .junctions.find((junction) => junction.id === first.startJunctionId)!;
    assert.ok(roads.remove(endpoint.x, endpoint.y));
    runtime.refreshNetwork(roads, graph);
    assert.ok(
      runtime.pavementSnapshot().every((row) => row.segmentId !== first.id),
    );
    assert.equal(runtime.pavementCondition(other.id), 0.988);
  });

  test("TRN-01 worn pavement raises the existing seeded crash probability without altering topology", () => {
    const dry = crossroads("arterial");
    const worn = crossroads("arterial");
    const edge = dry.graph.edges.find((item) => item.id.endsWith(">n:5,5"))!;
    const metrics = loadedMetrics(dry.graph, 40).filter(
      (metric) => metric.edgeId === edge.id,
    );
    worn.runtime.restorePavement(
      worn.runtime.networkSnapshot().segments.map((segment) => ({
        segmentId: segment.id,
        wearBasisPoints: 6000,
      })),
    );
    const dryStart = dry.runtime.incidents.snapshot();
    const wornStart = worn.runtime.incidents.snapshot();
    let freshHits = 0;
    let wornHits = 0;
    for (let seed = 1; seed <= 1024; seed++) {
      dry.runtime.incidents.restore(dryStart);
      worn.runtime.incidents.restore(wornStart);
      freshHits += dry.runtime.generateCrashes({
        seed,
        tick: 50,
        edgeMetrics: metrics,
      }).length;
      wornHits += worn.runtime.generateCrashes({
        seed,
        tick: 50,
        edgeMetrics: metrics,
      }).length;
    }
    assert.ok(
      freshHits > 0 && wornHits > freshHits,
      `fresh ${freshHits}, worn ${wornHits}`,
    );
    const snapshot = worn.runtime.pavementSnapshot();
    worn.runtime.advancePavement({ seed: 1, tick: 50, edgeMetrics: metrics });
    assert.equal(
      worn.runtime.pavementSnapshot(),
      snapshot,
      "saturated wear is an unchanged cached checkpoint",
    );
    assert.deepEqual(worn.graph.edges, dry.graph.edges);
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
      runtime.incidents.active().filter((incident) => incident.kind === "crash")
        .length <= 6,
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

  test("3R.7 bulldozing a road under a generated crash ends the incident at the current tick but keeps its history", () => {
    const { runtime, graph, roads } = crossroads("arterial");
    const metrics = loadedMetrics(graph, 40);
    let tick = 0;
    while (runtime.incidents.active().length === 0 && tick < 2000) {
      runtime.generateCrashes({ seed: 4, tick, edgeMetrics: metrics });
      tick += 1;
    }
    const [crash] = runtime.incidents.active();
    assert.ok(crash);
    assert.equal(crash.kind, "crash");
    // Advance past the start tick so the crash is active at a later current tick.
    const currentTick = crash.startTick + 1;
    runtime.generateCrashes({ seed: 4, tick: currentTick, edgeMetrics: [] });
    assert.ok(
      runtime.incidents.active().some((incident) => incident.id === crash.id),
    );

    const segment = runtime
      .networkSnapshot()
      .segments.find((item) => item.id === crash.segmentId);
    assert.ok(segment);
    const [cell] = segment.sourceLegacyCells ?? [];
    assert.ok(cell);
    const [xText, yText] = cell.split(",");
    assert.ok(roads.remove(Number(xText), Number(yText)));

    assert.ok(runtime.refreshNetwork(roads, graph));
    const ended = runtime.incidents
      .snapshot()
      .incidents.find((incident) => incident.id === crash.id);
    assert.ok(ended, "ended crash stays in incident history for statistics");
    assert.equal(ended.endTick, currentTick);
    assert.equal(
      runtime.incidents.active().some((incident) => incident.id === crash.id),
      false,
    );
    assert.equal(
      runtime.incidents
        .serviceRequests()
        .some((request) => request.incidentId === crash.id),
      false,
    );
  });

  test("3R.7 bulldozing a road under a scheduled future crash removes it instead of leaving a dangling incident", () => {
    const { runtime, graph, roads } = crossroads("arterial");
    const segment = runtime.networkSnapshot().segments[0];
    assert.ok(segment);

    runtime.incidents.advance(10);
    runtime.incidents.upsert({
      id: "incident:future-bulldozed",
      kind: "crash",
      segmentId: segment.id,
      laneIds: [],
      startTick: 100,
      endTick: 200,
      capacityMultiplier: 0.5,
      traversalPenaltyTicks: 5,
      requiredResponse: "police",
    });
    assert.equal(
      runtime.incidents
        .active()
        .some((incident) => incident.id === "incident:future-bulldozed"),
      false,
      "future incident is scheduled, not yet active",
    );

    const [cell] = segment.sourceLegacyCells ?? [];
    assert.ok(cell);
    const [xText, yText] = cell.split(",");
    assert.ok(roads.remove(Number(xText), Number(yText)));

    assert.ok(runtime.refreshNetwork(roads, graph));
    assert.equal(
      runtime.incidents
        .snapshot()
        .incidents.some(
          (incident) => incident.id === "incident:future-bulldozed",
        ),
      false,
      "a future incident on a demolished road never happened, so it is removed rather than kept as history",
    );

    // Advancing past its start tick must not resurrect it as a dangling
    // active incident that fails the 3R invariant.
    runtime.incidents.advance(150);
    assert.equal(
      runtime.incidents
        .active()
        .some((incident) => incident.id === "incident:future-bulldozed"),
      false,
    );
    assert.doesNotThrow(() =>
      validateTransportation3R({
        tick: 150,
        network: runtime.networkSnapshot(),
        intersections: runtime.intersections.snapshot(),
        dynamicRouting: runtime.dynamicRouting.snapshot(),
        parking: runtime.parking.snapshot(),
        incidents: runtime.incidents.snapshot(),
      }),
    );
  });

  test("3R.7 crash responders travel to the crash segment anchor, not the nearest building", () => {
    const { runtime, graph, roads } = crossroads("local");
    const segment = runtime
      .networkSnapshot()
      .segments.find(
        (candidate) =>
          (candidate.startJunctionId === "j:legacy:1,5" &&
            candidate.endJunctionId === "j:legacy:2,5") ||
          (candidate.startJunctionId === "j:legacy:2,5" &&
            candidate.endJunctionId === "j:legacy:1,5"),
      );
    assert.ok(segment, "fixture segment between (1,5) and (2,5)");
    const anchor = runtime.segmentAnchorCell(segment.id);
    assert.deepEqual(anchor, { x: 2, y: 5 });
    runtime.incidents.upsert({
      id: `crash:10:${segment.id}:minor`,
      kind: "crash",
      segmentId: segment.id,
      laneIds: [],
      startTick: 10,
      endTick: 70,
      capacityMultiplier: 0.6,
      traversalPenaltyTicks: 4,
      requiredResponse: "police",
    });
    const target: Building = {
      id: "crash-home",
      lotId: "lot:crash-home",
      x: 4,
      y: 4,
      zone: "residential",
      definitionId: "residential_fixture",
      status: "occupied",
      constructionStartedTick: 0,
      completionTick: 0,
    };
    const facilities = new ServiceFacilitySystem(grid(11, 11), roads);
    facilities.restore(
      [
        {
          id: "service:west",
          type: "police_station",
          department: "police",
          x: 0,
          y: 4,
        },
        {
          id: "service:east",
          type: "police_station",
          department: "police",
          x: 6,
          y: 4,
        },
      ],
      {},
      3,
    );
    const vehicles = new ServiceVehicleSystem();
    vehicles.syncFleet(facilities);
    const dispatch = new ServiceDispatchSystem();
    const incidents = new IncidentSystem(5);
    // The creator records the crash roadway target explicitly on the incident
    // and its job; dispatch must read that field, not re-derive the crash.
    const roadwayTarget = {
      crashId: `crash:10:${segment.id}:minor`,
      segmentId: segment.id,
      anchorNodeId: "n:2,5",
      laneIds: [],
    } as const;
    const incidentId = incidents.createIncident(
      "police",
      target,
      0.3,
      10,
      dispatch,
      roadwayTarget,
    );
    const jobId = incidents.getIncident(incidentId)!.serviceJobId;
    assert.deepEqual(
      incidents.getIncident(incidentId)!.roadwayTarget,
      roadwayTarget,
    );
    assert.deepEqual(dispatch.getJob(jobId)!.roadwayTarget, roadwayTarget);
    assert.equal(
      dispatch
        .listJobs()
        .filter((job) => job.roadwayTarget?.crashId === roadwayTarget.crashId)
        .length,
      1,
      "exactly one job targets the crash roadway",
    );

    const pathfinding = new PathfindingSystem();
    dispatch.assignWaiting(
      [target],
      facilities,
      vehicles,
      graph,
      pathfinding,
      (edge) => edge.freeFlowTicks,
      10,
    );
    const job = dispatch.getJob(jobId)!;
    assert.equal(job.status, "responding");
    assert.deepEqual(job.roadwayTarget, roadwayTarget);

    // An incident without a roadway target keeps building dispatch by rule:
    // its responder travels to the anchored building's road access (4,5).
    const buildingIncidentId = incidents.createIncident(
      "police",
      target,
      0.3,
      10,
      dispatch,
    );
    dispatch.assignWaiting(
      [target],
      facilities,
      vehicles,
      graph,
      pathfinding,
      (edge) => edge.freeFlowTicks,
      10,
    );
    const buildingJob = dispatch.getJob(
      incidents.getIncident(buildingIncidentId)!.serviceJobId,
    )!;
    assert.equal(buildingJob.roadwayTarget, undefined);
    assert.equal(buildingJob.status, "responding");
    const buildingVehicle = vehicles
      .listVehicles()
      .find((candidate) => candidate.id === buildingJob.assignedVehicleId)!;
    assert.equal(buildingVehicle.destinationNodeId, "n:4,5");
    // The west station is closer to the crash anchor (2 edges) but farther from
    // the building access (4 edges); selection by roadway distance picks west.
    assert.equal(job.assignedFacilityId, "service:west");
    const vehicle = vehicles
      .listVehicles()
      .find((candidate) => candidate.id === job.assignedVehicleId)!;
    assert.equal(vehicle.destinationNodeId, "n:2,5");

    const intersections = new IntersectionSystem();
    for (
      let tick = 11;
      tick < 200 && dispatch.getJob(jobId)?.status !== "servicing";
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
    }
    const arrived = dispatch.getJob(jobId)!;
    assert.equal(arrived.status, "servicing");
    assert.ok(
      arrived.arrivalTick !== undefined &&
        arrived.responseStartTick !== undefined,
    );
    const route = pathfinding.findRoute(graph, "n:0,5", "n:2,5")!;
    const expectedTicks = route.edgeIds.reduce(
      (sum, edgeId) =>
        sum + Math.ceil(graph.getEdge(edgeId)!.freeFlowTicks - 1e-9),
      0,
    );
    assert.equal(
      arrived.arrivalTick - arrived.responseStartTick,
      expectedTicks,
    );
  });

  test("3R.7 crash-response consistency invariant rejects missing and mismatched roadway targets", () => {
    const roadwayTarget = {
      crashId: "crash:10:s:legacy:1,5>2,5:minor",
      segmentId: "s:legacy:1,5>2,5",
      anchorNodeId: "n:2,5",
      laneIds: ["lane:a"],
    } as const;
    const job = {
      id: "service-job:1",
      type: "police_response" as const,
      department: "police" as const,
      targetBuildingId: "crash-home",
      createdTick: 10,
      severity: 0.3,
      status: "responding" as const,
      assignedFacilityId: "service:west",
      assignedVehicleId: "service-vehicle:service:west:1",
      responseStartTick: 10,
      accumulatedDelayTicks: 0,
      roadwayTarget,
    };
    const serviceIncident = {
      id: "incident:1",
      kind: "police",
      targetBuildingId: "crash-home",
      createdTick: 10,
      severity: 0.3,
      intensity: 0.3,
      damage: 0,
      status: "active" as const,
      serviceJobId: job.id,
      spreadTriggered: false,
      roadwayTarget,
    };
    const crash = {
      id: roadwayTarget.crashId,
      kind: "crash",
      segmentId: roadwayTarget.segmentId,
      laneIds: ["lane:a"],
      startTick: 10,
      endTick: 70,
      capacityMultiplier: 0.6,
      traversalPenaltyTicks: 4,
      requiredResponse: "police",
    };
    const servingVehicle = {
      id: "service-vehicle:service:west:1",
      state: "outbound",
      currentJobId: job.id,
    };
    const valid = {
      tick: 20,
      jobs: [job],
      serviceIncidents: [serviceIncident],
      transportationIncidents: [crash],
      vehicles: [servingVehicle],
    };
    assert.doesNotThrow(() => validateCrashResponses(valid));
    assert.throws(
      () => validateCrashResponses({ ...valid, transportationIncidents: [] }),
      /crash response job .* references missing/,
    );
    assert.throws(
      () =>
        validateCrashResponses({
          ...valid,
          transportationIncidents: [
            { ...crash, segmentId: "s:legacy:2,5>3,5" },
          ],
        }),
      /roadway.*mismatch|does not match/,
    );
    assert.throws(
      () =>
        validateCrashResponses({
          ...valid,
          jobs: [job, { ...job, id: "service-job:2" }],
        }),
      /duplicate|exactly one/,
    );
    assert.throws(
      () => validateCrashResponses({ ...valid, serviceIncidents: [] }),
      /exactly one/,
    );
    // A terminal job still referenced by a vehicle that is outbound or
    // servicing is a forgery symptom, not a finished call: the vehicle
    // would keep travelling to (and arriving at) a target its job no
    // longer owns. Only a returning vehicle (recalled home after a
    // cancellation, still carrying the dead job id) may hold a terminal
    // job, exactly as recallToHome leaves currentJobId in place.
    assert.throws(
      () =>
        validateCrashResponses({
          ...valid,
          jobs: [{ ...job, status: "failed" as const }],
          transportationIncidents: [],
        }),
      /terminal job .* outbound vehicle/,
      "failed job with an outbound vehicle is rejected as terminal-and-serving",
    );
    assert.throws(
      () =>
        validateCrashResponses({
          ...valid,
          jobs: [{ ...job, status: "completed" as const }],
          vehicles: [{ ...servingVehicle, state: "servicing" }],
        }),
      /completed job .* servicing vehicle/,
      "completed job with a servicing vehicle is rejected as completed-and-held",
    );
    assert.doesNotThrow(
      () =>
        validateCrashResponses({
          ...valid,
          jobs: [{ ...job, status: "failed" as const }],
          serviceIncidents: [
            { ...serviceIncident, status: "resolved" as const },
          ],
          transportationIncidents: [],
          vehicles: [{ ...servingVehicle, state: "returning" }],
        }),
      "a recalled returning vehicle may still hold its cancelled job",
    );
    // A completed job is never held in a genuine state: finishLeg resets
    // the vehicle (currentJobId null) before dispatch marks the job
    // completed, so any vehicle still referencing a completed job — in
    // any state, returning included — is a forgery. The returning-hold
    // exemption above applies to failed (cancelled) jobs only.
    assert.throws(
      () =>
        validateCrashResponses({
          ...valid,
          jobs: [{ ...job, status: "completed" as const }],
          vehicles: [{ ...servingVehicle, state: "returning" }],
        }),
      /completed job .* returning vehicle/,
      "completed job held by a returning vehicle is rejected",
    );
    assert.throws(
      () =>
        validateCrashResponses({
          ...valid,
          jobs: [{ ...job, status: "completed" as const }],
          vehicles: [{ ...servingVehicle, state: "idle" }],
        }),
      /completed job .* idle vehicle/,
      "completed job held by any vehicle is rejected",
    );
    // A pair a vehicle is actively serving gets full target validation
    // even when the job has already flipped to returning: with the vehicle
    // outbound the returning/missing-crash exemption does not apply.
    assert.throws(
      () =>
        validateCrashResponses({
          ...valid,
          jobs: [{ ...job, status: "returning" as const }],
          transportationIncidents: [],
        }),
      /exactly one returning vehicle/,
      "a returning job held by an outbound vehicle is not held by a returning vehicle",
    );
    assert.throws(
      () =>
        validateCrashResponses({
          ...valid,
          jobs: [{ ...job, status: "returning" as const }],
          vehicles: [],
        }),
      /exactly one returning vehicle/,
      "a returning job held by no vehicle is rejected (it would stick in returning forever)",
    );
    assert.throws(
      () =>
        validateCrashResponses({
          ...valid,
          jobs: [{ ...job, status: "returning" as const }],
          vehicles: [{ ...servingVehicle, state: "idle" }],
        }),
      /exactly one returning vehicle/,
      "a returning job held by an idle vehicle is rejected",
    );
    assert.throws(
      () =>
        validateCrashResponses({
          ...valid,
          jobs: [{ ...job, status: "returning" as const }],
          vehicles: [
            { ...servingVehicle, state: "returning" },
            {
              ...servingVehicle,
              id: "service-vehicle:service:west:2",
              state: "returning",
            },
          ],
        }),
      /exactly one returning vehicle/,
      "a returning job held by two vehicles is rejected",
    );
    assert.doesNotThrow(
      () =>
        validateCrashResponses({
          ...valid,
          jobs: [{ ...job, status: "returning" as const }],
          transportationIncidents: [],
          vehicles: [{ ...servingVehicle, state: "returning" }],
        }),
      "a returning vehicle keeps the returning/missing-crash exemption",
    );
  });

  function crashResponderCity(): SimulationCore {
    const core = new SimulationCore({
      terrain: grid(40, 24),
      startingFunds: 2_000_000,
      seed: 77,
    });
    core.buildRoad(
      Array.from({ length: 40 }, (_, x) => ({ x, y: 12 })),
      "collector",
    );
    core.buildRoad(
      Array.from({ length: 24 }, (_, y) => ({ x: 18, y })),
      "arterial",
    );
    for (let x = 4; x <= 14; x++) core.paintZone([{ x, y: 11 }], "residential");
    for (let x = 20; x <= 27; x++) core.paintZone([{ x, y: 11 }], "commercial");
    for (let x = 28; x <= 36; x++) core.paintZone([{ x, y: 11 }], "industrial");
    for (const [x, y] of [
      [6, 13],
      [10, 13],
      [14, 13],
    ] as const)
      core.placeUtility("power", x, y);
    for (const [x, y] of [
      [19, 13],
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
    assert.equal(core.placeServiceFacility("police_station", 19, 11).ok, true);
    assert.equal(core.placeServiceFacility("clinic", 21, 13).ok, true);
    return core;
  }

  test("3R.7 live core dispatches exactly one crash responder to the crash anchor", () => {
    const core = crashResponderCity();
    const seen = new Set<string>();
    let found:
      | {
          destinationNodeId: string;
          anchorNodeId: string;
          buildingAccessNodeIds: readonly string[];
        }
      | undefined;
    while (core.clock.tick < 2500 && !found) {
      core.step(1);
      const incidentByJob = new Map(
        core.incidents
          .listIncidents()
          .map((incident) => [incident.serviceJobId, incident] as const),
      );
      for (const job of core.serviceDispatch.listJobs()) {
        if (seen.has(job.id) || !job.assignedVehicleId) continue;
        const incident = incidentByJob.get(job.id);
        if (!incident?.roadwayTarget) continue;
        seen.add(job.id);
        assert.deepEqual(job.roadwayTarget, incident.roadwayTarget);
        assert.equal(
          core.serviceDispatch
            .listJobs()
            .filter(
              (candidate) =>
                candidate.roadwayTarget?.crashId ===
                incident.roadwayTarget!.crashId,
            ).length,
          1,
          "a crash spawns exactly one responder job",
        );
        const vehicle = core.serviceVehicles
          .listVehicles()
          .find((candidate) => candidate.id === job.assignedVehicleId);
        if (!vehicle?.destinationNodeId) continue;
        const building = core.buildings
          .list()
          .find((candidate) => candidate.id === incident.targetBuildingId);
        const buildingAccessNodeIds = building
          ? (
              [
                [0, -1],
                [1, 0],
                [0, 1],
                [-1, 0],
              ] as const
            )
              .map(
                ([dx, dy]) =>
                  core.transportationGraph.findNodeAt(
                    building.x + dx,
                    building.y + dy,
                  )?.id,
              )
              .filter((id): id is string => id !== undefined)
          : [];
        found = {
          destinationNodeId: vehicle.destinationNodeId,
          anchorNodeId: incident.roadwayTarget.anchorNodeId,
          buildingAccessNodeIds,
        };
      }
    }
    assert.ok(
      found,
      "seeded city should assign a crash responder by tick 2500",
    );
    assert.equal(found.destinationNodeId, found.anchorNodeId);
    assert.equal(
      found.buildingAccessNodeIds.includes(found.destinationNodeId),
      false,
    );
  });

  // F1 (3R audit): the nearest occupied building only carries the crash
  // incident record — the responder travels to the roadway anchor — so a
  // crash far from every occupied building must still dispatch. Seeded homes
  // at the west end and offices at the east end of one arterial put every
  // anchor between x=18 and x=30 (the stop-controlled cross streets) more
  // than 6 cells from any occupied building; seed 33 generates such a crash
  // at tick 2095 (anchor 30,6, nearest occupied building 7 cells away).
  function farCrashCity(): SimulationCore {
    const core = new SimulationCore({
      terrain: grid(48, 12),
      startingFunds: 2_000_000,
      seed: 33,
    });
    assert.ok(
      core.buildRoad(
        Array.from({ length: 48 }, (_, x) => ({ x, y: 6 })),
        "arterial",
      ).ok,
    );
    for (const x of [18, 24, 30]) {
      assert.ok(
        core.buildRoad(
          [
            { x, y: 4 },
            { x, y: 5 },
            { x, y: 6 },
            { x, y: 7 },
            { x, y: 8 },
          ],
          "local",
        ).ok,
      );
      assert.equal(core.setIntersectionControl(x, 6, "stop").ok, true);
    }
    for (const x of [3, 6, 9, 12]) core.paintZone([{ x, y: 5 }], "residential");
    for (const x of [36, 39, 42, 45])
      core.paintZone([{ x, y: 5 }], "commercial");
    assert.ok(core.placeUtility("power", 13, 7).ok);
    assert.ok(core.placeUtility("water", 20, 7).ok);
    assert.ok(core.placeUtility("landfill", 32, 7).ok);
    assert.equal(core.placeServiceFacility("police_station", 2, 5).ok, true);
    assert.equal(core.placeServiceFacility("clinic", 46, 5).ok, true);
    seedOccupiedParcelSites(
      core,
      [
        { x: 3, y: 5, zone: "residential" },
        { x: 6, y: 5, zone: "residential" },
        { x: 9, y: 5, zone: "residential" },
        { x: 12, y: 5, zone: "residential" },
        { x: 36, y: 5, zone: "commercial", definitionId: "commercial_office" },
        { x: 39, y: 5, zone: "commercial", definitionId: "commercial_office" },
        { x: 42, y: 5, zone: "commercial", definitionId: "commercial_office" },
        { x: 45, y: 5, zone: "commercial", definitionId: "commercial_office" },
      ],
      300,
    );
    return core;
  }

  test("3R.7 live core dispatches a crash responder when no occupied building is within 6 cells of the anchor", () => {
    const core = farCrashCity();
    let found:
      | {
          crashId: string;
          anchor: Readonly<{ x: number; y: number }>;
          nearestDistance: number;
          incidentId: string;
          targetBuildingId: string;
          jobId: string;
        }
      | undefined;
    while (core.clock.tick < 6000 && !found) {
      core.step(1);
      const occupied = core.buildings.occupied();
      for (const crash of core.transportation3R.incidents.active()) {
        if (
          crash.requiredResponse !== "police" &&
          crash.requiredResponse !== "medical"
        )
          continue;
        const anchor = core.transportation3R.segmentAnchorCell(crash.segmentId);
        if (!anchor) continue;
        const nearest = occupied.reduce(
          (min, building) =>
            Math.min(
              min,
              Math.abs(building.x - anchor.x) + Math.abs(building.y - anchor.y),
            ),
          Number.POSITIVE_INFINITY,
        );
        if (nearest <= 6) continue;
        const incident = core.incidents
          .listIncidents()
          .find((candidate) => candidate.roadwayTarget?.crashId === crash.id);
        found = {
          crashId: crash.id,
          anchor,
          nearestDistance: nearest,
          incidentId: incident?.id ?? "",
          targetBuildingId: incident?.targetBuildingId ?? "",
          jobId: incident?.serviceJobId ?? "",
        };
        break;
      }
    }
    assert.ok(
      found,
      "seeded city should generate a far-from-buildings crash by tick 6000",
    );
    assert.ok(
      found.nearestDistance > 6,
      "the crash anchor is beyond the old 6-cell radius",
    );
    assert.ok(
      found.incidentId,
      `crash ${found.crashId} must never be silently dropped: a service incident exists`,
    );
    const incident = core.incidents.getIncident(found.incidentId)!;
    assert.equal(incident.roadwayTarget?.crashId, found.crashId);
    assert.equal(
      incident.roadwayTarget?.anchorNodeId,
      `n:${found.anchor.x},${found.anchor.y}`,
    );
    const job = core.serviceDispatch.getJob(found.jobId);
    assert.ok(job, "the crash incident carries a dispatch job");
    assert.deepEqual(job.roadwayTarget, incident.roadwayTarget);
    assert.equal(
      core.incidents
        .listIncidents()
        .filter(
          (candidate) => candidate.roadwayTarget?.crashId === found.crashId,
        ).length,
      1,
      "exactly one service incident targets the far crash",
    );
    assert.equal(
      core.serviceDispatch
        .listJobs()
        .filter(
          (candidate) => candidate.roadwayTarget?.crashId === found.crashId,
        ).length,
      1,
      "exactly one dispatch job targets the far crash",
    );
    const carrier = core.buildings.getById(found.targetBuildingId);
    assert.ok(
      carrier,
      "the incident is anchored to an occupied building record",
    );
    assert.ok(
      Math.abs(carrier.x - found.anchor.x) +
        Math.abs(carrier.y - found.anchor.y) >
        6,
      "the carrier building is beyond 6 cells — the roadway target, not the building, is the destination",
    );

    const save = serializeCore(core);
    const restored = hydrateCore(structuredClone(save));
    assert.deepEqual(
      serializeCore(restored),
      save,
      "far-crash dispatch round-trips exactly",
    );
    core.step(120);
    restored.step(120);
    assert.deepEqual(
      serializeCore(restored),
      serializeCore(core),
      "save -> load -> continue matches the unsaved run",
    );
  });

  test("3R.7 live core records an unanswered outcome when a crash generates with no occupied building anywhere", () => {
    const core = farCrashCity();
    // CIV-01 reserves resident workers for civic staffing, changing the
    // seeded private-job and travel mix. With seed 33, the police crash on the
    // 17,6 -> 18,6 segment is generated at tick 1295; clear the city one tick
    // earlier so the crash generation runs without an occupied carrier.
    core.step(1294);
    assert.equal(core.buildings.occupied().length, 8);
    const unansweredBefore = core.incidents
      .snapshotOutcomes()
      .filter(
        (outcome) =>
          outcome.kind === "police" &&
          !outcome.success &&
          outcome.responseTicks === 1,
      ).length;
    core.buildings.restore([]);
    core.rebuildCadastreFromLegacyState();
    assert.equal(core.buildings.occupied().length, 0);
    core.step(1);
    assert.equal(core.clock.tick, 1295);
    const crash = core.transportation3R.incidents
      .active()
      .find(
        (incident) => incident.id === "crash:1295:s:legacy:17,6>18,6:minor",
      );
    assert.ok(
      crash,
      "the seeded crash still generates at tick 1295 with no occupied buildings",
    );
    assert.equal(crash.requiredResponse, "police");
    assert.equal(
      core.incidents
        .listIncidents()
        .some((incident) => incident.roadwayTarget?.crashId === crash.id),
      false,
      "no incident can be anchored without an occupied building",
    );
    assert.equal(
      core.serviceDispatch
        .listJobs()
        .some((job) => job.roadwayTarget?.crashId === crash.id),
      false,
      "no dispatch job targets the unanswerable crash",
    );
    const unansweredAfter = core.incidents
      .snapshotOutcomes()
      .filter(
        (outcome) =>
          outcome.kind === "police" &&
          !outcome.success &&
          outcome.responseTicks === 1,
      );
    assert.equal(
      unansweredAfter.length,
      unansweredBefore + 1,
      "the crash is recorded exactly once as an unanswered (failed) police outcome, never silently dropped",
    );
  });

  // Save V23 crash roadway target: a small city with a crash-response job
  // already stamped with its explicit target. Home sits at (12,7) with
  // building access (12,8); the crash anchor (6,8) is nearer the west station,
  // so roadway dispatch and building dispatch choose different stations.
  const roadwayTargetCrashId = "crash:0:s:legacy:5,8>6,8:minor";

  function crashTargetCity(
    seed = 77,
    responseKind: "police" | "medical" = "police",
    options: Readonly<{ singleEastFacility?: boolean }> = {},
  ) {
    const core = new SimulationCore({
      terrain: grid(24, 16),
      startingFunds: 2_000_000,
      seed,
    });
    core.buildRoad(
      Array.from({ length: 20 }, (_, i) => ({ x: i + 2, y: 8 })),
      "collector",
    );
    core.buildings.restore([
      {
        id: "home",
        lotId: "lot:home",
        x: 12,
        y: 7,
        zone: "residential",
        definitionId: "residential_fixture",
        status: "occupied",
        constructionStartedTick: 0,
        completionTick: 0,
      },
    ]);
    const facilityType =
      responseKind === "medical" ? "clinic" : "police_station";
    if (!options.singleEastFacility)
      assert.equal(core.placeServiceFacility(facilityType, 3, 7).ok, true);
    assert.equal(core.placeServiceFacility(facilityType, 18, 7).ok, true);
    const segment = core.transportation3R
      .networkSnapshot()
      .segments.find((candidate) => candidate.id === "s:legacy:5,8>6,8");
    assert.ok(segment, "fixture segment between (5,8) and (6,8)");
    const laneIds = segment.carriagewayIds.flatMap(
      (carriagewayId) =>
        core.transportation3R
          .networkSnapshot()
          .carriageways.find((candidate) => candidate.id === carriagewayId)
          ?.laneIds ?? [],
    );
    core.transportation3R.incidents.upsert({
      id: roadwayTargetCrashId,
      kind: "crash",
      segmentId: segment.id,
      laneIds,
      startTick: 0,
      endTick: 60,
      capacityMultiplier: 0.6,
      traversalPenaltyTicks: 4,
      requiredResponse: responseKind,
    });
    const roadwayTarget = {
      crashId: roadwayTargetCrashId,
      segmentId: segment.id,
      anchorNodeId: "n:6,8",
      laneIds: [...laneIds],
    } as const;
    const incidentId = core.incidents.createIncident(
      responseKind,
      core.buildings.getById("home")!,
      0.3,
      core.clock.tick,
      core.serviceDispatch,
      roadwayTarget,
    );
    return { core, incidentId, roadwayTarget };
  }

  function stepUntil(
    core: SimulationCore,
    done: () => boolean,
    maxTicks: number,
    label: string,
  ): void {
    for (let ticks = 0; ticks < maxTicks && !done(); ticks++) core.step(1);
    assert.ok(done(), label);
  }

  test("3R.7 crash responder arrival shortens the crash incident by the scene service time", () => {
    const { core, incidentId, roadwayTarget } = crashTargetCity();
    const jobId = core.incidents.getIncident(incidentId)!.serviceJobId;
    let sceneTicks: number | undefined;
    stepUntil(
      core,
      () => {
        const job = core.serviceDispatch.getJob(jobId);
        if (!job?.arrivalTick) return false;
        const facility = job.assignedFacilityId
          ? core.services.getFacility(job.assignedFacilityId)
          : undefined;
        sceneTicks = facility
          ? core.civicInstitutions.sceneServiceTicks(
              facility,
              job.type,
              job.severity,
            )
          : undefined;
        return true;
      },
      300,
      "crash responder should arrive at the roadway anchor",
    );
    const job = core.serviceDispatch.getJob(jobId)!;
    assert.equal(job.status, "servicing");
    assert.deepEqual(job.roadwayTarget, roadwayTarget);
    assert.ok(job.arrivalTick !== undefined && sceneTicks !== undefined);
    const crash = core.transportation3R.incidents
      .snapshot()
      .incidents.find((incident) => incident.id === roadwayTarget.crashId);
    assert.ok(crash, "crash record remains after responder arrival");
    // Exact seeded ticks: dispatched at tick 10, on scene at 27 after 17
    // travel ticks, cleared after 17 scene ticks at tick 44.
    assert.equal(job.responseStartTick, 10);
    assert.equal(job.arrivalTick, 27);
    assert.equal(sceneTicks, 17);
    assert.equal(crash.endTick, 44);
    assert.equal(
      crash.endTick,
      job.arrivalTick + Math.max(1, Math.round(sceneTicks!)),
      "crash is shortened to arrival plus scene service",
    );
    assert.ok(
      crash.endTick < 60,
      "crash cleared sooner than its unstopped duration",
    );
    stepUntil(
      core,
      () => core.serviceDispatch.getJob(jobId)?.status === "completed",
      300,
      "crash responder should finish the call",
    );
    assert.equal(core.serviceDispatch.getJob(jobId)!.completionTick, 59);
    assert.equal(core.incidents.getIncident(incidentId)!.status, "resolved");
  });

  test("3R.7 demolishing the crash roadway cancels the responder job and returns its vehicle", () => {
    const { core, incidentId, roadwayTarget } = crashTargetCity();
    const jobId = core.incidents.getIncident(incidentId)!.serviceJobId;
    stepUntil(
      core,
      () => {
        const job = core.serviceDispatch.getJob(jobId);
        const vehicle = job?.assignedVehicleId
          ? core.serviceVehicles.getVehicle(job.assignedVehicleId)
          : undefined;
        return vehicle?.currentNodeId === "n:4,8";
      },
      300,
      "crash responder should be en route past (4,8)",
    );
    const vehicleId = core.serviceDispatch.getJob(jobId)!.assignedVehicleId!;
    assert.equal(core.bulldozeAt(5, 8).kind, "road");
    core.step(1);
    const cancelled = core.serviceDispatch.getJob(jobId)!;
    assert.equal(
      cancelled.status,
      "failed",
      "job is cancelled cleanly when its roadway is demolished",
    );
    assert.equal(core.incidents.getIncident(incidentId)!.status, "resolved");
    assert.equal(
      core.transportation3R.incidents
        .active()
        .some((incident) => incident.id === roadwayTarget.crashId),
      false,
    );
    stepUntil(
      core,
      () => {
        const vehicle = core.serviceVehicles.getVehicle(vehicleId);
        return vehicle?.state === "idle" && vehicle.currentJobId === null;
      },
      300,
      "recalled vehicle should return home and go idle",
    );
  });

  test("3R.7 bulldozing the crash anchor road settles the responder synchronously so the save reloads", () => {
    const { core, incidentId, roadwayTarget } = crashTargetCity();
    const jobId = core.incidents.getIncident(incidentId)!.serviceJobId;
    stepUntil(
      core,
      () => {
        const job = core.serviceDispatch.getJob(jobId);
        const vehicle = job?.assignedVehicleId
          ? core.serviceVehicles.getVehicle(job.assignedVehicleId)
          : undefined;
        return vehicle?.currentNodeId === "n:4,8";
      },
      300,
      "crash responder should be en route past (4,8)",
    );
    const vehicleId = core.serviceDispatch.getJob(jobId)!.assignedVehicleId!;
    // Demolish the anchor cell itself, then save without stepping a tick: the
    // road removal must refresh the network and cancel/recall/resolve the
    // crash response in the same call, so no tick boundary can leave an
    // active targeted pair pointing at a demolished anchor in a save.
    assert.equal(core.bulldozeAt(6, 8).kind, "road");
    const settledJob = core.serviceDispatch.getJob(jobId)!;
    assert.equal(
      settledJob.status,
      "failed",
      "job is cancelled by the road removal itself",
    );
    assert.equal(
      core.incidents.getIncident(incidentId)!.status,
      "resolved",
      "linked service incident is resolved by the road removal itself",
    );
    const recalled = core.serviceVehicles.getVehicle(vehicleId)!;
    assert.equal(
      recalled.state,
      "returning",
      "vehicle is recalled home by the road removal itself",
    );
    assert.equal(recalled.currentJobId, jobId);

    const save = serializeCore(core);
    const savedJob = save.services.jobs.find((job) => job.id === jobId)!;
    assert.equal(
      savedJob.status,
      "failed",
      "no active targeted job reaches the save",
    );
    const savedIncident = save.services.incidents.find(
      (incident) => incident.id === incidentId,
    )!;
    assert.equal(
      savedIncident.status,
      "resolved",
      "no active targeted incident reaches the save",
    );

    const restored = hydrateCore(structuredClone(save));
    assert.equal(restored.serviceDispatch.getJob(jobId)!.status, "failed");
    assert.deepEqual(
      restored.serviceDispatch.getJob(jobId)!.roadwayTarget,
      roadwayTarget,
    );
    assert.equal(
      restored.incidents.getIncident(incidentId)!.status,
      "resolved",
    );
    assert.deepEqual(
      restored.incidents.getIncident(incidentId)!.roadwayTarget,
      roadwayTarget,
    );
  });

  test("3R.7 a recalled ambulance reaching home does not admit a patient for its cancelled job", () => {
    const { core, incidentId } = crashTargetCity(77, "medical");
    const jobId = core.incidents.getIncident(incidentId)!.serviceJobId;
    assert.equal(core.serviceDispatch.getJob(jobId)!.type, "medical_response");
    stepUntil(
      core,
      () => {
        const job = core.serviceDispatch.getJob(jobId);
        const vehicle = job?.assignedVehicleId
          ? core.serviceVehicles.getVehicle(job.assignedVehicleId)
          : undefined;
        return vehicle?.currentNodeId === "n:4,8";
      },
      300,
      "ambulance should be en route past (4,8)",
    );
    const vehicleId = core.serviceDispatch.getJob(jobId)!.assignedVehicleId!;
    const waitingBefore =
      core.civicInstitutions.healthcareTotals().waitingPatients;

    // Demolishing the anchor road cancels the job and recalls the ambulance;
    // its home arrival still emits a vehicle "completed" event, which must
    // not be treated as a completed medical call.
    assert.equal(core.bulldozeAt(6, 8).kind, "road");
    assert.equal(core.serviceDispatch.getJob(jobId)!.status, "failed");
    stepUntil(
      core,
      () => core.serviceVehicles.getVehicle(vehicleId)?.currentJobId === null,
      300,
      "recalled ambulance should reach home",
    );
    const vehicle = core.serviceVehicles.getVehicle(vehicleId)!;
    assert.ok(
      vehicle.state === "idle" || vehicle.state === "recovering",
      "recalled ambulance is home (idle or recovering), not still serving",
    );
    assert.equal(
      core.civicInstitutions.healthcareTotals().waitingPatients,
      waitingBefore,
      "a cancelled job admits no patient when its vehicle gets home",
    );
  });

  test("3R.7 a pruned crash record cancels its live responder job at the next tick", () => {
    const { core, incidentId, roadwayTarget } = crashTargetCity();
    const jobId = core.incidents.getIncident(incidentId)!.serviceJobId;
    stepUntil(
      core,
      () => {
        const job = core.serviceDispatch.getJob(jobId);
        const vehicle = job?.assignedVehicleId
          ? core.serviceVehicles.getVehicle(job.assignedVehicleId)
          : undefined;
        return vehicle?.currentNodeId === "n:4,8";
      },
      300,
      "crash responder should be en route past (4,8)",
    );
    const vehicleId = core.serviceDispatch.getJob(jobId)!.assignedVehicleId!;
    // Prune as crash generation does once a crash ages out of history:
    // the record vanishes while the job is still live and travelling.
    core.transportation3R.incidents.prune(core.clock.tick + 1000);
    assert.equal(
      core.transportation3R.incidents
        .snapshot()
        .incidents.some((incident) => incident.id === roadwayTarget.crashId),
      false,
      "crash record is pruned before the tick",
    );
    core.step(1);
    assert.equal(
      core.serviceDispatch.getJob(jobId)!.status,
      "failed",
      "pruned crash cancels the job",
    );
    assert.equal(core.incidents.getIncident(incidentId)!.status, "resolved");
    assert.equal(
      core.serviceVehicles.getVehicle(vehicleId)!.currentJobId,
      jobId,
      "recalled vehicle still carries the cancelled job while returning",
    );
  });

  test("3R.7 demolishing the crash roadway while servicing recalls the responder home", () => {
    const { core, incidentId } = crashTargetCity();
    const jobId = core.incidents.getIncident(incidentId)!.serviceJobId;
    stepUntil(
      core,
      () => core.serviceDispatch.getJob(jobId)?.status === "servicing",
      300,
      "crash responder should be servicing the scene",
    );
    const vehicleId = core.serviceDispatch.getJob(jobId)!.assignedVehicleId!;
    assert.equal(
      core.serviceVehicles.getVehicle(vehicleId)!.state,
      "servicing",
    );
    // A parallel street gives the servicing vehicle a route home once the
    // crash segment is demolished out from under the single-row fixture.
    assert.equal(
      core.buildRoad(
        Array.from({ length: 20 }, (_, i) => ({ x: i + 2, y: 9 })),
        "collector",
      ).ok,
      true,
    );
    assert.equal(core.bulldozeAt(5, 8).kind, "road");
    assert.equal(
      core.serviceDispatch.getJob(jobId)!.status,
      "failed",
      "servicing job is cancelled by the road removal",
    );
    assert.equal(core.incidents.getIncident(incidentId)!.status, "resolved");
    const recalled = core.serviceVehicles.getVehicle(vehicleId)!;
    assert.equal(
      recalled.state,
      "returning",
      "servicing vehicle is recalled home, not left on scene",
    );
    assert.equal(recalled.currentJobId, jobId);
    stepUntil(
      core,
      () => core.serviceVehicles.getVehicle(vehicleId)?.currentJobId === null,
      300,
      "recalled servicing vehicle should reach home",
    );
    assert.equal(
      core.serviceDispatch.getJob(jobId)!.status,
      "failed",
      "home arrival does not resurrect the cancelled job",
    );
  });

  test("3R.7 shortenIncident never extends a crash and clamps a zero-length window to start+1", () => {
    const incidents = new Transportation3RRuntime().incidents;
    incidents.upsert({
      id: "crash:10:s:legacy:1,5>2,5:minor",
      kind: "crash",
      segmentId: "s:legacy:1,5>2,5",
      laneIds: [],
      startTick: 10,
      endTick: 70,
      capacityMultiplier: 0.6,
      traversalPenaltyTicks: 4,
      requiredResponse: "police",
    });
    const endTick = (): number =>
      incidents
        .snapshot()
        .incidents.find(
          (incident) => incident.id === "crash:10:s:legacy:1,5>2,5:minor",
        )!.endTick;
    assert.equal(
      incidents.shortenIncident("crash:10:s:legacy:1,5>2,5:minor", 70),
      false,
      "ending at the current end is not a shortening",
    );
    assert.equal(
      incidents.shortenIncident("crash:10:s:legacy:1,5>2,5:minor", 80),
      false,
      "a later end never extends the crash",
    );
    assert.equal(endTick(), 70);
    assert.equal(
      incidents.shortenIncident("crash:10:s:legacy:1,5>2,5:minor", 5),
      true,
      "an end before the start shortens",
    );
    assert.equal(endTick(), 11, "zero-length window clamps to startTick + 1");
    assert.equal(
      incidents.shortenIncident("crash:10:s:legacy:1,5>2,5:minor", 50),
      false,
      "a later end never extends the clamped crash",
    );
    assert.equal(endTick(), 11);
    assert.equal(
      incidents.shortenIncident("crash:404:s:legacy:1,5>2,5:minor", 20),
      false,
      "a missing crash is unchanged",
    );
  });

  test("3R.7 a failed tick rolls back crash responder jobs and incidents including roadway targets", () => {
    const { core, incidentId, roadwayTarget } = crashTargetCity();
    const jobId = core.incidents.getIncident(incidentId)!.serviceJobId;
    stepUntil(
      core,
      () => core.serviceDispatch.getJob(jobId)?.status === "responding",
      300,
      "crash responder should be dispatched",
    );
    const before = serializeCore(core);
    const originalAdvance = core.incidents.advance.bind(core.incidents);
    core.incidents.advance = () => {
      throw new Error("forced late tick failure");
    };
    try {
      assert.throws(() => core.step(1), /forced late tick failure/);
    } finally {
      core.incidents.advance = originalAdvance;
    }
    assert.deepEqual(
      serializeCore(core),
      before,
      "the failed tick leaves no partial authoritative state",
    );
    assert.deepEqual(
      core.incidents.getIncident(incidentId)!.roadwayTarget,
      roadwayTarget,
    );
    assert.deepEqual(
      core.serviceDispatch.getJob(jobId)!.roadwayTarget,
      roadwayTarget,
    );
  });

  test("Save V23 carries the crash roadway target through load and a mid-response save continues identically", () => {
    const { core, incidentId, roadwayTarget } = crashTargetCity();
    const jobId = core.incidents.getIncident(incidentId)!.serviceJobId;
    stepUntil(
      core,
      () => core.serviceDispatch.getJob(jobId)?.status === "responding",
      300,
      "crash responder should be dispatched",
    );
    const save = serializeCore(core);
    assert.equal(save.saveVersion, 34);
    assert.equal(save.gameVersion, "0.34.0-alternate-feeder-isolation");
    const savedIncident = save.services.incidents.find(
      (incident) => incident.id === incidentId,
    )!;
    assert.deepEqual(savedIncident.roadwayTarget, roadwayTarget);
    assert.deepEqual(
      save.services.jobs.find((job) => job.id === savedIncident.serviceJobId)!
        .roadwayTarget,
      roadwayTarget,
    );

    const restored = hydrateCore(structuredClone(save));
    assert.deepEqual(
      serializeCore(restored),
      save,
      "V23 save round-trips exactly",
    );
    assert.deepEqual(
      restored.incidents.getIncident(incidentId)!.roadwayTarget,
      roadwayTarget,
    );
    assert.deepEqual(
      restored.serviceDispatch.getJob(jobId)!.roadwayTarget,
      roadwayTarget,
    );

    core.step(120);
    restored.step(120);
    assert.deepEqual(
      serializeCore(restored),
      serializeCore(core),
      "save -> load -> continue matches the unsaved run",
    );
    assert.equal(
      restored.serviceDispatch.getJob(jobId)!.arrivalTick,
      core.serviceDispatch.getJob(jobId)!.arrivalTick,
    );
  });

  test("V22 saves migrate to V23 with no roadway target and keep building dispatch", () => {
    const { core, incidentId } = crashTargetCity();
    const v22 = serializeCoreV22(core);
    assert.equal(v22.saveVersion, 22);
    // A genuine V22 save predates the field; strip it as an old writer would
    // never have emitted it.
    const migrated = structuredClone(v22) as typeof v22 & {
      services: typeof v22.services;
    };
    migrated.services = {
      ...migrated.services,
      incidents: migrated.services.incidents.map((incident) => {
        const { roadwayTarget: _ignored, ...rest } =
          incident as typeof incident & { roadwayTarget?: unknown };
        return rest;
      }),
      jobs: migrated.services.jobs.map((job) => {
        const { roadwayTarget: _ignored, ...rest } = job as typeof job & {
          roadwayTarget?: unknown;
        };
        return rest;
      }),
    };
    const restored = hydrateCore(migrated);
    assert.equal(serializeCore(restored).saveVersion, 34);
    const restoredIncident = restored.incidents.getIncident(incidentId)!;
    assert.equal(restoredIncident.roadwayTarget, undefined);
    assert.equal(
      restored.serviceDispatch.getJob(restoredIncident.serviceJobId)!
        .roadwayTarget,
      undefined,
    );
    assert.equal(
      restored.serviceDispatch.listJobs().filter((job) => job.roadwayTarget)
        .length,
      0,
      "migration invents no crash responder job",
    );
    let destinationNodeId: string | undefined;
    stepUntil(
      restored,
      () => {
        const job = restored.serviceDispatch.getJob(
          restoredIncident.serviceJobId,
        );
        const vehicle = job?.assignedVehicleId
          ? restored.serviceVehicles.getVehicle(job.assignedVehicleId)
          : undefined;
        destinationNodeId = vehicle?.destinationNodeId ?? undefined;
        return destinationNodeId !== undefined;
      },
      300,
      "migrated job should dispatch to building access",
    );
    assert.equal(destinationNodeId, "n:12,8");
  });

  test("Save V23 rejects forged roadway targets", () => {
    const { core, incidentId } = crashTargetCity();
    const save = serializeCore(core);
    const jobId = save.services.incidents.find(
      (incident) => incident.id === incidentId,
    )!.serviceJobId;

    const missingCrash = structuredClone(save) as unknown as {
      transportation3R: { incidents: { incidents: { id: string }[] } };
    };
    missingCrash.transportation3R.incidents.incidents =
      missingCrash.transportation3R.incidents.incidents.filter(
        (incident) => incident.id !== roadwayTargetCrashId,
      );
    const missingCrashBefore = structuredClone(missingCrash);
    assert.throws(
      () => hydrateCore(missingCrash),
      /roadway target.*missing|missing.*roadway target/,
      "job targeting a missing crash incident",
    );

    const missingServiceIncident = structuredClone(save);
    missingServiceIncident.services = {
      ...missingServiceIncident.services,
      incidents: missingServiceIncident.services.incidents.filter(
        (incident) => incident.id !== incidentId,
      ),
    };
    assert.throws(
      () => hydrateCore(missingServiceIncident),
      /roadway target/,
      "job targeting a missing service incident",
    );

    const mismatchedRoadway = structuredClone(save);
    const mismatchedJob = mismatchedRoadway.services.jobs.find(
      (job) => job.id === jobId,
    )!;
    Object.assign(mismatchedJob, {
      roadwayTarget: {
        ...mismatchedJob.roadwayTarget,
        segmentId: "s:legacy:6,8>7,8",
      },
    });
    assert.throws(
      () => hydrateCore(mismatchedRoadway),
      /roadway target/,
      "mismatched roadway on the job",
    );

    const duplicate = structuredClone(save);
    const sourceJob = duplicate.services.jobs.find((job) => job.id === jobId)!;
    const sourceIncident = duplicate.services.incidents.find(
      (incident) => incident.id === incidentId,
    )!;
    const sourceTarget = sourceJob.roadwayTarget;
    assert.ok(
      sourceTarget,
      "source job carries the roadway target to duplicate",
    );
    duplicate.services = {
      ...duplicate.services,
      jobs: [
        ...duplicate.services.jobs,
        {
          ...structuredClone(sourceJob),
          id: "service-job:9999",
          roadwayTarget: {
            ...sourceTarget,
            laneIds: [...sourceTarget.laneIds],
          },
        },
      ],
      incidents: [
        ...duplicate.services.incidents,
        {
          ...structuredClone(sourceIncident),
          id: "incident:9999",
          serviceJobId: "service-job:9999",
        },
      ],
    };
    assert.throws(
      () => hydrateCore(duplicate),
      /roadway target/,
      "duplicate crash responder job",
    );

    // hydrateCore never receives the source core — it builds a fresh
    // candidate from its input — so asserting the source core is untouched
    // after a failed load would prove nothing. What a failed hydrate must
    // leave intact is its input (validation runs before any candidate
    // state is committed) and the next load (no partial or leaked
    // hydration state): the forged input is unchanged, and the pristine
    // save still loads and round-trips exactly afterwards.
    assert.deepEqual(
      missingCrash,
      missingCrashBefore,
      "a failed hydrate does not partially rewrite its input",
    );
    const restored = hydrateCore(structuredClone(save));
    assert.deepEqual(
      serializeCore(restored),
      save,
      "a pristine save still round-trips after the failed hydrates",
    );
    assert.deepEqual(
      restored.incidents.getIncident(incidentId)!.roadwayTarget,
      save.services.incidents.find((incident) => incident.id === incidentId)!
        .roadwayTarget,
    );
    assert.deepEqual(
      restored.serviceDispatch.getJob(jobId)!.roadwayTarget,
      save.services.jobs.find((job) => job.id === jobId)!.roadwayTarget,
    );
  });

  test("Save V23 rejects a terminal targeted job whose vehicle is still outbound", () => {
    const { core, incidentId } = crashTargetCity();
    const jobId = core.incidents.getIncident(incidentId)!.serviceJobId;
    stepUntil(
      core,
      () => core.serviceDispatch.getJob(jobId)?.status === "responding",
      300,
      "crash responder should be dispatched",
    );
    const save = serializeCore(core);
    const savedVehicle = save.services.vehicles.find(
      (vehicle) => vehicle.currentJobId === jobId,
    )!;
    assert.equal(
      savedVehicle.state,
      "outbound",
      "fixture vehicle is actively serving at save time",
    );

    // The forgery: mark the pair terminal and resolved and point both
    // targets at a well-formed crash that does not exist, while the
    // vehicle keeps serving the job. Shape and pair agreement still pass;
    // only the vehicle state exposes it, so it is rejected by name.
    const forged = structuredClone(save);
    const forgedJob = forged.services.jobs.find((job) => job.id === jobId)!;
    const forgedIncident = forged.services.incidents.find(
      (incident) => incident.id === incidentId,
    )!;
    const missingTarget = {
      crashId: "crash:999:s:legacy:5,8>6,8:minor",
      segmentId: "s:legacy:5,8>6,8",
      anchorNodeId: "n:6,8",
      laneIds: [...forgedJob.roadwayTarget!.laneIds],
    };
    Object.assign(forgedJob, {
      status: "failed",
      roadwayTarget: missingTarget,
    });
    Object.assign(forgedIncident, {
      status: "resolved",
      roadwayTarget: missingTarget,
    });
    assert.throws(
      () => hydrateCore(forged),
      /terminal job .* outbound vehicle/,
      "terminal targeted job with a live outbound vehicle is rejected specifically",
    );
  });

  test("Save V23 rejects a duplicate untargeted incident claiming a targeted job", () => {
    const { core, incidentId } = crashTargetCity();
    const jobId = core.incidents.getIncident(incidentId)!.serviceJobId;
    const save = serializeCore(core);
    const forged = structuredClone(save);
    const sourceIncident = forged.services.incidents.find(
      (incident) => incident.id === incidentId,
    )!;
    // A second incident with no roadway target of its own, claiming the
    // targeted job: counting only targeted incidents would let it pass
    // V23 and split the pair's ownership.
    const duplicateIncident = structuredClone(
      sourceIncident,
    ) as unknown as Record<string, unknown>;
    delete duplicateIncident.roadwayTarget;
    duplicateIncident.id = "incident:9999";
    assert.equal(duplicateIncident.serviceJobId, jobId);
    forged.services = {
      ...forged.services,
      incidents: [
        ...forged.services.incidents,
        duplicateIncident as typeof sourceIncident,
      ],
    };
    assert.throws(
      () => hydrateCore(forged),
      /duplicate claim on job/,
      "a duplicate untargeted incident claiming one job is rejected at load",
    );
  });

  test("Save V23 rejects a returning pair whose forged lanes disagree with its present crash record", () => {
    const { core, incidentId } = crashTargetCity();
    const jobId = core.incidents.getIncident(incidentId)!.serviceJobId;
    stepUntil(
      core,
      () => core.serviceDispatch.getJob(jobId)?.status === "returning",
      300,
      "crash responder should have serviced the scene and be returning",
    );
    const save = serializeCore(core);
    const forged = structuredClone(save);
    const forgedJob = forged.services.jobs.find((job) => job.id === jobId)!;
    const forgedIncident = forged.services.incidents.find(
      (incident) => incident.id === incidentId,
    )!;
    // Both copies forged identically, so pair agreement still passes; the
    // crash record is present in the save, so the returning exemption may
    // skip only the missing-crash and anchor-presence checks, never the
    // comparison against the record that is there.
    const forgedTarget = {
      ...forgedJob.roadwayTarget!,
      laneIds: ["lane:forged"],
    };
    Object.assign(forgedJob, { roadwayTarget: forgedTarget });
    Object.assign(forgedIncident, { roadwayTarget: forgedTarget });
    assert.throws(
      () => hydrateCore(forged),
      /roadway mismatch with crash/,
      "returning pair with a present crash record is still compared against it",
    );
  });

  test("Save V23 rejects a completed targeted job still held by a returning vehicle", () => {
    const { core, incidentId } = crashTargetCity();
    const jobId = core.incidents.getIncident(incidentId)!.serviceJobId;
    stepUntil(
      core,
      () => core.serviceDispatch.getJob(jobId)?.status === "returning",
      300,
      "crash responder should have serviced the scene and be returning",
    );
    const save = serializeCore(core);
    const forged = structuredClone(save);
    // A genuine completed job is never held (finishLeg resets the vehicle
    // first); a returning vehicle may only hold a failed/cancelled job.
    Object.assign(
      forged.services.jobs.find((job) => job.id === jobId)!,
      { status: "completed" },
    );
    Object.assign(
      forged.services.incidents.find((incident) => incident.id === incidentId)!,
      { status: "resolved" },
    );
    assert.equal(
      forged.services.vehicles.find(
        (vehicle) => vehicle.currentJobId === jobId,
      )!.state,
      "returning",
      "fixture vehicle is still returning at save time",
    );
    assert.throws(
      () => hydrateCore(forged),
      /completed job .* returning vehicle/,
      "completed job held by a returning vehicle is rejected specifically",
    );
  });

  test("3R.7 a returning responder whose anchor road was demolished saves, loads and continues identically", () => {
    const { core, incidentId, roadwayTarget } = crashTargetCity();
    const jobId = core.incidents.getIncident(incidentId)!.serviceJobId;
    stepUntil(
      core,
      () => core.serviceDispatch.getJob(jobId)?.status === "returning",
      300,
      "crash responder should have serviced the scene and be returning",
    );
    const vehicleId = core.serviceDispatch.getJob(jobId)!.assignedVehicleId!;

    // Demolish the anchor cell itself while the responder is returning
    // home: the crash record stays in history (present, and still agreed
    // with the target), the anchor cell is gone, and the vehicle's routes
    // are repaired without cancelling the serviced job. The returning
    // exemption skips only the anchor-presence check here, so the save
    // loads and continuation matches the unsaved run.
    assert.equal(core.bulldozeAt(6, 8).kind, "road");
    assert.equal(core.serviceDispatch.getJob(jobId)!.status, "returning");
    assert.ok(
      core.transportation3R.incidents
        .snapshot()
        .incidents.some((incident) => incident.id === roadwayTarget.crashId),
      "crash record is still present after the anchor demolition",
    );

    const save = serializeCore(core);
    const restored = hydrateCore(structuredClone(save));
    assert.equal(restored.serviceDispatch.getJob(jobId)!.status, "returning");
    assert.deepEqual(
      restored.serviceDispatch.getJob(jobId)!.roadwayTarget,
      roadwayTarget,
    );
    assert.equal(
      restored.serviceVehicles.getVehicle(vehicleId)!.currentJobId,
      jobId,
    );

    core.step(120);
    restored.step(120);
    assert.deepEqual(
      serializeCore(restored),
      serializeCore(core),
      "save -> load -> continue matches the unsaved run after the anchor demolition",
    );
    assert.equal(restored.serviceDispatch.getJob(jobId)!.status, "completed");
  });

  test("Save V23 rejects a returning targeted job held by no vehicle", () => {
    const { core, incidentId } = crashTargetCity();
    const jobId = core.incidents.getIncident(incidentId)!.serviceJobId;
    stepUntil(
      core,
      () => core.serviceDispatch.getJob(jobId)?.status === "returning",
      300,
      "crash responder should have serviced the scene and be returning",
    );
    const save = serializeCore(core);
    const doctored = structuredClone(save);
    const holder = doctored.services.vehicles.find(
      (vehicle) => vehicle.currentJobId === jobId,
    )!;
    assert.equal(
      holder.state,
      "returning",
      "fixture vehicle is the returning holder",
    );
    Object.assign(holder, { currentJobId: null });
    assert.throws(
      () => hydrateCore(doctored),
      /exactly one returning vehicle/,
      "a returning targeted job with no returning holder is rejected at load",
    );
  });

  test("Save V23 loads a returning crash response whose crash record was pruned", () => {
    const { core, incidentId, roadwayTarget } = crashTargetCity();
    const jobId = core.incidents.getIncident(incidentId)!.serviceJobId;
    stepUntil(
      core,
      () => core.serviceDispatch.getJob(jobId)?.status === "returning",
      300,
      "crash responder should have serviced the scene and be returning",
    );
    const save = serializeCore(core);
    const pruned = structuredClone(save);
    Object.assign(pruned.transportation3R.incidents, {
      incidents: pruned.transportation3R.incidents.incidents.filter(
        (incident) => incident.id !== roadwayTarget.crashId,
      ),
    });
    // The vehicle already serviced the scene and is driving home, and no
    // vehicle is outbound/servicing for the job, so the pair keeps the
    // returning exemption (its crash record may have been pruned from
    // history) instead of full active-target validation.
    const restored = hydrateCore(pruned);
    assert.equal(restored.serviceDispatch.getJob(jobId)!.status, "returning");
    assert.deepEqual(
      restored.serviceDispatch.getJob(jobId)!.roadwayTarget,
      roadwayTarget,
    );
    assert.deepEqual(
      restored.incidents.getIncident(incidentId)!.roadwayTarget,
      roadwayTarget,
    );
  });

  test("3R.7 bulldozing a road behind a returning responder repairs its routes so the save reloads and continues identically", () => {
    const { core, incidentId, roadwayTarget } = crashTargetCity();
    const jobId = core.incidents.getIncident(incidentId)!.serviceJobId;
    stepUntil(
      core,
      () => core.serviceDispatch.getJob(jobId)?.status === "returning",
      300,
      "crash responder should have serviced the scene and be returning",
    );
    const vehicleId = core.serviceDispatch.getJob(jobId)!.assignedVehicleId!;
    assert.equal(
      core.serviceVehicles.getVehicle(vehicleId)!.state,
      "returning",
    );

    // The road behind the returning vehicle is on both its travelled
    // outbound edges and its return leg. Demolishing it must repair the
    // vehicle's routes without cancelling the already-serviced job, or
    // the next save names demolished edges and cannot be reloaded.
    assert.equal(core.bulldozeAt(5, 8).kind, "road");
    assert.equal(
      core.serviceDispatch.getJob(jobId)!.status,
      "returning",
      "route repair does not cancel the serviced job",
    );
    assert.equal(
      core.incidents.getIncident(incidentId)!.status,
      "active",
      "route repair does not resolve the incident",
    );
    const repaired = core.serviceVehicles.getVehicle(vehicleId)!;
    assert.equal(repaired.currentJobId, jobId);
    for (const edgeId of [...repaired.edgeIds, ...repaired.returnEdgeIds])
      assert.ok(
        core.transportationGraph.getEdge(edgeId),
        `repaired vehicle names a live edge (${edgeId})`,
      );

    const save = serializeCore(core);
    const restored = hydrateCore(structuredClone(save));
    assert.equal(restored.serviceDispatch.getJob(jobId)!.status, "returning");
    assert.deepEqual(
      restored.serviceDispatch.getJob(jobId)!.roadwayTarget,
      roadwayTarget,
    );
    assert.equal(
      restored.serviceVehicles.getVehicle(vehicleId)!.currentJobId,
      jobId,
    );

    core.step(120);
    restored.step(120);
    assert.deepEqual(
      serializeCore(restored),
      serializeCore(core),
      "save -> load -> continue matches the unsaved run after the route repair",
    );
    assert.equal(restored.serviceDispatch.getJob(jobId)!.status, "completed");
  });

  test("3R.7 bulldozing a road behind a returning fire vehicle repairs its routes so the save reloads", () => {
    const { core } = crashTargetCity();
    assert.equal(core.placeServiceFacility("fire_station", 20, 7).ok, true);
    const fireIncidentId = core.incidents.createIncident(
      "fire",
      core.buildings.getById("home")!,
      0.5,
      core.clock.tick,
      core.serviceDispatch,
    );
    const fireJobId = core.incidents.getIncident(fireIncidentId)!.serviceJobId;
    stepUntil(
      core,
      () => core.serviceDispatch.getJob(fireJobId)?.status === "returning",
      600,
      "fire vehicle should have serviced the scene and be returning",
    );
    const vehicleId =
      core.serviceDispatch.getJob(fireJobId)!.assignedVehicleId!;
    assert.equal(
      core.serviceVehicles.getVehicle(vehicleId)!.vehicleType,
      "fire_engine",
    );
    assert.equal(
      core.serviceVehicles.getVehicle(vehicleId)!.state,
      "returning",
    );

    assert.equal(core.bulldozeAt(16, 8).kind, "road");
    assert.equal(
      core.serviceDispatch.getJob(fireJobId)!.status,
      "returning",
      "route repair does not cancel the fire job",
    );
    const repaired = core.serviceVehicles.getVehicle(vehicleId)!;
    assert.equal(repaired.currentJobId, fireJobId);
    for (const edgeId of [...repaired.edgeIds, ...repaired.returnEdgeIds])
      assert.ok(
        core.transportationGraph.getEdge(edgeId),
        `repaired fire vehicle names a live edge (${edgeId})`,
      );

    const save = serializeCore(core);
    const restored = hydrateCore(structuredClone(save));
    assert.equal(
      restored.serviceDispatch.getJob(fireJobId)!.status,
      "returning",
    );
    assert.equal(
      restored.serviceVehicles.getVehicle(vehicleId)!.currentJobId,
      fireJobId,
    );
    core.step(60);
    restored.step(60);
    assert.deepEqual(
      serializeCore(restored),
      serializeCore(core),
      "save -> load -> continue matches the unsaved run after the route repair",
    );
  });

  test("3R.7 an outbound responder cut off by a demolished road fails instead of teleporting to the scene", () => {
    const { core, incidentId, roadwayTarget } = crashTargetCity(77, "police", {
      singleEastFacility: true,
    });
    const jobId = core.incidents.getIncident(incidentId)!.serviceJobId;
    stepUntil(
      core,
      () => {
        const job = core.serviceDispatch.getJob(jobId);
        const vehicle = job?.assignedVehicleId
          ? core.serviceVehicles.getVehicle(job.assignedVehicleId)
          : undefined;
        return vehicle?.currentNodeId === "n:17,8";
      },
      300,
      "east crash responder should be en route past (17,8)",
    );
    const vehicleId = core.serviceDispatch.getJob(jobId)!.assignedVehicleId!;
    const outboundVehicle = core.serviceVehicles.getVehicle(vehicleId)!;
    assert.equal(outboundVehicle.state, "outbound");
    assert.equal(outboundVehicle.destinationNodeId, "n:6,8");
    const crashEndTick = (): number | undefined =>
      core.transportation3R.incidents
        .snapshot()
        .incidents.find((incident) => incident.id === roadwayTarget.crashId)
        ?.endTick;
    assert.equal(crashEndTick(), 60);

    // Demolishing the road between the responder and the crash isolates the
    // destination: the responder must fail and be recalled home, never
    // arriving by an empty-leg teleport at the scene.
    assert.equal(core.bulldozeAt(14, 8).kind, "road");
    assert.equal(
      core.serviceDispatch.getJob(jobId)!.status,
      "failed",
      "cut-off targeted job fails in the settle, not on scene",
    );
    assert.equal(core.incidents.getIncident(incidentId)!.status, "resolved");
    const settledVehicle = core.serviceVehicles.getVehicle(vehicleId)!;
    assert.equal(settledVehicle.state, "idle");
    assert.equal(settledVehicle.currentJobId, null);
    assert.equal(
      settledVehicle.currentNodeId,
      settledVehicle.homeNodeId,
      "vehicle is recalled home",
    );

    const save = serializeCore(core);
    const restored = hydrateCore(structuredClone(save));
    core.step(60);
    restored.step(60);
    assert.equal(
      crashEndTick(),
      60,
      "crash is never shortened by a responder that never arrived",
    );
    assert.equal(
      restored.transportation3R.incidents
        .snapshot()
        .incidents.find((incident) => incident.id === roadwayTarget.crashId)
        ?.endTick,
      60,
    );
    assert.deepEqual(
      serializeCore(restored),
      serializeCore(core),
      "save -> load -> continue matches the unsaved run after the failed outbound leg",
    );
  });

  test("3R.7 an outbound ambulance cut off by a demolished road fails without admitting a patient", () => {
    const { core, incidentId, roadwayTarget } = crashTargetCity(77, "medical", {
      singleEastFacility: true,
    });
    const jobId = core.incidents.getIncident(incidentId)!.serviceJobId;
    assert.equal(core.serviceDispatch.getJob(jobId)!.type, "medical_response");
    stepUntil(
      core,
      () => {
        const job = core.serviceDispatch.getJob(jobId);
        const vehicle = job?.assignedVehicleId
          ? core.serviceVehicles.getVehicle(job.assignedVehicleId)
          : undefined;
        return vehicle?.currentNodeId === "n:17,8";
      },
      300,
      "east ambulance should be en route past (17,8)",
    );
    const vehicleId = core.serviceDispatch.getJob(jobId)!.assignedVehicleId!;
    const waitingBefore =
      core.civicInstitutions.healthcareTotals().waitingPatients;

    assert.equal(core.bulldozeAt(14, 8).kind, "road");
    assert.equal(
      core.serviceDispatch.getJob(jobId)!.status,
      "failed",
      "cut-off medical job fails in the settle",
    );
    assert.equal(core.incidents.getIncident(incidentId)!.status, "resolved");
    assert.equal(core.serviceVehicles.getVehicle(vehicleId)!.state, "idle");
    assert.equal(
      core.serviceVehicles.getVehicle(vehicleId)!.currentJobId,
      null,
    );

    const save = serializeCore(core);
    const restored = hydrateCore(structuredClone(save));
    core.step(120);
    restored.step(120);
    assert.equal(
      core.transportation3R.incidents
        .snapshot()
        .incidents.find((incident) => incident.id === roadwayTarget.crashId)
        ?.endTick,
      60,
      "crash is never shortened by an ambulance that never arrived",
    );
    assert.equal(
      core.civicInstitutions.healthcareTotals().waitingPatients - waitingBefore,
      0,
      "no patient is admitted for a call that never reached the scene",
    );
    assert.deepEqual(
      serializeCore(restored),
      serializeCore(core),
      "save -> load -> continue matches the unsaved run after the failed outbound leg",
    );
  });

  test("IntersectionControlSystem purges lastSteppedTicks for a junction removed on refresh", () => {
    const { runtime, graph, roads } = crossroads("local");
    const junctionId = runtime.junctionIdForLegacyNode("n:5,5");
    assert.ok(junctionId);
    runtime.intersections.stepJunction(junctionId, 7);
    assert.ok(
      runtime.intersections
        .snapshot()
        .lastSteppedTicks.some(
          (entry) => entry.junctionId === junctionId && entry.tick === 7,
        ),
      "stepping the junction records its last stepped tick",
    );

    assert.ok(roads.remove(5, 5));
    assert.ok(runtime.refreshNetwork(roads, graph));
    assert.equal(
      runtime
        .networkSnapshot()
        .junctions.some((junction) => junction.id === junctionId),
      false,
    );
    assert.equal(
      runtime.intersections
        .snapshot()
        .lastSteppedTicks.some((entry) => entry.junctionId === junctionId),
      false,
      "lastSteppedTicks must not keep the removed junction",
    );
  });

  test("IntersectionControlSystem purges signal timings for a junction removed on refresh", () => {
    const { runtime, graph, roads } = crossroads("local");
    const junctionId = runtime.junctionIdForLegacyNode("n:5,5");
    assert.ok(junctionId);
    runtime.intersections.setSignalTiming(junctionId, {
      cycleTicks: 40,
      horizontalThroughTicks: 15,
      horizontalLeftTicks: 5,
      verticalThroughTicks: 15,
      verticalLeftTicks: 5,
      phaseOffsetTicks: 0,
    });
    assert.deepEqual(runtime.intersections.snapshot().signalTimings, [
      {
        junctionId,
        timing: {
          cycleTicks: 40,
          horizontalThroughTicks: 15,
          horizontalLeftTicks: 5,
          verticalThroughTicks: 15,
          verticalLeftTicks: 5,
          phaseOffsetTicks: 0,
        },
      },
    ]);

    assert.ok(roads.remove(5, 5));
    assert.ok(runtime.refreshNetwork(roads, graph));
    assert.equal(
      runtime
        .networkSnapshot()
        .junctions.some((junction) => junction.id === junctionId),
      false,
    );
    assert.equal(
      runtime.intersections.snapshot().signalTimings,
      undefined,
      "signal timings must not keep the removed junction",
    );
  });

  test("live core exposes per-junction signal timing through typed commands", () => {
    const make = (): SimulationCore => {
      const core = new SimulationCore({
        terrain: grid(14, 12),
        startingFunds: 2_000_000,
        seed: 5,
      });
      core.buildRoad(
        Array.from({ length: 14 }, (_, x) => ({ x, y: 6 })),
        "collector",
      );
      core.buildRoad(
        Array.from({ length: 12 }, (_, y) => ({ x: 7, y })),
        "collector",
      );
      return core;
    };
    const custom = {
      cycleTicks: 40,
      horizontalThroughTicks: 15,
      horizontalLeftTicks: 5,
      verticalThroughTicks: 15,
      verticalLeftTicks: 5,
      phaseOffsetTicks: 3,
    };
    const core = make();
    assert.deepEqual(core.setIntersectionControl(7, 6, "signal"), { ok: true });
    assert.deepEqual(core.signalTimingAt(7, 6), DEFAULT_SIGNAL_TIMING);

    assert.deepEqual(core.setIntersectionSignalTiming(7, 6, custom), {
      ok: true,
    });
    assert.deepEqual(core.signalTimingAt(7, 6), custom);

    const badSum = core.setIntersectionSignalTiming(7, 6, {
      ...custom,
      verticalLeftTicks: 4,
    });
    assert.equal(badSum.ok, false);
    assert.match(badSum.reason ?? "", /sum/);
    assert.deepEqual(
      core.signalTimingAt(7, 6),
      custom,
      "a rejected timing changes nothing",
    );
    const fractional = core.setIntersectionSignalTiming(7, 6, {
      ...custom,
      cycleTicks: 40.5,
    });
    assert.equal(fractional.ok, false);
    assert.match(fractional.reason ?? "", /safe integer/);
    assert.deepEqual(core.signalTimingAt(7, 6), custom);

    assert.equal(
      core.setIntersectionSignalTiming(3, 6, custom).ok,
      false,
      "mid-block road cell takes no timing",
    );
    assert.equal(core.signalTimingAt(3, 6), null);
    assert.equal(
      core.setIntersectionSignalTiming(7, 7, custom).ok,
      false,
      "two-leg junction takes no timing",
    );
    assert.equal(core.signalTimingAt(7, 7), null);
    assert.equal(
      core.setIntersectionSignalTiming(1, 1, custom).ok,
      false,
      "non-road cell takes no timing",
    );
    assert.equal(core.signalTimingAt(1, 1), null);

    // The legacy-shaped intersections restore must not wipe 3R timing.
    core.intersections.restore({});
    assert.deepEqual(core.signalTimingAt(7, 6), custom);

    assert.deepEqual(core.setIntersectionSignalTiming(7, 6, null), {
      ok: true,
    });
    assert.deepEqual(core.signalTimingAt(7, 6), DEFAULT_SIGNAL_TIMING);

    const a = make();
    const b = make();
    for (const twin of [a, b]) {
      assert.deepEqual(twin.setIntersectionControl(7, 6, "signal"), {
        ok: true,
      });
      assert.deepEqual(twin.setIntersectionSignalTiming(7, 6, custom), {
        ok: true,
      });
      twin.step(120);
    }
    assert.deepEqual(
      serializeCore(a),
      serializeCore(b),
      "twin seeded cores with the same timing stay identical",
    );
  });

  test("3R.6 live core curb regulation command reprices one segment and rejects invalid input", () => {
    const core = parkingModeShiftCore(1);
    const commercial = core.buildings
      .occupied()
      .filter((building) => building.zone === "commercial");
    assert.deepEqual(
      commercial.map((building) => building.x).sort((a, b) => a - b),
      [41, 44],
    );
    const office41 = commercial.find((building) => building.x === 41)!;
    const office44 = commercial.find((building) => building.x === 44)!;
    core.setParkingMeterRate(1); // syncs the managed inventory now, before any tick cadence would
    assert.equal(
      core.transportation3R.parking.destinationState(office41.id).pricePerTrip,
      3,
      "metered curb at rate 1 before the override",
    );
    assert.equal(
      core.curbRegulationOverrideAt(41, 6),
      null,
      "no override is set initially",
    );

    // Free curb on the segment in front of one office only: its destination
    // price drops through the existing parking model; the other office is
    // untouched, and a parked trip reserves the now-free curb spaces.
    assert.deepEqual(core.setCurbRegulationAt(41, 6, "none"), { ok: true });
    assert.equal(core.curbRegulationOverrideAt(41, 6), "none");
    assert.equal(
      core.transportation3R.parking.destinationState(office41.id).pricePerTrip,
      0,
      "free segment makes the trip end free",
    );
    assert.equal(
      core.transportation3R.parking.destinationState(office44.id).pricePerTrip,
      3,
      "the neighbouring segment keeps its derived price",
    );
    assert.equal(
      core.transportation3R.parking.reserve(office41.id, "trip:curb-test"),
      `inv:curb:${office41.id}`,
    );

    // Metered curb in front of a home reverses the outcome: free becomes priced.
    const home = core.buildings
      .occupied()
      .find((building) => building.zone === "residential" && building.x === 3)!;
    const homePriceBefore = core.transportation3R.parking.destinationState(
      home.id,
    ).pricePerTrip;
    assert.deepEqual(core.setCurbRegulationAt(3, 6, "metered"), { ok: true });
    assert.ok(
      core.transportation3R.parking.destinationState(home.id).pricePerTrip >
        homePriceBefore,
      `metered segment raises the home trip-end price above ${homePriceBefore}`,
    );

    // Rejections carry a reason and change nothing.
    const before = serializeCore(core);
    const unknownRegulation = core.setCurbRegulationAt(
      44,
      6,
      "sometimes" as never,
    );
    assert.equal(unknownRegulation.ok, false);
    assert.match(unknownRegulation.reason ?? "", /unknown curb regulation/);
    const nonRoad = core.setCurbRegulationAt(41, 5, "metered");
    assert.equal(nonRoad.ok, false, "a building cell is not a street segment");
    assert.match(nonRoad.reason ?? "", /not a road segment/);
    const offRoad = core.setCurbRegulationAt(1, 1, "metered");
    assert.equal(offRoad.ok, false);
    assert.match(offRoad.reason ?? "", /not a road segment/);
    assert.deepEqual(
      serializeCore(core),
      before,
      "rejected curb commands change nothing",
    );

    // Clearing restores the derived regulation and price.
    assert.deepEqual(core.setCurbRegulationAt(41, 6, null), { ok: true });
    assert.equal(core.curbRegulationOverrideAt(41, 6), null);
    assert.equal(
      core.transportation3R.parking.destinationState(office41.id).pricePerTrip,
      3,
    );

    // Arterial segments carry no curb parking, so they take no override.
    const arterial = new SimulationCore({
      terrain: grid(14, 12),
      startingFunds: 2_000_000,
      seed: 5,
    });
    assert.ok(
      arterial.buildRoad(
        Array.from({ length: 14 }, (_, x) => ({ x, y: 6 })),
        "arterial",
      ).ok,
    );
    const arterialResult = arterial.setCurbRegulationAt(7, 6, "metered");
    assert.equal(
      arterialResult.ok,
      false,
      "arterial segment takes no curb override",
    );
    assert.match(arterialResult.reason ?? "", /arterial/);
    assert.equal(arterial.curbRegulationOverrideAt(7, 6), null);

    // Twin seeded cores given the same override step identically.
    const a = parkingModeShiftCore(1);
    const b = parkingModeShiftCore(1);
    for (const twin of [a, b]) {
      assert.deepEqual(twin.setCurbRegulationAt(41, 6, "no-parking"), {
        ok: true,
      });
      twin.step(300);
    }
    assert.deepEqual(
      serializeCore(a),
      serializeCore(b),
      "twin seeded cores with the same curb override stay identical",
    );
  });

  test("3R.6 curb overrides are purged when their segment leaves the network", () => {
    const { runtime, graph, roads } = crossroads("local");
    assert.deepEqual(runtime.setCurbRegulationAt("n:5,5", "metered"), {
      ok: true,
    });
    assert.equal(runtime.curbRegulationOverrideAt("n:5,5"), "metered");
    assert.deepEqual(runtime.parking.snapshot().curbRegulationOverrides, [
      { segmentId: "5,5", regulation: "metered" },
    ]);

    assert.ok(roads.remove(5, 5));
    assert.ok(runtime.refreshNetwork(roads, graph));
    assert.equal(runtime.curbRegulationOverrideAt("n:5,5"), null);
    assert.equal(
      runtime.parking.snapshot().curbRegulationOverrides,
      undefined,
      "curb overrides must not keep a demolished segment",
    );

    // Through the live core, bulldozing the road settles the purge in the call.
    const core = new SimulationCore({
      terrain: grid(14, 12),
      startingFunds: 2_000_000,
      seed: 5,
    });
    assert.ok(
      core.buildRoad(
        Array.from({ length: 14 }, (_, x) => ({ x, y: 6 })),
        "collector",
      ).ok,
    );
    assert.deepEqual(core.setCurbRegulationAt(7, 6, "permit"), { ok: true });
    assert.equal(core.bulldozeAt(7, 6).kind, "road");
    assert.equal(
      core.curbRegulationOverrideAt(7, 6),
      null,
      "bulldozed segment loses its override",
    );
  });

  test("an equal-cost road swap between updateCosts calls replaces stale dynamic routing keys", () => {
    const roads = new RoadSystem(grid(7, 5));
    const treasury = new TreasurySystem(100_000);
    assert.equal(
      roads.placePath(
        [
          { x: 1, y: 2 },
          { x: 2, y: 2 },
          { x: 3, y: 2 },
        ],
        "local",
        treasury,
      ).ok,
      true,
    );
    const graph = new TransportationGraph();
    const runtime = new Transportation3RRuntime();
    runtime.refreshNetwork(roads, graph);
    runtime.updateCosts(graph, [], 10);
    const beforeKeys = Object.keys(
      runtime.dynamicRouting.snapshot().state.travelTimeTicksByCarriageway,
    ).sort();
    assert.ok(beforeKeys.length > 0);
    const routeBefore = runtime.findLegacyRoute(graph, "n:1,2", "n:3,2", {
      permissions: VEHICLE_PERMISSION.privateCar,
      destinationAccessible: true,
    });
    assert.ok(routeBefore);

    // Demolish the road and rebuild an identical one elsewhere, so carriageway
    // count and every cost value stay the same but carriageway ids change.
    for (const cell of [
      { x: 1, y: 2 },
      { x: 2, y: 2 },
      { x: 3, y: 2 },
    ])
      roads.remove(cell.x, cell.y);
    assert.equal(
      roads.placePath(
        [
          { x: 1, y: 1 },
          { x: 2, y: 1 },
          { x: 3, y: 1 },
        ],
        "local",
        treasury,
      ).ok,
      true,
    );
    assert.ok(runtime.refreshNetwork(roads, graph));
    runtime.updateCosts(graph, [], 10);

    const currentCarriagewayIds = new Set(
      runtime
        .networkSnapshot()
        .carriageways.map((carriageway) => carriageway.id),
    );
    const currentMovementIds = new Set(
      runtime.networkSnapshot().movements.map((movement) => movement.id),
    );
    const state = runtime.dynamicRouting.snapshot().state;
    for (const record of [
      state.travelTimeTicksByCarriageway,
      state.congestionPenaltyTicksByCarriageway,
      state.incidentPenaltyTicksByCarriageway,
    ]) {
      for (const key of Object.keys(record))
        assert.ok(
          currentCarriagewayIds.has(key),
          `dynamic routing key ${key} must exist in the rebuilt network`,
        );
    }
    for (const key of beforeKeys)
      assert.equal(
        currentCarriagewayIds.has(key),
        false,
        `removed carriageway ${key} must not survive the swap`,
      );
    assert.ok(
      state.blockedCarriagewayIds.every((id) => currentCarriagewayIds.has(id)),
    );
    assert.ok(
      state.blockedMovementIds.every((id) => currentMovementIds.has(id)),
    );

    const routeOptions = {
      permissions: VEHICLE_PERMISSION.privateCar,
      destinationAccessible: true,
    };
    const routeAfter = runtime.findLegacyRoute(
      graph,
      "n:1,1",
      "n:3,1",
      routeOptions,
    );
    assert.ok(routeAfter);
    assert.deepEqual(routeAfter.nodeIds, ["n:1,1", "n:2,1", "n:3,1"]);

    // An unchanged network must not rebuild routing state or change routes.
    const snapshotBeforeRepeat = runtime.dynamicRouting.snapshot();
    const epochBeforeRepeat = runtime.dynamicRouting.costEpoch;
    runtime.updateCosts(graph, [], 11);
    assert.equal(runtime.dynamicRouting.costEpoch, epochBeforeRepeat);
    assert.deepEqual(runtime.dynamicRouting.snapshot(), snapshotBeforeRepeat);
    assert.deepEqual(
      runtime.findLegacyRoute(graph, "n:1,1", "n:3,1", routeOptions),
      routeAfter,
    );
  });
}

// 3R kernel invariant: transportation-3r-consistent (live core only).
{
  type DeepMutable<T> = T extends readonly unknown[]
    ? DeepMutable<T[number]>[]
    : T extends object
      ? { -readonly [K in keyof T]: DeepMutable<T[K]> }
      : T;

  function flatCity(width = 40, height = 24): TerrainGrid {
    const cells: TerrainCell[] = Array.from({ length: width * height }, () => ({
      elevation: 0.5,
      water: false,
      buildable: true,
      biome: "grass",
    }));
    return new TerrainGrid(width, height, cells);
  }

  function transportationCity(): SimulationCore {
    const core = new SimulationCore({
      terrain: flatCity(),
      startingFunds: 2_000_000,
      seed: 77,
    });
    core.buildRoad(
      Array.from({ length: 40 }, (_, x) => ({ x, y: 12 })),
      "collector",
    );
    core.buildRoad(
      Array.from({ length: 24 }, (_, y) => ({ x: 18, y })),
      "arterial",
    );
    for (let x = 4; x <= 14; x++) core.paintZone([{ x, y: 11 }], "residential");
    for (let x = 20; x <= 27; x++) core.paintZone([{ x, y: 11 }], "commercial");
    for (let x = 28; x <= 36; x++) core.paintZone([{ x, y: 11 }], "industrial");
    for (const [x, y] of [
      [6, 13],
      [10, 13],
      [14, 13],
    ] as const)
      core.placeUtility("power", x, y);
    for (const [x, y] of [
      [19, 13],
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

  // Assembled only from Transportation3RRuntime public snapshot/read APIs.
  function consistencyInput(
    core: SimulationCore,
  ): Transportation3RConsistencyInput {
    return {
      tick: core.clock.tick,
      network: core.transportation3R.networkSnapshot(),
      intersections: core.transportation3R.intersections.snapshot(),
      dynamicRouting: core.transportation3R.dynamicRouting.snapshot(),
      parking: core.transportation3R.parking.snapshot(),
      incidents: core.transportation3R.incidents.snapshot(),
    };
  }

  let live:
    | { core: SimulationCore; input: Transportation3RConsistencyInput }
    | undefined;
  function operating(): {
    core: SimulationCore;
    input: Transportation3RConsistencyInput;
  } {
    live ??= (() => {
      const core = transportationCity();
      core.step(1200);
      return { core, input: consistencyInput(core) };
    })();
    return live;
  }

  function corruptedInput(): DeepMutable<Transportation3RConsistencyInput> {
    return structuredClone(
      operating().input,
    ) as DeepMutable<Transportation3RConsistencyInput>;
  }

  function ensureFacility(
    input: DeepMutable<Transportation3RConsistencyInput>,
  ) {
    if (input.parking.facilities.length === 0) {
      input.parking.facilities.push({
        id: "parking:clone",
        destinationId: "building:clone",
        capacity: 4,
        occupied: 1,
        legal: true,
        pricePerTrip: 1,
        baseSearchTicks: 6,
        curbRegulation: "none",
      });
    }
    return input.parking.facilities[0]!;
  }

  function ensureReservation(
    input: DeepMutable<Transportation3RConsistencyInput>,
  ) {
    const facility = ensureFacility(input);
    facility.capacity = Math.max(facility.capacity, facility.occupied + 1);
    facility.occupied += 1;
    const reservation: {
      vehicleId: string;
      facilityId: string;
      releaseTick?: number;
    } = {
      vehicleId: "trip:invariant-clone",
      facilityId: facility.id,
    };
    input.parking.reservations.push(reservation);
    return { facility, reservation };
  }

  function ensureIncident(
    input: DeepMutable<Transportation3RConsistencyInput>,
  ) {
    if (input.incidents.incidents.length === 0) {
      input.incidents.incidents.push({
        id: "incident:clone",
        kind: "crash",
        segmentId: input.network.segments[0]!.id,
        laneIds: [],
        startTick: 0,
        endTick: 100,
        capacityMultiplier: 0.5,
        traversalPenaltyTicks: 1,
        requiredResponse: "none",
      });
    }
    return input.incidents.incidents[0]!;
  }

  test("3R invariant: transportation-3r-consistent is registered on the live core only and passes while traffic operates", () => {
    const { core, input } = operating();
    const invariant = core.kernel.invariants
      .list()
      .find((item) => item.id === "transportation-3r-consistent");
    assert.ok(invariant, "live core registers the 3R transportation invariant");
    assert.equal(
      invariant.cadence.every,
      TRANSPORTATION_3R_INVARIANT_INTERVAL_TICKS,
    );
    assert.ok(
      invariant.cadence.every >= 100,
      "cadence is no tighter than the existing SimulationCoreBase invariant",
    );
    const legacy = new LegacySimulationCore({
      terrain: flatCity(24, 16),
      seed: 77,
    });
    assert.equal(
      legacy.kernel.invariants
        .list()
        .some((item) => item.id === "transportation-3r-consistent"),
      false,
      "the frozen V7 oracle has no 3R runtime state and no 3R invariant",
    );

    // The 1200 ticks above already ran the invariant at every due tick; assert the
    // snapshot it checked really exercised the network, parking and incidents.
    assert.ok(input.network.movements.length > 0, "turn movements exist");
    assert.ok(input.network.lanes.length > 0, "lanes exist");
    assert.ok(input.parking.facilities.length > 0, "parking facilities exist");
    assert.ok(
      input.parking.reservations.length > 0,
      "parking reservations exist",
    );
    assert.ok(input.incidents.incidents.length > 0, "incident history exists");
    assert.doesNotThrow(() => validateTransportation3R(input));
  });

  test("3R invariant check has no side effects: identical saves with and without it after 250 ticks", () => {
    const withInvariant = transportationCity();
    const withoutInvariant = transportationCity();
    assert.ok(
      withInvariant.kernel.invariants
        .list()
        .some((item) => item.id === "transportation-3r-consistent"),
    );
    const registry = withoutInvariant.kernel.invariants as unknown as {
      invariants: Map<string, unknown>;
    };
    assert.equal(
      registry.invariants.delete("transportation-3r-consistent"),
      true,
      "test removes only this invariant",
    );
    assert.equal(
      withoutInvariant.kernel.invariants
        .list()
        .some((item) => item.id === "transportation-3r-consistent"),
      false,
    );

    withInvariant.step(250);
    withoutInvariant.step(250);
    assert.equal(
      JSON.stringify(serializeCore(withInvariant)),
      JSON.stringify(serializeCore(withoutInvariant)),
    );
  });

  test("3R validator: corrupt signal timings are rejected and valid ones pass", () => {
    const timing = {
      cycleTicks: 40,
      horizontalThroughTicks: 15,
      horizontalLeftTicks: 5,
      verticalThroughTicks: 15,
      verticalLeftTicks: 5,
      phaseOffsetTicks: 3,
    };
    const withTiming = (
      mutate: (input: DeepMutable<Transportation3RConsistencyInput>) => void,
    ) => {
      const input = corruptedInput();
      const junctionId = input.network.junctions[0]!.id;
      input.intersections.signalTimings = [
        { junctionId, timing: { ...timing } },
      ];
      mutate(input);
      return input;
    };
    assert.doesNotThrow(() => validateTransportation3R(withTiming(() => {})));
    assert.throws(
      () =>
        validateTransportation3R(
          withTiming((input) => {
            input.intersections.signalTimings![0]!.junctionId = "j:missing";
          }),
        ),
      /signal timing references unknown junction: j:missing/,
    );
    assert.throws(
      () =>
        validateTransportation3R(
          withTiming((input) => {
            input.intersections.signalTimings!.push({
              ...input.intersections.signalTimings![0]!,
            });
          }),
        ),
      /duplicate signal timing/,
    );
    assert.throws(
      () =>
        validateTransportation3R(
          withTiming((input) => {
            input.intersections.signalTimings![0]!.timing.verticalLeftTicks = 4;
          }),
        ),
      /sum/,
    );
    assert.throws(
      () =>
        validateTransportation3R(
          withTiming((input) => {
            input.intersections.signalTimings![0]!.timing.phaseOffsetTicks = 40;
          }),
        ),
      /phaseOffsetTicks/,
    );
    assert.throws(
      () =>
        validateTransportation3R(
          withTiming((input) => {
            input.intersections.signalTimings![0]!.timing.cycleTicks = 40.5;
          }),
        ),
      /safe integer/,
    );
    for (const [label, value] of [
      ["null", null],
      ["object", {}],
      ["string", "soon"],
    ] as const) {
      assert.throws(
        () =>
          validateTransportation3R(
            withTiming((input) => {
              (input.intersections as unknown as Record<string, unknown>)[
                "signalTimings"
              ] = value;
            }),
          ),
        /signalTimings must be an array/,
        label,
      );
    }

    const core = transportationCity();
    assert.deepEqual(core.setIntersectionSignalTiming(18, 12, timing), {
      ok: true,
    });
    core.step(150);
    assert.doesNotThrow(() => validateTransportation3R(consistencyInput(core)));
  });

  test("old-style save with a dangling active incident loads and is ended on restore", () => {
    const core = transportationCity();
    core.step(20);
    const forged = structuredClone(
      serializeCore(core),
    ) as unknown as DeepMutable<ReturnType<typeof serializeCore>>;
    const currentTick = forged.transportation3R.incidents.currentTick;
    assert.ok(
      currentTick > 0,
      "incident snapshot tick is past the forged incident start",
    );
    forged.transportation3R.incidents.incidents.push({
      id: "crash:old-save",
      kind: "crash",
      segmentId: "s:legacy:0,0>99,99",
      laneIds: ["l:missing"],
      startTick: 0,
      endTick: currentTick + 100,
      capacityMultiplier: 0.5,
      traversalPenaltyTicks: 5,
      requiredResponse: "police",
    });
    const restored = hydrateCore(forged);
    const snapshot = restored.transportation3R.incidents.snapshot();
    const ended = snapshot.incidents.find(
      (incident) => incident.id === "crash:old-save",
    );
    assert.ok(ended, "dangling incident is kept as ended history, not dropped");
    assert.equal(ended.endTick, snapshot.currentTick);
    assert.equal(
      restored.transportation3R.incidents
        .active()
        .some((incident) => incident.id === "crash:old-save"),
      false,
    );
  });

  test("old-style save with a dangling future incident loads and the incident is removed on restore", () => {
    const core = transportationCity();
    core.step(20);
    const forged = structuredClone(
      serializeCore(core),
    ) as unknown as DeepMutable<ReturnType<typeof serializeCore>>;
    const currentTick = forged.transportation3R.incidents.currentTick;
    const futureStart = currentTick + 50;
    forged.transportation3R.incidents.incidents.push({
      id: "crash:future-missing-segment",
      kind: "crash",
      segmentId: "s:legacy:0,0>99,99",
      laneIds: [],
      startTick: futureStart,
      endTick: futureStart + 100,
      capacityMultiplier: 0.5,
      traversalPenaltyTicks: 5,
      requiredResponse: "police",
    });
    const validSegmentId =
      core.transportation3R.networkSnapshot().segments[0]!.id;
    forged.transportation3R.incidents.incidents.push({
      id: "crash:future-missing-lane",
      kind: "crash",
      segmentId: validSegmentId,
      laneIds: ["l:missing"],
      startTick: futureStart,
      endTick: futureStart + 100,
      capacityMultiplier: 0.5,
      traversalPenaltyTicks: 5,
      requiredResponse: "police",
    });
    const restored = hydrateCore(forged);
    const snapshot = restored.transportation3R.incidents.snapshot();
    assert.equal(
      snapshot.incidents.some(
        (incident) => incident.id === "crash:future-missing-segment",
      ),
      false,
      "future incident referencing a missing segment is removed on restore",
    );
    assert.equal(
      snapshot.incidents.some(
        (incident) => incident.id === "crash:future-missing-lane",
      ),
      false,
      "future incident referencing a missing lane is removed on restore",
    );

    // Advancing past the scheduled start tick must not resurrect either
    // incident as a dangling active incident that fails the invariant.
    restored.transportation3R.incidents.advance(futureStart + 10);
    assert.equal(
      restored.transportation3R.incidents
        .active()
        .some((incident) => incident.id.startsWith("crash:future-")),
      false,
    );
    assert.doesNotThrow(() =>
      validateTransportation3R({
        ...consistencyInput(restored),
        tick: futureStart + 10,
        incidents: restored.transportation3R.incidents.snapshot(),
      }),
    );
  });

  test("old-style save with a stale last stepped tick loads and is purged on restore", () => {
    const core = transportationCity();
    core.step(20);
    const forged = structuredClone(
      serializeCore(core),
    ) as unknown as DeepMutable<ReturnType<typeof serializeCore>>;
    forged.transportation3R.intersections.lastSteppedTicks.push({
      junctionId: "j:missing",
      tick: 0,
    });
    const restored = hydrateCore(forged);
    assert.equal(
      restored.transportation3R.intersections
        .snapshot()
        .lastSteppedTicks.some((entry) => entry.junctionId === "j:missing"),
      false,
    );
  });

  test("old-style save with stale dynamic routing keys loads and is pruned on restore", () => {
    const core = transportationCity();
    core.step(20);
    const forged = structuredClone(
      serializeCore(core),
    ) as unknown as DeepMutable<ReturnType<typeof serializeCore>>;
    forged.transportation3R.dynamicRouting.state.travelTimeTicksByCarriageway[
      "c:missing"
    ] = 1;
    forged.transportation3R.dynamicRouting.state.congestionPenaltyTicksByCarriageway[
      "c:missing"
    ] = 1;
    forged.transportation3R.dynamicRouting.state.blockedCarriagewayIds.push(
      "c:missing",
    );
    forged.transportation3R.dynamicRouting.state.blockedMovementIds.push(
      "m:missing",
    );
    const restored = hydrateCore(forged);
    const state = restored.transportation3R.dynamicRouting.snapshot().state;
    assert.equal(
      Object.hasOwn(state.travelTimeTicksByCarriageway, "c:missing"),
      false,
    );
    assert.equal(
      Object.hasOwn(state.congestionPenaltyTicksByCarriageway, "c:missing"),
      false,
    );
    assert.equal(state.blockedCarriagewayIds.includes("c:missing"), false);
    assert.equal(state.blockedMovementIds.includes("m:missing"), false);
  });

  test("3R validator: a duplicate lane id is rejected", () => {
    const input = corruptedInput();
    input.network.lanes.push({ ...input.network.lanes[0]! });
    assert.throws(
      () => validateTransportation3R(input),
      new RegExp(`duplicate lane id: ${input.network.lanes[0]!.id}`),
    );
  });

  test("3R validator: a lane referencing a missing carriageway is rejected", () => {
    const input = corruptedInput();
    const lane = input.network.lanes[0]!;
    const carriageway = input.network.carriageways.find(
      (item) => item.id === lane.carriagewayId,
    )!;
    lane.carriagewayId = "c:missing";
    carriageway.laneIds = carriageway.laneIds.filter((id) => id !== lane.id);
    assert.throws(
      () => validateTransportation3R(input),
      new RegExp(
        `transportation 3R lane ${lane.id} references invalid carriageway c:missing`,
      ),
    );
  });

  test("3R validator: a carriageway referencing a missing segment is rejected", () => {
    const input = corruptedInput();
    const carriageway = input.network.carriageways[0]!;
    const segment = input.network.segments.find(
      (item) => item.id === carriageway.segmentId,
    )!;
    carriageway.segmentId = "s:missing";
    segment.carriagewayIds = segment.carriagewayIds.filter(
      (id) => id !== carriageway.id,
    );
    assert.throws(
      () => validateTransportation3R(input),
      new RegExp(
        `transportation 3R carriageway ${carriageway.id} references missing segment s:missing`,
      ),
    );
  });

  test("3R validator: a segment referencing a missing junction is rejected", () => {
    const input = corruptedInput();
    const segment = input.network.segments[0]!;
    segment.startJunctionId = "j:missing";
    assert.throws(
      () => validateTransportation3R(input),
      new RegExp(
        `transportation 3R segment ${segment.id} references a missing junction: j:missing`,
      ),
    );
  });

  test("3R validator: a segment referencing a missing carriageway is rejected", () => {
    const input = corruptedInput();
    const segment = input.network.segments[0]!;
    segment.carriagewayIds.push("c:missing");
    assert.throws(
      () => validateTransportation3R(input),
      new RegExp(
        `transportation 3R segment ${segment.id} references invalid carriageway c:missing`,
      ),
    );
  });

  test("3R validator: a movement referencing a missing junction is rejected", () => {
    const input = corruptedInput();
    const movement = input.network.movements[0]!;
    movement.junctionId = "j:missing";
    assert.throws(
      () => validateTransportation3R(input),
      new RegExp(
        `transportation 3R movement ${movement.id} references missing junction j:missing`,
      ),
    );
  });

  test("3R validator: a movement lane on the wrong carriageway is rejected", () => {
    const input = corruptedInput();
    const movement = input.network.movements[0]!;
    const outgoing = input.network.carriageways.find(
      (item) => item.id === movement.toCarriagewayId,
    )!;
    movement.fromLaneIds = [outgoing.laneIds[0]!];
    assert.throws(
      () => validateTransportation3R(input),
      new RegExp(
        `transportation 3R movement ${movement.id} incoming lane ${outgoing.laneIds[0]} belongs to the wrong carriageway`,
      ),
    );
  });

  test("3R validator: a movement without outgoing lanes is rejected", () => {
    const input = corruptedInput();
    const movement = input.network.movements[0]!;
    movement.toLaneIds = [];
    assert.throws(
      () => validateTransportation3R(input),
      new RegExp(
        `transportation 3R movement ${movement.id} must reference incoming and outgoing lanes`,
      ),
    );
  });

  test("3R validator: a negative lane ordinal is rejected", () => {
    const input = corruptedInput();
    const lane = input.network.lanes[0]!;
    lane.ordinal = -1;
    assert.throws(
      () => validateTransportation3R(input),
      new RegExp(
        `transportation 3R lane ${lane.id} ordinal must be a non-negative safe integer`,
      ),
    );
  });

  test("3R validator: a fractional topology revision is rejected", () => {
    const input = corruptedInput();
    input.network.topologyRevision = 1.5;
    assert.throws(
      () => validateTransportation3R(input),
      /transportation 3R topologyRevision must be a non-negative safe integer/,
    );
  });

  test("3R validator: a signal control referencing a missing junction is rejected", () => {
    const input = corruptedInput();
    input.intersections.controls.push({
      junctionId: "j:missing",
      controlType: "signal",
    });
    assert.throws(
      () => validateTransportation3R(input),
      /transportation 3R signal control references unknown junction: j:missing/,
    );
  });

  test("3R validator: a queue referencing a missing movement is rejected", () => {
    const input = corruptedInput();
    input.intersections.queues.push({ movementId: "m:missing", entries: [] });
    assert.throws(
      () => validateTransportation3R(input),
      /transportation 3R queue references unknown movement: m:missing/,
    );
  });

  test("3R validator: one vehicle queued on two movements is rejected", () => {
    const input = corruptedInput();
    const [first, second] = input.network.movements;
    assert.ok(
      first && second,
      "operating city must have two movements to clone",
    );
    for (const movement of [first, second]) {
      input.intersections.queues.push({
        movementId: movement.id,
        entries: [
          {
            vehicleId: "vehicle:clone",
            travelerWeight: 1,
            queuedTick: 0,
            priority: "normal",
          },
        ],
      });
    }
    assert.throws(
      () => validateTransportation3R(input),
      /transportation 3R vehicle vehicle:clone is queued or released more than once/,
    );
  });

  test("3R validator: a negative service credit is rejected", () => {
    const input = corruptedInput();
    const credited = new Set(
      input.intersections.serviceCredits.map((credit) => credit.movementId),
    );
    const movement = input.network.movements.find(
      (item) => !credited.has(item.id),
    )!;
    input.intersections.serviceCredits.push({
      movementId: movement.id,
      credit: -1,
    });
    assert.throws(
      () => validateTransportation3R(input),
      new RegExp(
        `transportation 3R service credit for movement ${movement.id} must be finite and non-negative`,
      ),
    );
  });

  test("3R validator: a negative dynamic-routing cost epoch is rejected", () => {
    const input = corruptedInput();
    input.dynamicRouting.costEpoch = -1;
    assert.throws(
      () => validateTransportation3R(input),
      /transportation 3R dynamic routing costEpoch must be a non-negative safe integer/,
    );
  });

  test("3R validator: a negative dynamic-routing cost value is rejected", () => {
    const input = corruptedInput();
    const key = Object.keys(
      input.dynamicRouting.state.travelTimeTicksByCarriageway,
    )[0];
    assert.ok(key, "operating city must have dynamic-routing costs");
    input.dynamicRouting.state.travelTimeTicksByCarriageway[key] = -1;
    assert.throws(
      () => validateTransportation3R(input),
      new RegExp(
        `transportation 3R travelTimeTicksByCarriageway\\.${key} must be finite and non-negative`,
      ),
    );
  });

  test("3R validator: a duplicated blocked carriageway is rejected", () => {
    const input = corruptedInput();
    const carriagewayId = input.network.carriageways[0]!.id;
    input.dynamicRouting.state.blockedCarriagewayIds.push(
      carriagewayId,
      carriagewayId,
    );
    assert.throws(
      () => validateTransportation3R(input),
      /transportation 3R blockedCarriagewayIds contains duplicate references/,
    );
  });

  test("3R validator: parking occupied above capacity is rejected", () => {
    const input = corruptedInput();
    const facility = ensureFacility(input);
    facility.occupied = facility.capacity + 1;
    assert.throws(
      () => validateTransportation3R(input),
      new RegExp(
        `transportation 3R parking facility ${facility.id} occupied ${facility.occupied} exceeds capacity ${facility.capacity}`,
      ),
    );
  });

  test("3R validator: negative parking occupancy is rejected", () => {
    const input = corruptedInput();
    const facility = ensureFacility(input);
    facility.occupied = -1;
    assert.throws(
      () => validateTransportation3R(input),
      new RegExp(
        `transportation 3R parking facility ${facility.id} occupied must be a non-negative safe integer`,
      ),
    );
  });

  test("3R validator: a parking reservation referencing a missing facility is rejected", () => {
    const input = corruptedInput();
    input.parking.reservations.push({
      vehicleId: "trip:invariant-ghost",
      facilityId: "parking:missing",
    });
    assert.throws(
      () => validateTransportation3R(input),
      /transportation 3R parking reservation trip:invariant-ghost references unknown facility: parking:missing/,
    );
  });

  test("3R validator: parking reservations exceeding occupancy are rejected", () => {
    const input = corruptedInput();
    const { facility } = ensureReservation(input);
    facility.occupied = 0;
    assert.throws(
      () => validateTransportation3R(input),
      new RegExp(
        `transportation 3R parking facility ${facility.id} has more reservations than occupied spaces`,
      ),
    );
  });

  test("3R validator: a parking release tick at or before now is rejected", () => {
    const input = corruptedInput();
    const { reservation } = ensureReservation(input);
    reservation.releaseTick = input.tick;
    assert.throws(
      () => validateTransportation3R(input),
      /transportation 3R parking reservation trip:invariant-clone releaseTick must be after the current tick/,
    );
  });

  test("3R validator: an out-of-range parking meter rate is rejected", () => {
    const input = corruptedInput();
    input.parking.meterRateMultiplier = 9;
    assert.throws(
      () => validateTransportation3R(input),
      /transportation 3R parking meterRateMultiplier 9 must be within 0\.\.4/,
    );
  });

  test("3R validator: corrupt curb regulation overrides are rejected and valid ones pass", () => {
    const withOverrides = (
      mutate: (input: DeepMutable<Transportation3RConsistencyInput>) => void,
    ) => {
      const input = corruptedInput();
      const junction = input.network.junctions[0]!;
      input.parking.curbRegulationOverrides = [
        { segmentId: `${junction.x},${junction.y}`, regulation: "metered" },
      ];
      mutate(input);
      return input;
    };
    assert.doesNotThrow(() =>
      validateTransportation3R(withOverrides(() => {})),
    );
    assert.throws(
      () =>
        validateTransportation3R(
          withOverrides((input) => {
            input.parking.curbRegulationOverrides![0]!.segmentId = "999,999";
          }),
        ),
      /curb regulation override references unknown segment: 999,999/,
    );
    assert.throws(
      () =>
        validateTransportation3R(
          withOverrides((input) => {
            input.parking.curbRegulationOverrides!.push({
              ...input.parking.curbRegulationOverrides![0]!,
            });
          }),
        ),
      /duplicate curb regulation override for segment/,
    );
    assert.throws(
      () =>
        validateTransportation3R(
          withOverrides((input) => {
            (
              input.parking.curbRegulationOverrides![0] as {
                regulation: string;
              }
            ).regulation = "sometimes";
          }),
        ),
      /unknown curb regulation: sometimes/,
    );
    assert.throws(
      () =>
        validateTransportation3R(
          withOverrides((input) => {
            input.parking.curbRegulationOverrides = {
              segmentId: "5,5",
              regulation: "metered",
            } as never;
          }),
        ),
      /curbRegulationOverrides must be an array/,
    );
    assert.throws(
      () =>
        validateTransportation3R(
          withOverrides((input) => {
            input.parking.curbRegulationOverrides = [null] as never;
          }),
        ),
      /curb regulation override entry must be an object/,
    );
  });

  test("3R validator: an incident ending at its start tick is rejected", () => {
    const input = corruptedInput();
    const incident = ensureIncident(input);
    incident.endTick = incident.startTick;
    assert.throws(
      () => validateTransportation3R(input),
      new RegExp(
        `transportation 3R incident ${incident.id} endTick must be greater than startTick`,
      ),
    );
  });

  test("3R validator: an incident capacity multiplier above one is rejected", () => {
    const input = corruptedInput();
    const incident = ensureIncident(input);
    incident.capacityMultiplier = 1.5;
    assert.throws(
      () => validateTransportation3R(input),
      new RegExp(
        `transportation 3R incident ${incident.id} capacityMultiplier must be within 0\\.\\.1`,
      ),
    );
  });

  test("3R validator: duplicated incident lane references are rejected", () => {
    const input = corruptedInput();
    const incident = ensureIncident(input);
    incident.laneIds = ["lane:clone", "lane:clone"];
    assert.throws(
      () => validateTransportation3R(input),
      new RegExp(
        `transportation 3R incident ${incident.id} laneIds contains duplicate references`,
      ),
    );
  });

  test("3R validator: an active incident referencing a missing segment is rejected", () => {
    const input = corruptedInput();
    input.incidents.incidents.push({
      id: "incident:clone-active-missing-segment",
      kind: "crash",
      segmentId: "s:missing",
      laneIds: [],
      startTick: 0,
      endTick: input.tick + 100,
      capacityMultiplier: 0.5,
      traversalPenaltyTicks: 1,
      requiredResponse: "none",
    });
    assert.throws(
      () => validateTransportation3R(input),
      /transportation 3R active incident incident:clone-active-missing-segment references missing segment: s:missing/,
    );
  });

  test("3R validator: an active incident referencing a missing lane is rejected", () => {
    const input = corruptedInput();
    input.incidents.incidents.push({
      id: "incident:clone-active-missing-lane",
      kind: "crash",
      segmentId: input.network.segments[0]!.id,
      laneIds: ["l:missing"],
      startTick: 0,
      endTick: input.tick + 100,
      capacityMultiplier: 0.5,
      traversalPenaltyTicks: 1,
      requiredResponse: "none",
    });
    assert.throws(
      () => validateTransportation3R(input),
      /transportation 3R active incident incident:clone-active-missing-lane references missing lane: l:missing/,
    );
  });

  test("3R validator: an ended incident referencing a missing segment is kept as history", () => {
    const input = corruptedInput();
    input.incidents.incidents.push({
      id: "incident:clone-ended-missing-segment",
      kind: "crash",
      segmentId: "s:missing",
      laneIds: ["l:missing"],
      startTick: 0,
      endTick: 10,
      capacityMultiplier: 0.5,
      traversalPenaltyTicks: 1,
      requiredResponse: "none",
    });
    assert.doesNotThrow(() => validateTransportation3R(input));
  });

  test("3R validator: a last stepped tick referencing a missing junction is rejected", () => {
    const input = corruptedInput();
    input.intersections.lastSteppedTicks.push({
      junctionId: "j:missing",
      tick: input.tick,
    });
    assert.throws(
      () => validateTransportation3R(input),
      /transportation 3R last stepped tick references unknown junction: j:missing/,
    );
  });

  test("3R validator: a dynamic-routing cost key referencing a missing carriageway is rejected", () => {
    const input = corruptedInput();
    input.dynamicRouting.state.travelTimeTicksByCarriageway["c:missing"] = 1;
    assert.throws(
      () => validateTransportation3R(input),
      /transportation 3R travelTimeTicksByCarriageway\.c:missing references unknown carriageway/,
    );
  });

  test("3R validator: a blocked carriageway referencing a missing carriageway is rejected", () => {
    const input = corruptedInput();
    input.dynamicRouting.state.blockedCarriagewayIds.push("c:missing");
    assert.throws(
      () => validateTransportation3R(input),
      /transportation 3R blockedCarriagewayIds references unknown carriageway: c:missing/,
    );
  });

  test("3R validator: a blocked movement referencing a missing movement is rejected", () => {
    const input = corruptedInput();
    input.dynamicRouting.state.blockedMovementIds.push("m:missing");
    assert.throws(
      () => validateTransportation3R(input),
      /transportation 3R blockedMovementIds references unknown movement: m:missing/,
    );
  });
}

test("TRN-02 directional turn policy changes new private routes without blocking other modes or reverse traffic", () => {
  const terrain = new TerrainGrid(
    10,
    10,
    Array.from({ length: 100 }, () => ({
      elevation: 0.5,
      water: false,
      buildable: true,
      biome: "grass",
    })),
  );
  const core = new SimulationCore({ terrain, seed: 42, startingFunds: 100000 });
  core.buildRoad(
    [
      { x: 3, y: 5 },
      { x: 4, y: 5 },
      { x: 5, y: 5 },
      { x: 5, y: 4 },
      { x: 5, y: 3 },
    ],
    "local",
  );
  const route = (city: SimulationCore, permissions: number, back = false) =>
    city.transportation3R.findLegacyRoute(
      city.transportationGraph,
      back ? "n:5,3" : "n:3,5",
      back ? "n:3,5" : "n:5,3",
      { permissions, destinationAccessible: true },
    );
  assert.ok(route(core, VEHICLE_PERMISSION.privateCar));
  const [turn] = core.privateCarLeftTurnsAt(5, 5);
  assert.ok(turn);
  assert.deepEqual([turn.from, turn.to], ["west", "north"]);
  const startBalance = core.treasury.balance;
  assert.equal(core.setPrivateCarLeftTurnAt(1, 1, turn.id, true).ok, false);
  const control = core.transportation3R.intersections;
  control.enqueue(turn.id, {
    vehicleId: "fixture-inflight",
    queuedTick: 0,
    travelerWeight: 3,
    priority: "normal",
  });
  const queued = control.snapshot();
  assert.equal(core.setPrivateCarLeftTurnAt(5, 5, turn.id, true).ok, true);
  assert.deepEqual(
    control.snapshot(),
    queued,
    "already queued travelers are not discarded or reclassified",
  );
  control.removeVehicle("fixture-inflight");

  assert.equal(route(core, VEHICLE_PERMISSION.privateCar), null);
  assert.ok(route(core, VEHICLE_PERMISSION.bicycle));
  assert.ok(route(core, VEHICLE_PERMISSION.privateCar, true));
  assert.equal(core.treasury.balance, startBalance);
  const saved = serializeCore(core);
  assert.equal(saved.saveVersion, 34);
  const restored = hydrateCore(structuredClone(saved));
  assert.deepEqual(serializeCore(restored), saved);
  assert.equal(route(restored, VEHICLE_PERMISSION.privateCar), null);
  assert.notEqual(
    core.transportation3R.intersections.movementPermission(
      turn.id,
      core.clock.tick,
    ),
    "prohibited",
  );
  const previous = hydrateCore({
    ...serializeCoreV31(core),
    privateCarLeftTurnBans: ["injected"],
  });
  assert.deepEqual(previous.transportation3R.privateCarLeftTurnSnapshot(), []);
  assert.ok(route(previous, VEHICLE_PERMISSION.privateCar));
  core.step(12);
  restored.step(12);
  assert.deepEqual(serializeCore(core), serializeCore(restored));
  const checkpoint = captureAuthoritativeTransactionCheckpoint(core);
  assert.equal(core.bulldozeAt(5, 4).ok, true);
  assert.deepEqual(core.transportation3R.privateCarLeftTurnSnapshot(), []);
  core.buildRoad([{ x: 5, y: 4 }], "local");
  assert.ok(
    route(core, VEHICLE_PERMISSION.privateCar),
    "rebuilding does not revive a removed turn restriction",
  );
  restoreAuthoritativeTransactionCheckpoint(core, checkpoint);
  assert.equal(
    route(core, VEHICLE_PERMISSION.privateCar),
    null,
    "rollback restores the restriction and its topology",
  );

  assert.throws(
    () => hydrateCore({ ...saved, privateCarLeftTurnBans: [turn.id, turn.id] }),
    /turn restriction/i,
  );
  assert.throws(
    () => hydrateCore({ ...saved, privateCarLeftTurnBans: ["missing"] }),
    /turn restriction/i,
  );
  assert.equal(core.setPrivateCarLeftTurnAt(5, 5, turn.id, false).ok, true);
  assert.ok(route(core, VEHICLE_PERMISSION.privateCar));
});

test("TRN-06 partial work zones affect live routing and capacity, expire and survive save", () => {
  const terrain = new TerrainGrid(
    8,
    8,
    Array.from({ length: 64 }, () => ({
      elevation: 0.5,
      water: false,
      buildable: true,
      biome: "grass" as const,
    })),
  );
  const core = new SimulationCore({ terrain, seed: 42, startingFunds: 100000 });
  assert.ok(
    core.buildRoad(
      [
        { x: 2, y: 3 },
        { x: 3, y: 3 },
        { x: 4, y: 3 },
      ],
      "local",
    ).ok,
  );
  assert.ok(
    core.buildRoad(
      [
        { x: 2, y: 3 },
        { x: 2, y: 4 },
        { x: 3, y: 4 },
        { x: 4, y: 4 },
        { x: 4, y: 3 },
      ],
      "local",
    ).ok,
  );
  const route = (city: SimulationCore, destination = "n:4,3") =>
    city.transportation3R.findLegacyRoute(
      city.transportationGraph,
      "n:2,3",
      destination,
      {
        permissions: VEHICLE_PERMISSION.privateCar,
        destinationAccessible: true,
      },
    );
  const initialRoute = route(core);
  assert.ok(initialRoute);
  const alternativeBaseline = route(core, "n:4,4");
  assert.ok(alternativeBaseline);
  assert.ok(alternativeBaseline.edgeIds.includes(initialRoute.edgeIds[0]!));
  const link = core
    .roadWorksAt(2, 3)
    .find((entry) => entry.x === 3 && entry.y === 3);
  assert.ok(link);
  const before = serializeCore(core);
  assert.equal(core.setRoadWorksAt(7, 7, link.segmentId, 20).ok, false);
  assert.equal(core.setRoadWorksAt(2, 3, link.segmentId, 0).ok, false);
  assert.equal(core.setRoadWorksAt(2, 3, link.segmentId, 121).ok, false);
  assert.deepEqual(serializeCore(core), before);
  const epoch = core.transportation3R.dynamicRouting.costEpoch;
  assert.equal(core.setRoadWorksAt(2, 3, link.segmentId, 20).ok, true);
  assert.ok(core.transportation3R.dynamicRouting.costEpoch > epoch);
  const capacity = core.transportation3R.incidentCapacityMultipliers();
  assert.deepEqual(Object.keys(capacity), [link.segmentId]);
  assert.equal(capacity[link.segmentId], 0.6);
  assert.equal(core.transportation3R.incidentCapacityMultipliers(), capacity);
  const work = core
    .roadWorksAt(3, 3)
    .find((entry) => entry.segmentId === link.segmentId);
  assert.equal(work?.endTick, 20);
  const activeRoute = route(core);
  assert.ok(activeRoute, "partial works never isolate a road");
  assert.ok(
    Math.abs(activeRoute.totalCost - initialRoute.totalCost - 8) < 1e-9,
  );
  const alternative = route(core, "n:4,4");
  assert.ok(alternative);
  assert.ok(
    !alternative.edgeIds.includes(initialRoute.edgeIds[0]!),
    "an equally short detour bypasses the work zone",
  );
  const saved = serializeCore(core);
  assert.equal(saved.saveVersion, 34);
  assert.equal(saved.treasury.balance, before.treasury.balance);
  assert.deepEqual(
    saved.transportation3R.intersections,
    before.transportation3R.intersections,
  );

  assert.equal(core.setRoadWorksAt(2, 3, link.segmentId, 40).ok, false);
  assert.deepEqual(serializeCore(core), saved);
  const restored = hydrateCore(structuredClone(saved));
  assert.deepEqual(serializeCore(restored), saved);
  assert.deepEqual(route(restored), activeRoute);
  core.step(20);
  restored.step(20);
  assert.deepEqual(serializeCore(core), serializeCore(restored));
  assert.deepEqual(route(core)?.edgeIds, initialRoute.edgeIds);
  assert.equal(
    core.roadWorksAt(2, 3).find((entry) => entry.segmentId === link.segmentId)
      ?.endTick,
    null,
  );
  assert.equal(
    core.transportation3R.incidentCapacityMultipliers()[link.segmentId],
    undefined,
  );
  assert.equal(core.setRoadWorksAt(2, 3, link.segmentId, 20).ok, true);
  const checkpoint = captureAuthoritativeTransactionCheckpoint(core);
  assert.equal(core.setRoadWorksAt(2, 3, link.segmentId, null).ok, true);
  assert.equal(
    core.transportation3R.incidentCapacityMultipliers()[link.segmentId],
    undefined,
  );
  restoreAuthoritativeTransactionCheckpoint(core, checkpoint);
  assert.equal(
    core.transportation3R.incidentCapacityMultipliers()[link.segmentId],
    0.6,
  );
  assert.equal(core.bulldozeAt(3, 3).ok, true);
  assert.equal(
    core.roadWorksAt(2, 3).some((entry) => entry.segmentId === link.segmentId),
    false,
  );
  assert.ok(core.buildRoad([{ x: 3, y: 3 }], "local").ok);
  assert.equal(
    core.roadWorksAt(2, 3).find((entry) => entry.segmentId === link.segmentId)
      ?.endTick,
    null,
  );
});

test("TRN-06 work zones reject overflow, reuse expired slots, and prune history", () => {
  const terrain = new TerrainGrid(
    13,
    5,
    Array.from({ length: 65 }, () => ({
      elevation: 0.5,
      water: false,
      buildable: true,
      biome: "grass" as const,
    })),
  );
  const core = new SimulationCore({ terrain, seed: 43, startingFunds: 100000 });
  assert.ok(
    core.buildRoad(
      Array.from({ length: 11 }, (_, i) => ({ x: i + 1, y: 2 })),
      "local",
    ).ok,
  );
  const starts = Array.from({ length: 9 }, (_, i) => {
    const x = i + 1;
    const link = core.roadWorksAt(x, 2).find((row) => row.x === x + 1);
    assert.ok(link);
    return { x, id: link.segmentId };
  });
  for (const { x, id } of starts.slice(0, 8))
    assert.equal(core.setRoadWorksAt(x, 2, id, 10).ok, true);
  const ninth = starts[8]!;
  const full = serializeCore(core);
  assert.equal(core.setRoadWorksAt(ninth.x, 2, ninth.id, 10).ok, false);
  assert.deepEqual(serializeCore(core), full);
  core.step(10);
  assert.equal(core.setRoadWorksAt(ninth.x, 2, ninth.id, 10).ok, true);
  assert.equal(core.transportation3R.incidents.prune(21), 9);
  assert.deepEqual(core.transportation3R.incidents.snapshot().incidents, []);
});

test("TRN-06 existing queued traffic drains at 60 percent of the original approach rate", () => {
  const terrain = new TerrainGrid(
    7,
    7,
    Array.from({ length: 49 }, () => ({
      elevation: 0.5,
      water: false,
      buildable: true,
      biome: "grass" as const,
    })),
  );
  const core = new SimulationCore({ terrain, seed: 39, startingFunds: 100000 });
  assert.ok(
    core.buildRoad(
      [
        { x: 2, y: 3 },
        { x: 3, y: 3 },
        { x: 4, y: 3 },
      ],
      "local",
    ).ok,
  );
  const baseline = hydrateCore(serializeCore(core));
  const link = core.roadWorksAt(2, 3).find((row) => row.x === 3 && row.y === 3);
  assert.ok(link);
  const weight = 1_000;
  const initial = ({ transportation3R: runtime }: SimulationCore) => {
    const movement = runtime.movementIdForLegacyTurn(
      "n:3,3",
      "e:n:2,3>n:3,3",
      "e:n:3,3>n:4,3",
    );
    const junction = runtime.junctionIdForLegacyNode("n:3,3");
    assert.ok(movement && junction);
    runtime.intersections.enqueue(movement, {
      vehicleId: "fixture:queued",
      queuedTick: 0,
      travelerWeight: weight,
    });
    return { runtime, movement, junction };
  };
  const normal = initial(baseline);
  const restricted = initial(core);
  const queued = restricted.runtime.intersections.snapshot();
  assert.equal(core.setRoadWorksAt(2, 3, link.segmentId, 30).ok, true);
  assert.deepEqual(restricted.runtime.intersections.snapshot(), queued);
  const drain = (
    fixture: ReturnType<typeof initial>,
    city: SimulationCore,
  ): number => {
    city.intersections.stepNode(city.transportationGraph, "n:3,3", 1);
    const queue = fixture.runtime.intersections
      .snapshot()
      .queues.find((row) => row.movementId === fixture.movement);
    assert.ok(queue);
    assert.equal(queue.entries.length, 1);
    assert.equal(queue.entries[0]?.vehicleId, "fixture:queued");
    return weight - queue.entries[0]!.travelerWeight;
  };
  const normalRate = drain(normal, baseline),
    restrictedRate = drain(restricted, core);
  assert.ok(normalRate > 0 && restrictedRate > 0);
  assert.ok(Math.abs(restrictedRate - normalRate * 0.6) < 1e-9);
});

test("TRN-06 closure preview reads alternate paths without changing the city", () => {
  const terrain = new TerrainGrid(
    8,
    8,
    Array.from({ length: 64 }, () => ({
      elevation: 0.5,
      water: false,
      buildable: true,
      biome: "grass" as const,
    })),
  );
  const core = new SimulationCore({ terrain, seed: 42, startingFunds: 100000 });
  const road = (cells: readonly (readonly [number, number])[]) =>
    assert.ok(
      core.buildRoad(
        cells.map(([x, y]) => ({ x, y })),
        "local",
      ).ok,
    );
  road([
    [2, 3],
    [3, 3],
    [4, 3],
  ]);
  const link = core
    .roadWorksAt(2, 3)
    .find((item) => item.x === 3 && item.y === 3);
  assert.ok(link);
  const before = serializeCore(core);
  assert.deepEqual(
    core
      .previewRoadClosureAt(2, 3, link.segmentId)
      ?.directions.map((d) => d.status),
    ["no-alternate", "no-alternate"],
  );
  assert.deepEqual(serializeCore(core), before);
  assert.equal(core.previewRoadClosureAt(7, 7, link.segmentId), null);
  road([
    [2, 3],
    [2, 4],
    [3, 4],
    [4, 4],
    [4, 3],
  ]);
  const loop = serializeCore(core);
  // Roads connect all touching cardinal tiles, including the middle rung
  // (3,4) ↔ (3,3), which is not part of the originally painted loop path.
  const detour = ["n:2,3", "n:2,4", "n:3,4", "n:3,3"];
  for (const [from, to] of detour
    .slice(0, -1)
    .map((id, i) => [id, detour[i + 1]!] as const)) {
    const edge = core.transportationGraph
      .outgoingEdges(from)
      .find((candidate) => candidate.to === to);
    const reverse = core.transportationGraph
      .outgoingEdges(to)
      .find((candidate) => candidate.to === from);
    assert.ok(
      edge && reverse,
      "each of the three hops exists in both directions",
    );
    assert.notEqual(
      core.transportation3R.segmentIdForLegacyEdge(edge.id),
      link.segmentId,
    );
    assert.notEqual(
      core.transportation3R.segmentIdForLegacyEdge(reverse.id),
      link.segmentId,
    );
  }
  assert.deepEqual(
    core
      .previewRoadClosureAt(2, 3, link.segmentId)
      ?.directions.map((d) => [d.status, d.hops]),
    [
      ["alternate", 3],
      ["alternate", 3],
    ],
  );
  assert.deepEqual(serializeCore(core), loop);
});
