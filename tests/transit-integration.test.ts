import assert from "node:assert/strict";
import { performance } from "node:perf_hooks";
import test, { describe } from "node:test";
import { type TransitMode } from "../src/data/transit.ts";
import {
  mapTransitOverlay,
  type TransitOverlayMode,
} from "../src/rendering/TransitOverlayLayer.ts";
import { locateTransitVehicle } from "../src/rendering/TransitVehicleRenderer.ts";
import { type Building } from "../src/simulation/buildings/BuildingSystem.ts";
import { SimulationCore } from "../src/simulation/core/SimulationCore.ts";
import { DemandSystem } from "../src/simulation/demand/DemandSystem.ts";
import { EconomySystem } from "../src/simulation/economy/EconomySystem.ts";
import {
  type MobilityPersonTrip,
  MobilityScheduler,
  type MobilitySnapshot,
} from "../src/simulation/mobility/MobilityScheduler.ts";
import { ModeChoiceSystem } from "../src/simulation/mobility/ModeChoiceSystem.ts";
import { PersonTripSystem } from "../src/simulation/mobility/PersonTripSystem.ts";
import { PathfindingSystem } from "../src/simulation/traffic/PathfindingSystem.ts";
import { TrafficSystem } from "../src/simulation/traffic/TrafficSystem.ts";
import { TransportationGraph } from "../src/simulation/traffic/TransportationGraph.ts";
import { TripGenerationSystem } from "../src/simulation/traffic/TripGenerationSystem.ts";
import {
  type JourneyPlan,
  JourneyPlanner,
} from "../src/simulation/transit/JourneyPlanner.ts";
import { MultimodalRoutingGraph } from "../src/simulation/transit/MultimodalRoutingGraph.ts";
import {
  PassengerQueueSystem,
  type TransitPassengerCohort,
} from "../src/simulation/transit/PassengerQueueSystem.ts";
import { TransitNetworkSystem } from "../src/simulation/transit/TransitNetworkSystem.ts";
import {
  CONTRACT_DEPOT_ID,
  TransitFleetSystem,
  TransitOperationsSystem,
} from "../src/simulation/transit/TransitOperationsSystem.ts";
import {
  hydrateCore,
  serializeCore,
  serializeCoreV11,
} from "../src/save/save.ts";
import { TransitVehicleSystem } from "../src/simulation/transit/TransitVehicleSystem.ts";
import { TreasurySystem } from "../src/simulation/treasury/TreasurySystem.ts";
import { collectHudMetrics } from "../src/ui/Hud.ts";
import {
  inspectCell,
  inspectTransitLine,
  inspectTransitVehicle,
} from "../src/ui/Inspector.ts";
import { ToolController } from "../src/ui/ToolController.ts";
import {
  collectTransitPanelState,
  TransitPanelController,
} from "../src/ui/TransitPanel.ts";
import { RoadSystem } from "../src/world/roads/RoadSystem.ts";
import {
  type TerrainCell,
  TerrainGrid,
} from "../src/world/terrain/TerrainGrid.ts";

describe("phase5-headless", () => {
  function flatTerrain(width = 18, height = 6): TerrainGrid {
    const cells: TerrainCell[] = Array.from({ length: width * height }, () => ({
      elevation: 0.5,
      water: false,
      buildable: true,
      biome: "grass" as const,
    }));
    return new TerrainGrid(width, height, cells);
  }

  type Corridor = Readonly<{
    graph: TransportationGraph;
    transit: TransitNetworkSystem;
    pathfinding: PathfindingSystem;
    lineId: string | null;
    startNodeId: string;
    endNodeId: string;
  }>;

  function corridor(
    options: Readonly<{
      mode?: TransitMode;
      headway?: number;
      fare?: number;
      enabled?: boolean;
    }> = {},
  ): Corridor {
    const terrain = flatTerrain();
    const roads = new RoadSystem(terrain);
    const treasury = new TreasurySystem(2_000_000);
    assert.equal(
      roads.placePath(
        Array.from({ length: 14 }, (_, i) => ({ x: i + 2, y: 3 })),
        "local",
        treasury,
      ).ok,
      true,
    );
    const graph = new TransportationGraph();
    graph.rebuildIfNeeded(roads);
    const transit = new TransitNetworkSystem(terrain, roads);
    const mode = options.mode;
    let lineId: string | null = null;
    if (mode) {
      const type = mode === "metro" ? "metro_station" : "surface_stop";
      const a = transit.placeStop(type, 3, 2, treasury).id!;
      const b = transit.placeStop(type, 14, 2, treasury).id!;
      lineId = transit.createLine(mode, `${mode}-corridor`);
      assert.equal(transit.setLineStops(lineId, [a, b]).ok, true);
      transit.setHeadway(lineId, options.headway ?? 20);
      transit.setFare(lineId, options.fare ?? 0);
      transit.setEnabled(lineId, options.enabled ?? true);
    }
    return {
      graph,
      transit,
      pathfinding: new PathfindingSystem(),
      lineId,
      startNodeId: "n:3,3",
      endNodeId: "n:14,3",
    };
  }

  function trip(index: number, tick: number, weight = 20): MobilityPersonTrip {
    return Object.freeze({
      id: `phase5-person:${index}`,
      sourceTripId: `phase5-road:${index}`,
      originBuildingId: "origin",
      destinationBuildingId: "destination",
      originRoadNodeId: "n:3,3",
      destinationRoadNodeId: "n:14,3",
      departureTick: tick,
      travelerWeight: weight,
      purpose: "commute",
    });
  }

  function runCorridor(
    scenario: Corridor,
    options: Readonly<{
      ticks: number;
      roadMultiplier: number;
      demandEvery?: number;
      demandWeight?: number;
      fleetLimit?: number;
    }>,
  ): Readonly<{
    snapshot: MobilitySnapshot;
    carWeight: number;
    waitingWeight: number;
    scheduler: MobilityScheduler;
  }> {
    const scheduler = new MobilityScheduler();
    if (scenario.lineId && options.fleetLimit !== undefined)
      scheduler.operations.setFleetLimit(scenario.lineId, options.fleetLimit);
    let carWeight = 0;
    let nextTrip = 1;
    for (let tick = 0; tick <= options.ticks; tick++) {
      const demandEvery = options.demandEvery ?? 100;
      scheduler.tick({
        tick,
        roadGraph: scenario.graph,
        transit: scenario.transit,
        pathfinding: scenario.pathfinding,
        roadTravelTime: (edge) => edge.freeFlowTicks * options.roadMultiplier,
        costEpoch: 0,
        generateTrips: () =>
          tick > 0 && tick % demandEvery === 0
            ? [trip(nextTrip++, tick, options.demandWeight ?? 20)]
            : [],
        submitCarTrip: (_personTrip, weight) => {
          carWeight += weight;
        },
      });
    }
    return Object.freeze({
      snapshot: scheduler.snapshot(),
      carWeight,
      waitingWeight: scheduler.passengers.totalWaitingWeight(),
      scheduler,
    });
  }

  test("strong transit lowers weighted car traffic and improves person accessibility while poor transit does not falsely win", () => {
    const carOnly = runCorridor(corridor(), { ticks: 600, roadMultiplier: 4 });
    const strong = runCorridor(
      corridor({ mode: "brt", headway: 20, fare: 0 }),
      { ticks: 600, roadMultiplier: 4, fleetLimit: 12 },
    );
    const poor = runCorridor(
      corridor({ mode: "bus", headway: 600, fare: 20 }),
      { ticks: 600, roadMultiplier: 1, fleetLimit: 1 },
    );

    assert.ok(
      strong.carWeight < carOnly.carWeight,
      `${strong.carWeight} should be below ${carOnly.carWeight}`,
    );
    assert.ok(
      strong.snapshot.personAccessibility >
        carOnly.snapshot.personAccessibility,
      `${strong.snapshot.personAccessibility} should exceed ${carOnly.snapshot.personAccessibility}`,
    );
    assert.ok(strong.snapshot.transitModeShare > 0.5);
    assert.equal(poor.snapshot.carModeShare, 1);
    assert.equal(poor.snapshot.transitModeShare, 0);
    console.log(
      "PHASE5_COMPARISON",
      JSON.stringify({
        carOnly: {
          carWeight: carOnly.carWeight,
          accessibility: carOnly.snapshot.personAccessibility,
        },
        strong: {
          carWeight: strong.carWeight,
          accessibility: strong.snapshot.personAccessibility,
          transitShare: strong.snapshot.transitModeShare,
        },
        poor: {
          carWeight: poor.carWeight,
          accessibility: poor.snapshot.personAccessibility,
          transitShare: poor.snapshot.transitModeShare,
        },
      }),
    );
  });

  test("capacity reduction creates queues, raises experienced wait, and lowers transit attractiveness", () => {
    const highCapacity = runCorridor(
      corridor({ mode: "brt", headway: 20, fare: 0 }),
      {
        ticks: 1_000,
        roadMultiplier: 4,
        demandEvery: 20,
        demandWeight: 100,
        fleetLimit: 24,
      },
    );
    const lowCapacity = runCorridor(
      corridor({ mode: "brt", headway: 20, fare: 0 }),
      {
        ticks: 1_000,
        roadMultiplier: 4,
        demandEvery: 20,
        demandWeight: 100,
        fleetLimit: 1,
      },
    );

    assert.ok(
      lowCapacity.waitingWeight > highCapacity.waitingWeight,
      `${lowCapacity.waitingWeight} should exceed ${highCapacity.waitingWeight}`,
    );
    assert.ok(
      lowCapacity.snapshot.meanWaitTicks > highCapacity.snapshot.meanWaitTicks,
      `${lowCapacity.snapshot.meanWaitTicks} should exceed ${highCapacity.snapshot.meanWaitTicks}`,
    );
    assert.ok(
      lowCapacity.snapshot.transitModeShare <
        highCapacity.snapshot.transitModeShare,
      `${lowCapacity.snapshot.transitModeShare} should be below ${highCapacity.snapshot.transitModeShare}`,
    );
    assert.ok(
      lowCapacity.snapshot.personAccessibility <
        highCapacity.snapshot.personAccessibility,
      `${lowCapacity.snapshot.personAccessibility} should be below ${highCapacity.snapshot.personAccessibility}`,
    );
    console.log(
      "PHASE5_CAPACITY",
      JSON.stringify({
        high: {
          waiting: highCapacity.waitingWeight,
          wait: highCapacity.snapshot.meanWaitTicks,
          share: highCapacity.snapshot.transitModeShare,
          access: highCapacity.snapshot.personAccessibility,
        },
        low: {
          waiting: lowCapacity.waitingWeight,
          wait: lowCapacity.snapshot.meanWaitTicks,
          share: lowCapacity.snapshot.transitModeShare,
          access: lowCapacity.snapshot.personAccessibility,
        },
      }),
    );
  });

  test("10,000 stable mixed-mode journey plans reuse the cache above 95%", () => {
    const scenario = corridor({ mode: "brt", headway: 20, fare: 0 });
    const scheduler = new MobilityScheduler();
    scheduler.tick({
      tick: 0,
      roadGraph: scenario.graph,
      transit: scenario.transit,
      pathfinding: scenario.pathfinding,
      roadTravelTime: (edge) => edge.freeFlowTicks * 2,
      costEpoch: 0,
      generateTrips: () => [],
      submitCarTrip: () => {},
    });
    const before = performance.now();
    for (let i = 0; i < 10_000; i++) {
      const plan = scheduler.journeyPlanner.plan(
        scheduler.multimodalGraph,
        scenario.startNodeId,
        scenario.endNodeId,
        {
          mode: i % 2 === 0 ? "transit" : "car",
          transferPenaltyTicks: 20,
          fareWeightTicksPerCurrency: 4,
          costKey: "phase5-stable",
        },
      );
      assert.ok(plan);
    }
    const elapsedMs = performance.now() - before;
    const diagnostics = scheduler.journeyPlanner.diagnostics;
    const hitRatio = diagnostics.cacheHits / Math.max(1, diagnostics.requests);
    assert.ok(hitRatio > 0.95, `cache hit ratio ${hitRatio}`);
    assert.ok(Number.isFinite(elapsedMs));
    console.log(
      "PHASE5_JOURNEY_BENCHMARK",
      JSON.stringify({
        elapsedMs: Number(elapsedMs.toFixed(2)),
        requests: diagnostics.requests,
        hits: diagnostics.cacheHits,
        hitRatio,
      }),
    );
  });

  test("5,000 active-transit ticks remain finite with real vehicles, queues, and mode choice", () => {
    const scenario = corridor({ mode: "brt", headway: 30, fare: 1 });
    const before = performance.now();
    const result = runCorridor(scenario, {
      ticks: 5_000,
      roadMultiplier: 3,
      demandEvery: 100,
      demandWeight: 30,
      fleetLimit: 8,
    });
    const elapsedMs = performance.now() - before;
    assert.ok(Number.isFinite(elapsedMs));
    assert.ok(Number.isFinite(result.snapshot.personAccessibility));
    assert.ok(Number.isFinite(result.snapshot.meanWaitTicks));
    assert.ok(scenario.lineId);
    assert.ok(
      result.scheduler.operations.snapshotLineWithVehicles(
        scenario.lineId!,
        result.scheduler.vehicles,
      ).dispatchedRuns > 0,
    );
    assert.ok(result.scheduler.vehicles.activeCount() > 0);
    console.log(
      "PHASE5_TICK_BENCHMARK",
      JSON.stringify({
        elapsedMs: Number(elapsedMs.toFixed(2)),
        msPer1000Ticks: Number((elapsedMs / 5).toFixed(2)),
        activeTransitVehicles: result.scheduler.vehicles.activeCount(),
        waitingWeight: result.waitingWeight,
        transitShare: result.snapshot.transitModeShare,
        accessibility: result.snapshot.personAccessibility,
      }),
    );
  });
});

