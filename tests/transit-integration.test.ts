import test from "node:test";
import assert from "node:assert/strict";
import { nearestSurvivorByOldIndex } from "../src/simulation/transit/PassengerQueueSystem.ts";
test("reverse route reorder prefers the preceding surviving stop on an equal-distance tie", () => {
  const transition = {
    lineId: "line",
    stopIdsBefore: ["A", "B", "C", "D"],
    stopIdsAfter: ["D", "B", "A"],
  };
  assert.equal(nearestSurvivorByOldIndex(transition, 2, "reverse"), "B");
});
import { TerrainGrid } from "../src/world/terrain/TerrainGrid.ts";
import { RoadSystem } from "../src/world/roads/RoadSystem.ts";
import { TreasurySystem } from "../src/simulation/treasury/TreasurySystem.ts";
import { TransportationGraph } from "../src/simulation/traffic/TransportationGraph.ts";
import { PathfindingSystem } from "../src/simulation/traffic/PathfindingSystem.ts";
import { TransitNetworkSystem } from "../src/simulation/transit/TransitNetworkSystem.ts";
import {
  MobilityScheduler,
  type MobilityPersonTrip,
} from "../src/simulation/mobility/MobilityScheduler.ts";
import { DemandSystem } from "../src/simulation/demand/DemandSystem.ts";
import { EconomySystem } from "../src/simulation/economy/EconomySystem.ts";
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
test("people who board at the last stop of a line reach the first one", () => {
  const s = scenario(20, 0, "brt"),
    m = new MobilityScheduler();
  const back = {
    ...trip,
    originRoadNodeId: trip.destinationRoadNodeId,
    destinationRoadNodeId: trip.originRoadNodeId,
  };
  let queued: string[] = [];
  for (let t = 0; t <= 600; t++) {
    m.tick({
      tick: t,
      roadGraph: s.graph,
      transit: s.transit,
      pathfinding: s.path,
      roadTravelTime: (e) => e.freeFlowTicks * 4,
      generateTrips: () => (t === 100 ? [back] : []),
      submitCarTrip: () => assert.fail("transit is faster"),
    });
    if (t === 100)
      queued = m.passengers.snapshot().queues.map((it) => it.directionKey);
  }
  assert.deepEqual(queued, ["reverse"]);
  assert.equal(m.snapshot().ridership, back.travelerWeight);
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
test("MOB-10 and 5R audit F1 treasury: a fare refunded after payout nets through the fiscal cursor, never credited twice", () => {
  const s = scenario(20, 2, "bus"),
    m = new MobilityScheduler(),
    treasury = new TreasurySystem(100000),
    economy = new EconomySystem();
  const stops = s.transit.listStops();
  const tax = { residential: 0, commercial: 0, industrial: 0, total: 0 };
  let creditedFares = 0;
  const settleStep = () => {
    const d = m.consumeFiscalDelta();
    creditedFares += d.fareRevenue;
    economy.settle(treasury, tax, 0, 0, d.operatingCost, d.fareRevenue);
  };
  const tick = (t: number) =>
    m.tick({
      tick: t,
      roadGraph: s.graph,
      transit: s.transit,
      pathfinding: s.path,
      roadTravelTime: (e) => e.freeFlowTicks,
      generateTrips: () => [],
      submitCarTrip: () => {},
    });
  assert.equal(
    m.passengers.enqueue(stops[0]!.id, s.line, "forward", {
      id: "transit-passenger:trip:1",
      personTripId: "trip:1",
      travelerWeight: 10,
      lineId: s.line,
      directionKey: "forward",
      boardingStopId: stops[0]!.id,
      alightingStopId: stops[1]!.id,
      destinationRoadNodeId: "n:13,2",
      enqueuedTick: 0,
      transferLegs: [],
    }),
    true,
  );
  tick(0);
  assert.equal(
    m.operations.snapshotLine(s.line).fareRevenue,
    20,
    "fixture: the cohort pays $20 at boarding",
  );
  assert.deepEqual(m.fareSettlementView(), {
    netFares: 20,
    creditedCursor: 0,
    pendingCredit: 20,
    refundOffset: 0,
  });
  settleStep();
  assert.deepEqual(m.fareSettlementView(), {
    netFares: 20,
    creditedCursor: 20,
    pendingCredit: 0,
    refundOffset: 0,
  });
  assert.equal(
    creditedFares,
    20,
    "fixture: the economy step credits the fare before the failure",
  );
  s.transit.setEnabled(s.line, false);
  tick(1);
  assert.equal(
    m.operations.snapshotLine(s.line).fareRevenue,
    0,
    "the failed run refunds the fare in the statistics",
  );
  assert.deepEqual(m.fareSettlementView(), {
    netFares: 0,
    creditedCursor: 20,
    pendingCredit: 0,
    refundOffset: 20,
  });
  settleStep();
  s.transit.setEnabled(s.line, true);
  let completed = false;
  for (let t = 2; t < 600 && !completed; t++) {
    tick(t);
    completed =
      m.operations.snapshotLine(s.line).completedPassengerWeight >= 10;
  }
  assert.ok(
    completed,
    "fixture: the requeued cohort completes after re-enable",
  );
  settleStep();
  assert.equal(m.operations.snapshotLine(s.line).fareRevenue, 20);
  assert.equal(
    creditedFares,
    20,
    "the treasury is credited exactly one $20 fare for the one completed trip",
  );
  assert.deepEqual(m.fareSettlementView(), {
    netFares: 20,
    creditedCursor: 20,
    pendingCredit: 0,
    refundOffset: 0,
  });
  assert.deepEqual(
    treasury.transactions
      .filter((row) => row.reason === "Transit fare revenue")
      .map((row) => row.amount),
    [20],
  );
  assert.ok(
    treasury.balance > 0,
    "fixture: settle ran against the real treasury throughout",
  );
});

// ---- 5R slice 1: depots, owned fleet units and timetabled operations.
{
  const {
    TransitFleetSystem,
    TransitOperationsSystem,
    CONTRACT_DEPOT_ID,
    validateTransitConsistency,
  } = await import("../src/simulation/transit/TransitOperationsSystem.ts");
  const { TransitVehicleSystem } =
    await import("../src/simulation/transit/TransitVehicleSystem.ts");
  const { PassengerQueueSystem } =
    await import("../src/simulation/transit/PassengerQueueSystem.ts");
  const { TransitPanelController } = await import("../src/ui/TransitPanel.ts");
  const { SimulationCore } =
    await import("../src/simulation/core/SimulationCore.ts");
  const { serializeCore, hydrateCore, serializeCoreV11 } =
    await import("../src/save/save.ts");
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
    assert.ok(view.missedSlots > 0, "slots older than one headway are dropped");
    assert.ok(
      view.missedSlots <= view.scheduledRuns,
      "genuine producer invariant: a slot can be missed at most once",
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
    assert.equal(hook(vehicle("v1", 0), line, "b", 100), 0);
    assert.equal(
      hook(vehicle("v2", 0), line, "b", 105),
      12,
      "gap 5 < 20 holds, capped at 12",
    );
    assert.equal(
      hook(vehicle("v3", 30), line, "b", 108),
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
    const b = core.transit.placeStop("surface_stop", 12, 2, core.treasury).id!;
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

  test("GOV-04 depot placement protects one settlement of base utility and civic costs", () => {
    const { core } = liveTransitCore();
    assert.ok(core.placeUtility("power", 6, 4).ok);
    assert.ok(core.placeServiceFacility("fire_station", 7, 4).ok);
    const price = 12_000;
    const oldReserve =
      core.utilities.operatingCost() + core.services.totalOperatingCost();
    core.setServiceFunding("fire", 115);
    const reserve =
      core.utilities.operatingCost() + core.services.totalOperatingCost();
    assert.ok(reserve > oldReserve);
    core.treasury.restore(price + reserve - 0.01, []);
    const before = serializeCore(core);
    const policy = core.transitDepotOperatingReserve();
    assert.equal(policy.utilityCost, core.utilities.operatingCost());
    assert.equal(policy.civicCost, core.services.totalOperatingCost());
    assert.equal(policy.required, reserve);
    assert.equal(
      core.placeTransitDepot("bus_depot", 5, 4).reason,
      "would breach operating reserve",
    );
    assert.deepEqual(serializeCore(core), before);
    const restored = hydrateCore(before);
    assert.deepEqual(restored.placeTransitDepot("bus_depot", 5, 4), {
      ok: false,
      cost: price,
      reason: "would breach operating reserve",
    });
    restored.treasury.restore(price + reserve, []);
    const result = restored.placeTransitDepot("bus_depot", 5, 4);
    assert.ok(result.ok);
    assert.ok(Math.abs(restored.treasury.balance - reserve) < 1e-8);
    assert.equal(restored.treasury.transactions.length, 1);
    assert.equal(restored.transitFleet.listDepots().length, 1);
    core.treasury.restore(price - 0.01, []);
    assert.equal(
      core.placeTransitDepot("bus_depot", 5, 4).reason,
      "insufficient funds",
    );
  });

  test("5R Save V12 round-trips fleet authority and continues identically", () => {
    const { core } = liveTransitCore();
    core.placeTransitDepot("bus_depot", 5, 4);
    core.step(180);
    const save = serializeCore(core);
    assert.equal(save.saveFormat, 1);
    assert.ok(save.transitFleet.units.length > 0);
    assert.ok(save.transitFleet.runs.length > 0);
    const restored = hydrateCore(structuredClone(save));
    assert.deepEqual(serializeCore(restored), save);
    core.step(120);
    restored.step(120);
    assert.deepEqual(serializeCore(restored), serializeCore(core));
  });

  // ---- 5R audit F2 (review follow-up): a disabled line is a real pause.
  // Parked units (ready / awaiting_bay) are frozen: no bay start, no condition
  // reset, no procurement. A unit already in maintenance may finish. Storage
  // held by a disabled line never starves an enabled line, and lowering the
  // fleet limit of a disabled line still retires idle units above it.
  function fleetFixture(units: ReturnType<typeof fleetUnit>[]) {
    const fleet = new TransitFleetSystem();
    const depotId = fleet.addDepot("bus_depot", 0, 0);
    fleet.restore({
      ...fleet.snapshot(),
      nextUnitId:
        units.reduce((max, u) => Math.max(max, Number(u.id.split(":")[1])), 0) +
        1,
      units: units.map((u) => ({ ...u, depotId })),
    });
    return { fleet, depotId };
  }
  function fleetUnit(
    id: string,
    lineId: string,
    state: "ready" | "awaiting_bay" | "maintenance",
    condition: number,
    remainingTicks = 0,
  ) {
    return {
      id,
      depotId: "",
      lineId,
      mode: "bus" as const,
      condition,
      state,
      remainingTicks,
      vehicleId: null as string | null,
      serviceStartTick: 0,
    };
  }
  const busLine = (id: string, enabled: boolean) => ({
    id,
    name: "",
    mode: "bus" as const,
    stopIds: ["s1", "s2"],
    headwayTicks: 30,
    fare: 0,
    enabled,
  });

  test("5R audit F2: disabled-line units are frozen for bays; maintenance already under way finishes", () => {
    const { fleet } = fleetFixture([
      fleetUnit("transit-unit:1", "line:a", "awaiting_bay", 30),
      fleetUnit("transit-unit:2", "line:a", "maintenance", 40, 5),
      fleetUnit("transit-unit:3", "line:b", "awaiting_bay", 30),
    ]);
    const lines = [busLine("line:a", false), busLine("line:b", true)];
    const limits = (id: string) => (id === "line:a" ? 2 : 1);
    const byId = (id: string) => fleet.listUnits().find((u) => u.id === id)!;
    fleet.prepare(0, lines, limits);
    assert.deepEqual(
      [
        byId("transit-unit:1").state,
        byId("transit-unit:1").condition,
        byId("transit-unit:1").remainingTicks,
      ],
      ["awaiting_bay", 30, 0],
      "awaiting unit of a disabled line takes no bay and keeps its worn condition",
    );
    assert.equal(
      byId("transit-unit:3").state,
      "maintenance",
      "enabled line unit takes the free bay instead of waiting behind the frozen one",
    );
    assert.equal(
      byId("transit-unit:2").remainingTicks,
      4,
      "unit already in maintenance counts down",
    );
    for (let t = 1; t < 5; t++) fleet.prepare(t, lines, limits);
    assert.deepEqual(
      [byId("transit-unit:2").state, byId("transit-unit:2").condition],
      ["ready", 100],
      "maintenance under way finishes while disabled",
    );
    assert.deepEqual(
      [byId("transit-unit:1").state, byId("transit-unit:1").condition],
      ["awaiting_bay", 30],
      "awaiting unit stays frozen while disabled",
    );
    fleet.prepare(
      5,
      [busLine("line:a", true), busLine("line:b", true)],
      limits,
    );
    assert.equal(
      byId("transit-unit:1").state,
      "maintenance",
      "re-enabled line awaiting unit now takes a bay",
    );
  });

  test("5R audit F2: an enabled line evicts the oldest idle disabled-line unit for depot room instead of a contract unit", () => {
    const parked = Array.from({ length: 12 }, (_, i) =>
      fleetUnit(`transit-unit:${i + 1}`, "line:a", "ready", 100),
    );
    const { fleet, depotId } = fleetFixture(parked);
    fleet.prepare(
      0,
      [busLine("line:a", false), busLine("line:b", true)],
      (id) => (id === "line:a" ? 12 : 1),
    );
    const bUnits = fleet.listUnits().filter((u) => u.lineId === "line:b");
    assert.equal(bUnits.length, 1, "enabled line is provisioned");
    assert.equal(
      bUnits[0]!.depotId,
      depotId,
      "enabled line gets the city depot slot, not a 1.5x contract unit",
    );
    assert.equal(
      fleet.listUnits().filter((u) => u.lineId === "line:a").length,
      11,
      "one parked unit retired to free the slot",
    );
    assert.equal(
      fleet.listUnits().some((u) => u.id === "transit-unit:1"),
      false,
      "oldest idle disabled-line unit (compareTransitIds order) is retired first",
    );
  });

  test("5R audit F2: lowering the fleet limit of a disabled line retires idle units above it", () => {
    const { fleet } = fleetFixture([
      fleetUnit("transit-unit:1", "line:a", "ready", 100),
      fleetUnit("transit-unit:2", "line:a", "ready", 100),
      fleetUnit("transit-unit:3", "line:a", "ready", 100),
    ]);
    const lines = [busLine("line:a", false)];
    let limitA = 3;
    const limits = () => limitA;
    fleet.prepare(0, lines, limits);
    assert.equal(
      fleet.listUnits().length,
      3,
      "fixture: three parked units at the limit",
    );
    limitA = 1;
    fleet.prepare(1, lines, limits);
    assert.deepEqual(
      fleet.listUnits().map((u) => u.id),
      ["transit-unit:1"],
      "surplus idle units retire newest-first even while disabled",
    );
    limitA = 0;
    fleet.prepare(2, lines, limits);
    assert.equal(
      fleet.listUnits().length,
      0,
      "limit 0 frees every idle unit of the disabled line",
    );
  });

  test("5R audit F2: removeStop auto-disable keeps the line fleet parked", () => {
    const { core, line } = liveTransitCore();
    core.mobility.operations.setFleetLimit(line, 2);
    core.step(60);
    const before = core.transitFleet
      .listUnits()
      .filter((u) => u.lineId === line)
      .map((u) => u.id);
    assert.equal(before.length, 2, "fixture: fleet provisioned");
    assert.equal(
      core.transit.removeStop(core.transit.listStops()[0]!.id),
      true,
    );
    assert.equal(
      core.transit.listLines().find((l) => l.id === line)!.enabled,
      false,
      "fixture: dropping below two stops auto-disables the line",
    );
    core.step(10);
    assert.deepEqual(
      core.transitFleet
        .listUnits()
        .filter((u) => u.lineId === line)
        .map((u) => u.id),
      before,
      "auto-disabled line keeps its units (released runs return to the parked fleet)",
    );
  });

  test("5R audit F2: a save taken while disabled with a unit still in service round-trips and the released unit returns to the fleet", () => {
    const { core, line } = liveTransitCore();
    core.mobility.operations.setFleetLimit(line, 2);
    for (
      let waited = 0;
      waited < 600 &&
      !core.transitFleet.listUnits().some((u) => u.state === "in_service");
      waited++
    )
      core.step(1);
    const inService = core.transitFleet
      .listUnits()
      .find((u) => u.state === "in_service")!;
    assert.ok(inService, "fixture: a unit is in service");
    core.transit.setEnabled(line, false);
    const save = serializeCore(core);
    assert.ok(
      save.transitFleet.units.some(
        (u) => u.id === inService.id && u.state === "in_service",
      ),
      "save carries the bound unit while the line is disabled",
    );
    const restored = hydrateCore(structuredClone(save));
    assert.deepEqual(
      serializeCore(restored),
      save,
      "round-trips while disabled with a bound run",
    );
    core.step(3);
    restored.step(3);
    for (const c of [core, restored]) {
      assert.equal(
        c.mobility.vehicles.activeCount(line),
        0,
        "the disabled line run fails",
      );
      assert.ok(
        c.transitFleet
          .listUnits()
          .some((u) => u.id === inService.id && u.state !== "in_service"),
        "the released unit returns to the disabled line fleet instead of being deleted",
      );
    }
    assert.deepEqual(
      serializeCore(restored),
      serializeCore(core),
      "continuation after load is identical",
    );
  });

  // ---- 5R audit F2+F5: the frozen disabled-line fleet must never trip the
  // `transit-consistent` kernel invariant (live core, checked every 10 ticks):
  // each soak runs 70+ ticks across cadence boundaries with the invariant on.
  test("5R audit F2+F5: repeated disable/re-enable soak never trips transit-consistent", () => {
    const { core, line } = liveTransitCore();
    assert.ok(
      core.kernel.invariants
        .list()
        .some((invariant) => invariant.id === "transit-consistent"),
      "fixture: invariant registered on the live core",
    );
    assert.ok(core.placeTransitDepot("bus_depot", 5, 4).ok);
    core.mobility.operations.setFleetLimit(line, 3);
    const stops = core.transit.listStops();
    assert.equal(
      core.mobility.passengers.enqueue(stops[0]!.id, line, "forward", {
        id: "transit-passenger:toggle1",
        personTripId: "toggle1",
        travelerWeight: 25,
        lineId: line,
        directionKey: "forward",
        boardingStopId: stops[0]!.id,
        alightingStopId: stops[1]!.id,
        destinationRoadNodeId: "n:12,3",
        enqueuedTick: core.clock.tick,
        transferLegs: [],
      }),
      true,
    );
    for (let cycle = 0; cycle < 3; cycle++) {
      core.transit.setEnabled(line, true);
      core.step(25);
      core.transit.setEnabled(line, false);
      core.step(25);
      assert.ok(
        core.transitFleet.listUnits().length > 0,
        "disabled ticks keep the fleet",
      );
    }
    core.transit.setEnabled(line, true);
    core.step(25);
    assert.ok(
      core.transitFleet.listUnits().length > 0,
      "fleet survives the toggle soak",
    );
  });

  test("5R audit F2+F5: storage eviction soak never trips transit-consistent", () => {
    const { core, line } = liveTransitCore();
    const placed = core.placeTransitDepot("bus_depot", 5, 4);
    assert.ok(placed.ok);
    core.mobility.operations.setFleetLimit(line, 12);
    for (
      let waited = 0;
      waited < 300 &&
      core.transitFleet.listUnits().filter((u) => u.lineId === line).length <
        12;
      waited++
    )
      core.step(1);
    assert.equal(
      core.transitFleet.listUnits().filter((u) => u.lineId === line).length,
      12,
      "fixture: depot filled by the first line fleet",
    );
    core.transit.setEnabled(line, false);
    for (
      let waited = 0;
      waited < 300 &&
      !core.transitFleet
        .listUnits()
        .filter((u) => u.lineId === line)
        .every((u) => u.state === "ready");
      waited++
    )
      core.step(1);
    const parked = core.transitFleet
      .listUnits()
      .filter((u) => u.lineId === line);
    assert.ok(
      parked.every((u) => u.depotId === placed.id && u.state === "ready"),
      "fixture: parked idle at the city depot",
    );
    const b = core.transit.createLine("bus", "B");
    core.transit.setLineStops(
      b,
      core.transit.listStops().map((s) => s.id),
    );
    core.transit.setHeadway(b, 30);
    core.mobility.operations.setFleetLimit(b, 2);
    core.transit.setEnabled(b, true);
    core.step(70);
    const bUnits = core.transitFleet.listUnits().filter((u) => u.lineId === b);
    assert.equal(bUnits.length, 2, "enabled line provisioned by eviction");
    assert.ok(
      bUnits.every((u) => u.depotId === placed.id),
      "enabled line units are city-depot units, not contract units",
    );
    assert.equal(
      core.transitFleet.listUnits().filter((u) => u.lineId === line).length,
      10,
      "two parked units evicted",
    );
    assert.equal(
      core.transitFleet.listUnits().some((u) => u.id === "transit-unit:1"),
      false,
      "oldest parked unit evicted first",
    );
    assert.equal(
      core.transitFleet.listUnits().some((u) => u.id === "transit-unit:2"),
      false,
      "second-oldest parked unit evicted second",
    );
  });

  test("5R audit F2+F5: fleet-limit retirement on a disabled line never trips transit-consistent", () => {
    const { core, line } = liveTransitCore();
    assert.ok(core.placeTransitDepot("bus_depot", 5, 4).ok);
    core.mobility.operations.setFleetLimit(line, 3);
    core.step(1);
    assert.equal(
      core.transitFleet.listUnits().filter((u) => u.lineId === line).length,
      3,
      "fixture: three units provisioned",
    );
    core.transit.setEnabled(line, false);
    core.mobility.operations.setFleetLimit(line, 1);
    core.step(70);
    assert.deepEqual(
      core.transitFleet
        .listUnits()
        .filter((u) => u.lineId === line)
        .map((u) => u.id),
      ["transit-unit:1"],
      "surplus idle units retired newest-first while disabled",
    );
    core.mobility.operations.setFleetLimit(line, 0);
    core.step(70);
    assert.equal(
      core.transitFleet.listUnits().filter((u) => u.lineId === line).length,
      0,
      "limit 0 frees the disabled line fleet",
    );
  });

  test("5R audit F2+F5: save/load while disabled soaks 70 ticks past cadence boundaries without tripping transit-consistent", () => {
    const { core, line } = liveTransitCore();
    core.mobility.operations.setFleetLimit(line, 2);
    for (
      let waited = 0;
      waited < 600 &&
      !core.transitFleet.listUnits().some((u) => u.state === "in_service");
      waited++
    )
      core.step(1);
    const inService = core.transitFleet
      .listUnits()
      .find((u) => u.state === "in_service")!;
    assert.ok(inService, "fixture: a unit is in service");
    core.transit.setEnabled(line, false);
    const save = serializeCore(core);
    const restored = hydrateCore(structuredClone(save));
    assert.deepEqual(
      serializeCore(restored),
      save,
      "round-trips while disabled with a bound run",
    );
    assert.equal(
      restored.transit.listLines().find((l) => l.id === line)!.enabled,
      false,
      "restored line stays disabled",
    );
    core.step(70);
    restored.step(70);
    assert.deepEqual(
      serializeCore(restored),
      serializeCore(core),
      "continuation identical across cadence boundaries",
    );
    assert.ok(
      restored.transitFleet
        .listUnits()
        .some((u) => u.id === inService.id && u.state !== "in_service"),
      "released unit is back in the parked fleet after load",
    );
  });

  test("bulldozing a road under a moving transit run settles it so an immediate save reloads and continues identically", () => {
    const { core, line } = liveTransitCore();
    let vehicle = core.mobility.vehicles
      .listVehicles()
      .find((v) => v.state === "moving" && v.roadEdgeIds.length > 0);
    for (let ticks = 0; ticks < 300 && !vehicle; ticks++) {
      core.step(1);
      vehicle = core.mobility.vehicles
        .listVehicles()
        .find((v) => v.state === "moving" && v.roadEdgeIds.length > 0);
    }
    assert.ok(vehicle, "fixture has a moving surface transit run");
    const vehicleId = vehicle.id;
    assert.equal(core.mobility.operations.snapshotLine(line).failedRuns, 0);
    let demolished = false;
    for (const edgeId of vehicle.roadEdgeIds) {
      const match = /^e:n:(-?\d+),(-?\d+)>n:(-?\d+),(-?\d+)$/.exec(edgeId);
      if (!match) continue;
      for (const cell of [
        { x: Number(match[1]), y: Number(match[2]) },
        { x: Number(match[3]), y: Number(match[4]) },
      ]) {
        if (core.bulldozeAt(cell.x, cell.y).kind === "road") {
          demolished = true;
          break;
        }
      }
      if (demolished) break;
    }
    assert.ok(
      demolished,
      "fixture demolishes a road cell named by the moving run",
    );

    // The settle happens in the bulldoze call itself, before any further tick.
    assert.equal(
      core.mobility.vehicles.getVehicle(vehicleId),
      undefined,
      "the named run fails in the bulldoze call",
    );
    assert.equal(
      core.mobility.operations.snapshotLine(line).failedRuns,
      1,
      "the failed run is counted in the bulldoze call",
    );
    assert.equal(
      core.transitFleet
        .listUnits()
        .some((unit) => unit.vehicleId === vehicleId),
      false,
      "the fleet unit is released in the bulldoze call",
    );
    for (const surviving of core.mobility.vehicles.listVehicles())
      assert.ok(
        surviving.roadEdgeIds.every((edgeId) =>
          core.transportationGraph.getEdge(edgeId),
        ),
        `surviving run ${surviving.id} names only live edges`,
      );

    const save = serializeCore(core);
    const restored = hydrateCore(structuredClone(save));
    assert.deepEqual(
      serializeCore(restored),
      save,
      "a save taken right after the demolition round-trips",
    );
    core.step(120);
    restored.step(120);
    assert.deepEqual(
      serializeCore(restored),
      serializeCore(core),
      "save -> load -> continue matches the unsaved run",
    );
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
    assert.equal(serializeCore(migrated).saveFormat, 1);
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

  test("5R audit F3: a genuine busy-city save still round-trips and continues identically", () => {
    const { core, line } = liveTransitCore();
    core.placeTransitDepot("bus_depot", 5, 4);
    core.mobility.operations.setFleetLimit(line, 3);
    const stops = core.transit.listStops();
    assert.equal(
      core.mobility.passengers.enqueue(stops[0]!.id, line, "forward", {
        id: "transit-passenger:busy1",
        personTripId: "busy1",
        travelerWeight: 25,
        lineId: line,
        directionKey: "forward",
        boardingStopId: stops[0]!.id,
        alightingStopId: stops[1]!.id,
        destinationRoadNodeId: "n:12,3",
        enqueuedTick: core.clock.tick,
        transferLegs: [],
      }),
      true,
    );
    let busy = false;
    for (let waited = 0; waited < 300 && !busy; waited++) {
      core.step(1);
      busy = core.mobility.vehicles
        .listVehicles()
        .some((v) => v.state === "moving" && v.onboard.length > 0);
    }
    assert.ok(
      busy,
      "fixture: a vehicle is moving with the manual cohort aboard",
    );
    assert.ok(
      core.transitFleet.listUnits().length >= 3,
      "fixture: depot fleet is provisioned",
    );
    assert.ok(
      core.transitFleet.snapshot().schedules.some((s) => s.arrivals > 0),
      "fixture: schedule counters have recorded arrivals",
    );
    const save = serializeCore(core);
    const restored = hydrateCore(structuredClone(save));
    assert.deepEqual(serializeCore(restored), save);
    core.step(240);
    restored.step(240);
    assert.deepEqual(serializeCore(restored), serializeCore(core));
  });

  test("5R audit F3: forged fleet saves are rejected at hydration and leave the live core untouched", () => {
    const { core } = liveTransitCore();
    assert.equal(
      core.paintZone([{ x: 5, y: 5 }], "residential").painted,
      1,
      "fixture: a zoned cell to forge onto",
    );
    assert.ok(
      core.utilities.placeFacility("power", 7, 4, core.treasury).ok,
      "fixture: a utility cell to forge onto",
    );
    core.placeTransitDepot("bus_depot", 5, 4);
    core.step(180);
    for (
      let waited = 0;
      waited < 300 &&
      !core.transitFleet.listUnits().some((u) => u.state === "ready");
      waited++
    )
      core.step(1);
    const pristine = serializeCore(core);
    type MutableSave = {
      transitFleet: {
        nextDepotId: number;
        nextUnitId: number;
        depots: { id: string; x: number; y: number }[];
        units: {
          id: string;
          mode: string;
          lineId: string;
          condition: number;
          state: string;
        }[];
        runs: { lineId: string; slotTick: number; departedTick: number }[];
        schedules: {
          scheduledRuns: number;
          missedSlots: number;
          arrivals: number;
          onTimeArrivals: number;
        }[];
        lastArrivals: { key: string; tick: number }[];
      };
      transit: {
        mobility: {
          operations: {
            lines: { fleetLimit: number; dispatchedRuns: number }[];
          };
        };
      };
    };
    const fixture = pristine.transitFleet;
    assert.ok(
      fixture.depots.length > 0 &&
        fixture.units.length > 0 &&
        fixture.runs.length > 0 &&
        fixture.schedules.length > 0 &&
        fixture.lastArrivals.length > 0,
      "fixture: depots, units, runs, schedules and arrivals all exist to forge",
    );
    assert.ok(
      pristine.transitFleet.units.some((u) => u.state === "ready"),
      "fixture: a ready unit exists for the condition forgery",
    );
    const readyIndex = pristine.transitFleet.units.findIndex(
      (u) => u.state === "ready",
    );
    const forgedCases: [string, (draft: MutableSave) => void][] = [
      [
        "two depots on one cell",
        (d) => {
          d.transitFleet.depots.push({
            ...d.transitFleet.depots[0]!,
            id: "transit-depot:99",
          });
          d.transitFleet.nextDepotId = 100;
        },
      ],
      [
        "depot on a zoned cell",
        (d) => {
          d.transitFleet.depots[0]!.x = 5;
          d.transitFleet.depots[0]!.y = 5;
        },
      ],
      [
        "depot on a utility facility cell",
        (d) => {
          d.transitFleet.depots[0]!.x = 7;
          d.transitFleet.depots[0]!.y = 4;
        },
      ],
      [
        "unit with a forged mode",
        (d) => {
          d.transitFleet.units[0]!.mode = "hovercraft";
        },
      ],
      [
        "run naming a different line than its unit",
        (d) => {
          d.transitFleet.runs[0]!.lineId = "transit-line:999";
        },
      ],
      [
        "unit naming a missing line",
        (d) => {
          d.transitFleet.units[0]!.lineId = "transit-line:999";
        },
      ],
      [
        "on-time arrivals exceeding arrivals",
        (d) => {
          d.transitFleet.schedules[0]!.arrivals = 1;
          d.transitFleet.schedules[0]!.onTimeArrivals = 999;
        },
      ],
      [
        "fractional schedule counter",
        (d) => {
          d.transitFleet.schedules[0]!.scheduledRuns += 0.5;
        },
      ],
      [
        "missed slots exceeding scheduled runs",
        (d) => {
          d.transitFleet.schedules[0]!.missedSlots =
            d.transitFleet.schedules[0]!.scheduledRuns + 5;
        },
      ],
      [
        "duplicate arrival-history keys",
        (d) => {
          d.transitFleet.lastArrivals.push({
            ...d.transitFleet.lastArrivals[0]!,
          });
        },
      ],
      [
        "fractional run slot tick",
        (d) => {
          d.transitFleet.runs[0]!.slotTick += 0.5;
          d.transitFleet.runs[0]!.departedTick += 0.5;
        },
      ],
      [
        "unit id counter reset onto live units",
        (d) => {
          d.transitFleet.nextUnitId = 1;
        },
      ],
      [
        "depot id counter reset onto a live depot",
        (d) => {
          d.transitFleet.nextDepotId = 1;
        },
      ],
      [
        "ready unit below dispatch condition",
        (d) => {
          d.transitFleet.units[readyIndex]!.condition = 10;
        },
      ],
      [
        "negative operations fleet limit",
        (d) => {
          d.transit.mobility.operations.lines[0]!.fleetLimit = -3;
        },
      ],
      [
        "fractional operations dispatch counter",
        (d) => {
          d.transit.mobility.operations.lines[0]!.dispatchedRuns += 0.5;
        },
      ],
    ];
    for (const [name, forge] of forgedCases) {
      const draft = structuredClone(pristine) as unknown as MutableSave;
      forge(draft);
      assert.throws(() => hydrateCore(draft), `${name} must be rejected`);
    }
    assert.deepEqual(
      serializeCore(core),
      pristine,
      "rejected forgeries leave the live core exactly as it was",
    );
  });

  test("5R audit F3: fleet restore rejects a forged mode without committing candidate state", () => {
    const fleet = new TransitFleetSystem();
    fleet.addDepot("bus_depot", 0, 0);
    const before = fleet.snapshot();
    const draft = structuredClone(before) as unknown as {
      nextUnitId: number;
      units: {
        id: string;
        depotId: string;
        lineId: string;
        mode: string;
        condition: number;
        state: string;
        remainingTicks: number;
        vehicleId: string | null;
        serviceStartTick: number;
      }[];
    };
    draft.units.push({
      id: "transit-unit:1",
      depotId: "transit-depot:1",
      lineId: "transit-line:1",
      mode: "hovercraft",
      condition: 100,
      state: "ready",
      remainingTicks: 0,
      vehicleId: null,
      serviceStartTick: 0,
    });
    draft.nextUnitId = 2;
    assert.throws(
      () => fleet.restore(draft as never),
      "a hovercraft unit must be rejected",
    );
    assert.deepEqual(fleet.snapshot(), before);
  });

  test("5R audit: unit and depot listings use numeric id order", () => {
    const fleet = new TransitFleetSystem();
    fleet.restore({
      contractCapacity: 6,
      nextDepotId: 11,
      nextUnitId: 12,
      depots: [
        { id: "transit-depot:10", type: "bus_depot", x: 2, y: 0 },
        { id: "transit-depot:2", type: "bus_depot", x: 1, y: 0 },
        { id: "transit-depot:1", type: "bus_depot", x: 0, y: 0 },
      ],
      units: [10, 2, 1, 11].map((n) => ({
        id: `transit-unit:${n}`,
        depotId: CONTRACT_DEPOT_ID,
        lineId: "transit-line:1",
        mode: "bus" as const,
        condition: 100,
        state: "ready" as const,
        remainingTicks: 0,
        vehicleId: null,
        serviceStartTick: 0,
      })),
      runs: [],
      schedules: [
        {
          lineId: "transit-line:1",
          pendingSlots: [],
          scheduledRuns: 3,
          missedSlots: 3,
          lateDepartures: 0,
          departureLatenessTicks: 0,
          unitShortTicks: 0,
          arrivals: 0,
          onTimeArrivals: 0,
          arrivalLatenessTicks: 0,
          bunchedArrivals: 0,
          holdTicks: 0,
          leftBehindWeight: 0,
          unitShortfall: 0,
        },
      ],
      lastArrivals: [],
    });
    assert.deepEqual(
      fleet.listUnits().map((u) => u.id),
      [
        "transit-unit:1",
        "transit-unit:2",
        "transit-unit:10",
        "transit-unit:11",
      ],
    );
    assert.deepEqual(
      fleet.listDepots().map((d) => d.id),
      ["transit-depot:1", "transit-depot:2", "transit-depot:10"],
    );
  });

  test("5R audit: a schedule with missedSlots equal to scheduledRuns restores (genuine boundary)", () => {
    const fleet = new TransitFleetSystem();
    fleet.restore({
      contractCapacity: 6,
      nextDepotId: 1,
      nextUnitId: 1,
      depots: [],
      units: [],
      runs: [],
      schedules: [
        {
          lineId: "transit-line:1",
          pendingSlots: [],
          scheduledRuns: 3,
          missedSlots: 3,
          lateDepartures: 0,
          departureLatenessTicks: 0,
          unitShortTicks: 0,
          arrivals: 0,
          onTimeArrivals: 0,
          arrivalLatenessTicks: 0,
          bunchedArrivals: 0,
          holdTicks: 0,
          leftBehindWeight: 0,
          unitShortfall: 0,
        },
      ],
      lastArrivals: [],
    });
    assert.equal(fleet.lineView("transit-line:1").missedSlots, 3);
  });

  test("5R audit: fleet restore accepts an omitted vehicleId as null, but not on an in-service unit", () => {
    const unit = {
      id: "transit-unit:1",
      depotId: CONTRACT_DEPOT_ID,
      lineId: "transit-line:1",
      mode: "bus" as const,
      condition: 100,
      state: "ready" as const,
      remainingTicks: 0,
      vehicleId: null as string | null,
      serviceStartTick: 0,
    };
    const omitted = structuredClone(unit);
    delete (omitted as { vehicleId?: string | null }).vehicleId;
    const fleet = new TransitFleetSystem();
    fleet.restore({
      contractCapacity: 6,
      nextDepotId: 1,
      nextUnitId: 2,
      depots: [],
      units: [omitted] as never,
      runs: [],
      schedules: [],
      lastArrivals: [],
    });
    assert.equal(
      fleet.listUnits()[0]!.vehicleId,
      null,
      "absent vehicleId normalizes to null (JSON round trips drop undefined)",
    );
    const omittedService = structuredClone({
      ...unit,
      state: "in_service" as const,
      vehicleId: "transit-vehicle:1",
    });
    delete (omittedService as { vehicleId?: string | null }).vehicleId;
    assert.throws(
      () =>
        new TransitFleetSystem().restore({
          contractCapacity: 6,
          nextDepotId: 1,
          nextUnitId: 2,
          depots: [],
          units: [omittedService] as never,
          runs: [
            {
              vehicleId: "transit-vehicle:1",
              unitId: "transit-unit:1",
              lineId: "transit-line:1",
              slotTick: 0,
              departedTick: 0,
            },
          ],
          schedules: [],
          lastArrivals: [],
        }),
      "an in-service unit without a vehicle binding is still rejected",
    );
  });

  test("5R audit F6: fleet retirement follows numeric unit order, not plain string order", () => {
    const fleet = new TransitFleetSystem();
    const units = Array.from({ length: 12 }, (_, i) => ({
      id: `transit-unit:${i + 1}`,
      depotId: CONTRACT_DEPOT_ID,
      lineId: "transit-line:1",
      mode: "bus" as const,
      condition: 100,
      state: "ready" as const,
      remainingTicks: 0,
      vehicleId: null,
      serviceStartTick: 0,
    }));
    fleet.restore({
      contractCapacity: 12,
      nextDepotId: 1,
      nextUnitId: 13,
      depots: [],
      units,
      runs: [],
      schedules: [
        {
          lineId: "transit-line:1",
          pendingSlots: [],
          scheduledRuns: 0,
          missedSlots: 0,
          lateDepartures: 0,
          departureLatenessTicks: 0,
          unitShortTicks: 0,
          arrivals: 0,
          onTimeArrivals: 0,
          arrivalLatenessTicks: 0,
          bunchedArrivals: 0,
          holdTicks: 0,
          leftBehindWeight: 0,
          unitShortfall: 0,
        },
      ],
      lastArrivals: [],
    });
    const line = {
      id: "transit-line:1",
      name: "",
      mode: "bus",
      stopIds: ["a", "b"],
      headwayTicks: 20,
      fare: 0,
      enabled: true,
    } as const;
    fleet.prepare(0, [line], () => 10);
    const remaining = fleet
      .listUnits()
      .map((u) => Number(u.id.split(":").pop()))
      .sort((a, b) => a - b);
    assert.deepEqual(
      remaining,
      [1, 2, 3, 4, 5, 6, 7, 8, 9, 10],
      "surplus retirement removes the highest numeric ids first",
    );
  });

  test("5R audit F6: prepare stays within a generous budget at 480 units", () => {
    const fleet = new TransitFleetSystem();
    const units: {
      id: string;
      depotId: string;
      lineId: string;
      mode: string;
      condition: number;
      state: string;
      remainingTicks: number;
      vehicleId: string | null;
      serviceStartTick: number;
    }[] = [];
    const schedules: {
      lineId: string;
      pendingSlots: number[];
      scheduledRuns: number;
      missedSlots: number;
      lateDepartures: number;
      departureLatenessTicks: number;
      unitShortTicks: number;
      arrivals: number;
      onTimeArrivals: number;
      arrivalLatenessTicks: number;
      bunchedArrivals: number;
      holdTicks: number;
      leftBehindWeight: number;
      unitShortfall: number;
    }[] = [];
    const lines: {
      id: string;
      name: string;
      mode: "bus";
      stopIds: string[];
      headwayTicks: number;
      fare: number;
      enabled: boolean;
    }[] = [];
    let serial = 0;
    for (let l = 1; l <= 40; l++) {
      const lineId = `transit-line:${l}`;
      lines.push({
        id: lineId,
        name: "",
        mode: "bus",
        stopIds: ["a", "b"],
        headwayTicks: 20,
        fare: 0,
        enabled: true,
      });
      schedules.push({
        lineId,
        pendingSlots: [],
        scheduledRuns: 0,
        missedSlots: 0,
        lateDepartures: 0,
        departureLatenessTicks: 0,
        unitShortTicks: 0,
        arrivals: 0,
        onTimeArrivals: 0,
        arrivalLatenessTicks: 0,
        bunchedArrivals: 0,
        holdTicks: 0,
        leftBehindWeight: 0,
        unitShortfall: 0,
      });
      for (let u = 0; u < 12; u++)
        units.push({
          id: `transit-unit:${++serial}`,
          depotId: CONTRACT_DEPOT_ID,
          lineId,
          mode: "bus",
          condition: 100,
          state: "ready",
          remainingTicks: 0,
          vehicleId: null,
          serviceStartTick: 0,
        });
    }
    fleet.restore({
      contractCapacity: 6,
      nextDepotId: 1,
      nextUnitId: serial + 1,
      depots: [],
      units: units as never,
      runs: [],
      schedules: schedules as never,
      lastArrivals: [],
    });
    fleet.prepare(0, lines, () => 12);
    const start = performance.now();
    for (let i = 0; i < 20; i++) fleet.prepare(i + 1, lines, () => 12);
    const elapsed = performance.now() - start;
    assert.equal(
      fleet.listUnits().length,
      480,
      "fixture: every prepare kept the full fleet",
    );
    assert.ok(
      elapsed < 1000,
      `20 prepare() calls at 480 units took ${elapsed.toFixed(1)}ms; budget is 1000ms with generous headroom over the code-unit comparator`,
    );
  });

  // ---- 5R audit F5: the `transit-consistent` kernel invariant.
  type CohortDraft = {
    id: string;
    lineId: string;
    directionKey: string;
    boardingStopId: string;
    alightingStopId: string;
    travelerWeight: number;
    transferLegs: {
      lineId: string;
      directionKey: string;
      boardingStopId: string;
      alightingStopId: string;
    }[];
  };
  type MutableTransitInput = {
    network: {
      stops: { id: string }[];
      lines: { id: string; mode: string; fare: number; stopIds: string[] }[];
    };
    fleet: {
      contractCapacity: number;
      nextDepotId: number;
      nextUnitId: number;
      depots: { id: string; type: string; x: number; y: number }[];
      units: {
        id: string;
        depotId: string;
        lineId: string;
        mode: string;
        condition: number;
        state: string;
        remainingTicks: number;
        vehicleId: string | null;
        serviceStartTick: number;
      }[];
      runs: { vehicleId: string; unitId: string; lineId: string }[];
      schedules: {
        lineId: string;
        scheduledRuns: number;
        missedSlots: number;
        arrivals: number;
        onTimeArrivals: number;
        bunchedArrivals: number;
      }[];
      lastArrivals: { key: string; tick: number }[];
    };
    operations: {
      lines: {
        lineId: string;
        boardings: number;
        completedPassengerWeight: number;
        fareRevenue: number;
      }[];
    };
    vehicles: {
      nextVehicleId: number;
      vehicles: {
        id: string;
        lineId: string;
        mode: string;
        stopIndex: number;
        onboard: CohortDraft[];
      }[];
    };
    passengers: {
      nextSplitId: number;
      queues: {
        stopId: string;
        lineId: string;
        directionKey: string;
        cohorts: CohortDraft[];
      }[];
    };
    fareBaselines?: {
      lineId: string;
      fare: number;
      boardings: number;
      fareRevenue: number;
    }[];
  };
  function transitConsistencyInput(core: InstanceType<typeof SimulationCore>) {
    return {
      network: core.transit.snapshot(),
      fleet: core.transitFleet.snapshot(),
      operations: core.mobility.operations.snapshotState(),
      vehicles: core.mobility.vehicles.snapshotState(),
      passengers: core.mobility.passengers.snapshot(),
      fareBaselines: core.mobility.operations.fareBaselinesSnapshot(),
      passengerBaselines: core.mobility.operations.passengerBaselinesSnapshot(),
    };
  }
  function busyTransitCore() {
    const { core, line } = liveTransitCore();
    assert.ok(
      core.placeTransitDepot("bus_depot", 5, 4).ok,
      "fixture: depot placed",
    );
    core.mobility.operations.setFleetLimit(line, 3);
    const stops = core.transit.listStops();
    const cohort = (
      id: string,
      weight: number,
      from: string,
      to: string,
      directionKey: string,
    ) => ({
      id,
      personTripId: id,
      travelerWeight: weight,
      lineId: line,
      directionKey,
      boardingStopId: from,
      alightingStopId: to,
      destinationRoadNodeId: "n:12,3",
      enqueuedTick: core.clock.tick,
      transferLegs: [],
    });
    assert.equal(
      core.mobility.passengers.enqueue(
        stops[0]!.id,
        line,
        "forward",
        cohort(
          "transit-passenger:f5a",
          150,
          stops[0]!.id,
          stops[1]!.id,
          "forward",
        ),
      ),
      true,
      "fixture: forward cohort queued",
    );
    assert.equal(
      core.mobility.passengers.enqueue(
        stops[1]!.id,
        line,
        "reverse",
        cohort(
          "transit-passenger:f5b",
          40,
          stops[1]!.id,
          stops[0]!.id,
          "reverse",
        ),
      ),
      true,
      "fixture: reverse cohort queued",
    );
    let busy = false;
    for (let waited = 0; waited < 600 && !busy; waited++) {
      core.step(1);
      busy =
        core.mobility.vehicles
          .listVehicles()
          .some((v) => v.state === "moving" && v.onboard.length > 0) &&
        core.transitFleet.listUnits().some((u) => u.state === "in_service");
    }
    assert.ok(
      busy,
      "fixture: a vehicle is moving with riders aboard and its unit in service",
    );
    return { core, line };
  }

  test("5R audit F7: slot boundary - a slot exactly one headway old departs, one tick older misses", () => {
    const line = {
      id: "transit-line:slot",
      name: "",
      mode: "bus",
      stopIds: ["a", "b"],
      headwayTicks: 20,
      fare: 0,
      enabled: true,
    } as const;
    const atBoundary = new TransitFleetSystem();
    atBoundary.prepare(0, [line], () => 1);
    const boundaryVehicles = new TransitVehicleSystem();
    const boundaryLedger = {
      nextDispatchTick: 80,
      dispatchedRuns: 0,
      missedRuns: 0,
      fleetLimit: 1,
    };
    atBoundary.dispatchLine(line, 100, boundaryLedger, boundaryVehicles);
    assert.equal(
      boundaryVehicles.activeCount(line.id),
      1,
      "age == headway (100 - 80 = 20) still departs",
    );
    assert.equal(boundaryLedger.dispatchedRuns, 1);
    assert.equal(boundaryLedger.missedRuns, 0);
    const boundaryView = atBoundary.lineView(line.id);
    assert.equal(boundaryView.missedSlots, 0);
    assert.equal(
      boundaryView.lateDepartures,
      1,
      "the boundary departure is late by exactly one headway",
    );
    assert.equal(boundaryView.meanDepartureLateness, 20);

    const pastBoundary = new TransitFleetSystem();
    const missedVehicles = new TransitVehicleSystem();
    const missedLedger = {
      nextDispatchTick: 79,
      dispatchedRuns: 0,
      missedRuns: 0,
      fleetLimit: 1,
    };
    pastBoundary.dispatchLine(line, 100, missedLedger, missedVehicles);
    assert.equal(
      missedLedger.missedRuns,
      1,
      "age == headway + 1 (100 - 79 = 21) misses the slot",
    );
    assert.equal(
      missedLedger.dispatchedRuns,
      0,
      "with no unit free the fresh slot waits short instead of departing",
    );
    assert.equal(missedVehicles.activeCount(line.id), 0);
    const missedView = pastBoundary.lineView(line.id);
    assert.equal(missedView.missedSlots, 1);
    assert.equal(
      missedView.scheduledRuns,
      2,
      "both the missed slot and the fresh pending slot were scheduled",
    );
  });

  test("5R audit F5: the live core registers transit-consistent and a genuine busy city passes it", () => {
    const { core, line } = busyTransitCore();
    assert.ok(
      core.kernel.invariants
        .list()
        .some((invariant) => invariant.id === "transit-consistent"),
      "the live core registers the transit invariant",
    );
    assert.doesNotThrow(
      () => validateTransitConsistency(transitConsistencyInput(core)),
      "genuine busy state passes the pure validator",
    );
    const ops = core.mobility.operations.snapshotLine(line);
    assert.ok(
      ops.boardings > 0 && ops.fareRevenue > 0,
      "fixture: boardings and fares have actually accrued",
    );
    assert.ok(
      Math.abs(ops.fareRevenue - ops.boardings * 2) <=
        1e-6 * Math.max(1, ops.fareRevenue),
      "at the constant $2 fare the ledger matches boardings x fare",
    );
  });

  test("5R audit F5: transit-consistent rejects each forged relation", () => {
    const { core } = busyTransitCore();
    // busyTransitCore stops at the first moving vehicle, so the other procured units are still ready.
    assert.ok(
      core.transitFleet.listUnits().some((u) => u.state === "ready"),
      "fixture: a ready unit exists",
    );
    assert.ok(
      core.mobility.vehicles.listVehicles().some((v) => v.onboard.length > 0),
      "fixture: a vehicle carries riders",
    );
    // A waiting cohort must exist for the queue forgeries (the 150-weight cohort leaves a remainder queued).
    if (core.mobility.passengers.snapshot().queues.length === 0) {
      const stops = core.transit.listStops();
      const line = core.transit.listLines()[0]!.id;
      assert.equal(
        core.mobility.passengers.enqueue(stops[0]!.id, line, "forward", {
          id: "transit-passenger:f5wait",
          personTripId: "transit-passenger:f5wait",
          travelerWeight: 5,
          lineId: line,
          directionKey: "forward",
          boardingStopId: stops[0]!.id,
          alightingStopId: stops[1]!.id,
          destinationRoadNodeId: "n:12,3",
          enqueuedTick: core.clock.tick,
          transferLegs: [],
        }),
        true,
        "fixture: a cohort is waiting",
      );
    }
    const genuine = transitConsistencyInput(core);
    assert.doesNotThrow(() => validateTransitConsistency(genuine));
    const draft = (): MutableTransitInput =>
      structuredClone(genuine) as unknown as MutableTransitInput;
    const readyIndex = genuine.fleet.units.findIndex(
      (u) => u.state === "ready",
    );
    const depotId = genuine.fleet.depots[0]!.id;
    const forgedCases: [string, (d: MutableTransitInput) => void, RegExp][] = [
      [
        "unit naming a missing line",
        (d) => {
          d.fleet.units[0]!.lineId = "transit-line:999";
        },
        /unit .*unknown line/,
      ],
      [
        "unit at a missing depot",
        (d) => {
          d.fleet.units[0]!.depotId = "transit-depot:999";
        },
        /unit .*unknown depot/,
      ],
      [
        "run bound to a missing vehicle",
        (d) => {
          const run = d.fleet.runs[0]!;
          run.vehicleId = "transit-vehicle:999";
          d.fleet.units.find((u) => u.vehicleId !== null)!.vehicleId =
            "transit-vehicle:999";
        },
        /run .*unknown vehicle/,
      ],
      [
        "vehicle naming a missing line",
        (d) => {
          d.vehicles.vehicles[0]!.lineId = "transit-line:999";
        },
        /vehicle .*unknown line/,
      ],
      [
        "onboard cohort alighting at a missing stop",
        (d) => {
          const vehicle = d.vehicles.vehicles.find(
            (v) => v.onboard.length > 0,
          )!;
          vehicle.onboard[0]!.alightingStopId = "transit-stop:999";
        },
        /onboard cohort .*unknown stop/,
      ],
      [
        "queue at a missing stop",
        (d) => {
          const queue = d.passengers.queues[0]!;
          queue.stopId = "transit-stop:999";
          queue.cohorts.forEach((c) => {
            c.boardingStopId = "transit-stop:999";
          });
        },
        /queue .*unknown stop/,
      ],
      [
        "duplicate passenger cohort (queued twice)",
        (d) => {
          const queue = d.passengers.queues[0]!;
          queue.cohorts.push({ ...queue.cohorts[0]!, transferLegs: [] });
        },
        /duplicate passenger cohort/,
      ],
      [
        "fare ledger above boardings x fare",
        (d) => {
          d.operations.lines[0]!.fareRevenue += 100;
        },
        /fare/,
      ],
      [
        "negative fare ledger",
        (d) => {
          d.operations.lines[0]!.fareRevenue = -1;
        },
        /fare/,
      ],
      [
        "completed weight exceeding boarded weight",
        (d) => {
          d.operations.lines[0]!.completedPassengerWeight =
            d.operations.lines[0]!.boardings + 500;
        },
        /boarded|completed/,
      ],
      [
        "depot storing more units than its storage",
        (d) => {
          for (let i = 0; i < 13; i++) {
            d.fleet.units.push({
              id: `transit-unit:${900 + i}`,
              depotId,
              lineId: d.fleet.units[0]!.lineId,
              mode: "bus",
              condition: 100,
              state: "ready",
              remainingTicks: 0,
              vehicleId: null,
              serviceStartTick: 0,
            });
          }
          d.fleet.nextUnitId = 1000;
        },
        /storage/,
      ],
      [
        "unit id counter reset onto live units",
        (d) => {
          d.fleet.nextUnitId = 1;
        },
        /nextUnitId/,
      ],
      [
        "depot id counter reset onto a live depot",
        (d) => {
          d.fleet.nextDepotId = 1;
        },
        /nextDepotId/,
      ],
      [
        "vehicle id counter reset onto a live vehicle",
        (d) => {
          d.vehicles.nextVehicleId = 1;
        },
        /nextVehicleId/,
      ],
      [
        "ready unit below the dispatch condition",
        (d) => {
          d.fleet.units[readyIndex]!.condition = 10;
        },
        /dispatch condition/,
      ],
      [
        "on-time arrivals exceeding arrivals",
        (d) => {
          d.fleet.schedules[0]!.arrivals = 1;
          d.fleet.schedules[0]!.onTimeArrivals = 999;
        },
        /on-time|schedule/,
      ],
    ];
    for (const [name, forge, pattern] of forgedCases) {
      const corrupted = draft();
      forge(corrupted);
      assert.throws(
        () => validateTransitConsistency(corrupted as never),
        pattern,
        `${name} must be rejected`,
      );
    }
    assert.doesNotThrow(
      () => validateTransitConsistency(genuine),
      "forging clones never touched the genuine input",
    );
  });

  test("5R audit F5 follow-up: a migrated save with onboard riders but a zeroed ledger never trips transit-consistent", () => {
    const { core, line } = liveTransitCore();
    core.mobility.operations.setFleetLimit(line, 2);
    const stops = core.transit.listStops();
    assert.equal(
      core.mobility.passengers.enqueue(stops[0]!.id, line, "forward", {
        id: "transit-passenger:migrated",
        personTripId: "transit-passenger:migrated",
        travelerWeight: 25,
        lineId: line,
        directionKey: "forward",
        boardingStopId: stops[0]!.id,
        alightingStopId: stops[1]!.id,
        destinationRoadNodeId: "n:12,3",
        enqueuedTick: core.clock.tick,
        transferLegs: [],
      }),
      true,
      "fixture: cohort queued",
    );
    let aboard = false;
    for (let waited = 0; waited < 600 && !aboard; waited++) {
      core.step(1);
      aboard = core.mobility.vehicles
        .listVehicles()
        .some((v) => v.onboard.length > 0);
    }
    assert.ok(aboard, "fixture: a rider is onboard before migration");
    // Zero the ledger exactly as a pre-boarding-accounting migration would present it:
    // riders are onboard, but boardings/completed/fares all read zero.
    const draft = structuredClone(serializeCoreV11(core)) as unknown as {
      transit: {
        mobility: {
          operations: {
            lines: {
              lineId: string;
              boardings: number;
              completedPassengerWeight: number;
              fareRevenue: number;
            }[];
          };
        };
      };
    };
    const ledger = draft.transit.mobility.operations.lines.find(
      (entry) => entry.lineId === line,
    );
    assert.ok(ledger, "fixture: the V11 save carries the line ledger");
    ledger.boardings = 0;
    ledger.completedPassengerWeight = 0;
    ledger.fareRevenue = 0;
    const migrated = hydrateCore(draft);
    assert.ok(
      migrated.mobility.vehicles
        .listVehicles()
        .some((v) => v.onboard.length > 0),
      "fixture: riders are still onboard after migration",
    );
    assert.equal(
      migrated.mobility.operations.snapshotLine(line).boardings,
      0,
      "fixture: the migrated ledger starts at zero boardings",
    );
    migrated.step(60);
    assert.doesNotThrow(
      () => validateTransitConsistency(transitConsistencyInput(migrated)),
      "completing pre-migration boardings against a zeroed ledger is not a conservation break",
    );
  });

  test("5R audit F5: a long genuine soak never trips transit-consistent, including across a fare change and a reload", () => {
    const { core, line } = busyTransitCore();
    core.step(600);
    assert.doesNotThrow(
      () => validateTransitConsistency(transitConsistencyInput(core)),
      "clean after 600 busy ticks",
    );
    const beforeFareChange = core.mobility.operations.snapshotLine(line);
    assert.ok(
      beforeFareChange.boardings > 0,
      "fixture: the $2 fare has charged boardings",
    );
    core.transit.setFare(line, 3.5);
    core.step(400);
    assert.doesNotThrow(
      () => validateTransitConsistency(transitConsistencyInput(core)),
      "past boardings keep the fare they were charged; only new boardings match $3.50",
    );
    const restored = hydrateCore(structuredClone(serializeCore(core)));
    restored.step(300);
    assert.doesNotThrow(
      () => validateTransitConsistency(transitConsistencyInput(restored)),
      "fare baselines re-establish after reload, so the invariant still holds",
    );
    assert.ok(core.mobility.operations.snapshotLine(line).boardings > 0);
  });

  // ---- Stop-removal settle (5R audit addendum follow-up): deleting a stop
  // outright must settle queues, onboard cohorts, vehicles and schedules in
  // the removal call, so the live `transit-consistent` invariant never sees a
  // dangling stop reference and a save taken right after removal loads.
  function stopRemovalCore() {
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
    const stops = [
      [2, 2],
      [5, 2],
      [8, 2],
      [12, 2],
    ].map(
      ([x, y]) =>
        core.transit.placeStop("surface_stop", x!, y!, core.treasury).id!,
    );
    const line = core.transit.createLine("bus", "Removal Line");
    core.transit.setLineStops(line, stops);
    core.transit.setHeadway(line, 30);
    core.transit.setFare(line, 2);
    core.transit.setEnabled(line, true);
    core.mobility.operations.setFleetLimit(line, 2);
    return { core, line, stops };
  }
  function enqueueRemovalCohort(
    core: InstanceType<typeof SimulationCore>,
    line: string,
    boardingStopId: string,
    directionKey: "forward" | "reverse",
    alightingStopId: string,
    id: string,
    weight: number,
  ) {
    assert.equal(
      core.mobility.passengers.enqueue(boardingStopId, line, directionKey, {
        id,
        personTripId: id,
        travelerWeight: weight,
        lineId: line,
        directionKey,
        boardingStopId,
        alightingStopId,
        destinationRoadNodeId: "n:12,3",
        enqueuedTick: core.clock.tick,
        transferLegs: [],
      }),
      true,
      `fixture: cohort ${id} queued`,
    );
  }
  function movingWithCohort(
    core: InstanceType<typeof SimulationCore>,
    cohortId: string,
  ) {
    return core.mobility.vehicles
      .listVehicles()
      .find(
        (v) => v.state === "moving" && v.onboard.some((c) => c.id === cohortId),
      );
  }

  test("stop removal settle: queued and onboard cohorts survive removing their stop, 40 ticks with the invariant active", () => {
    const { core, line, stops } = stopRemovalCore();
    const [a, b, c, d] = stops as [string, string, string, string];
    enqueueRemovalCohort(
      core,
      line,
      a,
      "forward",
      c,
      "transit-passenger:rm-onboard",
      10,
    );
    let vehicle: ReturnType<typeof movingWithCohort>;
    for (let waited = 0; waited < 600; waited++) {
      core.step(1);
      vehicle = movingWithCohort(core, "transit-passenger:rm-onboard");
      if (vehicle) break;
    }
    assert.ok(vehicle, "fixture: a vehicle is moving with the cohort aboard");
    // Queues form while the vehicle is en route A->B, before it can board them.
    enqueueRemovalCohort(
      core,
      line,
      b,
      "forward",
      d,
      "transit-passenger:rm-queued-d",
      10,
    );
    enqueueRemovalCohort(
      core,
      line,
      b,
      "forward",
      c,
      "transit-passenger:rm-queued-c",
      5,
    );
    enqueueRemovalCohort(
      core,
      line,
      c,
      "forward",
      d,
      "transit-passenger:rm-at-removed",
      7,
    );
    const leftBehindBefore =
      core.transitFleet.peekLineView(line).leftBehindWeight;
    assert.equal(
      core.mobility.operations.snapshotLine(line).boardings,
      10,
      "fixture: only the onboard cohort has boarded (and paid)",
    );

    assert.equal(
      core.transit.removeStop(c),
      true,
      "the middle stop is deleted outright",
    );

    // Synchronous settle, before any further tick:
    assert.deepEqual(
      core.transit.getLine(line)?.stopIds,
      [a, b, d],
      "the line keeps working on the remaining stops",
    );
    assert.equal(
      core.transit.getLine(line)?.enabled,
      true,
      "the line stays enabled with three stops left",
    );
    assert.doesNotThrow(
      () => validateTransitConsistency(transitConsistencyInput(core)),
      "no dangling stop reference survives the removal call",
    );
    const queues = core.mobility.passengers.snapshot().queues;
    assert.equal(
      queues.some((q) => q.stopId === c),
      false,
      "no queue waits at the removed stop",
    );
    assert.equal(
      core.mobility.passengers.totalWaitingWeight(),
      15,
      "the cohort queued at the removed stop is stranded (dropped); the B cohorts remain",
    );
    assert.equal(
      core.transitFleet.peekLineView(line).leftBehindWeight,
      leftBehindBefore + 7,
      "stranded weight is accounted in the schedule left-behind counter; no fare was charged for it, so no refund",
    );
    const atB = core.mobility.passengers.peek(b, line, "forward");
    assert.equal(
      atB.find((s) => s.id === "transit-passenger:rm-queued-c")
        ?.alightingStopId,
      d,
      "a queued cohort alighting at the removed stop is re-targeted to the nearest remaining stop (forward tie-break past the gap)",
    );
    assert.equal(
      atB.find((s) => s.id === "transit-passenger:rm-queued-d")
        ?.alightingStopId,
      d,
      "unaffected queued cohorts are untouched",
    );
    const aboard =
      core.mobility.vehicles.getVehicle(vehicle!.id)?.onboard ?? [];
    assert.equal(
      aboard.find((s) => s.id === "transit-passenger:rm-onboard")
        ?.alightingStopId,
      d,
      "an onboard cohort alighting at the removed stop alights at the next stop instead",
    );
    const afterRemoval = core.mobility.operations.snapshotLine(line);
    assert.equal(
      afterRemoval.boardings,
      10,
      "stranding a never-boarded cohort changes no boarding ledger",
    );
    assert.equal(
      afterRemoval.fareRevenue,
      20,
      "no fare is refunded or charged at removal for waiting cohorts",
    );

    core.step(40);
    assert.doesNotThrow(
      () => validateTransitConsistency(transitConsistencyInput(core)),
      "40 ticks past invariant cadences with the invariant active: no throw",
    );
    for (
      let waited = 0;
      waited < 900 &&
      core.mobility.operations.snapshotLine(line).completedPassengerWeight < 25;
      waited++
    )
      core.step(1);
    const ops = core.mobility.operations.snapshotLine(line);
    assert.equal(
      ops.completedPassengerWeight,
      25,
      "every boarded rider completes at a remaining stop",
    );
    assert.equal(
      ops.boardings,
      25,
      "passenger conservation: boardings cover completed plus onboard",
    );
    assert.equal(
      ops.fareRevenue,
      50,
      "each completed $2 leg is charged exactly once",
    );
    assert.equal(
      core.mobility.vehicles
        .listVehicles()
        .reduce(
          (sum, v) => sum + v.onboard.reduce((x, s) => x + s.travelerWeight, 0),
          0,
        ),
      0,
      "nobody is left onboard",
    );
    assert.equal(
      core.mobility.passengers.totalWaitingWeight(),
      0,
      "nobody is left waiting at a removed stop",
    );
    assert.doesNotThrow(() =>
      validateTransitConsistency(transitConsistencyInput(core)),
    );
  });

  test("stop removal settle: a vehicle dwelling at the removed terminus fails synchronously and its riders alight at the remaining terminus", () => {
    const { core, line, stops } = stopRemovalCore();
    const [a, b, c] = stops as [string, string, string, string];
    assert.deepEqual(
      core.transit.setLineStops(line, [a, b, c]),
      { ok: true },
      "fixture: three-stop line",
    );
    enqueueRemovalCohort(
      core,
      line,
      a,
      "forward",
      c,
      "transit-passenger:rm-dwell",
      7,
    );
    let dwelling:
      | ReturnType<typeof core.mobility.vehicles.listVehicles>[number]
      | undefined;
    for (let waited = 0; waited < 600 && !dwelling; waited++) {
      core.step(1);
      dwelling = core.mobility.vehicles
        .listVehicles()
        .find(
          (v) =>
            v.state === "dwell" &&
            v.stopIndex === 2 &&
            !v.stopServiced &&
            v.onboard.some((s) => s.id === "transit-passenger:rm-dwell"),
        );
    }
    assert.ok(
      dwelling,
      "fixture: the vehicle dwells unserviced at the terminus carrying the cohort",
    );
    assert.equal(
      core.mobility.operations.snapshotLine(line).fareRevenue,
      14,
      "fixture: the cohort paid $2 x 7 at boarding",
    );

    assert.equal(
      core.transit.removeStop(c),
      true,
      "the terminus under the dwelling vehicle is deleted",
    );

    assert.equal(
      core.mobility.vehicles.getVehicle(dwelling!.id),
      undefined,
      "the dwelling run fails in the removal call itself, through the requeue/refund path",
    );
    assert.equal(
      core.mobility.operations.snapshotLine(line).failedRuns,
      1,
      "the failed run is counted synchronously",
    );
    assert.equal(
      core.transitFleet.listUnits().some((u) => u.vehicleId === dwelling!.id),
      false,
      "the fleet unit is released synchronously",
    );
    const ops = core.mobility.operations.snapshotLine(line);
    assert.equal(
      ops.completedPassengerWeight,
      7,
      "riders whose stop vanished alight at the next remaining stop (the recovery terminus)",
    );
    assert.equal(
      ops.boardings,
      7,
      "a completed-at-recovery leg keeps its boarding",
    );
    assert.equal(
      ops.fareRevenue,
      14,
      "a completed leg keeps its fare; only requeued legs are refunded",
    );
    assert.equal(
      core.mobility.passengers.totalWaitingWeight(),
      0,
      "no rider is requeued onto a same-stop degenerate leg",
    );
    assert.doesNotThrow(
      () => validateTransitConsistency(transitConsistencyInput(core)),
      "no dangling stop index or cohort survives",
    );
    core.step(40);
    assert.doesNotThrow(
      () => validateTransitConsistency(transitConsistencyInput(core)),
      "40 ticks with the invariant active: no throw",
    );
  });

  test("stop removal settle: dropping below two stops auto-disables and settles vehicles and queues synchronously", () => {
    const { core, line, stops } = stopRemovalCore();
    const [a, b] = stops as [string, string, string, string];
    assert.deepEqual(
      core.transit.setLineStops(line, [a, b]),
      { ok: true },
      "fixture: two-stop line",
    );
    enqueueRemovalCohort(
      core,
      line,
      a,
      "forward",
      b,
      "transit-passenger:rm-below-onboard",
      10,
    );
    let vehicle: ReturnType<typeof movingWithCohort>;
    for (let waited = 0; waited < 600; waited++) {
      core.step(1);
      vehicle = movingWithCohort(core, "transit-passenger:rm-below-onboard");
      if (vehicle) break;
    }
    assert.ok(vehicle, "fixture: a vehicle is moving with the cohort aboard");
    enqueueRemovalCohort(
      core,
      line,
      b,
      "reverse",
      a,
      "transit-passenger:rm-below-queued",
      5,
    );
    const leftBehindBefore =
      core.transitFleet.peekLineView(line).leftBehindWeight;

    assert.equal(
      core.transit.removeStop(b),
      true,
      "one of two stops is deleted",
    );

    assert.deepEqual(
      core.transit.getLine(line)?.stopIds,
      [a],
      "the line drops to one stop",
    );
    assert.equal(
      core.transit.getLine(line)?.enabled,
      false,
      "the line auto-disables through the existing path",
    );
    assert.equal(
      core.mobility.vehicles.getVehicle(vehicle!.id),
      undefined,
      "the stranded run fails in the removal call",
    );
    assert.equal(
      core.mobility.operations.snapshotLine(line).failedRuns,
      1,
      "the failed run is counted synchronously",
    );
    assert.equal(
      core.transitFleet.listUnits().some((u) => u.vehicleId === vehicle!.id),
      false,
      "its fleet unit is released",
    );
    const ops = core.mobility.operations.snapshotLine(line);
    assert.equal(
      ops.completedPassengerWeight,
      10,
      "onboard riders alight at the sole remaining stop",
    );
    assert.equal(ops.fareRevenue, 20, "the completed leg keeps its fare");
    assert.equal(
      core.mobility.passengers.totalWaitingWeight(),
      0,
      "the cohort queued at the removed stop is stranded, not left dangling",
    );
    assert.equal(
      core.transitFleet.peekLineView(line).leftBehindWeight,
      leftBehindBefore + 5,
      "stranded waiting weight is accounted in the left-behind counter",
    );
    assert.doesNotThrow(
      () => validateTransitConsistency(transitConsistencyInput(core)),
      "a save taken right after this removal holds no dangling reference",
    );
    core.step(40);
    assert.doesNotThrow(
      () => validateTransitConsistency(transitConsistencyInput(core)),
      "40 ticks with the invariant active: no throw",
    );
    assert.ok(
      core.transitFleet.listUnits().filter((u) => u.lineId === line).length > 0,
      "the auto-disabled line keeps its parked fleet (existing freeze)",
    );
  });

  test("stop removal settle: transfer legs through the removed stop re-target or truncate, and reverse queues tie-break backwards", () => {
    const { core, line, stops } = stopRemovalCore();
    const [a, b, c, d] = stops as [string, string, string, string];
    const line2 = core.transit.createLine("bus", "Feeder");
    assert.deepEqual(
      core.transit.setLineStops(line2, [b, c, d]),
      { ok: true },
      "fixture: feeder line through the transfer stop",
    );
    core.transit.setEnabled(line2, true);
    const leg = {
      lineId: line2,
      directionKey: "forward",
      boardingStopId: b,
      alightingStopId: d,
    };
    const enqueueTransfer = (
      id: string,
      at: string,
      directionKey: "forward" | "reverse",
      alighting: string,
      weight: number,
      legs: readonly (typeof leg)[],
    ) => {
      assert.equal(
        core.mobility.passengers.enqueue(at, line, directionKey, {
          id,
          personTripId: id,
          travelerWeight: weight,
          lineId: line,
          directionKey,
          boardingStopId: at,
          alightingStopId: alighting,
          destinationRoadNodeId: "n:12,3",
          enqueuedTick: core.clock.tick,
          transferLegs: legs,
        }),
        true,
        `fixture: cohort ${id} queued`,
      );
    };
    enqueueTransfer(
      "transit-passenger:rm-transfer-retarget",
      a,
      "forward",
      b,
      10,
      [leg],
    );
    enqueueTransfer(
      "transit-passenger:rm-transfer-legonly",
      a,
      "forward",
      c,
      5,
      [leg],
    );
    enqueueTransfer(
      "transit-passenger:rm-reverse-queued",
      d,
      "reverse",
      b,
      4,
      [],
    );

    assert.equal(
      core.transit.removeStop(b),
      true,
      "the transfer stop is deleted from both lines",
    );

    const atA = core.mobility.passengers.peek(a, line, "forward");
    const retargeted = atA.find(
      (s) => s.id === "transit-passenger:rm-transfer-retarget",
    );
    assert.equal(
      retargeted?.alightingStopId,
      c,
      "the current leg alighting at the removed stop re-targets to the nearest remaining stop (forward)",
    );
    assert.deepEqual(
      retargeted?.transferLegs,
      [
        {
          lineId: line2,
          directionKey: "forward",
          boardingStopId: c,
          alightingStopId: d,
        },
      ],
      "the transfer leg boards where the re-targeted leg alights, staying at one stop",
    );
    const legOnly = atA.find(
      (s) => s.id === "transit-passenger:rm-transfer-legonly",
    );
    assert.equal(
      legOnly?.alightingStopId,
      c,
      "a current leg that never referenced the removed stop is untouched",
    );
    assert.deepEqual(
      legOnly?.transferLegs,
      [
        {
          lineId: line2,
          directionKey: "forward",
          boardingStopId: c,
          alightingStopId: d,
        },
      ],
      "a transfer leg boarding at the removed stop re-targets to the nearest remaining stop on its own line",
    );
    const atD = core.mobility.passengers.peek(d, line, "reverse");
    assert.equal(
      atD.find((s) => s.id === "transit-passenger:rm-reverse-queued")
        ?.alightingStopId,
      a,
      "a reverse cohort ties to the preceding remaining stop, its direction of travel",
    );
    assert.doesNotThrow(
      () => validateTransitConsistency(transitConsistencyInput(core)),
      "no dangling transfer reference survives",
    );
    core.step(40);
    assert.doesNotThrow(
      () => validateTransitConsistency(transitConsistencyInput(core)),
      "40 ticks with the invariant active: no throw",
    );
  });

  test("stop removal settle: a vehicle moving toward the removed stop settles dwelling at the following stop", () => {
    const { core, line, stops } = stopRemovalCore();
    const [a, b, c] = stops as [string, string, string, string];
    enqueueRemovalCohort(
      core,
      line,
      a,
      "forward",
      b,
      "transit-passenger:rm-dest-here",
      10,
    );
    enqueueRemovalCohort(
      core,
      line,
      a,
      "forward",
      c,
      "transit-passenger:rm-dest-next",
      5,
    );
    let vehicle: ReturnType<typeof movingWithCohort>;
    for (let waited = 0; waited < 600; waited++) {
      core.step(1);
      vehicle = core.mobility.vehicles
        .listVehicles()
        .find(
          (v) =>
            v.state === "moving" &&
            v.stopIndex === 0 &&
            v.onboard.some((s) => s.id === "transit-passenger:rm-dest-here"),
        );
      if (vehicle) break;
    }
    assert.ok(
      vehicle,
      "fixture: a vehicle is moving A->B with both cohorts aboard",
    );

    assert.equal(
      core.transit.removeStop(b),
      true,
      "the destination stop is deleted mid-segment",
    );

    const settled = core.mobility.vehicles.getVehicle(vehicle!.id);
    assert.ok(
      settled,
      "the run is not failed: it settles onto the following stop",
    );
    assert.equal(
      settled!.state,
      "dwell",
      "the vehicle dwells at the following stop",
    );
    assert.equal(
      settled!.stopIndex,
      1,
      "the following stop (C) is index 1 after the deletion",
    );
    assert.equal(
      settled!.onboard.find((s) => s.id === "transit-passenger:rm-dest-here")
        ?.alightingStopId,
      c,
      "the cohort for the vanished destination alights at the next stop",
    );
    assert.doesNotThrow(() =>
      validateTransitConsistency(transitConsistencyInput(core)),
    );
    for (
      let waited = 0;
      waited < 900 &&
      core.mobility.operations.snapshotLine(line).completedPassengerWeight < 15;
      waited++
    )
      core.step(1);
    assert.equal(
      core.mobility.operations.snapshotLine(line).completedPassengerWeight,
      15,
      "both cohorts complete at the following stop",
    );
    core.step(40);
    assert.doesNotThrow(
      () => validateTransitConsistency(transitConsistencyInput(core)),
      "40 ticks with the invariant active: no throw",
    );
  });

  test("stop removal settle: a vehicle that departed the removed first stop settles dwelling at its destination", () => {
    const { core, line, stops } = stopRemovalCore();
    const [a, b, c] = stops as [string, string, string, string];
    enqueueRemovalCohort(
      core,
      line,
      a,
      "forward",
      c,
      "transit-passenger:rm-origin-departed",
      10,
    );
    let vehicle: ReturnType<typeof movingWithCohort>;
    for (let waited = 0; waited < 600; waited++) {
      core.step(1);
      vehicle = movingWithCohort(core, "transit-passenger:rm-origin-departed");
      if (vehicle) break;
    }
    assert.ok(
      vehicle,
      "fixture: a vehicle has departed A with the cohort aboard",
    );

    assert.equal(
      core.transit.removeStop(a),
      true,
      "the departed origin stop is deleted",
    );

    const settled = core.mobility.vehicles.getVehicle(vehicle!.id);
    assert.ok(settled, "the run survives the deletion of its origin");
    assert.equal(
      settled!.state,
      "dwell",
      "from the first stop there is no index below the destination, so it settles dwelling there",
    );
    assert.equal(
      settled!.stopIndex,
      0,
      "the destination (B) is index 0 after the deletion",
    );
    const aboard = settled!.onboard.find(
      (s) => s.id === "transit-passenger:rm-origin-departed",
    );
    assert.equal(
      aboard?.boardingStopId,
      b,
      "the vanished boarding stop re-targets to the stop that took its place",
    );
    assert.equal(
      aboard?.alightingStopId,
      c,
      "the alighting stop still exists and is untouched",
    );
    assert.doesNotThrow(() =>
      validateTransitConsistency(transitConsistencyInput(core)),
    );
    for (
      let waited = 0;
      waited < 900 &&
      core.mobility.operations.snapshotLine(line).completedPassengerWeight < 10;
      waited++
    )
      core.step(1);
    assert.equal(
      core.mobility.operations.snapshotLine(line).completedPassengerWeight,
      10,
      "the cohort completes at C",
    );
    core.step(40);
    assert.doesNotThrow(
      () => validateTransitConsistency(transitConsistencyInput(core)),
      "40 ticks with the invariant active: no throw",
    );
  });

  test("stop removal settle: save/load right after removal continues identically and twin cores stay identical", () => {
    const build = () => {
      const { core, line, stops } = stopRemovalCore();
      const [a, b, c] = stops as [string, string, string, string];
      enqueueRemovalCohort(
        core,
        line,
        a,
        "forward",
        c,
        "transit-passenger:rm-save-onboard",
        10,
      );
      let aboard = false;
      for (let waited = 0; waited < 600 && !aboard; waited++) {
        core.step(1);
        aboard = core.mobility.vehicles
          .listVehicles()
          .some(
            (v) =>
              v.state === "moving" &&
              v.onboard.some(
                (s) => s.id === "transit-passenger:rm-save-onboard",
              ),
          );
      }
      assert.ok(aboard, "fixture: a vehicle is moving with the cohort aboard");
      enqueueRemovalCohort(
        core,
        line,
        b,
        "forward",
        c,
        "transit-passenger:rm-save-queued",
        5,
      );
      assert.equal(
        core.transit.removeStop(c),
        true,
        "fixture: the alighting stop is deleted",
      );
      return core;
    };
    const first = build();
    const twin = build();
    assert.deepEqual(
      serializeCore(twin),
      serializeCore(first),
      "twin cores settle the removal identically",
    );
    const save = serializeCore(first);
    const restored = hydrateCore(structuredClone(save));
    assert.deepEqual(
      serializeCore(restored),
      save,
      "a save taken right after the removal round-trips exactly",
    );
    first.step(120);
    twin.step(120);
    restored.step(120);
    assert.deepEqual(
      serializeCore(twin),
      serializeCore(first),
      "twin continuation after removal is identical",
    );
    assert.deepEqual(
      serializeCore(restored),
      serializeCore(first),
      "save -> load -> continue after removal matches the unsaved run",
    );
    assert.doesNotThrow(() =>
      validateTransitConsistency(transitConsistencyInput(restored)),
    );
  });

  test("player route change rolls back the network when passenger settlement throws", () => {
    const { core, line, stops } = stopRemovalCore();
    const before = serializeCore(core);
    const queues = core.mobility.passengers;
    const original = queues.settleAfterStopListChange;
    queues.settleAfterStopListChange = () => {
      throw new Error("injected settlement failure");
    };
    try {
      assert.throws(
        () =>
          new TransitPanelController(core).setLineStops(
            line,
            stops.slice(0, 3),
          ),
        /injected settlement failure/,
      );
    } finally {
      queues.settleAfterStopListChange = original;
    }
    assert.deepEqual(serializeCore(core), before);
  });

  test("stop removal settle: checkpoint rollback undoes a removal whose settle fails", async () => {
    const {
      captureAuthoritativeTransactionCheckpoint,
      restoreAuthoritativeTransactionCheckpoint,
    } =
      await import("../src/simulation/core/AuthoritativeTransactionCheckpoint.ts");
    const { core, line, stops } = stopRemovalCore();
    const [a, b, c] = stops as [string, string, string, string];
    enqueueRemovalCohort(
      core,
      line,
      a,
      "forward",
      c,
      "transit-passenger:rm-rollback-onboard",
      10,
    );
    let aboard = false;
    for (let waited = 0; waited < 600 && !aboard; waited++) {
      core.step(1);
      aboard = core.mobility.vehicles
        .listVehicles()
        .some(
          (v) =>
            v.state === "moving" &&
            v.onboard.some(
              (s) => s.id === "transit-passenger:rm-rollback-onboard",
            ),
        );
    }
    assert.ok(aboard, "fixture: a vehicle is moving with the cohort aboard");
    enqueueRemovalCohort(
      core,
      line,
      b,
      "forward",
      c,
      "transit-passenger:rm-rollback-queued",
      5,
    );
    assert.equal(
      core.transit.removeStop("transit-stop:999"),
      false,
      "removing an unknown stop is a no-op failure",
    );
    const before = serializeCore(core);
    assert.deepEqual(
      serializeCore(core),
      before,
      "fixture: the failed removal changed nothing",
    );

    const checkpoint = captureAuthoritativeTransactionCheckpoint(core);
    const unsubscribe = core.transit.onStopRemoved(() => {
      throw new Error("settle boom");
    });
    assert.throws(
      () => core.transit.removeStop(c),
      /settle boom/,
      "a failing settle propagates out of the removal call",
    );
    unsubscribe();
    restoreAuthoritativeTransactionCheckpoint(core, checkpoint);
    assert.deepEqual(
      serializeCore(core),
      before,
      "checkpoint rollback restores the stop, queues, vehicles and ledgers exactly",
    );

    assert.equal(
      core.transit.removeStop(c),
      true,
      "the removal succeeds once the failing listener is gone",
    );
    assert.doesNotThrow(() =>
      validateTransitConsistency(transitConsistencyInput(core)),
    );
    core.step(40);
    assert.doesNotThrow(
      () => validateTransitConsistency(transitConsistencyInput(core)),
      "40 ticks with the invariant active after the rolled-back-then-retried removal: no throw",
    );
  });

  // ---- Stop-removal settle review follow-ups (PR #234 review): reverse
  // moving vehicles, partition completion for non-re-targeted riders,
  // below-two-stop queue stranding, zero-stop refunds, settle atomicity,
  // and the player's own remove-stop/route commands (TransitPanelController
  // -> setLineStops) with the invariant active on the live core.
  function reverseMovingCore(stopIndexWanted: number) {
    const { core, line, stops } = stopRemovalCore();
    const [a, b, , d] = stops as [string, string, string, string];
    enqueueRemovalCohort(
      core,
      line,
      d,
      "reverse",
      b,
      "transit-passenger:rm-rev-to-b",
      10,
    );
    enqueueRemovalCohort(
      core,
      line,
      d,
      "reverse",
      a,
      "transit-passenger:rm-rev-to-a",
      5,
    );
    let vehicle:
      | ReturnType<typeof core.mobility.vehicles.listVehicles>[number]
      | undefined;
    for (let waited = 0; waited < 900 && !vehicle; waited++) {
      core.step(1);
      vehicle = core.mobility.vehicles
        .listVehicles()
        .find(
          (v) =>
            v.directionKey === "reverse" &&
            v.state === "moving" &&
            v.stopIndex === stopIndexWanted &&
            v.onboard.some((s) => s.id === "transit-passenger:rm-rev-to-a"),
        );
    }
    assert.ok(
      vehicle,
      `fixture: a reverse vehicle is moving from stop index ${stopIndexWanted} with both cohorts aboard`,
    );
    return { core, line, stops, vehicle: vehicle! };
  }

  test("stop removal settle review: a reverse vehicle whose destination is removed settles dwelling at the following stop", () => {
    const { core, line, stops, vehicle } = reverseMovingCore(2); // moving C->B in reverse
    const [a, b] = stops as [string, string, string, string];
    assert.ok(
      vehicle.roadEdgeIds.length > 0,
      "fixture: the moving run names road edges",
    );
    assert.equal(
      core.transit.removeStop(b),
      true,
      "the reverse destination stop is deleted",
    );
    const settled = core.mobility.vehicles.getVehicle(vehicle.id);
    assert.ok(settled, "the run survives coherently");
    assert.equal(
      settled!.state,
      "dwell",
      "the vehicle settles dwelling instead of travelling on to the deleted stop",
    );
    assert.equal(
      settled!.stopIndex,
      0,
      "the following stop in reverse (A) is index 0 after the deletion",
    );
    assert.deepEqual(
      settled!.roadEdgeIds,
      [],
      "no road edges of the deleted segment remain",
    );
    assert.equal(
      settled!.dedicatedRemainingTicks,
      0,
      "no dedicated running ticks remain",
    );
    assert.equal(
      settled!.onboard.find((s) => s.id === "transit-passenger:rm-rev-to-b")
        ?.alightingStopId,
      a,
      "the rider for the deleted destination alights at the next stop in reverse",
    );
    assert.doesNotThrow(() =>
      validateTransitConsistency(transitConsistencyInput(core)),
    );
    for (
      let waited = 0;
      waited < 900 &&
      core.mobility.operations.snapshotLine(line).completedPassengerWeight < 15;
      waited++
    )
      core.step(1);
    assert.equal(
      core.mobility.operations.snapshotLine(line).completedPassengerWeight,
      15,
      "both reverse riders complete at A",
    );
    core.step(40);
    assert.doesNotThrow(
      () => validateTransitConsistency(transitConsistencyInput(core)),
      "40 ticks with the invariant active: no throw",
    );
  });

  test("stop removal settle review: a reverse vehicle that departed the removed stop settles dwelling at its destination", () => {
    const { core, line, stops, vehicle } = reverseMovingCore(1); // moving B->A in reverse
    const [a, b] = stops as [string, string, string, string];
    assert.equal(
      core.mobility.operations.snapshotLine(line).completedPassengerWeight,
      10,
      "fixture: the B-bound rider already alighted at B before departure",
    );
    assert.equal(
      core.transit.removeStop(b),
      true,
      "the departed origin stop is deleted",
    );
    const settled = core.mobility.vehicles.getVehicle(vehicle.id);
    assert.ok(settled, "the run survives the deletion of its origin");
    assert.equal(
      settled!.state,
      "dwell",
      "the vehicle settles dwelling at its destination",
    );
    assert.equal(
      settled!.stopIndex,
      0,
      "the destination (A) is index 0 after the deletion",
    );
    assert.deepEqual(
      settled!.roadEdgeIds,
      [],
      "no road edges of the deleted segment remain",
    );
    assert.deepEqual(
      settled!.onboard.map((s) => s.id),
      ["transit-passenger:rm-rev-to-a"],
      "only the A-bound rider remains aboard",
    );
    assert.equal(
      settled!.onboard.find((s) => s.id === "transit-passenger:rm-rev-to-a")
        ?.alightingStopId,
      a,
      "the remaining rider keeps its destination",
    );
    assert.doesNotThrow(() =>
      validateTransitConsistency(transitConsistencyInput(core)),
    );
    for (
      let waited = 0;
      waited < 900 &&
      core.mobility.operations.snapshotLine(line).completedPassengerWeight < 15;
      waited++
    )
      core.step(1);
    assert.equal(
      core.mobility.operations.snapshotLine(line).completedPassengerWeight,
      15,
      "both reverse riders complete at A",
    );
    core.step(40);
    assert.doesNotThrow(
      () => validateTransitConsistency(transitConsistencyInput(core)),
      "40 ticks with the invariant active: no throw",
    );
  });

  test("stop removal settle review: reverse removals before and after the current index keep the moving run intact", () => {
    // Before the current index (list order): moving C->B, delete A.
    {
      const { core, line, stops, vehicle } = reverseMovingCore(2);
      const [a] = stops as [string, string, string, string];
      const edgesBefore = [...vehicle.roadEdgeIds];
      assert.equal(core.transit.removeStop(a), true);
      const settled = core.mobility.vehicles.getVehicle(vehicle.id)!;
      assert.equal(
        settled.state,
        "moving",
        "the run keeps moving: its segment is untouched",
      );
      assert.equal(
        settled.stopIndex,
        1,
        "origin and destination shift down by one (C is index 1 in [B,C,D])",
      );
      assert.deepEqual(
        settled.roadEdgeIds,
        edgesBefore,
        "road edges are preserved",
      );
      assert.equal(
        settled.onboard.find((s) => s.id === "transit-passenger:rm-rev-to-a")
          ?.alightingStopId,
        stops[1],
        "the rider for the deleted first stop alights at the new first stop in reverse",
      );
      assert.doesNotThrow(() =>
        validateTransitConsistency(transitConsistencyInput(core)),
      );
      core.step(40);
      assert.doesNotThrow(() =>
        validateTransitConsistency(transitConsistencyInput(core)),
      );
    }
    // After the current index (list order, beyond the destination): moving C->B, delete D.
    {
      const { core, stops, vehicle } = reverseMovingCore(2);
      const d = stops[3]!;
      const edgesBefore = [...vehicle.roadEdgeIds];
      assert.equal(core.transit.removeStop(d), true);
      const settled = core.mobility.vehicles.getVehicle(vehicle.id)!;
      assert.equal(settled.state, "moving", "the run keeps moving");
      assert.equal(
        settled.stopIndex,
        2,
        "the stop index is unchanged (C is still index 2 in [A,B,C])",
      );
      assert.deepEqual(
        settled.roadEdgeIds,
        edgesBefore,
        "road edges are preserved",
      );
      assert.doesNotThrow(() =>
        validateTransitConsistency(transitConsistencyInput(core)),
      );
    }
  });

  test("stop removal settle review: a rider bound for the recovery stop alights there even without re-targeting", () => {
    const { core, line, stops } = stopRemovalCore();
    const [a, b, c, d] = stops as [string, string, string, string];
    enqueueRemovalCohort(
      core,
      line,
      a,
      "forward",
      c,
      "transit-passenger:rm-partition-recovery",
      10,
    );
    enqueueRemovalCohort(
      core,
      line,
      a,
      "forward",
      d,
      "transit-passenger:rm-partition-beyond",
      5,
    );
    let dwelling:
      | ReturnType<typeof core.mobility.vehicles.listVehicles>[number]
      | undefined;
    for (let waited = 0; waited < 900 && !dwelling; waited++) {
      core.step(1);
      dwelling = core.mobility.vehicles
        .listVehicles()
        .find(
          (v) =>
            v.state === "dwell" &&
            v.stopIndex === 1 &&
            !v.stopServiced &&
            v.onboard.some(
              (s) => s.id === "transit-passenger:rm-partition-recovery",
            ),
        );
    }
    assert.ok(
      dwelling,
      "fixture: the vehicle dwells unserviced at B carrying both riders",
    );
    assert.equal(
      core.mobility.operations.snapshotLine(line).boardings,
      15,
      "fixture: both riders boarded at A",
    );

    assert.equal(
      core.transit.removeStop(b),
      true,
      "B, the stop the vehicle dwells at, is deleted",
    );

    const ops = core.mobility.operations.snapshotLine(line);
    assert.equal(
      core.mobility.vehicles.getVehicle(dwelling!.id),
      undefined,
      "the dwelling run fails in the removal call",
    );
    assert.equal(
      ops.completedPassengerWeight,
      10,
      "the rider bound for C (the recovery stop) alights there instead of requeueing onto a same-stop leg",
    );
    assert.equal(
      ops.boardings,
      10,
      "only the beyond-recovery rider is refunded",
    );
    assert.equal(
      ops.fareRevenue,
      20,
      "the completed leg keeps its fare; the requeued leg is refunded",
    );
    const atC = core.mobility.passengers.peek(c, line, "forward");
    assert.deepEqual(
      atC.map((s) => s.id),
      ["transit-passenger:rm-partition-beyond"],
      "only the beyond-recovery rider waits at the recovery stop",
    );
    assert.equal(
      atC[0]?.alightingStopId,
      d,
      "the requeued rider keeps its alighting stop",
    );
    assert.doesNotThrow(() =>
      validateTransitConsistency(transitConsistencyInput(core)),
    );
    for (
      let waited = 0;
      waited < 900 &&
      core.mobility.operations.snapshotLine(line).completedPassengerWeight < 15;
      waited++
    )
      core.step(1);
    const done = core.mobility.operations.snapshotLine(line);
    assert.equal(
      done.completedPassengerWeight,
      15,
      "the requeued rider completes on a later run",
    );
    assert.equal(
      done.boardings,
      15,
      "conservation holds across the refund and re-boarding",
    );
    assert.equal(
      done.fareRevenue,
      30,
      "each completed leg is charged exactly once",
    );
    core.step(40);
    assert.doesNotThrow(
      () => validateTransitConsistency(transitConsistencyInput(core)),
      "40 ticks with the invariant active: no throw",
    );
  });

  test("stop removal settle review: every queued cohort on a line dropping below two stops strands, referenced or not", () => {
    const { core, line, stops } = stopRemovalCore();
    const [a, b] = stops as [string, string, string, string];
    assert.deepEqual(
      core.transit.setLineStops(line, [a, b]),
      { ok: true },
      "fixture: two-stop line",
    );
    enqueueRemovalCohort(
      core,
      line,
      a,
      "forward",
      b,
      "transit-passenger:rm-below2-referencing",
      5,
    );
    enqueueRemovalCohort(
      core,
      line,
      a,
      "forward",
      a,
      "transit-passenger:rm-below2-degenerate",
      3,
    );
    const leftBehindBefore =
      core.transitFleet.peekLineView(line).leftBehindWeight;
    assert.equal(
      core.transit.removeStop(b),
      true,
      "the line drops to one stop",
    );
    assert.equal(
      core.transit.getLine(line)?.enabled,
      false,
      "the line auto-disables",
    );
    assert.equal(
      core.mobility.passengers.totalWaitingWeight(),
      0,
      "no cohort waits on a one-stop disabled line",
    );
    assert.equal(
      core.transitFleet.peekLineView(line).leftBehindWeight,
      leftBehindBefore + 8,
      "both queued cohorts strand into the left-behind counter",
    );
    assert.doesNotThrow(() =>
      validateTransitConsistency(transitConsistencyInput(core)),
    );
    core.step(40);
    assert.doesNotThrow(
      () => validateTransitConsistency(transitConsistencyInput(core)),
      "40 ticks with the invariant active: no throw",
    );
  });

  test("stop removal settle review: the player remove-stop command (panel controller) settles through setLineStops", () => {
    const { core, line, stops } = stopRemovalCore();
    const [a, b, c, d] = stops as [string, string, string, string];
    enqueueRemovalCohort(
      core,
      line,
      a,
      "forward",
      b,
      "transit-passenger:rm-panel-onboard",
      10,
    );
    let vehicle: ReturnType<typeof movingWithCohort>;
    for (let waited = 0; waited < 600; waited++) {
      core.step(1);
      vehicle = movingWithCohort(core, "transit-passenger:rm-panel-onboard");
      if (vehicle) break;
    }
    assert.ok(
      vehicle,
      "fixture: a vehicle is moving A->B with the cohort aboard",
    );
    enqueueRemovalCohort(
      core,
      line,
      b,
      "forward",
      d,
      "transit-passenger:rm-panel-at-removed",
      7,
    );
    enqueueRemovalCohort(
      core,
      line,
      c,
      "forward",
      b,
      "transit-passenger:rm-panel-elsewhere",
      4,
    );
    const leftBehindBefore =
      core.transitFleet.peekLineView(line).leftBehindWeight;

    const result = new TransitPanelController(core).removeStop(line, b);
    assert.equal(result.ok, true, "the player command succeeds");

    assert.deepEqual(
      core.transit.getLine(line)?.stopIds,
      [a, c, d],
      "B leaves the line (the stop itself still exists)",
    );
    const settled = core.mobility.vehicles.getVehicle(vehicle!.id);
    assert.ok(settled, "the run settles coherently");
    assert.equal(
      settled!.state,
      "dwell",
      "a vehicle moving toward a stop the line no longer serves settles dwelling at the following stop",
    );
    assert.equal(settled!.stopIndex, 1, "the following stop (C) is index 1");
    assert.deepEqual(
      settled!.roadEdgeIds,
      [],
      "the deleted segment edges are gone",
    );
    assert.equal(
      settled!.onboard.find(
        (s) => s.id === "transit-passenger:rm-panel-onboard",
      )?.alightingStopId,
      c,
      "the onboard rider alights at the next stop",
    );
    assert.equal(
      core.mobility.passengers.totalWaitingWeight(),
      0,
      "the cohort queued at the removed-from-line stop strands, and the elsewhere cohort strands too: its nearest remaining alighting stop is its own boarding stop",
    );
    assert.equal(
      core.transitFleet.peekLineView(line).leftBehindWeight,
      leftBehindBefore + 11,
      "both stranded cohorts are accounted synchronously in the player command call",
    );
    assert.doesNotThrow(
      () => validateTransitConsistency(transitConsistencyInput(core)),
      "no dangling reference after the player command",
    );
    core.step(40);
    assert.doesNotThrow(
      () => validateTransitConsistency(transitConsistencyInput(core)),
      "40 ticks with the invariant active: no throw",
    );
  });

  test("stop removal settle review: appending a stop is a no-op settle, and reordering re-bases vehicles by stop id", () => {
    const { core, line, stops } = stopRemovalCore();
    const [a, b, c, d] = stops as [string, string, string, string];
    enqueueRemovalCohort(
      core,
      line,
      a,
      "forward",
      d,
      "transit-passenger:rm-reorder-onboard",
      10,
    );
    let vehicle: ReturnType<typeof movingWithCohort>;
    for (let waited = 0; waited < 600; waited++) {
      core.step(1);
      vehicle = movingWithCohort(core, "transit-passenger:rm-reorder-onboard");
      if (vehicle) break;
    }
    assert.ok(
      vehicle,
      "fixture: a vehicle is moving A->B with the cohort aboard",
    );
    const edgesBeforeAppend = [...vehicle!.roadEdgeIds];
    const e = core.transit.placeStop("surface_stop", 6, 2, core.treasury).id!;
    assert.equal(
      new TransitPanelController(core).appendStop(line, e).ok,
      true,
      "fixture: a stop is appended through the player command",
    );
    const afterAppend = core.mobility.vehicles.getVehicle(vehicle!.id)!;
    assert.equal(
      afterAppend.state,
      "moving",
      "appending a stop does not disturb the moving run",
    );
    assert.equal(
      afterAppend.stopIndex,
      0,
      "appending leaves stop indices in place",
    );
    assert.deepEqual(
      afterAppend.roadEdgeIds,
      edgesBeforeAppend,
      "appending leaves the segment untouched",
    );

    assert.equal(
      new TransitPanelController(core).setLineStops(line, [e, d, c, b, a]).ok,
      true,
      "the route is reversed through the player command",
    );
    const settled = core.mobility.vehicles.getVehicle(vehicle!.id);
    assert.ok(settled, "the run survives the reorder coherently");
    assert.equal(
      settled!.state,
      "dwell",
      "the reversed order breaks segment adjacency, so the vehicle settles dwelling at its destination stop (by id)",
    );
    assert.equal(settled!.stopIndex, 3, "B is index 3 in the reversed list");
    assert.deepEqual(
      settled!.roadEdgeIds,
      [],
      "the superseded segment edges are gone",
    );
    assert.equal(
      settled!.onboard.find(
        (s) => s.id === "transit-passenger:rm-reorder-onboard",
      )?.alightingStopId,
      d,
      "rider stop references are by id: D still serves, unchanged",
    );
    assert.doesNotThrow(
      () => validateTransitConsistency(transitConsistencyInput(core)),
      "no dangling stop index after the reorder",
    );
    for (
      let waited = 0;
      waited < 900 &&
      core.mobility.operations.snapshotLine(line).completedPassengerWeight < 10;
      waited++
    )
      core.step(1);
    assert.equal(
      core.mobility.operations.snapshotLine(line).completedPassengerWeight,
      10,
      "the rider completes after the reorder",
    );
    core.step(40);
    assert.doesNotThrow(
      () => validateTransitConsistency(transitConsistencyInput(core)),
      "40 ticks with the invariant active: no throw",
    );
  });

  test("stop removal settle review: a cohort dropped on a zero-stop line is refunded, and the ledger stays consistent", () => {
    const s = scenario(20, 2, "bus");
    const [a, b] = s.transit.listStops().map((stop) => stop.id) as [
      string,
      string,
    ];
    const fleet = new TransitFleetSystem();
    const ops = new TransitOperationsSystem();
    ops.setFleetPolicy(fleet);
    ops.setFleetLimit(s.line, 1);
    ops.restoreState({
      lines: [
        {
          lineId: s.line,
          fleetLimit: 1,
          nextDispatchTick: 0,
          dispatchedRuns: 1,
          missedRuns: 0,
          failedRuns: 0,
          boardings: 10,
          completedPassengerWeight: 0,
          fareRevenue: 20,
          delayTicks: 0,
          vehicleTicks: 0,
          operatingCost: 0,
        },
      ],
    });
    const vehicles = new TransitVehicleSystem();
    vehicles.restoreState({
      nextVehicleId: 2,
      vehicles: [
        {
          id: "transit-vehicle:1",
          lineId: s.line,
          mode: "bus",
          directionKey: "forward",
          stopIndex: 0,
          state: "moving",
          capacity: 60,
          onboard: [
            {
              id: "transit-passenger:rm-zero-stop",
              personTripId: "rm-zero-stop",
              travelerWeight: 10,
              lineId: s.line,
              directionKey: "forward",
              boardingStopId: a,
              alightingStopId: b,
              destinationRoadNodeId: "n:13,2",
              enqueuedTick: 0,
              transferLegs: [],
              paidFare: 20,
            },
          ],
          dwellRemainingTicks: 0,
          stopServiced: false,
          roadEdgeIds: [],
          currentRoadEdgeIndex: 0,
          edgeProgressTicks: 0,
          dedicatedRemainingTicks: 5,
          delayTicks: 0,
          inServiceTicks: 3,
          runStartedTick: 0,
          hasDepartedOrigin: true,
        },
      ],
    });
    const networkSnapshot = s.transit.snapshot();
    s.transit.restore({
      ...networkSnapshot,
      stops: [],
      lines: networkSnapshot.lines.map((l) => ({
        ...l,
        stopIds: [],
        enabled: false,
      })),
    });
    const queues = new PassengerQueueSystem();
    const removal = {
      stopId: b,
      stop: { id: b, type: "surface_stop" as const, x: 13, y: 1 },
      affectedLines: [
        {
          lineId: s.line,
          removedIndex: 1,
          stopIdsBefore: [a, b],
          stopIdsAfter: [],
        },
      ],
    };

    ops.settleAfterStopRemoval(s.transit, removal, vehicles, queues, 10);

    assert.equal(vehicles.listVehicles().length, 0, "the stranded run is gone");
    const ledger = ops.snapshotLine(s.line);
    assert.equal(ledger.boardings, 0, "the dropped boarding is refunded");
    assert.equal(
      ledger.fareRevenue,
      0,
      "the dropped fare is refunded, not kept",
    );
    assert.equal(ledger.failedRuns, 1, "the failed run is counted once");
    assert.equal(
      fleet.peekLineView(s.line).leftBehindWeight,
      10,
      "the dropped weight is accounted as stranded",
    );
    assert.doesNotThrow(
      () =>
        validateTransitConsistency({
          network: s.transit.snapshot(),
          fleet: fleet.snapshot(),
          operations: ops.snapshotState(),
          vehicles: vehicles.snapshotState(),
          passengers: queues.snapshot(),
          fareBaselines: ops.fareBaselinesSnapshot(),
          passengerBaselines: ops.passengerBaselinesSnapshot(),
        }),
      "refunded drop keeps the fare and passenger ledgers consistent",
    );
  });

  test("stop removal settle review: a throw in either settle phase restores every touched subsystem", () => {
    const buildStandalone = (
      queues: InstanceType<typeof PassengerQueueSystem>,
    ) => {
      const s = scenario(20, 2, "bus");
      const mid = s.transit.placeStop(
        "surface_stop",
        8,
        1,
        new TreasurySystem(1_000_000),
      ).id!;
      const byX = new Map(
        s.transit.listStops().map((stop) => [stop.x, stop.id] as const),
      );
      const a = byX.get(2)!,
        last = byX.get(13)!;
      assert.deepEqual(
        s.transit.setLineStops(s.line, [a, mid, last]),
        { ok: true },
        "fixture: three-stop line",
      );
      const fleet = new TransitFleetSystem();
      const ops = new TransitOperationsSystem();
      ops.setFleetPolicy(fleet);
      ops.setFleetLimit(s.line, 1);
      const vehicles = new TransitVehicleSystem();
      assert.equal(
        queues.enqueue(a, s.line, "forward", {
          id: "transit-passenger:rm-atomic",
          personTripId: "rm-atomic",
          travelerWeight: 10,
          lineId: s.line,
          directionKey: "forward",
          boardingStopId: a,
          alightingStopId: last,
          destinationRoadNodeId: "n:13,2",
          enqueuedTick: 0,
          transferLegs: [],
        }),
        true,
        "fixture: cohort queued",
      );
      return { s, a, mid, last, fleet, ops, vehicles, queues };
    };
    type ListedVehicle = ReturnType<
      InstanceType<typeof TransitVehicleSystem>["listVehicles"]
    >[number];
    const stepUntil = (
      setup: ReturnType<typeof buildStandalone>,
      wanted: (v: ListedVehicle) => boolean,
    ) => {
      let tick = 0;
      let found: ListedVehicle | undefined;
      for (; tick < 600 && !found; tick++) {
        setup.ops.step(
          tick,
          setup.s.transit,
          setup.vehicles,
          setup.queues,
          setup.s.graph,
          setup.s.path,
          (e) => e.freeFlowTicks,
        );
        found = setup.vehicles.listVehicles().find(wanted);
      }
      assert.ok(found, "fixture: wanted vehicle state reached");
      return tick;
    };
    const removalFor = (setup: ReturnType<typeof buildStandalone>) => ({
      stopId: setup.mid,
      stop: setup.s.transit.getStop(setup.mid)!,
      affectedLines: [
        {
          lineId: setup.s.line,
          removedIndex: 1,
          stopIdsBefore: [setup.a, setup.mid, setup.last],
          stopIdsAfter: [setup.a, setup.last],
        },
      ],
    });
    const snapshotsOf = (setup: ReturnType<typeof buildStandalone>) => ({
      vehicles: setup.vehicles.snapshotState(),
      queues: setup.queues.snapshot(),
      ops: setup.ops.snapshotState(),
      fleet: setup.fleet.snapshot(),
    });

    // Queue phase throws after the vehicle phase has run.
    {
      class ThrowingQueueSettle extends PassengerQueueSystem {
        settleAfterStopListChange(): never {
          throw new Error("queue phase boom");
        }
      }
      const setup = buildStandalone(new ThrowingQueueSettle());
      stepUntil(
        setup,
        (v) =>
          v.state === "moving" &&
          v.onboard.some((c) => c.id === "transit-passenger:rm-atomic"),
      );
      const before = snapshotsOf(setup);
      assert.throws(
        () =>
          setup.ops.settleAfterStopRemoval(
            setup.s.transit,
            removalFor(setup),
            setup.vehicles,
            setup.queues,
            50,
          ),
        /queue phase boom/,
      );
      assert.deepEqual(
        snapshotsOf(setup),
        before,
        "a queue-phase failure restores vehicles, queues, operations and fleet exactly",
      );
    }

    // Vehicle phase throws midway: the partition completes one rider
    // (mutating the onboard list) and then the requeue enqueue for the
    // other rider is made to fail.
    {
      class FlagQueues extends PassengerQueueSystem {
        failEnqueue = false;
        override enqueue(
          stopId: string,
          lineId: string,
          directionKey: string,
          cohort: Parameters<
            InstanceType<typeof PassengerQueueSystem>["enqueue"]
          >[3],
        ): boolean {
          if (this.failEnqueue) throw new Error("vehicle phase boom");
          return super.enqueue(stopId, lineId, directionKey, cohort);
        }
      }
      const queues = new FlagQueues();
      const s = scenario(20, 2, "bus");
      const mid = s.transit.placeStop(
        "surface_stop",
        8,
        1,
        new TreasurySystem(1_000_000),
      ).id!;
      const byX = new Map(
        s.transit.listStops().map((stop) => [stop.x, stop.id] as const),
      );
      const a = byX.get(2)!,
        last = byX.get(13)!;
      assert.deepEqual(
        s.transit.setLineStops(s.line, [a, mid, last]),
        { ok: true },
        "fixture: three-stop line",
      );
      const fleet = new TransitFleetSystem();
      const ops = new TransitOperationsSystem();
      ops.setFleetPolicy(fleet);
      ops.setFleetLimit(s.line, 1);
      const vehicles = new TransitVehicleSystem();
      const enqueue = (id: string, alighting: string, weight: number) =>
        assert.equal(
          queues.enqueue(a, s.line, "forward", {
            id,
            personTripId: id,
            travelerWeight: weight,
            lineId: s.line,
            directionKey: "forward",
            boardingStopId: a,
            alightingStopId: alighting,
            destinationRoadNodeId: "n:13,2",
            enqueuedTick: 0,
            transferLegs: [],
          }),
          true,
          `fixture: cohort ${id} queued`,
        );
      enqueue("transit-passenger:rm-atomic-to-mid", mid, 10);
      enqueue("transit-passenger:rm-atomic-degenerate", a, 5);
      let tick = 0;
      let dwelling: ListedVehicle | undefined;
      for (; tick < 600 && !dwelling; tick++) {
        ops.step(
          tick,
          s.transit,
          vehicles,
          queues,
          s.graph,
          s.path,
          (e) => e.freeFlowTicks,
        );
        dwelling = vehicles
          .listVehicles()
          .find(
            (v) =>
              v.state === "dwell" &&
              v.stopIndex === 1 &&
              !v.stopServiced &&
              v.onboard.some(
                (c) => c.id === "transit-passenger:rm-atomic-to-mid",
              ),
          );
      }
      assert.ok(
        dwelling,
        "fixture: the vehicle dwells unserviced at mid carrying both riders",
      );
      const setup = { s, a, mid, last, fleet, ops, vehicles, queues };
      const before = snapshotsOf(setup);
      queues.failEnqueue = true;
      assert.throws(
        () =>
          ops.settleAfterStopRemoval(
            s.transit,
            removalFor(setup),
            vehicles,
            queues,
            tick + 1,
          ),
        /vehicle phase boom/,
      );
      assert.deepEqual(
        snapshotsOf(setup),
        before,
        "a vehicle-phase failure restores vehicles, queues, operations and fleet exactly",
      );
    }
  });
}

// ---- 5R slice 2: active modes (5R.1), traveler utility (5R.2), left-behind passengers (5R.5).
{
  const { ACTIVE_MODE_RULES } =
    await import("../src/simulation/mobility/MobilityScheduler.ts");
  const { SimulationCore } =
    await import("../src/simulation/core/SimulationCore.ts");
  const { TransitFleetSystem } =
    await import("../src/simulation/transit/TransitOperationsSystem.ts");
  type Segment = {
    key: string;
    share: number;
    moneyWeightTicksPerCurrency: number;
    carAvailable: boolean;
    reducedMobility: boolean;
  };
  const mixed: Segment[] = [
    {
      key: "lower|car",
      share: 0.2,
      moneyWeightTicksPerCurrency: 8,
      carAvailable: true,
      reducedMobility: false,
    },
    {
      key: "lower|no-car",
      share: 0.2,
      moneyWeightTicksPerCurrency: 8,
      carAvailable: false,
      reducedMobility: false,
    },
    {
      key: "upper|car",
      share: 0.54,
      moneyWeightTicksPerCurrency: 2,
      carAvailable: true,
      reducedMobility: false,
    },
    {
      key: "reduced-mobility",
      share: 0.06,
      moneyWeightTicksPerCurrency: 4,
      carAvailable: true,
      reducedMobility: true,
    },
  ];
  function segmentedRun(opts: {
    enabled: boolean;
    segments: Segment[];
    tripTo?: string;
    ticks?: number;
    mode?: "bus" | "brt";
    congestion?: number;
  }) {
    const s = scenario(20, 0, opts.mode ?? "brt");
    s.transit.setEnabled(s.line, opts.enabled);
    const m = new MobilityScheduler();
    let car = 0;
    let carSubmissions = 0;
    const t0 = {
      ...trip,
      destinationRoadNodeId: opts.tripTo ?? trip.destinationRoadNodeId,
    };
    for (let t = 0; t <= (opts.ticks ?? 100); t++)
      m.tick({
        tick: t,
        roadGraph: s.graph,
        transit: s.transit,
        pathfinding: s.path,
        roadTravelTime: (e) => e.freeFlowTicks * (opts.congestion ?? 4),
        generateTrips: () => (t === 100 ? [t0] : []),
        submitCarTrip: (_, w) => {
          car += w;
          carSubmissions++;
        },
        travelerSegments: () => opts.segments,
      });
    const byMode = (mode: string) =>
      m
        .snapshotState()
        .decisions.filter((d) => d.mode === mode)
        .reduce((sum, d) => sum + d.travelerWeight, 0);
    return { m, car, carSubmissions, byMode };
  }

  test("5R.2 segmented travelers conserve trip weight and submit one car trip at most", () => {
    const r = segmentedRun({ enabled: true, segments: mixed });
    const total = ["car", "transit", "walk", "cycle", "unmet"].reduce(
      (sum, mode) => sum + r.byMode(mode),
      0,
    );
    assert.ok(Math.abs(total - 20) < 1e-9);
    assert.ok(r.carSubmissions <= 1);
    assert.ok(Math.abs(r.car - r.byMode("car")) < 1e-9);
    assert.ok(
      Math.abs(
        r.m.passengers.totalWaitingWeight() +
          r.m.vehicles
            .listVehicles()
            .reduce(
              (sum, v) =>
                sum + v.onboard.reduce((x, c) => x + c.travelerWeight, 0),
              0,
            ) +
          r.m.operations.snapshotLine("transit-line:1")
            .completedPassengerWeight -
          r.byMode("transit"),
      ) < 1e-9,
    );
  });

  test("5R acceptance: competitive transit removes car trips and serves car-free travelers", () => {
    const without = segmentedRun({ enabled: false, segments: mixed });
    const withTransit = segmentedRun({ enabled: true, segments: mixed });
    assert.ok(without.car > 0);
    assert.ok(
      withTransit.car < without.car,
      `car weight ${withTransit.car} should fall below ${without.car}`,
    );
    assert.ok(withTransit.byMode("transit") > 0);
    assert.ok(
      withTransit.byMode("unmet") < without.byMode("unmet") ||
        without.byMode("unmet") === 0,
    );
  });

  test("5R.1 short trips walk, middle trips cycle, and car-free travelers cannot drive", () => {
    const carFree: Segment[] = [
      {
        key: "no-car",
        share: 1,
        moneyWeightTicksPerCurrency: 4,
        carAvailable: false,
        reducedMobility: false,
      },
    ];
    const short = segmentedRun({
      enabled: false,
      segments: carFree,
      tripTo: "n:5,2",
    });
    assert.equal(short.byMode("walk"), 20);
    const middle = segmentedRun({
      enabled: false,
      segments: carFree,
      tripTo: "n:13,2",
    });
    assert.equal(middle.byMode("cycle"), 20);
    assert.equal(middle.car, 0);
    for (const r of [short, middle]) {
      const before = r.m.snapshotState();
      const [trace] = r.m.streetJourneys();
      assert.ok(trace);
      assert.equal(trace.id, trip.id);
      assert.equal(trace.mode, r === short ? "walk" : "cycle");
      assert.equal(trace.travelerWeight, 20);
      assert.equal(trace.path.length, r === short ? 4 : 12);
      assert.deepEqual(trace.path[0], { x: 2, y: 2 });
      assert.deepEqual(r.m.snapshotState(), before);
      assert.ok(Object.isFrozen(trace.path));
      r.m.restoreState(before);
      assert.deepEqual(r.m.streetJourneys(), []);
    }
    const reduced = segmentedRun({
      enabled: false,
      segments: [{ ...carFree[0]!, reducedMobility: true }],
      tripTo: "n:13,2",
    });
    assert.equal(
      reduced.byMode("cycle"),
      0,
      "reduced-mobility travelers do not cycle",
    );
    assert.equal(
      reduced.byMode("walk"),
      0,
      `walks past ${ACTIVE_MODE_RULES.maxAccessibleWalkCells} cells are not offered`,
    );
    assert.equal(
      reduced.byMode("unmet"),
      20,
      "without step-free transit or a car the trip is unmet",
    );
  });

  test("MOB-04 live trips respect shared-street bicycle access without losing travelers", async () => {
    const { serializeCore, hydrateCore } = await import("../src/save/save.ts");
    const run = (road: "local" | "arterial") => {
      const terrain = new TerrainGrid(
        18,
        6,
        Array.from({ length: 108 }, () => ({
          elevation: 0.5,
          water: false,
          buildable: true,
          biome: "grass" as const,
        })),
      );
      const core = new SimulationCore({
        terrain,
        seed: 41,
        startingFunds: 1e6,
      });
      assert.ok(
        core.buildRoad(
          Array.from({ length: 16 }, (_, x) => ({ x: x + 1, y: 2 })),
          road,
        ).ok,
      );
      core.personTrips.generate = () => [
        { ...trip, destinationRoadNodeId: "n:16,2", departureTick: 100 },
      ];
      core.step(100);
      const decisions = core.mobility.snapshotState().decisions;
      assert.ok(
        Math.abs(decisions.reduce((sum, d) => sum + d.travelerWeight, 0) - 20) <
          1e-9,
      );
      const cycles = core.mobility
        .streetJourneys()
        .filter((j) => j.mode === "cycle");
      return { core, cycles, decisions };
    };
    const safe = run("local");
    assert.ok(safe.cycles[0]?.path.every((cell) => cell.y === 2));
    assert.ok(safe.decisions.some((d) => d.mode === "cycle"));
    const arterial = run("arterial");
    assert.ok(!arterial.decisions.some((d) => d.mode === "cycle"));
    assert.deepEqual(arterial.cycles, []);
    const saved = serializeCore(safe.core);
    assert.deepEqual(serializeCore(hydrateCore(saved)), saved);
  });

  test("MOB-04 weights the shortest legal cycling distance even when the preview is faster on a longer route", () => {
    const terrain = new TerrainGrid(
      45,
      7,
      Array.from({ length: 315 }, () => ({
        elevation: 0.5,
        water: false,
        buildable: true,
        biome: "grass" as const,
      })),
    );
    const core = new SimulationCore({ terrain, seed: 41, startingFunds: 1e6 });
    assert.ok(
      core.buildRoad(
        Array.from({ length: 41 }, (_, i) => ({ x: i + 1, y: 3 })),
        "collector",
      ).ok,
    );
    assert.ok(
      core.buildRoad(
        [
          { x: 1, y: 2 },
          ...Array.from({ length: 41 }, (_, i) => ({ x: i + 1, y: 1 })),
          { x: 41, y: 2 },
        ],
        "local",
      ).ok,
    );
    const start = "n:1,3",
      end = "n:41,3";
    const preview = core.transportation3R.previewBicycleJourney(
      core.transportationGraph,
      [start],
      [end],
    );
    assert.ok(
      preview?.nodeIds.includes("n:20,1"),
      "physical-time preview favors the longer local route",
    );
    core.personTrips.generate = () => [
      {
        ...trip,
        originRoadNodeId: start,
        destinationRoadNodeId: end,
        departureTick: 100,
      },
    ];
    const owner = core.transportation3R;
    const original = owner.routeSharedStreetBicycle.bind(owner);
    let searches = 0;
    owner.routeSharedStreetBicycle = (...args) => {
      searches++;
      return original(...args);
    };
    core.step(100);
    assert.equal(searches, 1, "one live OD search for all eligible segments");
    assert.ok(
      core.mobility
        .streetJourneys()
        .some(
          (j) =>
            j.mode === "cycle" &&
            j.path.every((cell) => cell.y === 3) &&
            j.path.length === 41,
        ),
    );
    assert.ok(
      Math.abs(
        core.mobility
          .snapshotState()
          .decisions.reduce((sum, d) => sum + d.travelerWeight, 0) - 20,
      ) < 1e-9,
    );
  });

  test("5R.5 a full vehicle leaves riders behind without losing them", () => {
    const s = scenario(50, 0, "bus");
    const m = new MobilityScheduler();
    const fleet = new TransitFleetSystem();
    m.operations.setFleetPolicy(fleet);
    m.operations.setFleetLimit(s.line, 2);
    const big = { ...trip, travelerWeight: 150 };
    for (let t = 0; t < 140; t++)
      m.tick({
        tick: t,
        roadGraph: s.graph,
        transit: s.transit,
        pathfinding: s.path,
        roadTravelTime: (e) => e.freeFlowTicks,
        generateTrips: () => (t === 0 ? [{ ...big, departureTick: 0 }] : []),
        submitCarTrip: () => {},
        travelerSegments: () => [
          {
            key: "step-free",
            share: 1,
            moneyWeightTicksPerCurrency: 4,
            carAvailable: false,
            reducedMobility: true,
          },
        ],
      });
    const transitWeight = m
      .snapshotState()
      .decisions.filter((d) => d.mode === "transit")
      .reduce((sum, d) => sum + d.travelerWeight, 0);
    assert.equal(transitWeight, 150);
    assert.ok(
      fleet.lineView(s.line).leftBehindWeight > 0,
      "a 60-seat bus leaves riders on the platform",
    );
    const onboard = m.vehicles
      .listVehicles()
      .reduce(
        (sum, v) => sum + v.onboard.reduce((x, c) => x + c.travelerWeight, 0),
        0,
      );
    assert.ok(
      Math.abs(
        onboard +
          m.passengers.totalWaitingWeight() +
          m.operations.snapshotLine(s.line).completedPassengerWeight -
          150,
      ) < 1e-9,
    );
  });

  test("5R.2 the live core prices money by income and splits travelers by the bands housed at the origin", () => {
    const core = new SimulationCore({ width: 16, height: 10, seed: 3 });
    const hooks = core as unknown as {
      travelerSegments(trip: MobilityPersonTrip): readonly Segment[];
      generalizedTravelCost(
        mode: "car" | "transit",
        trip: MobilityPersonTrip,
        plan: unknown,
        segment?: Segment,
      ): number | null;
    };
    const segments = hooks.travelerSegments(trip);
    assert.ok(
      Math.abs(segments.reduce((sum, segment) => sum + segment.share, 0) - 1) <
        1e-9,
    );
    assert.ok(segments.some((segment) => !segment.carAvailable));
    assert.ok(segments.some((segment) => segment.reducedMobility));
    const plan = {
      mode: "transit",
      nodeIds: [],
      legs: [],
      totalGeneralizedCost: 50,
      walkingTicks: 4,
      expectedWaitTicks: 10,
      inVehicleTicks: 30,
      transferPenaltyTicks: 0,
      fare: 3,
      boardings: 1,
      transfers: 0,
    };
    const lower = hooks.generalizedTravelCost(
      "transit",
      trip,
      plan,
      segments.find((segment) => segment.key === "lower|no-car"),
    );
    const upper = hooks.generalizedTravelCost(
      "transit",
      trip,
      plan,
      segments.find((segment) => segment.key === "upper|car"),
    );
    assert.ok(lower !== null && upper !== null);
    assert.ok(
      Math.abs(lower - upper - (8 - 2) * 3) < 1e-9,
      "a $3 fare weighs 18 ticks more on a lower-income traveler",
    );
    assert.ok(core.mobilitySnapshot.activeModeShare >= 0);
  });

  test("5R audit F7: active-mode boundaries - reduced walk 4 vs 5 cells, cycle 40 vs 41 cells", () => {
    function wideRun(destinationRoadNodeId: string, segment: Segment) {
      const terrain = new TerrainGrid(
        48,
        5,
        Array.from({ length: 48 * 5 }, () => ({
          elevation: 0.5,
          water: false,
          buildable: true,
          biome: "grass" as const,
        })),
      );
      const roads = new RoadSystem(terrain);
      const treasury = new TreasurySystem(1e6);
      roads.placePath(
        Array.from({ length: 46 }, (_, i) => ({ x: i + 1, y: 2 })),
        "local",
        treasury,
      );
      const graph = new TransportationGraph();
      graph.rebuildIfNeeded(roads);
      assert.ok(
        graph.findNodeAt(42, 2),
        "fixture: the wide road spans the cycle boundary",
      );
      const transit = new TransitNetworkSystem(terrain, roads);
      const m = new MobilityScheduler();
      const path = new PathfindingSystem();
      const t0 = { ...trip, destinationRoadNodeId };
      for (let t = 0; t <= 100; t++)
        m.tick({
          tick: t,
          roadGraph: graph,
          transit,
          pathfinding: path,
          roadTravelTime: (e) => e.freeFlowTicks,
          generateTrips: () => (t === 100 ? [t0] : []),
          submitCarTrip: () => {},
          travelerSegments: () => [segment],
        });
      return (mode: string) =>
        m
          .snapshotState()
          .decisions.filter((d) => d.mode === mode)
          .reduce((sum, d) => sum + d.travelerWeight, 0);
    }
    const reduced: Segment = {
      key: "reduced",
      share: 1,
      moneyWeightTicksPerCurrency: 4,
      carAvailable: false,
      reducedMobility: true,
    };
    assert.equal(
      wideRun("n:6,2", reduced)("walk"),
      20,
      "exactly 4 cells is within the accessible walk limit",
    );
    assert.equal(
      wideRun("n:7,2", reduced)("unmet"),
      20,
      "5 cells exceeds the accessible walk limit, and reduced-mobility travelers do not cycle",
    );
    const rider: Segment = { ...reduced, key: "rider", reducedMobility: false };
    assert.equal(
      wideRun("n:42,2", rider)("cycle"),
      20,
      "exactly 40 cells is within the cycle limit",
    );
    assert.equal(
      wideRun("n:43,2", rider)("unmet"),
      20,
      "41 cells exceeds the cycle limit (and the 12-cell walk limit)",
    );
  });

  test("5R audit F7: origin income mix - fabricated lower-only and upper-only origins produce the exact ownership shares", () => {
    const core = new SimulationCore({ width: 16, height: 10, seed: 3 });
    const hooks = core as unknown as {
      travelerSegments(trip: MobilityPersonTrip): readonly Segment[];
    };
    core.housingRelocation.restoreState({
      allocations: [
        {
          buildingId: "origin-lower",
          band: "lower",
          tenure: "renter",
          residents: 20,
        },
        {
          buildingId: "origin-upper",
          band: "upper",
          tenure: "renter",
          residents: 10,
        },
      ],
      unplaced: [],
      totals: {
        movedResidents: 0,
        displacedResidents: 0,
        rehousedDisplacedResidents: 0,
        failedSearchResidents: 0,
      },
    });
    const segmentOf = (segments: readonly Segment[], key: string) => {
      const segment = segments.find((item) => item.key === key);
      assert.ok(segment, `expected a ${key} segment`);
      return segment;
    };
    const lower = hooks.travelerSegments({
      ...trip,
      originBuildingId: "origin-lower",
    });
    assert.equal(
      lower.length,
      3,
      "a lower-only origin splits into lower|car, lower|no-car, and reduced-mobility",
    );
    assert.ok(
      Math.abs(segmentOf(lower, "lower|car").share - 0.94 * 0.55) < 1e-9,
      "lower car share is (1 - 0.06) x 55% ownership",
    );
    assert.ok(
      Math.abs(segmentOf(lower, "lower|no-car").share - 0.94 * 0.45) < 1e-9,
      "lower no-car share is (1 - 0.06) x 45%",
    );
    assert.equal(
      segmentOf(lower, "lower|car").moneyWeightTicksPerCurrency,
      8,
      "lower band money weight",
    );
    assert.equal(segmentOf(lower, "lower|car").carAvailable, true);
    assert.equal(segmentOf(lower, "lower|no-car").carAvailable, false);
    const lowerReduced = segmentOf(lower, "reduced-mobility");
    assert.ok(
      Math.abs(lowerReduced.share - 0.06) < 1e-9 &&
        lowerReduced.reducedMobility,
      "the reduced-mobility share is carved out first",
    );
    assert.ok(
      Math.abs(lower.reduce((sum, segment) => sum + segment.share, 0) - 1) <
        1e-9,
      "lower-only shares sum to one",
    );

    const upper = hooks.travelerSegments({
      ...trip,
      originBuildingId: "origin-upper",
    });
    assert.equal(
      upper.length,
      3,
      "an upper-only origin splits into upper|car, upper|no-car, and reduced-mobility",
    );
    assert.ok(
      Math.abs(segmentOf(upper, "upper|car").share - 0.94 * 0.95) < 1e-9,
      "upper car share is (1 - 0.06) x 95% ownership",
    );
    assert.ok(
      Math.abs(segmentOf(upper, "upper|no-car").share - 0.94 * 0.05) < 1e-9,
      "upper no-car share is (1 - 0.06) x 5%",
    );
    assert.equal(
      segmentOf(upper, "upper|car").moneyWeightTicksPerCurrency,
      2,
      "upper band money weight",
    );
    assert.ok(
      Math.abs(upper.reduce((sum, segment) => sum + segment.share, 0) - 1) <
        1e-9,
      "upper-only shares sum to one",
    );
  });
}

test("active journey history is bounded and independent of parking and live route counters", () => {
  const s = scenario();
  s.transit.setEnabled(s.line, false);
  const m = new MobilityScheduler();
  const before = { ...s.path.diagnostics };
  m.tick({
    tick: 100,
    roadGraph: s.graph,
    transit: s.transit,
    pathfinding: s.path,
    roadTravelTime: (e) => e.freeFlowTicks,
    routeCar: () => null,
    generateTrips: () =>
      Array.from({ length: 130 }, (_, i) => ({
        ...trip,
        id: "walker-" + i,
        destinationRoadNodeId: "n:4,2",
      })),
    submitCarTrip: () => assert.fail("no car available"),
    travelerSegments: () => [
      {
        key: "no-car",
        share: 1,
        moneyWeightTicksPerCurrency: 4,
        carAvailable: false,
        reducedMobility: false,
      },
    ],
  });
  assert.equal(m.streetJourneys().length, 128);
  assert.equal(m.streetJourneys()[0]?.id, "walker-2");
  assert.equal(m.streetJourneys().at(-1)?.mode, "walk");
  assert.deepEqual(s.path.diagnostics, before);
});
