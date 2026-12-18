import { PERSONHOOD_RULES } from "../../data/economy.ts";
import type { RandomStreamRegistry } from "../../simulation/kernel/RandomStreamRegistry.ts";
import { GeographyHierarchy } from "../geography/GeographyHierarchy.ts";
import type { GeographyEntity } from "../geography/GeographyTypes.ts";
import { normalizePolygon } from "../geometry/PolygonMath.ts";
import { GeometryIndex } from "../geometry/GeometryIndex.ts";
import { generateWorldComponents } from "../generation/WorldGenerator.ts";
import type { ScenarioWorldDefinition } from "../generation/ScenarioWorldDefinition.ts";
import {
  resolveWorldGenerationConfig,
  type WorldFormPreset,
  type WorldGenerationConfig,
} from "../generation/WorldGenerationConfig.ts";
import { FloodModel } from "../hydrology/FloodModel.ts";
import { resolveDepressions } from "../hydrology/DepressionResolver.ts";
import { HydrologyModel } from "../hydrology/HydrologyModel.ts";
import type {
  DesignStormEvent,
  FloodExternalSurface,
  FloodResult,
} from "../hydrology/HydrologyTypes.ts";
import {
  assessLandSuitability,
  calculateLandPreparationMultiplier,
  type LandSuitabilityResult,
} from "../terrain/SoilModel.ts";
import { TerrainField } from "../terrain/TerrainField.ts";
import {
  generatedLegacyTerrain,
  materializeLegacyTerrain,
  physicalTerrainFromLegacy,
  snapshotLegacyTerrain,
} from "../terrain/LegacyTerrainAdapter.ts";
import type { TerrainGrid } from "../terrain/TerrainGrid.ts";
import type {
  TerrainSample,
  VegetationClass,
} from "../terrain/TerrainTypes.ts";
import type {
  ClimateSeason,
  LegacyTerrainSnapshot,
  LocalHeatExposure,
  SeasonalWeather,
  WorldFoundationMode,
  WorldFoundationSnapshot,
} from "./WorldFoundationTypes.ts";

const CLIMATE_SEASONS: readonly ClimateSeason[] = [
  "winter",
  "spring",
  "summer",
  "autumn",
];
const TEMPERATURE_BASELINE_BY_PRESET_C: Readonly<
  Record<WorldFormPreset, number>
> = {
  plain: 0,
  river_valley: 0.4,
  basin: 0.8,
  rolling_uplands: -0.6,
  ridge_edge: -1.2,
  coastal_lowland: 0.5,
};
const LAND_COVER_OFFSET_C: Readonly<Record<VegetationClass, number>> = {
  none: 0,
  grass: -0.8,
  forest: -2.5,
  scrub: -0.5,
  wetland: -3,
};
const DEVELOPED_COVER_OFFSET_C = 5;
const WATER_COVER_OFFSET_C = -3.5;

export const GREEN_CORRIDOR_RADIUS = 4;
export type GreenCorridorBarrier = "road" | "building";
export type GreenCorridorAssessment = Readonly<{
  sampledCells: number;
  greenCells: number;
  patchCount: number;
  largestPatchCells: number;
  selectedPatchCells: number;
  reconnectionPoints: readonly Readonly<{
    x: number;
    y: number;
    barrier: GreenCorridorBarrier;
    patchesJoined: number;
    restoredPatchCells: number;
  }>[];
}>;

function roundTemperature(value: number): number {
  return Math.round(value * 10) / 10 || 0;
}

/** Bounded, illustrative paths; no emissions or climate dynamics are inferred. */
export const CLIMATE_SCENARIOS = [
  { id: "baseline", label: "Unforced baseline", warmingPerYearC: 0 },
  { id: "moderate", label: "Moderate warming", warmingPerYearC: 0.04 },
  { id: "high", label: "High warming", warmingPerYearC: 0.1 },
] as const;
export type ClimateScenarioId = (typeof CLIMATE_SCENARIOS)[number]["id"];
export const MAX_CLIMATE_SCENARIO_YEARS = 50;

export type ClimateScenarioComparison = Readonly<{
  anchorTick: number;
  targetTick: number;
  horizonYears: number;
  scenario: ClimateScenarioId;
  warmingC: number;
  baseline: LocalHeatExposure;
  warmed: LocalHeatExposure;
}>;

