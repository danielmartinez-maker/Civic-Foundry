import { clamp01 } from '../core/types.ts';

export class PopulationSystem {
  population: number;

  constructor(initialPopulation = 0) {
    this.population = Math.max(0, Math.floor(initialPopulation));
  }

  update(residentialCapacity: number, attractiveness: number): void {
    const capacity = Math.max(0, Math.floor(residentialCapacity));
    if (this.population > capacity) this.population = capacity;
    if (capacity === 0) {
      this.population = 0;
      return;
    }
    const score = clamp01(attractiveness);
    if (score < 0.3) {
      this.population = Math.max(0, this.population - 2);
    } else if (this.population < capacity) {
      this.population = Math.min(capacity, this.population + Math.max(1, Math.floor(2 * score)));
    }
  }

  restore(population: number): void {
    if (!Number.isFinite(population) || population < 0) throw new Error('invalid population restore');
    this.population = Math.floor(population);
  }
}

// ---- Phase 8.1 households and people.
import { AGE_GROUPS, EDUCATION_LEVELS, HOUSEHOLD_RULES, HOUSEHOLD_TYPES, MORTGAGE_RULES, type AgeGroup, type EducationLevel, type HouseholdType } from '../../data/economy.ts';
import { HOUSING_BAND_PROFILES, type HousingIncomeBand, type HousingTenure } from '../housing/HousingEconomics.ts';

/** Residents the housing system has placed in one building, by income band and tenure. */
export type HouseholdAllocation = Readonly<{ buildingId: string; band: HousingIncomeBand; tenure: HousingTenure; residents: number }>;
/** A weighted cohort of identical households living in one building. Money is in cents per household. */
export type HouseholdCohort = Readonly<{ buildingId: string; band: HousingIncomeBand; tenure: HousingTenure; type: HouseholdType; households: number; savings: number; debt: number }>;
export type HouseholdSnapshot = Readonly<{ cohorts: readonly HouseholdCohort[]; formedHouseholds: number; lastSettledTick: number }>;
export type EmploymentStatus = 'student' | 'employed' | 'unemployed' | 'retired';
/** The weighted people of the city, derived from household membership. */
export type PeopleSummary = Readonly<{
  households: number;
  people: number;
  averageHouseholdSize: number;
  byType: Readonly<Record<HouseholdType, number>>;
  byAge: Readonly<Record<AgeGroup, number>>;
  byEducation: Readonly<Record<EducationLevel, number>>;
  byStatus: Readonly<Record<EmploymentStatus, number>>;
  laborForce: number;
  vehicles: number;
  averageSavings: number;
  householdsInDebt: number;
  totalDebt: number;
}>;

const EPSILON = 1e-9;
/** Plural names of each household type, for the panel and inspector. */
export const HOUSEHOLD_TYPE_LABELS: Readonly<Record<HouseholdType, string>> = Object.freeze({
  young_single: 'young singles',
  single: 'singles',
  couple: 'couples',
  family: 'families',
  single_parent: 'single parents',
  senior_single: 'single seniors',
  senior_couple: 'senior couples',
});
const BANDS: readonly HousingIncomeBand[] = Object.freeze(['lower', 'middle', 'upper']);
const TENURES: readonly HousingTenure[] = Object.freeze(['renter', 'owner']);
const cohortKey = (item: Readonly<{ buildingId: string; band: string; tenure: string; type?: string }>): string => `${item.buildingId}|${item.band}|${item.tenure}${item.type === undefined ? '' : `|${item.type}`}`;
/** People in one household of a type. */
export const householdSize = (type: HouseholdType): number => AGE_GROUPS.reduce((sum, age) => sum + HOUSEHOLD_RULES.members[type][age], 0);
const zeroRecord = <K extends string>(keys: readonly K[]): Record<K, number> => Object.fromEntries(keys.map((key) => [key, 0])) as Record<K, number>;

/** Share of a band's new residents who arrive as each household type. */
export function residentShares(band: HousingIncomeBand): Readonly<Record<HouseholdType, number>> {
  const mix = HOUSEHOLD_RULES.typeMix[band];
  const total = HOUSEHOLD_TYPES.reduce((sum, type) => sum + mix[type] * householdSize(type), 0);
  return Object.freeze(Object.fromEntries(HOUSEHOLD_TYPES.map((type) => [type, (mix[type] * householdSize(type)) / total])) as Record<HouseholdType, number>);
}

/** Cents a newly formed household of a band arrives with. */
export const startingSavings = (band: HousingIncomeBand): number => Math.round(HOUSING_BAND_PROFILES[band].monthlyIncome * MORTGAGE_RULES.savingsMonths[band] * 100);

/** Monthly income of one household, given the city's employment rate. */
export function householdIncome(band: HousingIncomeBand, type: HouseholdType, employmentRate: number): number {
  const income = HOUSING_BAND_PROFILES[band].monthlyIncome;
  const members = HOUSEHOLD_RULES.members[type];
  if (members.youth + members.adult === 0) return income * HOUSEHOLD_RULES.pensionShare;
  const rate = Math.min(1, Math.max(0, employmentRate));
  return income * (HOUSEHOLD_RULES.unemployedIncomeShare + (1 - HOUSEHOLD_RULES.unemployedIncomeShare) * rate);
}