describe("transit-integration", () => {
  function scenario(
    headway = 20,
    fare = 0,
    mode: "bus" | "brt" | "tram" | "metro" = "bus",
  ) {
    const terrain = TerrainGrid.generate(16, 5, 2),
      roads = new RoadSystem(terrain),
      treasury = new TreasurySystem(1e6);
    roads.placePath(
      Array.from({ length: 14 }, (_, i) => ({ x: i + 1, y: 2 })),
      "local",
      treasury,
    );
    const graph = new TransportationGraph();
    graph.rebuildIfNeeded(roads);
    const transit = new TransitNetworkSystem(terrain, roads);
    const stopType = mode === "metro" ? "metro_station" : "surface_stop";
    const a = transit.placeStop(stopType, 2, 1, treasury).id!,
      b = transit.placeStop(stopType, 13, 1, treasury).id!;
    const line = transit.createLine(mode);
    transit.setLineStops(line, [a, b]);
    transit.setHeadway(line, headway);
    transit.setFare(line, fare);
    transit.setEnabled(line, true);
    return { graph, transit, line, path: new PathfindingSystem() };
  }
  const trip: MobilityPersonTrip = {
    id: "p1",
    sourceTripId: "t1",
    originBuildingId: "a",
    destinationBuildingId: "b",
    originRoadNodeId: "n:2,2",
    destinationRoadNodeId: "n:13,2",
    departureTick: 100,
    travelerWeight: 20,
    purpose: "commute",
  };
  test("competitive transit diverts weighted trips from cars and improves person accessibility", () => {
    const s = scenario(20, 0, "brt"),
      m = new MobilityScheduler();
    let car = 0;
    for (let t = 0; t <= 100; t++)
      m.tick({
        tick: t,
        roadGraph: s.graph,
        transit: s.transit,
        pathfinding: s.path,
        roadTravelTime: (e) => e.freeFlowTicks * 4,
        generateTrips: () => (t === 100 ? [trip] : []),
        submitCarTrip: (_, w) => {
          car += w;
        },
      });
    const x = m.snapshot();
    assert.equal(car, 0);
    assert.equal(x.transitModeShare, 1);
    assert.ok(x.personAccessibility > 0.2);
  });
  test("poor high-wait expensive transit does not magically beat car travel", () => {
    const s = scenario(600, 20),
      m = new MobilityScheduler();
    let car = 0;
    for (let t = 0; t <= 100; t++)
      m.tick({
        tick: t,
        roadGraph: s.graph,
        transit: s.transit,
        pathfinding: s.path,
        roadTravelTime: (e) => e.freeFlowTicks,
        generateTrips: () => (t === 100 ? [trip] : []),
        submitCarTrip: (_, w) => {
          car += w;
        },
      });
    assert.equal(car, 20);
    assert.equal(m.snapshot().carModeShare, 1);
  });
  test("crowding penalty can return marginal travelers to cars", () => {
    const s = scenario(60, 1),
      m = new MobilityScheduler();
    let car = 0;
    m.setCrowdingPenaltyTicks(500);
    for (let t = 0; t <= 100; t++)
      m.tick({
        tick: t,
        roadGraph: s.graph,
        transit: s.transit,
        pathfinding: s.path,
        roadTravelTime: (e) => e.freeFlowTicks * 1.5,
        generateTrips: () => (t === 100 ? [trip] : []),
        submitCarTrip: (_, w) => {
          car += w;
        },
      });
    assert.equal(car, 20);
  });
  test("person accessibility changes demand only within existing bounded accessibility channel", () => {
    const d = new DemandSystem();
    const base = {
      population: 100,
      housingCapacity: 90,
      workforce: 50,
      employed: 45,
      totalJobs: 60,
      powerRatio: 1,
      waterRatio: 1,
      garbageRatio: 1,
      taxRates: { residential: 0.1, commercial: 0.1, industrial: 0.1 },
      trafficJobAccessibility: 0.2,
      trafficCommercialAccessibility: 0.2,
      serviceQuality: 0.7,
      commercialServiceQuality: 0.7,
    };
    const low = d.evaluate({ ...base, personAccessibility: 0.2 }),
      high = d.evaluate({ ...base, personAccessibility: 0.9 });
    assert.ok(high.residential > low.residential);
    assert.ok(high.residential - low.residential <= 0.2);
  });
  test("transit fares and operating costs settle explicitly in municipal economy", () => {
    const e = new EconomySystem();
    const treasury = new TreasurySystem(1000);
    const r = e.settle(
      treasury,
      { residential: 0, commercial: 0, industrial: 0, total: 100 },
      0,
      0,
      80,
      30,
    );
    assert.equal(r.transitOperatingCost, 80);
    assert.equal(r.transitFareRevenue, 30);
    assert.equal(r.netRecurringBalance, 50);
    assert.equal(treasury.balance, 1050);
  });
  test("mobility fiscal settlement consumes only new transit activity", () => {
    const s = scenario(20, 0, "brt"),
      m = new MobilityScheduler();
    for (let t = 0; t < 40; t++)
      m.tick({
        tick: t,
        roadGraph: s.graph,
        transit: s.transit,
        pathfinding: s.path,
        roadTravelTime: (e) => e.freeFlowTicks,
        generateTrips: () => [],
        submitCarTrip: () => {},
      });
    const first = m.consumeFiscalDelta();
    const second = m.consumeFiscalDelta();
    assert.ok(first.operatingCost > 0);
    assert.equal(second.operatingCost, 0);
    assert.equal(second.fareRevenue, 0);
  });

  // ---- 5R slice 1: depots, owned fleet units and timetabled operations.
  {
    type Scenario = ReturnType<typeof scenario>;
    function fleetScheduler(): {
      m: MobilityScheduler;
      fleet: InstanceType<typeof TransitFleetSystem>;
    } {
      const m = new MobilityScheduler();
      const fleet = new TransitFleetSystem();
      m.operations.setFleetPolicy(fleet);
      return { m, fleet };
    }
    function run(
      s: Scenario,
      m: MobilityScheduler,
      ticks: number,
      trips: (t: number) => MobilityPersonTrip[] = () => [],
      onCar: (w: number) => void = () => {},
      from = 0,
    ): void {
      for (let t = from; t < from + ticks; t++)
        m.tick({
          tick: t,
          roadGraph: s.graph,
          transit: s.transit,
          pathfinding: s.path,
          roadTravelTime: (e) => e.freeFlowTicks,
          generateTrips: () => trips(t),
          submitCarTrip: (_, w) => onCar(w),
        });
    }

    test("5R.4 owned units cap departures: short headways queue late, then miss, instead of conjuring vehicles", () => {
      const s = scenario(20, 0, "bus");
      const { m, fleet } = fleetScheduler();
      m.operations.setFleetLimit(s.line, 2);
      let maxActive = 0;
      for (let t = 0; t < 400; t++) {
        run(
          s,
          m,
          1,
          () => [],
          () => {},
          t,
        );
        maxActive = Math.max(maxActive, m.vehicles.activeCount(s.line));
      }
      const view = fleet.lineView(s.line);
      assert.equal(maxActive, 2);
      assert.equal(view.units, 2);
      assert.ok(view.lateDepartures > 0, "a slot waited for a returning unit");
      assert.ok(
        view.missedSlots > 0,
        "slots older than one headway are dropped",
      );
      const roomier = scenario(20, 0, "bus");
      const wide = fleetScheduler();
      wide.m.operations.setFleetLimit(roomier.line, 5);
      run(roomier, wide.m, 400);
      assert.ok(
        wide.m.operations.snapshotLine(roomier.line).dispatchedRuns >
          m.operations.snapshotLine(s.line).dispatchedRuns,
      );
    });

    test("5R.4 the contract operator is finite; a depot adds storage and moves units off the premium", () => {
      const s = scenario(40, 0, "bus");
      const { m, fleet } = fleetScheduler();
      const extra = [s.line];
      for (let i = 0; i < 3; i++) {
        const id = s.transit.createLine("bus");
        const stops = s.transit.listStops().map((stop) => stop.id);
        s.transit.setLineStops(id, stops);
        s.transit.setEnabled(id, true);
        extra.push(id);
      }
      for (const id of extra) m.operations.setFleetLimit(id, 2);
      run(s, m, 1);
      const short = extra.reduce(
        (sum, id) => sum + fleet.lineView(id).shortfall,
        0,
      );
      assert.equal(short, 2, "eight units requested from a six-unit contract");
      assert.ok(m.operations.snapshotLine(extra[0]!).operatingCost > 0);
      fleet.addDepot("bus_depot", 0, 0);
      run(
        s,
        m,
        1,
        () => [],
        () => {},
        1,
      );
      assert.equal(
        extra.reduce((sum, id) => sum + fleet.lineView(id).shortfall, 0),
        0,
      );
      const ready = fleet.listUnits().filter((unit) => unit.state === "ready");
      assert.ok(
        ready.every((unit) => unit.depotId !== CONTRACT_DEPOT_ID),
        "idle contract units rehome to the city depot",
      );
      assert.ok(
        fleet.listUnits().filter((unit) => unit.depotId !== CONTRACT_DEPOT_ID)
          .length <= 12,
      );
    });

    test("5R.3 timetable lateness propagates deterministically through a single unit", () => {
      const play = () => {
        const s = scenario(30, 0, "bus");
        const { m, fleet } = fleetScheduler();
        m.operations.setFleetLimit(s.line, 1);
        run(s, m, 600);
        return { fleet, line: s.line };
      };
      const a = play(),
        b = play();
      assert.deepEqual(a.fleet.snapshot(), b.fleet.snapshot());
      const view = a.fleet.lineView(a.line);
      assert.ok(view.lateDepartures >= 2 && view.meanDepartureLateness > 0);
      assert.ok(
        view.onTimeShare < 1,
        "late departures surface as late arrivals downstream",
      );
    });

    test("5R.5 passenger weight is conserved through fleet-limited partial boarding", () => {
      const s = scenario(20, 0, "brt");
      const { m } = fleetScheduler();
      m.operations.setFleetLimit(s.line, 1);
      let car = 0;
      let generated = 0;
      const trips = (t: number): MobilityPersonTrip[] => {
        if (t % 20 !== 0 || t > 200) return [];
        generated += 300;
        return [
          {
            ...trip,
            id: `p${t}`,
            sourceTripId: `t${t}`,
            departureTick: t,
            travelerWeight: 300,
          },
        ];
      };
      run(s, m, 700, trips, (w) => {
        car += w;
      });
      const ops = m.operations.snapshotLine(s.line);
      const onboard = m.vehicles
        .listVehicles()
        .reduce(
          (sum, v) => sum + v.onboard.reduce((x, c) => x + c.travelerWeight, 0),
          0,
        );
      const unmet = m
        .snapshotState()
        .decisions.filter((d) => d.mode === "unmet")
        .reduce((sum, d) => sum + d.travelerWeight, 0);
      assert.ok(
        Math.abs(
          generated -
            (car +
              unmet +
              ops.completedPassengerWeight +
              m.passengers.totalWaitingWeight() +
              onboard),
        ) < 1e-6,
      );
    });

    test("5R.4 wear sends units to maintenance bays and they return restored", () => {
      const s = scenario(20, 0, "bus");
      const { m, fleet } = fleetScheduler();
      m.operations.setFleetLimit(s.line, 2);
      let sawMaintenance = false;
      for (let t = 0; t < 6000; t++) {
        run(
          s,
          m,
          1,
          () => [],
          () => {},
          t,
        );
        if (fleet.listUnits().some((unit) => unit.state === "maintenance"))
          sawMaintenance = true;
      }
      assert.ok(sawMaintenance);
      assert.ok(
        fleet
          .listUnits()
          .every((unit) => unit.condition >= 0 && unit.condition <= 100),
      );
    });

    test("5R.3 headway holding: a bunched on-time vehicle is held, a late one is not", () => {
      const fleet = new TransitFleetSystem();
      const hook = fleet.stopHook();
      const line = {
        id: "line:1",
        name: "",
        mode: "bus",
        stopIds: ["a", "b"],
        headwayTicks: 40,
        fare: 0,
        enabled: true,
      } as const;
      const vehicle = (id: string, delayTicks: number) =>
        ({
          id,
          lineId: "line:1",
          mode: "bus",
          directionKey: "forward",
          stopIndex: 1,
          state: "dwell",
          capacity: 60,
          onboard: [],
          dwellRemainingTicks: 0,
          stopServiced: true,
          roadEdgeIds: [],
          currentRoadEdgeIndex: 0,
          edgeProgressTicks: 0,
          dedicatedRemainingTicks: 0,
          delayTicks,
          inServiceTicks: 0,
          runStartedTick: 0,
          hasDepartedOrigin: true,
        }) as const;
      assert.equal(hook(vehicle("v1", 0), line, "b", 100, 0), 0);
      assert.equal(
        hook(vehicle("v2", 0), line, "b", 105, 0),
        12,
        "gap 5 < 20 holds, capped at 12",
      );
      assert.equal(
        hook(vehicle("v3", 30), line, "b", 108, 0),
        0,
        "a late vehicle runs on",
      );
      assert.equal(fleet.lineView("line:1").bunchedArrivals, 2);
    });

    function liveTransitCore() {
      const cells = Array.from({ length: 16 * 8 }, () => ({
        elevation: 0.5,
        water: false,
        buildable: true,
        biome: "grass" as const,
      }));
      const core = new SimulationCore({
        terrain: new TerrainGrid(16, 8, cells),
        startingFunds: 1_000_000,
      });
      assert.ok(
        core.buildRoad(
          Array.from({ length: 14 }, (_, i) => ({ x: i + 1, y: 3 })),
          "collector",
        ).ok,
      );
      const a = core.transit.placeStop("surface_stop", 2, 2, core.treasury).id!;
      const b = core.transit.placeStop(
        "surface_stop",
        12,
        2,
        core.treasury,
      ).id!;
      const line = core.transit.createLine("bus", "Crosstown");
      core.transit.setLineStops(line, [a, b]);
      core.transit.setHeadway(line, 30);
      core.transit.setEnabled(line, true);
      return { core, line };
    }

    test("5R.4 depots are placed with frontage, block other uses, and pay for themselves in the treasury", () => {
      const { core } = liveTransitCore();
      assert.equal(
        core.placeTransitDepot("bus_depot", 5, 0).reason,
        "road access required",
      );
      assert.equal(
        core.placeTransitDepot("bus_depot", 5, 3).reason,
        "road occupies cell",
      );
      assert.equal(
        core.placeTransitDepot("bus_depot", 2, 2).reason,
        "cell occupied",
      );
      const before = core.treasury.balance;
      const placed = core.placeTransitDepot("bus_depot", 5, 4);
      assert.ok(placed.ok);
      assert.equal(before - core.treasury.balance, 12_000);
      assert.equal(
        core.placeTransitDepot("rail_yard", 5, 4).reason,
        "cell occupied",
      );
      assert.equal(
        core.transit.placeStop("surface_stop", 5, 4, core.treasury).ok,
        false,
      );
      assert.equal(core.placeServiceFacility("fire_station", 5, 4).ok, false);
      assert.equal(core.buildRoad([{ x: 5, y: 4 }], "local").ok, false);
      assert.equal(core.paintZone([{ x: 5, y: 4 }], "residential").painted, 0);
      assert.equal(core.bulldozeAt(5, 3).reason, "road is required frontage");
      assert.equal(core.transitFleet.depotView(placed.id!)?.storage, 12);
    });

    test("5R Save V12 round-trips fleet authority and continues identically", () => {
      const { core } = liveTransitCore();
      core.placeTransitDepot("bus_depot", 5, 4);
      core.step(180);
      const save = serializeCore(core);
      assert.equal(save.saveVersion, 12);
      assert.ok(save.transitFleet.units.length > 0);
      assert.ok(save.transitFleet.runs.length > 0);
      const restored = hydrateCore(structuredClone(save));
      assert.deepEqual(serializeCore(restored), save);
      core.step(120);
      restored.step(120);
      assert.deepEqual(serializeCore(restored), serializeCore(core));
    });

    test("5R V11 saves migrate existing lines to valid contract-operated service plans", () => {
      const { core, line } = liveTransitCore();
      core.mobility.operations.setFleetLimit(line, 7);
      core.step(90);
      const legacy = structuredClone(serializeCoreV11(core)) as Record<
        string,
        unknown
      >;
      const inFlight = core.mobility.vehicles.listVehicles().length;
      assert.ok(inFlight > 0);
      const migrated = hydrateCore(legacy);
      assert.equal(
        migrated.transitFleet.contractUnitCapacity,
        7,
        "contract capacity covers every existing fleet",
      );
      assert.equal(
        migrated.transitFleet
          .listUnits()
          .filter((unit) => unit.state === "in_service").length,
        inFlight,
      );
      migrated.transitFleet.assertBoundTo(
        migrated.mobility.vehicles.listVehicles(),
      );
      migrated.step(200);
      const view = migrated.transitFleet.lineView(line);
      assert.equal(view.shortfall, 0);
      assert.ok(view.scheduledRuns > 0);
      assert.equal(serializeCore(migrated).saveVersion, 12);
    });

    test("5R Save V12 rejects forged fleet authority", () => {
      const { core } = liveTransitCore();
      core.step(60);
      const save = structuredClone(serializeCore(core)) as unknown as {
        transitFleet: {
          units: { depotId: string }[];
          runs: { vehicleId: string }[];
        };
      };
      const badDepot = structuredClone(save);
      badDepot.transitFleet.units[0]!.depotId = "transit-depot:99";
      assert.throws(() => hydrateCore(badDepot), /missing depot/);
      const ghost = structuredClone(save) as unknown as {
        transit: { mobility: { vehicles: { vehicles: unknown[] } } };
      };
      ghost.transit.mobility.vehicles.vehicles = [];
      assert.throws(() => hydrateCore(ghost), /missing vehicle|no fleet unit/);
    });
  }
});

