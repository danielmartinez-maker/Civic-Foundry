import test from "node:test";
import assert from "node:assert/strict";
import { SimulationCore } from "../src/simulation/core/SimulationCore.ts";
import {
  TerrainGrid,
  type TerrainCell,
} from "../src/world/terrain/TerrainGrid.ts";
import {
  FreightVehicleSystem,
  type FreightShipment,
} from "../src/simulation/economy/FreightVehicleSystem.ts";
import { TrafficSystem } from "../src/simulation/traffic/TrafficSystem.ts";

function flat(width = 10, height = 5) {
  const cells: TerrainCell[] = Array.from({ length: width * height }, () => ({
    elevation: 0.5,
    water: false,
    buildable: true,
    biome: "grass" as const,
  }));
  return new TerrainGrid(width, height, cells);
}
function setup() {
  const core = new SimulationCore({
    terrain: flat(),
    startingFunds: 1_000_000,
  });
  core.buildRoad(
    Array.from({ length: 10 }, (_, x) => ({ x, y: 2 })),
    "local",
  );
  core.transportationGraph.rebuildIfNeeded(core.roads);
  const start = core.transportationGraph.findNodeAt(0, 2)!;
  const end = core.transportationGraph.findNodeAt(9, 2)!;
  const route = core.pathfinding.findRoute(
    core.transportationGraph,
    start.id,
    end.id,
  )!;
  return { core, route, start, end };
}
function shipment(start: string, end: string, weight = 3): FreightShipment {
  return {
    id: "shipment:1",
    orderId: "order:1",
    commodity: "industrial_inputs",
    quantity: 10,
    vehicleWeight: weight,
    originKind: "gateway",
    originId: "gateway:0:2",
    destinationKind: "firm",
    destinationId: "firm:1",
    originNodeId: start,
    destinationNodeId: end,
    createdTick: 0,
    generalizedCost: 10,
  };
}

test("active freight vehicle contributes vehicleWeight to its current road edge", () => {
  const { start, end, route } = setup();
  const freight = new FreightVehicleSystem();
  freight.dispatch(shipment(start.id, end.id, 3), route, 0);
  assert.ok(Object.values(freight.edgeLoads()).some((load) => load === 3));
});

test("freight load increases authoritative traffic travel time", () => {
  const { core, start, end, route } = setup();
  const traffic = new TrafficSystem();
  traffic.refreshMetrics(core.transportationGraph, {});
  const base = traffic.getEdgeTravelTime(
    core.transportationGraph.getEdge(route.edgeIds[0]!)!,
  );
  const freight = new FreightVehicleSystem();
  for (let i = 0; i < 20; i++)
    freight.dispatch(
      {
        ...shipment(start.id, end.id, 3),
        id: `shipment:${i}`,
        orderId: `order:${i}`,
      },
      route,
      0,
    );
  traffic.refreshMetrics(core.transportationGraph, freight.edgeLoads());
  const loaded = traffic.getEdgeTravelTime(
    core.transportationGraph.getEdge(route.edgeIds[0]!)!,
  );
  assert.ok(loaded > base);
});

test("a truck on a closed street loses every tick it stands still", () => {
  const { core, start, end, route } = setup();
  const freight = new FreightVehicleSystem();
  freight.dispatch(shipment(start.id, end.id, 2), route, 0);
  for (let tick = 1; tick <= 3; tick++)
    freight.step(core.transportationGraph, () => Infinity, tick);
  assert.equal(freight.listVehicles()[0]!.delayTicks, 3);
});

test("completed vehicle releases all road load and emits delivered event", () => {
  const { core, start, end, route } = setup();
  const freight = new FreightVehicleSystem();
  freight.dispatch(shipment(start.id, end.id, 2), route, 0);
  let delivered = false;
  for (let tick = 1; tick < 500 && !delivered; tick++) {
    const events = freight.step(
      core.transportationGraph,
      (e) => e.freeFlowTicks,
      tick,
    );
    delivered = events.some((e) => e.type === "delivered");
  }
  assert.equal(delivered, true);
  assert.deepEqual(freight.edgeLoads(), {});
});

