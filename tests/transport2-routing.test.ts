import assert from 'node:assert/strict';
import test from 'node:test';
import { MovementAwarePathfindingSystem } from '../src/simulation/transportation/MovementAwarePathfindingSystem.ts';
import { type RoutingArc, type RoutingState, routingStateKey, type RoutingTopology } from '../src/simulation/transportation/RoutingTopology.ts';
import { ALL_VEHICLE_PERMISSIONS, VEHICLE_PERMISSION } from '../src/simulation/transportation/TransportNetworkTypes.ts';
import { DynamicRoutingSystem } from '../src/simulation/transportation/MovementAwarePathfindingSystem.ts';
import { GeneralizedTravelCostSystem } from '../src/simulation/transportation/MovementAwarePathfindingSystem.ts';
import { ParkingAuthoritySystem } from '../src/simulation/transportation/TransportNetworkStore.ts';
import { TransportationIncidentSystem } from '../src/simulation/transportation/TransportNetworkStore.ts';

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
      arc(
        "a:BD",
        bEntered,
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
      arc(
        "a:BC",
        state("B", "c:AB"),
        "C",
        "c:BC",
        1,
        CAR,
        "m:B:through",
      ),
      arc(
        "a:CD",
        state("C", "c:BC"),
        "D",
        "c:CD",
        1,
        CAR,
        "m:C:right",
      ),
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

  assert.ok(
    finder.findRoute(graph, "A", "B", { ...options, costEpoch: 4 }),
  );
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
      () => costs.evaluate({ ...result.input, inVehicleTimeTicks: Number.NaN }),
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