/** Compare the same exposure sample with and without a scenario-only temperature offset. */
export function compareClimateScenario(
  anchorTick: number,
  horizonYears: number,
  scenario: ClimateScenarioId,
  exposureAt: (tick: number) => LocalHeatExposure | null,
): ClimateScenarioComparison | null {
  if (
    !Number.isSafeInteger(anchorTick) ||
    anchorTick < 0 ||
    !Number.isInteger(horizonYears) ||
    horizonYears < 0 ||
    horizonYears > MAX_CLIMATE_SCENARIO_YEARS
  ) {
    throw new RangeError("Invalid climate scenario horizon or anchor tick");
  }
  const targetTick = anchorTick + horizonYears * PERSONHOOD_RULES.ticksPerYear;
  if (!Number.isSafeInteger(targetTick)) {
    throw new RangeError("Climate scenario target tick is too large");
  }
  const rule = CLIMATE_SCENARIOS.find((candidate) => candidate.id === scenario);
  if (!rule) throw new RangeError("Unknown climate scenario");
  const baseline = exposureAt(targetTick);
  if (!baseline) return null;
  const warmingC = roundTemperature(horizonYears * rule.warmingPerYearC);
  const warmed =
    warmingC === 0
      ? baseline
      : {
          ...baseline,
          airTemperatureC: roundTemperature(
            baseline.airTemperatureC + warmingC,
          ),
          weather: {
            ...baseline.weather,
            referenceTemperatureC: roundTemperature(
              baseline.weather.referenceTemperatureC + warmingC,
            ),
          },
        };
  return {
    anchorTick,
    targetTick,
    horizonYears,
    scenario,
    warmingC,
    baseline,
    warmed,
  };
}

function cloneFlood(result: FloodResult | null): FloodResult | null {
  return result === null
    ? null
    : Object.freeze({
        ...result,
        depthMeters: Object.freeze(result.depthMeters.slice()),
      });
}
function legacyGeography(width: number, height: number): GeographyHierarchy {
  const boundary = normalizePolygon([
    { x: 0, y: 0 },
    { x: width, y: 0 },
    { x: width, y: height },
    { x: 0, y: height },
  ]);
  const entities: GeographyEntity[] = [
    { id: "region:0", kind: "region", parentId: null, boundary, sortKey: "0" },
    {
      id: "municipality:region:0:000",
      kind: "municipality",
      parentId: "region:0",
      boundary,
      sortKey: "0.0",
    },
    {
      id: "district:legacy:000",
      kind: "district",
      parentId: "municipality:region:0:000",
      boundary,
      sortKey: "0.0.0",
    },
    {
      id: "neighborhood:legacy:000",
      kind: "neighborhood",
      parentId: "district:legacy:000",
      boundary,
      sortKey: "0.0.0.0",
    },
    {
      id: "block:legacy:000",
      kind: "block",
      parentId: "neighborhood:legacy:000",
      boundary,
      sortKey: "0.0.0.0.0",
    },
  ];
  return new GeographyHierarchy(entities);
}
function hydrologyForLegacy(terrain: TerrainField): HydrologyModel {
  const count = terrain.width * terrain.height;
  const elevation = new Float64Array(count);
  for (let y = 0; y < terrain.height; y++)
    for (let x = 0; x < terrain.width; x++)
      elevation[y * terrain.width + x] = terrain.getPhysical(
        x,
        y,
      ).elevationMeters;
  const water = new Uint8Array(count);
  for (let y = 0; y < terrain.height; y++)
    for (let x = 0; x < terrain.width; x++)
      if (terrain.getPhysical(x, y).surfaceWater !== "none")
        water[y * terrain.width + x] = 1;
  return HydrologyModel.build(
    terrain,
    resolveDepressions(terrain.width, terrain.height, elevation, water),
  );
}

