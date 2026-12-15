import assert from "node:assert/strict";
import { performance } from "node:perf_hooks";
import test, { describe } from "node:test";
import { BUILDING_VARIANTS } from "../src/data/buildings.ts";
import {
  hydrateCore,
  serializeCore,
  serializeCoreV7,
} from "../src/save/save.ts";
import { SeededRandom } from "../src/simulation/core/SeededRandom.ts";
import { SimulationCore } from "../src/simulation/core/SimulationCore.ts";
import { DevelopmentFeasibilitySystem } from "../src/simulation/development/DevelopmentFeasibilitySystem.ts";
import { type DevelopmentParcelContext } from "../src/simulation/development/DevelopmentTypes.ts";
import { RandomStreamRegistry } from "../src/simulation/kernel/RandomStreamRegistry.ts";
import { TreasurySystem } from "../src/simulation/treasury/TreasurySystem.ts";
import { WorldFoundation } from "../src/world/foundation/WorldFoundation.ts";
import { type ScenarioWorldDefinition } from "../src/world/generation/ScenarioWorldDefinition.ts";
import {
  resolveWorldGenerationConfig,
  WORLD_FORM_PRESETS,
  type WorldFormPreset,
} from "../src/world/generation/WorldGenerationConfig.ts";
import { generateWorldComponents } from "../src/world/generation/WorldGenerator.ts";
import { generateAdministrativeHierarchy } from "../src/world/geography/AdministrativeBoundaryGenerator.ts";
import { GeographyHierarchy } from "../src/world/geography/GeographyHierarchy.ts";
import {
  type GeographyEntity,
  type GeographyKind,
} from "../src/world/geography/GeographyTypes.ts";
import { GeometryIndex } from "../src/world/geometry/GeometryIndex.ts";
import {
  frontageOverlapLength,
  normalizePolygon,
  pointInPolygon,
  polygonArea,
  polygonBounds,
  polygonCentroid,
  polygonIntersectsBounds,
  polygonPerimeter,
} from "../src/world/geometry/PolygonMath.ts";
import {
  nearestPointOnSegment,
  pointOnSegment,
  polylineLength,
  segmentsIntersect,
} from "../src/world/geometry/SegmentMath.ts";
import { resolveDepressions } from "../src/world/hydrology/DepressionResolver.ts";
import { DrainageGraph } from "../src/world/hydrology/DrainageGraph.ts";
import { FloodModel } from "../src/world/hydrology/FloodModel.ts";
import { HydrologyModel } from "../src/world/hydrology/HydrologyModel.ts";
import {
  type ChannelSegment,
  D8_CLOCKWISE,
} from "../src/world/hydrology/HydrologyTypes.ts";
import { type Lot } from "../src/world/lots/LotSystem.ts";
import { RoadSystem } from "../src/world/roads/RoadSystem.ts";
import {
  calculateLandPreparationMultiplier,
  SOIL_PROPERTIES,
} from "../src/world/terrain/SoilModel.ts";
import { TerrainField } from "../src/world/terrain/TerrainField.ts";
import {
  generatePhysicalTerrain,
  type TerrainGenerationStreams,
} from "../src/world/terrain/TerrainGenerator.ts";
import {
  type TerrainCell,
  TerrainGrid,
} from "../src/world/terrain/TerrainGrid.ts";
import {
  type SoilClass,
  type TerrainPhysicalSample,
} from "../src/world/terrain/TerrainTypes.ts";

describe("world-cost-integration", () => {
  function flat(width = 8, height = 6): TerrainGrid {
    const cells: TerrainCell[] = Array.from({ length: width * height }, () => ({
      elevation: 0.5,
      water: false,
      buildable: true,
      biome: "grass",
    }));
    return new TerrainGrid(width, height, cells);
  }

  const context: DevelopmentParcelContext = {
    demand: 1,
    taxRate: 0.05,
    personAccessibility: 0.9,
    freightAccessibility: 0.8,
    serviceQuality: 0.9,
    neighborhoodQuality: 0.85,
    utilityRatio: 0.95,
    constructionCostIndex: 1,
    marketInterestRate: 0.06,
    zoningMaxIntensity: "high",
    marketPressure: 0.8,
    marketRentMultiplier: 1.1,
    marketVacancyRate: 0.08,
    landValueMultiplier: 1,
  };

  const residentialLow = BUILDING_VARIANTS.residential.find(
    (definition) => definition.intensity === "low",
  )!;

  function lotAt(x: number, y: number): Lot {
    return {
      id: `lot:${x},${y}`,
      x,
      y,
      zone: "residential",
      frontageRoadKey: `${x},${y + 1}`,
    };
  }

  test("RoadSystem sums terrain multipliers per new cell and rounds the total once", () => {
    const terrain = flat(3, 1);
    const treasury = new TreasurySystem(1_000);
    const multipliers = [1, 1.5, 2] as const;
    const roads = new RoadSystem(terrain, (x) => multipliers[x]!);
    const result = roads.placePath(
      [
        { x: 0, y: 0 },
        { x: 1, y: 0 },
        { x: 2, y: 0 },
      ],
      "local",
      treasury,
    );
    assert.deepEqual(result, { ok: true, cost: 180 });
    assert.equal(treasury.balance, 820);
  });

  test("direct terrain SimulationCore preserves exact legacy road cost", () => {
    const core = new SimulationCore({
      terrain: flat(),
      startingFunds: 1_000,
      seed: 7,
    });
    const result = core.buildRoad(
      [
        { x: 1, y: 2 },
        { x: 2, y: 2 },
        { x: 3, y: 2 },
      ],
      "local",
    );
    assert.equal(result.ok, true);
    assert.equal(result.cost, 120);
    assert.equal(core.treasury.balance, 880);
  });

  test("generated 1R preparation multiplier increases hard construction cost while legacy stays neutral", () => {
    const generated = new SimulationCore({
      width: 24,
      height: 16,
      seed: 42,
      worldConfig: { preset: "rolling_uplands" },
    });
    let candidate: { x: number; y: number; multiplier: number } | undefined;
    for (let y = 0; y < generated.terrain.height && !candidate; y++) {
      for (let x = 0; x < generated.terrain.width; x++) {
        if (!generated.terrain.isBuildable(x, y)) continue;
        const multiplier = generated.world.preparationMultiplierAt(x, y);
        if (multiplier > 1.05) {
          candidate = { x, y, multiplier };
          break;
        }
      }
    }
    assert.ok(
      candidate,
      "expected at least one buildable generated cell with non-neutral preparation cost",
    );

    const lot = lotAt(candidate.x, candidate.y);
    const raw = new DevelopmentFeasibilitySystem().evaluateLot(
      lot,
      [residentialLow],
      context,
    )[0]!;
    const terrainAware = generated.developmentFeasibility.evaluateLot(
      lot,
      [residentialLow],
      context,
    )[0]!;
    assert.ok(terrainAware.hardConstructionCost > raw.hardConstructionCost);

    const legacy = new SimulationCore({ terrain: flat(), seed: 42 });
    const legacyLot = lotAt(2, 2);
    const legacyRaw = new DevelopmentFeasibilitySystem().evaluateLot(
      legacyLot,
      [residentialLow],
      context,
    )[0]!;
    const legacyAware = legacy.developmentFeasibility.evaluateLot(
      legacyLot,
      [residentialLow],
      context,
    )[0]!;
    assert.equal(
      legacyAware.hardConstructionCost,
      legacyRaw.hardConstructionCost,
    );
  });

  test("invalid terrain road cost multiplier is rejected as configuration corruption", () => {
    const roads = new RoadSystem(flat(2, 1), () => Number.NaN);
    assert.throws(
      () =>
        roads.placePath([{ x: 0, y: 0 }], "local", new TreasurySystem(1_000)),
      /invalid road terrain cost multiplier/,
    );
  });
});

