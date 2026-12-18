import { LIFE_CYCLE_RULES } from '../../data/economy.ts';
import type { ServiceDepartment } from '../../data/services.ts';
import type { Building } from '../buildings/BuildingSystem.ts';
import { definitionForBuilding } from '../buildings/BuildingSystem.ts';

export type ServiceAccessInputs = Partial<Record<ServiceDepartment, number>>;
export type UnresolvedServiceInputs = Partial<Record<'fire' | 'police' | 'healthcare', number>>;

export type ServiceDemandInput = Readonly<{
  population: number;
  elementaryPupilsByHome?: ReadonlyMap<string, number>;
  workforce: number;
  unemployed: number;
  utilityByBuilding: Readonly<Record<string, { power: number; water: number }>>;
  wasteByBuilding: Readonly<Record<string, number>>;
  unresolvedByBuilding: Readonly<Record<string, UnresolvedServiceInputs>>;
  priorAccessByBuilding: Readonly<Record<string, ServiceAccessInputs>>;
}>;

export type BuildingServiceDemand = Readonly<{
  fire: number;
  police: number;
  healthcare: number;
  educationStudents: number;
  garbage: number;
}>;

export type ServiceDemandSnapshot = Readonly<{
  eligibleStudents: number;
  perBuilding: Readonly<Record<string, BuildingServiceDemand>>;
}>;

const clamp01 = (value: number): number => Math.max(0, Math.min(1, Number.isFinite(value) ? value : 0));

/**
 * CIV-03 fire prevention: derived per-building fire-risk assessment.
 *
 * The assessment is a pure function of existing authoritative inputs — zone
 * and building definition, residential occupancy (the same factor the fire
 * load below uses), building age, unresolved fire severity, and fire access
 * — and is never persisted: it is recomputed on read, so it enters no save
 * version and no checkpoint. It lives here because ServiceDemandSystem owns
 * the fire-load inputs it is derived from; IncidentSystem only consumes the
 * resulting chance multiplier.
 *
 * Age uses the life-cycle calendar (50-tick months, 12 per year = 600
 * ticks/year, the same mapping personhood ages use), not the development
 * finance amortization convention. The age contribution saturates at 40
 * years: older stock is as risky as this model distinguishes.
 *
 * Weights sum to 1, so the score is bounded to 0..1 by construction:
 * zone/use 0.35 (zone base blended with the definition's riskWeight),
 * occupancy 0.20, age 0.20, unresolved fire history 0.15 (severity sum,
 * saturating at 1), and fire-access gap 0.10. Non-residential occupancy is
 * not tracked by service demand, so commercial/industrial buildings carry
 * their use intensity through the zone/use term instead.
 */
export const FIRE_RISK_TICKS_PER_YEAR = LIFE_CYCLE_RULES.cadenceTicks * LIFE_CYCLE_RULES.monthsPerYear;
export const FIRE_RISK_AGE_SATURATION_YEARS = 40;
export const FIRE_RISK_WEIGHTS = Object.freeze({
  zoneUse: 0.35,
  occupancy: 0.2,
  buildingAge: 0.2,
  unresolvedFireHistory: 0.15,
  fireAccessGap: 0.1,
});
export const FIRE_RISK_BAND_THRESHOLDS = Object.freeze({ moderate: 0.3, high: 0.55 });
/** Fire incident chance multiplier bounds applied by IncidentSystem. */
export const FIRE_RISK_MULTIPLIER_BOUNDS = Object.freeze({ min: 0.5, max: 2 });

const FIRE_RISK_ZONE_BASE: Readonly<Record<Building['zone'], number>> = Object.freeze({
  residential: 0.15,
  commercial: 0.35,
  industrial: 0.55,
});

export type FireRiskBand = 'low' | 'moderate' | 'high';
export type FireRiskFactorName = 'zone-use' | 'occupancy' | 'building-age' | 'unresolved-fire-history' | 'fire-access-gap';
export type FireRiskFactor = Readonly<{ name: FireRiskFactorName; contribution: number }>;
export type FireRiskAssessment = Readonly<{
  buildingId: string;
  /** Bounded 0..1; the sum of the factor contributions. */
  score: number;
  band: FireRiskBand;
  ageYears: number;
  /** Every factor, sorted by contribution descending (ties by name, code-unit order). */
  factors: readonly FireRiskFactor[];
}>;
export type FireRiskInputs = Readonly<{
  tick: number;
  /** Residential occupancy factor 0..1, as derived for the fire load. */
  occupancy: number;
  /** Summed severity of active fire incidents at the building. */
  unresolvedFire: number;
  /** Fire service access 0..1. */
  fireAccess: number;
}>;
export type FireRiskCityInputs = Readonly<{
  tick: number;
  population: number;
  unresolvedByBuilding: Readonly<Record<string, UnresolvedServiceInputs>>;
  accessByBuilding: Readonly<Record<string, ServiceAccessInputs>>;
}>;