describe("transit-mode-choice", () => {
  function graphFixture() {
    const cells: TerrainCell[] = Array.from({ length: 12 * 8 }, () => ({
      elevation: 0.5,
      water: false,
      buildable: true,
      biome: "grass",
    }));
    const terrain = new TerrainGrid(12, 8, cells);
    const treasury = new TreasurySystem(100_000);
    const roads = new RoadSystem(terrain);
    roads.placePath(
      Array.from({ length: 10 }, (_, i) => ({ x: i + 1, y: 4 })),
      "collector",
      treasury,
    );
    const graph = new TransportationGraph();
    graph.rebuildIfNeeded(roads);
    return graph;
  }
  const buildings: Building[] = [
    {
      id: "home:a",
      lotId: "lot:a",
      x: 2,
      y: 3,
      zone: "residential",
      definitionId: "residential_cottage",
      status: "occupied",
      constructionStartedTick: 0,
      completionTick: 0,
    },
    {
      id: "home:b",
      lotId: "lot:b",
      x: 4,
      y: 3,
      zone: "residential",
      definitionId: "residential_cottage",
      status: "occupied",
      constructionStartedTick: 0,
      completionTick: 0,
    },
    {
      id: "job:a",
      lotId: "lot:c",
      x: 9,
      y: 3,
      zone: "commercial",
      definitionId: "commercial_shop",
      status: "occupied",
      constructionStartedTick: 0,
      completionTick: 0,
    },
  ];
  function plan(mode: "car" | "transit", cost: number, fare = 0): JourneyPlan {
    return {
      mode,
      nodeIds: ["a", "b"],
      legs: [],
      totalGeneralizedCost: cost,
      walkingTicks: 0,
      expectedWaitTicks: 0,
      inVehicleTicks: cost,
      transferPenaltyTicks: 0,
      fare,
      boardings: mode === "transit" ? 1 : 0,
      transfers: 0,
    };
  }

  test("person-trip cohorts are deterministic and preserve weighted Phase 3 demand", () => {
    const graph = graphFixture();
    const a = new PersonTripSystem(new TripGenerationSystem(77));
    const b = new PersonTripSystem(new TripGenerationSystem(77));
    const first = a.generate(100, buildings, 20, 8, graph);
    const second = b.generate(100, buildings, 20, 8, graph);
    assert.deepEqual(first, second);
    assert.ok(first.length > 0);
    assert.ok(first.every((trip) => trip.travelerWeight > 0));
    assert.ok(
      first.every(
        (trip) => trip.originRoadNodeId && trip.destinationRoadNodeId,
      ),
    );
    assert.ok(first.some((trip) => trip.purpose === "commute"));
  });
  test("competitive transit beats a more expensive car alternative", () => {
    const choice = new ModeChoiceSystem().choose(
      plan("car", 120),
      plan("transit", 70),
    );
    assert.equal(choice.mode, "transit");
    assert.equal(choice.chosenCost, 70);
  });
  test("slow or circuitous transit loses to a cheaper car trip", () => {
    assert.equal(
      new ModeChoiceSystem().choose(plan("car", 80), plan("transit", 150)).mode,
      "car",
    );
  });
  test("crowding can reverse transit mode choice while fare remains embedded in generalized cost", () => {
    const chooser = new ModeChoiceSystem();
    assert.equal(
      chooser.choose(plan("car", 100), plan("transit", 90, 4)).mode,
      "transit",
    );
    const crowded = chooser.choose(plan("car", 100), plan("transit", 90, 4), {
      crowdingPenaltyTicks: 25,
    });
    assert.equal(crowded.mode, "car");
    assert.equal(crowded.transitCost, 115);
  });
  test("equal generalized cost deterministically favors car and missing alternatives degrade safely", () => {
    const chooser = new ModeChoiceSystem();
    assert.equal(
      chooser.choose(plan("car", 90), plan("transit", 90)).mode,
      "car",
    );
    assert.equal(chooser.choose(null, plan("transit", 90)).mode, "transit");
    assert.equal(chooser.choose(plan("car", 90), null).mode, "car");
    assert.equal(chooser.choose(null, null).mode, "unmet");
  });
  test("person trips retain unmet access as null rather than fabricating a route", () => {
    const graph = graphFixture();
    const isolated: Building[] = [
      { ...buildings[0]!, id: "isolated-home", x: 11, y: 7 },
      buildings[2]!,
    ];
    const trips = new PersonTripSystem(new TripGenerationSystem(12)).generate(
      100,
      isolated,
      10,
      5,
      graph,
    );
    assert.ok(trips.length > 0);
    assert.equal(trips[0]?.originRoadNodeId, null);
  });
});

