import * as terrainImport from "../src/world/generation/ScenarioWorldDefinition.ts";
import test from "node:test";
import assert from "node:assert/strict";
import { SimulationCore } from "../src/simulation/core/SimulationCore.ts";
import { RandomStreamRegistry } from "../src/simulation/kernel/RandomStreamRegistry.ts";
import {
  hydrateCore,
  serializeCore,
  serializeCoreV7,
} from "../src/save/save.ts";
import { roadCommands } from "../src/rendering/passes/GroundRenderPass.ts";
import { inspectCell } from "../src/ui/Inspector.ts";
import { collectClimateScenarioPreview } from "../src/ui/Hud.ts";
import { LegacySimulationCore } from "../src/simulation/core/LegacySimulationCore.ts";
import { transportationWeatherWetness } from "../src/simulation/transportation/TransportNetworkStore.ts";
import type { Building } from "../src/simulation/buildings/BuildingSystem.ts";
import {
  buildingCoolingPowerDemand,
  WaterSupplySystem,
} from "../src/simulation/utilities/UtilitySystem.ts";
import { HydrologyModel } from "../src/world/hydrology/HydrologyModel.ts";
import { WorldFoundation } from "../src/world/foundation/WorldFoundation.ts";
import type { TerrainSculptRequest } from "../src/world/foundation/WorldFoundation.ts";
import { resolveWorldGenerationConfig } from "../src/world/generation/WorldGenerationConfig.ts";
import {
  TerrainGrid,
  type TerrainCell,
} from "../src/world/terrain/TerrainGrid.ts";

function flatTerrain(width = 8, height = 6): TerrainGrid {
  const cells: TerrainCell[] = Array.from({ length: width * height }, () => ({
    elevation: 0.5,
    water: false,
    buildable: true,
    biome: "grass",
  }));
  return new TerrainGrid(width, height, cells);
}

function sculpt(core: SimulationCore, request: TerrainSculptRequest) {
  const quote = core.quoteTerrainSculpt(request);
  return core.sculptTerrain(request, {
    revision: quote.revision,
    cost: quote.cost,
  });
}

test("WLD-01 quotes literal earthwork volumes and charges only a committed edit", () => {
  const core = new SimulationCore({
    terrain: flatTerrain(),
    seed: 7,
    startingFunds: 100_000,
  });
  const physical = core.world.terrain;
  const hydrology = core.world.hydrology;
  const facade = core.terrain;
  const raise = {
    x: 3,
    y: 3,
    radius: 0,
    operation: "raise",
    amountMeters: 1,
  } as const;
  const before = serializeCore(core);
  const quote = core.quoteTerrainSculpt(raise);
  assert.equal(quote.ok, true);
  assert.equal(quote.fillVolumeM3, 900);
  assert.equal(quote.cutVolumeM3, 0);
  assert.equal(quote.cost, 3700);
  assert.deepEqual(serializeCore(core), before, "quotes are read-only");
  assert.equal(
    core.sculptTerrain(raise, { revision: quote.revision, cost: quote.cost })
      .ok,
    true,
  );
  assert.equal(core.treasury.balance, 96_300);
  assert.equal(core.world.terrainSampleAt(3, 3).elevationMeters, 51);
  assert.equal(core.world.terrainSampleAt(3, 3).soilDepthMeters, 3);
  assert.equal(core.world.terrainSampleAt(3, 3).groundwaterDepthMeters, 6);
  assert.equal(core.world.terrainSampleAt(3, 3).bedrockDepthMeters, 9);
  assert.equal(core.terrain.get(3, 3).elevation, 0.51);
  assert.equal(core.world.terrain, physical);
  assert.equal(core.world.hydrology, hydrology);
  assert.equal(core.terrain, facade);
  const lower = { ...raise, operation: "lower" } as const;
  assert.equal(core.quoteTerrainSculpt(lower).cost, 1900);
  assert.equal(sculpt(core, lower).ok, true);
  assert.equal(core.treasury.balance, 94_400);
  assert.equal(core.world.terrainSampleAt(3, 3).elevationMeters, 50);
  assert.equal(core.world.terrainEditRevision, 2);
});

test("WLD-01 rejects invalid, stale, no-op and unaffordable edits atomically", () => {
  const core = new SimulationCore({
    terrain: flatTerrain(),
    seed: 8,
    startingFunds: 100_000,
  });
  const request = {
    x: 3,
    y: 3,
    radius: 0,
    operation: "raise",
    amountMeters: 1,
  } as const;
  const before = serializeCore(core);
  for (const bad of [
    { ...request, amountMeters: NaN },
    { ...request, amountMeters: 0 },
    { ...request, amountMeters: 11 },
    { ...request, radius: 4 },
    { ...request, x: -1 },
    { ...request, y: 1.5 },
    { x: 3, y: 3, radius: 1, operation: "level" } as const,
  ]) {
    assert.equal(sculpt(core, bad).ok, false);
    assert.deepEqual(serializeCore(core), before);
  }
  assert.equal(
    core.sculptTerrain(request, { revision: 99, cost: 3700 }).ok,
    false,
  );
  assert.equal(core.sculptTerrain(request, { revision: 0, cost: 1 }).ok, false);
  assert.deepEqual(serializeCore(core), before);
  const poor = new SimulationCore({
    terrain: flatTerrain(),
    seed: 8,
    startingFunds: 0,
  });
  const poorBefore = serializeCore(poor);
  assert.equal(sculpt(poor, request).ok, false);
  assert.deepEqual(serializeCore(poor), poorBefore);
});

test("WLD-01 clips edge brushes, levels to the center, and rejects excavation below soil", () => {
  const core = new SimulationCore({
    terrain: flatTerrain(),
    seed: 9,
    startingFunds: 100_000,
  });
  assert.equal(
    sculpt(core, { x: 0, y: 0, radius: 1, operation: "raise", amountMeters: 1 })
      .ok,
    true,
  );
  assert.equal(core.world.terrainSampleAt(0, 0).elevationMeters, 51);
  assert.equal(core.world.terrainSampleAt(1, 1).elevationMeters, 51);
  assert.equal(core.world.terrainSampleAt(2, 1).elevationMeters, 50);
  assert.equal(
    sculpt(core, { x: 2, y: 2, radius: 1, operation: "level" }).ok,
    true,
  );
  assert.equal(core.world.terrainSampleAt(1, 1).elevationMeters, 50);
  const before = serializeCore(core);
  assert.equal(
    sculpt(core, { x: 5, y: 3, radius: 0, operation: "lower", amountMeters: 3 })
      .ok,
    false,
  );
  assert.deepEqual(serializeCore(core), before);
});

test("WLD-01 preserves infrastructure and rolls back a failed compatibility publication", () => {
  const core = new SimulationCore({
    terrain: flatTerrain(),
    seed: 10,
    startingFunds: 100_000,
  });
  assert.equal(core.buildRoad([{ x: 4, y: 3 }], "local").ok, true);
  const request = {
    x: 3,
    y: 3,
    radius: 0,
    operation: "raise",
    amountMeters: 1,
  } as const;
  const protectedBefore = serializeCore(core);
  assert.equal(sculpt(core, request).ok, false);
  assert.deepEqual(serializeCore(core), protectedBefore);
  const empty = new SimulationCore({
    terrain: flatTerrain(),
    seed: 10,
    startingFunds: 100_000,
  });
  const before = serializeCore(empty);
  const token = empty.world.hydrology.stateIdentity;
  const original = empty.terrain.replaceStateFrom;
  empty.terrain.replaceStateFrom = () => {
    throw new Error("injected projection failure");
  };
  assert.throws(() => sculpt(empty, request), /injected projection failure/);
  empty.terrain.replaceStateFrom = original;
  assert.deepEqual(serializeCore(empty), before);
  assert.equal(empty.world.terrainEditRevision, 0);
  assert.equal(empty.world.hydrology.stateIdentity, token);
});

