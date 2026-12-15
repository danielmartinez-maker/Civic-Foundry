import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test, { describe } from "node:test";
import {
  hydrateCore,
  serializeCore,
  serializeCoreV6,
  serializeCoreV7,
} from "../src/save/save.ts";
import { serializeCoreV8 } from "../src/save/saveV8.ts";
import {
  hydrateCoreV9,
  serializeCoreV10,
  serializeCoreV9,
} from "../src/save/saveV9.ts";
import { SimulationCore } from "../src/simulation/core/SimulationCore.ts";
import { deriveParkingFacilities } from "../src/simulation/transportation/TransportNetworkStore.ts";
import { CadastralGraph } from "../src/world/cadastre/CadastralGraph.ts";
import { CadastralMutationSystem } from "../src/world/cadastre/CadastralMutationSystem.ts";
import {
  type TerrainCell,
  TerrainGrid,
} from "../src/world/terrain/TerrainGrid.ts";
import { type TerrainPhysicalSample } from "../src/world/terrain/TerrainTypes.ts";

function flatTerrain(width = 8, height = 6): TerrainGrid {
  const cells: TerrainCell[] = Array.from({ length: width * height }, () => ({
    elevation: 0.5,
    water: false,
    buildable: true,
    biome: "grass" as const,
  }));
  return new TerrainGrid(width, height, cells);
}

