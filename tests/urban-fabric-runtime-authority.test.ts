import assert from "node:assert/strict";
import test, { describe } from "node:test";
import { hydrateCore, serializeCore } from "../src/save/save.ts";
import {
  SimulationCore,
  URBAN_FABRIC_LIFECYCLE_CADENCE,
  URBAN_FABRIC_MARKET_CADENCE,
} from "../src/simulation/core/SimulationCore.ts";
import { type ZoneType } from "../src/simulation/core/types.ts";
import { PropertyMarketSystem } from "../src/simulation/development/PropertyMarketSystem.ts";
import { CadastralRuntimeMutationService } from "../src/simulation/land/CadastralRuntimeMutationService.ts";
import { validateCadastralGraph } from "../src/world/cadastre/CadastralValidator.ts";
import { type WorldPoint } from "../src/world/cadastre/Geometry.ts";
import {
  type TerrainCell,
  TerrainGrid,
} from "../src/world/terrain/TerrainGrid.ts";
import { digestCanonical } from "./support/kernelParity.ts";

function flatTerrain(width: number, height: number): TerrainGrid {
  const cells: TerrainCell[] = Array.from({ length: width * height }, () => ({
    elevation: 0.5,
    water: false,
    buildable: true,
    biome: "grass" as const,
  }));
  return new TerrainGrid(width, height, cells);
}