export class WorldFoundation {
  readonly mode: WorldFoundationMode;
  readonly seed: number;
  readonly config: WorldGenerationConfig;
  readonly scenarioId: string | null;
  readonly terrain: TerrainField;
  readonly hydrology: HydrologyModel;
  readonly geography: GeographyHierarchy;
  readonly spatialIndex: GeometryIndex;
  private readonly legacyCompatibility: LegacyTerrainSnapshot | null;
  private lastFloodResult: FloodResult | null;
  private constructor(input: {
    mode: WorldFoundationMode;
    seed: number;
    config: WorldGenerationConfig;
    scenarioId: string | null;
    terrain: TerrainField;
    hydrology: HydrologyModel;
    geography: GeographyHierarchy;
    legacyCompatibility: LegacyTerrainSnapshot | null;
    lastFloodResult: FloodResult | null;
  }) {
    this.mode = input.mode;
    this.seed = input.seed;
    this.config = input.config;
    this.scenarioId = input.scenarioId;
    this.terrain = input.terrain;
    this.hydrology = input.hydrology;
    this.geography = input.geography;
    this.legacyCompatibility = input.legacyCompatibility;
    this.lastFloodResult = cloneFlood(input.lastFloodResult);
    if (
      this.terrain.width !== this.hydrology.width ||
      this.terrain.height !== this.hydrology.height
    )
      throw new Error("world terrain/hydrology dimensions do not match");
    this.spatialIndex = new GeometryIndex({
      minX: 0,
      minY: 0,
      maxX: this.terrain.width,
      maxY: this.terrain.height,
    });
    this.spatialIndex.rebuild(this.geography.list(), this.hydrology.channels());
  }
  static generate(input: {
    seed: number;
    config: WorldGenerationConfig;
    randomRegistry: RandomStreamRegistry;
    scenario?: ScenarioWorldDefinition;
  }): WorldFoundation {
    const parts = generateWorldComponents(
      input.seed,
      input.config,
      input.randomRegistry,
      input.scenario,
    );
    return new WorldFoundation({
      mode: "generated-1r",
      seed: input.seed,
      config: parts.config,
      scenarioId: parts.scenarioId,
      terrain: parts.terrain,
      hydrology: parts.hydrology,
      geography: parts.geography,
      legacyCompatibility: null,
      lastFloodResult: null,
    });
  }
  static fromLegacyTerrain(
    terrain: TerrainGrid,
    seed: number,
    mode: "legacy-flat" | "legacy-explicit",
  ): WorldFoundation {
    const compatibility = snapshotLegacyTerrain(terrain);
    const physical = physicalTerrainFromLegacy(compatibility);
    const config = resolveWorldGenerationConfig({
      width: terrain.width,
      height: terrain.height,
      metersPerCell: 30,
      preset: "plain",
    });
    return new WorldFoundation({
      mode,
      seed,
      config,
      scenarioId: null,
      terrain: physical,
      hydrology: hydrologyForLegacy(physical),
      geography: legacyGeography(terrain.width, terrain.height),
      legacyCompatibility: compatibility,
      lastFloodResult: null,
    });
  }
  static restore(snapshot: WorldFoundationSnapshot): WorldFoundation {
    const terrain = TerrainField.restore(snapshot.terrain);
    const hydrology = HydrologyModel.restore(snapshot.hydrology);
    const geography = GeographyHierarchy.restore(snapshot.geography);
    const compatibility =
      snapshot.legacyCompatibility === null
        ? null
        : Object.freeze({
            width: snapshot.legacyCompatibility.width,
            height: snapshot.legacyCompatibility.height,
            cells: Object.freeze(
              snapshot.legacyCompatibility.cells.map((cell) =>
                Object.freeze({ ...cell }),
              ),
            ),
          });
    return new WorldFoundation({
      mode: snapshot.mode,
      seed: snapshot.seed,
      config: resolveWorldGenerationConfig(snapshot.config),
      scenarioId: snapshot.scenarioId,
      terrain,
      hydrology,
      geography,
      legacyCompatibility: compatibility,
      lastFloodResult: snapshot.lastFloodResult,
    });
  }
  /** Temperate northern climate at reference elevation; wetness is the city's existing road weather signal. */
  seasonalWeather(tick: number, wetness: number): SeasonalWeather {
    if (!Number.isInteger(tick) || tick < 0)
      throw new RangeError("invalid climate tick");
    if (!Number.isFinite(wetness) || wetness < 0 || wetness > 1)
      throw new RangeError("invalid climate wetness");
    const year = PERSONHOOD_RULES.ticksPerYear;
    const quarter = year / CLIMATE_SEASONS.length;
    const phase = tick % year;
    const season = CLIMATE_SEASONS[Math.floor(phase / quarter)] ?? "winter";
    const seasonalTemperature =
      18 - 12 * Math.cos((2 * Math.PI * (phase - quarter / 2)) / year);
    const regionalNormal =
      TEMPERATURE_BASELINE_BY_PRESET_C[this.config.preset] +
      (((this.seed >>> 0) % 9) - 4) * 0.25;
    return {
      season,
      wetness,
      referenceTemperatureC: roundTemperature(
        seasonalTemperature + regionalNormal - 2 * wetness,
      ),
    };
  }

