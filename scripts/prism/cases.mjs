import { SeededRandom } from "../../src/simulation/core/SeededRandom.ts";
import { RandomStreamRegistry } from "../../src/simulation/kernel/RandomStreamRegistry.ts";
import { generateWorldComponents } from "../../src/world/generation/WorldGenerator.ts";
import { WORLD_FORM_PRESETS } from "../../src/world/generation/WorldGenerationConfig.ts";
import { resolveDepressions } from "../../src/world/hydrology/DepressionResolver.ts";
import { HydrologyModel } from "../../src/world/hydrology/HydrologyModel.ts";
import { TerrainField } from "../../src/world/terrain/TerrainField.ts";
import { SOILS } from "./engine.mjs";

export { SOILS, WORLD_FORM_PRESETS };
export function generatedWorld(preset, seed, width, height) {
  const config = { width, height, metersPerCell: 30, preset };
  const registry = new RandomStreamRegistry(seed);
  const { terrain, hydrology, geography } = generateWorldComponents(
    seed,
    config,
    registry,
  );
  return { seed, config, registry, terrain, hydrology, geography };
}

/** Rough ground with every soil and some open water, unlike the presets. */
export function mosaicWorld(seed, width, height, waterShare = 0.03) {
  const random = new SeededRandom(seed);
  const samples = Array.from({ length: width * height }, () => ({
    elevationMeters: random.next() * 40,
    slope: 0.05,
    aspectRadians: 0,
    soilClass: SOILS[Math.floor(random.next() * SOILS.length)],
    soilDepthMeters: 2,
    bearingCapacityKpa: 160,
    bedrockDepthMeters: 5,
    groundwaterDepthMeters: 3,
    vegetationClass: "grass",
    contaminationIndex: 0,
    landPreparationMultiplier: 1,
    surfaceWater: random.next() < waterShare ? "lake" : "none",
    buildable: true,
  }));
  const terrain = TerrainField.fromSamples(width, height, 30, samples);
  const conditioned = resolveDepressions(
    width,
    height,
    Float64Array.from(samples, (sample) => sample.elevationMeters),
    Uint8Array.from(samples, (sample) =>
      Number(sample.surfaceWater !== "none"),
    ),
  );
  return { terrain, hydrology: HydrologyModel.build(terrain, conditioned) };
}

/** Sealed land, including values outside 0..1 that the model must clamp. */
export function sealedSurface(seed, terrain) {
  const random = new SeededRandom(seed);
  const values = Array.from(
    { length: terrain.width * terrain.height },
    () => random.next() * 1.4 - 0.2,
  );
  return {
    imperviousFractionAt: (x, y) => values[y * terrain.width + x],
  };
}
