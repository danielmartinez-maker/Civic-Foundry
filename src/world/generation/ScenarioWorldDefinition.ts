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

const resampledFields = new Set([...fields, "targetWidth", "targetHeight"]);

function resample(
  source: LocalTerrainRaster,
  width: number,
  height: number,
  targetWidth: number,
  targetHeight: number,
): LocalTerrainRaster {
  const elevationMeters: number[] = [];
  const waterClass: SurfaceWaterClass[] = [];
  const lerp = (a: number, b: number, t: number) => a + (b - a) * t;
  for (let y = 0; y < targetHeight; y++) {
    const yNumerator = (2 * y + 1) * height;
    const sy = Math.max(0, Math.min(height - 1, yNumerator / (2 * targetHeight) - 0.5));
    const top = Math.floor(sy), bottom = Math.min(top + 1, height - 1);
    const nearestY = Math.floor(yNumerator / (2 * targetHeight));
    for (let x = 0; x < targetWidth; x++) {
      const xNumerator = (2 * x + 1) * width;
      const sx = Math.max(0, Math.min(width - 1, xNumerator / (2 * targetWidth) - 0.5));
      const left = Math.floor(sx), right = Math.min(left + 1, width - 1);
      const nearestX = Math.floor(xNumerator / (2 * targetWidth));
      elevationMeters.push(lerp(
        lerp(source.elevationMeters[top * width + left]!, source.elevationMeters[top * width + right]!, sx - left),
        lerp(source.elevationMeters[bottom * width + left]!, source.elevationMeters[bottom * width + right]!, sx - left),
        sy - top,
      ));
      waterClass.push(source.waterClass[nearestY * width + nearestX]!);
    }
  }
  return { elevationMeters, waterClass };
}

/** Parse a bounded, local cell raster. No external lookups or inferred water. */
export function parseTerrainRaster(text: string): TerrainRasterDraft {
  if (text.length > TERRAIN_RASTER_MAX_BYTES || new TextEncoder().encode(text).byteLength > TERRAIN_RASTER_MAX_BYTES)
    throw new Error("Terrain raster exceeds the 1 MiB size limit.");
  let raw: unknown;
  try { raw = JSON.parse(text); } catch { throw new Error("Terrain raster must be valid JSON."); }
  if (typeof raw !== "object" || raw === null || Array.isArray(raw))
    throw new Error("Terrain raster must be a JSON object.");
  const { format, width, height, metersPerCell, seed, elevationMeters, waterClass, targetWidth, targetHeight } = raw as Record<string, unknown>;
  const v2 = format === "civic-foundry-terrain-v2";
  if ((!v2 && format !== "civic-foundry-terrain-v1") ||
      Object.keys(raw).some(key => !(v2 ? resampledFields : fields).has(key)))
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
  let outputWidth = width, outputHeight = height, outputSpacing = metersPerCell;
  if (v2) {
    if (typeof targetWidth !== "number" || !Number.isInteger(targetWidth) || targetWidth < 8 || targetWidth > 128 ||
        typeof targetHeight !== "number" || !Number.isInteger(targetHeight) || targetHeight < 8 || targetHeight > 128)
      throw new Error("Terrain raster target width and height must each be 8–128 cells.");
    if (targetWidth * height !== targetHeight * width)
      throw new Error("Terrain raster target must keep the source aspect ratio.");
    outputWidth = targetWidth;
    outputHeight = targetHeight;
    outputSpacing = metersPerCell * width / targetWidth;
    if (outputSpacing < 5 || outputSpacing > 250)
      throw new Error("Terrain raster target cell spacing must be 5–250 meters.");
  }
  const source = { elevationMeters: elevationMeters as number[], waterClass: waterClass as SurfaceWaterClass[] };
  const result = outputWidth === width && outputHeight === height
    ? source : resample(source, width, height, outputWidth, outputHeight);
  let waterCells = 0;
  let boundaryLand = false;
  result.waterClass.forEach((value, i) => {
    if (value !== "none") { waterCells++; return; }
    const x = i % outputWidth, y = Math.floor(i / outputWidth);
    if (x === 0 || x === outputWidth - 1 || y === 0 || y === outputHeight - 1) boundaryLand = true;
  });
  if (!boundaryLand) throw new Error("Leave at least one land cell on the map boundary for a regional road.");
  return Object.freeze({
    seed, width: outputWidth, height: outputHeight, metersPerCell: outputSpacing, waterCells,
    scenario: Object.freeze({
      id: "local-terrain-raster",
      generation: Object.freeze({ width: outputWidth, height: outputHeight, metersPerCell: outputSpacing, preset: "plain" as const }),
      importedRaster: Object.freeze({
        elevationMeters: Object.freeze([...result.elevationMeters]),
        waterClass: Object.freeze([...result.waterClass]),
      }),
    }),
  });
}