test("synchronous freight route repair emits needs-replan for a demolished edge ahead of the vehicle", () => {
  const { core, start, end, route } = setup();
  const freight = new FreightVehicleSystem();
  const vehicle = freight.dispatch(shipment(start.id, end.id, 2), route, 0);
  assert.ok(core.roads.remove(5, 2));
  core.transportationGraph.rebuildIfNeeded(core.roads);
  const events = freight.repairRoutesAfterRoadChange(core.transportationGraph);
  assert.equal(events.length, 1);
  assert.equal(events[0]!.type, "needs-replan");
  assert.equal(events[0]!.vehicleId, vehicle.id);
  assert.equal(
    events[0]!.currentNodeId,
    "n:4,2",
    "replan context is the last live node before the demolished edge",
  );
  assert.equal(
    freight.getVehicle(vehicle.id),
    undefined,
    "repair removes the stranded vehicle synchronously",
  );
});

test("synchronous freight route repair fails a vehicle whose current edge was demolished at its origin", () => {
  const { core, start, end, route } = setup();
  const freight = new FreightVehicleSystem();
  const vehicle = freight.dispatch(shipment(start.id, end.id, 2), route, 0);
  assert.ok(core.roads.remove(0, 2));
  core.transportationGraph.rebuildIfNeeded(core.roads);
  const events = freight.repairRoutesAfterRoadChange(core.transportationGraph);
  assert.equal(events.length, 1);
  assert.equal(events[0]!.type, "failed");
  assert.equal(events[0]!.vehicleId, vehicle.id);
  assert.equal(freight.getVehicle(vehicle.id), undefined);
});

test("synchronous freight route repair prunes only traversed edges demolished behind the vehicle", () => {
  const { core, start, end, route } = setup();
  const freight = new FreightVehicleSystem();
  const dispatched = freight.dispatch(shipment(start.id, end.id, 2), route, 0);
  let tick = 0;
  let before = freight.getVehicle(dispatched.id)!;
  for (; tick < 300 && before.currentEdgeIndex < 3; tick++) {
    freight.step(core.transportationGraph, (e) => e.freeFlowTicks, tick);
    before = freight.getVehicle(dispatched.id)!;
  }
  assert.ok(
    before.currentEdgeIndex >= 3,
    "fixture vehicle is part-way along its route",
  );
  const match = /^e:n:(-?\d+),(-?\d+)>n:(-?\d+),(-?\d+)$/.exec(
    before.routeEdgeIds[before.currentEdgeIndex]!,
  )!;
  const behindX =
    Number(match[1]) - Math.sign(Number(match[3]) - Number(match[1]));
  assert.ok(core.roads.remove(behindX, Number(match[2])));
  core.transportationGraph.rebuildIfNeeded(core.roads);
  assert.ok(
    before.routeEdgeIds
      .slice(before.currentEdgeIndex)
      .every((id) => core.transportationGraph.getEdge(id)),
    "fixture: only traversed edges are missing",
  );
  const events = freight.repairRoutesAfterRoadChange(core.transportationGraph);
  assert.deepEqual(
    events,
    [],
    "repair does not fail a vehicle whose remaining route is intact",
  );
  const repaired = freight.getVehicle(dispatched.id);
  assert.ok(repaired);
  assert.equal(repaired.currentEdgeIndex, 0);
  assert.equal(
    repaired.routeEdgeIds.length,
    before.routeEdgeIds.length - before.currentEdgeIndex,
  );
  assert.ok(
    repaired.routeEdgeIds.every((id) => core.transportationGraph.getEdge(id)),
    "repaired vehicle names only live edges",
  );
  let delivered = false;
  for (let next = tick + 1; next < tick + 500 && !delivered; next++) {
    delivered = freight
      .step(core.transportationGraph, (e) => e.freeFlowTicks, next)
      .some((e) => e.type === "delivered");
  }
  assert.equal(
    delivered,
    true,
    "the pruned vehicle delivers as it would have without the repair",
  );
});