  /** Nine-cell cover average (fewer cells at the map edge) with an elevation correction at the sampled cell. */
  heatExposureAt(
    x: number,
    y: number,
    weather: SeasonalWeather,
    isDeveloped: (x: number, y: number) => boolean,
  ): LocalHeatExposure | null {
    if (!this.terrain.inBounds(x, y)) return null;
    let cells = 0,
      developed = 0,
      coverOffset = 0;
    for (let dy = -1; dy <= 1; dy++) {
      for (let dx = -1; dx <= 1; dx++) {
        const nx = x + dx,
          ny = y + dy;
        if (!this.terrain.inBounds(nx, ny)) continue;
        const sample = this.terrain.getPhysical(nx, ny);
        cells++;
        if (sample.surfaceWater !== "none") {
          coverOffset += WATER_COVER_OFFSET_C;
        } else if (isDeveloped(nx, ny)) {
          developed++;
          coverOffset += DEVELOPED_COVER_OFFSET_C;
        } else {
          coverOffset += LAND_COVER_OFFSET_C[sample.vegetationClass];
        }
      }
    }
    const landCoverOffsetC = roundTemperature(coverOffset / cells);
    const elevationC = Math.min(
      10,
      Math.max(-10, -0.0065 * this.terrain.getPhysical(x, y).elevationMeters),
    );
    return {
      weather,
      landCoverOffsetC,
      developedFraction: developed / cells,
      airTemperatureC: roundTemperature(
        weather.referenceTemperatureC + landCoverOffsetC + elevationC,
      ),
    };
  }
  /** Local planning diagnostic. Only edge-adjacent green land within the sample connects. */
  greenCorridorAt(
    x: number,
    y: number,
    barrierAt: (x: number, y: number) => GreenCorridorBarrier | undefined,
  ): GreenCorridorAssessment | null {
    if (!this.terrain.inBounds(x, y)) return null;
    const left = Math.max(0, x - GREEN_CORRIDOR_RADIUS);
    const top = Math.max(0, y - GREEN_CORRIDOR_RADIUS);
    const right = Math.min(this.terrain.width - 1, x + GREEN_CORRIDOR_RADIUS);
    const bottom = Math.min(this.terrain.height - 1, y + GREEN_CORRIDOR_RADIUS);
    const width = right - left + 1;
    const count = width * (bottom - top + 1);
    const neighbors = (index: number): number[] => {
      const localX = index % width;
      const adjacent: number[] = [];
      if (index >= width) adjacent.push(index - width);
      if (localX > 0) adjacent.push(index - 1);
      if (localX + 1 < width) adjacent.push(index + 1);
      if (index + width < count) adjacent.push(index + width);
      return adjacent;
    };

    const green = new Uint8Array(count);
    const barriers = new Map<number, GreenCorridorBarrier>();
    let greenCells = 0;
    for (let i = 0; i < count; i++) {
      const nx = left + (i % width);
      const ny = top + Math.floor(i / width);
      const terrain = this.terrain.getPhysical(nx, ny);
      if (terrain.surfaceWater !== "none" || terrain.vegetationClass === "none")
        continue;
      const barrier = barrierAt(nx, ny);
      if (barrier) barriers.set(i, barrier);
      else {
        green[i] = 1;
        greenCells++;
      }
    }

    const labels = new Uint8Array(count);
    const sizes = [0];
    let largestPatchCells = 0;
    for (let i = 0; i < count; i++) {
      if (!green[i] || labels[i]) continue;
      const label = sizes.length;
      const pending = [i];
      let size = 0;
      labels[i] = label;
      while (pending.length > 0) {
        const tile = pending.pop();
        if (tile === undefined) break;
        for (const next of neighbors(tile)) {
          if (!green[next] || labels[next]) continue;
          labels[next] = label;
          pending.push(next);
        }
        size++;
      }
      sizes.push(size);
      largestPatchCells = Math.max(largestPatchCells, size);
    }

    const reconnectionPoints: GreenCorridorAssessment["reconnectionPoints"][number][] =
      [];
    for (const [index, barrier] of barriers) {
      const distinct = new Set(
        neighbors(index)
          .map((neighbor) => labels[neighbor] ?? 0)
          .filter((label) => label > 0),
      );
      if (distinct.size < 2) continue;
      let restoredPatchCells = 1;
      for (const label of distinct) restoredPatchCells += sizes[label] ?? 0;
      reconnectionPoints.push({
        x: left + (index % width),
        y: top + Math.floor(index / width),
        barrier,
        patchesJoined: distinct.size,
        restoredPatchCells,
      });
    }
    reconnectionPoints.sort(
      (a, b) =>
        b.restoredPatchCells - a.restoredPatchCells || a.y - b.y || a.x - b.x,
    );
    const selected = (y - top) * width + x - left;
    return {
      sampledCells: count,
      greenCells,
      patchCount: sizes.length - 1,
      largestPatchCells,
      selectedPatchCells: sizes[labels[selected] ?? 0] ?? 0,
      reconnectionPoints,
    };
  }