describe("world-flooding", () => {
  function field(centerSoil: SoilClass = "loam"): TerrainField {
    const samples: TerrainPhysicalSample[] = Array.from(
      { length: 9 },
      (_, index) => ({
        elevationMeters: [3, 2, 1, 3, 2, 1, 3, 2, 1][index]!,
        slope: 0.05,
        aspectRadians: 0,
        soilClass: index === 4 ? centerSoil : "loam",
        soilDepthMeters: 2,
        bearingCapacityKpa: 160,
        bedrockDepthMeters: 5,
        groundwaterDepthMeters: 3,
        vegetationClass: "grass",
        contaminationIndex: 0,
        landPreparationMultiplier: 1,
        surfaceWater: "none",
        buildable: true,
      }),
    );
    return TerrainField.fromSamples(3, 3, 30, samples);
  }
  function hydro(terrain: TerrainField): HydrologyModel {
    return HydrologyModel.build(
      terrain,
      new Float64Array([3, 2, 1, 3, 2, 1, 3, 2, 1]),
    );
  }
  const runoff = (result: ReturnType<FloodModel["run"]>) =>
    result.rainfallVolume - result.infiltrationVolume;

  test("zero rainfall produces exact zero flood state and balance", () => {
    const terrain = field();
    const result = new FloodModel().run(
      { id: "zero", rainfallMm: 0, durationHours: 2 },
      terrain,
      hydro(terrain),
    );
    assert.deepEqual(result.depthMeters, Array(9).fill(0));
    assert.equal(result.rainfallVolume, 0);
    assert.equal(result.infiltrationVolume, 0);
    assert.equal(result.balanceError, 0);
  });

  test("more rainfall cannot reduce runoff and repeated identical events are deterministic", () => {
    const terrain = field();
    const model = hydro(terrain);
    const flood = new FloodModel();
    const low = flood.run(
      { id: "low", rainfallMm: 40, durationHours: 2 },
      terrain,
      model,
    );
    const high = flood.run(
      { id: "high", rainfallMm: 80, durationHours: 2 },
      terrain,
      model,
    );
    assert.ok(runoff(high) >= runoff(low));
    assert.deepEqual(
      flood.run(
        { id: "high", rainfallMm: 80, durationHours: 2 },
        terrain,
        model,
      ),
      high,
    );
    assert.equal(
      high.depthMeters.every((value) => Number.isFinite(value) && value >= 0),
      true,
    );
  });

  test("clay infiltrates less than gravel under the same storm", () => {
    const clay = field("clay");
    const gravel = field("gravel");
    const flood = new FloodModel();
    const clayResult = flood.run(
      { id: "soil", rainfallMm: 80, durationHours: 2 },
      clay,
      hydro(clay),
    );
    const gravelResult = flood.run(
      { id: "soil", rainfallMm: 80, durationHours: 2 },
      gravel,
      hydro(gravel),
    );
    assert.ok(clayResult.infiltrationVolume < gravelResult.infiltrationVolume);
  });

  test("impervious surface reduces infiltration and every event closes its water balance", () => {
    const terrain = field();
    const model = hydro(terrain);
    const flood = new FloodModel();
    const natural = flood.run(
      { id: "surface", rainfallMm: 80, durationHours: 2 },
      terrain,
      model,
    );
    const paved = flood.run(
      { id: "surface", rainfallMm: 80, durationHours: 2 },
      terrain,
      model,
      { imperviousFractionAt: () => 1 },
    );
    assert.ok(paved.infiltrationVolume < natural.infiltrationVolume);
    for (const result of [natural, paved]) {
      const tolerance = Math.max(1e-9, result.rainfallVolume * 1e-9);
      assert.ok(
        Math.abs(result.balanceError) <= tolerance,
        `balance ${result.balanceError}`,
      );
    }
  });
});

describe("world-foundation-integration", () => {
  function flatTerrain(width = 8, height = 6): TerrainGrid {
    const cells: TerrainCell[] = Array.from({ length: width * height }, () => ({
      elevation: 0.5,
      water: false,
      buildable: true,
      biome: "grass",
    }));
    return new TerrainGrid(width, height, cells);
  }

  test("direct terrain construction stays exact and emits no world generation or migration diagnostic", () => {
    const terrain = flatTerrain();
    const before = terrain.snapshot();
    const core = new SimulationCore({ terrain, seed: 17 });
    assert.equal(core.world.mode, "legacy-explicit");
    assert.deepEqual(core.terrain.snapshot(), before);
    assert.equal(core.world.preparationMultiplierAt(2, 2), 1);
    assert.equal(core.terrain.isBuildable(2, 2), true);
    assert.deepEqual(
      core.kernel.events
        .list()
        .filter((event) => event.type.startsWith("World")),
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
            event.type === "WorldMigratedTo1R" ||
            event.type === "WorldGenerated",
        ),
      false,
    );
  });
});

