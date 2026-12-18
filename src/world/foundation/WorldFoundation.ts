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
  TerrainPhysicalSample,
  VegetationClass,
} from "../terrain/TerrainTypes.ts";
import type {
  ClimateSeason,
  LegacyTerrainSnapshot,
  LocalHeatExposure,
  SeasonalWeather,
  WorldFoundationMode,
  WorldFoundationSnapshot,
  GeologicalSurvey,
  WatershedSurvey,
} from "./WorldFoundationTypes.ts";

export type TerrainSculptRequest = Readonly<{
  x: number;
  y: number;
  radius: number;
}> &
  (
    | Readonly<{ operation: "raise" | "lower"; amountMeters: number }>
    | Readonly<{ operation: "level" }>
  );
type SculptCell = Readonly<{ x: number; y: number }>;
export type TerrainSculptQuote = Readonly<{
  ok: boolean;
  reason: string | null;
  request: TerrainSculptRequest;
  revision: number;
  cost: number;
  cutVolumeM3: number;
  fillVolumeM3: number;
  edits: readonly (SculptCell & Readonly<{ elevationMeters: number }>)[];
  impacts: readonly (SculptCell &
    Readonly<{ slope: number; aspectRadians: number }>)[];
}>;

function terrainGradient(
  terrain: TerrainField,
  x: number,
  y: number,
  elevations: ReadonlyMap<number, number>,
): readonly [number, number] {
  const at = (sx: number, sy: number): number =>
    elevations.get(sy * terrain.width + sx) ??
    terrain.getPhysical(sx, sy).elevationMeters;
  const gx =
    (at(Math.min(terrain.width - 1, x + 1), y) - at(Math.max(0, x - 1), y)) /
    ((x === 0 || x === terrain.width - 1 ? 1 : 2) * terrain.metersPerCell);
  const gy =
    (at(x, Math.min(terrain.height - 1, y + 1)) - at(x, Math.max(0, y - 1))) /
    ((y === 0 || y === terrain.height - 1 ? 1 : 2) * terrain.metersPerCell);
  return [Math.hypot(gx, gy), Math.atan2(gy, gx)];
}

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