describe("urban-fabric-runtime-authority", () => {
  function buildServicedParcelCore(): SimulationCore {
    const core = new SimulationCore({
      terrain: flatTerrain(20, 12),
      startingFunds: 300_000,
      seed: 7,
    });
    assert.equal(
      core.buildRoad(
        Array.from({ length: 14 }, (_, index) => ({ x: index + 2, y: 6 })),
        "local",
      ).ok,
      true,
    );
    core.paintZone(
      [
        { x: 3, y: 5 },
        { x: 4, y: 5 },
        { x: 5, y: 5 },
      ],
      "residential",
    );
    assert.equal(core.placeUtility("power", 4, 7).ok, true);
    assert.equal(core.placeUtility("water", 8, 7).ok, true);
    return core;
  }

  test("simulation development materializes canonical buildings from cadastral parcels while lots stay derived", () => {
    const core = buildServicedParcelCore();
    const parcels = core.cadastre.listParcels();
    const parcelIds = new Set(parcels.map((parcel) => parcel.id));
    const lotViewBefore = core.lots.list();

    assert.ok(parcels.length > 0);
    assert.ok(lotViewBefore.length > 0);

    core.step(600);

    const canonicalBuildings = core.buildings.listV2();
    assert.ok(
      canonicalBuildings.length > 0,
      "runtime development must create canonical BuildingV2 state",
    );
    assert.ok(
      canonicalBuildings.every((building) => building.parcelIds.length > 0),
    );
    assert.ok(
      canonicalBuildings.every((building) =>
        building.parcelIds.every((parcelId) => parcelIds.has(parcelId)),
      ),
    );
    assert.deepEqual(
      core.lots.list(),
      lotViewBefore,
      "legacy LotSystem must remain a derived compatibility view",
    );
  });

  test("runtime developer awards use one cadastral parcel identity instead of derived frontage lots", () => {
    const core = buildServicedParcelCore();
    const parcels = core.cadastre.listParcels();
    assert.equal(
      parcels.length,
      1,
      "the three frontage cells must form one canonical cadastral parcel",
    );
    const parcel = parcels[0]!;

    let commitments = core.developerMarket.listCommitments();
    for (let step = 0; step < 600 && commitments.length === 0; step += 1) {
      core.step(1);
      commitments = core.developerMarket.listCommitments();
    }

    assert.equal(
      commitments.length,
      1,
      "one canonical parcel must create at most one active development commitment",
    );
    assert.equal(commitments[0]!.lotId, parcel.id);
    assert.equal(commitments[0]!.buildingId, `building:${parcel.id}`);
    const award = core.developerMarket
      .lastAwards()
      .find((item) => item.buildingId === commitments[0]!.buildingId);
    assert.ok(
      award?.physicalCandidateId,
      "parcel-authoritative award must retain the winning massing candidate identity",
    );
  });

  test("multiple grandfathered legacy buildings survive when their frontage cells merge into one cadastral parcel", () => {
    const core = new SimulationCore({
      terrain: flatTerrain(8, 6),
      startingFunds: 300_000,
      seed: 13,
    });
    assert.equal(
      core.buildRoad(
        [
          { x: 0, y: 2 },
          { x: 1, y: 2 },
          { x: 2, y: 2 },
          { x: 3, y: 2 },
        ],
        "local",
      ).ok,
      true,
    );
    core.paintZone(
      [
        { x: 1, y: 1 },
        { x: 2, y: 1 },
      ],
      "residential",
    );

    const parcels = core.cadastre.listParcels();
    assert.equal(
      parcels.length,
      1,
      "adjacent compatible frontage cells must merge into one parcel",
    );
    const parcel = parcels[0]!;

    core.buildings.restore([
      {
        id: "building:lot:1,1",
        lotId: "lot:1,1",
        x: 1,
        y: 1,
        zone: "residential",
        definitionId: "residential_cottage",
        status: "occupied",
        constructionStartedTick: 0,
        completionTick: 0,
      },
      {
        id: "building:lot:2,1",
        lotId: "lot:2,1",
        x: 2,
        y: 1,
        zone: "residential",
        definitionId: "residential_cottage",
        status: "occupied",
        constructionStartedTick: 0,
        completionTick: 0,
      },
    ]);
    core.rebuildCadastreFromLegacyState();

    const canonicalBuildings = core.buildings.listV2();
    assert.equal(
      canonicalBuildings.length,
      2,
      "canonical projection must not discard grandfathered structures sharing a parcel",
    );
    assert.equal(
      new Set(canonicalBuildings.map((building) => building.id)).size,
      2,
      "canonical building ids must remain unique",
    );
    assert.ok(
      canonicalBuildings.every(
        (building) =>
          building.parcelIds.length === 1 &&
          building.parcelIds[0] === parcel.id,
      ),
    );
    assert.ok(
      canonicalBuildings.some(
        (building) => building.id === `building:${parcel.id}`,
      ),
      "primary parcel building keeps canonical parcel identity",
    );
  });

  // ---------------------------------------------------------------------------
  // Live Urban Fabric loop: lifecycle, renovation/adaptive reuse, property market,
  // highest-and-best-use, and site assembly driven by the deterministic kernel tick.
  // ---------------------------------------------------------------------------

  function liveUrbanFabricCity(seed: number): SimulationCore {
    const core = new SimulationCore({
      terrain: flatTerrain(40, 24),
      seed,
      startingFunds: 5_000_000,
    });
    assert.equal(
      core.buildRoad(
        Array.from({ length: 40 }, (_, x) => ({ x, y: 12 })),
        "collector",
      ).ok,
      true,
    );
    for (const x of [6, 14, 22, 30]) {
      assert.equal(
        core.buildRoad(
          Array.from({ length: 11 }, (_, index) => ({ x, y: index + 1 })),
          "local",
        ).ok,
        true,
      );
    }
    const zone = (
      kind: ZoneType,
      from: number,
      to: number,
      y: number,
    ): void => {
      core.paintZone(
        Array.from({ length: to - from + 1 }, (_, index) => ({
          x: from + index,
          y,
        })),
        kind,
      );
    };
    zone("residential", 4, 16, 11);
    zone("commercial", 20, 27, 11);
    zone("industrial", 29, 36, 11);
    for (const y of [2, 4, 6, 8]) {
      for (const x of [5, 7, 15, 21]) zone("residential", x, x, y);
      zone("commercial", 13, 13, y);
      zone("industrial", 29, 29, y);
      zone("commercial", 31, 31, y);
    }
    assert.equal(core.placeUtility("power", 5, 13).ok, true);
    assert.equal(core.placeUtility("water", 17, 13).ok, true);
    return core;
  }

  function stepTo(core: SimulationCore, tick: number): void {
    core.step(tick - core.clock.tick);
  }

  function stateDigest(core: SimulationCore): string {
    return digestCanonical(serializeCore(core));
  }

  function assertUrbanFabricInvariants(core: SimulationCore): void {
    const validation = validateCadastralGraph(core.cadastre);
    assert.equal(validation.valid, true, JSON.stringify(validation.errors));
    const canonical = core.buildings.listV2();
    const builtParcels = new Set(
      canonical.flatMap((building) => building.parcelIds),
    );
    for (const building of canonical) {
      assert.ok(
        building.parcelIds.every((parcelId) =>
          core.cadastre.getParcel(parcelId),
        ),
        `${building.id} parcel references must be live`,
      );
      for (const score of [
        building.lifecycle.condition,
        building.lifecycle.structuralCondition,
        building.lifecycle.systemsCondition,
        building.lifecycle.exteriorCondition,
        building.lifecycle.distressScore,
      ]) {
        assert.ok(
          Number.isFinite(score) && score >= 0 && score <= 100,
          `${building.id} lifecycle score out of range`,
        );
      }
      assert.ok(
        building.lifecycle.maintenanceBacklog >= 0 &&
          building.lifecycle.ageTicks >= 0,
      );
      assert.equal(
        building.status === "renovation",
        building.project?.phase === "fit-out",
        `${building.id} renovation status and project phase must agree`,
      );
    }
    for (const holding of core.propertyMarket.snapshot().holdings) {
      assert.ok(
        core.cadastre.getParcel(holding.parcelId),
        `holding ${holding.parcelId} must reference a live parcel`,
      );
      assert.ok(
        Number.isFinite(holding.reservationValue) &&
          holding.reservationValue >= 0,
      );
      if (holding.ownerId === `owner:${holding.parcelId}`)
        assert.ok(
          builtParcels.has(holding.parcelId),
          `synthetic holding ${holding.parcelId} must carry a building`,
        );
    }
    const lastMarketTick = core.urbanFabricLive.lastMarketTick;
    if (lastMarketTick !== null) {
      for (const building of canonical) {
        if (building.yearBuilt >= lastMarketTick) continue;
        for (const parcelId of building.parcelIds)
          assert.ok(
            core.propertyMarket.ownerOf(parcelId) !== undefined,
            `built parcel ${parcelId} must be held after a market pass`,
          );
      }
    }
    assert.equal(core.kernel.diagnosticSnapshot().faulted, false);
  }

  let referenceRun:
    | Readonly<{
        core: SimulationCore;
        digestAt1250: string;
        saveAt1250: unknown;
      }>
    | undefined;
  function referenceLiveRun(): Readonly<{
    core: SimulationCore;
    digestAt1250: string;
    saveAt1250: unknown;
  }> {
    if (!referenceRun) {
      const core = liveUrbanFabricCity(102);
      stepTo(core, 1250);
      const saveAt1250 = structuredClone(serializeCore(core));
      const digestAt1250 = stateDigest(core);
      stepTo(core, 2500);
      referenceRun = Object.freeze({ core, digestAt1250, saveAt1250 });
    }
    return referenceRun;
  }

  test("live kernel tick advances lifecycle, property market, highest-and-best-use, and renovation in a seeded city", () => {
    const core = liveUrbanFabricCity(102);
    stepTo(core, URBAN_FABRIC_MARKET_CADENCE);
    const early = core.buildings
      .listV2()
      .filter((building) => building.status === "occupied");
    assert.ok(early.length > 0, "seeded city must develop canonical buildings");
    assert.ok(
      early.every((building) => building.lifecycle.ageTicks > 0),
      "lifecycle pass must age standing canonical buildings",
    );
    assert.equal(
      core.urbanFabricLive.lastLifecycleTick,
      URBAN_FABRIC_MARKET_CADENCE,
    );
    assert.equal(
      core.urbanFabricLive.lastMarketTick,
      URBAN_FABRIC_MARKET_CADENCE,
    );
    const holdings = core.propertyMarket.snapshot().holdings;
    for (const building of early) {
      for (const parcelId of building.parcelIds) {
        assert.equal(
          core.propertyMarket.ownerOf(parcelId),
          `owner:${parcelId}`,
          "market pass must establish deterministic original-owner holdings",
        );
        assert.ok(
          (core.propertyMarket.reservationValue(parcelId) ?? 0) > 0,
          "holding must be revalued from land and improvement value",
        );
      }
    }
    assert.ok(holdings.length > 0);
    const evaluated = new Set(
      core.urbanFabricLive.highestBestUse.map((result) => result.buildingId),
    );
    assert.ok(
      early.every((building) => evaluated.has(building.id)),
      "every stabilized canonical building receives a highest-and-best-use verdict",
    );
    const agedBefore = new Map(
      early.map((building) => [building.id, building.lifecycle] as const),
    );
    const valuesBefore = new Map(
      holdings.map(
        (holding) => [holding.parcelId, holding.reservationValue] as const,
      ),
    );

    const { core: reference } = referenceLiveRun();
    const later = reference.buildings.listV2();
    for (const building of later) {
      const before = agedBefore.get(building.id);
      if (!before) continue;
      assert.ok(
        building.lifecycle.ageTicks > before.ageTicks,
        `${building.id} keeps aging`,
      );
      assert.ok(
        building.lifecycle.effectiveAge !== before.effectiveAge ||
          building.lifecycle.lastMajorRenovationTick !== undefined,
      );
    }
    assert.ok(
      reference.propertyMarket
        .snapshot()
        .holdings.some(
          (holding) =>
            valuesBefore.has(holding.parcelId) &&
            holding.reservationValue !== valuesBefore.get(holding.parcelId),
        ),
      "annual passes revalue holdings",
    );
    const renovated = later.filter(
      (building) =>
        building.project?.kind === "renovation" ||
        building.project?.kind === "adaptive-reuse",
    );
    assert.ok(
      renovated.length > 0,
      "worn buildings must start renovation or adaptive reuse from the live market pass",
    );
    assert.ok(
      renovated.some(
        (building) =>
          building.project?.phase === "none" && building.project.progress === 1,
      ),
      "renovation projects must complete through the live renovation pass",
    );
    assert.ok(
      reference.urbanFabricLive.highestBestUse.every((result) =>
        result.parcelIds.every((parcelId) =>
          reference.cadastre.getParcel(parcelId),
        ),
      ),
    );
    assert.equal(
      reference.cadastre
        .listLineage()
        .some((event) => event.kind === "assembly"),
      false,
      "the live tick evaluates but never auto-executes site assembly",
    );
  });

  test("live Urban Fabric passes are deterministic across independent runs", () => {
    const { core: reference, digestAt1250 } = referenceLiveRun();
    const twin = liveUrbanFabricCity(102);
    stepTo(twin, 1250);
    assert.equal(stateDigest(twin), digestAt1250);
    stepTo(twin, 2500);
    assert.equal(stateDigest(twin), stateDigest(reference));
    assert.deepEqual(twin.buildings.listV2(), reference.buildings.listV2());
    assert.deepEqual(
      twin.propertyMarket.snapshot(),
      reference.propertyMarket.snapshot(),
    );
  });

  test("save, load, and continue matches uninterrupted live Urban Fabric simulation", () => {
    const { core: reference, saveAt1250 } = referenceLiveRun();
    const restored = hydrateCore(structuredClone(saveAt1250));
    assert.equal(
      restored.urbanFabricLive.lastMarketTick,
      null,
      "live diagnostics are derived and not persisted",
    );
    stepTo(restored, 2500);
    assert.deepEqual(restored.buildings.listV2(), reference.buildings.listV2());
    assert.deepEqual(
      restored.propertyMarket.snapshot(),
      reference.propertyMarket.snapshot(),
    );
    assert.deepEqual(
      restored.cadastre.snapshot(),
      reference.cadastre.snapshot(),
    );
    assert.equal(stateDigest(restored), stateDigest(reference));
  });

  test("a failing Urban Fabric pass rolls back the whole kernel tick including earlier passes", () => {
    const core = liveUrbanFabricCity(17);
    stepTo(core, URBAN_FABRIC_MARKET_CADENCE * 2 - 1);
    const buildingsBefore = core.buildings.listV2();
    const propertyBefore = core.propertyMarket.snapshot();
    assert.ok(buildingsBefore.length > 0);
    core.highestBestUse.evaluate = () => {
      throw new Error("injected highest-and-best-use failure");
    };
    assert.throws(() => core.step(1), /injected highest-and-best-use failure/);
    assert.equal(core.clock.tick, URBAN_FABRIC_MARKET_CADENCE * 2 - 1);
    assert.deepEqual(
      core.buildings.listV2(),
      buildingsBefore,
      "lifecycle aging from the same tick must roll back with the failed market pass",
    );
    assert.deepEqual(core.propertyMarket.snapshot(), propertyBefore);
    assert.equal(core.kernel.diagnosticSnapshot().faulted, true);
  });

  test("demolishing the last canonical building releases its synthetic holding so the parcel is not left protected", () => {
    const core = liveUrbanFabricCity(102);
    stepTo(core, URBAN_FABRIC_MARKET_CADENCE);
    const canonical = core.buildings.listV2();
    const parcelLoad = (parcelId: string): number =>
      canonical.filter((building) => building.parcelIds.includes(parcelId))
        .length;
    const target = core.buildings
      .list()
      .filter((building) => building.status === "occupied")
      .map((building) => ({
        building,
        parcel: core.buildings.getV2At(building.x, building.y)?.parcelIds,
      }))
      .map(({ building, parcel }) => ({
        building,
        parcel:
          parcel?.length === 1 && parcelLoad(parcel[0]!) === 1
            ? parcel[0]
            : undefined,
      }))
      .find((entry) => entry.parcel !== undefined);
    assert.ok(
      target?.parcel,
      "fixture needs a parcel carrying exactly one canonical building",
    );
    assert.equal(
      core.propertyMarket.ownerOf(target.parcel),
      `owner:${target.parcel}`,
    );
    assert.equal(
      core.bulldozeAt(target.building.x, target.building.y).ok,
      true,
    );
    assert.equal(core.propertyMarket.ownerOf(target.parcel), undefined);
    assertUrbanFabricInvariants(core);
  });

  test("site assembly candidates use live envelope economics and execute atomically through the cadastral mutation boundary", () => {
    const core = new SimulationCore({
      terrain: flatTerrain(40, 24),
      seed: 5,
      startingFunds: 5_000_000,
    });
    assert.equal(
      core.buildRoad(
        Array.from({ length: 40 }, (_, x) => ({ x, y: 12 })),
        "collector",
      ).ok,
      true,
    );
    assert.equal(
      core.paintZone(
        Array.from({ length: 6 }, (_, index) => ({ x: 4 + index, y: 11 })),
        "residential",
      ).painted,
      6,
    );
    const [parcel] = core.cadastre.listParcels();
    assert.ok(parcel);
    const split = core.cadastralMutations.splitParcel(parcel.id, [
      { x: 140, y: 220 },
      { x: 140, y: 240 },
    ]);
    assert.equal(split.committed, true, split.rejectionReasons.join(","));
    const [west, east] = split.resultingParcelIds;
    assert.ok(west && east);
    core.propertyMarket.registerHolding({
      parcelId: west,
      ownerId: "owner:assembler",
      reservationValue: 20_000,
    });
    core.propertyMarket.registerHolding({
      parcelId: east,
      ownerId: "owner:neighbor",
      reservationValue: 20_000,
    });

    const candidates = core.siteAssemblyCandidates(west);
    assert.equal(candidates.length, 1);
    const candidate = candidates[0]!;
    assert.deepEqual(candidate.parcelIds, [west, east].sort());
    assert.ok(
      candidate.assembledHbuValue > candidate.independentHbuValue,
      "removing the shared side setback must enlarge the assembled envelope",
    );
    assert.ok(candidate.netAssemblyUplift > 0);
    assert.ok(
      candidate.transactionCosts > 0,
      "acquiring a differently owned neighbor carries transaction friction",
    );

    const result = core.executeSiteAssembly(candidate);
    assert.equal(result.committed, true, result.rejectionReasons.join(","));
    const assembled = result.mutation?.resultingParcelIds[0];
    assert.ok(assembled);
    assert.equal(core.propertyMarket.ownerOf(assembled), "owner:assembler");
    const [transaction] = core.propertyMarket.listTransactions();
    assert.equal(transaction?.purpose, "assembly");
    assert.deepEqual(transaction?.parcelIds, [east]);
    assert.equal(transaction?.sellerId, "owner:neighbor");
    assert.ok(
      core.cadastre
        .listLineage()
        .some(
          (event) =>
            event.kind === "assembly" &&
            event.resultingParcelIds.includes(assembled),
        ),
    );
    assert.equal(validateCadastralGraph(core.cadastre).valid, true);
    const roundTrip = hydrateCore(structuredClone(serializeCore(core)));
    assert.deepEqual(
      roundTrip.propertyMarket.snapshot(),
      core.propertyMarket.snapshot(),
    );
  });

  test("a rejected site assembly leaves property and cadastral state untouched", () => {
    const core = new SimulationCore({
      terrain: flatTerrain(40, 24),
      seed: 5,
      startingFunds: 5_000_000,
    });
    assert.equal(
      core.buildRoad(
        Array.from({ length: 40 }, (_, x) => ({ x, y: 12 })),
        "collector",
      ).ok,
      true,
    );
    assert.equal(
      core.paintZone(
        Array.from({ length: 6 }, (_, index) => ({ x: 4 + index, y: 11 })),
        "residential",
      ).painted,
      6,
    );
    const [parcel] = core.cadastre.listParcels();
    const split = core.cadastralMutations.splitParcel(parcel!.id, [
      { x: 140, y: 220 },
      { x: 140, y: 240 },
    ]);
    const [west, east] = split.resultingParcelIds;
    core.propertyMarket.registerHolding({
      parcelId: west!,
      ownerId: "owner:assembler",
      reservationValue: 20_000,
    });
    core.propertyMarket.registerHolding({
      parcelId: east!,
      ownerId: "owner:neighbor",
      reservationValue: 20_000,
    });
    const candidate = core.siteAssemblyCandidates(west!)[0]!;
    const easement = core.cadastralMutations.createEasement(
      [east!],
      "utility",
      [
        { x: 150, y: 220 },
        { x: 150, y: 240 },
      ],
    );
    assert.equal(easement.committed, true, easement.rejectionReasons.join(","));
    const propertyBefore = core.propertyMarket.snapshot();
    const cadastreBefore = core.cadastre.snapshot();

    const result = core.executeSiteAssembly(candidate);
    assert.equal(result.committed, false);
    assert.deepEqual(
      core.propertyMarket.snapshot(),
      propertyBefore,
      "acquisition transactions must be undone when the assembly mutation is rejected",
    );
    assert.deepEqual(core.cadastre.snapshot(), cadastreBefore);
  });

  test("long-horizon live Urban Fabric soak preserves cadastral, canonical, and property invariants", () => {
    const core = liveUrbanFabricCity(29);
    for (
      let tick = URBAN_FABRIC_LIFECYCLE_CADENCE * 5;
      tick <= 4000;
      tick += URBAN_FABRIC_LIFECYCLE_CADENCE * 5
    ) {
      stepTo(core, tick);
      assertUrbanFabricInvariants(core);
    }
    assert.equal(core.clock.tick, 4000);
    assert.ok(
      core.buildings
        .listV2()
        .some((building) => building.lifecycle.ageTicks >= 2500),
    );
    const restored = hydrateCore(structuredClone(serializeCore(core)));
    assert.deepEqual(restored.buildings.listV2(), core.buildings.listV2());
    assert.deepEqual(
      restored.propertyMarket.snapshot(),
      core.propertyMarket.snapshot(),
    );
  });
});

