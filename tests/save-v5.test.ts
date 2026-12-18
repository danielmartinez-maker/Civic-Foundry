import test from "node:test";
import assert from "node:assert/strict";
import { SimulationCore } from "../src/simulation/core/SimulationCore.ts";
import {
  TerrainGrid,
  type TerrainCell,
} from "../src/world/terrain/TerrainGrid.ts";
import {
  hydrateCore,
  serializeCore,
  serializeCoreV4,
} from "../src/save/save.ts";
import { hydrateCoreV5, serializeCoreV5 } from "../src/save/saveV5.ts";
import type { TransitPassengerCohort } from "../src/simulation/transit/PassengerQueueSystem.ts";

function flatTerrain(width = 16, height = 6): TerrainGrid {
  const cells: TerrainCell[] = Array.from({ length: width * height }, () => ({
    elevation: 0.5,
    water: false,
    buildable: true,
    biome: "grass",
  }));
  return new TerrainGrid(width, height, cells);
}

function transitCore(): SimulationCore {
  const core = new SimulationCore({
    terrain: flatTerrain(),
    seed: 55,
    startingFunds: 1_000_000,
  });
  core.buildRoad(
    Array.from({ length: 12 }, (_, i) => ({ x: i + 1, y: 3 })),
    "local",
  );
  core.transportationGraph.rebuildIfNeeded(core.roads);
  const a = core.transit.placeStop("surface_stop", 2, 2, core.treasury).id!;
  const b = core.transit.placeStop("surface_stop", 10, 2, core.treasury).id!;
  const line = core.transit.createLine("bus", "V5 Line");
  assert.equal(core.transit.setLineStops(line, [a, b]).ok, true);
  core.transit.setHeadway(line, 20);
  core.transit.setFare(line, 2);
  core.transit.setEnabled(line, true);
  core.mobility.operations.setFleetLimit(line, 1);
  const passenger: TransitPassengerCohort = {
    id: "save-passenger:1",
    personTripId: "save-trip:1",
    travelerWeight: 25,
    lineId: line,
    directionKey: "forward",
    boardingStopId: a,
    alightingStopId: b,
    destinationRoadNodeId: "n:10,3",
    enqueuedTick: 0,
    transferLegs: [],
  };
  core.mobility.passengers.enqueue(a, line, "forward", passenger);
  core.step(14);
  assert.ok(core.mobility.vehicles.listVehicles().length > 0);
  return core;
}

test("default save API is V9 while explicit V5 round-trips authoritative transit state exactly", () => {
  const core = transitCore();
  const save = serializeCore(core);
  assert.equal(save.saveVersion, 30);
  const defaultRestored = hydrateCore(save);
  assert.deepEqual(serializeCore(defaultRestored), save);
  const saveV5 = serializeCoreV5(core);
  assert.equal(saveV5.saveVersion, 5);
  const restored = hydrateCoreV5(saveV5);
  assert.deepEqual(serializeCoreV5(restored), saveV5);
});

test("Save V5 active transit continuation is deterministic", () => {
  const uninterrupted = transitCore();
  const save = serializeCoreV5(uninterrupted);
  const restored = hydrateCoreV5(save);
  uninterrupted.step(120);
  restored.step(120);
  assert.deepEqual(serializeCoreV5(restored), serializeCoreV5(uninterrupted));
});

test("Save V5 rejects corrupt transit references before returning a core", () => {
  const save = structuredClone(serializeCoreV5(transitCore()));
  const first = save.transit.mobility.vehicles.vehicles[0];
  assert.ok(first);
  if (first) (first as { lineId: string }).lineId = "transit-line:missing";
  assert.throws(
    () => hydrateCoreV5(save),
    /invalid transit vehicle line reference/,
  );
});

