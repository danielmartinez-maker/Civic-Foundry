import assert from "node:assert/strict";
import test from "node:test";

import { hydrateCore, hydrateCoreV6, serializeCore, serializeCoreV5, serializeCoreV6 } from "../src/save/save.ts";
import { SimulationCore } from "../src/simulation/core/SimulationCore.ts";
import { TerrainGrid, type TerrainCell } from "../src/world/terrain/TerrainGrid.ts";

import { seedOccupiedParcelSites } from "./support/parcelTrafficFixture.ts";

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
  for (let x = 4; x <= 12; x++)
    core.paintZone([{ x, y: 11 }], "residential");
  for (let x = 22; x <= 27; x++)
    core.paintZone([{ x, y: 11 }], "commercial");
  for (let x = 28; x <= 34; x++)
    core.paintZone([{ x, y: 11 }], "industrial");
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
  uninterrupted.transportation3R.parking.restore(loaded.transportation3R.parking.snapshot());
  uninterrupted.transportation3R.incidents.restore(loaded.transportation3R.incidents.snapshot());
  // V6 also predates households (Save V20): migration forms them fresh at each
  // band's legacy mix, and Phase 8 travel demand derives from them, so the
  // reference's drifted household types cannot be recovered from a V6 save.
  // Mirror the migrated registry (and life-cycle state) for the same reason.
  uninterrupted.households.restore(loaded.households.snapshot());
  uninterrupted.households.restoreLifeCycle(loaded.households.lifeCycleSnapshot());
  uninterrupted.step(700);
  loaded.step(700);
  assert.deepEqual(serializeCoreV6(loaded), serializeCoreV6(uninterrupted));
});

// Accepted limitation, stated in docs/ARCHITECTURE.md: a pre-V20 save carries no
// household cohorts, so loading one forms them at each band's legacy mix and
// Phase 8 travel demand starts at exactly legacy multipliers there, while the
// uninterrupted run's households have life-cycle drift. The two cities then
// diverge only through household-type-dependent travel (trip weights and
// traveler segments). From a V20+ save cohorts persist, so no such divergence
// exists and no mirror is needed.
test("a pre-V20 save diverges from the uninterrupted run only through household-type-dependent travel", () => {
  const uninterrupted = buildCity();
  advanceUntilFreight(uninterrupted);
  const save = serializeCoreV6(uninterrupted);
  const loaded = hydrateCoreV6(structuredClone(save));

  // The uninterrupted run's households have drifted off the legacy mix by now.
  const referenceDemand = uninterrupted.travelDemandSnapshot();
  assert.ok(referenceDemand.buildings.length > 0);
  assert.ok(
    referenceDemand.buildings.some(
      (building) => building.commuteMultiplier !== 1 || building.shoppingMultiplier !== 1,
    ),
    "uninterrupted households have drifted off the legacy mix",
  );

  // A pre-V20 save carries no cohorts: the migrated core starts with none and
  // forms them at the legacy mix on the first housing cycle after load (tick
  // 310 in this fixture), so its demand starts at exactly legacy while the
  // reference demand above already reflects drift. Their trips diverge from
  // there; the resume test above proves everything V6 encodes is otherwise
  // identical once both run from the same registry.
  assert.equal(loaded.households.people(), 0, "no cohorts are carried by a V6 save");
  for (let i = 0; i < 100 && loaded.households.people() === 0; i++) loaded.step(1);
  assert.ok(loaded.households.people() > 0, "migrated households form on the first housing cycle");
  const loadedDemand = loaded.travelDemandSnapshot();
  assert.ok(loadedDemand.buildings.length > 0, "migrated households derive demand");
  assert.ok(
    loadedDemand.buildings.every(
      (building) => building.commuteMultiplier === 1 && building.shoppingMultiplier === 1,
    ),
    "demand from migrated (legacy-mix) households is exactly legacy",
  );
  assert.notDeepEqual(loadedDemand, referenceDemand);
  uninterrupted.step(700);
  loaded.step(700);
  assert.notDeepEqual(
    loaded.travelDemandSnapshot(),
    uninterrupted.travelDemandSnapshot(),
    "drift paths stay different: the loaded city never recovers the reference's pre-save drift",
  );

  // From a current-version save the cohorts persist, so continuation needs no
  // mirror and never diverges. (The native core carries this; a V6-migrated
  // core's housing placements are rebuilt by migration and take a different
  // init path, which is housing state, not household travel demand.)
  const currentSave = serializeCore(uninterrupted);
  const restored = hydrateCore(structuredClone(currentSave));
  uninterrupted.step(300);
  restored.step(300);
  assert.deepEqual(serializeCore(restored), serializeCore(uninterrupted), "V20+ continuation is identical with no mirror");
});

