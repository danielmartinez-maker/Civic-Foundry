import test from "node:test";
import { inspectCell } from "../src/ui/Inspector.ts";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { SimulationCore } from "../src/simulation/core/SimulationCore.ts";
import {
  type TerrainCell,
  TerrainGrid,
} from "../src/world/terrain/TerrainGrid.ts";
import {
  GAME_VERSION,
  hydrateCore,
  serializeCore,
  serializeLegacyCore,
} from "../src/save/save.ts";
import {
  hydrateCoreV9,
  serializeCoreV10,
  serializeCoreV9,
  serializeCoreV28,
  serializeCoreV30,
} from "../src/save/saveV9.ts";
import {
  deriveParkingFacilities,
  validateTransportation3R,
} from "../src/simulation/transportation/TransportNetworkStore.ts";
import { serializeCoreV8 } from "../src/save/saveV8.ts";
import { CadastralGraph } from "../src/world/cadastre/CadastralGraph.ts";
import { CadastralMutationSystem } from "../src/world/cadastre/CadastralMutationSystem.ts";

function flatTerrain(width = 8, height = 6): TerrainGrid {
  const cells: TerrainCell[] = Array.from({ length: width * height }, () => ({
    elevation: 0.5,
    water: false,
    buildable: true,
    biome: "grass" as const,
  }));
  return new TerrainGrid(width, height, cells);
}

test("WLD-01 V31 preserves edited terrain, permissions, revision and continuation", () => {
  const core = new SimulationCore({
    terrain: flatTerrain(),
    seed: 71,
    startingFunds: 100_000,
  });
  const request = {
    x: 3,
    y: 3,
    radius: 0,
    operation: "raise",
    amountMeters: 1,
  } as const;
  const quote = core.quoteTerrainSculpt(request);
  assert.equal(core.sculptTerrain(request, quote).ok, true);
  const save = serializeCore(core);
  assert.equal(save.saveFormat, 1);
  assert.equal(save.savedWith, GAME_VERSION);
  assert.equal(save.terrainSculpting.revision, 1);
  assert.deepEqual(
    save.terrainSculpting.buildablePermissions,
    Array(48).fill(true),
  );
  const loaded = hydrateCore(structuredClone(save));
  assert.deepEqual(serializeCore(loaded), save);
  assert.equal(loaded.world.terrainEditRevision, 1);
  assert.equal(loaded.world.terrainSampleAt(3, 3).elevationMeters, 51);
  assert.equal(loaded.terrain.get(3, 3).elevation, 0.51);
  core.step(101);
  loaded.step(101);
  assert.deepEqual(serializeCore(loaded), serializeCore(core));
});

test("WLD-01 V31 migration ignores injected new metadata in V30 and preserves its schema", () => {
  const core = new SimulationCore({ terrain: flatTerrain(), seed: 72 });
  const old = serializeCoreV30(core);
  assert.equal(old.saveVersion, 30);
  assert.equal("terrainSculpting" in old, false);
  const loaded = hydrateCore({
    ...structuredClone(old),
    terrainSculpting: { revision: -1, buildablePermissions: null },
  });
  const save = serializeCore(loaded);
  assert.equal(save.saveFormat, 1);
  assert.equal(save.terrainSculpting.revision, 0);
  assert.deepEqual(
    loaded.world.snapshotAuthoritative(),
    core.world.snapshotAuthoritative(),
  );
});

test("WLD-01 V31 rejects corrupt metadata without changing a live city's future", () => {
  const core = new SimulationCore({ terrain: flatTerrain(), seed: 73 });
  const save = serializeCore(core);
  const badPermissions = Array(48).fill(true);
  badPermissions[0] = false;
  for (const metadata of [
    null,
    {},
    { revision: -1, buildablePermissions: Array(48).fill(true) },
    { revision: 0.5, buildablePermissions: Array(48).fill(true) },
    { revision: 0, buildablePermissions: [] },
    { revision: 0, buildablePermissions: Array(48) },
    { revision: 0, buildablePermissions: badPermissions },
  ]) {
    assert.throws(() =>
      hydrateCore({ ...structuredClone(save), terrainSculpting: metadata }),
    );
    assert.deepEqual(serializeCore(core), save);
  }
  const control = hydrateCore(structuredClone(save));
  core.step(101);
  control.step(101);
  assert.deepEqual(serializeCore(core), serializeCore(control));
});

function urbanFabricCore(): SimulationCore {
  const core = new SimulationCore({
    terrain: flatTerrain(),
    seed: 91,
    startingFunds: 500_000,
  });
  assert.equal(core.buildRoad([{ x: 2, y: 3 }], "local").ok, true);
  assert.equal(core.paintZone([{ x: 2, y: 2 }], "residential").painted, 1);
  core.buildings.restore([
    {
      id: "building:lot:2,2",
      lotId: "lot:2,2",
      x: 2,
      y: 2,
      zone: "residential",
      definitionId: "residential_cottage",
      status: "occupied",
      constructionStartedTick: 0,
      completionTick: 0,
    },
  ]);
  core.rebuildCadastreFromLegacyState();

  const parcel = core.cadastre.listParcels()[0];
  assert.ok(parcel);
  core.zoning.assignParcel(parcel.id, "R5");
  core.propertyMarket.restore({
    holdings: [
      { parcelId: parcel.id, ownerId: "owner:a", reservationValue: 100_000 },
    ],
    transactions: [],
    nextTransactionId: 1,
  });
  core.propertyMarket.transact({
    tick: 3,
    parcelIds: [parcel.id],
    buyerId: "owner:b",
    sellerId: "owner:a",
    purpose: "sale",
    price: 120_000,
    landValue: 80_000,
    improvementValue: 40_000,
  });
  return core;
}

function runtimeMutationSaveCore(): SimulationCore {
  const core = new SimulationCore({
    terrain: flatTerrain(),
    seed: 93,
    startingFunds: 500_000,
  });
  assert.equal(
    core.buildRoad(
      [
        { x: 2, y: 3 },
        { x: 3, y: 3 },
      ],
      "local",
    ).ok,
    true,
  );
  assert.equal(
    core.paintZone(
      [
        { x: 2, y: 2 },
        { x: 3, y: 2 },
      ],
      "residential",
    ).painted,
    2,
  );
  core.buildings.restore([
    {
      id: "building:lot:2,2",
      lotId: "lot:2,2",
      x: 2,
      y: 2,
      zone: "residential",
      definitionId: "residential_cottage",
      status: "occupied",
      constructionStartedTick: 0,
      completionTick: 0,
    },
  ]);
  core.rebuildCadastreFromLegacyState();

  const building = core.buildings.listV2()[0];
  assert.ok(building);
  const parcelId = building.parcelIds[0];
  assert.ok(parcelId);
  const parcel = core.cadastre.getParcel(parcelId);
  assert.ok(parcel);
  assert.equal(
    parcel.areaM2,
    800,
    "fixture must create one two-cell parcel large enough for a legal split",
  );

  core.zoning.assignParcel(parcel.id, "R5");
  core.propertyMarket.restore({
    holdings: [
      { parcelId: parcel.id, ownerId: "owner:a", reservationValue: 100_000 },
    ],
    transactions: [],
    nextTransactionId: 1,
  });
  core.propertyMarket.transact({
    tick: 3,
    parcelIds: [parcel.id],
    buyerId: "owner:b",
    sellerId: "owner:a",
    purpose: "sale",
    price: 120_000,
    landValue: 80_000,
    improvementValue: 40_000,
  });
  return core;
}

test("Save V9 round-trip preserves Urban Fabric authority exactly", () => {
  const core = urbanFabricCore();
  const save = serializeCoreV9(core);

  assert.equal(save.saveVersion, 9);
  assert.equal(save.gameVersion, "0.9.0-urban-fabric");
  assert.deepEqual(save.urbanFabric, core.cadastre.snapshot());
  assert.deepEqual(
    save.zoningV2.parcelAssignments,
    core.zoning.listParcelAssignments(),
  );
  assert.deepEqual(save.buildingsV2, core.buildings.listV2());
  assert.deepEqual(save.propertyMarket, core.propertyMarket.snapshot());

  const restored = hydrateCoreV9(structuredClone(save));
  assert.deepEqual(restored.cadastre.snapshot(), core.cadastre.snapshot());
  assert.deepEqual(
    restored.zoning.listParcelAssignments(),
    core.zoning.listParcelAssignments(),
  );
  assert.deepEqual(restored.buildings.listV2(), core.buildings.listV2());
  assert.deepEqual(
    restored.propertyMarket.snapshot(),
    core.propertyMarket.snapshot(),
  );
});

test("Save V9 preserves historical property transactions across runtime parcel retirement", () => {
  const core = runtimeMutationSaveCore();
  const buildingBefore = core.buildings.listV2()[0];
  assert.ok(buildingBefore);
  const sourceParcelId = buildingBefore.parcelIds[0];
  assert.ok(sourceParcelId);
  const transactionBefore = structuredClone(
    core.propertyMarket.listTransactions()[0],
  );
  assert.ok(transactionBefore);

  const parcelPolygon = core.cadastre.parcelPolygon(sourceParcelId);
  const buildingMaxX = Math.max(
    ...buildingBefore.footprint.map((point) => point.x),
  );
  const parcelMaxX = Math.max(...parcelPolygon.map((point) => point.x));
  assert.ok(
    parcelMaxX - buildingMaxX > 0.2,
    "fixture must leave a safe split corridor beside the building",
  );
  const safeX = buildingMaxX + (parcelMaxX - buildingMaxX) / 2;
  const ys = parcelPolygon.map((point) => point.y);

  const mutation = core.cadastralMutations.splitParcel(sourceParcelId, [
    { x: safeX, y: Math.min(...ys) },
    { x: safeX, y: Math.max(...ys) },
  ]);
  assert.equal(mutation.committed, true, mutation.rejectionReasons.join("; "));
  assert.equal(core.cadastre.getParcel(sourceParcelId), undefined);
  assert.ok(
    core.cadastre
      .listLineage()
      .some((event) => event.sourceParcelIds.includes(sourceParcelId)),
    "retired source parcel must remain represented in cadastral lineage",
  );

  const save = serializeCoreV9(core);
  assert.equal(save.saveVersion, 9);
  assert.deepEqual(save.propertyMarket.transactions[0], transactionBefore);

  const restored = hydrateCoreV9(structuredClone(save));
  assert.deepEqual(
    restored.propertyMarket.listTransactions()[0],
    transactionBefore,
  );
  assert.deepEqual(restored.cadastre.snapshot(), core.cadastre.snapshot());
  assert.deepEqual(restored.buildings.listV2(), core.buildings.listV2());
  assert.deepEqual(
    restored.zoning.listParcelAssignments(),
    core.zoning.listParcelAssignments(),
  );
  assert.deepEqual(
    restored.propertyMarket.snapshot(),
    core.propertyMarket.snapshot(),
  );
  assert.deepEqual(restored.lots.list(), core.lots.list());

  restored.step(10);
  for (const assignment of restored.zoning.listParcelAssignments()) {
    assert.ok(restored.cadastre.getParcel(assignment.parcelId));
  }
  for (const building of restored.buildings.listV2()) {
    assert.ok(
      building.parcelIds.every((parcelId) =>
        restored.cadastre.getParcel(parcelId),
      ),
    );
  }
  for (const holding of restored.propertyMarket.snapshot().holdings) {
    assert.ok(restored.cadastre.getParcel(holding.parcelId));
  }
});

test("Save V9 continuation preserves canonical building lifecycle state after hydration", () => {
  const core = urbanFabricCore();
  const building = core.buildings.listV2()[0];
  assert.ok(building);
  const lifecycle = {
    ...building.lifecycle,
    ageTicks: 4_500,
    condition: 42,
    structuralCondition: 55,
    systemsCondition: 44,
    exteriorCondition: 33,
    maintenanceBacklog: 1_234,
    deferredMaintenanceTicks: 77,
    effectiveAge: 18,
    vacancyDurationTicks: 12,
    distressScore: 61,
    lastMajorRenovationTick: 321,
  };
  core.buildings.restoreV2([{ ...building, lifecycle }]);

  const restored = hydrateCoreV9(structuredClone(serializeCoreV9(core)));
  assert.deepEqual(restored.buildings.listV2()[0]?.lifecycle, lifecycle);

  restored.step(1);
  assert.deepEqual(restored.buildings.listV2()[0]?.lifecycle, lifecycle);
});

test("Save V9 hydration rebuilds legacy lots from persisted cadastral topology", () => {
  const core = new SimulationCore({
    terrain: flatTerrain(),
    seed: 92,
    startingFunds: 500_000,
  });
  assert.equal(core.buildRoad([{ x: 2, y: 3 }], "local").ok, true);
  assert.equal(core.paintZone([{ x: 2, y: 2 }], "residential").painted, 1);
  assert.deepEqual(
    core.lots.list().map((lot) => lot.id),
    ["lot:2,2"],
  );

  const save = serializeCoreV9(core);
  const graph = new CadastralGraph(save.urbanFabric);
  const parcel = graph.listParcels()[0];
  assert.ok(parcel);
  const frontageEdgeId = parcel.frontageEdgeIds[0];
  assert.ok(frontageEdgeId);
  const frontage = graph.getEdge(frontageEdgeId);
  assert.ok(frontage);
  const from = graph.getNode(frontage.fromNodeId)?.point;
  const to = graph.getNode(frontage.toNodeId)?.point;
  assert.ok(from);
  assert.ok(to);

  const midpoint = { x: (from.x + to.x) / 2, y: (from.y + to.y) / 2 };
  const inward = {
    x: (parcel.centroid.x - midpoint.x) * 0.5,
    y: (parcel.centroid.y - midpoint.y) * 0.5,
  };
  const mutation = new CadastralMutationSystem(graph).dedicateRightOfWay(
    parcel.id,
    [
      from,
      to,
      { x: to.x + inward.x, y: to.y + inward.y },
      { x: from.x + inward.x, y: from.y + inward.y },
    ],
  );
  assert.equal(mutation.committed, true, mutation.rejectionReasons.join("; "));
  const residual = graph.getParcel(mutation.resultingParcelIds[0]!);
  assert.ok(residual);
  assert.equal(residual.frontageEdgeIds.length, 0);

  const restored = hydrateCoreV9({
    ...structuredClone(save),
    urbanFabric: graph.snapshot(),
  });
  assert.deepEqual(restored.cadastre.snapshot(), graph.snapshot());
  assert.deepEqual(restored.lots.list(), []);
});

