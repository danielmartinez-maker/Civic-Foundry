import type { GeographySnapshot } from '../geography/GeographyTypes.ts';
import type { Polygon2 } from '../geometry/GeometryTypes.ts';
import type { SoilClass, SurfaceWaterClass } from '../terrain/TerrainTypes.ts';
import type { WorldGenerationConfig } from './WorldGenerationConfig.ts';

export type ScenarioWorldDefinition = Readonly<{
  id: string;
  generation?: Partial<WorldGenerationConfig>;
  importedRaster?: LocalTerrainRaster;
  rootBoundary?: Polygon2;
  elevationOverrides?: readonly Readonly<{ x:number; y:number; elevationMeters:number }>[];
  permanentWaterPolygons?: readonly Readonly<{ class:Exclude<SurfaceWaterClass,'none'>; polygon:Polygon2 }>[];
  soilRegions?: readonly Readonly<{ soilClass:SoilClass; polygon:Polygon2 }>[];
  groundwaterRegions?: readonly Readonly<{ depthMeters:number; polygon:Polygon2 }>[];
  contaminationRegions?: readonly Readonly<{ index:number; polygon:Polygon2 }>[];
  administrativeBoundaries?: GeographySnapshot;
}>;

export const TERRAIN_RASTER_MAX_BYTES = 1024 * 1024;
export type LocalTerrainRaster = Readonly<{
  elevationMeters: readonly number[];
  waterClass: readonly SurfaceWaterClass[];
}>;
export type TerrainRasterDraft = Readonly<{
  seed: number;
  width: number;
  height: number;
  metersPerCell: number;
  waterCells: number;
  scenario: ScenarioWorldDefinition;
}>;

const waterClasses = new Set<unknown>(["none", "lake", "river", "coast"]);
const fields = new Set(["format", "width", "height", "metersPerCell", "seed", "elevationMeters", "waterClass"]);

/** Parse a bounded, local cell raster. No external lookups or inferred water. */
export function parseTerrainRaster(text: string): TerrainRasterDraft {
  if (text.length > TERRAIN_RASTER_MAX_BYTES || new TextEncoder().encode(text).byteLength > TERRAIN_RASTER_MAX_BYTES)
    throw new Error("Terrain raster exceeds the 1 MiB size limit.");
  let raw: unknown;
  try { raw = JSON.parse(text); } catch { throw new Error("Terrain raster must be valid JSON."); }
  if (typeof raw !== "object" || raw === null || Array.isArray(raw))
    throw new Error("Terrain raster must be a JSON object.");
  const { format, width, height, metersPerCell, seed, elevationMeters, waterClass } = raw as Record<string, unknown>;
  if (format !== "civic-foundry-terrain-v1" || Object.keys(raw).some(key => !fields.has(key)))
    throw new Error("Unsupported terrain raster format or field.");
  if (typeof width !== "number" || !Number.isInteger(width) || width < 8 || width > 128 ||
      typeof height !== "number" || !Number.isInteger(height) || height < 8 || height > 128)
    throw new Error("Terrain raster width and height must each be 8–128 cells.");
  if (typeof metersPerCell !== "number" || !Number.isFinite(metersPerCell) || metersPerCell < 5 || metersPerCell > 250)
    throw new Error("Terrain raster cell spacing must be 5–250 meters.");
  if (typeof seed !== "number" || !Number.isInteger(seed) || seed < 0 || seed > 0xffffffff)
    throw new Error("Terrain raster seed must be an unsigned 32-bit integer.");
  const cells = width * height;
  if (!Array.isArray(elevationMeters) || elevationMeters.length !== cells ||
      elevationMeters.some(value => typeof value !== "number" || !Number.isFinite(value) || value < -500 || value > 9000))
    throw new Error("Supply one finite elevation per cell, between −500 and 9,000 meters.");
  if (!Array.isArray(waterClass) || waterClass.length !== cells ||
      waterClass.some(value => !waterClasses.has(value)))
    throw new Error("Supply one explicit water class per cell: none, lake, river, or coast.");
  let waterCells = 0;
  let boundaryLand = false;
  waterClass.forEach((value, i) => {
    if (value !== "none") { waterCells++; return; }
    const x = i % width, y = Math.floor(i / width);
    if (x === 0 || x === width - 1 || y === 0 || y === height - 1) boundaryLand = true;
  });
  if (!boundaryLand) throw new Error("Leave at least one land cell on the map boundary for a regional road.");
  return Object.freeze({
    seed, width, height, metersPerCell, waterCells,
    scenario: Object.freeze({
      id: "local-terrain-raster",
      generation: Object.freeze({ width, height, metersPerCell, preset: "plain" as const }),
      importedRaster: Object.freeze({
        elevationMeters: Object.freeze([...elevationMeters] as number[]),
        waterClass: Object.freeze([...waterClass] as SurfaceWaterClass[]),
      }),
    }),
  });
}
