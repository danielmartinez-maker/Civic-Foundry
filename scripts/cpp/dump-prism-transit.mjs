import { mkdirSync, writeFileSync } from "node:fs";
import assert from "node:assert/strict";
import { format } from "prettier";
import { hashTransit } from "../../src/native/ShadowSimulationRunner.ts";
import { TerrainGrid } from "../../src/world/terrain/TerrainGrid.ts";
import { RoadSystem } from "../../src/world/roads/RoadSystem.ts";
import { TreasurySystem } from "../../src/simulation/treasury/TreasurySystem.ts";
import { TransportationGraph } from "../../src/simulation/traffic/TransportationGraph.ts";
import { PathfindingSystem } from "../../src/simulation/traffic/PathfindingSystem.ts";
import { TransitNetworkSystem } from "../../src/simulation/transit/TransitNetworkSystem.ts";
import {
  TransitFleetSystem,
  TransitOperationsSystem,
} from "../../src/simulation/transit/TransitOperationsSystem.ts";
import { TransitVehicleSystem } from "../../src/simulation/transit/TransitVehicleSystem.ts";
import { PassengerQueueSystem } from "../../src/simulation/transit/PassengerQueueSystem.ts";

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
const a = network.placeStop("surface_stop", 2, 1, treasury).id;
const b = network.placeStop("surface_stop", 8, 1, treasury).id;
assert.ok(a && b);
const line = network.createLine("bus", "Crosstown");
assert.equal(network.setLineStops(line, [a, b]).ok, true);
network.setEnabled(line, true);
network.setFare(line, 2);
network.setHeadway(line, 20);
const fleet = new TransitFleetSystem();
fleet.addDepot("bus_depot", 0, 0);
const operations = new TransitOperationsSystem();
operations.setFleetPolicy(fleet);
operations.setFleetLimit(line, 2);
const vehicles = new TransitVehicleSystem();
const queues = new PassengerQueueSystem();
const path = new PathfindingSystem();
const step = (tick) =>
  operations.step(
    tick,
    network,
    vehicles,
    queues,
    graph,
    path,
    (edge) => edge.freeFlowTicks,
  );
const snapshot = () => ({
  network: network.snapshot(),
  fleet: fleet.snapshot(),
  operations: operations.snapshotState(),
});
const hash = () => {
  const h = hashTransit({ network, fleet, operations });
  return Object.fromEntries(
    Object.entries({ value: h.value, ...h.sections }).map(([k, v]) => [
      k,
      v.toString(),
    ]),
  );
};
step(0);
assert.ok(
  vehicles.listVehicles().length > 0 &&
    fleet.snapshot().units.some((unit) => unit.state === "in_service"),
);
const liveFleet = snapshot();
const liveHash = hash();
network.setEnabled(line, false);
step(1);
const disabledLine = snapshot();
const disabledHash = hash();
assert.ok(
  disabledLine.fleet.units.length > 0 &&
    disabledLine.fleet.units.every((unit) => unit.state !== "in_service"),
);
step(2);
assert.deepEqual(fleet.snapshot().units, disabledLine.fleet.units);
const root = new URL("../../tests/fixtures/prism-transit/", import.meta.url);
mkdirSync(root, { recursive: true });
for (const [name, data] of Object.entries({
  "inputs.json": { liveFleet, disabledLine },
  "hashes.json": { liveFleet: liveHash, disabledLine: disabledHash },
}))
  writeFileSync(
    new URL(name, root),
    await format(JSON.stringify(data), { parser: "json" }),
  );