describe("world-generation", () => {
  function streams(seed: number): TerrainGenerationStreams {
    const registry = new RandomStreamRegistry(seed);
    return {
      topography: registry.stream("world.topography"),
      soils: registry.stream("world.soils"),
      groundwater: registry.stream("world.groundwater"),
      vegetation: registry.stream("world.vegetation"),
    };
  }

  test("generation config validates dimensions and exposes exactly six presets", () => {
    assert.deepEqual(WORLD_FORM_PRESETS, [
      "plain",
      "river_valley",
      "basin",
      "rolling_uplands",
      "ridge_edge",
      "coastal_lowland",
    ]);
    assert.deepEqual(
      resolveWorldGenerationConfig({
        width: 20,
        height: 14,
        metersPerCell: 25,
        preset: "plain",
      }),
      { width: 20, height: 14, metersPerCell: 25, preset: "plain" },
    );
    assert.throws(() => resolveWorldGenerationConfig({ width: 0 }), /width/);
    assert.throws(
      () => resolveWorldGenerationConfig({ metersPerCell: -1 }),
      /metersPerCell/,
    );
  });

  test("same seed and config produce byte-equivalent physical terrain while different seeds differ", () => {
    const config = resolveWorldGenerationConfig({
      width: 24,
      height: 16,
      preset: "rolling_uplands",
    });
    const a = generatePhysicalTerrain(
      config,
      streams(42),
    ).snapshotAuthoritative();
    const b = generatePhysicalTerrain(
      config,
      streams(42),
    ).snapshotAuthoritative();
    const c = generatePhysicalTerrain(
      config,
      streams(43),
    ).snapshotAuthoritative();
    assert.deepEqual(a, b);
    assert.notDeepEqual(
      a.samples.map((s) => s.elevationMeters),
      c.samples.map((s) => s.elevationMeters),
    );
  });

  test("all six presets produce finite playable physical terrain with zero generated contamination", () => {
    for (const preset of WORLD_FORM_PRESETS) {
      const config = resolveWorldGenerationConfig({
        width: 28,
        height: 18,
        preset,
      });
      const field = generatePhysicalTerrain(
        config,
        streams(100 + WORLD_FORM_PRESETS.indexOf(preset)),
      );
      let buildable = 0;
      for (const sample of field.snapshotAuthoritative().samples) {
        for (const value of [
          sample.elevationMeters,
          sample.slope,
          sample.aspectRadians,
          sample.soilDepthMeters,
          sample.bearingCapacityKpa,
          sample.bedrockDepthMeters,
          sample.groundwaterDepthMeters,
          sample.landPreparationMultiplier,
        ])
          assert.ok(Number.isFinite(value));
        assert.equal(sample.contaminationIndex, 0);
        if (sample.buildable) buildable++;
      }
      const fraction = buildable / (config.width * config.height);
      assert.ok(fraction > 0.25, `${preset} buildable fraction ${fraction}`);
      assert.ok(fraction <= 1);
      if (preset === "coastal_lowland")
        assert.ok(fraction < 0.95, `coastal buildable fraction ${fraction}`);
    }
  });

  test("named RNG streams isolate vegetation draws from topography, soil, and groundwater", () => {
    const config = resolveWorldGenerationConfig({
      width: 20,
      height: 12,
      preset: "river_valley",
    });
    const normal = streams(987);
    const perturbed = streams(987);
    for (let i = 0; i < 100; i++) perturbed.vegetation.next();
    const a = generatePhysicalTerrain(config, normal).snapshotAuthoritative();
    const b = generatePhysicalTerrain(
      config,
      perturbed,
    ).snapshotAuthoritative();
    assert.deepEqual(
      a.samples.map((s) => [
        s.elevationMeters,
        s.slope,
        s.soilClass,
        s.groundwaterDepthMeters,
      ]),
      b.samples.map((s) => [
        s.elevationMeters,
        s.slope,
        s.soilClass,
        s.groundwaterDepthMeters,
      ]),
    );
    assert.notDeepEqual(
      a.samples.map((s) => s.vegetationClass),
      b.samples.map((s) => s.vegetationClass),
    );
  });
});

describe("world-generation-scenario", () => {
  const lake = normalizePolygon([
    { x: 5, y: 0 },
    { x: 8, y: 0 },
    { x: 8, y: 6 },
    { x: 5, y: 6 },
  ]);
  const dirty = normalizePolygon([
    { x: 0, y: 0 },
    { x: 2, y: 0 },
    { x: 2, y: 2 },
    { x: 0, y: 2 },
  ]);
  const clay = normalizePolygon([
    { x: 2, y: 2 },
    { x: 5, y: 2 },
    { x: 5, y: 5 },
    { x: 2, y: 5 },
  ]);
  const scenario: ScenarioWorldDefinition = {
    id: "authored",
    generation: { preset: "basin" },
    elevationOverrides: [{ x: 2, y: 2, elevationMeters: 17 }],
    permanentWaterPolygons: [{ class: "lake", polygon: lake }],
    soilRegions: [{ soilClass: "clay", polygon: clay }],
    groundwaterRegions: [{ depthMeters: 0.4, polygon: clay }],
    contaminationRegions: [{ index: 0.7, polygon: dirty }],
  };

  test("scenario generation settings and physical overrides take precedence over generated terrain", () => {
    const base = resolveWorldGenerationConfig({
      width: 8,
      height: 6,
      preset: "plain",
    });
    const g = generateWorldComponents(
      77,
      base,
      new RandomStreamRegistry(77),
      scenario,
    );
    assert.equal(g.config.preset, "basin");
    assert.equal(g.scenarioId, "authored");
    assert.equal(g.terrain.getPhysical(2, 2).elevationMeters, 17);
    assert.equal(g.terrain.getPhysical(3, 3).soilClass, "clay");
    assert.equal(g.terrain.getPhysical(3, 3).groundwaterDepthMeters, 0.4);
    assert.equal(g.terrain.getPhysical(0, 0).contaminationIndex, 0.7);
    assert.equal(g.terrain.getPhysical(6, 2).surfaceWater, "lake");
    assert.equal(g.terrain.getPhysical(6, 2).buildable, false);
  });

  test("generated worlds keep contamination zero unless a scenario authors it", () => {
    const c = resolveWorldGenerationConfig({
      width: 8,
      height: 6,
      preset: "plain",
    });
    const g = generateWorldComponents(77, c, new RandomStreamRegistry(77));
    assert.equal(
      g.terrain
        .snapshotAuthoritative()
        .samples.every((s) => s.contaminationIndex === 0),
      true,
    );
  });

  test("same seed plus scenario is byte-equivalent", () => {
    const c = resolveWorldGenerationConfig({
      width: 8,
      height: 6,
      preset: "plain",
    });
    const a = generateWorldComponents(
      42,
      c,
      new RandomStreamRegistry(42),
      scenario,
    );
    const b = generateWorldComponents(
      42,
      c,
      new RandomStreamRegistry(42),
      scenario,
    );
    assert.deepEqual(
      a.terrain.snapshotAuthoritative(),
      b.terrain.snapshotAuthoritative(),
    );
    assert.deepEqual(
      a.hydrology.snapshotAuthoritative(),
      b.hydrology.snapshotAuthoritative(),
    );
    assert.deepEqual(a.geography.snapshot(), b.geography.snapshot());
  });

  test("malformed scenario overrides are rejected before generation completes", () => {
    const c = resolveWorldGenerationConfig({ width: 8, height: 6 });
    assert.throws(
      () =>
        generateWorldComponents(1, c, new RandomStreamRegistry(1), {
          id: "bad",
          elevationOverrides: [{ x: 99, y: 0, elevationMeters: 1 }],
        }),
      /out of bounds/,
    );
    assert.throws(
      () =>
        generateWorldComponents(1, c, new RandomStreamRegistry(1), {
          id: "bad-root",
          rootBoundary: normalizePolygon([
            { x: 0, y: 0 },
            { x: 1, y: 0 },
            { x: 1, y: 1 },
            { x: 0, y: 1 },
          ]),
        }),
      /root boundary/,
    );
  });
});