describe("save-v7", () => {
  function flat(width = 24, height = 14): TerrainGrid {
    const cells: TerrainCell[] = Array.from({ length: width * height }, () => ({
      elevation: 0.5,
      water: false,
      buildable: true,
      biome: "grass" as const,
    }));
    return new TerrainGrid(width, height, cells);
  }

  function buildDevelopmentCity(): SimulationCore {
    const core = new SimulationCore({
      terrain: flat(),
      startingFunds: 500_000,
      seed: 91,
    });
    assert.equal(
      core.buildRoad(
        Array.from({ length: 18 }, (_, i) => ({ x: i + 2, y: 7 })),
        "collector",
      ).ok,
      true,
    );
    core.paintZone(
      [
        { x: 4, y: 6 },
        { x: 5, y: 6 },
        { x: 6, y: 6 },
        { x: 7, y: 6 },
      ],
      "residential",
    );
    core.paintZone(
      [
        { x: 10, y: 6 },
        { x: 11, y: 6 },
        { x: 12, y: 6 },
      ],
      "commercial",
    );
    core.paintZone(
      [
        { x: 15, y: 6 },
        { x: 16, y: 6 },
        { x: 17, y: 6 },
      ],
      "industrial",
    );
    assert.equal(core.placeUtility("power", 5, 8).ok, true);
    assert.equal(core.placeUtility("water", 11, 8).ok, true);
    assert.equal(core.placeUtility("landfill", 16, 8).ok, true);
    return core;
  }

  function advanceUntilCommitment(core: SimulationCore, max = 200): void {
    for (
      let i = 0;
      i < max && core.developerMarket.listCommitments().length === 0;
      i++
    )
      core.step(1);
    assert.ok(
      core.developerMarket.listCommitments().length > 0,
      "expected active development commitment before save",
    );
  }

  test("explicit Save V7 serializer projects canonical developer identity to legacy building references without mutating runtime state", () => {
    const core = buildDevelopmentCity();
    advanceUntilCommitment(core);
    const runtimeBefore = core.developerMarket.snapshotState();
    assert.ok(
      runtimeBefore.commitments.some((commitment) =>
        commitment.lotId.startsWith("parcel:"),
      ),
    );

    const save = serializeCoreV7(core);
    assert.equal(save.saveVersion, 7);
    assert.equal(save.gameVersion, "0.7.0-metropolitan");
    const legacyBuildings = new Map(
      core.buildings.list().map((building) => [building.id, building] as const),
    );
    assert.equal(
      save.developmentMarket.commitments.length,
      runtimeBefore.commitments.length,
    );
    for (const saved of save.developmentMarket.commitments) {
      const runtime = runtimeBefore.commitments.find(
        (commitment) => commitment.awardId === saved.awardId,
      );
      assert.ok(runtime, `missing runtime commitment ${saved.awardId}`);
      const legacyBuilding = legacyBuildings.get(saved.buildingId);
      assert.ok(
        legacyBuilding,
        `Save V7 commitment must reference a legacy building: ${saved.buildingId}`,
      );
      assert.equal(saved.lotId, legacyBuilding.lotId);
      assert.equal(saved.definitionId, legacyBuilding.definitionId);
      assert.equal(saved.developerId, runtime.developerId);
      assert.equal(saved.equity, runtime.equity);
      assert.equal(saved.awardTick, runtime.awardTick);
      assert.equal(saved.completionTick, runtime.completionTick);
      assert.equal(saved.releaseTick, runtime.releaseTick);
      assert.equal(saved.expectedReturn, runtime.expectedReturn);
    }
    assert.deepEqual(
      core.developerMarket.snapshotState(),
      runtimeBefore,
      "serialization must not mutate canonical runtime commitments",
    );
    assert.deepEqual(save.housingState, core.housingRelocation.snapshotState());
    assert.equal(Object.prototype.hasOwnProperty.call(save, "world"), false);
  });

  test("current Save V9 resumes developer capital commitments, housing state, and future awards identically", () => {
    const uninterrupted = buildDevelopmentCity();
    advanceUntilCommitment(uninterrupted);
    const save = serializeCore(uninterrupted);
    assert.equal(save.saveVersion, 12);
    const loaded = hydrateCore(structuredClone(save));
    assert.deepEqual(serializeCore(loaded), save);
    assert.deepEqual(
      loaded.housingRelocation.snapshotState(),
      uninterrupted.housingRelocation.snapshotState(),
    );
    uninterrupted.step(700);
    loaded.step(700);
    assert.deepEqual(serializeCore(loaded), serializeCore(uninterrupted));
  });

  test("loading V6 starts with default developers, no fabricated commitments, and zero housing movement history", () => {
    const core = buildDevelopmentCity();
    core.step(20);
    const v6 = serializeCoreV6(core);
    const loaded = hydrateCore(v6);
    assert.equal(loaded.world.mode, "legacy-flat");
    assert.equal(loaded.developerMarket.listDevelopers().length, 4);
    assert.equal(loaded.developerMarket.listCommitments().length, 0);
    assert.deepEqual(loaded.housingRelocation.snapshotState().totals, {
      movedResidents: 0,
      displacedResidents: 0,
      rehousedDisplacedResidents: 0,
      failedSearchResidents: 0,
    });
  });

  test("older Save V7 without housingState initializes deterministically with zero history", () => {
    const core = buildDevelopmentCity();
    core.step(100);
    const save = structuredClone(serializeCoreV7(core));
    delete save.housingState;
    const first = hydrateCore(structuredClone(save));
    const second = hydrateCore(structuredClone(save));
    assert.equal(first.world.mode, "legacy-flat");
    assert.deepEqual(
      first.housingRelocation.snapshotState(),
      second.housingRelocation.snapshotState(),
    );
    assert.deepEqual(first.housingRelocation.snapshotState().totals, {
      movedResidents: 0,
      displacedResidents: 0,
      rehousedDisplacedResidents: 0,
      failedSearchResidents: 0,
    });
  });

  test("current hydrator rejects commitments referencing missing buildings", () => {
    const core = buildDevelopmentCity();
    advanceUntilCommitment(core);
    const corrupt = structuredClone(serializeCore(core)) as unknown as {
      developmentMarket: { commitments: Array<{ buildingId: string }> };
    };
    assert.ok(corrupt.developmentMarket.commitments.length > 0);
    corrupt.developmentMarket.commitments[0]!.buildingId = "missing-building";
    assert.throws(
      () => hydrateCore(corrupt),
      /development.*building|building.*development/i,
    );
  });

  test("explicit V7 serializer excludes kernel and 1R world infrastructure", () => {
    const core = new SimulationCore({ width: 12, height: 8, seed: 77 });
    const save = serializeCoreV7(core) as unknown as Record<string, unknown>;
    assert.equal(save.saveVersion, 7);
    for (const key of [
      "kernel",
      "commands",
      "events",
      "randomStreams",
      "invariants",
      "snapshots",
      "world",
    ]) {
      assert.equal(
        Object.prototype.hasOwnProperty.call(save, key),
        false,
        `unexpected V7 field ${key}`,
      );
    }
  });
});

