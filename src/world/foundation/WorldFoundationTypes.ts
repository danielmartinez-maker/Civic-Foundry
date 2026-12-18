import type { GeographySnapshot } from '../geography/GeographyTypes.ts';
import type { HydrologySnapshot, FloodResult } from '../hydrology/HydrologyTypes.ts';
import type { TerrainFieldSnapshot, SoilClass } from '../terrain/TerrainTypes.ts';
import type { HydrologySurvey } from '../hydrology/HydrologyModel.ts';
import type { TerrainCell } from '../terrain/TerrainGrid.ts';
import type { WorldGenerationConfig } from '../generation/WorldGenerationConfig.ts';

export type WorldFoundationMode = 'generated-1r' | 'legacy-flat' | 'legacy-explicit';
export type GeologicalSurvey = Readonly<{
  material: SoilClass;
  inPlaceVolumeM3: number;
  dryCutDepthMeters: number;
  dryCutVolumeM3: number;
  groundwaterDepthMeters: number;
  bedrockDepthMeters: number;
  contaminationIndex: number;
  constraints: readonly string[];
}>;
export type WatershedSurvey = HydrologySurvey & Readonly<{ outletKind: 'map edge' | 'internal' | 'lake' | 'river' | 'coast' }>;
export type LegacyTerrainSnapshot = Readonly<{ width: number; height: number; cells: readonly TerrainCell[] }>;
export type WorldFoundationSnapshot = Readonly<{
  mode: WorldFoundationMode;
  seed: number;
  config: WorldGenerationConfig;
  scenarioId: string | null;
  terrain: TerrainFieldSnapshot;
  hydrology: HydrologySnapshot;
  geography: GeographySnapshot;
  legacyCompatibility: LegacyTerrainSnapshot | null;
  lastFloodResult: FloodResult | null;
}>;

export type ClimateSeason = "winter" | "spring" | "summer" | "autumn";
export type SeasonalWeather = Readonly<{
  season: ClimateSeason;
  referenceTemperatureC: number;
  wetness: number;
}>;
export type LocalHeatExposure = Readonly<{
  weather: SeasonalWeather;
  airTemperatureC: number;
  landCoverOffsetC: number;
  developedFraction: number;
}>;

export type WorldGeneratedPayload = Readonly<{
  seed: number;
  preset: WorldGenerationConfig['preset'];
  width: number;
  height: number;
  scenarioId: string | null;
}>;
export type WorldMigratedTo1RPayload = Readonly<{ fromSaveVersion: number; mode: 'legacy-flat' }>;
export type FloodEventStartedPayload = Readonly<{ eventId: string; rainfallMm: number; durationHours: number }>;
export type FloodEventResolvedPayload = Readonly<{ eventId: string; floodedCells: number; balanceError: number }>;