describe("world-geography", () => {
  const poly = (x0: number, y0: number, x1: number, y1: number) =>
    normalizePolygon([
      { x: x0, y: y0 },
      { x: x1, y: y0 },
      { x: x1, y: y1 },
      { x: x0, y: y1 },
    ]);
  const root = normalizePolygon([
    { x: 0, y: 0 },
    { x: 20, y: 0 },
    { x: 20, y: 12 },
    { x: 0, y: 12 },
  ]);

  function validEntities(): GeographyEntity[] {
    return [
      {
        id: "region:0",
        kind: "region",
        parentId: null,
        boundary: root,
        sortKey: "000",
      },
      {
        id: "municipality:region:0:000",
        kind: "municipality",
        parentId: "region:0",
        boundary: root,
        sortKey: "000",
      },
      {
        id: "district:municipality:region:0:000:000",
        kind: "district",
        parentId: "municipality:region:0:000",
        boundary: poly(0, 0, 20, 12),
        sortKey: "000",
      },
      {
        id: "neighborhood:district:municipality:region:0:000:000:000",
        kind: "neighborhood",
        parentId: "district:municipality:region:0:000:000",
        boundary: poly(0, 0, 20, 12),
        sortKey: "000",
      },
      {
        id: "block:neighborhood:district:municipality:region:0:000:000:000:000",
        kind: "block",
        parentId: "neighborhood:district:municipality:region:0:000:000:000",
        boundary: poly(0, 0, 10, 12),
        sortKey: "000",
      },
      {
        id: "block:neighborhood:district:municipality:region:0:000:000:000:001",
        kind: "block",
        parentId: "neighborhood:district:municipality:region:0:000:000:000",
        boundary: poly(10, 0, 20, 12),
        sortKey: "001",
      },
    ];
  }

  test("hierarchy validates parent chain and resolves deepest entity", () => {
    const hierarchy = new GeographyHierarchy(validEntities());
    assert.equal(hierarchy.list("region").length, 1);
    assert.equal(hierarchy.childrenOf("region:0")[0]?.kind, "municipality");
    assert.equal(
      hierarchy.parentOf("municipality:region:0:000")?.id,
      "region:0",
    );
    assert.equal(hierarchy.entityAt({ x: 3, y: 3 })?.kind, "block");
    assert.equal(
      hierarchy.entityAt({ x: 3, y: 3 }, "district")?.kind,
      "district",
    );
    assert.deepEqual(
      GeographyHierarchy.restore(hierarchy.snapshot()).snapshot(),
      hierarchy.snapshot(),
    );
  });

  test("hierarchy rejects multiple roots, orphans, wrong parent kinds, and sibling overlap", () => {
    assert.throws(
      () =>
        new GeographyHierarchy([
          ...validEntities(),
          {
            id: "region:1",
            kind: "region",
            parentId: null,
            boundary: poly(30, 0, 40, 10),
            sortKey: "001",
          },
        ]),
      /one region root/,
    );
    const orphan = validEntities();
    orphan[1] = { ...orphan[1]!, parentId: "missing" };
    assert.throws(() => new GeographyHierarchy(orphan), /orphan/);
    const wrong = validEntities();
    wrong[2] = { ...wrong[2]!, parentId: "region:0" };
    assert.throws(() => new GeographyHierarchy(wrong), /parent kind/);
    const overlap = validEntities();
    overlap[5] = { ...overlap[5]!, boundary: poly(9, 0, 20, 12) };
    assert.throws(() => new GeographyHierarchy(overlap), /sibling overlap/);
  });

  test("hierarchy rejects cycles and children outside parents", () => {
    const cycle = validEntities();
    cycle[1] = { ...cycle[1]!, parentId: cycle[2]!.id };
    cycle[2] = { ...cycle[2]!, parentId: cycle[1]!.id };
    assert.throws(() => new GeographyHierarchy(cycle), /parent kind|cycle/);
    const outside = validEntities();
    outside[4] = { ...outside[4]!, boundary: poly(-1, 0, 10, 12) };
    assert.throws(() => new GeographyHierarchy(outside), /outside parent/);
  });

  test("generated hierarchy is same-seed deterministic with stable ids and irregular boundaries", () => {
    const a = generateAdministrativeHierarchy(root, new SeededRandom(77));
    const b = generateAdministrativeHierarchy(root, new SeededRandom(77));
    assert.deepEqual(a, b);
    const hierarchy = new GeographyHierarchy(a);
    assert.equal(hierarchy.list("region").length, 1);
    assert.equal(hierarchy.list("municipality").length, 1);
    assert.ok(
      hierarchy.list("district").length >= 2 &&
        hierarchy.list("district").length <= 4,
    );
    assert.ok(
      hierarchy.list("neighborhood").length >=
        hierarchy.list("district").length * 2,
    );
    assert.ok(
      hierarchy.list("block").length >=
        hierarchy.list("neighborhood").length * 2,
    );
    assert.equal(new Set(a.map((entity) => entity.id)).size, a.length);
    assert.ok(
      a
        .filter(
          (e) =>
            e.kind === "district" ||
            e.kind === "neighborhood" ||
            e.kind === "block",
        )
        .some((e) =>
          e.boundary.points.some(
            (p) => !Number.isInteger(p.x) || !Number.isInteger(p.y),
          ),
        ),
    );
  });
});