export const FIRE_RISK_FACTOR_LABELS: Readonly<Record<FireRiskFactorName, string>> = Object.freeze({
  'zone-use': 'Zone and use',
  occupancy: 'Occupancy',
  'building-age': 'Building age',
  'unresolved-fire-history': 'Unresolved fire history',
  'fire-access-gap': 'Fire access gap',
});

export function fireRiskBand(score: number): FireRiskBand {
  const bounded = clamp01(score);
  if (bounded >= FIRE_RISK_BAND_THRESHOLDS.high) return 'high';
  if (bounded >= FIRE_RISK_BAND_THRESHOLDS.moderate) return 'moderate';
  return 'low';
}

/**
 * Multiplier on the fire incident chance: 0.5x at score 0, neutral (1x) at
 * score 1/3 — near a typical occupied building — and 2x at score 1.
 */
export function fireRiskChanceMultiplier(score: number): number {
  const { min, max } = FIRE_RISK_MULTIPLIER_BOUNDS;
  return Math.max(min, Math.min(max, min + (max - min) * clamp01(score)));
}

export function assessFireRisk(
  building: Pick<Building, 'id' | 'zone' | 'definitionId' | 'completionTick'>,
  input: FireRiskInputs,
): FireRiskAssessment {
  const definition = definitionForBuilding(building);
  const tick = Number.isFinite(input.tick) ? input.tick : building.completionTick;
  const ageYears = Math.max(0, tick - building.completionTick) / FIRE_RISK_TICKS_PER_YEAR;
  const useRisk = clamp01(FIRE_RISK_ZONE_BASE[building.zone] * 0.6 + definition.riskWeight * 0.7);
  const factors: FireRiskFactor[] = [
    { name: 'zone-use', contribution: FIRE_RISK_WEIGHTS.zoneUse * useRisk },
    { name: 'occupancy', contribution: FIRE_RISK_WEIGHTS.occupancy * clamp01(input.occupancy) },
    {
      name: 'building-age',
      contribution: FIRE_RISK_WEIGHTS.buildingAge * Math.min(1, ageYears / FIRE_RISK_AGE_SATURATION_YEARS),
    },
    {
      name: 'unresolved-fire-history',
      contribution: FIRE_RISK_WEIGHTS.unresolvedFireHistory * clamp01(input.unresolvedFire),
    },
    { name: 'fire-access-gap', contribution: FIRE_RISK_WEIGHTS.fireAccessGap * (1 - clamp01(input.fireAccess)) },
  ];
  factors.sort((a, b) => b.contribution - a.contribution || (a.name < b.name ? -1 : a.name > b.name ? 1 : 0));
  const score = clamp01(factors.reduce((sum, factor) => sum + factor.contribution, 0));
  return Object.freeze({
    buildingId: building.id,
    score,
    band: fireRiskBand(score),
    ageYears,
    factors: Object.freeze(factors.map((factor) => Object.freeze(factor))),
  });
}

/**
 * Assessments for every occupied building, keyed by building id in code-unit
 * order. Occupancy is derived exactly as the fire load derives it:
 * population share by resident capacity over total residential capacity.
 */
export function assessFireRisks(
  buildings: readonly Building[],
  input: FireRiskCityInputs,
): ReadonlyMap<string, FireRiskAssessment> {
  const occupied = buildings
    .filter((building) => building.status === 'occupied')
    .sort((a, b) => (a.id < b.id ? -1 : a.id > b.id ? 1 : 0));
  const residentialCapacity = occupied
    .filter((building) => building.zone === 'residential')
    .reduce((sum, building) => sum + definitionForBuilding(building).residentCapacity, 0);
  const assessments = new Map<string, FireRiskAssessment>();
  for (const building of occupied) {
    const definition = definitionForBuilding(building);
    const populationShare = building.zone === 'residential' && residentialCapacity > 0
      ? Math.max(0, input.population) * definition.residentCapacity / residentialCapacity
      : 0;
    assessments.set(building.id, assessFireRisk(building, {
      tick: input.tick,
      occupancy: clamp01(populationShare / Math.max(1, definition.residentCapacity)),
      unresolvedFire: Math.max(0, input.unresolvedByBuilding[building.id]?.fire ?? 0),
      fireAccess: input.accessByBuilding[building.id]?.fire ?? 1,
    }));
  }
  return assessments;
}

