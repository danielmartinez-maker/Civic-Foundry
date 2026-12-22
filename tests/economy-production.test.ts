import test from 'node:test';
import assert from 'node:assert/strict';
import { InventorySystem } from '../src/simulation/economy/InventorySystem.ts';
import { ProductionSystem } from '../src/simulation/economy/ProductionSystem.ts';
import type { Firm } from '../src/simulation/economy/FirmSystem.ts';

const base: Firm = { id: 'firm:m', buildingId: 'b:m', zone: 'industrial', archetype: 'light_manufacturing', status: 'operating', jobCapacity: 10, filledJobs: 10, vacancies: 0, productivity: 1, cashHealth: 0.5, consecutiveLossCycles: 0, consecutiveRecoveryCycles: 0, formationTick: 0, lastOperatingMargin: 0 };
const wholesaler: Firm = { ...base, id: 'firm:w', buildingId: 'b:w', zone: 'commercial', archetype: 'wholesale_logistics' };
const retailer: Firm = { ...base, id: 'firm:r', buildingId: 'b:r', zone: 'commercial', archetype: 'retail_local' };

test('manufacturer produces no goods without industrial inputs', () => {
  const inventories = new InventorySystem();
  const result = new ProductionSystem().runFirmCycle(base, inventories, { utilityRatio: 1, serviceRatio: 1, localDemand: 1 });
  assert.equal(result.produced.manufactured_goods ?? 0, 0);
  assert.ok(result.lostOutputFromInputShortage > 0);
});

test('wholesale conversion is one-to-one', () => {
  const inventories = new InventorySystem();
  inventories.seed(wholesaler.id, 'manufactured_goods', 12);
  const result = new ProductionSystem().runFirmCycle(wholesaler, inventories, { utilityRatio: 1, serviceRatio: 1, localDemand: 1 });
  assert.equal(result.consumed.manufactured_goods, result.produced.consumer_goods);
});

test('retail consumes consumer goods only when demand exists', () => {
  const inventories = new InventorySystem();
  inventories.seed(retailer.id, 'consumer_goods', 10);
  const noDemand = new ProductionSystem().runFirmCycle(retailer, inventories, { utilityRatio: 1, serviceRatio: 1, localDemand: 0 });
  assert.equal(noDemand.consumed.consumer_goods ?? 0, 0);
});

test('shipment cargo can be delivered only once', () => {
  const inventories = new InventorySystem();
  inventories.seed('firm:s', 'manufactured_goods', 10);
  const token = inventories.dispatchCargo('firm:s', 'manufactured_goods', 6, 'shipment:1');
  assert.equal(inventories.get('firm:s', 'manufactured_goods').onHand, 4);
  inventories.receiveCargo('firm:d', token);
  assert.equal(inventories.get('firm:d', 'manufactured_goods').onHand, 6);
  assert.throws(() => inventories.receiveCargo('firm:d', token));
});

test('cancelled local cargo returns to source exactly once', () => {
  const inventories = new InventorySystem();
  inventories.seed('firm:s', 'manufactured_goods', 10);
  const token = inventories.dispatchCargo('firm:s', 'manufactured_goods', 6, 'shipment:2');
  inventories.cancelCargo(token);
  assert.equal(inventories.get('firm:s', 'manufactured_goods').onHand, 10);
  assert.throws(() => inventories.cancelCargo(token));
});

test("ECO-02 installed capacity scales physical output and conserves stock", () => {
  const inventories = new InventorySystem();
  const grown = { ...base, jobCapacity: 21, filledJobs: 21 };
  inventories.seed(grown.id, "industrial_inputs", 4);
  const result = new ProductionSystem().runFirmCycle(grown, inventories, {
    utilityRatio: 1, serviceRatio: 1, localDemand: 1, installedCapacity: true,
  });
  assert.equal(result.throughput, 3);
  assert.equal(inventories.get(grown.id, "industrial_inputs").onHand, 1);
  assert.equal(inventories.get(grown.id, "manufactured_goods").onHand, 3);
});

test("ECO-02 capacity does not bypass utilities, storage, demand or the legacy path", () => {
  const grown = { ...wholesaler, jobCapacity: 12, filledJobs: 12 };
  const run = (installedCapacity: boolean, utilityRatio: number, existing = 0) => {
    const stock = new InventorySystem();
    stock.syncFirm(grown);
    stock.seed(grown.id, "manufactured_goods", 8);
    stock.seed(grown.id, "consumer_goods", existing);
    return new ProductionSystem().runFirmCycle(grown, stock, {
      installedCapacity, utilityRatio, serviceRatio: 1, localDemand: 1,
    }).throughput;
  };
  assert.equal(run(false, 1), 2);
  assert.equal(run(true, 0.5), 1.5);
  assert.equal(run(true, 1, 79), 1);
  const stock = new InventorySystem();
  const shop = { ...retailer, jobCapacity: 4, filledJobs: 4 };
  stock.seed(shop.id, "consumer_goods", 10);
  const result = new ProductionSystem().runFirmCycle(shop, stock, {
    installedCapacity: true, utilityRatio: 1, serviceRatio: 1, localDemand: 0.5,
  });
  assert.equal(result.soldConsumerGoods, 0.5);
});

test("looking at the stock of a business that is still opening does not change it", () => {
  const forming = { ...retailer, status: "forming" as const };
  const inventories = new InventorySystem();
  inventories.listForFirm(forming.id);
  inventories.shortageRatio(forming.id);
  assert.deepEqual(inventories.snapshotState().records, []);
  inventories.syncFirm({ ...forming, status: "operating" });
  assert.equal(inventories.get(forming.id, "consumer_goods").targetStock, 20);
  assert.equal(inventories.get(forming.id, "consumer_goods").storageCapacity, 40);
});

test("a business whose stock was looked at too early in an older save orders goods again", () => {
  const inventories = new InventorySystem();
  const blank = { onHand: 0, targetStock: 0, storageCapacity: 100, reservedInbound: 0, reservedOutbound: 0 };
  const kept = { ...blank, onHand: 3, targetStock: 20, storageCapacity: 40 };
  inventories.restoreState({
    records: [
      { firmId: retailer.id, commodity: "consumer_goods", record: blank },
      { firmId: "firm:other", commodity: "consumer_goods", record: kept },
    ],
    cargo: [],
  });
  inventories.syncFirm(retailer);
  inventories.syncFirm({ ...retailer, id: "firm:other" });
  assert.equal(inventories.get(retailer.id, "consumer_goods").targetStock, 20);
  assert.deepEqual(inventories.get("firm:other", "consumer_goods"), kept);
});
