import assert from "node:assert/strict";
import test from "node:test";
import { RandomStreamRegistry } from "../src/simulation/kernel/RandomStreamRegistry.ts";
import { resolveWorldGenerationConfig } from "../src/world/generation/WorldGenerationConfig.ts";
import { HydrologyModel } from "../src/world/hydrology/HydrologyModel.ts";
import { generatedLegacyTerrain } from "../src/world/terrain/LegacyTerrainAdapter.ts";
import { generatePhysicalTerrain } from "../src/world/terrain/TerrainGenerator.ts";

import {
  assessLandSuitability,
  calculateLandPreparationMultiplier,
  SOIL_PROPERTIES,
} from "../src/world/terrain/SoilModel.ts";
import { TerrainField } from "../src/world/terrain/TerrainField.ts";
import { TerrainGrid } from "../src/world/terrain/TerrainGrid.ts";
import type { TerrainPhysicalSample } from "../src/world/terrain/TerrainTypes.ts";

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

test("WLD-01 terrain permissions survive derived slope exclusion and validate before restore", () => {
  const field = TerrainField.fromSamples(1, 1, 30, [sample({ slope: 0.9 })]);
  assert.equal(field.isBuildable(0, 0), false);
  assert.deepEqual(field.buildabilityPermissionsSnapshot(), [true]);
  const legacy = TerrainField.restore(field.snapshotAuthoritative());
  assert.deepEqual(legacy.buildabilityPermissionsSnapshot(), [false]);
  legacy.restoreBuildabilityPermissions([true]);
  assert.deepEqual(legacy.buildabilityPermissionsSnapshot(), [true]);
  const before = legacy.snapshotAuthoritative();
  for (const bad of [null, [], [1], [true, false], new Array(1)]) {
    assert.throws(() => legacy.restoreBuildabilityPermissions(bad));
    assert.deepEqual(legacy.snapshotAuthoritative(), before);
  }
  const ordinary = TerrainField.fromSamples(1, 1, 30, [sample()]);
  assert.throws(() => ordinary.restoreBuildabilityPermissions([false]));
  assert.deepEqual(ordinary.buildabilityPermissionsSnapshot(), [true]);
});

test("WLD-01 physical and hydrological facades restore immutable backing checkpoints", () => {
  const field = TerrainField.fromSamples(2, 1, 30, [
    sample(),
    sample({ elevationMeters: 119 }),
  ]);
  const hydro = HydrologyModel.build(field, new Float64Array([120, 119]));
  const terrainToken = field.captureCheckpoint();
  const hydroToken = hydro.captureCheckpoint();
  const identity = hydro.stateIdentity;
  const changed = TerrainField.fromSamples(2, 1, 30, [
    sample({ elevationMeters: 118 }),
    sample({ elevationMeters: 119 }),
  ]);
  const changedHydro = HydrologyModel.build(
    changed,
    new Float64Array([118, 119]),
  );
  field.replaceStateFrom(changed);
  hydro.replaceStateFrom(changedHydro);
  assert.equal(field.getPhysical(0, 0).elevationMeters, 118);
  assert.notEqual(hydro.stateIdentity, identity);
  field.restoreCheckpoint(terrainToken);
  hydro.restoreCheckpoint(hydroToken);
  assert.equal(field.getPhysical(0, 0).elevationMeters, 120);
  assert.equal(hydro.stateIdentity, identity);
  // Both cells are boundary outlets, regardless of their relative heights.
  assert.deepEqual(hydro.snapshotAuthoritative().receiver, [null, null]);
});

test("WLD-01 compatibility facade adopts and restores cells without replacing its identity", () => {
  const grid = new TerrainGrid(1, 1, [
    { elevation: 0.5, water: false, buildable: true, biome: "grass" },
  ]);
  const checkpoint = grid.captureCheckpoint();
  const changed = new TerrainGrid(1, 1, [
    { elevation: 0.6, water: false, buildable: true, biome: "grass" },
  ]);
  grid.replaceStateFrom(changed);
  assert.equal(grid.get(0, 0).elevation, 0.6);
  grid.restoreCheckpoint(checkpoint);
  assert.equal(grid.get(0, 0).elevation, 0.5);
  assert.throws(() =>
    grid.replaceStateFrom(
      new TerrainGrid(2, 1, [grid.get(0, 0), grid.get(0, 0)]),
    ),
  );
  assert.equal(grid.get(0, 0).elevation, 0.5);
});