test("loading-only curb holds freight but does not accept new private cars", () => {
  const { core } = setup();
  const parking = core.transportation3R.parking;
  const bay = {
    id: "inv:curb:fixture",
    destinationId: "fixture",
    capacity: 1,
    occupied: 0,
    legal: true,
    pricePerTrip: 0,
    baseSearchTicks: 6,
    curbRegulation: "loading" as const,
  };
  parking.upsert({ ...bay, curbRegulation: "none" });
  assert.equal(parking.reserve("fixture", "trip:old"), bay.id);
  parking.syncManaged("inv:", [bay]);
  assert.equal(parking.destinationState("fixture").legalCapacity, 0);
  assert.equal(parking.reserve("fixture", "trip:new"), null);
  assert.equal(
    parking.tryLoadFreight("fixture", "freight-vehicle:1", 3),
    "full",
  );
  assert.equal(parking.release("trip:old"), true);
  assert.equal(
    parking.tryLoadFreight("fixture", "freight-vehicle:1", 3),
    "loaded",
  );
  const saved = parking.snapshot();
  assert.ok((saved.reservations[0]?.releaseTick ?? 0) > 3);
  parking.restore(saved);
  assert.equal(
    parking.tryLoadFreight("fixture", "freight-vehicle:2", 3),
    "full",
  );
  assert.equal(parking.releaseDue(saved.reservations[0]!.releaseTick!), 1);
  assert.equal(
    parking.tryLoadFreight("fixture", "freight-vehicle:2", 100),
    "loaded",
  );
});

test("freight queues on the final road edge until the receiving bay becomes available", () => {
  const { core, start, end, route } = setup();
  const freight = new FreightVehicleSystem();
  const vehicle = freight.dispatch(shipment(start.id, end.id), route, 0);
  let arrival: number | undefined;
  for (let tick = 1; tick <= 63; tick++) {
    const events = freight.step(
      core.transportationGraph,
      (e) => e.freeFlowTicks,
      tick,
      () => {
        arrival = tick;
        return "full";
      },
    );
    assert.deepEqual(events, []);
  }
  assert.equal(arrival, 63);
  assert.equal(freight.getVehicle(vehicle.id)?.delayTicks, 1);
  assert.equal(
    freight.getVehicle(vehicle.id)?.currentEdgeIndex,
    route.edgeIds.length - 1,
  );
  assert.deepEqual(freight.edgeLoads(), { [route.edgeIds.at(-1)!]: 3 });
  freight.restoreState(freight.snapshotState());
  assert.deepEqual(
    freight
      .step(
        core.transportationGraph,
        (e) => e.freeFlowTicks,
        64,
        () => "loaded",
      )
      .map((e) => e.type),
    ["delivered"],
  );
  assert.deepEqual(
    freight.step(
      core.transportationGraph,
      (e) => e.freeFlowTicks,
      65,
      () => "loaded",
    ),
    [],
  );
});

test("a freight truck with no available loading bay can still deliver within the bounded fallback", () => {
  const { core, start, end, route } = setup();
  const freight = new FreightVehicleSystem();
  freight.dispatch(shipment(start.id, end.id), route, 0);
  let completion = 0;
  for (let tick = 1; tick < 100; tick++) {
    if (
      freight.step(
        core.transportationGraph,
        (e) => e.freeFlowTicks,
        tick,
        () => "full",
      ).length
    ) {
      completion = tick;
      break;
    }
  }
  assert.equal(completion, 87);
  assert.equal(freight.activeCount(), 0);
});