describe("transit-network", () => {
  function buildableTerrain(width = 12, height = 8): TerrainGrid {
    const cells: TerrainCell[] = Array.from({ length: width * height }, () => ({
      elevation: 0.5,
      water: false,
      buildable: true,
      biome: "grass",
    }));
    return new TerrainGrid(width, height, cells);
  }

  function fixture() {
    const terrain = buildableTerrain();
    const treasury = new TreasurySystem(100_000);
    const roads = new RoadSystem(terrain);
    assert.equal(
      roads.placePath(
        Array.from({ length: 10 }, (_, x) => ({ x: x + 1, y: 3 })),
        "collector",
        treasury,
      ).ok,
      true,
    );
    return {
      terrain,
      treasury,
      roads,
      network: new TransitNetworkSystem(terrain, roads),
    };
  }

  test("transit stops and lines receive deterministic IDs and revisions", () => {
    const { treasury, network } = fixture();
    const first = network.placeStop("surface_stop", 2, 2, treasury);
    const second = network.placeStop("surface_stop", 8, 2, treasury);
    assert.deepEqual(
      [first.id, second.id],
      ["transit-stop:1", "transit-stop:2"],
    );
    assert.equal(network.revision, 2);
    const lineId = network.createLine("bus", "Crosstown");
    assert.equal(lineId, "transit-line:1");
    assert.equal(network.revision, 3);
    assert.equal(
      network.setLineStops(lineId, [first.id!, second.id!]).ok,
      true,
    );
    assert.equal(network.revision, 4);
    assert.deepEqual(network.getLine(lineId)?.stopIds, [first.id, second.id]);
  });

  test("stop placement requires buildable road access and rejects collisions", () => {
    const { treasury, network } = fixture();
    assert.equal(network.placeStop("surface_stop", 0, 0, treasury).ok, false);
    const placed = network.placeStop("surface_stop", 4, 2, treasury);
    assert.equal(placed.ok, true);
    assert.equal(network.placeStop("surface_stop", 4, 2, treasury).ok, false);
  });

  test("line stop sequences validate existence, uniqueness, count, and mode compatibility", () => {
    const { treasury, network } = fixture();
    const a = network.placeStop("surface_stop", 2, 2, treasury).id!;
    const b = network.placeStop("surface_stop", 6, 2, treasury).id!;
    const metro = network.placeStop("metro_station", 9, 2, treasury).id!;
    const bus = network.createLine("bus", "Bus");
    const subway = network.createLine("metro", "Metro");
    assert.equal(network.setLineStops(bus, [a]).ok, false);
    assert.equal(network.setLineStops(bus, [a, a]).ok, false);
    assert.equal(network.setLineStops(bus, [a, "missing"]).ok, false);
    assert.equal(network.setLineStops(bus, [a, metro]).ok, false);
    assert.equal(network.setLineStops(bus, [a, b]).ok, true);
    assert.equal(network.setLineStops(subway, [metro, a]).ok, false);
  });

  test("headway and fare are bounded and enabled state is authoritative", () => {
    const { treasury, network } = fixture();
    const a = network.placeStop("surface_stop", 2, 2, treasury).id!;
    const b = network.placeStop("surface_stop", 6, 2, treasury).id!;
    const line = network.createLine("tram", "T1");
    network.setLineStops(line, [a, b]);
    assert.equal(network.setHeadway(line, 1), 20);
    assert.equal(network.setHeadway(line, 9_999), 600);
    assert.equal(network.setFare(line, -5), 0);
    assert.equal(network.setFare(line, 99), 20);
    assert.equal(network.setEnabled(line, false), false);
    assert.equal(network.getLine(line)?.enabled, false);
  });

  test("deleting a stop deterministically invalidates affected lines", () => {
    const { treasury, network } = fixture();
    const a = network.placeStop("surface_stop", 2, 2, treasury).id!;
    const b = network.placeStop("surface_stop", 5, 2, treasury).id!;
    const c = network.placeStop("surface_stop", 8, 2, treasury).id!;
    const line = network.createLine("brt", "BRT");
    network.setLineStops(line, [a, b, c]);
    network.setEnabled(line, true);
    const before = network.revision;
    assert.equal(network.removeStop(b), true);
    assert.equal(network.revision, before + 1);
    assert.deepEqual(network.getLine(line)?.stopIds, [a, c]);
    assert.equal(network.getLine(line)?.enabled, true);
    assert.equal(network.removeStop(c), true);
    assert.deepEqual(network.getLine(line)?.stopIds, [a]);
    assert.equal(network.getLine(line)?.enabled, false);
  });

  test("transit topology snapshot restores exact authoritative state and next IDs", () => {
    const { terrain, treasury, roads, network } = fixture();
    const a = network.placeStop("surface_stop", 2, 2, treasury).id!;
    const b = network.placeStop("surface_stop", 8, 2, treasury).id!;
    const line = network.createLine("bus", "Route 7");
    network.setLineStops(line, [a, b]);
    network.setHeadway(line, 45);
    network.setFare(line, 2.75);
    const snapshot = network.snapshot();
    const restored = new TransitNetworkSystem(terrain, roads);
    restored.restore(snapshot);
    assert.deepEqual(restored.snapshot(), snapshot);
    assert.equal(
      restored.placeStop("surface_stop", 5, 2, treasury).id,
      "transit-stop:3",
    );
    assert.equal(restored.createLine("bus", "Next"), "transit-line:2");
  });
});