test("WLD-01 kernel rollback restores a sculpt command and its revision", () => {
  const core = new SimulationCore({
    terrain: flatTerrain(),
    seed: 11,
    startingFunds: 100_000,
  });
  const before = serializeCore(core);
  core.kernel.commands.registerHandler("SculptProbe", () => {
    assert.equal(
      sculpt(core, {
        x: 3,
        y: 3,
        radius: 0,
        operation: "raise",
        amountMeters: 1,
      }).ok,
      true,
    );
  });
  core.kernel.commands.enqueue({ type: "SculptProbe", payload: null }, 1);
  core.kernel.invariants.register({
    id: "zz-sculpt-fault",
    cadence: { every: 1 },
    check: () => {
      throw new Error("injected tick failure");
    },
  });
  assert.throws(() => core.step(1), /injected tick failure/);
  assert.deepEqual(serializeCore(core), before);
  assert.equal(core.world.terrainEditRevision, 0);
});

test("WLD-01 water intakes follow hydrology replacement and rollback", () => {
  const core = new SimulationCore({ terrain: flatTerrain(3, 3), seed: 12 });
  const hydrology = core.world.hydrology;
  const supply = new WaterSupplySystem(core.roads, core.utilities, {
    terrain: core.world.terrain,
    hydrology,
  });
  assert.equal(supply.intakeAt(0, 1), null);
  const checkpoint = hydrology.captureCheckpoint();
  const snapshot = hydrology.snapshotAuthoritative();
  const changed = HydrologyModel.restore({
    ...snapshot,
    channels: [
      {
        id: "channel:probe",
        fromIndex: 4,
        toIndex: 1,
        accumulation: 1,
        capacityVolumeM3: 1,
      },
    ],
  });
  hydrology.replaceStateFrom(changed);
  assert.equal(supply.intakeAt(0, 1)?.kind, "channel");
  hydrology.restoreCheckpoint(checkpoint);
  assert.equal(supply.intakeAt(0, 1), null);
});

test("WLD-01 generated edits reproduce drainage, preserve storm history and conserve the next storm", () => {
  const a = new SimulationCore({
    width: 16,
    height: 10,
    seed: 42,
    startingFunds: 1_000_000,
  });
  const b = new SimulationCore({
    width: 16,
    height: 10,
    seed: 42,
    startingFunds: 1_000_000,
  });
  const beforeStorm = { id: "before", rainfallMm: 40, durationHours: 2 };
  a.runDesignStorm(beforeStorm);
  b.runDesignStorm(beforeStorm);
  const history = a.world.snapshotAuthoritative().lastFloodResult;
  const cell = a.world.terrain
    .snapshotAuthoritative()
    .samples.findIndex((sample) => sample.surfaceWater === "none");
  assert.ok(cell >= 0);
  const request = {
    x: cell % 16,
    y: Math.floor(cell / 16),
    radius: 0,
    operation: "raise",
    amountMeters: 1,
  } as const;
  const oldHeight = a.world.terrain.getPhysical(
    request.x,
    request.y,
  ).elevationMeters;
  assert.equal(sculpt(a, request).ok, true);
  assert.equal(sculpt(b, request).ok, true);
  assert.equal(
    a.world.terrain.getPhysical(request.x, request.y).elevationMeters,
    Math.round((oldHeight + 1) * 1000) / 1000,
  );
  assert.deepEqual(a.world.snapshotAuthoritative().lastFloodResult, history);
  assert.deepEqual(a.terrain.snapshot(), a.world.legacyTerrain().snapshot());
  assert.deepEqual(serializeCore(a), serializeCore(b));
  const restored = hydrateCore(structuredClone(serializeCore(a)));
  assert.deepEqual(serializeCore(restored), serializeCore(a));
  const storm = { id: "after", rainfallMm: 50, durationHours: 2 };
  a.runDesignStorm(storm);
  b.runDesignStorm(storm);
  restored.runDesignStorm(storm);
  const result = a.world.snapshotAuthoritative().lastFloodResult;
  assert.ok(result);
  assert.equal(result.rainfallVolume, 7200);
  assert.ok(Math.abs(result.balanceError) < 1e-6);
  assert.ok(
    Math.abs(
      result.rainfallVolume -
        result.infiltrationVolume -
        result.retainedChannelSurfaceVolume -
        result.overbankFloodVolume -
        result.exportedVolume,
    ) < 1e-6,
  );
  a.step(101);
  b.step(101);
  restored.step(101);
  assert.deepEqual(serializeCore(a), serializeCore(b));
  assert.deepEqual(serializeCore(a), serializeCore(restored));
});

test("WLD-01 bounds water, physical strata and exhausted revisions without mutation", () => {
  const legacy = WorldFoundation.fromLegacyTerrain(
    flatTerrain(),
    8,
    "legacy-explicit",
  ).snapshotAuthoritative();
  for (const override of [
    { surfaceWater: "lake" as const, buildable: false },
    { soilDepthMeters: 0.5 },
    { bedrockDepthMeters: 0.5 },
    { groundwaterDepthMeters: 0.5 },
  ]) {
    const samples = legacy.terrain.samples.map((sample, index) =>
      index === 27 ? { ...sample, ...override } : sample,
    );
    const world = WorldFoundation.restore({
      ...legacy,
      terrain: { ...legacy.terrain, samples },
      legacyCompatibility: null,
    });
    const core = new SimulationCore({ world, seed: 8, startingFunds: 100_000 });
    const before = serializeCore(core);
    assert.equal(
      sculpt(core, {
        x: 3,
        y: 3,
        radius: 0,
        operation: "lower",
        amountMeters: 1,
      }).ok,
      false,
    );
    assert.deepEqual(serializeCore(core), before);
  }
  const core = new SimulationCore({
    terrain: flatTerrain(),
    seed: 8,
    startingFunds: 100_000,
  });
  core.world.restoreTerrainSculpting({
    ...core.world.terrainSculptingSnapshot(),
    revision: Number.MAX_SAFE_INTEGER,
  });
  const before = serializeCore(core);
  assert.equal(
    sculpt(core, { x: 3, y: 3, radius: 0, operation: "raise", amountMeters: 1 })
      .ok,
    false,
  );
  assert.deepEqual(serializeCore(core), before);
});

test("WLD-01 derives cardinal grades and restores eligible construction permission", () => {
  const original = WorldFoundation.fromLegacyTerrain(
    flatTerrain(),
    8,
    "legacy-explicit",
  ).snapshotAuthoritative();
  const samples = original.terrain.samples.map((sample, index) => ({
    ...sample,
    buildable: index !== 0,
    slope: index === 27 ? 0.9 : 0,
  }));
  const world = WorldFoundation.restore({
    ...original,
    terrain: {
      ...original.terrain,
      samples: samples.map((sample, index) =>
        index === 27 ? { ...sample, buildable: false } : sample,
      ),
    },
    legacyCompatibility: null,
  });
  world.restoreTerrainSculpting({
    revision: 0,
    buildablePermissions: samples.map((_, index) => index !== 0),
  });
  const core = new SimulationCore({ world, seed: 8, startingFunds: 100_000 });
  assert.equal(core.world.terrain.getPhysical(3, 3).buildable, false);
  assert.equal(
    sculpt(core, { x: 3, y: 3, radius: 0, operation: "raise", amountMeters: 1 })
      .ok,
    true,
  );
  assert.equal(core.world.terrain.getPhysical(3, 3).buildable, true);
  assert.equal(core.world.terrain.getPhysical(2, 3).slope, 1 / 60);
  assert.equal(core.world.terrain.getPhysical(3, 2).slope, 1 / 60);
  assert.equal(core.world.terrain.getPhysical(3, 3).slope, 0);
  assert.equal(
    sculpt(core, { x: 0, y: 0, radius: 0, operation: "raise", amountMeters: 1 })
      .ok,
    true,
  );
  assert.equal(core.world.terrain.getPhysical(0, 0).buildable, false);
});