export type StormSurfaceRequest = Readonly<{
  x: number;
  y: number;
  rainfallMm: number;
  durationHours: number;
  proposedImperviousPercent: number;
}>;
type StormSurfaceReading = Readonly<{
  imperviousPercent: number;
  depthM: number;
  infiltrationM3: number;
  runoffM3: number;
  overbankM3: number;
  retainedM3: number;
  exportedM3: number;
}>;
export type StormSurfaceImpact =
  | Readonly<{
      ok: false;
      reason: "outside-map" | "open-water" | "invalid-input" | "map-too-large";
    }>
  | Readonly<{
      ok: true;
      rainfallM3: number;
      current: StormSurfaceReading;
      proposed: StormSurfaceReading;
    }>;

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
  private legacyCompatibility: LegacyTerrainSnapshot | null;
  private lastFloodResult: FloodResult | null;
  private terrainRevisionValue = 0;

  get terrainEditRevision(): number {
    return this.terrainRevisionValue;
  }
  terrainSculptingSnapshot(): Readonly<{
    revision: number;
    buildablePermissions: readonly boolean[];
  }> {
    return Object.freeze({
      revision: this.terrainRevisionValue,
      buildablePermissions: this.terrain.buildabilityPermissionsSnapshot(),
    });
  }
  restoreTerrainSculpting(input: unknown): void {
    if (typeof input !== "object" || input === null || Array.isArray(input))
      throw new Error("terrainSculpting must be an object");
    const state = input as Record<string, unknown>;
    if (
      typeof state.revision !== "number" ||
      !Number.isSafeInteger(state.revision) ||
      state.revision < 0
    )
      throw new Error("invalid terrain edit revision");
    this.terrain.restoreBuildabilityPermissions(state.buildablePermissions);
    this.terrainRevisionValue = state.revision;
  }
  captureTerrainCheckpoint() {
    return Object.freeze({
      terrain: this.terrain.captureCheckpoint(),
      hydrology: this.hydrology.captureCheckpoint(),
      compatibility: this.legacyCompatibility,
      flood: this.lastFloodResult,
      revision: this.terrainRevisionValue,
    });
  }
  restoreTerrainCheckpoint(
    checkpoint: ReturnType<WorldFoundation["captureTerrainCheckpoint"]>,
  ): void {
    const drainageChanged =
      this.hydrology.stateIdentity !== checkpoint.hydrology.stateIdentity;
    this.terrain.restoreCheckpoint(checkpoint.terrain);
    this.hydrology.restoreCheckpoint(checkpoint.hydrology);
    this.legacyCompatibility = checkpoint.compatibility;
    this.lastFloodResult = checkpoint.flood;
    this.terrainRevisionValue = checkpoint.revision;
    if (drainageChanged)
      this.spatialIndex.rebuild(
        this.geography.list(),
        this.hydrology.channels(),
      );
  }
  quoteTerrainSculpt(request: TerrainSculptRequest): TerrainSculptQuote {
    const base: TerrainSculptQuote = {
      ok: false,
      reason: "invalid earthworks request",
      request,
      revision: this.terrainRevisionValue,
      cost: 0,
      cutVolumeM3: 0,
      fillVolumeM3: 0,
      edits: [],
      impacts: [],
    };
    const reject = (reason: string): TerrainSculptQuote =>
      Object.freeze({ ...base, reason });
    if (
      !this.terrain.inBounds(request.x, request.y) ||
      !Number.isInteger(request.radius) ||
      request.radius < 0 ||
      request.radius > 3 ||
      !["raise", "lower", "level"].includes(request.operation)
    )
      return reject("invalid earthworks coordinates, brush or operation");
    if (this.terrainRevisionValue >= Number.MAX_SAFE_INTEGER)
      return reject("terrain edit revision exhausted");
    if (
      request.operation !== "level" &&
      (!Number.isFinite(request.amountMeters) ||
        request.amountMeters < 0.001 ||
        request.amountMeters > 10 ||
        Math.abs(
          request.amountMeters * 1000 - Math.round(request.amountMeters * 1000),
        ) > 1e-7)
    )
      return reject("step must be 0.001 to 10 meters in millimeters");
    const edits: Array<SculptCell & Readonly<{ elevationMeters: number }>> = [];
    const elevations = new Map<number, number>();
    let cutLiters = 0,
      fillLiters = 0,
      costCents = 10_000;
    const centerHeight = this.terrain.getPhysical(
      request.x,
      request.y,
    ).elevationMeters;
    for (
      let y = Math.max(0, request.y - request.radius);
      y <= Math.min(this.terrain.height - 1, request.y + request.radius);
      y++
    ) {
      for (
        let x = Math.max(0, request.x - request.radius);
        x <= Math.min(this.terrain.width - 1, request.x + request.radius);
        x++
      ) {
        const before = this.terrain.getPhysical(x, y);
        let target =
          request.operation === "level"
            ? centerHeight
            : Math.round(
                (before.elevationMeters +
                  (request.operation === "raise" ? 1 : -1) *
                    request.amountMeters) *
                  1000,
              ) / 1000;
        // Generated heights retain finer precision than the millimeter edit grid.
        // Move one grid unit inward when rounding a maximum step exceeds its cap.
        if (
          request.operation !== "level" &&
          Math.abs(target - before.elevationMeters) > 10 + 1e-9
        ) {
          target =
            (Math.round(target * 1000) +
              (request.operation === "raise" ? -1 : 1)) /
            1000;
        }
        const delta = target - before.elevationMeters;
        if (Math.abs(delta) < 1e-9) continue;
        if (
          !Number.isFinite(target) ||
          target < -1000 ||
          target > 8000 ||
          Math.abs(delta) > 10 + 1e-9
        )
          return reject(
            "earthworks are limited to 10 meters per cell and elevations -1000 to 8000 meters",
          );
        if (before.surfaceWater !== "none")
          return reject("permanent water occupies the work area");
        if (
          Math.min(
            before.soilDepthMeters + delta,
            before.bedrockDepthMeters + delta,
            before.groundwaterDepthMeters + delta,
          ) < -1e-9
        )
          return reject(
            "excavation would cross soil, bedrock or groundwater limits",
          );
        const liters = Math.round(
          Math.abs(delta) * this.terrain.metersPerCell ** 2 * 1000,
        );
        if (!Number.isSafeInteger(liters))
          return reject("earthwork volume exceeds safe bounds");
        if (delta > 0) fillLiters += liters;
        else cutLiters += liters;
        costCents += Math.round(
          (liters / 1000) *
            (delta > 0 ? 400 : 200) *
            this.preparationMultiplierAt(x, y),
        );
        if (![cutLiters, fillLiters, costCents].every(Number.isSafeInteger))
          return reject("earthwork cost or volume exceeds safe bounds");
        edits.push(Object.freeze({ x, y, elevationMeters: target }));
        elevations.set(y * this.terrain.width + x, target);
      }
    }
    if (edits.length === 0)
      return reject("terrain is already at the requested elevation");
    const indices = new Set<number>();
    for (const { x, y } of edits)
      for (const [dx, dy] of [
        [0, 0],
        [0, -1],
        [1, 0],
        [0, 1],
        [-1, 0],
      ] as const)
        if (this.terrain.inBounds(x + dx, y + dy))
          indices.add((y + dy) * this.terrain.width + x + dx);
    const impacts = [...indices]
      .sort((a, b) => a - b)
      .map((index) => {
        const x = index % this.terrain.width,
          y = Math.floor(index / this.terrain.width);
        const [slope, aspectRadians] = terrainGradient(
          this.terrain,
          x,
          y,
          elevations,
        );
        return Object.freeze({ x, y, slope, aspectRadians });
      });
    return Object.freeze({
      ...base,
      ok: true,
      reason: null,
      cost: costCents / 100,
      cutVolumeM3: cutLiters / 1000,
      fillVolumeM3: fillLiters / 1000,
      edits: Object.freeze(edits),
      impacts: Object.freeze(impacts),
    });
  }
  sculptTerrain(request: TerrainSculptRequest): TerrainSculptQuote {
    const quote = this.quoteTerrainSculpt(request);
    if (!quote.ok) return quote;
    const snapshot = this.terrain.snapshotAuthoritative();
    const samples: TerrainPhysicalSample[] = [...snapshot.samples];
    for (const edit of quote.edits) {
      const index = edit.y * this.terrain.width + edit.x;
      const before = this.terrain.getPhysical(edit.x, edit.y),
        delta = edit.elevationMeters - before.elevationMeters;
      samples[index] = {
        ...before,
        elevationMeters: edit.elevationMeters,
        soilDepthMeters: Math.max(0, before.soilDepthMeters + delta),
        bedrockDepthMeters: Math.max(0, before.bedrockDepthMeters + delta),
        groundwaterDepthMeters: Math.max(
          0,
          before.groundwaterDepthMeters + delta,
        ),
      };
    }
    for (const impact of quote.impacts) {
      const index = impact.y * this.terrain.width + impact.x,
        before = samples[index];
      if (!before) throw new Error("terrain sculpt candidate missing cell");
      samples[index] = {
        ...before,
        slope: impact.slope,
        aspectRadians: impact.aspectRadians,
        landPreparationMultiplier: calculateLandPreparationMultiplier({
          ...before,
          slope: impact.slope,
          floodSusceptibility: 0,
        }),
      };
    }
    const terrain = TerrainField.fromSamples(
      this.terrain.width,
      this.terrain.height,
      this.terrain.metersPerCell,
      samples,
      this.terrain.buildabilityPermissionsSnapshot(),
    );
    const hydrology = hydrologyForLegacy(terrain);
    const compatibility =
      this.legacyCompatibility === null
        ? null
        : Object.freeze({
            ...this.legacyCompatibility,
            cells: Object.freeze(
              this.legacyCompatibility.cells.map((cell, index) => {
                const before = this.terrain.getPhysical(
                  index % this.terrain.width,
                  Math.floor(index / this.terrain.width),
                );
                const after = terrain.getPhysical(
                  index % terrain.width,
                  Math.floor(index / terrain.width),
                );
                return Object.freeze({
                  ...cell,
                  elevation:
                    before.elevationMeters === after.elevationMeters
                      ? cell.elevation
                      : after.elevationMeters / 100,
                  buildable: after.buildable,
                });
              }),
            ),
          });
    const checkpoint = this.captureTerrainCheckpoint();
    try {
      this.terrain.replaceStateFrom(terrain);
      this.hydrology.replaceStateFrom(hydrology);
      this.legacyCompatibility = compatibility;
      this.terrainRevisionValue += 1;
      this.spatialIndex.rebuild(
        this.geography.list(),
        this.hydrology.channels(),
      );
    } catch (error) {
      this.restoreTerrainCheckpoint(checkpoint);
      throw error;
    }
    return quote;
  }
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
  /** Physical ground quantities only; extraction permission, recovery and reserves are separate. */
  geologicalSurveyAt(x: number, y: number): GeologicalSurvey | null {
    if (!this.terrain.inBounds(x, y)) return null;
    const sample = this.terrain.getPhysical(x, y);
    const area = this.terrain.metersPerCell ** 2;
    const inPlaceDepth = Math.min(
      sample.soilDepthMeters,
      sample.bedrockDepthMeters,
    );
    const dryCutDepthMeters =
      sample.surfaceWater === "none"
        ? Math.min(inPlaceDepth, sample.groundwaterDepthMeters)
        : 0;
    const constraints: string[] = [];
    if (sample.surfaceWater !== "none")
      constraints.push("permanent water prevents a dry cut");
    if (sample.groundwaterDepthMeters < inPlaceDepth)
      constraints.push("groundwater limits dry excavation");
    if (sample.bedrockDepthMeters < sample.soilDepthMeters)
      constraints.push("bedrock limits the upper material stratum");
    if (sample.contaminationIndex > 0)
      constraints.push("contamination requires separate material handling");
    if (![inPlaceDepth * area, dryCutDepthMeters * area].every(Number.isFinite))
      return null;
    return Object.freeze({
      material: sample.soilClass,
      inPlaceVolumeM3: inPlaceDepth * area,
      dryCutDepthMeters,
      dryCutVolumeM3: dryCutDepthMeters * area,
      groundwaterDepthMeters: sample.groundwaterDepthMeters,
      bedrockDepthMeters: sample.bedrockDepthMeters,
      contaminationIndex: sample.contaminationIndex,
      constraints: Object.freeze(constraints),
    });
  }
  watershedSurveyAt(x: number, y: number): WatershedSurvey | null {
    const survey = this.hydrology.surveyAt(x, y, this.terrain.metersPerCell);
    if (!survey) return null;
    const { x: ox, y: oy } = survey.outlet;
    const water = this.terrain.getPhysical(ox, oy).surfaceWater;
    const outletKind =
      water !== "none"
        ? water
        : ox === 0 ||
            oy === 0 ||
            ox === this.terrain.width - 1 ||
            oy === this.terrain.height - 1
          ? "map edge"
          : "internal";
    return Object.freeze({ ...survey, outletKind });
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
  /** Paired dry runs over current terrain and drainage. Never publishes a storm. */
  previewStormSurfaceImpact(
    request: StormSurfaceRequest,
    sealedAt: (x: number, y: number) => boolean,
  ): StormSurfaceImpact {
    const { x, y, rainfallMm, durationHours, proposedImperviousPercent } =
      request;
    const terrain = this.terrain;
    if (!terrain.inBounds(x, y)) return { ok: false, reason: "outside-map" };
    if (terrain.width * terrain.height > 20_000)
      return { ok: false, reason: "map-too-large" };
    if (terrain.getPhysical(x, y).surfaceWater !== "none")
      return { ok: false, reason: "open-water" };
    if (
      !Number.isInteger(rainfallMm) ||
      rainfallMm < 0 ||
      rainfallMm > 300 ||
      !Number.isInteger(durationHours) ||
      durationHours < 1 ||
      durationHours > 24 ||
      !Number.isInteger(proposedImperviousPercent) ||
      proposedImperviousPercent < 0 ||
      proposedImperviousPercent > 100
    )
      return { ok: false, reason: "invalid-input" };
    const event = { id: "surface-impact-preview", rainfallMm, durationHours };
    const currentPercent = sealedAt(x, y) ? 100 : 0;
    const model = new FloodModel();
    const run = (percent: number) =>
      model.run(event, terrain, this.hydrology, {
        imperviousFractionAt: (nx, ny) =>
          nx === x && ny === y ? percent / 100 : Number(sealedAt(nx, ny)),
      });
    const baseline = run(currentPercent);
    const summarize = (
      result: FloodResult,
      imperviousPercent: number,
    ): StormSurfaceReading => ({
      imperviousPercent,
      depthM: result.depthMeters[y * terrain.width + x] ?? 0,
      infiltrationM3: result.infiltrationVolume,
      runoffM3: result.rainfallVolume - result.infiltrationVolume,
      overbankM3: result.overbankFloodVolume,
      retainedM3: result.retainedChannelSurfaceVolume,
      exportedM3: result.exportedVolume,
    });
    const current = summarize(baseline, currentPercent);
    return {
      ok: true,
      rainfallM3: baseline.rainfallVolume,
      current,
      proposed:
        currentPercent === proposedImperviousPercent
          ? current
          : summarize(
              run(proposedImperviousPercent),
              proposedImperviousPercent,
            ),
    };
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