describe("transit-passengers", () => {
  function cohort(
    id: string,
    weight: number,
    overrides: Partial<TransitPassengerCohort> = {},
  ): TransitPassengerCohort {
    return {
      id,
      personTripId: `person:${id}`,
      travelerWeight: weight,
      lineId: "line:1",
      directionKey: "outbound",
      boardingStopId: "stop:a",
      alightingStopId: "stop:b",
      destinationRoadNodeId: "n:9,9",
      enqueuedTick: 10,
      transferLegs: [],
      ...overrides,
    };
  }
  test("boarding is deterministic FIFO by enqueue tick then cohort ID", () => {
    const q = new PassengerQueueSystem();
    q.enqueue(
      "stop:a",
      "line:1",
      "outbound",
      cohort("b", 3, { enqueuedTick: 10 }),
    );
    q.enqueue(
      "stop:a",
      "line:1",
      "outbound",
      cohort("a", 2, { enqueuedTick: 10 }),
    );
    const r = q.board("stop:a", "line:1", "outbound", 5);
    assert.deepEqual(
      r.boarded.map((i) => i.personTripId),
      ["person:a", "person:b"],
    );
    assert.equal(r.boardedWeight, 5);
    assert.equal(r.leftBehindWeight, 0);
  });
  test("partial boarding splits weighted cohorts without losing passengers", () => {
    const q = new PassengerQueueSystem();
    q.enqueue("stop:a", "line:1", "outbound", cohort("large", 10));
    const r = q.board("stop:a", "line:1", "outbound", 6);
    assert.equal(r.boardedWeight, 6);
    assert.equal(r.boarded[0]?.travelerWeight, 6);
    assert.match(r.boarded[0]?.id ?? "", /^passenger-split:/);
    assert.equal(q.waitingWeight("stop:a", "line:1", "outbound"), 4);
    assert.equal(r.leftBehindWeight, 4);
  });
  test("capacity leaves later FIFO cohorts waiting", () => {
    const q = new PassengerQueueSystem();
    q.enqueue("stop:a", "line:1", "outbound", cohort("first", 4));
    q.enqueue(
      "stop:a",
      "line:1",
      "outbound",
      cohort("second", 4, { enqueuedTick: 11 }),
    );
    const r = q.board("stop:a", "line:1", "outbound", 4);
    assert.deepEqual(
      r.boarded.map((i) => i.personTripId),
      ["person:first"],
    );
    assert.equal(r.leftBehindWeight, 4);
    assert.deepEqual(
      q.peek("stop:a", "line:1", "outbound").map((i) => i.personTripId),
      ["person:second"],
    );
  });
  test("alighting transfer cohorts can be enqueued onto their next line", () => {
    const q = new PassengerQueueSystem();
    const x = cohort("x", 5, {
      alightingStopId: "stop:mid",
      transferLegs: [
        {
          lineId: "line:2",
          directionKey: "outbound",
          boardingStopId: "stop:mid",
          alightingStopId: "stop:end",
        },
      ],
    });
    const { alighted, continuing } = q.alight([x], "stop:mid");
    assert.equal(continuing.length, 0);
    assert.equal(alighted.length, 1);
    assert.equal(q.enqueueNextTransfer(alighted[0]!, 30), true);
    assert.equal(q.waitingWeight("stop:mid", "line:2", "outbound"), 5);
    assert.equal(
      q.peek("stop:mid", "line:2", "outbound")[0]?.alightingStopId,
      "stop:end",
    );
  });
  test("snapshot restore preserves queue ordering and deterministic split IDs", () => {
    const q = new PassengerQueueSystem();
    q.enqueue("stop:a", "line:1", "outbound", cohort("a", 8));
    q.board("stop:a", "line:1", "outbound", 3);
    const s = q.snapshot();
    const restored = new PassengerQueueSystem();
    restored.restore(s);
    assert.deepEqual(restored.snapshot(), s);
    assert.equal(
      restored.board("stop:a", "line:1", "outbound", 2).boarded[0]?.id,
      "passenger-split:2",
    );
  });
  test("invalidating a stop or line removes affected riders and returns them for replanning", () => {
    const q = new PassengerQueueSystem();
    q.enqueue("stop:a", "line:1", "outbound", cohort("a", 3));
    q.enqueue(
      "stop:c",
      "line:2",
      "outbound",
      cohort("b", 4, { lineId: "line:2", boardingStopId: "stop:c" }),
    );
    assert.equal(
      q.invalidateStop("stop:a").reduce((s, i) => s + i.travelerWeight, 0),
      3,
    );
    assert.equal(
      q.invalidateLine("line:2").reduce((s, i) => s + i.travelerWeight, 0),
      4,
    );
    assert.equal(q.totalWaitingWeight(), 0);
  });
});