test("WLD-01 protects the extent of legal parcels without rebuilding them", () => {
  const core = new SimulationCore({
    terrain: flatTerrain(),
    seed: 8,
    startingFunds: 100_000,
  });
  const points = [
    { x: 40, y: 40 },
    { x: 120, y: 40 },
    { x: 120, y: 80 },
    { x: 40, y: 80 },
  ];
  core.cadastre.replaceSnapshot({
    nodes: points.map((point, i) => ({ id: `n${i}`, point })),
    edges: points.map((_, i) => ({
      id: `e${i}`,
      fromNodeId: `n${i}`,
      toNodeId: `n${(i + 1) % 4}`,
      leftParcelId: "p",
      kind: "property-boundary",
    })),
    blocks: [{ id: "b", boundary: points, parcelIds: ["p"], roadEdgeIds: [] }],
    parcels: [
      {
        id: "p",
        blockId: "b",
        boundaryEdgeIds: ["e0", "e1", "e2", "e3"],
        areaM2: 3200,
        centroid: { x: 80, y: 60 },
        frontageEdgeIds: [],
        accessEdgeIds: [],
        zoningDistrictId: "R2",
        historicalParentIds: [],
      },
    ],
    easements: [],
    lineage: [],
  });
  const cadastre = core.cadastre.snapshot();
  const before = serializeCore(core);
  assert.equal(
    sculpt(core, { x: 5, y: 3, radius: 0, operation: "raise", amountMeters: 1 })
      .ok,
    false,
  );
  assert.deepEqual(serializeCore(core), before);
  assert.equal(
    sculpt(core, { x: 0, y: 0, radius: 0, operation: "raise", amountMeters: 1 })
      .ok,
    true,
  );
  assert.deepEqual(core.cadastre.snapshot(), cadastre);
});

test("WLD-01 accepts the maximum step on generated sub-millimeter heights", () => {
  const core = new SimulationCore({
    width: 16,
    height: 10,
    seed: 42,
    startingFunds: 1_000_000,
  });
  assert.equal(
    core.world.terrain.getPhysical(1, 0).elevationMeters,
    142.221772,
  );
  assert.equal(
    sculpt(core, {
      x: 1,
      y: 0,
      radius: 0,
      operation: "raise",
      amountMeters: 10,
    }).ok,
    true,
  );
  assert.equal(core.world.terrain.getPhysical(1, 0).elevationMeters, 152.221);
  assert.equal(
    sculpt(core, {
      x: 1,
      y: 0,
      radius: 0,
      operation: "lower",
      amountMeters: 10,
    }).ok,
    true,
  );
  assert.equal(core.world.terrain.getPhysical(1, 0).elevationMeters, 142.221);
});

test("direct terrain construction stays exact and emits no world generation or migration diagnostic", () => {
  const terrain = flatTerrain();
  const before = terrain.snapshot();
  const core = new SimulationCore({ terrain, seed: 17 });
  assert.equal(core.world.mode, "legacy-explicit");
  assert.deepEqual(core.terrain.snapshot(), before);
  assert.equal(core.world.preparationMultiplierAt(2, 2), 1);
  assert.equal(core.terrain.isBuildable(2, 2), true);
  assert.deepEqual(
    core.kernel.events.list().filter((event) => event.type.startsWith("World")),
    [],
  );
});

test("generated SimulationCore owns generated-1r world and emits one WorldGenerated diagnostic", () => {
  const core = new SimulationCore({ width: 16, height: 10, seed: 42 });
  assert.equal(core.world.mode, "generated-1r");
  const sample = core.world.terrainSampleAt(3, 3);
  assert.ok(Number.isFinite(sample.elevationMeters));
  assert.ok(sample.watershedId.length > 0);
  assert.deepEqual(
    core.kernel.snapshots.capture("world"),
    core.world.diagnosticSnapshot(),
  );
  assert.deepEqual(
    core.kernel.events.list().map((event) => event.type),
    ["WorldGenerated"],
  );
});

test("one design storm emits exact start/resolved ordering and returns deterministic result", () => {
  const core = new SimulationCore({ width: 16, height: 10, seed: 51 });
  core.kernel.events.clearDiagnosticHistory();
  const event = { id: "storm:80", rainfallMm: 80, durationHours: 2 } as const;
  const first = core.runDesignStorm(event);
  const entries = core.kernel.events.list();
  assert.deepEqual(
    entries.map((entry) => entry.type),
    ["FloodEventStarted", "FloodEventResolved"],
  );
  assert.equal(
    (entries[1]!.payload as { eventId: string }).eventId,
    "storm:80",
  );
  core.kernel.events.clearDiagnosticHistory();
  const second = core.runDesignStorm(event);
  assert.deepEqual(second, first);
});

test("legacy ticking does not mutate authoritative static world state", () => {
  const core = new SimulationCore({ width: 14, height: 9, seed: 91 });
  const before = core.world.snapshotAuthoritative();
  core.step(100);
  assert.deepEqual(core.world.snapshotAuthoritative(), before);
});

test("WorldFoundation snapshot restore preserves composition and flood state isolation", () => {
  const seed = 73;
  const config = resolveWorldGenerationConfig({
    width: 12,
    height: 8,
    preset: "river_valley",
  });
  const world = WorldFoundation.generate({
    seed,
    config,
    randomRegistry: new RandomStreamRegistry(seed),
  });
  const before = world.snapshotAuthoritative();
  const result = world.runDesignStorm({
    id: "storm:1",
    rainfallMm: 40,
    durationHours: 1,
  });
  assert.ok(
    result.depthMeters.every((depth) => Number.isFinite(depth) && depth >= 0),
  );
  assert.deepEqual(world.terrain.snapshotAuthoritative(), before.terrain);
  assert.deepEqual(world.hydrology.snapshotAuthoritative(), before.hydrology);
  const restored = WorldFoundation.restore(world.snapshotAuthoritative());
  assert.deepEqual(
    restored.snapshotAuthoritative(),
    world.snapshotAuthoritative(),
  );
});

test("V7 current hydration records exactly one migration diagnostic while V8 load records none", () => {
  const source = new SimulationCore({ terrain: flatTerrain(), seed: 81 });
  const migrated = hydrateCore(structuredClone(serializeCoreV7(source)));
  const migrationEvents = migrated.kernel.events
    .list()
    .filter((event) => event.type === "WorldMigratedTo1R");
  assert.equal(migrationEvents.length, 1);
  assert.deepEqual(migrationEvents[0]!.payload, {
    fromSaveVersion: 7,
    mode: "legacy-flat",
  });

  const v8Loaded = hydrateCore(
    structuredClone(
      serializeCore(new SimulationCore({ width: 12, height: 8, seed: 82 })),
    ),
  );
  assert.equal(
    v8Loaded.kernel.events
      .list()
      .some(
        (event) =>
          event.type === "WorldMigratedTo1R" || event.type === "WorldGenerated",
      ),
    false,
  );
});

