export type UtilityFacilityType = 'power' | 'water' | 'landfill';

export type UtilityDefinition = Readonly<{
  id: UtilityFacilityType;
  constructionCost: number;
  operatingCost: number;
  capacity: number;
}>;

export const WATER_SUPPLY_RULES = Object.freeze({
  passIntervalTicks: 10,
  storageCapacityPerFacility: 150,
});

// Abstract source and pump limits in water units per supply pass.
export const WATER_INTAKE_RULES = Object.freeze({
  reachCells: 4,
  ratedLiftMeters: 8,
  shutoffLiftMeters: 48,
  yieldPerRootCatchmentCell: 10,
});

export const WASTEWATER_RULES = Object.freeze({
  passIntervalTicks: 10,
  returnNumerator: 4,
  returnDenominator: 5,
  queueCapacityPerFacility: 150,
});

export const UTILITY_DEFINITIONS: Readonly<Record<UtilityFacilityType, UtilityDefinition>> = Object.freeze({
  power: Object.freeze({ id: 'power', constructionCost: 18_000, operatingCost: 260, capacity: 180 }),
  water: Object.freeze({ id: 'water', constructionCost: 12_000, operatingCost: 170, capacity: 150 }),
  landfill: Object.freeze({ id: 'landfill', constructionCost: 10_000, operatingCost: 140, capacity: 90 }),
});
