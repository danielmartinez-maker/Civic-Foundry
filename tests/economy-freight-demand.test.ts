import assert from "node:assert/strict";
import test from "node:test";

import {
  FreightDemandSystem,
  type FreightOrder,
} from "../src/simulation/economy/FreightDemandSystem.ts";
import { TradeSystem } from "../src/simulation/economy/TradeSystem.ts";
import { InventorySystem } from "../src/simulation/economy/InventorySystem.ts";
import type { Firm } from "../src/simulation/economy/FirmSystem.ts";
import { SimulationCore } from "../src/simulation/core/SimulationCore.ts";
import {
  TerrainGrid,
  type TerrainCell,
} from "../src/world/terrain/TerrainGrid.ts";

function flat(width = 10, height = 5) {
  const cells: TerrainCell[] = Array.from({ length: width * height }, () => ({
    elevation: 0.5,
    water: false,
    buildable: true,
    biome: "grass" as const,
  }));
  return new TerrainGrid(width, height, cells);
}

test("gateway list is stable for boundary-connected road graph", () => {
  const core = new SimulationCore({ terrain: flat() });
  core.buildRoad(
    Array.from({ length: 10 }, (_, x) => ({ x, y: 2 })),
    "local",
  );
  core.transportationGraph.rebuildIfNeeded(core.roads);
  const trade = new TradeSystem();
  trade.rebuildGateways(core.transportationGraph, 10, 5);
  assert.deepEqual(
    trade.listGateways().map((gateway) => gateway.id),
    ["gateway:0:2", "gateway:9:2"],
  );
});

test("industrial input order rejects local suppliers", () => {
  const demand = new FreightDemandSystem();
  const order: FreightOrder = {
    id: "o1",
    commodity: "industrial_inputs",
    quantity: 5,
    destinationKind: "firm",
    destinationId: "firm:i",
    createdTick: 10,
    priority: 1,
    status: "waiting",
  };
  const match = demand.matchOrder(
    order,
    [
      { kind: "firm", id: "firm:local", available: 50 },
      { kind: "gateway", id: "gateway:0:2", available: Infinity },
    ],
    (candidate) => (candidate.kind === "firm" ? 1 : 10),
  );
  assert.equal(match?.originKind, "gateway");
});

test("lower generalized cost wins and stable id breaks ties", () => {
  const demand = new FreightDemandSystem();
  const order: FreightOrder = {
    id: "o2",
    commodity: "manufactured_goods",
    quantity: 5,
    destinationKind: "firm",
    destinationId: "firm:w",
    createdTick: 10,
    priority: 1,
    status: "waiting",
  };
  const match = demand.matchOrder(
    order,
    [
      { kind: "firm", id: "firm:b", available: 5 },
      { kind: "firm", id: "firm:a", available: 5 },
    ],
    () => 20,
  );
  assert.equal(match?.originId, "firm:a");
});

test("#433 replenishment does not query completed history and counts restored active demand", (t) => {
  const demand = new FreightDemandSystem();
  const stock = new InventorySystem();
  const firm: Firm = {
    id: "firm:1",
    buildingId: "building:1",
    zone: "industrial",
    archetype: "light_manufacturing",
    status: "operating",
    jobCapacity: 12,
    filledJobs: 12,
    vacancies: 0,
    productivity: 1,
    cashHealth: 1,
    consecutiveLossCycles: 0,
    consecutiveRecoveryCycles: 0,
    formationTick: 0,
    lastOperatingMargin: 0,
  };
  for (let index = 0; index < 10_000; index++) {
    const order = demand.createExportOrder(
      firm.id,
      "manufactured_goods",
      1,
      "gateway:0:2",
      index,
    );
    demand.markDispatched(order.id, `shipment:${index + 1}`);
    demand.markDelivered(order.id);
  }
  const [active] = demand.createReplenishmentOrders([firm], stock, 10_000);
  assert.ok(active);
  demand.markDispatched(active.id, "shipment:10001");
  const stored = demand.snapshotState();
  const restored = new FreightDemandSystem();
  restored.restoreState(stored);
  const historyRead = t.mock.method(restored, "listOrders");
  assert.deepEqual(
    restored.createReplenishmentOrders([firm], stock, 10_001),
    [],
  );
  restored.retry(active.id);
  assert.deepEqual(
    restored.createReplenishmentOrders([firm], stock, 10_002),
    [],
  );
  restored.cancel(active.id);
  const [renewed] = restored.createReplenishmentOrders([firm], stock, 10_003);
  assert.equal(renewed?.quantity, active.quantity);
  assert.equal(historyRead.mock.callCount(), 0);
  assert.equal(
    restored.snapshotState().orders.length,
    stored.orders.length + 1,
  );
  assert.equal(restored.getOrder("order:1")?.status, "delivered");
});