test("Save V8 migrates deterministically into Save V9 Urban Fabric state", () => {
  const source = urbanFabricCore();
  const v8 = serializeCoreV8(source);
  assert.equal(v8.saveVersion, 8);

  const first = hydrateCoreV9(structuredClone(v8));
  const second = hydrateCoreV9(structuredClone(v8));
  assert.deepEqual(first.cadastre.snapshot(), second.cadastre.snapshot());
  assert.deepEqual(first.buildings.listV2(), second.buildings.listV2());
  assert.deepEqual(first.zoning.listParcelAssignments(), []);
  assert.deepEqual(first.propertyMarket.snapshot(), {
    holdings: [],
    transactions: [],
    nextTransactionId: 1,
  });
  assert.equal(serializeCoreV9(first).saveVersion, 9);
});

test("default save API advances to V13 while explicit V8 remains available", () => {
  const core = urbanFabricCore();
  const current = serializeCore(core);
  assert.equal(current.saveFormat, 1);
  assert.equal(current.savedWith, GAME_VERSION);
  const restored = hydrateCore(structuredClone(current));
  assert.deepEqual(restored.cadastre.snapshot(), core.cadastre.snapshot());
  assert.deepEqual(
    restored.propertyMarket.snapshot(),
    core.propertyMarket.snapshot(),
  );
  assert.equal(serializeCoreV8(core).saveVersion, 8);

  const packageJson = JSON.parse(
    readFileSync(new URL("../package.json", import.meta.url), "utf8"),
  ) as { version?: unknown };
  assert.equal(packageJson.version, GAME_VERSION);
});