function coolingFixture<T extends LegacySimulationCore>(
  Core: new (options: ConstructorParameters<typeof SimulationCore>[0]) => T,
): T {
  const core = new Core({
    terrain: flatTerrain(35, 7),
    startingFunds: 500_000,
    seed: 17,
  });
  assert.equal(
    core.buildRoad(
      Array.from({ length: 32 }, (_, i) => ({ x: i + 1, y: 3 })),
      "local",
    ).ok,
    true,
  );
  assert.equal(core.placeUtility("power", 2, 4).ok, true);
  assert.equal(core.placeUtility("water", 17, 4).ok, true);
  core.paintZone(
    Array.from({ length: 30 }, (_, i) => ({ x: i + 2, y: 2 })),
    "residential",
  );
  const lots = core.lots.list().filter((lot) => lot.zone === "residential");
  assert.equal(lots.length, 30);
  core.buildings.restore(
    lots.map((lot): Building => ({
      id: `building:${lot.id}`,
      lotId: lot.id,
      x: lot.x,
      y: lot.y,
      zone: "residential",
      definitionId: "residential_cottage",
      status: "occupied",
      constructionStartedTick: 0,
      completionTick: 0,
    })),
  );
  return core;
}

test("the seasonal clock has exact boundaries and uses the established wetness series", () => {
  const a = new SimulationCore({ terrain: flatTerrain(), seed: 17 });
  const b = new SimulationCore({ terrain: flatTerrain(), seed: 17 });
  assert.equal(
    typeof a.seasonalWeather,
    "function",
    "seasonal weather read model is available",
  );
  for (const [tick, season] of [
    [0, "winter"],
    [149, "winter"],
    [150, "spring"],
    [299, "spring"],
    [300, "summer"],
    [449, "summer"],
    [450, "autumn"],
    [599, "autumn"],
    [600, "winter"],
  ] as const) {
    const view = a.seasonalWeather(tick);
    assert.equal(view.season, season);
    assert.equal(view.wetness, transportationWeatherWetness(17, tick));
    assert.deepEqual(view, b.seasonalWeather(tick));
  }
  assert.ok(
    a.seasonalWeather(375).referenceTemperatureC >
      a.seasonalWeather(75).referenceTemperatureC + 20,
  );
});

test("local heat exposure reads active cover, removes paved heating on demolition, and preserves saved authority", () => {
  const core = new SimulationCore({ terrain: flatTerrain(8, 6), seed: 17 });
  assert.equal(
    typeof core.heatExposureAt,
    "function",
    "heat exposure read model is available",
  );
  const control = core.heatExposureAt(4, 3, 375);
  assert.ok(control);
  assert.equal(control.developedFraction, 0);
  assert.equal(control.landCoverOffsetC, -0.8);
  assert.equal(core.heatExposureAt(-1, 3, 375), null);
  assert.equal(
    core.buildRoad(
      [
        { x: 3, y: 3 },
        { x: 4, y: 3 },
        { x: 5, y: 3 },
      ],
      "local",
    ).ok,
    true,
  );
  const developed = core.heatExposureAt(4, 3, 375);
  assert.ok(developed);
  assert.equal(developed.developedFraction, 1 / 3);
  assert.equal(developed.landCoverOffsetC, 1.1);
  assert.ok(developed.airTemperatureC > control.airTemperatureC);
  assert.equal(core.bulldozeAt(4, 3).ok, true);
  const cooled = core.heatExposureAt(4, 3, 375);
  assert.ok(cooled);
  assert.equal(cooled.developedFraction, 2 / 9);
  assert.ok(cooled.airTemperatureC < developed.airTemperatureC);
  const beforeRead = serializeCore(core);
  assert.ok(
    inspectCell(core, 4, 3).lines.some((line) => line.startsWith("Local air:")),
  );
  assert.deepEqual(serializeCore(core), beforeRead);
});

test("canopy and water cool nearby tiles while high ground is cooler at the same modeled cover", () => {
  const w = 12,
    h = 5;
  const terrain = new TerrainGrid(
    w,
    h,
    Array.from({ length: w * h }, (_, i): TerrainCell => {
      const x = i % w;
      if (x < 3)
        return {
          elevation: 0.5,
          water: false,
          buildable: true,
          biome: "forest",
        };
      if (x < 6)
        return {
          elevation: 0.5,
          water: true,
          buildable: false,
          biome: "water",
        };
      return {
        elevation: x < 9 ? 0.5 : 1,
        water: false,
        buildable: true,
        biome: "grass",
      };
    }),
  );
  const core = new SimulationCore({ terrain, seed: 17 });
  assert.equal(
    typeof core.heatExposureAt,
    "function",
    "heat exposure read model is available",
  );
  const forest = core.heatExposureAt(1, 2, 375),
    water = core.heatExposureAt(4, 2, 375);
  const grass = core.heatExposureAt(7, 2, 375),
    high = core.heatExposureAt(10, 2, 375);
  assert.ok(forest && water && grass && high);
  assert.ok(water.airTemperatureC < forest.airTemperatureC);
  assert.ok(forest.airTemperatureC < grass.airTemperatureC);
  assert.ok(high.airTemperatureC < grass.airTemperatureC);
  assert.equal(high.landCoverOffsetC, grass.landCoverOffsetC);
});

test("summer cooling increases real component power shortfall, and winter restores service without altering water demand", () => {
  const cold = coolingFixture(SimulationCore);
  const warm = coolingFixture(SimulationCore);
  cold.clock.restore(69, 0);
  warm.clock.restore(369, 0);
  cold.step(1);
  warm.step(1);
  assert.deepEqual(cold.utilitySnapshot.power, {
    production: 180,
    demand: 180,
    served: 180,
    unserved: 0,
    serviceRatio: 1,
  });
  const warmed = warm.utilitySnapshot.power;
  assert.ok(
    warmed.demand > 180 && warmed.demand <= 225,
    "simulated cooling draws additional power, bounded to 25%",
  );
  assert.ok(Math.abs(warmed.demand - 215.22) < 1e-9);
  assert.ok(Math.abs(warmed.served - 180) < 1e-9);
  assert.ok(Math.abs(warmed.unserved - 35.22) < 1e-9);
  assert.ok(Math.abs(warmed.served + warmed.unserved - warmed.demand) < 1e-9);
  const target = warm.buildings.occupied()[10];
  assert.ok(target);
  assert.ok(
    Math.abs(
      (warm.utilitySnapshot.perBuilding[target.id]?.power ?? 0) -
        180 / warmed.demand,
    ) < 1e-9,
  );
  assert.deepEqual(warm.utilitySnapshot.water, cold.utilitySnapshot.water);
  const lines = inspectCell(warm, target.x, target.y).lines;
  assert.ok(
    lines.some(
      (line) =>
        /^Cooling load: \+[1-9][\d.]* power units/.test(line) ||
        /^Cooling load: \+0\.\d*[1-9]\d* power units/.test(line),
    ),
  );
  warm.clock.restore(669, 0);
  warm.step(1);
  assert.equal(warm.utilitySnapshot.power.unserved, 0);
});

test("V28 resumes cooling across a power pass; the frozen legacy oracle retains baseline demand", () => {
  const live = coolingFixture(SimulationCore);
  const oracle = coolingFixture(LegacySimulationCore);
  live.clock.restore(369, 0);
  oracle.clock.restore(369, 0);
  live.step(1);
  oracle.step(1);
  assert.equal(oracle.utilitySnapshot.power.demand, 180);
  assert.ok(
    live.utilitySnapshot.power.demand > oracle.utilitySnapshot.power.demand,
    "live cooling does not change legacy parity",
  );
  const saved = serializeCore(live);
  assert.equal(saved.saveVersion, 34);
  const restored = hydrateCore(structuredClone(saved));
  assert.deepEqual(restored.utilitySnapshot, live.utilitySnapshot);
  assert.deepEqual(serializeCore(restored), saved);
  live.step(10);
  restored.step(10);
  assert.deepEqual(restored.utilitySnapshot, live.utilitySnapshot);
  assert.deepEqual(serializeCore(restored), serializeCore(live));
});

