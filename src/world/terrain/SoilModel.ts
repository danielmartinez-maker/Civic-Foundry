import type { SoilClass, TerrainPhysicalSample } from "./TerrainTypes.ts";

export type SoilEngineeringProperties = Readonly<{
  infiltrationMmPerHour: number;
  bearingCapacityKpa: number;
  erodibility: number;
  preparationBase: number;
}>;

export const SOIL_PROPERTIES: Readonly<
  Record<SoilClass, SoilEngineeringProperties>
> = Object.freeze({
  rock: Object.freeze({
    infiltrationMmPerHour: 4,
    bearingCapacityKpa: 600,
    erodibility: 0.1,
    preparationBase: 1.05,
  }),
  gravel: Object.freeze({
    infiltrationMmPerHour: 35,
    bearingCapacityKpa: 300,
    erodibility: 0.2,
    preparationBase: 0.9,
  }),
  sand: Object.freeze({
    infiltrationMmPerHour: 28,
    bearingCapacityKpa: 180,
    erodibility: 0.45,
    preparationBase: 1.0,
  }),
  loam: Object.freeze({
    infiltrationMmPerHour: 18,
    bearingCapacityKpa: 160,
    erodibility: 0.35,
    preparationBase: 1.0,
  }),
  clay: Object.freeze({
    infiltrationMmPerHour: 5,
    bearingCapacityKpa: 120,
    erodibility: 0.25,
    preparationBase: 1.18,
  }),
  alluvium: Object.freeze({
    infiltrationMmPerHour: 12,
    bearingCapacityKpa: 90,
    erodibility: 0.55,
    preparationBase: 1.28,
  }),
  peat: Object.freeze({
    infiltrationMmPerHour: 8,
    bearingCapacityKpa: 35,
    erodibility: 0.3,
    preparationBase: 1.7,
  }),
  fill_disturbed: Object.freeze({
    infiltrationMmPerHour: 10,
    bearingCapacityKpa: 80,
    erodibility: 0.5,
    preparationBase: 1.35,
  }),
});

export type LandPreparationInputs = Readonly<{
  slope: number;
  soilClass: SoilClass;
  bedrockDepthMeters: number;
  groundwaterDepthMeters: number;
  contaminationIndex: number;
  floodSusceptibility: number;
}>;

function clamp(value: number, min: number, max: number): number {
  return Math.max(min, Math.min(max, value));
}
function requireFinite(name: string, value: number): void {
  if (!Number.isFinite(value)) throw new Error(`${name} must be finite`);
}

export function calculateLandPreparationMultiplier(
  input: LandPreparationInputs,
): number {
  requireFinite("slope", input.slope);
  requireFinite("bedrockDepthMeters", input.bedrockDepthMeters);
  requireFinite("groundwaterDepthMeters", input.groundwaterDepthMeters);
  requireFinite("contaminationIndex", input.contaminationIndex);
  requireFinite("floodSusceptibility", input.floodSusceptibility);
  if (
    input.slope < 0 ||
    input.bedrockDepthMeters < 0 ||
    input.groundwaterDepthMeters < 0
  )
    throw new Error(
      "terrain preparation depths and slope must be non-negative",
    );
  const soil = SOIL_PROPERTIES[input.soilClass];
  if (!soil) throw new Error(`invalid soil class: ${String(input.soilClass)}`);
  const slopeFactor = 1 + clamp(input.slope, 0, 1.5) * 0.85;
  const groundwaterFactor =
    1 + clamp((2.5 - input.groundwaterDepthMeters) / 2.5, 0, 1) * 0.35;
  const contaminationFactor = 1 + clamp(input.contaminationIndex, 0, 1) * 0.6;
  const bedrockFactor =
    1 + clamp((input.bedrockDepthMeters - 5) / 15, 0, 1) * 0.18;
  const floodFactor = 1 + clamp(input.floodSusceptibility, 0, 1) * 0.4;
  return clamp(
    soil.preparationBase *
      slopeFactor *
      groundwaterFactor *
      contaminationFactor *
      bedrockFactor *
      floodFactor,
    0.75,
    3.0,
  );
}

/** Derived site advice. Never persist this: TerrainField and HydrologyModel remain authoritative. */
export type LandSuitabilityInputs = Readonly<
  Pick<
    TerrainPhysicalSample,
    | "buildable"
    | "surfaceWater"
    | "slope"
    | "bearingCapacityKpa"
    | "groundwaterDepthMeters"
    | "contaminationIndex"
  > & { floodSusceptibility: number }
>;
export type LandSuitabilityResult = Readonly<{
  status: "suitable" | "conditional" | "excluded";
  constraints: readonly string[];
  rejectionReasons: readonly string[];
}>;

/**
 * Exclusion describes physical land that cannot host a new site without changing its
 * underlying terrain. Conditional constraints flag engineering/remediation costs,
 * not an unapproved zoning prohibition. Order is fixed for reproducible diagnostics.
 */
export function assessLandSuitability(
  input: LandSuitabilityInputs,
): LandSuitabilityResult {
  for (const [name, value] of [
    ["slope", input.slope],
    ["bearingCapacityKpa", input.bearingCapacityKpa],
    ["groundwaterDepthMeters", input.groundwaterDepthMeters],
    ["contaminationIndex", input.contaminationIndex],
    ["floodSusceptibility", input.floodSusceptibility],
  ] as const) {
    if (!Number.isFinite(value)) throw new Error(`${name} must be finite`);
  }
  if (
    input.slope < 0 ||
    input.bearingCapacityKpa <= 0 ||
    input.groundwaterDepthMeters < 0
  )
    throw new Error(
      "invalid terrain suitability geometry or bearingCapacityKpa",
    );
  if (input.contaminationIndex < 0 || input.contaminationIndex > 1)
    throw new Error("contaminationIndex must be within [0, 1]");
  if (input.floodSusceptibility < 0 || input.floodSusceptibility > 1)
    throw new Error("floodSusceptibility must be within [0, 1]");

  const rejectionReasons: string[] = [];
  if (input.surfaceWater !== "none")
    rejectionReasons.push("terrain-surface-water");
  if (input.slope > 0.7) rejectionReasons.push("terrain-steep-slope");
  if (!input.buildable && rejectionReasons.length === 0)
    rejectionReasons.push("terrain-unbuildable");

  const constraints: string[] = [];
  if (input.slope >= 0.3) constraints.push("terrain-steep-grading");
  if (input.bearingCapacityKpa < 100) constraints.push("terrain-weak-bearing");
  if (input.groundwaterDepthMeters < 1.5)
    constraints.push("terrain-shallow-groundwater");
  if (input.contaminationIndex >= 0.5)
    constraints.push("terrain-contamination");
  if (input.floodSusceptibility >= 0.65)
    constraints.push("terrain-flood-exposure");

  return Object.freeze({
    status: rejectionReasons.length
      ? "excluded"
      : constraints.length
        ? "conditional"
        : "suitable",
    constraints: Object.freeze(constraints),
    rejectionReasons: Object.freeze(rejectionReasons),
  });
}