test("bulldozing a road under moving freight settles the named vehicle so an immediate save reloads and continues identically", () => {
  const core = buildCity();
  advanceUntilFreight(core);
  const [vehicle] = core.economyDomain.freightVehicles.listVehicles();
  assert.ok(vehicle, "fixture has an active freight vehicle");
  const orderId = vehicle.shipment.orderId;
  const shipmentId = vehicle.shipment.id;
  assert.equal(core.economyDomain.freightDemand.getOrder(orderId)?.status, "dispatched");

  let demolished = false;
  for (const edgeId of vehicle.routeEdgeIds) {
    const match = /^e:n:(-?\d+),(-?\d+)>n:(-?\d+),(-?\d+)$/.exec(edgeId);
    if (!match) continue;
    for (const cell of [{ x: Number(match[1]), y: Number(match[2]) }, { x: Number(match[3]), y: Number(match[4]) }]) {
      if (core.bulldozeAt(cell.x, cell.y).kind === "road") { demolished = true; break; }
    }
    if (demolished) break;
  }
  assert.ok(demolished, "fixture demolishes a road cell named by the freight vehicle");

  // The settle happens in the bulldoze call itself, before any further tick:
  // the vehicle is gone, its cargo token is cancelled, and its order waits
  // for redispatch — the outcome its next economy step would have produced.
  assert.equal(core.economyDomain.freightVehicles.getVehicle(vehicle.id), undefined, "the named freight vehicle is settled in the bulldoze call");
  assert.equal(core.economyDomain.inventories.getCargo(shipmentId), undefined, "the shipment cargo token is cancelled in the bulldoze call");
  assert.equal(core.economyDomain.freightDemand.getOrder(orderId)?.status, "waiting", "the order returns to waiting in the bulldoze call");

  const save = serializeCore(core);
  const restored = hydrateCore(structuredClone(save));
  assert.deepEqual(serializeCore(restored), save, "a save taken right after the demolition round-trips");
  core.step(240);
  restored.step(240);
  assert.deepEqual(serializeCore(restored), serializeCore(core), "save -> load -> continue matches the unsaved run");
});

function housingTotals(core: SimulationCore) {
  const housing = core.housingRelocation.snapshotState();
  return {
    population: core.population.population,
    housed: housing.allocations.reduce((sum, item) => sum + item.residents, 0),
    unplaced: housing.unplaced.reduce((sum, item) => sum + item.residents, 0),
    allocations: housing.allocations.length,
    cohorts: core.households.snapshot().cohorts.length,
    people: core.households.people(),
  };
}

function assertHousingTotalsMatch(
  actual: ReturnType<typeof housingTotals>,
  expected: ReturnType<typeof housingTotals>,
  label: string,
): void {
  for (const key of ["population", "housed", "unplaced", "people"] as const) {
    assert.ok(
      Math.abs(actual[key] - expected[key]) <= 1e-6,
      `${label}: ${key} ${actual[key]} should match ${expected[key]}`,
    );
  }
}

test("Save V6 through the current chain seeds housing and households at load, matching the native run and a V25 load at the same tick", () => {
  const core = buildCity();
  core.step(1200);
  const native = housingTotals(core);
  assert.ok(native.population > 0, "fixture has residents before the save");
  assert.ok(native.housed > 0, "fixture has placed residents before the save");

  // V6 predates housing placements and households, so nothing to restore:
  // the V7 link seeds placements fresh from the saved population and the
  // V20 link forms households from them, both during hydration. Totals are
  // conserved; only the band/tenure split is the fresh seed placement.
  const loadedFromV6 = hydrateCore(structuredClone(serializeCoreV6(core)));
  const fromV6 = housingTotals(loadedFromV6);
  assert.ok(fromV6.allocations > 0, "V6 load seeds placements at load, before any step");
  assert.ok(fromV6.cohorts > 0, "V6 load forms household cohorts at load, before any step");
  assertHousingTotalsMatch(fromV6, native, "V6 load");

  const loadedFromV25 = hydrateCore(structuredClone(serializeCore(core)));
  assertHousingTotalsMatch(housingTotals(loadedFromV25), native, "V25 load");

  loadedFromV6.step(300);
  loadedFromV25.step(300);
  for (const [loaded, label] of [
    [loadedFromV6, "V6 load"],
    [loadedFromV25, "V25 load"],
  ] as const) {
    const totals = housingTotals(loaded);
    assert.ok(
      Math.abs(totals.housed + totals.unplaced - totals.population) <= 1e-6,
      `${label}: housed plus unplaced accounts for the population after stepping`,
    );
    assert.ok(
      Math.abs(totals.people - totals.housed) <= 1e-6,
      `${label}: household people equal housed residents after stepping`,
    );
  }
});