test("terrain generation handles fields larger than the argument limit", () => {
  const registry = new RandomStreamRegistry(42);
  const field = generatePhysicalTerrain(
    resolveWorldGenerationConfig({ width: 360, height: 360 }),
    {
      topography: registry.stream("world.topography"),
      soils: registry.stream("world.soils"),
      groundwater: registry.stream("world.groundwater"),
      vegetation: registry.stream("world.vegetation"),
    },
  );
  assert.ok(Number.isFinite(field.getPhysical(359, 359).elevationMeters));
});

test("legacy projection normalizes large physical fields", () => {
  const width = 360,
    height = 360;
  const samples = Array.from({ length: width * height }, (_, i) =>
    sample({
      elevationMeters: i === 0 ? 10 : i === width * height - 1 ? 30 : 20,
    }),
  );
  const field = TerrainField.fromSamples(width, height, 30, samples);
  const hydrology = HydrologyModel.build(
    field,
    Float64Array.from(samples, (s) => s.elevationMeters),
  );
  const legacy = generatedLegacyTerrain(field, hydrology);
  assert.equal(legacy.get(0, 0).elevation, 0);
  assert.equal(legacy.get(1, 0).elevation, 0.5);
  assert.equal(legacy.get(359, 359).elevation, 1);
});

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
    calculateLandPreparationMultiplier({ ...base, floodSusceptibility: 0.8 }) >
      baseline,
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

test("land suitability has stable suitable, conditional and excluded outcomes", () => {
  const ordinary = assessLandSuitability({
    ...sample(),
    floodSusceptibility: 0.1,
  });
  assert.deepEqual(ordinary, {
    status: "suitable",
    constraints: [],
    rejectionReasons: [],
  });
  const engineered = assessLandSuitability({
    ...sample({
      soilClass: "peat",
      bearingCapacityKpa: 35,
      groundwaterDepthMeters: 0.5,
      contaminationIndex: 0.65,
    }),
    floodSusceptibility: 0.8,
  });
  assert.equal(engineered.status, "conditional");
  assert.deepEqual(engineered.rejectionReasons, []);
  assert.deepEqual(engineered.constraints, [
    "terrain-weak-bearing",
    "terrain-shallow-groundwater",
    "terrain-contamination",
    "terrain-flood-exposure",
  ]);
  const water = assessLandSuitability({
    ...sample({ surfaceWater: "lake", buildable: true }),
    floodSusceptibility: 0,
  });
  assert.deepEqual(water, {
    status: "excluded",
    constraints: [],
    rejectionReasons: ["terrain-surface-water"],
  });
  const slope = assessLandSuitability({
    ...sample({ slope: 0.8, buildable: true }),
    floodSusceptibility: 0,
  });
  assert.deepEqual(slope, {
    status: "excluded",
    constraints: ["terrain-steep-grading"],
    rejectionReasons: ["terrain-steep-slope"],
  });
  const restricted = assessLandSuitability({
    ...sample({ buildable: false }),
    floodSusceptibility: 0,
  });
  assert.deepEqual(restricted.rejectionReasons, ["terrain-unbuildable"]);
});

test("land suitability rejects invalid hydrology inputs before reporting a classification", () => {
  assert.throws(
    () =>
      assessLandSuitability({ ...sample(), floodSusceptibility: Number.NaN }),
    /floodSusceptibility/,
  );
  assert.throws(
    () => assessLandSuitability({ ...sample(), floodSusceptibility: 1.5 }),
    /floodSusceptibility/,
  );
  assert.throws(
    () =>
      assessLandSuitability({
        ...sample({ bearingCapacityKpa: -1 }),
        floodSusceptibility: 0,
      }),
    /bearingCapacityKpa/,
  );
});