test("cooling has a 24 C balance point, a hard cap, and charges stranded demand without allocating power", () => {
  const core = new SimulationCore({ terrain: flatTerrain(), seed: 17 });
  const cottage: Building = {
    id: "fixture:cottage",
    lotId: "fixture:lot",
    x: 2,
    y: 2,
    zone: "residential",
    definitionId: "residential_cottage",
    status: "occupied",
    constructionStartedTick: 0,
    completionTick: 0,
  };
  assert.equal(buildingCoolingPowerDemand(cottage, 24), 0);
  assert.equal(buildingCoolingPowerDemand(cottage, 30), 0.72);
  assert.equal(buildingCoolingPowerDemand(cottage, 100), 1.5);
  assert.equal(
    buildingCoolingPowerDemand({ ...cottage, status: "construction" }, 100),
    0,
  );
  assert.equal(
    buildingCoolingPowerDemand(
      { ...cottage, zone: "industrial", definitionId: "industrial_workshop" },
      100,
    ),
    0,
  );
  const isolated = core.utilities.evaluate([cottage], () => 100);
  assert.deepEqual(isolated.power, {
    production: 0,
    demand: 7.5,
    served: 0,
    unserved: 7.5,
    serviceRatio: 0,
  });
  assert.equal(isolated.water.demand, 5);
});

test("new starter city opens a larger coastal map with funded outside connections", () => {
  assert.equal(typeof SimulationCore.createStarterCity, "function");
  const core = SimulationCore.createStarterCity();
  assert.deepEqual([core.terrain.width, core.terrain.height], [120, 72]);
  assert.equal(core.world.config.preset, "coastal_lowland");
  assert.equal(core.treasury.balance, 250_000);
  assert.equal(core.clock.tick, 0);
  assert.ok(core.roads.list().some((c) => c.type === "local"));
  const gateways = core.economyDomain.trade.listGateways();
  assert.deepEqual(
    gateways.map(({ x, y }) => [x, y]),
    [
      [56, 0],
      [56, 71],
    ],
  );
  for (const gate of gateways)
    assert.ok(core.transportationGraph.getNode(gate.nodeId));
  const middle = core.transportationGraph.findNodeAt(56, 36);
  assert.ok(middle);
  for (const gate of gateways) {
    assert.ok(
      core.pathfinding.findRoute(
        core.transportationGraph,
        gate.nodeId,
        middle.id,
      ),
    );
  }
  assert.ok(core.terrain.snapshot().some((cell) => cell.water));
});

test("starter map saves retain roads and large dimensions; legacy-size starts and saves remain empty", () => {
  const starter = SimulationCore.createStarterCity();
  const saved = serializeCore(starter);
  const restored = hydrateCore(saved);
  assert.deepEqual(
    [restored.terrain.width, restored.terrain.height],
    [120, 72],
  );
  assert.deepEqual(restored.roads.list(), starter.roads.list());
  assert.deepEqual(
    restored.economyDomain.trade.listGateways(),
    starter.economyDomain.trade.listGateways(),
  );
  const small = new SimulationCore({
    width: 40,
    height: 24,
    seed: 42,
    startingFunds: 250_000,
  });
  const oldRestored = hydrateCore(serializeCore(small));
  assert.deepEqual(
    [oldRestored.terrain.width, oldRestored.terrain.height],
    [40, 24],
  );
  assert.deepEqual(oldRestored.roads.list(), []);
  assert.equal(oldRestored.treasury.balance, 250_000);
});

test("starter arterial connects visibly through both world edges in every camera quarter", () => {
  const city = SimulationCore.createStarterCity();
  for (const turn of [0, 1, 2, 3] as const) {
    const roads = roadCommands(city, turn);
    const straight = turn % 2 === 0 ? "05" : "10";
    for (const y of [0, 71]) {
      const road = roads.find((road) => road.key === `road:56,${y}`);
      assert.match(
        road?.assetId ?? "",
        new RegExp(`^road_arterial_mask_${straight}(?:_v\\d{2})?$`),
      );
    }
  }
});

test("large city browser saves compress within quota and decode to the same save envelope", async () => {
  const { encodeBrowserCitySave, decodeBrowserCitySave } =
    await import("../src/app/GameApp.ts");
  const source = JSON.stringify(
    serializeCore(SimulationCore.createStarterCity()),
  );
  const encoded = await encodeBrowserCitySave(source);
  assert.ok(
    encoded.length * 2 < 2 * 1024 * 1024,
    "leave browser storage headroom as the city grows",
  );
  assert.equal(await decodeBrowserCitySave(encoded), source);
  const legacy = JSON.stringify(
    serializeCore(new SimulationCore({ width: 8, height: 6 })),
  );
  assert.equal(await decodeBrowserCitySave(legacy), legacy);
  assert.equal(await encodeBrowserCitySave(legacy), legacy);
});

test("ENV-07 uses the same future seeded baseline for every illustrative warming path", () => {
  const core = coolingFixture(SimulationCore);
  core.clock.restore(370, 0);
  const baseline = collectClimateScenarioPreview(core, 12, 2, 50, "baseline");
  const middle = collectClimateScenarioPreview(core, 12, 2, 50, "moderate");
  const high = collectClimateScenarioPreview(core, 12, 2, 50, "high");
  assert.ok(baseline && middle && high);
  assert.equal(high.targetTick, 30370);
  assert.equal(high.baseline.weather.season, "summer");
  assert.deepEqual(high.baseline, core.heatExposureAt(12, 2, 30370));
  assert.deepEqual(high.baseline, middle.baseline);
  assert.deepEqual(high.baseline, baseline.baseline);
  assert.strictEqual(baseline.warmed, baseline.baseline);
  assert.equal(middle.warmingC, 2);
  assert.equal(high.warmingC, 5);
  assert.ok(
    Math.abs(high.warmed.airTemperatureC - high.baseline.airTemperatureC - 5) <
      1e-9,
  );
  assert.ok(
    Math.abs(
      high.warmed.weather.referenceTemperatureC -
        high.baseline.weather.referenceTemperatureC -
        5,
    ) < 1e-9,
  );
  assert.equal(high.warmed.weather.wetness, high.baseline.weather.wetness);
  assert.equal(high.warmed.landCoverOffsetC, high.baseline.landCoverOffsetC);
  assert.equal(high.warmed.developedFraction, high.baseline.developedFraction);
  assert.ok(high.cooling && high.cooling.baseline < high.cooling.warmed);
  assert.equal(high.cooling.warmed, 1.5);
  assert.deepEqual(
    collectClimateScenarioPreview(core, 12, 2, 50, "baseline"),
    baseline,
  );
});

test("ENV-07 bounds the horizon and reports zero-horizon and empty tiles honestly", () => {
  const core = new SimulationCore({ terrain: flatTerrain(), seed: 17 });
  const neutral = collectClimateScenarioPreview(core, 2, 2, 0, "high");
  assert.ok(neutral);
  assert.equal(neutral.targetTick, core.clock.tick);
  assert.equal(neutral.warmingC, 0);
  assert.strictEqual(neutral.warmed, neutral.baseline);
  assert.equal(neutral.cooling, null);
  assert.equal(collectClimateScenarioPreview(core, -1, 2, 10, "high"), null);
  for (const horizon of [-1, 51, 1.5, Infinity]) {
    assert.throws(
      () => collectClimateScenarioPreview(core, 2, 2, horizon, "high"),
      RangeError,
    );
  }
});

test("ENV-07 comparison leaves Save V29 and the next utility pass bit-identical", () => {
  const core = coolingFixture(SimulationCore);
  core.clock.restore(369, 0);
  core.step(1);
  const before = serializeCore(core);
  const twin = hydrateCore(structuredClone(before));
  const preview = collectClimateScenarioPreview(core, 12, 2, 25, "high");
  assert.ok(preview);
  assert.deepEqual(
    preview,
    collectClimateScenarioPreview(twin, 12, 2, 25, "high"),
  );
  assert.deepEqual(serializeCore(core), before);
  assert.equal(before.saveVersion, 34);
  core.step(10);
  twin.step(10);
  assert.deepEqual(serializeCore(core), serializeCore(twin));
});