function busyV5Core() {
  const core = new SimulationCore({
    terrain: flatTerrain(16, 8),
    seed: 55,
    startingFunds: 1_000_000,
  });
  core.buildRoad(
    Array.from({ length: 14 }, (_, i) => ({ x: i + 1, y: 3 })),
    "local",
  );
  core.transportationGraph.rebuildIfNeeded(core.roads);
  const a = core.transit.placeStop("surface_stop", 2, 2, core.treasury).id!;
  const b = core.transit.placeStop("surface_stop", 12, 2, core.treasury).id!;
  const line = core.transit.createLine("bus", "V5 Fleet Line");
  assert.equal(core.transit.setLineStops(line, [a, b]).ok, true);
  core.transit.setHeadway(line, 20);
  core.transit.setFare(line, 2);
  core.transit.setEnabled(line, true);
  core.mobility.operations.setFleetLimit(line, 3);
  let inFlight = 0;
  for (let waited = 0; waited < 900 && inFlight < 3; waited++) {
    core.step(1);
    inFlight = core.mobility.vehicles.listVehicles().length;
  }
  assert.equal(inFlight, 3, "fixture: three runs are in flight on the line");
  const unledgered = core.transit.createLine("bus", "No Ledger Line");
  assert.equal(core.transit.setLineStops(unledgered, [a, b]).ok, true);
  assert.ok(
    !core.mobility.operations
      .snapshotState()
      .lines.some((entry) => entry.lineId === unledgered),
    "fixture: the second line has no operations ledger entry",
  );
  return { core, line, unledgered };
}

test("V5 adoption binds every in-flight vehicle exactly once, and the V12 migration binds none twice", () => {
  const { core, line } = busyV5Core();
  const saveV5 = serializeCoreV5(core);
  assert.equal(
    saveV5.transit.mobility.vehicles.vehicles.length,
    3,
    "fixture: the V5 save carries three in-flight vehicles",
  );
  const assertBoundOnce = (label: string, restored: SimulationCore) => {
    const vehicles = restored.mobility.vehicles.listVehicles();
    const fleet = restored.transitFleet.snapshot();
    assert.equal(
      fleet.runs.length,
      vehicles.length,
      `${label}: exactly one run per in-flight vehicle`,
    );
    assert.equal(
      new Set(fleet.runs.map((run) => run.vehicleId)).size,
      vehicles.length,
      `${label}: no vehicle is bound twice`,
    );
    assert.equal(
      new Set(fleet.units.map((unit) => unit.id)).size,
      fleet.units.length,
      `${label}: no duplicate fleet units`,
    );
    assert.equal(
      fleet.units.filter((unit) => unit.state === "in_service").length,
      vehicles.length,
      `${label}: every bound unit is in service`,
    );
    assert.equal(
      new Set(fleet.units.map((unit) => unit.vehicleId)).size,
      vehicles.length,
      `${label}: every vehicle is claimed by exactly one unit`,
    );
    assert.ok(
      fleet.units.every((unit) => unit.lineId === line),
      `${label}: the ledger-less line gets no units`,
    );
    restored.transitFleet.assertBoundTo(vehicles);
  };

  const restoredV5 = hydrateCoreV5(structuredClone(saveV5));
  assertBoundOnce("V5 hydration", restoredV5);
  assert.equal(
    restoredV5.transitFleet.snapshot().units.length,
    3,
    "V5 hydration binds all three vehicles despite no fleet state in the envelope",
  );

  // Forge the ledger limit below the in-flight count, then run the whole chain:
  // adoption must still bind every vehicle, and the V12 migration step must
  // skip the already-bound vehicles instead of binding them a second time.
  const draft = structuredClone(saveV5) as unknown as {
    transit: {
      mobility: {
        operations: { lines: { lineId: string; fleetLimit: number }[] };
      };
    };
  };
  const ledger = draft.transit.mobility.operations.lines.find(
    (entry) => entry.lineId === line,
  );
  assert.ok(ledger, "fixture: the forged draft carries the busy line ledger");
  ledger.fleetLimit = 1;
  const chained = hydrateCore(structuredClone(draft));
  assertBoundOnce("current chain with limit below vehicle count", chained);
  assert.equal(
    chained.transitFleet.snapshot().units.length,
    3,
    "the chain binds three vehicles even though the ledger limit says one",
  );
  chained.step(25);
  assertBoundOnce("current chain after 25 ticks", chained);
});

test("V4 migrates honestly to empty V5 transit state", () => {
  const legacyCore = new SimulationCore({
    terrain: flatTerrain(),
    seed: 99,
    startingFunds: 100_000,
  });
  legacyCore.buildRoad(
    [
      { x: 1, y: 3 },
      { x: 2, y: 3 },
      { x: 3, y: 3 },
    ],
    "local",
  );
  const v4 = serializeCoreV4(legacyCore);
  assert.equal(v4.saveVersion, 4);
  const migrated = hydrateCoreV5(v4);
  assert.deepEqual(migrated.transit.listStops(), []);
  assert.deepEqual(migrated.transit.listLines(), []);
  assert.equal(migrated.mobility.vehicles.listVehicles().length, 0);
  assert.equal(serializeCoreV5(migrated).saveVersion, 5);
});