describe("transit-presentation", () => {
  function flatTerrain(width = 20, height = 10): TerrainGrid {
    const cells: TerrainCell[] = Array.from({ length: width * height }, () => ({
      elevation: 0.5,
      water: false,
      buildable: true,
      biome: "grass" as const,
    }));
    return new TerrainGrid(width, height, cells);
  }

  function transitCore(): {
    core: SimulationCore;
    lineId: string;
    stopA: string;
    stopB: string;
  } {
    const core = new SimulationCore({
      terrain: flatTerrain(),
      seed: 501,
      startingFunds: 1_000_000,
    });
    core.buildRoad(
      Array.from({ length: 16 }, (_, i) => ({ x: i + 2, y: 5 })),
      "collector",
    );
    core.transportationGraph.rebuildIfNeeded(core.roads);

    const tools = new ToolController();
    tools.setTool("transit-stop");
    assert.equal(tools.applyCell(core, 3, 4).ok, true);
    assert.equal(tools.applyCell(core, 15, 4).ok, true);
    const [first, second] = core.transit.listStops();
    assert.ok(first && second);

    const panel = new TransitPanelController(core);
    const lineId = panel.createLine("bus", "Crosstown");
    assert.equal(panel.setLineStops(lineId, [first.id, second.id]).ok, true);
    assert.equal(panel.setHeadway(lineId, 30).ok, true);
    assert.equal(panel.setFare(lineId, 1.75).ok, true);
    assert.equal(panel.setEnabled(lineId, true).ok, true);
    assert.equal(panel.setFleetLimit(lineId, 1).ok, true);
    return { core, lineId, stopA: first.id, stopB: second.id };
  }

  test("HUD mirrors authoritative Phase V mobility values", () => {
    const { core } = transitCore();
    core.mobilitySnapshot = Object.freeze({
      carModeShare: 0.37,
      transitModeShare: 0.58,
      unmetShare: 0.05,
      personAccessibility: 0.81,
      ridership: 420,
      meanWaitTicks: 18.5,
      reliability: 0.93,
      crowding: 0.64,
      transitOperatingCost: 125.5,
      transitFareRevenue: 76.25,
    });
    const metrics = collectHudMetrics(core);
    assert.equal(metrics.carModeShare, 0.37);
    assert.equal(metrics.transitModeShare, 0.58);
    assert.equal(metrics.unmetTripShare, 0.05);
    assert.equal(metrics.personAccessibility, 0.81);
    assert.equal(metrics.transitRidership, 420);
    assert.equal(metrics.transitMeanWaitTicks, 18.5);
    assert.equal(metrics.transitReliability, 0.93);
    assert.equal(metrics.transitCrowding, 0.64);
    assert.equal(metrics.transitOperatingCost, 125.5);
    assert.equal(metrics.transitFareRevenue, 76.25);
  });

  test("transit stop, line, and vehicle inspectors expose authoritative operating state", () => {
    const { core, lineId, stopA, stopB } = transitCore();
    const passenger: TransitPassengerCohort = Object.freeze({
      id: "presentation-passenger:1",
      personTripId: "presentation-trip:1",
      travelerWeight: 25,
      lineId,
      directionKey: "forward",
      boardingStopId: stopA,
      alightingStopId: stopB,
      destinationRoadNodeId: "n:15,5",
      enqueuedTick: 0,
      transferLegs: Object.freeze([]),
    });
    core.mobility.passengers.enqueue(stopA, lineId, "forward", passenger);

    const stop = core.transit.getStop(stopA)!;
    const stopInspection = inspectCell(core, stop.x, stop.y);
    assert.equal(stopInspection.kind, "transit-stop");
    assert.ok(stopInspection.lines.some((line) => line.includes("Crosstown")));
    assert.ok(stopInspection.lines.includes("Waiting passengers: 25.0"));

    const lineInspection = inspectTransitLine(core, lineId);
    assert.equal(lineInspection.kind, "transit-line");
    assert.ok(lineInspection.lines.includes("Mode: bus"));
    assert.ok(lineInspection.lines.includes("Headway: 30 ticks"));
    assert.ok(lineInspection.lines.includes("Fleet: 0 active / 1 limit"));
    assert.ok(
      lineInspection.lines.some((line) => line.startsWith("Cost recovery: ")),
    );

    const vehicleId = core.mobility.vehicles.dispatchRun(
      core.transit.getLine(lineId)!,
      0,
    )!;
    const vehicleInspection = inspectTransitVehicle(core, vehicleId);
    assert.equal(vehicleInspection.kind, "transit-vehicle");
    assert.ok(vehicleInspection.lines.includes("Line: Crosstown"));
    assert.ok(
      vehicleInspection.lines.some((line) => line.startsWith("Load: 0.0 / ")),
    );
    assert.ok(
      vehicleInspection.lines.some((line) => line.startsWith("Next stop: ")),
    );
  });

  test("transit overlays expose deterministic data and numeric legends", () => {
    const { core } = transitCore();
    core.mobilitySnapshot = Object.freeze({
      carModeShare: 0.4,
      transitModeShare: 0.55,
      unmetShare: 0.05,
      personAccessibility: 0.78,
      ridership: 110,
      meanWaitTicks: 12,
      reliability: 0.9,
      crowding: 0.5,
      transitOperatingCost: 30,
      transitFareRevenue: 15,
    });
    const modes: TransitOverlayMode[] = [
      "routes",
      "access",
      "ridership",
      "crowding",
      "wait",
      "reliability",
      "mode-share",
      "accessibility",
    ];
    for (const mode of modes) {
      const snapshot = mapTransitOverlay(core, mode);
      assert.equal(snapshot.mode, mode);
      assert.ok(snapshot.legend.length > 0);
    }
    assert.equal(mapTransitOverlay(core, "routes").routes.length, 1);
    assert.equal(mapTransitOverlay(core, "access").stops.length, 2);
    assert.match(mapTransitOverlay(core, "access").legend, /\d/);
    assert.match(mapTransitOverlay(core, "ridership").legend, /\d/);
    assert.match(mapTransitOverlay(core, "crowding").legend, /0%.*100%/);
    assert.match(mapTransitOverlay(core, "wait").legend, /\d/);
    assert.match(mapTransitOverlay(core, "reliability").legend, /0%.*100%/);
    assert.match(mapTransitOverlay(core, "mode-share").legend, /0%.*100%/);
    assert.match(mapTransitOverlay(core, "accessibility").legend, /0%.*100%/);
    assert.equal(mapTransitOverlay(core, "mode-share").globalValue, 0.55);
    assert.equal(mapTransitOverlay(core, "accessibility").globalValue, 0.78);
  });

  test("transit player commands wire stop placement and line configuration to authoritative systems", () => {
    const { core, lineId, stopA, stopB } = transitCore();
    const panel = new TransitPanelController(core);
    const state = collectTransitPanelState(core);
    assert.equal(state.lines.length, 1);
    assert.deepEqual(state.lines[0]?.stopIds, [stopA, stopB]);
    assert.equal(state.lines[0]?.headwayTicks, 30);
    assert.equal(state.lines[0]?.fare, 1.75);
    assert.equal(state.lines[0]?.fleetLimit, 1);
    assert.equal(state.lines[0]?.enabled, true);

    assert.equal(panel.setHeadway(lineId, 45).ok, true);
    assert.equal(core.transit.getLine(lineId)?.headwayTicks, 45);
    assert.equal(panel.setFare(lineId, 2.25).ok, true);
    assert.equal(core.transit.getLine(lineId)?.fare, 2.25);
    assert.equal(panel.setEnabled(lineId, false).ok, true);
    assert.equal(core.transit.getLine(lineId)?.enabled, false);
    assert.equal(panel.setFleetLimit(lineId, 3).ok, true);
    assert.equal(core.mobility.operations.snapshotLine(lineId).fleetLimit, 3);
  });

  test("transit vehicle render position derives from authoritative stop/route progress", () => {
    const { core, lineId, stopA } = transitCore();
    const vehicleId = core.mobility.vehicles.dispatchRun(
      core.transit.getLine(lineId)!,
      0,
    )!;
    const vehicle = core.mobility.vehicles.getVehicle(vehicleId)!;
    const position = locateTransitVehicle(
      vehicle,
      core.transit,
      core.transportationGraph,
      new Map(),
    );
    const stop = core.transit.getStop(stopA)!;
    assert.deepEqual(position, { x: stop.x, y: stop.y });
  });
});