describe("urban-fabric-runtime-mutations", () => {
  function buildSplitFixture(): Readonly<{
    core: SimulationCore;
    service: CadastralRuntimeMutationService;
    sourceParcelId: string;
  }> {
    const core = new SimulationCore({
      terrain: flatTerrain(8, 6),
      startingFunds: 300_000,
      seed: 37,
    });
    assert.equal(
      core.buildRoad(
        [
          { x: 0, y: 2 },
          { x: 1, y: 2 },
          { x: 2, y: 2 },
          { x: 3, y: 2 },
          { x: 4, y: 2 },
        ],
        "local",
      ).ok,
      true,
    );
    core.paintZone(
      [
        { x: 1, y: 1 },
        { x: 2, y: 1 },
        { x: 3, y: 1 },
      ],
      "residential",
    );
    core.buildings.restore([
      {
        id: "building:lot:1,1",
        lotId: "lot:1,1",
        x: 1,
        y: 1,
        zone: "residential",
        definitionId: "residential_cottage",
        status: "occupied",
        constructionStartedTick: 0,
        completionTick: 0,
      },
    ]);
    core.rebuildCadastreFromLegacyState();

    const building = core.buildings.listV2()[0];
    assert.ok(building, "fixture must materialize one canonical building");
    assert.equal(building.parcelIds.length, 1);
    const sourceParcelId = building.parcelIds[0]!;
    core.zoning.assignParcel(sourceParcelId, "R2");
    assert.ok(
      core.zoning.getParcelAssignment(sourceParcelId),
      "fixture parcel must have canonical zoning",
    );

    core.propertyMarket.restore({
      holdings: [
        {
          parcelId: sourceParcelId,
          ownerId: "owner:test",
          reservationValue: 300_000,
        },
      ],
      transactions: [],
      nextTransactionId: 1,
    });

    return Object.freeze({
      core,
      sourceParcelId,
      service: new CadastralRuntimeMutationService({
        cadastre: core.cadastre,
        buildings: core.buildings,
        zoning: core.zoning,
        propertyMarket: core.propertyMarket,
        lots: core.lots,
        legacyZoneResolver: () => "residential",
      }),
    });
  }

  function verticalCutAt(
    core: SimulationCore,
    parcelId: string,
    x: number,
  ): readonly WorldPoint[] {
    const polygon = core.cadastre.parcelPolygon(parcelId);
    const ys = polygon.map((point) => point.y);
    return Object.freeze([
      Object.freeze({ x, y: Math.min(...ys) }),
      Object.freeze({ x, y: Math.max(...ys) }),
    ]);
  }

  function splitSafely(
    fixture: ReturnType<typeof buildSplitFixture>,
  ): readonly string[] {
    const { core, service, sourceParcelId } = fixture;
    const building = core.buildings.listV2()[0]!;
    const parcelPolygon = core.cadastre.parcelPolygon(sourceParcelId);
    const buildingMaxX = Math.max(
      ...building.footprint.map((point) => point.x),
    );
    const parcelMaxX = Math.max(...parcelPolygon.map((point) => point.x));
    assert.ok(
      parcelMaxX - buildingMaxX > 0.2,
      "fixture must leave a safe split corridor beside the building",
    );
    const safeX = buildingMaxX + (parcelMaxX - buildingMaxX) / 2;
    const split = service.splitParcel(
      sourceParcelId,
      verticalCutAt(core, sourceParcelId, safeX),
    );
    assert.equal(
      split.committed,
      true,
      `fixture split failed: ${split.rejectionReasons.join(",")}`,
    );
    assert.equal(split.resultingParcelIds.length, 2);
    return Object.freeze(
      [...split.resultingParcelIds].sort((left, right) =>
        left.localeCompare(right),
      ),
    );
  }

  function verticalStrip(
    core: SimulationCore,
    parcelId: string,
    minX: number,
    maxX: number,
  ): readonly WorldPoint[] {
    const polygon = core.cadastre.parcelPolygon(parcelId);
    const ys = polygon.map((point) => point.y);
    const minY = Math.min(...ys);
    const maxY = Math.max(...ys);
    return Object.freeze([
      Object.freeze({ x: minX, y: minY }),
      Object.freeze({ x: maxX, y: minY }),
      Object.freeze({ x: maxX, y: maxY }),
      Object.freeze({ x: minX, y: maxY }),
    ]);
  }

  function snapshots(core: SimulationCore): Readonly<{
    cadastre: ReturnType<SimulationCore["cadastre"]["snapshot"]>;
    buildings: ReturnType<SimulationCore["buildings"]["listV2"]>;
    zoning: ReturnType<SimulationCore["zoning"]["listParcelAssignments"]>;
    propertyMarket: ReturnType<SimulationCore["propertyMarket"]["snapshot"]>;
    lots: ReturnType<SimulationCore["lots"]["list"]>;
  }> {
    return Object.freeze({
      cadastre: core.cadastre.snapshot(),
      buildings: core.buildings.listV2(),
      zoning: core.zoning.listParcelAssignments(),
      propertyMarket: core.propertyMarket.snapshot(),
      lots: core.lots.list(),
    });
  }

  test("property history may reference a retired parcel when cadastral lineage recognizes it", () => {
    const market = new PropertyMarketSystem();
    const snapshot = {
      holdings: [
        {
          parcelId: "parcel:child",
          ownerId: "owner:b",
          reservationValue: 120_000,
        },
      ],
      transactions: [
        {
          id: "property:tx:1",
          tick: 3,
          parcelIds: ["parcel:parent"],
          buyerId: "owner:b",
          sellerId: "owner:a",
          purpose: "sale" as const,
          price: 120_000,
          landValue: 80_000,
          improvementValue: 40_000,
        },
      ],
      nextTransactionId: 2,
    } as const;

    assert.throws(() => market.restore(snapshot), /missing holding/);
    market.restore(snapshot, {
      isHistoricalParcelId: (id) => id === "parcel:parent",
    });
    assert.deepEqual(market.snapshot(), snapshot);
  });

  test("runtime split preserves canonical building identity while rewriting live parcel references atomically", () => {
    const { core, service, sourceParcelId } = buildSplitFixture();
    const beforeBuilding = core.buildings.listV2()[0]!;
    const parcelPolygon = core.cadastre.parcelPolygon(sourceParcelId);
    const buildingMaxX = Math.max(
      ...beforeBuilding.footprint.map((point) => point.x),
    );
    const parcelMaxX = Math.max(...parcelPolygon.map((point) => point.x));
    assert.ok(
      parcelMaxX - buildingMaxX > 0.2,
      "fixture must leave a safe split corridor beside the building",
    );
    const safeX = buildingMaxX + (parcelMaxX - buildingMaxX) / 2;

    const result = service.splitParcel(
      sourceParcelId,
      verticalCutAt(core, sourceParcelId, safeX),
    );

    assert.equal(result.committed, true);
    assert.deepEqual(result.retiredParcelIds, [sourceParcelId]);
    assert.equal(result.resultingParcelIds.length, 2);
    assert.equal(core.cadastre.getParcel(sourceParcelId), undefined);

    const afterBuilding = core.buildings.getV2ById(beforeBuilding.id);
    assert.ok(afterBuilding);
    assert.equal(afterBuilding.id, beforeBuilding.id);
    assert.deepEqual(afterBuilding.lifecycle, beforeBuilding.lifecycle);
    assert.equal(afterBuilding.parcelIds.length, 1);
    assert.ok(
      afterBuilding.parcelIds.every((id) => core.cadastre.getParcel(id)),
    );

    const childAssignments = core.zoning
      .listParcelAssignments()
      .filter((assignment) =>
        result.resultingParcelIds.includes(assignment.parcelId),
      );
    assert.equal(childAssignments.length, 2);
    assert.ok(
      childAssignments.every((assignment) => assignment.districtId === "R2"),
    );

    const property = core.propertyMarket.snapshot();
    assert.deepEqual(
      property.holdings.map((holding) => holding.parcelId),
      [...result.resultingParcelIds].sort(),
    );
    assert.ok(
      property.holdings.every((holding) => holding.ownerId === "owner:test"),
    );
    assert.equal(
      property.holdings.reduce(
        (sum, holding) => sum + holding.reservationValue,
        0,
      ),
      300_000,
    );
    assert.deepEqual(property.transactions, []);
  });

  test("runtime split crossing a canonical building rejects without mutating any dependent domain", () => {
    const { core, service, sourceParcelId } = buildSplitFixture();
    const building = core.buildings.listV2()[0]!;
    const buildingXs = building.footprint.map((point) => point.x);
    const crossingX = (Math.min(...buildingXs) + Math.max(...buildingXs)) / 2;
    const before = snapshots(core);

    const result = service.splitParcel(
      sourceParcelId,
      verticalCutAt(core, sourceParcelId, crossingX),
    );

    assert.equal(result.committed, false);
    assert.ok(result.rejectionReasons.includes("building-crosses-split"));
    assert.deepEqual(snapshots(core), before);
  });

  test("runtime assembly rewrites canonical building zoning property and compatibility state atomically", () => {
    const fixture = buildSplitFixture();
    const childParcelIds = splitSafely(fixture);
    const { core, service } = fixture;
    const beforeBuilding = core.buildings.listV2()[0]!;

    const result = service.assembleParcels(childParcelIds);

    assert.equal(result.committed, true);
    assert.deepEqual(result.retiredParcelIds, childParcelIds);
    assert.equal(result.resultingParcelIds.length, 1);
    const assembledId = result.resultingParcelIds[0]!;
    assert.ok(core.cadastre.getParcel(assembledId));
    assert.ok(
      childParcelIds.every((id) => core.cadastre.getParcel(id) === undefined),
    );

    const afterBuilding = core.buildings.getV2ById(beforeBuilding.id);
    assert.ok(afterBuilding);
    assert.equal(afterBuilding.id, beforeBuilding.id);
    assert.deepEqual(afterBuilding.lifecycle, beforeBuilding.lifecycle);
    assert.deepEqual(afterBuilding.parcelIds, [assembledId]);

    assert.deepEqual(core.zoning.getParcelAssignment(assembledId), {
      parcelId: assembledId,
      districtId: "R2",
      overlayIds: [],
    });
    assert.equal(core.propertyMarket.ownerOf(assembledId), "owner:test");
    const holding = core.propertyMarket
      .snapshot()
      .holdings.find((candidate) => candidate.parcelId === assembledId);
    assert.ok(holding);
    assert.equal(holding.reservationValue, 300_000);
    assert.ok(core.lots.list().length > 0);
  });

  test("runtime assembly rejects conflicting property owners without mutating any dependent domain", () => {
    const fixture = buildSplitFixture();
    const childParcelIds = splitSafely(fixture);
    const { core, service } = fixture;
    const property = core.propertyMarket.snapshot();
    core.propertyMarket.restore({
      ...property,
      holdings: property.holdings.map((holding, index) => ({
        ...holding,
        ownerId: index === 0 ? "owner:a" : "owner:b",
      })),
    });
    const before = snapshots(core);

    const result = service.assembleParcels(childParcelIds);

    assert.equal(result.committed, false);
    assert.ok(result.rejectionReasons.includes("conflicting-property-owners"));
    assert.deepEqual(snapshots(core), before);
  });

  test("runtime assembly rejects conflicting explicit zoning assignments without mutating any dependent domain", () => {
    const fixture = buildSplitFixture();
    const childParcelIds = splitSafely(fixture);
    const { core, service } = fixture;
    core.zoning.assignParcel(childParcelIds[1]!, "R5");
    const before = snapshots(core);

    const result = service.assembleParcels(childParcelIds);

    assert.equal(result.committed, false);
    assert.ok(
      result.rejectionReasons.includes("conflicting-zoning-assignments"),
    );
    assert.deepEqual(snapshots(core), before);
  });

  test("runtime right-of-way dedication transfers live references to the residual parcel and scales land value", () => {
    const { core, service, sourceParcelId } = buildSplitFixture();
    const source = core.cadastre.getParcel(sourceParcelId)!;
    const building = core.buildings.listV2()[0]!;
    const parcelXs = core.cadastre
      .parcelPolygon(sourceParcelId)
      .map((point) => point.x);
    const parcelMaxX = Math.max(...parcelXs);
    const buildingMaxX = Math.max(
      ...building.footprint.map((point) => point.x),
    );
    assert.ok(
      parcelMaxX - buildingMaxX > 0.2,
      "fixture must leave a dedication corridor beside the building",
    );
    const corridorMinX = buildingMaxX + (parcelMaxX - buildingMaxX) / 2;

    const result = service.dedicateRightOfWay(
      sourceParcelId,
      verticalStrip(core, sourceParcelId, corridorMinX, parcelMaxX),
    );

    assert.equal(result.committed, true);
    assert.deepEqual(result.retiredParcelIds, [sourceParcelId]);
    assert.equal(result.resultingParcelIds.length, 1);
    const residualId = result.resultingParcelIds[0]!;
    const residual = core.cadastre.getParcel(residualId);
    assert.ok(residual);
    assert.equal(core.cadastre.getParcel(sourceParcelId), undefined);

    const afterBuilding = core.buildings.getV2ById(building.id);
    assert.ok(afterBuilding);
    assert.equal(afterBuilding.id, building.id);
    assert.deepEqual(afterBuilding.lifecycle, building.lifecycle);
    assert.deepEqual(afterBuilding.parcelIds, [residualId]);
    assert.deepEqual(core.zoning.getParcelAssignment(residualId), {
      parcelId: residualId,
      districtId: "R2",
      overlayIds: [],
    });

    const holding = core.propertyMarket
      .snapshot()
      .holdings.find((candidate) => candidate.parcelId === residualId);
    assert.ok(holding);
    const expectedValue =
      Math.round(300_000 * (residual.areaM2 / source.areaM2) * 100) / 100;
    assert.equal(holding.ownerId, "owner:test");
    assert.equal(holding.reservationValue, expectedValue);
    assert.ok(core.lots.list().length > 0);
  });

  test("runtime right-of-way dedication crossing the active building rejects without dependent mutation", () => {
    const { core, service, sourceParcelId } = buildSplitFixture();
    const building = core.buildings.listV2()[0]!;
    const parcelXs = core.cadastre
      .parcelPolygon(sourceParcelId)
      .map((point) => point.x);
    const parcelMinX = Math.min(...parcelXs);
    const buildingXs = building.footprint.map((point) => point.x);
    const crossingX = (Math.min(...buildingXs) + Math.max(...buildingXs)) / 2;
    const before = snapshots(core);

    const result = service.dedicateRightOfWay(
      sourceParcelId,
      verticalStrip(core, sourceParcelId, parcelMinX, crossingX),
    );

    assert.equal(result.committed, false);
    assert.ok(
      result.rejectionReasons.includes("building-outside-resulting-parcel"),
    );
    assert.deepEqual(snapshots(core), before);
  });

  test("runtime easement create and remove mutate only cadastral legal state", () => {
    const { core, service, sourceParcelId } = buildSplitFixture();
    const building = core.buildings.listV2()[0]!;
    const polygon = core.cadastre.parcelPolygon(sourceParcelId);
    const xs = polygon.map((point) => point.x);
    const ys = polygon.map((point) => point.y);
    const parcelMaxX = Math.max(...xs);
    const buildingMaxX = Math.max(
      ...building.footprint.map((point) => point.x),
    );
    const easementX = buildingMaxX + (parcelMaxX - buildingMaxX) / 2;
    const minY = Math.min(...ys);
    const maxY = Math.max(...ys);
    const geometry = Object.freeze([
      Object.freeze({ x: easementX, y: minY + (maxY - minY) * 0.25 }),
      Object.freeze({ x: easementX, y: minY + (maxY - minY) * 0.75 }),
    ]);
    const before = snapshots(core);

    const created = service.createEasement(
      [sourceParcelId],
      "utility",
      geometry,
    );

    assert.equal(created.committed, true);
    const easements = core.cadastre.listEasements();
    assert.equal(easements.length, 1);
    assert.deepEqual(core.buildings.listV2(), before.buildings);
    assert.deepEqual(core.zoning.listParcelAssignments(), before.zoning);
    assert.deepEqual(core.propertyMarket.snapshot(), before.propertyMarket);
    assert.deepEqual(core.lots.list(), before.lots);

    const removed = service.removeEasement(easements[0]!.id);

    assert.equal(removed.committed, true);
    assert.deepEqual(core.cadastre.snapshot(), before.cadastre);
    assert.deepEqual(core.buildings.listV2(), before.buildings);
    assert.deepEqual(core.zoning.listParcelAssignments(), before.zoning);
    assert.deepEqual(core.propertyMarket.snapshot(), before.propertyMarket);
    assert.deepEqual(core.lots.list(), before.lots);
  });

  test("SimulationCore exposes safe cadastral mutations and preserves canonical building identity through continuation", () => {
    const { core, sourceParcelId } = buildSplitFixture();
    const buildingBefore = core.buildings.listV2()[0]!;
    const lifecycleBefore = structuredClone(buildingBefore.lifecycle);
    const entitlementBefore = structuredClone(buildingBefore.entitlement);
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

    const result = core.cadastralMutations.splitParcel(
      sourceParcelId,
      verticalCutAt(core, sourceParcelId, safeX),
    );

    assert.equal(result.committed, true);
    core.step(10);

    const buildingAfter = core.buildings.getV2ById(buildingBefore.id);
    assert.ok(buildingAfter);
    assert.equal(buildingAfter.id, buildingBefore.id);
    assert.deepEqual(buildingAfter.lifecycle, lifecycleBefore);
    assert.equal(buildingAfter.yearBuilt, buildingBefore.yearBuilt);
    assert.deepEqual(buildingAfter.entitlement, entitlementBefore);
    assert.ok(
      buildingAfter.parcelIds.every((id) => core.cadastre.getParcel(id)),
    );
  });

  test("identical runtime cadastral mutation sequences are deterministic across twin cores", () => {
    const first = buildSplitFixture();
    const second = buildSplitFixture();

    const splitRequest = (
      fixture: ReturnType<typeof buildSplitFixture>,
    ): readonly WorldPoint[] => {
      const building = fixture.core.buildings.listV2()[0]!;
      const parcelPolygon = fixture.core.cadastre.parcelPolygon(
        fixture.sourceParcelId,
      );
      const buildingMaxX = Math.max(
        ...building.footprint.map((point) => point.x),
      );
      const parcelMaxX = Math.max(...parcelPolygon.map((point) => point.x));
      const safeX = buildingMaxX + (parcelMaxX - buildingMaxX) / 2;
      return verticalCutAt(fixture.core, fixture.sourceParcelId, safeX);
    };

    const firstSplit = first.service.splitParcel(
      first.sourceParcelId,
      splitRequest(first),
    );
    const secondSplit = second.service.splitParcel(
      second.sourceParcelId,
      splitRequest(second),
    );
    assert.deepEqual(firstSplit, secondSplit);

    const firstAssembly = first.service.assembleParcels(
      firstSplit.resultingParcelIds,
    );
    const secondAssembly = second.service.assembleParcels(
      secondSplit.resultingParcelIds,
    );
    assert.deepEqual(firstAssembly, secondAssembly);
    assert.deepEqual(snapshots(first.core), snapshots(second.core));
  });

  test("runtime commit fault rolls back every dependent domain byte-for-byte", () => {
    const { core, sourceParcelId } = buildSplitFixture();
    const before = snapshots(core);
    const service = new CadastralRuntimeMutationService({
      cadastre: core.cadastre,
      buildings: core.buildings,
      zoning: core.zoning,
      propertyMarket: core.propertyMarket,
      lots: core.lots,
      legacyZoneResolver: () => "residential",
      commitFaultInjector: (stage) => {
        if (stage === "property")
          throw new Error("forced property-stage failure");
      },
    });
    const building = core.buildings.listV2()[0]!;
    const parcelPolygon = core.cadastre.parcelPolygon(sourceParcelId);
    const buildingMaxX = Math.max(
      ...building.footprint.map((point) => point.x),
    );
    const parcelMaxX = Math.max(...parcelPolygon.map((point) => point.x));
    const safeX = buildingMaxX + (parcelMaxX - buildingMaxX) / 2;

    const result = service.splitParcel(
      sourceParcelId,
      verticalCutAt(core, sourceParcelId, safeX),
    );

    assert.equal(result.committed, false);
    assert.ok(result.rejectionReasons.includes("runtime-commit-rollback"));
    assert.deepEqual(snapshots(core), before);
  });
});