describe("save-v8", () => {
  function flat(width = 14, height = 10): TerrainGrid {
    const cells: TerrainCell[] = Array.from({ length: width * height }, () => ({
      elevation: 0.5,
      water: false,
      buildable: true,
      biome: "grass",
    }));
    return new TerrainGrid(width, height, cells);
  }

  function legacyCity(): SimulationCore {
    const core = new SimulationCore({
      terrain: flat(),
      seed: 61,
      startingFunds: 200_000,
    });
    assert.equal(
      core.buildRoad(
        [
          { x: 2, y: 5 },
          { x: 3, y: 5 },
          { x: 4, y: 5 },
        ],
        "local",
      ).ok,
      true,
    );
    core.paintZone([{ x: 3, y: 4 }], "residential");
    return core;
  }

  test("default generated Save V9 round-trips exactly with authoritative world state", () => {
    const core = new SimulationCore({ width: 18, height: 12, seed: 42 });
    core.step(25);
    const save = serializeCore(core);
    assert.equal(save.saveVersion, 12);
    assert.equal(save.gameVersion, "0.12.0-mobility-transit");
    assert.equal(save.world.mode, "generated-1r");
    const loaded = hydrateCore(structuredClone(save));
    assert.deepEqual(serializeCore(loaded), save);
    assert.deepEqual(
      loaded.world.snapshotAuthoritative(),
      core.world.snapshotAuthoritative(),
    );
  });

  test("Save V8 persists last design-storm result without mutating terrain or hydrology", () => {
    const core = new SimulationCore({ width: 16, height: 10, seed: 19 });
    const terrainBefore = core.world.terrain.snapshotAuthoritative();
    const hydrologyBefore = core.world.hydrology.snapshotAuthoritative();
    const result = core.world.runDesignStorm({
      id: "design:80mm",
      rainfallMm: 80,
      durationHours: 2,
    });
    const loaded = hydrateCore(structuredClone(serializeCore(core)));
    assert.deepEqual(
      loaded.world.snapshotAuthoritative().lastFloodResult,
      result,
    );
    assert.deepEqual(
      loaded.world.terrain.snapshotAuthoritative(),
      terrainBefore,
    );
    assert.deepEqual(
      loaded.world.hydrology.snapshotAuthoritative(),
      hydrologyBefore,
    );
  });

  test("legacy-explicit V8 round-trip preserves exact compatibility terrain", () => {
    const core = legacyCity();
    const terrainBefore = core.terrain.snapshot();
    const save = serializeCore(core);
    assert.equal(save.world.mode, "legacy-explicit");
    const loaded = hydrateCore(structuredClone(save));
    assert.equal(loaded.world.mode, "legacy-explicit");
    assert.deepEqual(loaded.terrain.snapshot(), terrainBefore);
    assert.deepEqual(serializeCore(loaded), save);
  });

  test("V7 current-load migration creates deterministic neutral legacy-flat world and preserves city state", () => {
    const core = legacyCity();
    const v7 = serializeCoreV7(core);
    const first = hydrateCore(structuredClone(v7));
    const second = hydrateCore(structuredClone(v7));
    assert.equal(first.world.mode, "legacy-flat");
    assert.equal(first.world.snapshotAuthoritative().lastFloodResult, null);
    assert.equal(first.world.preparationMultiplierAt(3, 4), 1);
    assert.deepEqual(first.roads.list(), core.roads.list());
    assert.deepEqual(first.zoning.list(), core.zoning.list());
    assert.deepEqual(first.buildings.list(), core.buildings.list());
    assert.equal(first.treasury.balance, core.treasury.balance);
    assert.deepEqual(serializeCore(first), serializeCore(second));
  });

  test("V8 and V7 hydration rebuild canonical cadastre from restored legacy land state", () => {
    const core = legacyCity();
    const expectedParcels = core.cadastre.listParcels();
    const expectedLots = core.lots.list();
    assert.deepEqual(
      expectedParcels.map((parcel) => parcel.id),
      ["parcel:3,4"],
    );
    assert.deepEqual(
      expectedLots.map((lot) => lot.id),
      ["lot:3,4"],
    );

    for (const save of [serializeCore(core), serializeCoreV7(core)]) {
      const loaded = hydrateCore(structuredClone(save));
      assert.deepEqual(loaded.cadastre.listParcels(), expectedParcels);
      assert.deepEqual(loaded.lots.list(), expectedLots);
    }
  });

  test("V8 rejects corrupt world terrain length and compatibility divergence", () => {
    const save = structuredClone(
      serializeCore(new SimulationCore({ width: 12, height: 8, seed: 33 })),
    );
    const badTerrain = structuredClone(save);
    (badTerrain.world.terrain.samples as TerrainPhysicalSample[]).pop();
    assert.throws(
      () => hydrateCore(badTerrain),
      /terrain sample count|terrain/i,
    );

    const badCompatibility = structuredClone(save);
    (badCompatibility.terrain.cells[0] as { elevation: number }).elevation +=
      0.01;
    assert.throws(
      () => hydrateCore(badCompatibility),
      /compatibility terrain differs/i,
    );
  });

  test("V8 rejects corrupt geography hierarchy before constructing simulation domains", () => {
    const save = structuredClone(
      serializeCore(new SimulationCore({ width: 12, height: 8, seed: 34 })),
    );
    const district = save.world.geography.entities.find(
      (entity) => entity.kind === "district",
    );
    assert.ok(district);
    (district as { parentId: string | null }).parentId = "missing-parent";
    assert.throws(() => hydrateCore(save), /orphan geography|parent/i);
  });
});