describe("world-geometry", () => {
  const rectangle = normalizePolygon([
    { x: 0, y: 0 },
    { x: 4, y: 0 },
    { x: 4, y: 3 },
    { x: 0, y: 3 },
  ]);

  test("polygon math normalizes winding and returns exact rectangle measures", () => {
    assert.equal(polygonArea(rectangle), 12);
    assert.equal(polygonPerimeter(rectangle), 14);
    assert.deepEqual(polygonCentroid(rectangle), { x: 2, y: 1.5 });
    assert.deepEqual(polygonBounds(rectangle), {
      minX: 0,
      minY: 0,
      maxX: 4,
      maxY: 3,
    });
    assert.equal(pointInPolygon({ x: 4, y: 1 }, rectangle), true);
    assert.equal(pointInPolygon({ x: 5, y: 1 }, rectangle), false);
  });

  test("clockwise input is normalized to canonical counter-clockwise winding", () => {
    const polygon = normalizePolygon([
      { x: 0, y: 0 },
      { x: 0, y: 2 },
      { x: 2, y: 2 },
      { x: 2, y: 0 },
    ]);
    assert.deepEqual(polygon.points, [
      { x: 2, y: 0 },
      { x: 2, y: 2 },
      { x: 0, y: 2 },
      { x: 0, y: 0 },
    ]);
  });

  test("duplicate terminal vertex is removed but internal duplicate and zero area are rejected", () => {
    const polygon = normalizePolygon([
      { x: 0, y: 0 },
      { x: 2, y: 0 },
      { x: 0, y: 2 },
      { x: 0, y: 0 },
    ]);
    assert.equal(polygon.points.length, 3);
    assert.throws(
      () =>
        normalizePolygon([
          { x: 0, y: 0 },
          { x: 2, y: 0 },
          { x: 0, y: 0 },
          { x: 0, y: 2 },
        ]),
      /duplicate/,
    );
    assert.throws(
      () =>
        normalizePolygon([
          { x: 0, y: 0 },
          { x: 1, y: 1 },
          { x: 2, y: 2 },
        ]),
      /zero area/,
    );
  });

  test("self-intersecting and non-finite polygons are rejected", () => {
    assert.throws(
      () =>
        normalizePolygon([
          { x: 0, y: 0 },
          { x: 2, y: 2 },
          { x: 0, y: 2 },
          { x: 2, y: 0 },
        ]),
      /self-intersection/,
    );
    assert.throws(
      () =>
        normalizePolygon([
          { x: 0, y: 0 },
          { x: Number.NaN, y: 0 },
          { x: 0, y: 1 },
        ]),
      /finite/,
    );
  });

  test("segment math handles crossings, endpoints, point membership, projection, and polyline length", () => {
    assert.equal(
      segmentsIntersect(
        { a: { x: 0, y: 0 }, b: { x: 2, y: 2 } },
        { a: { x: 0, y: 2 }, b: { x: 2, y: 0 } },
      ),
      true,
    );
    assert.equal(
      segmentsIntersect(
        { a: { x: 0, y: 0 }, b: { x: 2, y: 0 } },
        { a: { x: 2, y: 0 }, b: { x: 3, y: 1 } },
      ),
      true,
    );
    assert.equal(
      pointOnSegment({ x: 1, y: 0 }, { a: { x: 0, y: 0 }, b: { x: 2, y: 0 } }),
      true,
    );
    assert.deepEqual(
      nearestPointOnSegment(
        { x: 3, y: 1 },
        { a: { x: 0, y: 0 }, b: { x: 2, y: 0 } },
      ),
      { x: 2, y: 0 },
    );
    assert.equal(
      polylineLength({
        points: [
          { x: 0, y: 0 },
          { x: 3, y: 4 },
          { x: 6, y: 4 },
        ],
      }),
      8,
    );
  });

  test("bounds intersection and frontage overlap are deterministic", () => {
    assert.equal(
      polygonIntersectsBounds(rectangle, {
        minX: 3.5,
        minY: 2.5,
        maxX: 5,
        maxY: 4,
      }),
      true,
    );
    assert.equal(
      polygonIntersectsBounds(rectangle, {
        minX: 5,
        minY: 5,
        maxX: 6,
        maxY: 6,
      }),
      false,
    );
    assert.equal(
      frontageOverlapLength(rectangle, {
        points: [
          { x: 1, y: 0 },
          { x: 3, y: 0 },
        ],
      }),
      2,
    );
    assert.equal(
      frontageOverlapLength(rectangle, {
        points: [
          { x: -1, y: 0 },
          { x: 1, y: 0 },
        ],
      }),
      1,
    );
    assert.equal(
      frontageOverlapLength(rectangle, {
        points: [
          { x: 1, y: 1 },
          { x: 3, y: 1 },
        ],
      }),
      0,
    );
    assert.equal(
      frontageOverlapLength(rectangle, {
        points: [
          { x: -1, y: 0 },
          { x: 2, y: 0 },
          { x: 5, y: 0 },
        ],
      }),
      4,
    );
  });
});