test("#439 rejected design storms leave existing results and journal untouched", () => {
  const core = new SimulationCore({ width: 8, height: 8, seed: 11 });
  core.runDesignStorm({ id: "valid", rainfallMm: 40, durationHours: 2 });
  const journal = core.kernel.events.list();
  const world = core.world.snapshotAuthoritative();
  for (const event of [
    { id: "negative rain", rainfallMm: -1, durationHours: 2 },
    { id: "invalid duration", rainfallMm: 40, durationHours: Infinity },
    {
      id: "invalid saturation",
      rainfallMm: 40,
      durationHours: 2,
      saturationFactor: 2,
    },
    { id: " ", rainfallMm: 40, durationHours: 2 },
  ]) {
    assert.throws(() => core.runDesignStorm(event));
    assert.deepEqual(core.kernel.events.list(), journal);
    assert.deepEqual(core.world.snapshotAuthoritative(), world);
  }
  core.runDesignStorm({ id: "next", rainfallMm: 50, durationHours: 2 });
  const added = core.kernel.events.list().slice(journal.length);
  assert.deepEqual(
    added.map((event) => event.type),
    ["FloodEventStarted", "FloodEventResolved"],
  );
  assert.equal(added[0]?.sequence, (journal.at(-1)?.sequence ?? 0) + 1);
});

function convergentSurveyCore(): SimulationCore {
  return new SimulationCore({
    terrain: new TerrainGrid(
      7,
      7,
      Array.from({ length: 49 }, (_, index) => ({
        elevation:
          (100 +
            (6 - Math.floor(index / 7)) * 10 +
            Math.abs((index % 7) - 3) * 15) /
          100,
        water: false,
        buildable: true,
        biome: "grass",
      })),
    ),
    seed: 28,
    startingFunds: 1_000_000,
  });
}

test("WLD-02 geological survey reports actual strata and dry-cut limits without changing state", () => {
  const core = new SimulationCore({ terrain: flatTerrain(), seed: 29 });
  const before = serializeCore(core);
  const survey = core.world.geologicalSurveyAt(3, 3);
  assert.ok(survey);
  assert.equal(survey.material, "loam");
  assert.equal(survey.inPlaceVolumeM3, 1800);
  assert.equal(survey.dryCutDepthMeters, 2);
  assert.equal(survey.dryCutVolumeM3, 1800);
  assert.equal(survey.groundwaterDepthMeters, 5);
  assert.deepEqual(serializeCore(core), before);
  for (const [x, y] of [
    [-1, 0],
    [8, 0],
    [0, 6],
    [1.5, 1],
    [NaN, 1],
  ] as const)
    assert.equal(core.world.geologicalSurveyAt(x, y), null);
  const original = core.world.snapshotAuthoritative();
  const world = WorldFoundation.restore({
    ...original,
    legacyCompatibility: null,
    terrain: {
      ...original.terrain,
      samples: original.terrain.samples.map((sample, index) => ({
        ...sample,
        soilClass: "gravel",
        soilDepthMeters: 4,
        bedrockDepthMeters: 3,
        groundwaterDepthMeters: 1,
        contaminationIndex: index === 27 ? 0.4 : 0,
        surfaceWater: index === 28 ? "lake" : "none",
        buildable: index !== 28,
      })),
    },
  });
  const constrained = world.geologicalSurveyAt(3, 3);
  assert.ok(constrained);
  assert.equal(constrained.material, "gravel");
  assert.equal(constrained.inPlaceVolumeM3, 2700);
  assert.equal(constrained.dryCutDepthMeters, 1);
  assert.equal(constrained.dryCutVolumeM3, 900);
  assert.ok(
    constrained.constraints.some((reason) => reason.includes("contamination")),
  );
  assert.equal(world.geologicalSurveyAt(4, 3)?.dryCutVolumeM3, 0);
});

test("WLD-02 follows real D8 contribution, basin extent and channel lengths in meters", () => {
  const core = convergentSurveyCore();
  const before = serializeCore(core);
  const survey = core.world.watershedSurveyAt(3, 4);
  assert.ok(survey);
  assert.deepEqual(survey.nextCell, { x: 3, y: 5 });
  assert.deepEqual(survey.outlet, { x: 3, y: 6 });
  assert.equal(survey.outletKind, "map edge");
  assert.equal(survey.contributingAreaM2, 12600);
  assert.equal(survey.basinAreaM2, 21600);
  assert.equal(survey.channelCount, 2);
  assert.equal(survey.channelLengthMeters, 60);
  assert.equal(survey.downstreamDistanceMeters, 60);
  assert.equal(core.world.watershedSurveyAt(3, 6)?.contributingAreaM2, 21600);
  assert.deepEqual(serializeCore(core), before);
  assert.equal(core.world.watershedSurveyAt(-1, 0), null);
  assert.equal(core.world.watershedSurveyAt(0, 0)?.downstreamDistanceMeters, 0);
  const hydro = core.world.hydrology.snapshotAuthoritative();
  core.world.hydrology.replaceStateFrom(
    HydrologyModel.restore({
      ...hydro,
      channels: [...hydro.channels].reverse(),
    }),
  );
  assert.deepEqual(core.world.watershedSurveyAt(3, 4), survey);
});

test("WLD-02 bounds malformed receiver paths and inconsistent basin metadata", () => {
  const core = convergentSurveyCore();
  const hydro = core.world.hydrology.snapshotAuthoritative();
  const receiver = [...hydro.receiver];
  receiver[31] = 31;
  core.world.hydrology.replaceStateFrom(
    HydrologyModel.restore({ ...hydro, receiver }),
  );
  const before = serializeCore(core);
  assert.equal(core.world.watershedSurveyAt(3, 4), null);
  assert.deepEqual(serializeCore(core), before);
  core.world.hydrology.replaceStateFrom(
    HydrologyModel.restore({
      ...hydro,
      watersheds: hydro.watersheds.map((record) => ({
        ...record,
        memberCount: record.memberCount + 1,
      })),
    }),
  );
  assert.equal(core.world.watershedSurveyAt(3, 4), null);
});

test("WLD-02 surveys follow sculpting, rollback and V31 continuation without persistence", () => {
  const core = new SimulationCore({
    terrain: flatTerrain(),
    seed: 30,
    startingFunds: 1_000_000,
  });
  const old = core.world.geologicalSurveyAt(3, 3);
  assert.ok(old);
  assert.equal(
    sculpt(core, { x: 3, y: 3, radius: 0, operation: "raise", amountMeters: 1 })
      .ok,
    true,
  );
  assert.equal(core.world.geologicalSurveyAt(3, 3)?.inPlaceVolumeM3, 2700);
  const before = serializeCore(core);
  const savedSurvey = core.world.geologicalSurveyAt(3, 3);
  const savedBasin = core.world.watershedSurveyAt(3, 3);
  const original = core.terrain.replaceStateFrom;
  core.terrain.replaceStateFrom = () => {
    throw new Error("survey rollback probe");
  };
  assert.throws(
    () =>
      sculpt(core, {
        x: 3,
        y: 3,
        radius: 0,
        operation: "lower",
        amountMeters: 1,
      }),
    /survey rollback probe/,
  );
  core.terrain.replaceStateFrom = original;
  assert.deepEqual(core.world.geologicalSurveyAt(3, 3), savedSurvey);
  assert.deepEqual(core.world.watershedSurveyAt(3, 3), savedBasin);
  assert.deepEqual(serializeCore(core), before);
  const restored = hydrateCore(structuredClone(before));
  assert.deepEqual(restored.world.geologicalSurveyAt(3, 3), savedSurvey);
  assert.deepEqual(restored.world.watershedSurveyAt(3, 3), savedBasin);
  core.step(101);
  restored.step(101);
  assert.deepEqual(serializeCore(core), serializeCore(restored));
  assert.equal(serializeCore(core).saveVersion, 34);
});