describe("save-v9", () => {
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
    assert.equal(
      mutation.committed,
      true,
      mutation.rejectionReasons.join("; "),
    );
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
    assert.equal(
      mutation.committed,
      true,
      mutation.rejectionReasons.join("; "),
    );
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

  test("default save API advances to V12 while explicit V8 remains available", () => {
    const core = urbanFabricCore();
    const current = serializeCore(core);
    assert.equal(current.saveVersion, 12);
    assert.equal(current.gameVersion, "0.12.0-mobility-transit");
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
    assert.equal(packageJson.version, "0.12.0-mobility-transit");
  });

  // Folded from save-v10-transportation.test.ts: block-scoped so its helpers stay local.
  {
    function flat(width = 8, height = 6): TerrainGrid {
      const cells: TerrainCell[] = Array.from(
        { length: width * height },
        () => ({
          elevation: 0.5,
          water: false,
          buildable: true,
          biome: "grass",
        }),
      );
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
      core.transportation3R.refreshNetwork(
        core.roads,
        core.transportationGraph,
      );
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
      assert.equal(save.saveVersion, 12);
      assert.equal(save.gameVersion, "0.12.0-mobility-transit");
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
      assert.equal(serializeCore(restored).saveVersion, 12);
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
      assert.deepEqual(core.setIntersectionControl(7, 6, "signal"), {
        ok: true,
      });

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
      for (let x = 4; x <= 14; x++)
        core.paintZone([{ x, y: 11 }], "residential");
      for (let x = 20; x <= 27; x++)
        core.paintZone([{ x, y: 11 }], "commercial");
      for (let x = 28; x <= 36; x++)
        core.paintZone([{ x, y: 11 }], "industrial");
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

    test("Save V11 round-trips civic institution staffing and condition exactly", () => {
      const core = civicCore();
      const save = serializeCore(core);
      assert.equal(save.saveVersion, 12);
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
      assert.equal(serializeCore(restored).saveVersion, 12);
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
    assert.equal(
      core.placeServiceFacility("elementary_school", 12, 13).ok,
      true,
    );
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

    const save = serializeCore(core);
    assert.ok(save.civicInstitutions.healthcare!.stays.length >= 1);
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
});

describe("save-v9-adversarial", () => {
  function saveWithParcel() {
    const core = new SimulationCore({
      terrain: flatTerrain(),
      seed: 109,
      startingFunds: 500_000,
    });
    assert.equal(core.buildRoad([{ x: 2, y: 3 }], "local").ok, true);
    assert.equal(core.paintZone([{ x: 2, y: 2 }], "residential").painted, 1);
    const parcel = core.cadastre.listParcels()[0];
    assert.ok(parcel);
    return serializeCoreV9(core);
  }

  test("Save V9 rejects non-finite numeric state before hydration", () => {
    const save = saveWithParcel();
    const malformed = { ...structuredClone(save), seed: Number.NaN };
    assert.throws(() => hydrateCoreV9(malformed), /non-finite number/);
  });

  test("Save V9 rejects duplicate entity ids", () => {
    const save = saveWithParcel();
    const parcel = save.urbanFabric.parcels[0];
    assert.ok(parcel);
    const malformed = {
      ...structuredClone(save),
      urbanFabric: {
        ...structuredClone(save.urbanFabric),
        parcels: [
          ...structuredClone(save.urbanFabric.parcels),
          structuredClone(parcel),
        ],
      },
    };
    assert.throws(() => hydrateCoreV9(malformed), /duplicate id/);
  });

  test("Save V9 rejects dangling canonical zoning, building, and holding parcel references", () => {
    const save = saveWithParcel();
    const danglingZoning = {
      ...structuredClone(save),
      zoningV2: {
        parcelAssignments: [
          { parcelId: "parcel:missing", districtId: "R2", overlayIds: [] },
        ],
      },
    };
    assert.throws(
      () => hydrateCoreV9(danglingZoning),
      /zoning assignment references missing parcel/,
    );

    const danglingBuilding = {
      ...structuredClone(save),
      buildingsV2: [{ id: "building:missing", parcelIds: ["parcel:missing"] }],
    };
    assert.throws(
      () => hydrateCoreV9(danglingBuilding),
      /building building:missing references missing parcel/,
    );

    const danglingHolding = {
      ...structuredClone(save),
      propertyMarket: {
        holdings: [
          {
            parcelId: "parcel:missing",
            ownerId: "owner:test",
            reservationValue: 1,
          },
        ],
        transactions: [],
        nextTransactionId: 1,
      },
    };
    assert.throws(
      () => hydrateCoreV9(danglingHolding),
      /property holding references missing parcel/,
    );
  });

  test("Save V9 rejects dangling transit queue references", () => {
    const save = saveWithParcel();
    const malformed = {
      ...structuredClone(save),
      transit: {
        ...structuredClone(save.transit),
        mobility: {
          ...structuredClone(save.transit.mobility),
          passengers: {
            ...structuredClone(save.transit.mobility.passengers),
            queues: [
              {
                stopId: "transit-stop:missing",
                lineId: "transit-line:missing",
                directionKey: "forward",
                cohorts: [],
              },
            ],
          },
        },
      },
    };
    assert.throws(
      () => hydrateCoreV9(malformed),
      /invalid transit queue reference/,
    );
  });

  test("Save V9 rejects dangling economy inventory firm references", () => {
    const save = saveWithParcel();
    const malformed = {
      ...structuredClone(save),
      economyDomain: {
        ...structuredClone(save.economyDomain),
        inventories: {
          ...structuredClone(save.economyDomain.inventories),
          records: [
            {
              firmId: "firm:missing",
              commodity: "consumer_goods" as const,
              record: {
                onHand: 1,
                targetStock: 1,
                storageCapacity: 1,
                reservedInbound: 0,
                reservedOutbound: 0,
              },
            },
          ],
        },
      },
    };
    assert.throws(
      () => hydrateCoreV9(malformed),
      /invalid economy inventory firm reference/,
    );
  });
});