describe("world-hydrology", () => {
  function traceToOutlet(
    graph: DrainageGraph,
    start: number,
    limit: number,
  ): number {
    const seen = new Set<number>();
    let current = start;
    for (let step = 0; step < limit; step++) {
      if (seen.has(current)) throw new Error(`receiver cycle at ${current}`);
      seen.add(current);
      const next = graph.receiverIndex(current);
      if (next === null) return current;
      current = next;
    }
    throw new Error("receiver path did not reach outlet");
  }

  test("D8 clockwise precedence is locked and equal downhill gradients choose north first", () => {
    assert.deepEqual(D8_CLOCKWISE, [
      [0, -1],
      [1, -1],
      [1, 0],
      [1, 1],
      [0, 1],
      [-1, 1],
      [-1, 0],
      [-1, -1],
    ]);
    const elevation = new Float64Array([9, 4, 9, 4, 5, 4, 9, 4, 9]);
    const graph = DrainageGraph.build(3, 3, elevation, new Uint8Array(9));
    assert.equal(graph.receiverIndex(4), 1);
  });

  test("priority flood fills an enclosed pit to its lowest spill elevation without mutating inputs", () => {
    const raw = new Float64Array([
      10, 10, 10, 10, 10, 10, 8, 8, 8, 10, 10, 8, 1, 8, 7, 10, 8, 8, 8, 10, 10,
      10, 10, 10, 10,
    ]);
    const water = new Uint8Array(25);
    const rawBefore = new Float64Array(raw);
    const waterBefore = new Uint8Array(water);
    const first = resolveDepressions(5, 5, raw, water);
    const second = resolveDepressions(5, 5, raw, water);
    assert.deepEqual(raw, rawBefore);
    assert.deepEqual(water, waterBefore);
    assert.deepEqual(first, second);
    assert.equal(first[12], 8);
    assert.equal(first[14], 7);
  });

  test("permanent water and all boundary cells are explicit outlets", () => {
    const elevation = new Float64Array([
      9, 8, 7, 6, 8, 7, 6, 5, 7, 6, 5, 4, 6, 5, 4, 3,
    ]);
    const water = new Uint8Array(16);
    water[5] = 1;
    const graph = DrainageGraph.build(4, 4, elevation, water);
    const outlets = new Set(graph.listOutlets());
    for (let y = 0; y < 4; y++)
      for (let x = 0; x < 4; x++) {
        const index = y * 4 + x;
        if (x === 0 || y === 0 || x === 3 || y === 3)
          assert.ok(outlets.has(index), `boundary ${index}`);
      }
    assert.ok(outlets.has(5));
    assert.equal(graph.receiverIndex(5), null);
  });

  test("conditioned receiver graph never climbs and every cell reaches an outlet without cycles", () => {
    const raw = new Float64Array([
      12, 12, 12, 12, 12, 12, 9, 9, 9, 12, 12, 9, 2, 9, 8, 12, 9, 9, 9, 12, 12,
      12, 12, 12, 12,
    ]);
    const water = new Uint8Array(25);
    const conditioned = resolveDepressions(5, 5, raw, water);
    const graph = DrainageGraph.build(5, 5, conditioned, water);
    for (let index = 0; index < conditioned.length; index++) {
      const receiver = graph.receiverIndex(index);
      if (receiver !== null)
        assert.ok(
          conditioned[receiver]! <= conditioned[index]! + 1e-9,
          `${index} -> ${receiver}`,
        );
      const outlet = traceToOutlet(graph, index, conditioned.length + 1);
      assert.ok(graph.listOutlets().includes(outlet));
    }
    assert.equal(graph.topologicalOrder().length, conditioned.length);
    assert.equal(new Set(graph.topologicalOrder()).size, conditioned.length);
  });

  test("flat routing is deterministic and drains toward a lower exit instead of forming cycles", () => {
    const elevation = new Float64Array([
      6, 6, 6, 6, 6, 6, 5, 5, 5, 4, 6, 5, 5, 5, 4, 6, 5, 5, 5, 4, 6, 6, 6, 6, 6,
    ]);
    const water = new Uint8Array(25);
    const a = DrainageGraph.build(5, 5, elevation, water);
    const b = DrainageGraph.build(5, 5, elevation, water);
    assert.deepEqual(a.snapshotReceivers(), b.snapshotReceivers());
    for (const index of [6, 7, 8, 11, 12, 13, 16, 17, 18])
      traceToOutlet(a, index, 26);
    assert.notEqual(a.receiverIndex(12), null);
  });
});

describe("world-hydrology-model", () => {
  function funnelTerrain(
    width = 7,
    height = 7,
  ): { terrain: TerrainField; conditioned: Float64Array } {
    const samples: TerrainPhysicalSample[] = [];
    const elevation = new Float64Array(width * height);
    for (let y = 0; y < height; y++) {
      for (let x = 0; x < width; x++) {
        const e = 100 + Math.abs(x - 3) * 10 + (height - 1 - y);
        elevation[y * width + x] = e;
        samples.push({
          elevationMeters: e,
          slope: 0.05,
          aspectRadians: 0,
          soilClass: "loam",
          soilDepthMeters: 2,
          bearingCapacityKpa: 160,
          bedrockDepthMeters: 5,
          groundwaterDepthMeters: 3,
          vegetationClass: "grass",
          contaminationIndex: 0,
          landPreparationMultiplier: 1,
          surfaceWater: "none",
          buildable: true,
        });
      }
    }
    return {
      terrain: TerrainField.fromSamples(width, height, 30, samples),
      conditioned: elevation,
    };
  }

  test("hydrology model assigns every cell to one watershed and conserves accumulation downstream", () => {
    const { terrain, conditioned } = funnelTerrain();
    const model = HydrologyModel.build(terrain, conditioned);
    const snapshot = model.snapshotAuthoritative();
    assert.equal(snapshot.watershedIds.length, 49);
    assert.equal(
      snapshot.watershedIds.every((id) => id.length > 0),
      true,
    );
    assert.equal(
      snapshot.watersheds.reduce((sum, item) => sum + item.memberCount, 0),
      49,
    );
    for (let index = 0; index < snapshot.receiver.length; index++) {
      const receiver = snapshot.receiver[index];
      if (receiver !== null && receiver !== undefined) {
        assert.ok(
          snapshot.flowAccumulation[receiver]! >=
            snapshot.flowAccumulation[index]!,
        );
      }
    }
  });

  test("terrain-derived channels follow drainage receivers and include the high-accumulation trunk", () => {
    const { terrain, conditioned } = funnelTerrain();
    const model = HydrologyModel.build(terrain, conditioned);
    const snapshot = model.snapshotAuthoritative();
    assert.ok(snapshot.channels.length > 0);
    for (const channel of snapshot.channels)
      assert.equal(channel.toIndex, snapshot.receiver[channel.fromIndex]);
    assert.ok(snapshot.channels.some((channel) => channel.accumulation >= 12));
  });

  test("static flood susceptibility is higher in the convergent lowland than on a ridge cell", () => {
    const { terrain, conditioned } = funnelTerrain();
    const model = HydrologyModel.build(terrain, conditioned);
    const lowland = model.sampleAt(3, 5);
    const ridge = model.sampleAt(1, 1);
    assert.ok(lowland.flowAccumulation > ridge.flowAccumulation);
    assert.ok(lowland.floodSusceptibility > ridge.floodSusceptibility);
    assert.ok(
      lowland.floodSusceptibility >= 0 && lowland.floodSusceptibility <= 1,
    );
  });

  test("hydrology snapshot restores exactly", () => {
    const { terrain, conditioned } = funnelTerrain();
    const snapshot = HydrologyModel.build(
      terrain,
      conditioned,
    ).snapshotAuthoritative();
    const restored = HydrologyModel.restore(snapshot);
    assert.deepEqual(restored.snapshotAuthoritative(), snapshot);
  });
});