  terrainSampleAt(x: number, y: number): TerrainSample {
    const physical = this.terrain.getPhysical(x, y);
    const hydro = this.hydrology.sampleAt(x, y);
    return Object.freeze({
      ...physical,
      ...hydro,
      landPreparationMultiplier: this.preparationMultiplierAt(x, y),
    });
  }
  legacyTerrain(): TerrainGrid {
    return this.legacyCompatibility
      ? materializeLegacyTerrain(this.legacyCompatibility)
      : generatedLegacyTerrain(this.terrain, this.hydrology);
  }
  /** Read-only engineering suitability; recalculated from the saved physical and hydrologic owners. */
  suitabilityAt(
    x: number,
    y: number,
  ): LandSuitabilityResult & Readonly<{ preparationMultiplier: number }> {
    const physical = this.terrain.getPhysical(x, y);
    const floodSusceptibility = this.hydrology.sampleAt(
      x,
      y,
    ).floodSusceptibility;
    const advice = assessLandSuitability({ ...physical, floodSusceptibility });
    return Object.freeze({
      ...advice,
      preparationMultiplier: this.preparationMultiplierAt(x, y),
    });
  }
  preparationMultiplierAt(x: number, y: number): number {
    if (this.mode !== "generated-1r") {
      this.terrain.getPhysical(x, y);
      return 1;
    }
    const p = this.terrain.getPhysical(x, y);
    const h = this.hydrology.sampleAt(x, y);
    return calculateLandPreparationMultiplier({
      slope: p.slope,
      soilClass: p.soilClass,
      bedrockDepthMeters: p.bedrockDepthMeters,
      groundwaterDepthMeters: p.groundwaterDepthMeters,
      contaminationIndex: p.contaminationIndex,
      floodSusceptibility: h.floodSusceptibility,
    });
  }
  runDesignStorm(
    event: DesignStormEvent,
    externalSurface?: FloodExternalSurface,
  ): FloodResult {
    const result = new FloodModel().run(
      event,
      this.terrain,
      this.hydrology,
      externalSurface,
    );
    this.lastFloodResult = cloneFlood(result);
    return cloneFlood(result)!;
  }
  floodDepthAt(x: number, y: number): number {
    if (!this.terrain.inBounds(x, y))
      throw new Error(`flood coordinate out of bounds: ${x},${y}`);
    return this.lastFloodResult?.depthMeters[y * this.terrain.width + x] ?? 0;
  }
  snapshotAuthoritative(): WorldFoundationSnapshot {
    return Object.freeze({
      mode: this.mode,
      seed: this.seed,
      config: Object.freeze({ ...this.config }),
      scenarioId: this.scenarioId,
      terrain: this.terrain.snapshotAuthoritative(),
      hydrology: this.hydrology.snapshotAuthoritative(),
      geography: this.geography.snapshot(),
      legacyCompatibility:
        this.legacyCompatibility === null
          ? null
          : Object.freeze({
              width: this.legacyCompatibility.width,
              height: this.legacyCompatibility.height,
              cells: Object.freeze(
                this.legacyCompatibility.cells.map((cell) => ({ ...cell })),
              ),
            }),
      lastFloodResult: cloneFlood(this.lastFloodResult),
    });
  }
  diagnosticSnapshot(): Readonly<{
    mode: WorldFoundationMode;
    width: number;
    height: number;
    watersheds: number;
    channels: number;
    lastFloodedCells: number;
  }> {
    return Object.freeze({
      mode: this.mode,
      width: this.terrain.width,
      height: this.terrain.height,
      watersheds: this.hydrology.watersheds().length,
      channels: this.hydrology.channels().length,
      lastFloodedCells:
        this.lastFloodResult?.depthMeters.filter((depth) => depth > 0).length ??
        0,
    });
  }
}