test("the version-pinned V6 hydrator alone leaves housing uninitialized until the first tick sync", () => {
  const core = buildCity();
  core.step(1200);
  assert.ok(core.population.population > 0, "fixture has residents before the save");

  // hydrateCoreV6 is the V6 envelope reader, not the migration chain:
  // V6 stored no housing state, and seeding placements is the V7 link's
  // migration step. A core returned by the envelope reader alone therefore
  // starts uninitialized (no placements, no cohorts, no people) and forms
  // them on the first tick-time housing sync after load.
  const loaded = hydrateCoreV6(structuredClone(serializeCoreV6(core)));
  const atLoad = housingTotals(loaded);
  assert.ok(atLoad.population > 0, "the saved population is restored");
  assert.equal(atLoad.allocations, 0, "no placements are seeded by the envelope reader");
  assert.equal(atLoad.cohorts, 0, "no cohorts are formed by the envelope reader");
  assert.equal(atLoad.people, 0, "no people are derived before the first housing sync");

  for (let i = 0; i < 100 && loaded.households.people() === 0; i++) loaded.step(1);
  const afterSync = housingTotals(loaded);
  assert.ok(afterSync.allocations > 0, "placements form on the first housing sync after load");
  assert.ok(afterSync.people > 0, "households form with the placements");
  assert.ok(
    Math.abs(afterSync.housed + afterSync.unplaced - afterSync.population) <= 1e-6,
    "housed plus unplaced accounts for the population once housing has synced",
  );
});

test("Save V6 rejects freight routes referencing missing road edges", () => {
  const core = buildCity();
  advanceUntilFreight(core);
  const save = structuredClone(serializeCoreV6(core));
  const [vehicle, ...remainingVehicles] = save.economyDomain.freightVehicles.vehicles;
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
  assert.throws(() => hydrateCoreV6(corrupted), /freight.*road|road.*freight/i);
});

function industrialGateways(): {
  core: SimulationCore;
  firmId: string;
  buildingId: string;
} {
  const core = new SimulationCore({
    terrain: flat(14, 8),
    startingFunds: 3_000_000,
    seed: 17,
  });
  assert.ok(
    core.buildRoad(
      Array.from({ length: 14 }, (_, x) => ({ x, y: 4 })),
      "collector",
    ).ok,
  );
  assert.equal(core.paintZone([{ x: 3, y: 3 }], "industrial").painted, 1);
  assert.ok(core.placeUtility("power", 4, 3).ok);
  assert.ok(core.placeUtility("water", 5, 3).ok);
  seedOccupiedParcelSites(core, [{ x: 3, y: 3, zone: "industrial" }], 0);
  core.step(250);
  const firm = core.economyDomain.firms
    .list()
    .find((row) => row.zone === "industrial");
  assert.ok(firm);
  return { core, firmId: firm.id, buildingId: firm.buildingId };
}