describe("world-performance", () => {
  const WIDTH = 96;
  const HEIGHT = 64;
  const QUERY_COUNT = 10_000;
  const DIRECT_SAMPLE_COUNT = 500;
  const QUERY_KINDS = Object.freeze([
    "block",
    "neighborhood",
    "district",
  ] as const satisfies readonly GeographyKind[]);

  function generatedWorld(
    seed: number,
    preset: WorldFormPreset,
  ): WorldFoundation {
    const config = resolveWorldGenerationConfig({
      width: WIDTH,
      height: HEIGHT,
      preset,
    });
    return WorldFoundation.generate({
      seed,
      config,
      randomRegistry: new RandomStreamRegistry(seed),
    });
  }

  function queryPoints(): readonly Readonly<{ x: number; y: number }>[] {
    return Object.freeze(
      Array.from({ length: QUERY_COUNT }, (_, index) =>
        Object.freeze({
          x: ((index * 37) % WIDTH) + 0.5,
          y: ((index * 53) % HEIGHT) + 0.5,
        }),
      ),
    );
  }

  test("1R spatial index resolves 10,000 hierarchy queries within the acceptance budget and matches direct hierarchy lookups", () => {
    const world = generatedWorld(14_041, "rolling_uplands");
    const points = queryPoints();

    const startedAt = performance.now();
    for (const point of points) {
      for (const kind of QUERY_KINDS) {
        const indexed = world.spatialIndex.entitiesAt(point, kind);
        assert.equal(
          indexed.length,
          1,
          `expected one ${kind} at ${point.x},${point.y}`,
        );
      }
    }
    const indexedElapsedMs = performance.now() - startedAt;
    assert.ok(
      indexedElapsedMs < 2500,
      `10,000 indexed hierarchy queries took ${indexedElapsedMs.toFixed(2)}ms`,
    );

    for (const point of points.slice(0, DIRECT_SAMPLE_COUNT)) {
      for (const kind of QUERY_KINDS) {
        const indexedIds = world.spatialIndex
          .entitiesAt(point, kind)
          .map((entity) => entity.id);
        const direct = world.geography.entityAt(point, kind);
        assert.deepEqual(
          indexedIds,
          direct ? [direct.id] : [],
          `indexed/direct mismatch for ${kind} at ${point.x},${point.y}`,
        );
      }
    }

    console.log("WORLD_SPATIAL_INDEX_PERF", {
      queryCount: QUERY_COUNT,
      kinds: QUERY_KINDS.length,
      indexedElapsedMs,
    });
  });

  test("all six 1R world presets generate finite valid 96x64 worlds", () => {
    const diagnostics: Record<
      string,
      Readonly<{ elapsedMs: number; watersheds: number; channels: number }>
    > = {};

    for (const [index, preset] of WORLD_FORM_PRESETS.entries()) {
      const seed = 20_000 + index;
      const startedAt = performance.now();
      const world = generatedWorld(seed, preset);
      const elapsedMs = performance.now() - startedAt;
      const diagnostic = world.diagnosticSnapshot();

      assert.equal(world.terrain.width, WIDTH);
      assert.equal(world.terrain.height, HEIGHT);
      assert.equal(world.mode, "generated-1r");
      assert.ok(Number.isFinite(elapsedMs) && elapsedMs >= 0);
      assert.ok(diagnostic.watersheds > 0);
      assert.ok(diagnostic.channels >= 0);
      assert.equal(world.geography.list("region").length, 1);
      assert.ok(world.geography.list("municipality").length > 0);
      assert.ok(world.geography.list("district").length > 0);
      assert.ok(world.geography.list("neighborhood").length > 0);
      assert.ok(world.geography.list("block").length > 0);

      const sample = world.terrainSampleAt(
        (index * 17) % WIDTH,
        (index * 23) % HEIGHT,
      );
      assert.ok(Number.isFinite(sample.elevationMeters));
      assert.ok(Number.isFinite(sample.slope));
      assert.ok(Number.isFinite(sample.landPreparationMultiplier));

      diagnostics[preset] = Object.freeze({
        elapsedMs,
        watersheds: diagnostic.watersheds,
        channels: diagnostic.channels,
      });
    }

    console.log("WORLD_PRESET_GENERATION_DIAGNOSTICS", diagnostics);
  });

  test("5,000 ordinary simulation ticks leave the generated authoritative world unchanged", () => {
    const core = new SimulationCore({
      width: 24,
      height: 16,
      seed: 51_000,
      worldConfig: { preset: "basin" },
    });
    const before = core.world.snapshotAuthoritative();

    core.step(5000);

    assert.deepEqual(core.world.snapshotAuthoritative(), before);
  });
});

describe("world-spatial-index", () => {
  const poly = (x0: number, y0: number, x1: number, y1: number) =>
    normalizePolygon([
      { x: x0, y: y0 },
      { x: x1, y: y0 },
      { x: x1, y: y1 },
      { x: x0, y: y1 },
    ]);
  const entities: GeographyEntity[] = [
    {
      id: "region:0",
      kind: "region",
      parentId: null,
      boundary: poly(0, 0, 20, 12),
      sortKey: "0",
    },
    {
      id: "district:0",
      kind: "district",
      parentId: "region:0",
      boundary: poly(2, 2, 18, 10),
      sortKey: "1",
    },
    {
      id: "block:a",
      kind: "block",
      parentId: "district:0",
      boundary: poly(4, 4, 10, 8),
      sortKey: "2a",
    },
    {
      id: "block:b",
      kind: "block",
      parentId: "district:0",
      boundary: poly(10, 4, 16, 8),
      sortKey: "2b",
    },
  ];
  const channels: ChannelSegment[] = [
    {
      id: "channel:000021",
      fromIndex: 21,
      toIndex: 22,
      accumulation: 20,
      capacityVolumeM3: 50,
    },
  ];
  const DEPTH = {
    region: 0,
    municipality: 1,
    district: 2,
    neighborhood: 3,
    block: 4,
  } as const;
  const points = [
    { id: "p:c", point: { x: 7, y: 6 }, category: "facility" },
    { id: "p:a", point: { x: 6, y: 6 }, category: "facility" },
    { id: "p:b", point: { x: 6, y: 7 }, category: "shop" },
    { id: "p:d", point: { x: 15, y: 6 }, category: "facility" },
  ];

  function build(order = entities): GeometryIndex {
    const index = new GeometryIndex({ minX: 0, minY: 0, maxX: 20, maxY: 12 });
    index.rebuild(order, channels, points);
    return index;
  }

  test("entitiesAt matches exact polygon containment and resolves deepest kind then id on boundaries", () => {
    const index = build();
    const query = { x: 10, y: 6 };
    const actual = index.entitiesAt(query).map((e) => e.id);
    const direct = entities
      .filter((e) => pointInPolygon(query, e.boundary, true))
      .sort((a, b) => DEPTH[b.kind] - DEPTH[a.kind] || a.id.localeCompare(b.id))
      .map((e) => e.id);
    assert.deepEqual(actual, direct);
    assert.deepEqual(actual.slice(0, 2), ["block:a", "block:b"]);
  });

  test("nearby points sort by distance then id and support category filtering", () => {
    const index = build();
    assert.deepEqual(
      index.nearbyPoints({ x: 6, y: 6 }, 2).map((p) => p.id),
      ["p:a", "p:b", "p:c"],
    );
    assert.deepEqual(
      index.nearbyPoints({ x: 6, y: 6 }, 2, "facility").map((p) => p.id),
      ["p:a", "p:c"],
    );
  });

  test("query ordering and results are invariant to rebuild input order", () => {
    const a = build();
    const b = build([...entities].reverse());
    assert.deepEqual(
      a.queryBounds({ minX: 3, minY: 3, maxX: 11, maxY: 9 }).map((e) => e.id),
      b.queryBounds({ minX: 3, minY: 3, maxX: 11, maxY: 9 }).map((e) => e.id),
    );
    assert.deepEqual(
      a.entitiesAt({ x: 5, y: 5 }).map((e) => e.id),
      b.entitiesAt({ x: 5, y: 5 }).map((e) => e.id),
    );
  });

  test("channelIdsNear spatializes drainage indices using world grid width", () => {
    const index = build();
    assert.deepEqual(index.channelIdsNear({ x: 1.5, y: 1.5 }, 1), [
      "channel:000021",
    ]);
    assert.deepEqual(index.channelIdsNear({ x: 10, y: 10 }, 1), []);
  });
});