test("WLD-02 basin areas partition the map and diagonal reaches use physical distance", () => {
  const core = convergentSurveyCore();
  let area = 0;
  for (const basin of core.world.hydrology.watersheds()) {
    const survey = core.world.watershedSurveyAt(
      basin.outletIndex % 7,
      Math.floor(basin.outletIndex / 7),
    );
    assert.ok(survey);
    area += survey.basinAreaM2;
  }
  assert.equal(area, 44100);
  const diagonal = core.world.watershedSurveyAt(1, 1);
  assert.ok(diagonal);
  assert.ok(
    Math.abs(diagonal.downstreamDistanceMeters - (90 + 60 * Math.SQRT2)) < 1e-9,
  );
  const snapshot = core.world.snapshotAuthoritative();
  const coast = WorldFoundation.restore({
    ...snapshot,
    legacyCompatibility: null,
    terrain: {
      ...snapshot.terrain,
      samples: snapshot.terrain.samples.map((sample, index) =>
        index === 45
          ? { ...sample, surfaceWater: "coast", buildable: false }
          : sample,
      ),
    },
  });
  assert.equal(coast.watershedSurveyAt(3, 4)?.outletKind, "coast");
});

test("WLD-02 seeded surveys are neutral and preserve storm conservation and saved futures", () => {
  const a = new SimulationCore({ width: 16, height: 10, seed: 42 });
  const before = serializeCore(a);
  const b = hydrateCore(structuredClone(before));
  for (let y = 0; y < 10; y++)
    for (let x = 0; x < 16; x++) {
      assert.deepEqual(
        a.world.geologicalSurveyAt(x, y),
        b.world.geologicalSurveyAt(x, y),
      );
      const survey = a.world.watershedSurveyAt(x, y);
      assert.ok(survey);
      assert.deepEqual(survey, b.world.watershedSurveyAt(x, y));
    }
  assert.deepEqual(serializeCore(a), before);
  const storm = { id: "survey-storm", rainfallMm: 50, durationHours: 2 };
  a.runDesignStorm(storm);
  b.runDesignStorm(storm);
  const result = a.world.snapshotAuthoritative().lastFloodResult;
  assert.ok(result);
  assert.equal(result.rainfallVolume, 7200);
  assert.ok(Math.abs(result.balanceError) < 1e-6);
  a.step(101);
  b.step(101);
  assert.deepEqual(serializeCore(a), serializeCore(b));
});

test("ENV-04 registers true road bottlenecks, then reconnects green patches on removal without adding state", () => {
  const core = new SimulationCore({ terrain: flatTerrain(5, 3), seed: 17 });
  const baseline = core.greenCorridorAt(1, 1);
  assert.ok(baseline);
  assert.deepEqual(
    [
      baseline.sampledCells,
      baseline.greenCells,
      baseline.patchCount,
      baseline.selectedPatchCells,
    ],
    [15, 15, 1, 15],
  );
  assert.equal(
    core.buildRoad(
      [
        { x: 2, y: 0 },
        { x: 2, y: 1 },
        { x: 2, y: 2 },
      ],
      "local",
    ).ok,
    true,
  );
  const split = core.greenCorridorAt(1, 1);
  assert.ok(split);
  assert.deepEqual(
    [
      split.sampledCells,
      split.greenCells,
      split.patchCount,
      split.largestPatchCells,
      split.selectedPatchCells,
    ],
    [15, 12, 2, 6, 6],
  );
  assert.deepEqual(
    split.reconnectionPoints,
    [0, 1, 2].map((y) => ({
      x: 2,
      y,
      barrier: "road",
      patchesJoined: 2,
      restoredPatchCells: 13,
    })),
  );
  const saved = serializeCore(core);
  assert.ok(
    inspectCell(core, 1, 1).lines.includes(
      "Green cover: 12 of 15 local tiles · 2 patches · largest: 6 tiles",
    ),
  );
  assert.ok(
    inspectCell(core, 1, 1).lines.some((line) =>
      line.includes("(2, 0), (2, 1), (2, 2)"),
    ),
  );
  assert.deepEqual(serializeCore(core), saved);
  const loaded = hydrateCore(structuredClone(saved));
  assert.deepEqual(loaded.greenCorridorAt(1, 1), split);
  assert.equal(core.bulldozeAt(2, 1).ok, true);
  assert.equal(loaded.bulldozeAt(2, 1).ok, true);
  const reconnected = core.greenCorridorAt(1, 1);
  assert.ok(reconnected);
  assert.deepEqual(
    [
      reconnected.greenCells,
      reconnected.patchCount,
      reconnected.selectedPatchCells,
    ],
    [13, 1, 13],
  );
  assert.deepEqual(reconnected.reconnectionPoints, []);
  assert.deepEqual(loaded.greenCorridorAt(1, 1), reconnected);
  core.step(10);
  loaded.step(10);
  assert.deepEqual(serializeCore(core), serializeCore(loaded));
});

test("ENV-04 clips the corridor window on the map and never connects across diagonal water", () => {
  const wet: TerrainCell = {
    elevation: 0,
    water: true,
    buildable: false,
    biome: "water",
  };
  const green: TerrainCell = {
    elevation: 0.5,
    water: false,
    buildable: true,
    biome: "forest",
  };
  const core = new SimulationCore({
    terrain: new TerrainGrid(2, 2, [green, wet, wet, green]),
    seed: 17,
  });
  const corner = core.greenCorridorAt(0, 0);
  assert.ok(corner);
  assert.deepEqual(
    [
      corner.sampledCells,
      corner.greenCells,
      corner.patchCount,
      corner.largestPatchCells,
      corner.selectedPatchCells,
    ],
    [4, 2, 2, 1, 1],
  );
  assert.equal(core.greenCorridorAt(0, 1)?.selectedPatchCells, 0);
  assert.equal(core.greenCorridorAt(-1, 0), null);
  assert.equal(core.greenCorridorAt(0.5, 0), null);
  const large = new SimulationCore({ terrain: flatTerrain(16, 16), seed: 17 });
  assert.equal(large.greenCorridorAt(8, 8)?.sampledCells, 81);
  assert.equal(large.greenCorridorAt(0, 0)?.sampledCells, 25);
});

test("ENV-04 uses occupied buildings as corridor barriers but never removes one for the preview", () => {
  const core = new SimulationCore({ terrain: flatTerrain(3, 2), seed: 17 });
  assert.equal(core.buildRoad([{ x: 1, y: 0 }], "local").ok, true);
  core.paintZone([{ x: 1, y: 1 }], "residential");
  const lot = core.lots.list().find(({ x, y }) => x === 1 && y === 1);
  assert.ok(lot);
  core.buildings.restore([
    {
      id: `building:${lot.id}`,
      lotId: lot.id,
      x: 1,
      y: 1,
      zone: "residential",
      definitionId: "residential_cottage",
      status: "occupied",
      constructionStartedTick: 0,
      completionTick: 0,
    },
  ]);
  const before = core.buildings.list();
  const split = core.greenCorridorAt(1, 1);
  assert.ok(split);
  assert.equal(split.selectedPatchCells, 0);
  assert.equal(split.greenCells, 4);
  assert.equal(split.patchCount, 2);
  assert.deepEqual(split.reconnectionPoints, [
    { x: 1, y: 0, barrier: "road", patchesJoined: 2, restoredPatchCells: 5 },
    {
      x: 1,
      y: 1,
      barrier: "building",
      patchesJoined: 2,
      restoredPatchCells: 5,
    },
  ]);
  assert.deepEqual(core.buildings.list(), before);
});