describe("transit-routing", () => {
  function terrain(width = 14, height = 8): TerrainGrid {
    const cells: TerrainCell[] = Array.from({ length: width * height }, () => ({
      elevation: 0.5,
      water: false,
      buildable: true,
      biome: "grass",
    }));
    return new TerrainGrid(width, height, cells);
  }
  function corridor() {
    const map = terrain();
    const treasury = new TreasurySystem(500_000);
    const roads = new RoadSystem(map);
    roads.placePath(
      Array.from({ length: 12 }, (_, i) => ({ x: i + 1, y: 4 })),
      "collector",
      treasury,
    );
    const roadGraph = new TransportationGraph();
    roadGraph.rebuildIfNeeded(roads);
    return {
      map,
      treasury,
      roads,
      roadGraph,
      transit: new TransitNetworkSystem(map, roads),
    };
  }
  function stop(
    transit: TransitNetworkSystem,
    treasury: TreasurySystem,
    x: number,
    type: "surface_stop" | "metro_station" = "surface_stop",
  ) {
    return transit.placeStop(type, x, 3, treasury).id!;
  }

  test("direct transit journey exposes walking, waiting, ride, fare, and deterministic legs", () => {
    const { treasury, roadGraph, transit } = corridor();
    const a = stop(transit, treasury, 2);
    const b = stop(transit, treasury, 10);
    const line = transit.createLine("bus", "Fast 1");
    transit.setLineStops(line, [a, b]);
    transit.setHeadway(line, 20);
    transit.setFare(line, 2);
    transit.setEnabled(line, true);
    const graph = new MultimodalRoutingGraph();
    graph.rebuild(roadGraph, transit, () => 28);
    const plan = new JourneyPlanner().plan(graph, "n:2,4", "n:10,4", {
      mode: "transit",
      fareWeightTicksPerCurrency: 4,
    });
    assert.ok(plan);
    assert.equal(plan!.boardings, 1);
    assert.equal(plan!.transfers, 0);
    assert.equal(plan!.fare, 2);
    assert.equal(plan!.expectedWaitTicks, 10);
    assert.ok(
      plan!.legs.some((leg) => leg.kind === "ride" && leg.lineId === line),
    );
    assert.ok(plan!.totalGeneralizedCost > plan!.inVehicleTicks);
  });

  test("a two-line journey counts one transfer and applies a transfer penalty", () => {
    const { treasury, roadGraph, transit } = corridor();
    const a = stop(transit, treasury, 2);
    const mid = stop(transit, treasury, 6);
    const b = stop(transit, treasury, 10);
    const l1 = transit.createLine("bus", "A");
    const l2 = transit.createLine("bus", "B");
    transit.setLineStops(l1, [a, mid]);
    transit.setHeadway(l1, 20);
    transit.setFare(l1, 0);
    transit.setEnabled(l1, true);
    transit.setLineStops(l2, [mid, b]);
    transit.setHeadway(l2, 20);
    transit.setFare(l2, 0);
    transit.setEnabled(l2, true);
    const graph = new MultimodalRoutingGraph();
    graph.rebuild(roadGraph, transit, () => 15);
    const plan = new JourneyPlanner().plan(graph, "n:2,4", "n:10,4", {
      mode: "transit",
      transferPenaltyTicks: 25,
    });
    assert.ok(plan);
    assert.equal(plan!.boardings, 2);
    assert.equal(plan!.transfers, 1);
    assert.equal(plan!.transferPenaltyTicks, 25);
  });

  test("disconnected stops provide no transit journey", () => {
    const { map, treasury, roads, roadGraph, transit } = corridor();
    const otherTreasury = new TreasurySystem(100_000);
    roads.placePath(
      [
        { x: 1, y: 6 },
        { x: 2, y: 6 },
      ],
      "local",
      otherTreasury,
    );
    roadGraph.rebuildIfNeeded(roads);
    const a = transit.placeStop("surface_stop", 2, 3, treasury).id!;
    const b = transit.placeStop("surface_stop", 2, 5, treasury).id!;
    const line = transit.createLine("bus", "Disconnected");
    transit.setLineStops(line, [a, b]);
    transit.setEnabled(line, true);
    const graph = new MultimodalRoutingGraph();
    graph.rebuild(roadGraph, transit, () => 20);
    assert.equal(
      new JourneyPlanner().plan(graph, "n:10,4", "n:2,6", { mode: "transit" }),
      null,
    );
    void map;
  });

  test("equal-cost alternatives tie-break deterministically by edge and line ID", () => {
    const { treasury, roadGraph, transit } = corridor();
    const a = stop(transit, treasury, 2);
    const b = stop(transit, treasury, 10);
    const first = transit.createLine("bus", "First");
    const second = transit.createLine("bus", "Second");
    for (const line of [first, second]) {
      transit.setLineStops(line, [a, b]);
      transit.setHeadway(line, 20);
      transit.setFare(line, 0);
      transit.setEnabled(line, true);
    }
    const graph = new MultimodalRoutingGraph();
    graph.rebuild(roadGraph, transit, () => 20);
    const plan = new JourneyPlanner().plan(graph, "n:2,4", "n:10,4", {
      mode: "transit",
    });
    assert.ok(plan);
    assert.equal(plan!.legs.find((leg) => leg.kind === "ride")?.lineId, first);
  });

  test("route cache hits on stable topology and invalidates after transit revision changes", () => {
    const { treasury, roadGraph, transit } = corridor();
    const a = stop(transit, treasury, 2);
    const b = stop(transit, treasury, 10);
    const line = transit.createLine("bus", "Cache");
    transit.setLineStops(line, [a, b]);
    transit.setEnabled(line, true);
    const graph = new MultimodalRoutingGraph();
    graph.rebuild(roadGraph, transit, () => 20);
    const planner = new JourneyPlanner();
    assert.ok(planner.plan(graph, "n:2,4", "n:10,4", { mode: "transit" }));
    assert.ok(planner.plan(graph, "n:2,4", "n:10,4", { mode: "transit" }));
    assert.equal(planner.diagnostics.cacheHits, 1);
    transit.setHeadway(line, 180);
    assert.equal(
      graph.rebuild(roadGraph, transit, () => 20),
      true,
    );
    assert.ok(planner.plan(graph, "n:2,4", "n:10,4", { mode: "transit" }));
    assert.equal(planner.diagnostics.cacheMisses, 2);
  });

  test("planner chooses the lower generalized-cost transit alternative", () => {
    const { treasury, roadGraph, transit } = corridor();
    const a = stop(transit, treasury, 2);
    const b = stop(transit, treasury, 10);
    const frequent = transit.createLine("bus", "Frequent");
    const slow = transit.createLine("bus", "Slow");
    transit.setLineStops(frequent, [a, b]);
    transit.setHeadway(frequent, 20);
    transit.setFare(frequent, 2);
    transit.setEnabled(frequent, true);
    transit.setLineStops(slow, [a, b]);
    transit.setHeadway(slow, 200);
    transit.setFare(slow, 0);
    transit.setEnabled(slow, true);
    const graph = new MultimodalRoutingGraph();
    graph.rebuild(roadGraph, transit, (lineId) =>
      lineId === frequent ? 30 : 35,
    );
    const plan = new JourneyPlanner().plan(graph, "n:2,4", "n:10,4", {
      mode: "transit",
      fareWeightTicksPerCurrency: 4,
    });
    assert.ok(plan);
    assert.equal(
      plan!.legs.find((leg) => leg.kind === "ride")?.lineId,
      frequent,
    );
  });
});

describe("transit-state", () => {
  function setup() {
    const terrain = TerrainGrid.generate(12, 5, 44);
    const roads = new RoadSystem(terrain);
    const treasury = new TreasurySystem(1_000_000);
    roads.placePath(
      Array.from({ length: 10 }, (_, i) => ({ x: i + 1, y: 2 })),
      "local",
      treasury,
    );
    const graph = new TransportationGraph();
    graph.rebuildIfNeeded(roads);
    const transit = new TransitNetworkSystem(terrain, roads);
    const a = transit.placeStop("surface_stop", 2, 1, treasury).id!;
    const b = transit.placeStop("surface_stop", 8, 1, treasury).id!;
    const line = transit.createLine("bus", "State Line");
    assert.equal(transit.setLineStops(line, [a, b]).ok, true);
    transit.setHeadway(line, 20);
    transit.setFare(line, 2);
    transit.setEnabled(line, true);
    return {
      terrain,
      roads,
      treasury,
      graph,
      transit,
      a,
      b,
      line,
      path: new PathfindingSystem(),
    };
  }

  function cohort(
    id: string,
    lineId: string,
    from: string,
    to: string,
    weight: number,
  ): TransitPassengerCohort {
    return {
      id,
      personTripId: id,
      travelerWeight: weight,
      lineId,
      directionKey: "forward",
      boardingStopId: from,
      alightingStopId: to,
      destinationRoadNodeId: "n:9,2",
      enqueuedTick: 0,
      transferLegs: [],
    };
  }

  test("active transit vehicles snapshot and restore exactly", () => {
    const s = setup();
    const queues = new PassengerQueueSystem();
    const vehicles = new TransitVehicleSystem();
    const operations = new TransitOperationsSystem();
    operations.setFleetLimit(s.line, 1);
    queues.enqueue(s.a, s.line, "forward", cohort("p1", s.line, s.a, s.b, 30));
    for (let tick = 0; tick < 18; tick++)
      operations.step(
        tick,
        s.transit,
        vehicles,
        queues,
        s.graph,
        s.path,
        (edge) => edge.freeFlowTicks * 1.5,
      );

    const vehicleState = vehicles.snapshotState();
    const operationState = operations.snapshotState();
    const cloneVehicles = new TransitVehicleSystem();
    const cloneOperations = new TransitOperationsSystem();
    cloneVehicles.restoreState(vehicleState);
    cloneOperations.restoreState(operationState);

    assert.deepEqual(cloneVehicles.snapshotState(), vehicleState);
    assert.deepEqual(cloneOperations.snapshotState(), operationState);
    assert.deepEqual(cloneVehicles.listVehicles(), vehicles.listVehicles());
  });

  test("restored operations continue deterministically from active run", () => {
    const s = setup();
    const q1 = new PassengerQueueSystem(),
      q2 = new PassengerQueueSystem();
    const v1 = new TransitVehicleSystem(),
      v2 = new TransitVehicleSystem();
    const o1 = new TransitOperationsSystem(),
      o2 = new TransitOperationsSystem();
    o1.setFleetLimit(s.line, 1);
    q1.enqueue(s.a, s.line, "forward", cohort("p1", s.line, s.a, s.b, 30));
    for (let tick = 0; tick < 18; tick++)
      o1.step(
        tick,
        s.transit,
        v1,
        q1,
        s.graph,
        s.path,
        (edge) => edge.freeFlowTicks * 1.5,
      );
    q2.restore(q1.snapshot());
    v2.restoreState(v1.snapshotState());
    o2.restoreState(o1.snapshotState());
    for (let tick = 18; tick < 80; tick++) {
      o1.step(
        tick,
        s.transit,
        v1,
        q1,
        s.graph,
        s.path,
        (edge) => edge.freeFlowTicks * 1.5,
      );
      o2.step(
        tick,
        s.transit,
        v2,
        q2,
        s.graph,
        s.path,
        (edge) => edge.freeFlowTicks * 1.5,
      );
    }
    assert.deepEqual(v2.snapshotState(), v1.snapshotState());
    assert.deepEqual(o2.snapshotState(), o1.snapshotState());
    assert.deepEqual(q2.snapshot(), q1.snapshot());
  });

  test("mobility scheduler preserves decision window and fiscal cursors across restore", () => {
    const s = setup();
    const mobility = new MobilityScheduler();
    mobility.operations.setFleetLimit(s.line, 1);
    const trip: MobilityPersonTrip = {
      id: "person:t1",
      sourceTripId: "t1",
      originBuildingId: "a",
      destinationBuildingId: "b",
      originRoadNodeId: "n:2,2",
      destinationRoadNodeId: "n:8,2",
      departureTick: 20,
      travelerWeight: 12,
      purpose: "commute",
    };
    for (let tick = 0; tick <= 30; tick++)
      mobility.tick({
        tick,
        roadGraph: s.graph,
        transit: s.transit,
        pathfinding: s.path,
        roadTravelTime: (edge) => edge.freeFlowTicks * 4,
        generateTrips: () => (tick === 20 ? [trip] : []),
        submitCarTrip: () => {},
      });
    mobility.consumeFiscalDelta();
    const state = mobility.snapshotState();
    const clone = new MobilityScheduler();
    clone.restoreState(state);
    assert.deepEqual(clone.snapshotState(), state);
    assert.deepEqual(clone.snapshot(), mobility.snapshot());
    assert.deepEqual(clone.consumeFiscalDelta(), {
      operatingCost: 0,
      fareRevenue: 0,
    });
  });
});