// Folded from save-v10-transportation.test.ts: block-scoped so its helpers stay local.
{
  function flat(width = 8, height = 6): TerrainGrid {
    const cells: TerrainCell[] = Array.from({ length: width * height }, () => ({
      elevation: 0.5,
      water: false,
      buildable: true,
      biome: "grass",
    }));
    return new TerrainGrid(width, height, cells);
  }

  function transportationCore(): SimulationCore {
    const core = new SimulationCore({
      terrain: flat(),
      startingFunds: 1_000_000,
    });
    assert.equal(
      core.buildRoad(
        [
          { x: 1, y: 3 },
          { x: 2, y: 3 },
          { x: 3, y: 3 },
          { x: 4, y: 3 },
          { x: 5, y: 3 },
          { x: 6, y: 3 },
        ],
        "collector",
      ).ok,
      true,
    );
    core.transportation3R.refreshNetwork(core.roads, core.transportationGraph);
    const edgeId = "e:n:2,3>n:3,3";
    const segmentId = core.transportation3R.segmentIdForLegacyEdge(edgeId);
    assert.ok(segmentId);
    core.transportation3R.incidents.upsert({
      id: "incident:v10",
      kind: "crash",
      segmentId,
      laneIds: [],
      startTick: 0,
      endTick: 100,
      capacityMultiplier: 0.5,
      traversalPenaltyTicks: 20,
      requiredResponse: "police",
    });
    core.transportation3R.parking.upsert({
      id: "parking:v10",
      destinationId: "building:destination",
      capacity: 2,
      occupied: 1,
      legal: true,
      pricePerTrip: 3,
      baseSearchTicks: 5,
      curbRegulation: "metered",
    });
    core.transportation3R.updateCosts(core.transportationGraph, [], 10);
    return core;
  }

  test("default save carries V10 Transportation 3R authority and round-trips it exactly", () => {
    const core = transportationCore();
    const save = serializeCore(core);
    assert.equal(save.saveFormat, 1);
    assert.equal(save.savedWith, GAME_VERSION);
    assert.equal(save.transportation3R.incidents.incidents.length, 1);
    assert.equal(save.transportation3R.parking.facilities.length, 1);
    assert.ok(save.transportation3R.dynamicRouting.costEpoch > 0);

    const restored = hydrateCore(structuredClone(save));
    assert.deepEqual(serializeCore(restored), save);
    assert.deepEqual(
      restored.transportation3R.incidents.snapshot(),
      core.transportation3R.incidents.snapshot(),
    );
    assert.deepEqual(
      restored.transportation3R.parking.snapshot(),
      core.transportation3R.parking.snapshot(),
    );
  });

  test("explicit V9 remains loadable and initializes new Transportation 3R history neutrally", () => {
    const core = transportationCore();
    const v9 = serializeCoreV9(core);
    assert.equal(v9.saveVersion, 9);

    const restored = hydrateCore(structuredClone(v9));
    assert.equal(
      restored.transportation3R.incidents.snapshot().incidents.length,
      0,
    );
    assert.equal(
      restored.transportation3R.parking.snapshot().facilities.length,
      0,
    );
    assert.equal(restored.transportation3R.dynamicRouting.costEpoch, 0);
    assert.ok(
      restored.transportation3R.networkSnapshot().carriageways.length > 0,
    );
    assert.equal(serializeCore(restored).saveFormat, 1);
  });
  test("player street controls (signals, parking meter rate) persist through V10 and reprice parking", () => {
    const core = new SimulationCore({
      terrain: flat(14, 12),
      startingFunds: 2_000_000,
      seed: 5,
    });
    core.buildRoad(
      Array.from({ length: 14 }, (_, x) => ({ x, y: 6 })),
      "collector",
    );
    core.buildRoad(
      Array.from({ length: 12 }, (_, y) => ({ x: 7, y })),
      "collector",
    );
    assert.equal(core.intersectionControlAt(7, 6), "stop");
    assert.deepEqual(core.setIntersectionControl(7, 6, "signal"), { ok: true });

    core.transportation3R.parking.syncManaged("inv:", [
      {
        id: "inv:curb:b",
        destinationId: "b",
        capacity: 4,
        occupied: 0,
        legal: true,
        pricePerTrip: 3,
        baseSearchTicks: 6,
        curbRegulation: "metered",
      },
    ]);
    assert.throws(() => core.setParkingMeterRate(9), /between/);
    core.setParkingMeterRate(2);
    assert.equal(core.transportation3R.parking.meterRateMultiplier, 2);

    const save = serializeCore(core);
    assert.equal(save.transportation3R.parking.meterRateMultiplier, 2);
    const restored = hydrateCore(structuredClone(save));
    assert.equal(restored.intersectionControlAt(7, 6), "signal");
    assert.equal(restored.transportation3R.parking.meterRateMultiplier, 2);
    assert.deepEqual(serializeCore(restored), save);

    const standard = deriveParkingFacilities({
      id: "d",
      zone: "commercial",
      intensity: "high",
      residentCapacity: 0,
      jobCapacity: 30,
      curbFrontageCells: 1,
    });
    const doubled = deriveParkingFacilities(
      {
        id: "d",
        zone: "commercial",
        intensity: "high",
        residentCapacity: 0,
        jobCapacity: 30,
        curbFrontageCells: 1,
      },
      2,
    );
    for (let i = 0; i < standard.length; i++)
      assert.equal(doubled[i]!.pricePerTrip, standard[i]!.pricePerTrip * 2);
    core.setParkingMeterRate(1);
    assert.equal(
      serializeCore(core).transportation3R.parking.meterRateMultiplier,
      undefined,
      "default rate stays out of the save",
    );
  });

  const CUSTOM_TIMING = {
    cycleTicks: 40,
    horizontalThroughTicks: 15,
    horizontalLeftTicks: 5,
    verticalThroughTicks: 15,
    verticalLeftTicks: 5,
    phaseOffsetTicks: 3,
  };

  function signalCrossCore(): SimulationCore {
    const core = new SimulationCore({
      terrain: flat(14, 12),
      startingFunds: 2_000_000,
      seed: 5,
    });
    core.buildRoad(
      Array.from({ length: 14 }, (_, x) => ({ x, y: 6 })),
      "collector",
    );
    core.buildRoad(
      Array.from({ length: 12 }, (_, y) => ({ x: 7, y })),
      "collector",
    );
    assert.deepEqual(core.setIntersectionControl(7, 6, "signal"), { ok: true });
    return core;
  }

  test("custom signal timing persists through Save V24 and continues identically", () => {
    const core = signalCrossCore();
    assert.deepEqual(core.setIntersectionSignalTiming(7, 6, CUSTOM_TIMING), {
      ok: true,
    });
    const junctionId = core.transportation3R.junctionIdForLegacyNode("n:7,6");
    assert.ok(junctionId);

    const save = serializeCore(core);
    assert.equal(save.saveFormat, 1);
    assert.equal(save.savedWith, GAME_VERSION);
    assert.deepEqual(save.transportation3R.intersections.signalTimings, [
      { junctionId, timing: CUSTOM_TIMING },
    ]);

    const restored = hydrateCore(structuredClone(save));
    assert.deepEqual(restored.signalTimingAt(7, 6), CUSTOM_TIMING);
    assert.deepEqual(serializeCore(restored), save);

    core.step(400);
    restored.step(400);
    assert.deepEqual(serializeCore(restored), serializeCore(core));
  });

  test("default signal timing stays out of the V24 save", () => {
    const core = signalCrossCore();
    const save = serializeCore(core);
    assert.equal(save.transportation3R.intersections.signalTimings, undefined);
    assert.equal("signalTimings" in save.transportation3R.intersections, false);
  });

  function curbRoadCore(): SimulationCore {
    const core = new SimulationCore({
      terrain: flat(14, 12),
      startingFunds: 2_000_000,
      seed: 5,
    });
    core.buildRoad(
      Array.from({ length: 14 }, (_, x) => ({ x, y: 6 })),
      "collector",
    );
    core.buildRoad(
      Array.from({ length: 12 }, (_, y) => ({ x: 7, y })),
      "collector",
    );
    return core;
  }

  test("custom curb regulation overrides persist through Save V25 and continue identically", () => {
    const core = curbRoadCore();
    assert.deepEqual(core.setCurbRegulationAt(9, 6, "no-parking"), {
      ok: true,
    });
    assert.deepEqual(core.setCurbRegulationAt(3, 6, "metered"), { ok: true });

    const save = serializeCore(core);
    assert.equal(save.saveFormat, 1);
    assert.equal(save.savedWith, GAME_VERSION);
    assert.deepEqual(save.transportation3R.parking.curbRegulationOverrides, [
      { segmentId: "3,6", regulation: "metered" },
      { segmentId: "9,6", regulation: "no-parking" },
    ]);

    const restored = hydrateCore(structuredClone(save));
    assert.equal(restored.curbRegulationOverrideAt(3, 6), "metered");
    assert.equal(restored.curbRegulationOverrideAt(9, 6), "no-parking");
    assert.deepEqual(serializeCore(restored), save);

    core.step(400);
    restored.step(400);
    assert.deepEqual(serializeCore(restored), serializeCore(core));
  });

  test("default curb regulation stays out of the V25 save", () => {
    const core = curbRoadCore();
    const save = serializeCore(core);
    assert.equal(
      save.transportation3R.parking.curbRegulationOverrides,
      undefined,
    );
    assert.equal(
      "curbRegulationOverrides" in save.transportation3R.parking,
      false,
    );
  });

  test("a V24 save migrates to derived curb regulation and continues byte-identically", () => {
    const core = curbRoadCore();
    const save = serializeCore(core);
    const v24 = {
      ...structuredClone(serializeLegacyCore(core)),
      saveVersion: 24,
      gameVersion: "0.24.0-signal-timing",
    };
    const migrated = hydrateCore(v24);
    assert.equal(serializeCore(migrated).saveFormat, 1);
    assert.equal(migrated.curbRegulationOverrideAt(3, 6), null);
    assert.equal(
      serializeCore(migrated).transportation3R.parking.curbRegulationOverrides,
      undefined,
    );

    core.step(400);
    migrated.step(400);
    assert.deepEqual(serializeCore(migrated), serializeCore(core));
  });

  test("a V24 save stripped of curb overrides continues like an uninterrupted default core", () => {
    const custom = curbRoadCore();
    assert.deepEqual(custom.setCurbRegulationAt(3, 6, "metered"), { ok: true });
    const stripped = structuredClone(serializeLegacyCore(custom));
    delete (
      stripped.transportation3R.parking as { curbRegulationOverrides?: unknown }
    ).curbRegulationOverrides;
    const v24 = {
      ...stripped,
      saveVersion: 24,
      gameVersion: "0.24.0-signal-timing",
    };
    const migrated = hydrateCore(v24);

    const uninterrupted = curbRoadCore();
    migrated.step(400);
    uninterrupted.step(400);
    assert.deepEqual(serializeCore(migrated), serializeCore(uninterrupted));
  });

  test("a V24-labelled save carrying curb overrides ignores the field (pre-V25 semantics)", () => {
    const custom = curbRoadCore();
    assert.deepEqual(custom.setCurbRegulationAt(3, 6, "metered"), { ok: true });
    // Keep the field but relabel V24: pre-V25 semantics have no such field,
    // so it is stripped on migration, never honoured and never rejected.
    const labelled = {
      ...structuredClone(serializeLegacyCore(custom)),
      saveVersion: 24,
      gameVersion: "0.24.0-signal-timing",
    };
    assert.ok(labelled.transportation3R.parking.curbRegulationOverrides);
    const migrated = hydrateCore(labelled);
    assert.equal(migrated.curbRegulationOverrideAt(3, 6), null);
    assert.equal(
      serializeCore(migrated).transportation3R.parking.curbRegulationOverrides,
      undefined,
    );

    const forged = structuredClone(labelled);
    const entries = forged.transportation3R.parking
      .curbRegulationOverrides as unknown as Array<{ regulation: unknown }>;
    entries[0]!.regulation = "sometimes";
    const migratedForged = hydrateCore(forged);
    assert.equal(migratedForged.curbRegulationOverrideAt(3, 6), null);
  });

  function waterDeficitCore(): SimulationCore {
    const core = new SimulationCore({
      terrain: flat(48, 12),
      startingFunds: 500_000,
      seed: 23,
    });
    assert.equal(
      core.buildRoad(
        Array.from({ length: 44 }, (_, i) => ({ x: i + 2, y: 6 })),
        "local",
      ).ok,
      true,
    );
    assert.equal(
      core.paintZone(
        Array.from({ length: 40 }, (_, i) => ({ x: 3 + i, y: 5 })),
        "residential",
      ).painted,
      40,
    );
    assert.equal(core.placeUtility("water", 10, 7).ok, true);
    assert.equal(core.placeUtility("power", 20, 7).ok, true);
    const lots = core.lots.list().filter((lot) => lot.zone === "residential");
    assert.equal(lots.length, 40);
    core.buildings.restore(
      lots.map((lot) => ({
        id: `building:${lot.id}`,
        lotId: lot.id,
        x: lot.x,
        y: lot.y,
        zone: "residential" as const,
        definitionId: "residential_cottage",
        status: "occupied" as const,
        constructionStartedTick: 0,
        completionTick: 0,
      })),
    );
    return core;
  }

  function waterSurplusCore(): SimulationCore {
    const core = new SimulationCore({
      terrain: flat(20, 12),
      startingFunds: 300_000,
      seed: 73,
    });
    core.buildRoad(
      Array.from({ length: 18 }, (_, i) => ({ x: i + 2, y: 7 })),
      "collector",
    );
    core.paintZone(
      [
        { x: 3, y: 6 },
        { x: 4, y: 6 },
        { x: 5, y: 6 },
      ],
      "residential",
    );
    core.paintZone(
      [
        { x: 10, y: 6 },
        { x: 11, y: 6 },
      ],
      "commercial",
    );
    assert.equal(core.placeUtility("power", 4, 8).ok, true);
    assert.equal(core.placeUtility("water", 9, 8).ok, true);
    core.step(500);
    return core;
  }

  test("water storage persists through Save V26 and continues identically", () => {
    const core = waterDeficitCore();
    core.step(11);
    const facilityId = core.utilities
      .listFacilities()
      .find((f) => f.type === "water")!.id;
    const drained = core.waterSupply.snapshot().facilities[0]!.storageUnits;
    assert.ok(
      drained < 150 && drained > 0,
      "storage partly drained before save",
    );

    const save = serializeCore(core);
    assert.equal(save.saveFormat, 1);
    assert.equal(save.savedWith, GAME_VERSION);
    assert.deepEqual(save.waterSupply.facilities, [
      { facilityId, storageUnits: drained },
    ]);

    const restored = hydrateCore(structuredClone(save));
    assert.deepEqual(
      restored.waterSupply.snapshot(),
      core.waterSupply.snapshot(),
    );
    assert.deepEqual(serializeCore(restored), save);

    core.step(400);
    restored.step(400);
    assert.deepEqual(serializeCore(restored), serializeCore(core));
  });

  test("a city with no water facility carries an empty waterSupply in Save V26", () => {
    const core = curbRoadCore();
    const save = serializeCore(core);
    assert.deepEqual(save.waterSupply.facilities, []);
    const restored = hydrateCore(structuredClone(save));
    assert.deepEqual(serializeCore(restored), save);
  });

  test("a V25 save migrates to full water storage and continues byte-identically on a surplus city", () => {
    const core = waterSurplusCore();
    const save = serializeCore(core);
    assert.equal(
      core.waterSupply.snapshot().facilities[0]!.storageUnits,
      150,
      "surplus fixture keeps storage full",
    );
    const v25 = structuredClone(serializeLegacyCore(core)) as unknown as Record<
      string,
      unknown
    >;
    delete v25["waterSupply"];
    v25["saveVersion"] = 25;
    v25["gameVersion"] = "0.25.0-curb-regulation";
    const migrated = hydrateCore(v25);
    assert.deepEqual(migrated.unemploymentDuration.snapshot(), {
      lastTick: null,
      cohorts: [],
    });
    // The old envelope did not record duration. Compare both timelines from the same observation baseline.
    core.unemploymentDuration.restore(
      { lastTick: null, cohorts: [] },
      core.clock.tick,
    );

    assert.equal(serializeCore(migrated).saveFormat, 1);
    assert.equal(
      migrated.waterSupply.snapshot().facilities[0]!.storageUnits,
      150,
    );

    core.step(400);
    migrated.step(400);
    assert.deepEqual(serializeCore(migrated), serializeCore(core));
  });

  test("a V25-labelled save carrying forged waterSupply ignores the field (pre-V26 semantics)", () => {
    const core = waterSurplusCore();
    const labelled = {
      ...structuredClone(serializeLegacyCore(core)),
      saveVersion: 25,
      gameVersion: "0.25.0-curb-regulation",
    };
    type MutableWaterSupply = {
      facilities: Array<{ facilityId: string; storageUnits: number }>;
    };
    (
      labelled.waterSupply as unknown as MutableWaterSupply
    ).facilities[0]!.storageUnits = 3;
    const migrated = hydrateCore(labelled);
    assert.equal(
      migrated.waterSupply.snapshot().facilities[0]!.storageUnits,
      150,
      "forged field stripped, storage starts full",
    );

    const forged = structuredClone(labelled);
    (
      forged.waterSupply as unknown as MutableWaterSupply
    ).facilities[0]!.storageUnits = 1.5;
    const migratedForged = hydrateCore(forged);
    assert.equal(
      migratedForged.waterSupply.snapshot().facilities[0]!.storageUnits,
      150,
      "fractional forged field stripped, never honoured",
    );
  });

  test("a V25 surplus save with edge topology migrates tick-identically over a long run", () => {
    // Surplus city exercising the assignment edges migration must preserve:
    // the water facility at (5,6) is cardinally adjacent to two distinct
    // road components (rows y=5 and y=7), buildings front only one of them,
    // and one occupied building fronts no road at all. (No catalogue
    // building has zero waterDemand, so the unconnected building — demand
    // counted citywide, delivered 0 — is the zero-delivery edge here.)
    const core = new SimulationCore({
      terrain: flat(24, 14),
      startingFunds: 500_000,
      seed: 31,
    });
    assert.equal(
      core.buildRoad(
        Array.from({ length: 9 }, (_, i) => ({ x: 2 + i, y: 5 })),
        "local",
      ).ok,
      true,
    );
    assert.equal(
      core.buildRoad(
        Array.from({ length: 9 }, (_, i) => ({ x: 2 + i, y: 7 })),
        "local",
      ).ok,
      true,
    );
    core.paintZone(
      [
        { x: 3, y: 4 },
        { x: 4, y: 4 },
        { x: 5, y: 4 },
      ],
      "residential",
    );
    core.paintZone(
      [
        { x: 3, y: 8 },
        { x: 4, y: 8 },
        { x: 5, y: 8 },
      ],
      "residential",
    );
    assert.equal(core.placeUtility("water", 5, 6).ok, true);
    assert.equal(core.placeUtility("power", 8, 6).ok, true);
    const lots = core.lots.list().filter((lot) => lot.zone === "residential");
    assert.ok(lots.length >= 6);
    core.buildings.restore([
      ...lots.map((lot) => ({
        id: `building:${lot.id}`,
        lotId: lot.id,
        x: lot.x,
        y: lot.y,
        zone: "residential" as const,
        definitionId: "residential_cottage",
        status: "occupied" as const,
        constructionStartedTick: 0,
        completionTick: 0,
      })),
      {
        id: "building:lot:unconnected",
        lotId: "lot:unconnected",
        x: 20,
        y: 1,
        zone: "residential" as const,
        definitionId: "residential_cottage",
        status: "occupied" as const,
        constructionStartedTick: 0,
        completionTick: 0,
      },
    ]);
    core.step(300);
    assert.equal(
      core.waterSupply.snapshot().facilities[0]!.storageUnits,
      150,
      "surplus fixture keeps storage full",
    );
    assert.ok(
      core.buildings
        .occupied()
        .some((building) => building.lotId === "lot:unconnected"),
      "unconnected building survives stepping",
    );

    const save = serializeCore(core);
    const v25 = structuredClone(serializeLegacyCore(core)) as unknown as Record<
      string,
      unknown
    >;
    delete v25["waterSupply"];
    v25["saveVersion"] = 25;
    v25["gameVersion"] = "0.25.0-curb-regulation";
    const migrated = hydrateCore(v25);
    assert.equal(
      migrated.waterSupply.snapshot().facilities[0]!.storageUnits,
      150,
    );

    core.step(2000);
    migrated.step(2000);
    assert.deepEqual(
      serializeCore(migrated),
      serializeCore(core),
      "migrated V25 surplus run is tick-identical to the uninterrupted run",
    );
  });

  test("wastewater pending persists through the current save and continues identically", () => {
    const core = waterDeficitCore();
    for (
      let i = 0;
      i < 30 &&
      (core.wastewater.snapshot().facilities[0]?.pendingUnits ?? 0) === 0;
      i++
    )
      core.step(1);
    const facilityId = core.utilities
      .listFacilities()
      .find((f) => f.type === "water")!.id;
    const pending = core.wastewater.snapshot().facilities[0]!.pendingUnits;
    assert.ok(pending > 0, "pending wastewater queued before save");

    const save = serializeCore(core);
    assert.equal(save.saveFormat, 1);
    assert.equal(save.savedWith, GAME_VERSION);
    assert.deepEqual(save.wastewater.facilities, [
      { facilityId, pendingUnits: pending },
    ]);

    const restored = hydrateCore(structuredClone(save));
    assert.deepEqual(
      restored.wastewater.snapshot(),
      core.wastewater.snapshot(),
    );
    assert.deepEqual(serializeCore(restored), save);

    core.step(400);
    restored.step(400);
    assert.deepEqual(serializeCore(restored), serializeCore(core));
  });

  test("the first wastewater pass after a current JSON reload settles the same backlog", () => {
    const core = waterDeficitCore();
    for (
      let i = 0;
      i < 30 && (core.wastewater.lastPass()?.pendingUnits ?? 0) === 0;
      i++
    )
      core.step(1);
    const before = core.wastewater.lastPass();
    assert.ok(
      before && before.pendingUnits > 0,
      "fixture saved with real queued wastewater",
    );

    const restored = hydrateCore(
      JSON.parse(JSON.stringify(serializeCore(core))),
    );
    assert.deepEqual(
      restored.wastewater.snapshot(),
      core.wastewater.snapshot(),
    );
    for (
      let i = 0;
      i < 30 && core.wastewater.lastPass()?.tick === before.tick;
      i++
    ) {
      core.step(1);
      restored.step(1);
    }

    const after = core.wastewater.lastPass();
    const water = core.waterSupply.lastPass();
    assert.ok(
      after && after.tick > before.tick,
      "reached the next scheduled wastewater pass",
    );
    assert.ok(
      water && water.tick === after.tick,
      "wastewater used the water pass from the same tick",
    );
    assert.equal(
      after.inflowUnits,
      Object.values(water.perBuilding).reduce(
        (sum, row) => sum + Math.floor((row.deliveredUnits * 4) / 5),
        0,
      ),
    );
    assert.equal(
      before.pendingUnits + after.inflowUnits,
      after.dischargedUnits +
        after.untreatedDischargeUnits +
        after.pendingUnits,
      "queued and incoming wastewater balance against all discharge and ending backlog",
    );
    assert.deepEqual(restored.wastewater.lastPass(), after);
    assert.deepEqual(serializeCore(restored), serializeCore(core));
  });

  test("a city with no water facility carries an empty wastewater field in the current save", () => {
    const core = curbRoadCore();
    const save = serializeCore(core);
    assert.deepEqual(save.wastewater.facilities, []);
    const restored = hydrateCore(structuredClone(save));
    assert.deepEqual(serializeCore(restored), save);
  });

  test("a V26 save migrates to empty wastewater queues and continues byte-identically on a surplus city", () => {
    const core = waterSurplusCore();
    const save = serializeCore(core);
    assert.equal(
      core.wastewater.snapshot().facilities[0]!.pendingUnits,
      0,
      "surplus fixture keeps the queue empty",
    );
    const v26 = structuredClone(serializeLegacyCore(core)) as unknown as Record<
      string,
      unknown
    >;
    delete v26["wastewater"];
    v26["saveVersion"] = 26;
    v26["gameVersion"] = "0.26.0-water-supply";
    const migrated = hydrateCore(v26);
    assert.deepEqual(migrated.unemploymentDuration.snapshot(), {
      lastTick: null,
      cohorts: [],
    });
    // The old envelope did not record duration. Compare both timelines from the same observation baseline.
    core.unemploymentDuration.restore(
      { lastTick: null, cohorts: [] },
      core.clock.tick,
    );

    assert.equal(serializeCore(migrated).saveFormat, 1);
    assert.equal(migrated.wastewater.snapshot().facilities[0]!.pendingUnits, 0);

    core.step(400);
    migrated.step(400);
    assert.deepEqual(serializeCore(migrated), serializeCore(core));
  });

  test("a V26-labelled save carrying forged wastewater ignores the field (pre-V27 semantics)", () => {
    const core = waterSurplusCore();
    const labelled = {
      ...structuredClone(serializeLegacyCore(core)),
      saveVersion: 26,
      gameVersion: "0.26.0-water-supply",
    };
    type MutableWastewater = {
      facilities: Array<{ facilityId: string; pendingUnits: number }>;
    };
    (
      labelled.wastewater as unknown as MutableWastewater
    ).facilities[0]!.pendingUnits = 7;
    const migrated = hydrateCore(labelled);
    assert.equal(
      migrated.wastewater.snapshot().facilities[0]!.pendingUnits,
      0,
      "forged field stripped, queue starts empty",
    );

    const forged = structuredClone(labelled);
    (
      forged.wastewater as unknown as MutableWastewater
    ).facilities[0]!.pendingUnits = 1.5;
    const migratedForged = hydrateCore(forged);
    assert.equal(
      migratedForged.wastewater.snapshot().facilities[0]!.pendingUnits,
      0,
      "fractional forged field stripped, never honoured",
    );
  });

  test("a V23 save migrates to default timing and continues byte-identically", () => {
    const core = signalCrossCore();
    const save = serializeCore(core);
    const v23 = {
      ...structuredClone(serializeLegacyCore(core)),
      saveVersion: 23,
      gameVersion: "0.23.0-crash-responders",
    };
    const migrated = hydrateCore(v23);
    assert.equal(serializeCore(migrated).saveFormat, 1);
    assert.deepEqual(migrated.signalTimingAt(7, 6), {
      cycleTicks: 80,
      horizontalThroughTicks: 30,
      horizontalLeftTicks: 10,
      verticalThroughTicks: 30,
      verticalLeftTicks: 10,
      phaseOffsetTicks: 0,
    });

    core.step(400);
    migrated.step(400);
    assert.deepEqual(serializeCore(migrated), serializeCore(core));
  });

  test("a V23 save stripped of timing continues like an uninterrupted default core", () => {
    const custom = signalCrossCore();
    assert.deepEqual(custom.setIntersectionSignalTiming(7, 6, CUSTOM_TIMING), {
      ok: true,
    });
    const stripped = structuredClone(serializeLegacyCore(custom));
    delete (
      stripped.transportation3R.intersections as { signalTimings?: unknown }
    ).signalTimings;
    const v23 = {
      ...stripped,
      saveVersion: 23,
      gameVersion: "0.23.0-crash-responders",
    };
    const migrated = hydrateCore(v23);

    const uninterrupted = signalCrossCore();
    migrated.step(400);
    uninterrupted.step(400);
    assert.deepEqual(serializeCore(migrated), serializeCore(uninterrupted));
  });

  test("a V23-labelled save carrying signalTimings ignores the field (pre-V24 semantics)", () => {
    const custom = signalCrossCore();
    assert.deepEqual(custom.setIntersectionSignalTiming(7, 6, CUSTOM_TIMING), {
      ok: true,
    });
    // Keep the timing field but relabel the envelope V23: pre-V24 semantics
    // have no such field, so it is stripped on migration (the V23 roadway
    // target precedent), never honoured and never rejected.
    const labelled = {
      ...structuredClone(serializeLegacyCore(custom)),
      saveVersion: 23,
      gameVersion: "0.23.0-crash-responders",
    };
    assert.ok(labelled.transportation3R.intersections.signalTimings);
    const migrated = hydrateCore(labelled);
    assert.deepEqual(migrated.signalTimingAt(7, 6), {
      cycleTicks: 80,
      horizontalThroughTicks: 30,
      horizontalLeftTicks: 10,
      verticalThroughTicks: 30,
      verticalLeftTicks: 10,
      phaseOffsetTicks: 0,
    });
    assert.equal(
      serializeCore(migrated).transportation3R.intersections.signalTimings,
      undefined,
    );

    const forged = structuredClone(labelled);
    const entries = forged.transportation3R.intersections
      .signalTimings as unknown as Array<{ timing: Record<string, unknown> }>;
    entries[0]!.timing["cycleTicks"] = 40.5;
    const migratedForged = hydrateCore(forged);
    assert.deepEqual(migratedForged.signalTimingAt(7, 6), {
      cycleTicks: 80,
      horizontalThroughTicks: 30,
      horizontalLeftTicks: 10,
      verticalThroughTicks: 30,
      verticalLeftTicks: 10,
      phaseOffsetTicks: 0,
    });
  });

  test("live 3R crashes and parking inventory persist through V10 and continue identically", () => {
    const core = new SimulationCore({
      terrain: flat(40, 24),
      startingFunds: 2_000_000,
      seed: 77,
    });
    core.buildRoad(
      Array.from({ length: 40 }, (_, x) => ({ x, y: 12 })),
      "collector",
    );
    core.buildRoad(
      Array.from({ length: 24 }, (_, y) => ({ x: 18, y })),
      "arterial",
    );
    for (let x = 4; x <= 14; x++) core.paintZone([{ x, y: 11 }], "residential");
    for (let x = 20; x <= 27; x++) core.paintZone([{ x, y: 11 }], "commercial");
    for (let x = 28; x <= 36; x++) core.paintZone([{ x, y: 11 }], "industrial");
    for (const [x, y] of [
      [6, 13],
      [10, 13],
      [14, 13],
    ] as const)
      core.placeUtility("power", x, y);
    for (const [x, y] of [
      [19, 13],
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
    core.step(1150);

    const parking = core.transportation3R.parking.snapshot();
    const managed = parking.facilities.filter((facility) =>
      facility.id.startsWith("inv:"),
    );
    assert.ok(managed.length > 0);
    for (const building of core.buildings.occupied())
      assert.equal(
        core.transportation3R.parking.hasDestination(building.id),
        true,
      );
    const crashes = core.transportation3R.incidents
      .active()
      .filter((incident) => incident.kind === "crash");
    assert.ok(
      crashes.length > 0,
      "seeded city should have a live crash at tick 1150",
    );

    const save = serializeCore(core);
    const restored = hydrateCore(structuredClone(save));
    assert.deepEqual(serializeCore(restored), save);
    core.step(400);
    restored.step(400);
    assert.deepEqual(serializeCore(restored), serializeCore(core));
  });

  // Corruption tests for the persisted 3R payload (carried unchanged since V10
  // into the current save version). hydrateCore builds a fresh core, so a
  // rejected payload must throw without touching a pre-existing core, and the
  // valid payload must still load afterwards (no leaked partial state).
  type CurrentSave = ReturnType<typeof serializeCore>;

  function jsonClone<T>(value: T): T {
    return JSON.parse(JSON.stringify(value)) as T;
  }

  function assertCorruptRejected(
    core: SimulationCore,
    payload: unknown,
    valid: CurrentSave,
    label = "corrupt payload",
  ): void {
    const before = JSON.stringify(serializeCore(core));
    assert.throws(() => hydrateCore(payload), Error, label);
    assert.equal(
      JSON.stringify(serializeCore(core)),
      before,
      `${label}: failed hydration mutated the pre-existing core`,
    );
    assert.deepEqual(
      serializeCore(hydrateCore(jsonClone(valid))),
      valid,
      `${label}: valid save must still load after a rejected payload`,
    );
  }

  test("Save V21 rejects parking occupancy above capacity, negative, or fractional", () => {
    const core = transportationCore();
    const valid = serializeCore(core);
    for (const occupied of [3, -1, 1.5]) {
      const payload = jsonClone(valid);
      const facility = payload.transportation3R.parking.facilities[0];
      assert.ok(facility);
      (facility as { occupied: unknown }).occupied = occupied;
      assertCorruptRejected(
        core,
        payload,
        valid,
        `parking occupied=${occupied}`,
      );
    }
  });

  test("Save V24 rejects forged signal timings whole", () => {
    const core = signalCrossCore();
    assert.deepEqual(core.setIntersectionSignalTiming(7, 6, CUSTOM_TIMING), {
      ok: true,
    });
    const valid = serializeCore(core);
    assert.ok(valid.transportation3R.intersections.signalTimings);

    const cases: ReadonlyArray<
      readonly [string, RegExp, (payload: CurrentSave) => void]
    > = [
      [
        "unknown junction",
        /missing junction/,
        (payload) => {
          const entries = payload.transportation3R.intersections
            .signalTimings as unknown as Array<Record<string, unknown>>;
          entries[0]!["junctionId"] = "j:missing";
        },
      ],
      [
        "duplicate junction",
        /duplicate/,
        (payload) => {
          const entries = payload.transportation3R.intersections
            .signalTimings as unknown as Array<Record<string, unknown>>;
          entries.push({ ...entries[0]! });
        },
      ],
      [
        "fractional cycleTicks",
        /safe integer/,
        (payload) => {
          const entries = payload.transportation3R.intersections
            .signalTimings as unknown as Array<{
            timing: Record<string, unknown>;
          }>;
          entries[0]!.timing["cycleTicks"] = 40.5;
        },
      ],
      [
        "durations not summing to cycle",
        /sum/,
        (payload) => {
          const entries = payload.transportation3R.intersections
            .signalTimings as unknown as Array<{
            timing: Record<string, unknown>;
          }>;
          entries[0]!.timing["verticalLeftTicks"] = 4;
        },
      ],
      [
        "offset at cycle",
        /phaseOffsetTicks/,
        (payload) => {
          const entries = payload.transportation3R.intersections
            .signalTimings as unknown as Array<{
            timing: Record<string, unknown>;
          }>;
          entries[0]!.timing["phaseOffsetTicks"] = 40;
        },
      ],
      [
        "negative duration",
        /at least 1/,
        (payload) => {
          const entries = payload.transportation3R.intersections
            .signalTimings as unknown as Array<{
            timing: Record<string, unknown>;
          }>;
          entries[0]!.timing["horizontalLeftTicks"] = -1;
        },
      ],
      [
        "signalTimings not an array",
        /array/,
        (payload) => {
          (
            payload.transportation3R.intersections as unknown as Record<
              string,
              unknown
            >
          )["signalTimings"] = { junctionId: "j:center" };
        },
      ],
      [
        "signalTimings null",
        /array/,
        (payload) => {
          (
            payload.transportation3R.intersections as unknown as Record<
              string,
              unknown
            >
          )["signalTimings"] = null;
        },
      ],
      [
        "signalTimings a string",
        /array/,
        (payload) => {
          (
            payload.transportation3R.intersections as unknown as Record<
              string,
              unknown
            >
          )["signalTimings"] = "soon";
        },
      ],
      [
        "timing entry not an object",
        /object/,
        (payload) => {
          (
            payload.transportation3R.intersections as unknown as Record<
              string,
              unknown
            >
          )["signalTimings"] = [null];
        },
      ],
      [
        "timing not an object",
        /must be an object/,
        (payload) => {
          const entries = payload.transportation3R.intersections
            .signalTimings as unknown as Array<Record<string, unknown>>;
          entries[0]!["timing"] = 42;
        },
      ],
      [
        "old game version marker",
        /both old and new save markers/,
        (payload) => {
          (payload as unknown as Record<string, unknown>)["gameVersion"] =
            "0.28.0-bogus";
        },
      ],
    ];
    for (const [label, pattern, mutate] of cases) {
      const payload = jsonClone(valid);
      mutate(payload);
      assert.throws(() => hydrateCore(payload), pattern, label);
      assertCorruptRejected(core, payload, valid, label);
    }
  });

  test("Save V25 rejects forged curb regulation overrides whole", () => {
    const core = curbRoadCore();
    assert.deepEqual(core.setCurbRegulationAt(3, 6, "metered"), { ok: true });
    const valid = serializeCore(core);
    assert.ok(valid.transportation3R.parking.curbRegulationOverrides);

    const cases: ReadonlyArray<
      readonly [string, RegExp, (payload: CurrentSave) => void]
    > = [
      [
        "unknown segment",
        /missing segment/,
        (payload) => {
          const entries = payload.transportation3R.parking
            .curbRegulationOverrides as unknown as Array<
            Record<string, unknown>
          >;
          entries[0]!["segmentId"] = "999,999";
        },
      ],
      [
        "non-road segment",
        /missing segment/,
        (payload) => {
          const entries = payload.transportation3R.parking
            .curbRegulationOverrides as unknown as Array<
            Record<string, unknown>
          >;
          entries[0]!["segmentId"] = "3,5";
        },
      ],
      [
        "malformed segmentId",
        /missing segment/,
        (payload) => {
          const entries = payload.transportation3R.parking
            .curbRegulationOverrides as unknown as Array<
            Record<string, unknown>
          >;
          entries[0]!["segmentId"] = "3.5,6";
        },
      ],
      [
        "duplicate segment",
        /duplicate/,
        (payload) => {
          const entries = payload.transportation3R.parking
            .curbRegulationOverrides as unknown as Array<
            Record<string, unknown>
          >;
          entries.push({ ...entries[0]! });
        },
      ],
      [
        "unknown regulation",
        /unknown curb regulation/,
        (payload) => {
          const entries = payload.transportation3R.parking
            .curbRegulationOverrides as unknown as Array<
            Record<string, unknown>
          >;
          entries[0]!["regulation"] = "sometimes";
        },
      ],
      [
        "curbRegulationOverrides not an array",
        /array/,
        (payload) => {
          (
            payload.transportation3R.parking as unknown as Record<
              string,
              unknown
            >
          )["curbRegulationOverrides"] = {
            segmentId: "3,6",
            regulation: "metered",
          };
        },
      ],
      [
        "curbRegulationOverrides null",
        /array/,
        (payload) => {
          (
            payload.transportation3R.parking as unknown as Record<
              string,
              unknown
            >
          )["curbRegulationOverrides"] = null;
        },
      ],
      [
        "curbRegulationOverrides a string",
        /array/,
        (payload) => {
          (
            payload.transportation3R.parking as unknown as Record<
              string,
              unknown
            >
          )["curbRegulationOverrides"] = "metered";
        },
      ],
      [
        "override entry not an object",
        /object/,
        (payload) => {
          (
            payload.transportation3R.parking as unknown as Record<
              string,
              unknown
            >
          )["curbRegulationOverrides"] = [null];
        },
      ],
      [
        "empty segmentId",
        /segmentId/,
        (payload) => {
          const entries = payload.transportation3R.parking
            .curbRegulationOverrides as unknown as Array<
            Record<string, unknown>
          >;
          entries[0]!["segmentId"] = "";
        },
      ],
      [
        "old game version marker",
        /both old and new save markers/,
        (payload) => {
          (payload as unknown as Record<string, unknown>)["gameVersion"] =
            "0.28.0-bogus";
        },
      ],
    ];
    for (const [label, pattern, mutate] of cases) {
      const payload = jsonClone(valid);
      mutate(payload);
      assert.throws(() => hydrateCore(payload), pattern, label);
      assertCorruptRejected(core, payload, valid, label);
    }

    // An arterial cell carries no curb parking, so a forged override naming
    // one is rejected even though the cell is a known road.
    const arterialCore = new SimulationCore({
      terrain: flat(14, 12),
      startingFunds: 2_000_000,
      seed: 5,
    });
    arterialCore.buildRoad(
      Array.from({ length: 14 }, (_, x) => ({ x, y: 6 })),
      "arterial",
    );
    const arterialPayload = jsonClone(
      serializeCore(arterialCore),
    ) as unknown as Record<string, unknown>;
    (arterialPayload["transportation3R"] as Record<string, unknown>)[
      "parking"
    ] = {
      ...((
        arterialPayload["transportation3R"] as Record<
          string,
          Record<string, unknown>
        >
      )["parking"] as Record<string, unknown>),
      curbRegulationOverrides: [{ segmentId: "3,6", regulation: "metered" }],
    };
    assert.throws(
      () => hydrateCore(arterialPayload),
      /arterial/,
      "arterial segment takes no curb override",
    );
  });

  test("current save rejects forged water supply whole", () => {
    const core = waterSurplusCore();
    const valid = serializeCore(core);
    assert.equal(valid.waterSupply.facilities.length, 1);
    const waterFacilityId = valid.waterSupply.facilities[0]!.facilityId;
    const powerFacilityId = core.utilities
      .listFacilities()
      .find((f) => f.type === "power")!.id;

    type MutableWaterSupply = {
      facilities: Array<{ facilityId: string; storageUnits: number }>;
    };
    const mutableWater = (payload: CurrentSave): MutableWaterSupply =>
      payload.waterSupply as unknown as MutableWaterSupply;
    const cases: ReadonlyArray<
      readonly [string, RegExp, (payload: CurrentSave) => void]
    > = [
      [
        "unknown facility",
        /unknown water facility/,
        (payload) => {
          mutableWater(payload).facilities[0] = {
            facilityId: "utility:999",
            storageUnits: 10,
          };
        },
      ],
      [
        "duplicate facility",
        /duplicate/,
        (payload) => {
          mutableWater(payload).facilities.push({
            ...mutableWater(payload).facilities[0]!,
          });
        },
      ],
      [
        "non-water facility",
        /unknown water facility/,
        (payload) => {
          mutableWater(payload).facilities[0] = {
            facilityId: powerFacilityId,
            storageUnits: 10,
          };
        },
      ],
      [
        "missing facility record",
        /missing record/,
        (payload) => {
          mutableWater(payload).facilities = [];
        },
      ],
      [
        "fractional storage",
        /invalid water storage/,
        (payload) => {
          mutableWater(payload).facilities[0] = {
            facilityId: waterFacilityId,
            storageUnits: 1.5,
          };
        },
      ],
      [
        "negative storage",
        /invalid water storage/,
        (payload) => {
          mutableWater(payload).facilities[0] = {
            facilityId: waterFacilityId,
            storageUnits: -1,
          };
        },
      ],
      [
        "storage above capacity",
        /invalid water storage/,
        (payload) => {
          mutableWater(payload).facilities[0] = {
            facilityId: waterFacilityId,
            storageUnits: 151,
          };
        },
      ],
      [
        "facilities not an array",
        /facilities must be an array/,
        (payload) => {
          (payload.waterSupply as unknown as Record<string, unknown>)[
            "facilities"
          ] = { facilityId: waterFacilityId, storageUnits: 10 };
        },
      ],
      [
        "entry not an object",
        /facility record/,
        (payload) => {
          (payload.waterSupply as unknown as Record<string, unknown>)[
            "facilities"
          ] = [42];
        },
      ],
      [
        "waterSupply missing",
        /waterSupply must be an object/,
        (payload) => {
          delete (payload as unknown as Record<string, unknown>)["waterSupply"];
        },
      ],
      [
        "old game version marker",
        /both old and new save markers/,
        (payload) => {
          (payload as unknown as Record<string, unknown>)["gameVersion"] =
            "0.28.0-bogus";
        },
      ],
    ];
    for (const [label, pattern, mutate] of cases) {
      const payload = jsonClone(valid);
      mutate(payload);
      assert.throws(() => hydrateCore(payload), pattern, label);
      assertCorruptRejected(core, payload, valid, label);
    }
  });

  test("The current save rejects forged wastewater whole", () => {
    const core = waterSurplusCore();
    const valid = serializeCore(core);
    assert.equal(valid.wastewater.facilities.length, 1);
    const waterFacilityId = valid.wastewater.facilities[0]!.facilityId;
    const powerFacilityId = core.utilities
      .listFacilities()
      .find((f) => f.type === "power")!.id;

    type MutableWastewater = {
      facilities: Array<{ facilityId: string; pendingUnits: number }>;
    };
    const mutableWastewater = (payload: CurrentSave): MutableWastewater =>
      payload.wastewater as unknown as MutableWastewater;
    const cases: ReadonlyArray<
      readonly [string, RegExp, (payload: CurrentSave) => void]
    > = [
      [
        "unknown facility",
        /unknown water facility/,
        (payload) => {
          mutableWastewater(payload).facilities[0] = {
            facilityId: "utility:999",
            pendingUnits: 10,
          };
        },
      ],
      [
        "duplicate facility",
        /duplicate/,
        (payload) => {
          mutableWastewater(payload).facilities.push({
            ...mutableWastewater(payload).facilities[0]!,
          });
        },
      ],
      [
        "non-water facility",
        /unknown water facility/,
        (payload) => {
          mutableWastewater(payload).facilities[0] = {
            facilityId: powerFacilityId,
            pendingUnits: 10,
          };
        },
      ],
      [
        "missing facility record",
        /missing record/,
        (payload) => {
          mutableWastewater(payload).facilities = [];
        },
      ],
      [
        "fractional pending",
        /invalid wastewater pending/,
        (payload) => {
          mutableWastewater(payload).facilities[0] = {
            facilityId: waterFacilityId,
            pendingUnits: 1.5,
          };
        },
      ],
      [
        "negative pending",
        /invalid wastewater pending/,
        (payload) => {
          mutableWastewater(payload).facilities[0] = {
            facilityId: waterFacilityId,
            pendingUnits: -1,
          };
        },
      ],
      [
        "pending above capacity",
        /invalid wastewater pending/,
        (payload) => {
          mutableWastewater(payload).facilities[0] = {
            facilityId: waterFacilityId,
            pendingUnits: 151,
          };
        },
      ],
      [
        "facilities not an array",
        /facilities must be an array/,
        (payload) => {
          (payload.wastewater as unknown as Record<string, unknown>)[
            "facilities"
          ] = { facilityId: waterFacilityId, pendingUnits: 10 };
        },
      ],
      [
        "entry not an object",
        /facility record/,
        (payload) => {
          (payload.wastewater as unknown as Record<string, unknown>)[
            "facilities"
          ] = [42];
        },
      ],
      [
        "wastewater missing",
        /wastewater must be an object/,
        (payload) => {
          delete (payload as unknown as Record<string, unknown>)["wastewater"];
        },
      ],
      [
        "old game version marker",
        /both old and new save markers/,
        (payload) => {
          (payload as unknown as Record<string, unknown>)["gameVersion"] =
            "0.28.0-bogus";
        },
      ],
    ];
    for (const [label, pattern, mutate] of cases) {
      const payload = jsonClone(valid);
      mutate(payload);
      assert.throws(() => hydrateCore(payload), pattern, label);
      assertCorruptRejected(core, payload, valid, label);
    }
  });

  test("The current save keeps wastewater compatibility for reordered records and extra record keys", () => {
    const core = waterSurplusCore();
    const valid = serializeCore(core);
    const compatible = jsonClone(valid);
    (compatible.wastewater.facilities[0] as unknown as Record<string, unknown>)[
      "legacyExtra"
    ] = 1;

    const restored = hydrateCore(compatible);
    assert.deepEqual(
      restored.wastewater.snapshot(),
      core.wastewater.snapshot(),
    );
    assert.deepEqual(
      serializeCore(restored).wastewater,
      core.wastewater.snapshot(),
    );

    const twoFacilityCore = waterSurplusCore();
    assert.equal(twoFacilityCore.placeUtility("water", 8, 8).ok, true);
    const reordered = jsonClone(serializeCore(twoFacilityCore));
    (reordered.wastewater as unknown as { facilities: unknown[] }).facilities =
      [...reordered.wastewater.facilities].reverse();
    const restoredReordered = hydrateCore(reordered);
    assert.deepEqual(
      serializeCore(restoredReordered).wastewater,
      serializeCore(twoFacilityCore).wastewater,
    );
  });

  test("Save V24 rejects forged incident outcomes but loads genuine ones", () => {
    const core = transportationCore();
    const valid = serializeCore(core);
    const outcome = { kind: "police", success: false, responseTicks: 1 };

    // Genuine-shaped outcomes (all three kinds, responseTicks 0 allowed) load
    // and round-trip exactly.
    const genuine = jsonClone(valid);
    (genuine.services as { incidentOutcomes: unknown }).incidentOutcomes = [
      { kind: "fire", success: true, responseTicks: 0 },
      outcome,
      { kind: "medical", success: true, responseTicks: 300 },
      ...Array.from({ length: 125 }, () => ({ ...outcome })),
    ];
    assert.deepEqual(
      serializeCore(hydrateCore(genuine)),
      genuine,
      "128 genuine outcomes at the cap load",
    );

    const forged: ReadonlyArray<readonly [string, unknown]> = [
      ["empty object entry", [{}]],
      ["bogus kind", [{ kind: "bogus", success: false, responseTicks: 1 }]],
      [
        "non-boolean success and negative ticks",
        [{ kind: "police", success: "yes", responseTicks: -50 }],
      ],
      [
        "fractional ticks",
        [{ kind: "police", success: true, responseTicks: 1.5 }],
      ],
      ["null entry", [null]],
      ["missing fields", [{ kind: "police" }]],
      ["over the 128 cap", Array.from({ length: 129 }, () => ({ ...outcome }))],
      ["outcomes not an array", "soon"],
    ];
    for (const [label, outcomes] of forged) {
      const payload = jsonClone(valid);
      (payload.services as { incidentOutcomes: unknown }).incidentOutcomes =
        outcomes;
      assert.throws(
        () => hydrateCore(payload),
        /invalid incident outcome/,
        label,
      );
    }
    assertCorruptRejected(
      core,
      (() => {
        const payload = jsonClone(valid);
        (payload.services as { incidentOutcomes: unknown }).incidentOutcomes = [
          {},
        ];
        return payload;
      })(),
      valid,
      "forged incident outcome leaves no partial state",
    );
  });

  test("Save V21 rejects a parking reservation referencing a nonexistent facility", () => {
    const core = transportationCore();
    const valid = serializeCore(core);

    const missingFacility = jsonClone(valid);
    const reservations = missingFacility.transportation3R.parking
      .reservations as unknown as Array<{
      vehicleId: string;
      facilityId: string;
    }>;
    reservations.push({
      vehicleId: "vehicle:corrupt",
      facilityId: "parking:missing",
    });
    assertCorruptRejected(
      core,
      missingFacility,
      valid,
      "reservation references missing facility",
    );

    const emptyDestination = jsonClone(valid);
    const facility = emptyDestination.transportation3R.parking.facilities[0];
    assert.ok(facility);
    (facility as { destinationId: unknown }).destinationId = "";
    assertCorruptRejected(
      core,
      emptyDestination,
      valid,
      "facility with empty destinationId",
    );
  });

  // Maintainer ruling, superseding the original #177 expectation that
  // these payloads throw: pre-fix saves legitimately contain active
  // incidents whose road was demolished before network-rebuild
  // reconciliation existed, so hydration ends such an incident and keeps
  // it as history instead of rejecting the save. Genuinely corrupt
  // payloads (duplicate incident ids, malformed numbers, bad control
  // types, null routing values, parking errors, ...) still throw; see
  // the tests below, which keep their atomicity assertions.
  test("Save V21 cleans up an active incident referencing a nonexistent segment or lane instead of rejecting it", () => {
    const core = transportationCore();
    const valid = serializeCore(core);
    const beforeCore = JSON.stringify(serializeCore(core));

    const assertCleanedUp = (payload: unknown, label: string) => {
      const restored = hydrateCore(payload);
      const snapshot = restored.transportation3R.incidents.snapshot();
      const incident = snapshot.incidents.find(
        (item) => item.id === "incident:v10",
      );
      assert.ok(
        incident,
        `${label}: cleaned-up incident is kept as ended history`,
      );
      assert.equal(
        incident.endTick,
        snapshot.currentTick,
        `${label}: incident ends at the snapshot tick`,
      );
      assert.equal(
        restored.transportation3R.incidents
          .active()
          .some((item) => item.id === "incident:v10"),
        false,
        `${label}: incident is no longer active`,
      );
      assert.doesNotThrow(
        () =>
          validateTransportation3R({
            tick: restored.clock.tick,
            network: restored.transportation3R.networkSnapshot(),
            intersections: restored.transportation3R.intersections.snapshot(),
            dynamicRouting: restored.transportation3R.dynamicRouting.snapshot(),
            parking: restored.transportation3R.parking.snapshot(),
            incidents: restored.transportation3R.incidents.snapshot(),
          }),
        `${label}: restored core passes validateTransportation3R`,
      );
    };

    const missingSegment = jsonClone(valid);
    const segmentIncident =
      missingSegment.transportation3R.incidents.incidents[0];
    assert.ok(segmentIncident);
    (segmentIncident as { segmentId: unknown }).segmentId = "s:legacy:missing";
    assertCleanedUp(missingSegment, "incident references missing segment");

    const missingLane = jsonClone(valid);
    const laneIncident = missingLane.transportation3R.incidents.incidents[0];
    assert.ok(laneIncident);
    (laneIncident as { laneIds: unknown }).laneIds = ["l:legacy:missing"];
    assertCleanedUp(missingLane, "incident references missing lane");

    // Cleanup is not a rejection, but it must still be atomic: it does not
    // mutate a pre-existing core, and the valid save still loads afterwards.
    assert.equal(
      JSON.stringify(serializeCore(core)),
      beforeCore,
      "cleanup hydration mutated the pre-existing core",
    );
    assert.deepEqual(
      serializeCore(hydrateCore(jsonClone(valid))),
      valid,
      "valid save must still load after a cleanup hydration",
    );
  });

  test("Save V21 rejects a duplicate incident id", () => {
    const core = transportationCore();
    const valid = serializeCore(core);
    const payload = jsonClone(valid);
    const first = payload.transportation3R.incidents.incidents[0];
    assert.ok(first);
    const incidents = payload.transportation3R.incidents
      .incidents as unknown as Array<Record<string, unknown>>;
    incidents.push({ ...first });
    assertCorruptRejected(core, payload, valid, "duplicate incident id");
  });

  test("Save V21 rejects an out-of-range signal control value", () => {
    const core = transportationCore();
    const junction = core.transportation3R.networkSnapshot().junctions[0];
    assert.ok(junction);
    core.transportation3R.intersections.setControlType(junction.id, "signal");
    const valid = serializeCore(core);
    assert.equal(valid.transportation3R.intersections.controls.length, 1);
    for (const controlType of [99, "phase-99", null] as const) {
      const payload = jsonClone(valid);
      const control = payload.transportation3R.intersections.controls[0];
      assert.ok(control);
      (control as { controlType: unknown }).controlType = controlType;
      assertCorruptRejected(
        core,
        payload,
        valid,
        `signal controlType=${String(controlType)}`,
      );
    }
  });

  test("Save V21 rejects a routing epoch that is not a safe integer", () => {
    const core = transportationCore();
    const valid = serializeCore(core);
    for (const costEpoch of [1.5, 9007199254740992, "1", null] as const) {
      const payload = jsonClone(valid);
      (
        payload.transportation3R.dynamicRouting as { costEpoch: unknown }
      ).costEpoch = costEpoch;
      assertCorruptRejected(
        core,
        payload,
        valid,
        `routing costEpoch=${String(costEpoch)}`,
      );
    }
  });

  test("Save V21 rejects string or null values in 3R numeric fields", () => {
    const core = transportationCore();
    const valid = serializeCore(core);
    const movement = core.transportation3R.networkSnapshot().movements[0];
    assert.ok(movement);
    const junction = core.transportation3R.networkSnapshot().junctions[0];
    assert.ok(junction);
    const corruptions: ReadonlyArray<
      readonly [string, (payload: CurrentSave) => void]
    > = [
      [
        "parking pricePerTrip string",
        (p) => {
          const f = p.transportation3R.parking.facilities[0];
          assert.ok(f);
          (f as { pricePerTrip: unknown }).pricePerTrip = "3";
        },
      ],
      [
        "parking capacity null",
        (p) => {
          const f = p.transportation3R.parking.facilities[0];
          assert.ok(f);
          (f as { capacity: unknown }).capacity = null;
        },
      ],
      [
        "incident capacityMultiplier string",
        (p) => {
          const i = p.transportation3R.incidents.incidents[0];
          assert.ok(i);
          (i as { capacityMultiplier: unknown }).capacityMultiplier = "0.5";
        },
      ],
      [
        "incident traversalPenaltyTicks null",
        (p) => {
          const i = p.transportation3R.incidents.incidents[0];
          assert.ok(i);
          (i as { traversalPenaltyTicks: unknown }).traversalPenaltyTicks =
            null;
        },
      ],
      [
        "incident startTick string",
        (p) => {
          const i = p.transportation3R.incidents.incidents[0];
          assert.ok(i);
          (i as { startTick: unknown }).startTick = "0";
        },
      ],
      [
        "routing travel time null",
        (p) => {
          const record = p.transportation3R.dynamicRouting.state
            .travelTimeTicksByCarriageway as Record<string, unknown>;
          const key = Object.keys(record)[0];
          assert.ok(key);
          record[key] = null;
        },
      ],
      [
        "routing congestion penalty null",
        (p) => {
          const record = p.transportation3R.dynamicRouting.state
            .congestionPenaltyTicksByCarriageway as Record<string, unknown>;
          const key = Object.keys(record)[0];
          assert.ok(key);
          record[key] = null;
        },
      ],
      [
        "routing travel time string",
        (p) => {
          const record = p.transportation3R.dynamicRouting.state
            .travelTimeTicksByCarriageway as Record<string, unknown>;
          const key = Object.keys(record)[0];
          assert.ok(key);
          record[key] = "4";
        },
      ],
      [
        "intersection service credit null",
        (p) => {
          const credits = p.transportation3R.intersections
            .serviceCredits as unknown as Array<{
            movementId: string;
            credit: unknown;
          }>;
          credits.push({ movementId: movement.id, credit: null });
        },
      ],
      [
        "intersection last stepped tick string",
        (p) => {
          const ticks = p.transportation3R.intersections
            .lastSteppedTicks as unknown as Array<{
            junctionId: string;
            tick: unknown;
          }>;
          ticks.push({ junctionId: junction.id, tick: "5" });
        },
      ],
    ];
    for (const [label, corrupt] of corruptions) {
      const payload = jsonClone(valid);
      corrupt(payload);
      assertCorruptRejected(core, payload, valid, label);
    }
  });

  test("Save V21 rejects 1e400 (Infinity) numerics in the 3R payload", () => {
    assert.equal(JSON.parse("1e400") as number, Infinity);
    const core = transportationCore();
    const valid = serializeCore(core);
    const text = JSON.stringify(valid);
    const carriagewayId = Object.keys(
      valid.transportation3R.dynamicRouting.state.travelTimeTicksByCarriageway,
    )[0];
    assert.ok(carriagewayId);
    assert.ok(
      text.includes(`"${carriagewayId}":4`),
      "travel-time JSON anchor must be present",
    );
    const parkingAnchor =
      '"id":"parking:v10","destinationId":"building:destination","capacity":2,"occupied":1,"legal":true,"pricePerTrip":3';
    assert.ok(
      text.includes(parkingAnchor),
      "parking JSON anchor must be present",
    );
    const corruptions: ReadonlyArray<readonly [string, string]> = [
      [
        "parking capacity 1e400",
        text.replace(
          parkingAnchor,
          '"id":"parking:v10","destinationId":"building:destination","capacity":1e400,"occupied":1,"legal":true,"pricePerTrip":3',
        ),
      ],
      [
        "parking pricePerTrip 1e400",
        text.replace(
          parkingAnchor,
          '"id":"parking:v10","destinationId":"building:destination","capacity":2,"occupied":1,"legal":true,"pricePerTrip":1e400',
        ),
      ],
      [
        "routing costEpoch 1e400",
        text.replace(
          '"dynamicRouting":{"costEpoch":1',
          '"dynamicRouting":{"costEpoch":1e400',
        ),
      ],
      [
        "routing travel time 1e400",
        text.replace(`"${carriagewayId}":4`, `"${carriagewayId}":1e400`),
      ],
    ];
    for (const [label, corruptText] of corruptions) {
      assert.ok(
        corruptText.includes("1e400"),
        `${label}: JSON anchor must be replaced`,
      );
      assertCorruptRejected(
        core,
        JSON.parse(corruptText) as unknown,
        valid,
        label,
      );
    }
  });

  // Direct live-system restore atomicity: AuthoritativeTransactionCheckpoint
  // rolls these systems back with restore() on a live core, so a snapshot that
  // throws part-way must leave the system's own snapshot unchanged.
  test("live 3R intersection restore is atomic when a later entry is invalid", () => {
    const core = transportationCore();
    const intersections = core.transportation3R.intersections;
    const movement = core.transportation3R
      .networkSnapshot()
      .movements.find((candidate) => candidate.allowed);
    assert.ok(movement, "fixture network must have an allowed movement");
    intersections.setControlType(movement.junctionId, "signal");
    intersections.enqueue(movement.id, {
      vehicleId: "vehicle:live",
      travelerWeight: 1,
      queuedTick: 0,
    });
    const before = intersections.snapshot();
    assert.equal(before.queues.length, 1);
    assert.throws(
      () =>
        intersections.restore({
          controls: before.controls,
          queues: [
            {
              movementId: movement.id,
              entries: [
                {
                  vehicleId: "vehicle:forged",
                  travelerWeight: 1,
                  queuedTick: 1,
                },
              ],
            },
            {
              movementId: "movement:missing",
              entries: [
                { vehicleId: "vehicle:bad", travelerWeight: 1, queuedTick: 2 },
              ],
            },
          ],
          pendingReleased: before.pendingReleased,
          serviceCredits: before.serviceCredits,
          lastSteppedTicks: before.lastSteppedTicks,
        }),
      /unknown movement/,
    );
    assert.deepEqual(intersections.snapshot(), before);
  });

  test("live 3R dynamic routing restore is atomic when a later record is invalid", () => {
    const core = transportationCore();
    const routing = core.transportation3R.dynamicRouting;
    const before = routing.snapshot();
    const carriagewayId = Object.keys(
      before.state.travelTimeTicksByCarriageway,
    )[0];
    assert.ok(carriagewayId, "fixture routing state must record travel times");
    assert.throws(
      () =>
        routing.restore({
          costEpoch: before.costEpoch + 1,
          state: {
            travelTimeTicksByCarriageway: {
              ...before.state.travelTimeTicksByCarriageway,
              [carriagewayId]:
                before.state.travelTimeTicksByCarriageway[carriagewayId]! + 1,
            },
            congestionPenaltyTicksByCarriageway:
              before.state.congestionPenaltyTicksByCarriageway,
            incidentPenaltyTicksByCarriageway: {
              ...before.state.incidentPenaltyTicksByCarriageway,
              "zzzz:bad": -1,
            },
            blockedCarriagewayIds: before.state.blockedCarriagewayIds,
            blockedMovementIds: before.state.blockedMovementIds,
          },
        }),
      /non-negative/,
    );
    assert.deepEqual(routing.snapshot(), before);
  });

  test("live 3R parking restore is atomic when a later entry is invalid", () => {
    const core = transportationCore();
    const parking = core.transportation3R.parking;
    parking.setMeterRateMultiplier(2);
    const before = parking.snapshot();
    assert.equal(before.meterRateMultiplier, 2);
    const validFacility = {
      id: "parking:forged-ok",
      destinationId: "building:destination",
      capacity: 1,
      occupied: 0,
      legal: true,
      pricePerTrip: 1,
      baseSearchTicks: 1,
      curbRegulation: "none" as const,
    };
    assert.throws(
      () =>
        parking.restore({
          facilities: [
            ...before.facilities,
            validFacility,
            { ...validFacility, id: "parking:bad", capacity: 1.5 },
          ],
          reservations: [],
          meterRateMultiplier: 2,
        }),
      /safe integer/,
    );
    assert.deepEqual(parking.snapshot(), before);
    assert.throws(
      () =>
        parking.restore({
          facilities: [...before.facilities, validFacility],
          reservations: [
            { vehicleId: "vehicle:live", facilityId: "parking:v10" },
          ],
          meterRateMultiplier: 9,
        }),
      /between/,
    );
    assert.deepEqual(parking.snapshot(), before);
  });

  test("live 3R incident restore is atomic when a later entry is invalid", () => {
    const core = transportationCore();
    const incidents = core.transportation3R.incidents;
    const before = incidents.snapshot();
    assert.equal(before.incidents.length, 1);
    assert.throws(
      () =>
        incidents.restore({
          currentTick: before.currentTick,
          incidents: [
            ...before.incidents,
            {
              id: "incident:ok",
              kind: "breakdown",
              segmentId: "segment:ok",
              laneIds: [],
              startTick: 0,
              endTick: 50,
              capacityMultiplier: 0.5,
              traversalPenaltyTicks: 1,
              requiredResponse: "none",
            },
            {
              id: "incident:bad",
              kind: "crash",
              segmentId: "segment:bad",
              laneIds: [],
              startTick: 50,
              endTick: 50,
              capacityMultiplier: 0.5,
              traversalPenaltyTicks: 1,
              requiredResponse: "none",
            },
          ],
        }),
      /endTick/,
    );
    assert.deepEqual(incidents.snapshot(), before);
  });
}

// ---- V11 Civic Institutions persistence and migration.
{
  function civicCore(): SimulationCore {
    const core = new SimulationCore({
      terrain: flatTerrain(24, 16),
      startingFunds: 2_000_000,
      seed: 31,
    });
    core.buildRoad(
      Array.from({ length: 24 }, (_, x) => ({ x, y: 8 })),
      "collector",
    );
    assert.equal(core.placeServiceFacility("fire_station", 4, 7).ok, true);
    assert.equal(core.placeServiceFacility("hospital", 12, 7).ok, true);
    core.setServiceFunding("healthcare", 60);
    for (let shift = 0; shift < 30; shift++)
      core.civicInstitutions.advance(shift * 25, { unemployedResidents: 3 });
    return core;
  }

  test("Save V29 preserves civic resident staffing and rejects invalid attribution", () => {
    const core = civicCore();
    const expected = core.civicInstitutions.residentStaffSnapshot();
    assert.ok(expected.some((row) => row.residents > 0));
    const save = serializeCore(core);
    assert.equal(save.saveFormat, 1);
    assert.deepEqual(save.civicResidentStaff, expected);
    const restored = hydrateCore(structuredClone(save));
    assert.deepEqual(
      restored.civicInstitutions.residentStaffSnapshot(),
      expected,
    );
    assert.deepEqual(serializeCore(restored), save);
    const forged = structuredClone(save);
    const rows = forged.civicResidentStaff as {
      facilityId: string;
      residents: number;
    }[];
    rows[0]!.residents = -1;
    assert.throws(() => hydrateCore(forged), /civic resident staffing/);
  });

  test("Save V28 migration treats unattributed civic staff as regional and ignores forged V29 data", () => {
    const core = civicCore();
    const old = serializeCoreV28(core);
    const migrated = hydrateCore({
      ...old,
      civicResidentStaff: [{ facilityId: "forged", residents: 999 }],
    });
    assert.deepEqual(
      migrated.civicInstitutions.snapshot(),
      core.civicInstitutions.snapshot(),
    );
    assert.ok(
      migrated.civicInstitutions
        .residentStaffSnapshot()
        .every((row) => row.residents === 0),
    );
    assert.equal(serializeCore(migrated).saveFormat, 1);
  });

  test("Save V29 rejects duplicate, missing, unknown and overstaffed resident references", () => {
    const save = serializeCore(civicCore());
    const bad = (rows: unknown) => ({
      ...structuredClone(save),
      civicResidentStaff: rows,
    });
    const rows = structuredClone(save.civicResidentStaff);
    assert.throws(() => hydrateCore(bad([])), /civic resident staffing/);
    assert.throws(
      () => hydrateCore(bad([...rows, rows[0]])),
      /civic resident staffing/,
    );
    assert.throws(
      () => hydrateCore(bad([{ facilityId: "unknown", residents: 0 }])),
      /civic resident staffing/,
    );
    assert.throws(
      () =>
        hydrateCore(
          bad(
            rows.map((row, i) =>
              i === 0 ? { ...row, residents: 100000 } : row,
            ),
          ),
        ),
      /civic resident staffing/,
    );
  });

  test("Save V11 round-trips civic institution staffing and condition exactly", () => {
    const core = civicCore();
    const save = serializeCore(core);
    assert.equal(save.saveFormat, 1);
    assert.equal(save.civicInstitutions.facilities.length, 2);
    const hospital = save.civicInstitutions.facilities.find(
      (record) =>
        record.facilityId ===
        core.services.listFacilities().find((f) => f.type === "hospital")!.id,
    )!;
    assert.ok(
      hospital.staff < 40 && hospital.condition < 100,
      "underfunded hospital is short-staffed and wearing",
    );
    const restored = hydrateCore(structuredClone(save));
    assert.deepEqual(
      restored.civicInstitutions.snapshot(),
      core.civicInstitutions.snapshot(),
    );
    assert.deepEqual(serializeCore(restored), save);
    core.step(120);
    restored.step(120);
    assert.deepEqual(serializeCore(restored), serializeCore(core));

    const forged = structuredClone(save);
    (forged.civicInstitutions.facilities[0] as { staff: number }).staff = -1;
    assert.throws(() => hydrateCore(forged), /non-negative/);
  });

  test("Save V10 migrates into V11 without losing placed facilities: everything stays fully staffed", () => {
    const core = civicCore();
    const v10 = serializeCoreV10(core, serializeCoreV9(core));
    assert.equal(v10.saveVersion, 10);
    const restored = hydrateCore(structuredClone(v10));
    assert.deepEqual(
      restored.services.listFacilities(),
      core.services.listFacilities(),
    );
    for (const facility of restored.services.listFacilities()) {
      const view = restored.civicInstitutions.view(facility);
      assert.equal(view.staff, view.staffingRequired);
      assert.equal(view.condition, 100);
      assert.equal(view.vehiclesInService, view.fleetSize);
    }
    assert.equal(serializeCore(restored).saveFormat, 1);
  });
}

// ---- V11 healthcare intake persistence (4R.2).
test("Save V11 carries healthcare intake and waste logistics; a live city continues identically after load", () => {
  const core = new SimulationCore({
    terrain: flatTerrain(40, 24),
    startingFunds: 2_000_000,
    seed: 77,
  });
  core.buildRoad(
    Array.from({ length: 40 }, (_, x) => ({ x, y: 12 })),
    "collector",
  );
  core.buildRoad(
    Array.from({ length: 24 }, (_, y) => ({ x: 18, y })),
    "arterial",
  );
  for (let x = 4; x <= 14; x++) core.paintZone([{ x, y: 11 }], "residential");
  for (let x = 20; x <= 27; x++) core.paintZone([{ x, y: 11 }], "commercial");
  for (let x = 28; x <= 36; x++) core.paintZone([{ x, y: 11 }], "industrial");
  for (const [x, y] of [
    [6, 13],
    [10, 13],
    [14, 13],
  ] as const)
    core.placeUtility("power", x, y);
  for (const [x, y] of [
    [19, 13],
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
  assert.equal(core.placeServiceFacility("clinic", 16, 13).ok, true);
  assert.equal(core.placeServiceFacility("elementary_school", 12, 13).ok, true);
  assert.equal(core.placeServiceFacility("landfill", 24, 13).ok, true);
  core.step(1500);
  const depot = core.services
    .listFacilities()
    .find((facility) => facility.type === "landfill")!;
  assert.ok(
    core.civicInstitutions.wasteView(depot).landfillUsed > 0,
    "trucks unloaded at their own depot",
  );
  assert.ok(
    core.wasteCollection.processedTotal >=
      core.civicInstitutions.wasteTotals().landfilled,
  );
  assert.ok(
    core.civicInstitutions.healthcareTotals().admitted >= 1,
    "an ambulance delivered a patient to the clinic",
  );
  const school = core.services
    .listFacilities()
    .find((facility) => facility.type === "elementary_school")!;
  assert.ok(core.education.enrolledAt(school.id) > 0);

  for (
    let i = 0;
    i < 1000 &&
    (core.civicInstitutions.snapshot().healthcare?.stays.length ?? 0) === 0;
    i++
  )
    core.step(1);
  const save = serializeCore(core);
  assert.ok(
    save.civicInstitutions.healthcare!.stays.length >= 1,
    "an active stay is available for round-trip verification",
  );
  assert.ok(save.civicInstitutions.waste!.landfilled > 0);
  const restored = hydrateCore(structuredClone(save));
  assert.deepEqual(serializeCore(restored), save);
  core.step(200);
  restored.step(200);
  assert.deepEqual(serializeCore(restored), serializeCore(core));

  const legacyV11 = structuredClone(save) as {
    civicInstitutions: { healthcare?: unknown; waste?: unknown };
  };
  delete legacyV11.civicInstitutions.healthcare;
  delete legacyV11.civicInstitutions.waste;
  assert.equal(
    hydrateCore(legacyV11 as typeof save).civicInstitutions.healthcareTotals()
      .admitted,
    0,
    "V11 saves from before intake load empty",
  );
  const forged = structuredClone(save);
  (
    forged.civicInstitutions.healthcare!.stays as unknown as Array<{
      facilityId: string;
    }>
  )[0]!.facilityId = school.id;
  assert.throws(() => hydrateCore(forged), /non-healthcare/);
});

// ---- 4R.F5 civic-institution save corruption (carried into the current save
// version by serializeCore/hydrateCore). hydrateCore builds a fresh core, so a
// rejected payload must throw with the restore validation message without
// touching a pre-existing core, and the valid payload must still load.
{
  type CurrentSave = ReturnType<typeof serializeCore>;

  function jsonClone<T>(value: T): T {
    return JSON.parse(JSON.stringify(value)) as T;
  }

  function civicSeededCore(): SimulationCore {
    const core = new SimulationCore({
      terrain: flatTerrain(24, 16),
      startingFunds: 2_000_000,
      seed: 37,
    });
    core.buildRoad(
      Array.from({ length: 24 }, (_, x) => ({ x, y: 8 })),
      "collector",
    );
    assert.equal(core.placeServiceFacility("fire_station", 2, 7).ok, true);
    assert.equal(core.placeServiceFacility("police_station", 4, 7).ok, true);
    assert.equal(core.placeServiceFacility("clinic", 6, 7).ok, true);
    assert.equal(core.placeServiceFacility("elementary_school", 8, 7).ok, true);
    assert.equal(core.placeServiceFacility("landfill", 10, 7).ok, true);
    for (let shift = 0; shift < 3; shift++)
      core.civicInstitutions.advance(shift * 25, {
        unemployedResidents: 50,
        residents: 0,
      });
    const clinic = core.services
      .listFacilities()
      .find((facility) => facility.type === "clinic")!;
    const landfill = core.services
      .listFacilities()
      .find((facility) => facility.type === "landfill")!;
    assert.equal(
      core.civicInstitutions.admitAmbulancePatient(clinic.id, 10, 0.5),
      true,
      "live waiting patient",
    );
    assert.equal(
      core.civicInstitutions.deliverWaste(landfill.id, 12),
      true,
      "live waste intake",
    );
    return core;
  }

  function assertCivicCorruptRejected(
    core: SimulationCore,
    payload: unknown,
    valid: CurrentSave,
    expected: RegExp,
    label: string,
  ): void {
    const before = JSON.stringify(serializeCore(core));
    assert.throws(() => hydrateCore(payload), expected, label);
    assert.equal(
      JSON.stringify(serializeCore(core)),
      before,
      `${label}: failed hydration mutated the pre-existing core`,
    );
    assert.deepEqual(
      serializeCore(hydrateCore(jsonClone(valid))),
      valid,
      `${label}: valid save must still load after a rejected payload`,
    );
  }

  test("current save rejects a civic institution record for an unknown facility or a duplicate record", () => {
    const core = civicSeededCore();
    const valid = serializeCore(core);
    assert.equal(
      valid.civicInstitutions.facilities.length,
      5,
      "one record per department facility",
    );

    const unknown = jsonClone(valid);
    const unknownRecord = unknown.civicInstitutions.facilities[0]!;
    (unknownRecord as { facilityId: unknown }).facilityId = "service:missing";
    assertCivicCorruptRejected(
      core,
      unknown,
      valid,
      /unknown facility/,
      "civic record for unknown facility",
    );

    const duplicate = jsonClone(valid);
    const records = duplicate.civicInstitutions.facilities as unknown as Array<
      Record<string, unknown>
    >;
    records.push({ ...records[0] });
    assertCivicCorruptRejected(
      core,
      duplicate,
      valid,
      /duplicate civic institution record/,
      "duplicate civic institution record",
    );
  });

  test("current save rejects out-of-range conditions and fractional or negative staff", () => {
    const core = civicSeededCore();
    const valid = serializeCore(core);
    const corruptions: ReadonlyArray<
      readonly [string, RegExp, (payload: CurrentSave) => void]
    > = [
      [
        "condition 101",
        /condition must be within 0\.\.100/,
        (p) => {
          (
            p.civicInstitutions.facilities[0] as { condition: unknown }
          ).condition = 101;
        },
      ],
      [
        "fleetCondition -1",
        /fleetCondition must be within 0\.\.100/,
        (p) => {
          (
            p.civicInstitutions.facilities[0] as { fleetCondition: unknown }
          ).fleetCondition = -1;
        },
      ],
      [
        "fractional staff",
        /staff must be a non-negative integer/,
        (p) => {
          (p.civicInstitutions.facilities[0] as { staff: unknown }).staff = 1.5;
        },
      ],
      [
        "negative staff",
        /staff must be a non-negative integer/,
        (p) => {
          (p.civicInstitutions.facilities[0] as { staff: unknown }).staff = -1;
        },
      ],
    ];
    for (const [label, expected, corrupt] of corruptions) {
      const payload = jsonClone(valid);
      corrupt(payload);
      assertCivicCorruptRejected(core, payload, valid, expected, label);
    }
  });

  test("current save rejects waste above landfill volume and waste records on non-waste facilities", () => {
    const core = civicSeededCore();
    const valid = serializeCore(core);
    const landfill = core.services
      .listFacilities()
      .find((facility) => facility.type === "landfill")!;
    const clinic = core.services
      .listFacilities()
      .find((facility) => facility.type === "clinic")!;
    assert.equal(
      valid.civicInstitutions.waste!.facilities[0]!.facilityId,
      landfill.id,
    );

    const overflow = jsonClone(valid);
    (
      overflow.civicInstitutions.waste!.facilities[0] as {
        landfillUsed: unknown;
      }
    ).landfillUsed = 150_001;
    assertCivicCorruptRejected(
      core,
      overflow,
      valid,
      /landfillUsed must be a finite non-negative amount/,
      "landfillUsed 150001",
    );

    const nonWaste = jsonClone(valid);
    const wasteRecords = nonWaste.civicInstitutions.waste!
      .facilities as unknown as Array<Record<string, unknown>>;
    wasteRecords.push({
      facilityId: clinic.id,
      intake: 1,
      residue: 0,
      landfillUsed: 0,
    });
    assertCivicCorruptRejected(
      core,
      nonWaste,
      valid,
      /non-waste facility/,
      "waste record on a clinic",
    );
  });

  test("current save rejects healthcare waits, stays, or waiting groups that break intake rules", () => {
    const core = civicSeededCore();
    const valid = serializeCore(core);
    const fire = core.services
      .listFacilities()
      .find((facility) => facility.type === "fire_station")!;
    const school = core.services
      .listFacilities()
      .find((facility) => facility.type === "elementary_school")!;
    const clinic = core.services
      .listFacilities()
      .find((facility) => facility.type === "clinic")!;
    assert.equal(
      valid.civicInstitutions.healthcare!.waiting.length,
      1,
      "seeded waiting group",
    );

    const longWait = jsonClone(valid);
    (
      longWait.civicInstitutions.healthcare as { recentWaitTicks: unknown }
    ).recentWaitTicks = 241;
    assertCivicCorruptRejected(
      core,
      longWait,
      valid,
      /recentWaitTicks must be within 0\.\.240/,
      "recentWaitTicks 241",
    );

    const stayOnSchool = jsonClone(valid);
    const stays = stayOnSchool.civicInstitutions.healthcare!
      .stays as unknown as Array<Record<string, unknown>>;
    stays.push({ facilityId: school.id, patients: 1, releaseTick: 100 });
    assertCivicCorruptRejected(
      core,
      stayOnSchool,
      valid,
      /non-healthcare/,
      "healthcare stay on a school",
    );

    const waitingOnFire = jsonClone(valid);
    (
      waitingOnFire.civicInstitutions.healthcare!.waiting[0] as {
        facilityId: unknown;
      }
    ).facilityId = fire.id;
    assertCivicCorruptRejected(
      core,
      waitingOnFire,
      valid,
      /non-healthcare/,
      "waiting group on a fire station",
    );

    const zeroPatients = jsonClone(valid);
    (
      zeroPatients.civicInstitutions.healthcare!.waiting[0] as {
        patients: unknown;
      }
    ).patients = 0;
    assertCivicCorruptRejected(
      core,
      zeroPatients,
      valid,
      /waiting group must hold patients/,
      "waiting group with 0 patients",
    );

    const fractionalPatients = jsonClone(valid);
    (
      fractionalPatients.civicInstitutions.healthcare!.waiting[0] as {
        patients: unknown;
      }
    ).patients = 1.5;
    assertCivicCorruptRejected(
      core,
      fractionalPatients,
      valid,
      /patients must be a non-negative integer/,
      "waiting group with fractional patients",
    );

    const emptyStay = jsonClone(valid);
    const emptyStays = emptyStay.civicInstitutions.healthcare!
      .stays as unknown as Array<Record<string, unknown>>;
    emptyStays.push({ facilityId: clinic.id, patients: 0, releaseTick: 100 });
    assertCivicCorruptRejected(
      core,
      emptyStay,
      valid,
      /stay must hold patients/,
      "healthcare stay with 0 patients",
    );
  });

  test("current save rejects string or null values in civic numeric fields", () => {
    const core = civicSeededCore();
    const valid = serializeCore(core);
    const corruptions: ReadonlyArray<
      readonly [string, RegExp, (payload: CurrentSave) => void]
    > = [
      [
        "staff string",
        /staff must be a non-negative integer/,
        (p) => {
          (p.civicInstitutions.facilities[0] as { staff: unknown }).staff =
            "12";
        },
      ],
      [
        "condition null",
        /condition must be within 0\.\.100/,
        (p) => {
          (
            p.civicInstitutions.facilities[0] as { condition: unknown }
          ).condition = null;
        },
      ],
      [
        "landfillUsed string",
        /landfillUsed must be a finite non-negative amount/,
        (p) => {
          (
            p.civicInstitutions.waste!.facilities[0] as {
              landfillUsed: unknown;
            }
          ).landfillUsed = "0";
        },
      ],
      [
        "waiting patients null",
        /patients must be a non-negative integer/,
        (p) => {
          (
            p.civicInstitutions.healthcare!.waiting[0] as { patients: unknown }
          ).patients = null;
        },
      ],
      [
        "recentWaitTicks string",
        /recentWaitTicks must be within 0\.\.240/,
        (p) => {
          (
            p.civicInstitutions.healthcare as { recentWaitTicks: unknown }
          ).recentWaitTicks = "12";
        },
      ],
    ];
    for (const [label, expected, corrupt] of corruptions) {
      const payload = jsonClone(valid);
      corrupt(payload);
      assertCivicCorruptRejected(core, payload, valid, expected, label);
    }
  });

  // Direct live-system restore atomicity: a snapshot that throws part-way
  // must leave the system's own snapshot unchanged (validate, then swap).
  test("live civic institution restore is atomic when a later entry is invalid", () => {
    const core = civicSeededCore();
    const institutions = core.civicInstitutions;
    const before = institutions.snapshot();

    const badCondition = structuredClone(before);
    const records = badCondition.facilities as unknown as Array<{
      staff: number;
      condition: number;
    }>;
    records[0]!.staff += 1;
    records[1]!.condition = 101;
    assert.throws(
      () => institutions.restore(badCondition),
      /condition must be within 0\.\.100/,
    );
    assert.deepEqual(institutions.snapshot(), before);

    const badWaste = structuredClone(before);
    const wasteFacilities = badWaste.waste!.facilities as unknown as Array<{
      intake: number;
      landfillUsed: number;
    }>;
    const wasteRecords = badWaste.facilities as unknown as Array<{
      staff: number;
    }>;
    wasteRecords[0]!.staff += 1;
    wasteFacilities[0]!.landfillUsed = 150_001;
    assert.throws(
      () => institutions.restore(badWaste),
      /landfillUsed must be a finite non-negative amount/,
    );
    assert.deepEqual(institutions.snapshot(), before);
  });
}

test("V30 crossing priority holds private cars, survives reload and clears on release", () => {
  const core = new SimulationCore({
    terrain: flatTerrain(),
    seed: 33,
    startingFunds: 100000,
  });
  core.buildRoad(
    [
      { x: 1, y: 2 },
      { x: 2, y: 2 },
      { x: 3, y: 2 },
    ],
    "local",
  );
  core.buildRoad(
    [
      { x: 2, y: 1 },
      { x: 2, y: 2 },
      { x: 2, y: 3 },
    ],
    "local",
  );
  assert.ok(core.setIntersectionControl(2, 2, "stop").ok);
  const graph = core.transportationGraph;
  const trip = {
    id: "crossing",
    sourceTripId: "test",
    originBuildingId: "home",
    destinationBuildingId: "job",
    originRoadNodeId: "n:1,2",
    destinationRoadNodeId: "n:3,2",
    departureTick: 0,
    travelerWeight: 1,
    purpose: "commute" as const,
  };
  core.mobility.tick({
    tick: 0,
    roadGraph: graph,
    transit: core.transit,
    pathfinding: core.pathfinding,
    roadTravelTime: (e) => e.freeFlowTicks,
    generateTrips: () => [trip],
    submitCarTrip: () => {},
    crossingControl: () => "stop",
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
  const save = serializeCore(core);
  assert.equal(save.saveFormat, 1);
  const window = { node: "n:2,2", start: 12, end: 30 };
  assert.deepEqual(save.crossings, [window]);
  for (const crossings of [
    [{ ...window, node: "n:1,2" }],
    [window, window],
    [{ ...window, end: 99 }],
    null,
  ]) {
    assert.throws(() => hydrateCore({ ...save, crossings }), /crossing/);
  }
  assert.deepEqual(
    serializeCore(
      hydrateCore({
        ...serializeLegacyCore(core),
        saveVersion: 29,
        gameVersion: "0.29.0-civic-employment",
      }),
    ).crossings,
    [],
  );
  core.step(12);
  const route = core.pathfinding.findRoute(graph, "n:2,1", "n:2,3");
  assert.ok(route);
  const id = core.traffic.submitTrip(
    { ...trip, id: "car", departureTick: 12 },
    route,
    12,
  );
  assert.ok(id);
  core.step(6);
  const held = core.traffic.getVehicle(id);
  assert.ok(
    held && held.accumulatedDelayTicks > 0 && held.edgeProgressTicks < 4,
  );
  assert.ok(
    inspectCell(core, 2, 2).lines.includes(
      "Crossing priority active. Private cars yield.",
    ),
  );
  const paused = serializeCore(core);
  const removed = hydrateCore(structuredClone(save));
  assert.ok(removed.bulldozeAt(2, 2).ok);
  assert.deepEqual(serializeCore(removed).crossings, []);
  const restored = hydrateCore(structuredClone(paused));
  assert.deepEqual(serializeCore(restored), paused);
  core.step(60);
  restored.step(60);
  assert.equal(core.traffic.getVehicle(id), undefined);
  assert.deepEqual(serializeCore(core).crossings, []);
  assert.deepEqual(serializeCore(restored), serializeCore(core));
});

{
  const NEWER = "This city was saved by a newer version of Civic Foundry.";

  function grownCity(): SimulationCore {
    const core = new SimulationCore({
      terrain: flatTerrain(20, 12),
      seed: 23,
      startingFunds: 300_000,
    });
    const row = (from: number, to: number, y: number) =>
      Array.from({ length: to - from + 1 }, (_, i) => ({ x: from + i, y }));
    assert.equal(core.buildRoad(row(0, 19, 7), "collector").ok, true);
    assert.equal(core.paintZone(row(3, 7, 6), "residential").painted, 5);
    assert.equal(core.paintZone(row(10, 13, 6), "commercial").painted, 4);
    assert.equal(core.placeUtility("power", 4, 8).ok, true);
    assert.equal(core.placeUtility("water", 9, 8).ok, true);
    core.step(500);
    assert.ok(core.buildings.list().length > 0, "the city has buildings");
    return core;
  }

  function cityData(save: Readonly<Record<string, unknown>>) {
    const {
      saveFormat: _format,
      savedWith: _with,
      saveVersion: _version,
      gameVersion: _game,
      ...city
    } = save;
    return city;
  }

  function continuesIdentically(a: SimulationCore, b: SimulationCore): void {
    assert.deepEqual(serializeCore(b), serializeCore(a));
    a.step(200);
    b.step(200);
    assert.deepEqual(serializeCore(b), serializeCore(a));
  }

  test("format 1 holds exactly the V34 city data without version markers", () => {
    const core = grownCity();
    const save = serializeCore(core);
    const { version } = JSON.parse(
      readFileSync(new URL("../package.json", import.meta.url), "utf8"),
    ) as { version: string };
    assert.equal(save.saveFormat, 1);
    assert.equal(save.savedWith, version);
    assert.equal("saveVersion" in save, false);
    assert.equal("gameVersion" in save, false);
    assert.deepEqual(cityData(save), cityData(serializeLegacyCore(core)));
  });

  test("a format 1 city loads and continues identically", () => {
    const core = grownCity();
    const file: unknown = JSON.parse(JSON.stringify(serializeCore(core)));
    continuesIdentically(core, hydrateCore(file));
  });

  test("a V34 city loads, saves as format 1 and continues identically", () => {
    const core = grownCity();
    const file: unknown = JSON.parse(JSON.stringify(serializeLegacyCore(core)));
    const loaded = hydrateCore(file);
    assert.equal(serializeCore(loaded).saveFormat, 1);
    continuesIdentically(core, loaded);
  });

  test("mixed, malformed and newer save markers are refused", () => {
    const save = serializeCore(grownCity());
    for (const old of [{ saveVersion: 34 }, { gameVersion: "0.34.0" }])
      assert.throws(() => hydrateCore({ ...save, ...old }), {
        message: "This save has both old and new save markers.",
      });
    for (const saveFormat of [0, -1, 1.5, "1", null, undefined, Number.NaN])
      assert.throws(() => hydrateCore({ ...save, saveFormat }), {
        message: "This city has an invalid save format.",
      });
    assert.throws(() => hydrateCore({ ...save, saveFormat: 2 }), {
      message: NEWER,
    });
  });

  test("a V34 file still needs its exact game version", () => {
    assert.throws(
      () =>
        hydrateCore({
          ...serializeLegacyCore(grownCity()),
          gameVersion: "0.34.0-other",
        }),
      { message: "invalid V34 game version" },
    );
  });

  test("loading never depends on the recorded game version", () => {
    const save = serializeCore(grownCity());
    const { savedWith: _savedWith, ...unmarked } = save;
    for (const file of [
      unmarked,
      { ...save, savedWith: 7 },
      { ...save, savedWith: "9.9.9" },
    ])
      assert.deepEqual(serializeCore(hydrateCore(file)), save);
  });

  test("format 1 refuses damaged city data", () => {
    const save = serializeCore(grownCity());
    const { roads: _roads, ...missing } = save as Record<string, unknown>;
    assert.throws(() => hydrateCore(missing));
    assert.throws(() =>
      hydrateCore({ ...save, isolatedAlternatePowerPlantIds: ["nope"] }),
    );
  });
}