test("ENV-05 compares permeable retrofit and current pavement without writing a storm", () => {
  const core = new SimulationCore({ terrain: flatTerrain(6, 5), seed: 17 });
  assert.equal(core.buildRoad([{ x: 2, y: 2 }], "local").ok, true);
  core.runDesignStorm({ id: "previous", rainfallMm: 100, durationHours: 2 });
  const saved = serializeCore(core);
  const request = {
    x: 2,
    y: 2,
    rainfallMm: 50,
    durationHours: 2,
    proposedImperviousPercent: 0,
  };
  const result = core.previewStormSurfaceImpact(request);
  assert.ok(result.ok);
  assert.equal(result.current.imperviousPercent, 100);
  assert.equal(result.proposed.imperviousPercent, 0);
  assert.ok(
    Math.abs(result.current.runoffM3 - result.proposed.runoffM3 - 32.4) < 1e-6,
  );
  for (const side of [result.current, result.proposed]) {
    assert.ok(
      Math.abs(
        side.runoffM3 - side.overbankM3 - side.retainedM3 - side.exportedM3,
      ) < 1e-6,
    );
  }
  assert.deepEqual(serializeCore(core), saved);
  assert.deepEqual(
    hydrateCore(structuredClone(saved)).previewStormSurfaceImpact(request),
    result,
  );
  assert.deepEqual(core.previewStormSurfaceImpact({ ...request, x: 999 }), {
    ok: false,
    reason: "outside-map",
  });
  assert.deepEqual(
    core.previewStormSurfaceImpact({
      ...request,
      proposedImperviousPercent: 101,
    }),
    { ok: false, reason: "invalid-input" },
  );
  const unchanged = core.previewStormSurfaceImpact({
    ...request,
    proposedImperviousPercent: 100,
  });
  assert.ok(unchanged.ok);
  assert.deepEqual(unchanged.current, unchanged.proposed);
  assert.deepEqual(serializeCore(core), saved);
});

function exampleTerrainRaster() {
  const width = 8,
    height = 8;
  const elevationMeters = Array.from({ length: 64 }, (_, i) => -3 + (i % 8));
  elevationMeters[27] = 12;
  elevationMeters[55] = 30;
  const waterClass = Array.from({ length: 64 }, () => "none");
  waterClass[27] = "lake";
  waterClass[55] = "coast";
  return {
    format: "civic-foundry-terrain-v1",
    width,
    height,
    metersPerCell: 30,
    seed: 57,
    elevationMeters,
    waterClass,
  };
}

test("WLD-03 imports explicit elevation and water before generated physical and drainage data", () => {
  const file = exampleTerrainRaster();
  const parsed = terrainImport.parseTerrainRaster?.(JSON.stringify(file));
  assert.ok(parsed, "raster parser accepts the complete local file");
  const create = () =>
    new SimulationCore({
      seed: parsed.seed,
      startingFunds: 250000,
      scenarioWorld: parsed.scenario,
    });
  const core = create();
  assert.equal(core.world.scenarioId, "local-terrain-raster");
  assert.equal(core.world.terrain.getPhysical(0, 0).elevationMeters, -3);
  assert.equal(core.world.terrain.getPhysical(0, 0).surfaceWater, "none");
  assert.equal(core.terrain.isBuildable(0, 0), true);
  assert.equal(core.world.terrain.getPhysical(3, 3).elevationMeters, 12);
  assert.equal(core.world.terrain.getPhysical(3, 3).surfaceWater, "lake");
  assert.equal(core.terrain.isBuildable(3, 3), false);
  assert.equal(core.world.terrain.getPhysical(7, 6).surfaceWater, "coast");
  assert.ok(core.world.terrain.getPhysical(3, 2).slope > 0.1);
  const saved = serializeCore(core);
  assert.deepEqual(
    saved,
    serializeCore(create()),
    "same file/seed replays the world exactly",
  );
  assert.deepEqual(
    serializeCore(hydrateCore(saved)),
    saved,
    "save holds the canonical world only",
  );
  assert.equal("elevationMeters" in saved, false);
  assert.equal("scenario" in saved, false);
});

test("WLD-03 rejects ambiguous, oversized or incomplete rasters", () => {
  assert.equal(typeof terrainImport.parseTerrainRaster, "function");
  const file = exampleTerrainRaster();
  for (const unsafe of [
    { ...file, format: "unknown" },
    { ...file, width: 129 },
    { ...file, metersPerCell: 0 },
    { ...file, seed: 4.2 },
    { ...file, elevationMeters: file.elevationMeters.slice(1) },
    { ...file, elevationMeters: [null, ...file.elevationMeters.slice(1)] },
    { ...file, waterClass: ["wet", ...file.waterClass.slice(1)] },
    { ...file, waterClass: file.waterClass.map(() => "lake") },
  ])
    assert.throws(
      () => terrainImport.parseTerrainRaster(JSON.stringify(unsafe)),
      /raster|terrain|land|elevation|water/i,
    );
  assert.throws(
    () => terrainImport.parseTerrainRaster(" ".repeat(1024 * 1024 + 1)),
    /size/i,
  );
});

test("WLD-03 resamples a local raster while retaining extent and explicit water", () => {
  const parse = (input: unknown) =>
    terrainImport.parseTerrainRaster(JSON.stringify(input));
  const base = exampleTerrainRaster();
  const v2 = {
    ...base,
    format: "civic-foundry-terrain-v2",
    targetWidth: 16,
    targetHeight: 16,
  };
  assert.deepEqual(
    parse({ ...v2, targetWidth: 8, targetHeight: 8 }),
    parse(base),
  );
  const expanded = parse(v2);
  const grid = expanded.scenario.importedRaster!;
  assert.deepEqual(
    [
      expanded.width,
      expanded.height,
      expanded.metersPerCell,
      expanded.waterCells,
    ],
    [16, 16, 15, 8],
  );
  assert.deepEqual(grid.elevationMeters.slice(0, 4), [-3, -2.75, -2.25, -1.75]);
  assert.equal(grid.elevationMeters[15], 4);
  assert.equal(grid.waterClass[6 * 16 + 6], "lake");
  assert.equal(grid.waterClass[6 * 16 + 5], "none");
  for (const bad of [
    { ...v2, targetHeight: 15 },
    { ...v2, targetWidth: 0 },
    { ...v2, targetWidth: 129 },
    { ...v2, metersPerCell: 5 },
    { ...v2, crs: "EPSG:4326" },
  ])
    assert.throws(() => parse(bad), /target|unsupported/i);
  const down = {
    ...v2,
    width: 16,
    height: 16,
    targetWidth: 8,
    targetHeight: 8,
    elevationMeters: Array.from(
      { length: 256 },
      (_, i) => (i % 16) + Math.floor(i / 16),
    ),
    waterClass: Array.from({ length: 256 }, (_, i) =>
      i === 17 ? "river" : "none",
    ),
  };
  const small = parse(down);
  assert.equal(small.metersPerCell, 60);
  assert.equal(small.scenario.importedRaster!.elevationMeters[0], 1);
  assert.equal(small.scenario.importedRaster!.waterClass[0], "river");
  assert.throws(
    () => parse({ ...down, metersPerCell: 200 }),
    /target cell spacing/i,
  );
  const create = () =>
    new SimulationCore({
      seed: expanded.seed,
      startingFunds: 250000,
      scenarioWorld: expanded.scenario,
    });
  const saved = serializeCore(create());
  assert.deepEqual(serializeCore(create()), saved);
  assert.deepEqual(serializeCore(hydrateCore(saved)), saved);
});