describe("world-terrain", () => {
  function sample(
    patch: Partial<TerrainPhysicalSample> = {},
  ): TerrainPhysicalSample {
    return {
      elevationMeters: 120,
      slope: 0.08,
      aspectRadians: 0,
      soilClass: "loam",
      soilDepthMeters: 2,
      bearingCapacityKpa: 160,
      bedrockDepthMeters: 4,
      groundwaterDepthMeters: 6,
      vegetationClass: "grass",
      contaminationIndex: 0,
      landPreparationMultiplier: 1,
      surfaceWater: "none",
      buildable: true,
      ...patch,
    };
  }

  test("soil model exposes exactly eight locked engineering property sets", () => {
    assert.deepEqual(Object.keys(SOIL_PROPERTIES).sort(), [
      "alluvium",
      "clay",
      "fill_disturbed",
      "gravel",
      "loam",
      "peat",
      "rock",
      "sand",
    ]);
    for (const properties of Object.values(SOIL_PROPERTIES)) {
      assert.ok(
        Number.isFinite(properties.infiltrationMmPerHour) &&
          properties.infiltrationMmPerHour >= 0,
      );
      assert.ok(
        Number.isFinite(properties.bearingCapacityKpa) &&
          properties.bearingCapacityKpa > 0,
      );
      assert.ok(
        Number.isFinite(properties.erodibility) &&
          properties.erodibility >= 0 &&
          properties.erodibility <= 1,
      );
      assert.ok(
        Number.isFinite(properties.preparationBase) &&
          properties.preparationBase > 0,
      );
    }
  });

  test("weak wet peat costs more to prepare than strong drained gravel", () => {
    const gravel = calculateLandPreparationMultiplier({
      slope: 0.05,
      soilClass: "gravel",
      bedrockDepthMeters: 3,
      groundwaterDepthMeters: 8,
      contaminationIndex: 0,
      floodSusceptibility: 0,
    });
    const peat = calculateLandPreparationMultiplier({
      slope: 0.05,
      soilClass: "peat",
      bedrockDepthMeters: 8,
      groundwaterDepthMeters: 0.5,
      contaminationIndex: 0,
      floodSusceptibility: 0.6,
    });
    assert.ok(peat > gravel);
    assert.ok(gravel >= 0.75 && peat <= 3);
  });

  test("slope, shallow groundwater, contamination, deep bedrock, and flood susceptibility increase preparation cost directionally", () => {
    const base = {
      slope: 0.05,
      soilClass: "loam" as const,
      bedrockDepthMeters: 3,
      groundwaterDepthMeters: 8,
      contaminationIndex: 0,
      floodSusceptibility: 0,
    };
    const baseline = calculateLandPreparationMultiplier(base);
    assert.ok(
      calculateLandPreparationMultiplier({ ...base, slope: 0.35 }) > baseline,
    );
    assert.ok(
      calculateLandPreparationMultiplier({
        ...base,
        groundwaterDepthMeters: 0.6,
      }) > baseline,
    );
    assert.ok(
      calculateLandPreparationMultiplier({ ...base, contaminationIndex: 0.8 }) >
        baseline,
    );
    assert.ok(
      calculateLandPreparationMultiplier({
        ...base,
        bedrockDepthMeters: 12,
      }) > baseline,
    );
    assert.ok(
      calculateLandPreparationMultiplier({
        ...base,
        floodSusceptibility: 0.8,
      }) > baseline,
    );
  });

  test("TerrainField derives permanent water and extreme slopes as unbuildable without banning contamination alone", () => {
    const field = TerrainField.fromSamples(3, 1, 30, [
      sample({ surfaceWater: "lake", buildable: true }),
      sample({ slope: 0.9, buildable: true }),
      sample({ contaminationIndex: 1, buildable: true }),
    ]);
    assert.equal(field.isBuildable(0, 0), false);
    assert.equal(field.isBuildable(1, 0), false);
    assert.equal(field.isBuildable(2, 0), true);
  });

  test("TerrainField validates dimensions and physical values and returns isolated snapshots", () => {
    assert.throws(
      () => TerrainField.fromSamples(2, 2, 30, [sample()]),
      /sample count/,
    );
    assert.throws(
      () =>
        TerrainField.fromSamples(1, 1, 30, [
          sample({ elevationMeters: Number.NaN }),
        ]),
      /finite/,
    );
    const field = TerrainField.fromSamples(2, 1, 30, [
      sample({ landPreparationMultiplier: 1.2 }),
      sample({ elevationMeters: 121 }),
    ]);
    assert.equal(field.inBounds(1, 0), true);
    assert.equal(field.inBounds(2, 0), false);
    assert.equal(field.preparationMultiplierAt(0, 0), 1.2);
    assert.equal(field.getPhysical(1, 0).elevationMeters, 121);
    const snapshot = field.snapshotAuthoritative();
    const mutated = {
      ...structuredClone(snapshot),
      samples: [...snapshot.samples],
    };
    mutated.samples[0] = sample({ elevationMeters: 999 });
    assert.equal(field.getPhysical(0, 0).elevationMeters, 120);
    assert.deepEqual(
      TerrainField.restore(snapshot).snapshotAuthoritative(),
      snapshot,
    );
  });
});
