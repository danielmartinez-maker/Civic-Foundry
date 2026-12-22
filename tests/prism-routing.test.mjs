import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import test from "node:test";
import { SimulationCore } from "../src/simulation/core/SimulationCore.ts";
import { buildLaneGroups } from "../src/simulation/transportation/LaneGroupBuilder.ts";
import { MovementAwarePathfindingSystem } from "../src/simulation/transportation/MovementAwarePathfindingSystem.ts";
import {
  buildRoutingTopology,
  routingStateKey,
} from "../src/simulation/transportation/RoutingTopology.ts";
import { VEHICLE_PERMISSION } from "../src/simulation/transportation/TransportNetworkTypes.ts";
import { TerrainGrid } from "../src/world/terrain/TerrainGrid.ts";

const executable =
  process.argv[2] ?? "engine/prism/target/debug/prism-city-inspect";
const car = VEHICLE_PERMISSION.privateCar;
const bus = VEHICLE_PERMISSION.bus;

function compare(topology, queries) {
  const reference = new MovementAwarePathfindingSystem();
  const expected = queries.map(({ from, to, permissions }) =>
    reference.findRoute(topology, from, to, { permissions, costEpoch: 0 }),
  );
  const request = { states: topology.states, arcs: topology.arcs, queries };
  const output = invoke(request);
  assert.equal(output.status, 0, output.stderr);
  assert.deepEqual(JSON.parse(output.stdout), expected);
  return expected;
}

function invoke(request) {
  const output = spawnSync(executable, ["--route-batch", "-"], {
    input: JSON.stringify(request),
    encoding: "utf8",
  });
  assert.ifError(output.error);
  return output;
}

function playedGrid() {
  const width = 11;
  const height = 9;
  const terrain = new TerrainGrid(
    width,
    height,
    Array.from({ length: width * height }, () => ({
      elevation: 0.5,
      water: false,
      buildable: true,
      biome: "grass",
    })),
  );
  const core = new SimulationCore({
    terrain,
    seed: 87,
    startingFunds: 2_000_000,
  });
  for (let y = 0; y < height; y += 2) {
    assert.ok(
      core.buildRoad(
        Array.from({ length: width }, (_, x) => ({ x, y })),
        "local",
      ).ok,
    );
  }
  for (let x = 0; x < width; x += 2) {
    assert.ok(
      core.buildRoad(
        Array.from({ length: height }, (_, y) => ({ x, y })),
        "collector",
      ).ok,
    );
  }
  core.transportation3R.refreshNetwork(core.roads, core.transportationGraph);
  const snapshot = core.transportation3R.networkSnapshot();
  const topology = buildRoutingTopology(snapshot, buildLaneGroups(snapshot));
  return { junctions: snapshot.junctions, topology };
}

test("the native routing heap matches the current game on a played road grid", () => {
  const { junctions, topology } = playedGrid();
  const queries = Array.from({ length: 120 }, (_, index) => ({
    from: junctions[(index * 7) % junctions.length].id,
    to: junctions[(index * 17 + 5) % junctions.length].id,
    permissions: index % 2 ? car : bus,
  }));
  assert.ok(topology.arcs.length > 100);
  assert.ok(compare(topology, queries).filter(Boolean).length > 90);
});

function equalCostTopology() {
  const states = ["A", "B", "C", "D"].map((junctionId) => ({ junctionId }));
  const entered = [
    { junctionId: "B", incomingCarriagewayId: "ab" },
    { junctionId: "C", incomingCarriagewayId: "ac" },
    { junctionId: "D", incomingCarriagewayId: "bd" },
    { junctionId: "D", incomingCarriagewayId: "cd" },
  ];
  states.push(...entered);
  states.sort((a, b) => routingStateKey(a).localeCompare(routingStateKey(b)));
  const [b, c, db, dc] = entered;
  const makeArc = (id, from, toState, permissions, movementId) => ({
    id,
    fromStateKey: routingStateKey(from),
    toState,
    carriagewayId: toState.incomingCarriagewayId,
    movementId,
    permissions,
    traversalTicks: 10,
    movementPenaltyTicks: 0,
  });
  const a = { junctionId: "A" };
  const arcs = [
    makeArc("a-b", a, b, car | bus),
    makeArc("a-c", a, c, car | bus),
    makeArc("b-d", b, db, bus, "bus-only"),
    makeArc("c-d", c, dc, car | bus, "through"),
  ];
  return {
    revision: 0,
    states,
    arcs,
    outgoingArcs: (state) =>
      arcs.filter((arc) => arc.fromStateKey === routingStateKey(state)),
  };
}

test("permissions, equal-cost turns, unreachable destinations, and zero-length routes match", () => {
  const topology = equalCostTopology();
  const expected = compare(topology, [
    { from: "A", to: "D", permissions: car },
    { from: "A", to: "D", permissions: bus },
    { from: "A", to: "D", permissions: 0 },
    { from: "D", to: "A", permissions: bus },
    { from: "A", to: "A", permissions: car },
    { from: "A", to: "missing", permissions: car },
  ]);
  assert.deepEqual(expected[0].movementIds, ["through"]);
  assert.deepEqual(expected[1].movementIds, ["bus-only"]);
  assert.equal(expected[2], null);
  assert.equal(expected[3], null);
  assert.equal(expected[4].totalCost, 0);
  assert.equal(expected[5], null);
});

test("the native routing boundary rejects dangling arcs", () => {
  const { states, arcs } = equalCostTopology();
  arcs[0].toState = { junctionId: "missing", incomingCarriagewayId: "ab" };
  const output = invoke({ states, arcs, queries: [] });
  assert.equal(output.status, 1);
  assert.match(output.stderr, /UnknownState/);
});