test("revoking a loading curb drains freight and private holds without reallocating them", () => {
  for (const relabel of [false, true]) {
    const { core } = setup();
    const parking = core.transportation3R.parking;
    const bay = {
      id: "inv:curb:fixture",
      destinationId: "fixture",
      capacity: 2,
      occupied: 0,
      legal: true,
      pricePerTrip: 0,
      baseSearchTicks: 6,
      curbRegulation: "none" as const,
    };
    const lot = {
      ...bay,
      id: "inv:lot:neighbor",
      destinationId: "neighbor",
      capacity: 1,
    };
    parking.upsert(bay);
    assert.equal(parking.reserve("fixture", "trip:grandfather"), bay.id);
    parking.syncManaged("inv:", [{ ...bay, curbRegulation: "loading" }, lot]);
    assert.equal(parking.reserve("neighbor", "trip:neighbor"), lot.id);
    assert.equal(
      parking.tryLoadFreight("fixture", "freight-vehicle:1", 4),
      "loaded",
    );
    parking.syncManaged("inv:", relabel ? [bay, lot] : [lot]);
    assert.equal(
      parking.tryLoadFreight("fixture", "freight-vehicle:2", 5),
      "no-bay",
    );
    assert.equal(parking.releaseDue(16), 1);
    assert.deepEqual(parking.reservedVehicleIds(), [
      "trip:grandfather",
      "trip:neighbor",
    ]);
    assert.equal(
      parking.snapshot().facilities.find((f) => f.id === bay.id)?.occupied,
      1,
    );
    assert.equal(
      parking.snapshot().facilities.find((f) => f.id === lot.id)?.occupied,
      1,
    );
    assert.equal(parking.release("trip:grandfather"), true);
    parking.syncManaged("inv:", relabel ? [bay, lot] : [lot]);
    assert.equal(
      parking.snapshot().facilities.some((f) => f.id === bay.id),
      relabel,
    );
  }
});

test("ordinary firm receiving and regional exports keep their original arrival when using the new policy", () => {
  for (const exportTrip of [false, true]) {
    const { core, start, end, route } = setup();
    const freight = new FreightVehicleSystem();
    const cargo = shipment(start.id, end.id);
    freight.dispatch(
      exportTrip
        ? { ...cargo, destinationKind: "gateway", destinationId: "gateway:9:2" }
        : cargo,
      route,
      0,
    );
    let called = 0;
    for (let tick = 1; tick <= 63; tick++) {
      const events = freight.step(
        core.transportationGraph,
        (e) => e.freeFlowTicks,
        tick,
        () => {
          called++;
          return "no-bay";
        },
      );
      assert.equal(events.length, tick === 63 ? 1 : 0);
      if (tick === 63)
        assert.equal(events[0]?.shipment.quantity, cargo.quantity);
    }
    assert.equal(called, exportTrip ? 0 : 1);
  }
});

test("demolishing the last link under a bay-waiting truck returns its full shipment for replanning", () => {
  const { core, start, end, route } = setup();
  const freight = new FreightVehicleSystem();
  const cargo = shipment(start.id, end.id);
  const vehicle = freight.dispatch(cargo, route, 0);
  for (let tick = 1; tick <= 63; tick++)
    assert.deepEqual(
      freight.step(
        core.transportationGraph,
        (e) => e.freeFlowTicks,
        tick,
        () => "full",
      ),
      [],
    );
  assert.equal(
    freight.getVehicle(vehicle.id)?.currentEdgeIndex,
    route.edgeIds.length - 1,
  );
  assert.ok(core.roads.remove(9, 2));
  core.transportationGraph.rebuildIfNeeded(core.roads);
  const [replan] = freight.repairRoutesAfterRoadChange(
    core.transportationGraph,
  );
  assert.equal(replan?.type, "needs-replan");
  assert.deepEqual(replan?.shipment, cargo);
  assert.deepEqual(
    freight.repairRoutesAfterRoadChange(core.transportationGraph),
    [],
  );
  assert.deepEqual(freight.edgeLoads(), {});
});