/**
 * Phase 8.1 household registry: the city's residents as weighted household cohorts, each
 * living in one building with an income band, a tenure and a household type. It follows the
 * housing system's placements exactly: new residents arrive as the band's mix of household
 * types, and residents leaving a building take a proportional share of every cohort there.
 * Households pay for housing and living out of income each month, saving the rest or
 * borrowing when they fall short.
 */
export class HouseholdRegistry {
  private cohorts = new Map<string, { -readonly [K in keyof HouseholdCohort]: HouseholdCohort[K] }>();
  private formedHouseholds = 0;
  private lastSettledTick = -1;
  private reconciledWith: readonly HouseholdAllocation[] | null = null;

  /**
   * Brings every building's households in line with the residents placed there. Placements the
   * registry has already followed, passed as the same array, are skipped.
   */
  reconcile(allocations: readonly HouseholdAllocation[]): void {
    if (allocations === this.reconciledWith) return;
    this.reconciledWith = allocations;
    const targets = new Map<string, HouseholdAllocation>();
    for (const allocation of allocations) {
      if (!Number.isFinite(allocation.residents) || allocation.residents < 0) throw new Error(`invalid residents for ${allocation.buildingId}`);
      const key = cohortKey(allocation);
      const existing = targets.get(key);
      targets.set(key, existing ? { ...allocation, residents: existing.residents + allocation.residents } : allocation);
    }
    const byAllocation = new Map<string, string[]>();
    // Sorted, so sums and scaling round the same way after a save is reloaded.
    for (const key of [...this.cohorts.keys()].sort()) {
      const cohort = this.cohorts.get(key)!;
      const allocationKey = cohortKey({ buildingId: cohort.buildingId, band: cohort.band, tenure: cohort.tenure });
      if (!targets.has(allocationKey)) this.cohorts.delete(key);
      else byAllocation.set(allocationKey, [...(byAllocation.get(allocationKey) ?? []), key]);
    }
    for (const key of [...targets.keys()].sort()) {
      const target = targets.get(key)!;
      const keys = byAllocation.get(key) ?? [];
      const current = keys.reduce((sum, item) => sum + this.cohorts.get(item)!.households * householdSize(this.cohorts.get(item)!.type), 0);
      if (target.residents <= EPSILON) {
        for (const item of keys) this.cohorts.delete(item);
      } else if (current > target.residents + EPSILON) {
        const factor = target.residents / current;
        for (const item of keys) this.cohorts.get(item)!.households *= factor;
      } else if (target.residents > current + EPSILON) {
        this.arrive(target, target.residents - current);
      }
    }
  }

  private arrive(target: HouseholdAllocation, residents: number): void {
    const shares = residentShares(target.band);
    const savings = startingSavings(target.band);
    for (const type of HOUSEHOLD_TYPES) {
      const added = (residents * shares[type]) / householdSize(type);
      if (added <= 0) continue;
      const key = cohortKey({ ...target, type });
      const cohort = this.cohorts.get(key);
      this.formedHouseholds += added;
      if (!cohort) {
        this.cohorts.set(key, { buildingId: target.buildingId, band: target.band, tenure: target.tenure, type, households: added, savings, debt: 0 });
        continue;
      }
      const total = cohort.households + added;
      cohort.savings = Math.round((cohort.savings * cohort.households + savings * added) / total);
      cohort.debt = Math.round((cohort.debt * cohort.households) / total);
      cohort.households = total;
    }
  }

  /**
   * One month of household finances: income less living costs and housing pays down debt
   * first, then goes to savings; a shortfall draws savings down, then becomes debt.
   */
  settleMonth(input: Readonly<{ tick: number; employmentRate: number; housingCost: (buildingId: string, tenure: HousingTenure) => number }>): void {
    for (const key of [...this.cohorts.keys()].sort()) {
      const cohort = this.cohorts.get(key)!;
      const income = householdIncome(cohort.band, cohort.type, input.employmentRate);
      const housing = Math.max(0, input.housingCost(cohort.buildingId, cohort.tenure));
      let net = Math.round((income * (1 - HOUSEHOLD_RULES.livingCostShare[cohort.band]) - housing) * 100);
      if (net >= 0) {
        const repaid = Math.min(cohort.debt, net);
        cohort.debt -= repaid;
        cohort.savings += net - repaid;
      } else {
        net = -net;
        const drawn = Math.min(cohort.savings, net);
        cohort.savings -= drawn;
        cohort.debt += net - drawn;
      }
    }
    this.lastSettledTick = input.tick;
  }

  /** Weighted people living in registered households. */
  people(): number {
    let total = 0;
    for (const key of [...this.cohorts.keys()].sort()) total += this.cohorts.get(key)!.households * householdSize(this.cohorts.get(key)!.type);
    return total;
  }