/**
 * The prevention queue: occupied buildings ranked by fire risk descending,
 * ties broken by building id in code-unit order, independent of input order.
 * Pure derivation over assessments; no inspection state is persisted.
 */
export function rankFireInspectionPriorities(
  assessments: Iterable<FireRiskAssessment>,
): readonly FireRiskAssessment[] {
  return [...assessments].sort(
    (a, b) => b.score - a.score || (a.buildingId < b.buildingId ? -1 : a.buildingId > b.buildingId ? 1 : 0),
  );
}

export class ServiceDemandSystem {
  readonly schoolAgeShare = 0.18;

  evaluate(buildings: readonly Building[], input: ServiceDemandInput): ServiceDemandSnapshot {
    const occupied = buildings.filter((building) => building.status === 'occupied').sort((a, b) => a.id.localeCompare(b.id));
    const residential = occupied.filter((building) => building.zone === 'residential');
    const cohortPupils = input.elementaryPupilsByHome;
    const eligibleStudents = cohortPupils
      ? residential.reduce((total, home) => total + (cohortPupils.get(home.id) ?? 0), 0)
      : Math.max(0, Math.round(input.population * this.schoolAgeShare));
    const studentAllocation = cohortPupils ?? this.allocateStudents(residential, eligibleStudents);
    const residentialCapacity = residential.reduce((sum, building) => sum + definitionForBuilding(building).residentCapacity, 0);
    const unemploymentPressure = input.workforce <= 0 ? 0 : clamp01(input.unemployed / input.workforce);
    const perBuilding: Record<string, BuildingServiceDemand> = {};

    for (const building of occupied) {
      const definition = definitionForBuilding(building);
      const populationShare = building.zone === 'residential' && residentialCapacity > 0
        ? Math.max(0, input.population) * definition.residentCapacity / residentialCapacity
        : 0;
      const unresolved = input.unresolvedByBuilding[building.id] ?? {};
      const priorAccess = input.priorAccessByBuilding[building.id] ?? {};
      const utility = input.utilityByBuilding[building.id] ?? { power: 0, water: 0 };
      const waste = Math.max(0, input.wasteByBuilding[building.id] ?? 0);
      const occupancyFactor = clamp01(populationShare / Math.max(1, definition.residentCapacity));
      const baseFire = building.zone === 'industrial' ? 0.22 : building.zone === 'commercial' ? 0.12 : 0.08;
      const fire = baseFire
        + occupancyFactor * 0.08
        + (building.zone === 'industrial' ? 0.12 : 0)
        + Math.max(0, unresolved.fire ?? 0) * 0.05
        + (1 - clamp01(priorAccess.fire ?? 1)) * 0.08;
      const police = populationShare * 0.012
        + (building.zone === 'commercial' ? 0.16 : building.zone === 'industrial' ? 0.04 : 0)
        + unemploymentPressure * 0.08
        + Math.max(0, unresolved.police ?? 0) * 0.05
        + (1 - clamp01(priorAccess.police ?? 1)) * 0.05;
      const healthcare = populationShare * 0.01
        + (1 - clamp01(utility.water)) * 0.16
        + waste * 0.015
        + Math.max(0, unresolved.healthcare ?? 0) * 0.05
        + (1 - clamp01(priorAccess.healthcare ?? 1)) * 0.05;
      perBuilding[building.id] = Object.freeze({
        fire: Math.max(0, fire),
        police: Math.max(0, police),
        healthcare: Math.max(0, healthcare),
        educationStudents: studentAllocation.get(building.id) ?? 0,
        garbage: definition.garbageGeneration,
      });
    }

    return Object.freeze({ eligibleStudents, perBuilding: Object.freeze(perBuilding) });
  }

  private allocateStudents(residential: readonly Building[], total: number): Map<string, number> {
    const result = new Map<string, number>();
    if (residential.length === 0 || total <= 0) return result;
    const capacity = residential.reduce((sum, building) => sum + definitionForBuilding(building).residentCapacity, 0);
    let assigned = 0;
    const remainders: Array<{ id: string; remainder: number }> = [];
    for (const building of residential) {
      const raw = total * definitionForBuilding(building).residentCapacity / Math.max(1, capacity);
      const base = Math.floor(raw);
      result.set(building.id, base);
      assigned += base;
      remainders.push({ id: building.id, remainder: raw - base });
    }
    remainders.sort((a, b) => b.remainder - a.remainder || a.id.localeCompare(b.id));
    for (let i = 0; assigned < total; i++, assigned++) {
      const target = remainders[i % remainders.length];
      if (target) result.set(target.id, (result.get(target.id) ?? 0) + 1);
    }
    return result;
  }
}