test("#422 removed freight gate settles export cargo and permits immediate load and redispatch", () => {
  const { core, firmId } = industrialGateways();
  const economy = core.economyDomain;
  economy.inventories.seed(firmId, "manufactured_goods", 35);
  // Keep the fixture healthy enough to place its next export; this test isolates
  // route removal from the unrelated first-cycle cost of restocking at a gate.
  economy.inventories.seed(firmId, "industrial_inputs", 40);
  core.step(50);
  const exportOrder = economy.freightDemand
    .listOrders()
    .find(
      (order) =>
        order.destinationKind === "gateway" && order.status === "dispatched",
    );
  assert.ok(exportOrder?.assignedShipmentId);
  const gate = economy.trade.getGateway(exportOrder.destinationId);
  assert.ok(gate);
  const onHand = economy.inventories.get(firmId, "manufactured_goods").onHand;
  const exports = economy.trade.cumulativeExports;
  const treasury = core.treasury.balance;
  assert.deepEqual(
    serializeCore(hydrateCore(structuredClone(serializeCore(core))))
      .economyDomain,
    serializeCore(core).economyDomain,
  );
  assert.equal(core.bulldozeAt(gate.x, gate.y).kind, "road");
  assert.equal(economy.trade.getGateway(gate.id), undefined);
  assert.equal(
    economy.freightDemand.getOrder(exportOrder.id)?.status,
    "cancelled",
  );
  assert.equal(
    economy.inventories.getCargo(exportOrder.assignedShipmentId),
    undefined,
  );
  assert.equal(
    economy.inventories.get(firmId, "manufactured_goods").onHand,
    onHand + exportOrder.quantity,
  );
  assert.equal(economy.trade.cumulativeExports, exports);
  assert.ok(
    core.treasury.balance <= treasury,
    "normal road edit can only debit city cash",
  );
  const after = serializeCore(core);
  const clean = hydrateCore(structuredClone(after));
  assert.deepEqual(serializeCore(clean), after);
  const corrupt = {
    ...after,
    economyDomain: {
      ...after.economyDomain,
      orders: {
        ...after.economyDomain.orders,
        orders: after.economyDomain.orders.orders.map((order) =>
          order.id === exportOrder.id ? { ...order, status: "waiting" } : order,
        ),
      },
    },
  };
  assert.throws(
    () => hydrateCore(corrupt),
    /invalid freight order gateway reference/,
  );
  core.step(300);
  clean.step(300);
  assert.deepEqual(serializeCore(clean), serializeCore(core));
  assert.ok(
    economy.freightDemand
      .listOrders()
      .some(
        (order) =>
          order.originFirmId === firmId &&
          order.destinationKind === "gateway" &&
          order.destinationId !== gate.id &&
          order.status === "delivered",
      ),
  );
});

test("#432 closed firm history survives occupied residential construction at the same legacy lot ID", () => {
  const { core, firmId, buildingId } = industrialGateways();
  assert.equal(core.bulldozeAt(3, 3).kind, "building");
  assert.equal(core.paintZone([{ x: 3, y: 3 }], "residential").painted, 1);
  for (let i = 0; i < 300 && !core.buildings.getAt(3, 3); i++) core.step(10);
  const replacement = core.buildings.getAt(3, 3);
  assert.equal(replacement?.zone, "residential");
  assert.equal(replacement.id, buildingId);
  const closedFirm = core.economyDomain.firms.get(firmId);
  assert.equal(closedFirm?.status, "closed");
  assert.equal(core.economyDomain.firms.getByBuildingId(buildingId), undefined);
  const after = serializeCore(core);
  const loaded = hydrateCore(structuredClone(after));
  assert.deepEqual(loaded.economyDomain.firms.get(firmId), closedFirm);
  assert.deepEqual(serializeCore(loaded), after);
  const invalidActive = {
    ...after,
    economyDomain: {
      ...after.economyDomain,
      firms: {
        ...after.economyDomain.firms,
        firms: after.economyDomain.firms.firms.map((firm) =>
          firm.id === firmId ? { ...firm, status: "operating" } : firm,
        ),
      },
    },
  };
  assert.throws(
    () => hydrateCore(invalidActive),
    /invalid economy firm building reference/,
  );
  core.step(50);
  loaded.step(50);
  assert.deepEqual(serializeCore(loaded), serializeCore(core));
});

test("#438 large treasury ledger round-trips and keeps order through late tick rollback", () => {
  const core = new SimulationCore({
    terrain: flat(8, 8),
    startingFunds: 3_000_000,
    seed: 17,
  });
  for (let i = 0; i < 160_000; i++)
    core.treasury.credit(i % 3, `Ledger fixture ${i}`);
  const before = serializeCore(core);
  const loaded = hydrateCore(structuredClone(before));
  assert.equal(loaded.treasury.balance, core.treasury.balance);
  assert.deepEqual(loaded.treasury.transactions, core.treasury.transactions);
  const ledger = loaded.treasury.transactions;
  const injected = new Error("late treasury fixture failure");
  loaded.kernel.invariants.register({
    id: "zz-long-treasury-fixture",
    cadence: { every: 1 },
    check: () => {
      loaded.treasury.credit(25, "must be rolled back");
      throw injected;
    },
  });
  assert.throws(
    () => loaded.step(1),
    (error) => error instanceof Error && error.cause === injected,
  );
  assert.equal(loaded.clock.tick, core.clock.tick);
  assert.equal(
    loaded.treasury.transactions,
    ledger,
    "rollback preserves public ledger identity",
  );
  assert.deepEqual(serializeCore(loaded), before);
});