describe("transit-vehicles", () => {
  function setup(mode: "bus" | "brt" | "tram" | "metro" = "bus") {
    const terrain = TerrainGrid.generate(12, 5, 4);
    const roads = new RoadSystem(terrain);
    const treasury = new TreasurySystem(1_000_000);
    roads.placePath(
      Array.from({ length: 10 }, (_, i) => ({ x: i + 1, y: 2 })),
      "local",
      treasury,
    );
    const graph = new TransportationGraph();
    graph.rebuildIfNeeded(roads);
    const network = new TransitNetworkSystem(terrain, roads);
    const stopType = mode === "metro" ? "metro_station" : "surface_stop";
    const a = network.placeStop(stopType, 2, 1, treasury).id!;
    const b = network.placeStop(stopType, 8, 1, treasury).id!;
    const line = network.createLine(mode, "L1");
    assert.equal(network.setLineStops(line, [a, b]).ok, true);
    network.setEnabled(line, true);
    network.setHeadway(line, 20);
    return {
      terrain,
      roads,
      treasury,
      graph,
      network,
      a,
      b,
      line,
      path: new PathfindingSystem(),
      traffic: new TrafficSystem(),
      queues: new PassengerQueueSystem(),
    };
  }
  function cohort(
    id: string,
    lineId: string,
    from: string,
    to: string,
    weight: number,
    directionKey = "forward",
  ): TransitPassengerCohort {
    return {
      id,
      personTripId: id,
      travelerWeight: weight,
      lineId,
      directionKey,
      boardingStopId: from,
      alightingStopId: to,
      destinationRoadNodeId: "n:9,2",
      enqueuedTick: 0,
      transferLegs: [],
    };
  }

  test("scheduled dispatch respects fleet limit and records missed runs", () => {
    const s = setup("bus");
    const vehicles = new TransitVehicleSystem();
    const ops = new TransitOperationsSystem();
    ops.setFleetLimit(s.line, 1);
    for (let tick = 0; tick <= 45; tick++)
      ops.step(
        tick,
        s.network,
        vehicles,
        s.queues,
        s.graph,
        s.path,
        (e) => e.freeFlowTicks,
      );
    assert.equal(ops.snapshotLine(s.line).dispatchedRuns, 1);
    assert.ok(ops.snapshotLine(s.line).missedRuns >= 1);
    assert.equal(
      vehicles.listVehicles().filter((v) => v.lineId === s.line).length,
      1,
    );
  });

  test("vehicle dwells, boards finite capacity, moves, and alights", () => {
    const s = setup("bus");
    const vehicles = new TransitVehicleSystem();
    const ops = new TransitOperationsSystem();
    ops.setFleetLimit(s.line, 1);
    s.queues.enqueue(
      s.a,
      s.line,
      "forward",
      cohort("p1", s.line, s.a, s.b, 80),
    );
    for (let tick = 0; tick < 65; tick++)
      ops.step(
        tick,
        s.network,
        vehicles,
        s.queues,
        s.graph,
        s.path,
        (e) => e.freeFlowTicks,
      );
    const snap = ops.snapshotLine(s.line);
    assert.equal(snap.boardings, 60);
    assert.equal(snap.completedPassengerWeight, 60);
    assert.equal(s.queues.waitingWeight(s.a, s.line, "forward"), 20);
    assert.equal(snap.fareRevenue, 120);
  });

  test("surface transit creates real road load that enters traffic metrics", () => {
    const s = setup("tram");
    const vehicles = new TransitVehicleSystem();
    const ops = new TransitOperationsSystem();
    ops.setFleetLimit(s.line, 1);
    for (let tick = 0; tick < 20; tick++)
      ops.step(
        tick,
        s.network,
        vehicles,
        s.queues,
        s.graph,
        s.path,
        (e) => e.freeFlowTicks,
      );
    const loads = vehicles.edgeLoads();
    assert.ok(Object.values(loads).some((v) => v > 0));
    s.traffic.refreshMetrics(s.graph, loads);
    assert.ok(s.traffic.edgeMetrics.some((m) => m.weightedVehicles > 0));
  });

  test("bus is congestion-sensitive while metro is congestion-insulated", () => {
    const bus = setup("bus"),
      metro = setup("metro");
    const vb = new TransitVehicleSystem(),
      vm = new TransitVehicleSystem();
    const ob = new TransitOperationsSystem(),
      om = new TransitOperationsSystem();
    ob.setFleetLimit(bus.line, 1);
    om.setFleetLimit(metro.line, 1);
    const congested = (e: any) => e.freeFlowTicks * 4;
    for (let tick = 0; tick < 120; tick++) {
      ob.step(
        tick,
        bus.network,
        vb,
        bus.queues,
        bus.graph,
        bus.path,
        congested,
      );
      om.step(
        tick,
        metro.network,
        vm,
        metro.queues,
        metro.graph,
        metro.path,
        congested,
      );
    }
    assert.ok(ob.snapshotLine(bus.line).delayTicks > 0);
    assert.equal(om.snapshotLine(metro.line).delayTicks, 0);
  });

  test("BRT absorbs less congestion delay than ordinary bus", () => {
    const bus = setup("bus"),
      brt = setup("brt");
    const vb = new TransitVehicleSystem(),
      vr = new TransitVehicleSystem();
    const ob = new TransitOperationsSystem(),
      or = new TransitOperationsSystem();
    ob.setFleetLimit(bus.line, 1);
    or.setFleetLimit(brt.line, 1);
    const congested = (e: any) => e.freeFlowTicks * 4;
    for (let tick = 0; tick < 120; tick++) {
      ob.step(
        tick,
        bus.network,
        vb,
        bus.queues,
        bus.graph,
        bus.path,
        congested,
      );
      or.step(
        tick,
        brt.network,
        vr,
        brt.queues,
        brt.graph,
        brt.path,
        congested,
      );
    }
    assert.ok(
      or.snapshotLine(brt.line).delayTicks <
        ob.snapshotLine(bus.line).delayTicks,
    );
  });

  test("road deletion fails a surface run safely without stale load", () => {
    const s = setup("bus");
    const vehicles = new TransitVehicleSystem();
    const ops = new TransitOperationsSystem();
    ops.setFleetLimit(s.line, 1);
    for (let tick = 0; tick < 15; tick++)
      ops.step(
        tick,
        s.network,
        vehicles,
        s.queues,
        s.graph,
        s.path,
        (e) => e.freeFlowTicks,
      );
    s.roads.remove(5, 2);
    s.graph.rebuildIfNeeded(s.roads);
    for (let tick = 15; tick < 30; tick++)
      ops.step(
        tick,
        s.network,
        vehicles,
        s.queues,
        s.graph,
        s.path,
        (e) => e.freeFlowTicks,
      );
    assert.ok(ops.snapshotLine(s.line).failedRuns >= 1);
    assert.equal(Object.keys(vehicles.edgeLoads()).length, 0);
  });
});