  /** The households living in one building, sorted by type. */
  householdsIn(buildingId: string): readonly HouseholdCohort[] {
    return [...this.cohorts.values()].filter((cohort) => cohort.buildingId === buildingId).sort((a, b) => cohortKey(a).localeCompare(cohortKey(b))).map((cohort) => Object.freeze({ ...cohort }));
  }

  /** The city's people by age, education and activity, derived from household membership. */
  summary(employmentRate: number, carOwnership: Readonly<Record<HousingIncomeBand, number>>): PeopleSummary {
    const byType = zeroRecord(HOUSEHOLD_TYPES);
    const byAge = zeroRecord(AGE_GROUPS);
    const byEducation = zeroRecord(EDUCATION_LEVELS);
    const byStatus = zeroRecord<EmploymentStatus>(['student', 'employed', 'unemployed', 'retired']);
    const rate = Math.min(1, Math.max(0, employmentRate));
    let households = 0;
    let vehicles = 0;
    let savings = 0;
    let householdsInDebt = 0;
    let totalDebt = 0;
    for (const key of [...this.cohorts.keys()].sort()) {
      const cohort = this.cohorts.get(key)!;
      const weight = cohort.households;
      const members = HOUSEHOLD_RULES.members[cohort.type];
      households += weight;
      byType[cohort.type] += weight;
      for (const age of AGE_GROUPS) byAge[age] += weight * members[age];
      const grownUps = weight * (members.youth + members.adult + members.senior);
      for (const level of EDUCATION_LEVELS) byEducation[level] += grownUps * HOUSEHOLD_RULES.education[cohort.band][level];
      const youthStudents = weight * members.youth * HOUSEHOLD_RULES.youthStudentShare;
      const labor = weight * members.adult + weight * members.youth - youthStudents;
      byStatus.student += weight * members.child + youthStudents;
      byStatus.retired += weight * members.senior;
      byStatus.employed += labor * rate;
      byStatus.unemployed += labor * (1 - rate);
      vehicles += weight * Math.min(HOUSEHOLD_RULES.maxVehiclesPerHousehold, members.youth + members.adult + members.senior) * carOwnership[cohort.band];
      savings += weight * cohort.savings;
      if (cohort.debt > 0) householdsInDebt += weight;
      totalDebt += weight * cohort.debt;
    }
    const people = AGE_GROUPS.reduce((sum, age) => sum + byAge[age], 0);
    return Object.freeze({
      households,
      people,
      averageHouseholdSize: households > 0 ? people / households : 0,
      byType: Object.freeze(byType),
      byAge: Object.freeze(byAge),
      byEducation: Object.freeze(byEducation),
      byStatus: Object.freeze(byStatus),
      laborForce: byStatus.employed + byStatus.unemployed,
      vehicles,
      averageSavings: households > 0 ? savings / households / 100 : 0,
      householdsInDebt,
      totalDebt: totalDebt / 100,
    });
  }

  snapshot(): HouseholdSnapshot {
    return {
      cohorts: [...this.cohorts.keys()].sort().map((key) => ({ ...this.cohorts.get(key)! })),
      formedHouseholds: this.formedHouseholds,
      lastSettledTick: this.lastSettledTick,
    };
  }

  restore(snapshot: HouseholdSnapshot): void {
    if (!snapshot || !Array.isArray(snapshot.cohorts)) throw new Error('invalid household snapshot');
    const cents = (value: unknown, label: string): number => {
      if (typeof value !== 'number' || !Number.isSafeInteger(value) || value < 0) throw new Error(`invalid household ${label}`);
      return value;
    };
    const cohorts = new Map<string, { -readonly [K in keyof HouseholdCohort]: HouseholdCohort[K] }>();
    for (const raw of snapshot.cohorts as readonly HouseholdCohort[]) {
      if (typeof raw?.buildingId !== 'string' || raw.buildingId.length === 0) throw new Error('invalid household building');
      if (!BANDS.includes(raw.band)) throw new Error('invalid household band');
      if (!TENURES.includes(raw.tenure)) throw new Error('invalid household tenure');
      if (!HOUSEHOLD_TYPES.includes(raw.type)) throw new Error('invalid household type');
      if (typeof raw.households !== 'number' || !Number.isFinite(raw.households) || raw.households <= 0) throw new Error('invalid household weight');
      const key = cohortKey(raw);
      if (cohorts.has(key)) throw new Error(`duplicate household cohort ${key}`);
      cohorts.set(key, { buildingId: raw.buildingId, band: raw.band, tenure: raw.tenure, type: raw.type, households: raw.households, savings: cents(raw.savings, 'savings'), debt: cents(raw.debt, 'debt') });
    }
    if (typeof snapshot.formedHouseholds !== 'number' || !Number.isFinite(snapshot.formedHouseholds) || snapshot.formedHouseholds < 0) throw new Error('invalid formed households');
    if (!Number.isSafeInteger(snapshot.lastSettledTick) || snapshot.lastSettledTick < -1) throw new Error('invalid household settlement tick');
    this.cohorts = cohorts;
    this.reconciledWith = null;
    this.formedHouseholds = snapshot.formedHouseholds;
    this.lastSettledTick = snapshot.lastSettledTick;
  }
}
