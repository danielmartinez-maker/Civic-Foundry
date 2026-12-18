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
import { AGE_GROUPS, EDUCATION_LEVELS, HOUSEHOLD_RULES, HOUSEHOLD_TYPES, LIFE_CYCLE_RULES, MORTGAGE_RULES, PERSONHOOD_RULES, type AgeGroup, type EducationLevel, type HouseholdType } from '../../data/economy.ts';
import { HOUSING_BAND_PROFILES, type HousingIncomeBand, type HousingTenure } from '../housing/HousingEconomics.ts';

/** Residents the housing system has placed in one building, by income band and tenure. */
export type HouseholdAllocation = Readonly<{ buildingId: string; band: HousingIncomeBand; tenure: HousingTenure; residents: number }>;
/** A weighted cohort of identical households living in one building. Money is in cents per household. */
export type HouseholdCohort = Readonly<{ buildingId: string; band: HousingIncomeBand; tenure: HousingTenure; type: HouseholdType; households: number; savings: number; debt: number }>;
export type HouseholdSnapshot = Readonly<{ cohorts: readonly HouseholdCohort[]; formedHouseholds: number; lastSettledTick: number }>;
export type EmploymentStatus = 'student' | 'employed' | 'unemployed' | 'retired';
/** People who have passed each life event since the city began, weighted. */
export type LifeCycleTotals = Readonly<{ births: number; deaths: number; graduations: number; cameOfAge: number; retirements: number; leftHome: number }>;
/** Fractions of a birth and a death carried between months, and the life events so far. */
export type LifeCycleSnapshot = Readonly<{ carriedBirths: number; carriedDeaths: number; totals: LifeCycleTotals; lastMonthTick: number }>;
type Home = Readonly<{ buildingId: string; band: HousingIncomeBand; tenure: HousingTenure }>;
const LIFE_CYCLE_TOTALS = Object.freeze(['births', 'deaths', 'graduations', 'cameOfAge', 'retirements', 'leftHome'] as const);
/**
 * Most weighted life events any one month can accrue. The fastest flow, coming of age,
 * moves 1/84 of young singles a month and every other flow is slower per resident, so
 * 10^7 events in a month would need over 8×10^8 residents in the affected groups alone:
 * orders of magnitude beyond any city the supported worlds can hold, at any month count.
 */
const MAX_LIFE_CYCLE_EVENTS_PER_MONTH = 10_000_000;
/**
 * Absolute ceiling on any one life-event total, on top of the per-month bound: even at
 * the fastest flow (1/84 of residents a month) a city of 10^8 — far beyond any supported
 * world — needs over 10^5 months to accrue 10^12 events, so no genuine save reaches it,
 * and inflating the month tick (or the save clock) cannot loosen the bound past it.
 */
const MAX_LIFE_CYCLE_TOTAL = 1e12;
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
/** Code-unit comparison, so ordering is identical in every ICU locale. */
const compareCodeUnits = (a: string, b: string): number => (a < b ? -1 : a > b ? 1 : 0);
/** Shares `target` across items in proportion to their weights, capped per item. */
function allocateProportionally(weights: readonly number[], caps: readonly number[], target: number): number[] {
  const allocation = weights.map(() => 0);
  if (!(target > 0)) return allocation;
  const order = weights.map((_, index) => index).filter((index) => (weights[index] ?? 0) > 0).sort((a, b) => {
    const ratioA = (caps[a] ?? 0) / (weights[a] ?? 1);
    const ratioB = (caps[b] ?? 0) / (weights[b] ?? 1);
    return ratioA < ratioB ? -1 : ratioA > ratioB ? 1 : a - b;
  });
  let remainingTarget = target;
  let remainingWeight = order.reduce((sum, index) => sum + (weights[index] ?? 0), 0);
  for (let position = 0; position < order.length; position++) {
    if (!(remainingWeight > 0)) break;
    const index = order[position]!;
    const weight = weights[index] ?? 0;
    const cap = caps[index] ?? 0;
    const multiplier = remainingTarget / remainingWeight;
    if (multiplier * weight <= cap) {
      for (let rest = position; rest < order.length; rest++) {
        const other = order[rest]!;
        allocation[other] = multiplier * (weights[other] ?? 0);
      }
      break;
    }
    allocation[index] = cap;
    remainingTarget -= cap;
    remainingWeight -= weight;
  }
  return allocation;
}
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
 * Personhood P1 stateless per-person hash draws, copying the RandomStreamRegistry
 * FNV-1a/mix32 construction (src/simulation/kernel/RandomStreamRegistry.ts) applied to
 * (rootSeed, seq, salt) instead of sequentially: the same seq draws the same value in
 * any materialisation order, at any tick, forever — which is what makes lazy
 * per-building materialisation agree with a citywide pass. Reads never touch a stream.
 */
function personMix32(value: number): number {
  let x = value >>> 0;
  x ^= x >>> 16;
  x = Math.imul(x, 0x7feb352d) >>> 0;
  x ^= x >>> 15;
  x = Math.imul(x, 0x846ca68b) >>> 0;
  x ^= x >>> 16;
  return (x >>> 0) || 0x6d2b79f5;
}

/** Uniform draw in [0, 1) for one person and purpose salt. Throws on invalid inputs rather than clamping. */
export function personHashU01(rootSeed: number, seq: number, salt: number): number {
  if (!Number.isSafeInteger(rootSeed)) throw new Error('invalid personhood root seed');
  if (!Number.isSafeInteger(seq) || seq < 1) throw new Error(`invalid person sequence ${seq}`);
  if (!Number.isSafeInteger(salt)) throw new Error('invalid personhood hash salt');
  return personMix32((rootSeed >>> 0) ^ Math.imul(seq, 0x9e3779b1) ^ (salt >>> 0)) / 0x100000000;
}

/** Integer draw in [0, bound) for one person and purpose salt. */
export function personHashInt(rootSeed: number, seq: number, salt: number, bound: number): number {
  if (!Number.isSafeInteger(bound) || bound < 1) throw new Error(`invalid personhood hash bound ${bound}`);
  return Math.floor(personHashU01(rootSeed, seq, salt) * bound);
}

const LAST_NAME_SALT_XOR = 0xa53a9d3d;
/** Display name generated on read from the seq's hash draws over `PERSONHOOD_RULES.namePools`; never stored. */
export function displayNameFor(rootSeed: number, seq: number): string {
  const first = PERSONHOOD_RULES.namePools.first[personHashInt(rootSeed, seq, PERSONHOOD_RULES.hashSalt.name, PERSONHOOD_RULES.namePools.first.length)]!;
  const last = PERSONHOOD_RULES.namePools.last[personHashInt(rootSeed, seq, (PERSONHOOD_RULES.hashSalt.name ^ LAST_NAME_SALT_XOR) >>> 0, PERSONHOOD_RULES.namePools.last.length)]!;
  return `${first} ${last}`;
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
  /**
   * Monotonically increasing count of changes to cohort types or weights:
   * bumped by reconcile when it actually changes cohorts, by every life-cycle
   * month, and by restore/restoreLifeCycle. Money settling does not bump it
   * (weights and types are untouched). Derived-state caches (travel demand)
   * key on it so no cohort change can be missed, whatever path produced it.
   * Deliberately NOT persisted: it is not part of HouseholdSnapshot or any
   * save version, and a restored registry starts its own count from the
   * restore bump, so a restored core always recomputes derived state.
   */
  private cohortRevision = 0;
  private formedHouseholds = 0;
  private lastSettledTick = -1;
  private reconciledWith: readonly HouseholdAllocation[] | null = null;
  private carried = { births: 0, deaths: 0 };
  private totals: { -readonly [K in keyof LifeCycleTotals]: number } = { births: 0, deaths: 0, graduations: 0, cameOfAge: 0, retirements: 0, leftHome: 0 };
  private lastMonthTick = -1;

  /**
   * Brings every building's households in line with the residents placed there. Placements the
   * registry has already followed, passed as the same array, are skipped.
   */
  reconcile(allocations: readonly HouseholdAllocation[]): void {
    if (allocations === this.reconciledWith) return;
    const targets = new Map<string, HouseholdAllocation>();
    for (const allocation of allocations) {
      if (!Number.isFinite(allocation.residents) || allocation.residents < 0) throw new Error(`invalid residents for ${allocation.buildingId}`);
      const key = cohortKey(allocation);
      const existing = targets.get(key);
      targets.set(key, existing ? { ...allocation, residents: existing.residents + allocation.residents } : allocation);
    }
    const byAllocation = new Map<string, string[]>();
    let changed = false;
    // Sorted, so sums and scaling round the same way after a save is reloaded.
    for (const key of [...this.cohorts.keys()].sort()) {
      const cohort = this.cohorts.get(key)!;
      const allocationKey = cohortKey({ buildingId: cohort.buildingId, band: cohort.band, tenure: cohort.tenure });
      if (!targets.has(allocationKey)) {
        this.cohorts.delete(key);
        changed = true;
      } else byAllocation.set(allocationKey, [...(byAllocation.get(allocationKey) ?? []), key]);
    }
    for (const key of [...targets.keys()].sort()) {
      const target = targets.get(key)!;
      const keys = byAllocation.get(key) ?? [];
      const current = keys.reduce((sum, item) => sum + this.cohorts.get(item)!.households * householdSize(this.cohorts.get(item)!.type), 0);
      if (target.residents <= EPSILON) {
        if (keys.length > 0) changed = true;
        for (const item of keys) this.cohorts.delete(item);
      } else if (current > target.residents + EPSILON) {
        const factor = target.residents / current;
        for (const item of keys) this.cohorts.get(item)!.households *= factor;
        changed = true;
      } else if (target.residents > current + EPSILON) {
        this.arrive(target, target.residents - current);
        changed = true;
      }
    }
    // Recorded only once the placements have been validated and followed, so a
    // reconcile that throws can be retried with the same array instead of being
    // silently identity-skipped.
    this.reconciledWith = allocations;
    if (changed) this.cohortRevision++;
  }

  /** Moves households of one type in a home to other types, keeping their money per household. */
  private shift(home: Home, from: HouseholdType, households: number, to: readonly Readonly<{ type: HouseholdType; per: number; savings?: number }>[]): number {
    const source = this.cohorts.get(cohortKey({ ...home, type: from }));
    if (!source || households <= 0) return 0;
    const moved = Math.min(households, source.households);
    const { savings, debt } = source;
    source.households -= moved;
    if (source.households <= 1e-12) this.cohorts.delete(cohortKey({ ...home, type: from }));
    for (const target of to) this.add(home, target.type, moved * target.per, target.savings ?? savings, target.savings === undefined ? debt : 0);
    return moved;
  }

  private add(home: Home, type: HouseholdType, households: number, savings: number, debt: number): void {
    if (households <= 0) return;
    const key = cohortKey({ ...home, type });
    const cohort = this.cohorts.get(key);
    if (!cohort) {
      this.cohorts.set(key, { buildingId: home.buildingId, band: home.band, tenure: home.tenure, type, households, savings, debt });
      return;
    }
    const total = cohort.households + households;
    cohort.savings = Math.round((cohort.savings * cohort.households + savings * households) / total);
    cohort.debt = Math.round((cohort.debt * cohort.households + debt * households) / total);
    cohort.households = total;
  }

  private weightOf(home: Home, type: HouseholdType): number {
    return this.cohorts.get(cohortKey({ ...home, type }))?.households ?? 0;
  }

  /**
   * One month of the life cycle. Young singles come of age, working-age singles and couples
   * retire, and grown children leave home as young singles: these keep every home's headcount.
   * Births turn couples into families and singles into single parents; senior deaths remove a
   * single senior or one of a senior couple. Births and deaths accrue citywide and happen in
   * whole people, spread across homes by their rates, so the population stays a whole number.
   * Returns the residents each home gained or lost, for the housing system and population.
   */
  lifeCycleMonth(tick: number, room: (buildingId: string, tenure: HousingTenure) => number = () => Number.POSITIVE_INFINITY, graduationOpportunity = 1): readonly HouseholdAllocation[] {
    if (!Number.isFinite(graduationOpportunity) || graduationOpportunity < 0 || graduationOpportunity > 1) throw new Error('graduation opportunity must be within 0..1');
    const month = 1 / LIFE_CYCLE_RULES.monthsPerYear;
    const familyChildren = HOUSEHOLD_RULES.members.family.child;
    const parentChildren = HOUSEHOLD_RULES.members.single_parent.child;
    const seniorCouple = HOUSEHOLD_RULES.members.senior_couple.senior;
    const homes = new Map<string, Home>();
    for (const key of [...this.cohorts.keys()].sort()) {
      const cohort = this.cohorts.get(key)!;
      homes.set(cohortKey({ buildingId: cohort.buildingId, band: cohort.band, tenure: cohort.tenure }), { buildingId: cohort.buildingId, band: cohort.band, tenure: cohort.tenure });
    }
    const ordered = [...homes.entries()].sort((a, b) => compareCodeUnits(a[0], b[0])).map(([, home]) => home);
    // Every life-cycle move this month is drawn from the households living here at the
    // start of the month, so no move cascades into another move in the same month.
    const expected = ordered.map((home) => {
      const coupleWeight = this.weightOf(home, 'couple');
      const singleWeight = this.weightOf(home, 'single');
      return {
        home,
        coupleWeight,
        singleWeight,
        youngWeight: this.weightOf(home, 'young_single'),
        familyWeight: this.weightOf(home, 'family'),
        singleParentWeight: this.weightOf(home, 'single_parent'),
        couples: coupleWeight * LIFE_CYCLE_RULES.coupleBirths * month,
        singles: singleWeight * LIFE_CYCLE_RULES.singleBirths * month,
        seniorSingles: this.weightOf(home, 'senior_single') * LIFE_CYCLE_RULES.seniorDeaths * month,
        seniorCouples: this.weightOf(home, 'senior_couple') * seniorCouple * LIFE_CYCLE_RULES.seniorDeaths * month,
      };
    });
    const expectedBirths = expected.reduce((sum, item) => sum + item.couples * familyChildren + item.singles * parentChildren, 0);
    const expectedDeaths = expected.reduce((sum, item) => sum + item.seniorSingles + item.seniorCouples, 0);
    // No more than every eligible household can have a child or lose a member this month.
    const birthMultiple = this.eventMultiple('births', expectedBirths, 1 / (Math.max(LIFE_CYCLE_RULES.coupleBirths, LIFE_CYCLE_RULES.singleBirths) * month));
    const deaths = this.eventMultiple('deaths', expectedDeaths, 1 / (seniorCouple * LIFE_CYCLE_RULES.seniorDeaths * month));
    this.settleCarried('deaths', expectedDeaths, deaths * expectedDeaths);
    // A home's children need room in their building for their tenure. A senior death this
    // month frees a place there, so planned deaths here count towards this month's room:
    // a birth claimed against a death's place is in place before the next legacy refill
    // can give that vacancy to a new arrival. Planned births are shared across homes in
    // proportion to their expected births, capped by the room in their building and
    // tenure and by the eligible households in each home, then scaled to a whole number.
    const planned = expected.map((item) => (item.couples * familyChildren + item.singles * parentChildren) * birthMultiple);
    const birthCaps = expected.map((item, index) => {
      const people = planned[index] ?? 0;
      if (people <= 0 || birthMultiple <= 0) return 0;
      let capFactor = Number.POSITIVE_INFINITY;
      if (item.coupleWeight > 0) capFactor = Math.min(capFactor, 1 / (LIFE_CYCLE_RULES.coupleBirths * month * birthMultiple));
      if (item.singleWeight > 0) capFactor = Math.min(capFactor, 1 / (LIFE_CYCLE_RULES.singleBirths * month * birthMultiple));
      return people * capFactor;
    });
    const buildingTenures = new Map<string, { buildingId: string; tenure: HousingTenure; homes: number[] }>();
    expected.forEach((item, index) => {
      const key = `${item.home.buildingId}|${item.home.tenure}`;
      const entry = buildingTenures.get(key) ?? { buildingId: item.home.buildingId, tenure: item.home.tenure, homes: [] };
      entry.homes.push(index);
      buildingTenures.set(key, entry);
    });
    const orderedTenures = [...buildingTenures.entries()].sort((a, b) => compareCodeUnits(a[0], b[0])).map(([, entry]) => entry);
    const plannedByTenure = orderedTenures.map((entry) => entry.homes.reduce((sum, index) => sum + (planned[index] ?? 0), 0));
    const capsByTenure = orderedTenures.map((entry) => {
      const deathsHere = entry.homes.reduce((sum, index) => {
        const item = expected[index]!;
        return sum + (item.seniorSingles + item.seniorCouples) * deaths;
      }, 0);
      const roomHere = room(entry.buildingId, entry.tenure);
      const effectiveRoom = (Number.isFinite(roomHere) ? Math.max(0, roomHere) : Number.POSITIVE_INFINITY) + deathsHere;
      const maxBirthsHere = entry.homes.reduce((sum, index) => sum + (birthCaps[index] ?? 0), 0);
      return Math.min(effectiveRoom, maxBirthsHere);
    });
    const allocatable = orderedTenures.reduce((sum, _entry, index) => sum + ((plannedByTenure[index] ?? 0) > 0 ? (capsByTenure[index] ?? 0) : 0), 0);
    const tenureAllocation = allocateProportionally(plannedByTenure, capsByTenure, Math.min(planned.reduce((sum, people) => sum + people, 0), allocatable));
    const allocation = expected.map(() => 0);
    orderedTenures.forEach((entry, index) => {
      const shares = allocateProportionally(entry.homes.map((homeIndex) => planned[homeIndex] ?? 0), entry.homes.map((homeIndex) => birthCaps[homeIndex] ?? 0), tenureAllocation[index] ?? 0);
      entry.homes.forEach((homeIndex, position) => {
        allocation[homeIndex] = shares[position] ?? 0;
      });
    });
    const fitting = allocation.reduce((sum, people) => sum + people, 0);
    const wholeBirths = Math.floor(fitting + 1e-9);
    const birthScale = fitting > 0 ? wholeBirths / fitting : 0;
    this.settleCarried('births', expectedBirths, wholeBirths);
    const changes: HouseholdAllocation[] = [];
    for (let index = 0; index < expected.length; index++) {
      const item = expected[index]!;
      const { home } = item;
      const plannedHere = planned[index] ?? 0;
      const births = plannedHere > 0 ? birthMultiple * ((allocation[index] ?? 0) / plannedHere) * birthScale : 0;
      const couplesMoved = this.shift(home, 'couple', item.couples * births, [{ type: 'family', per: 1 }]);
      const singlesMoved = this.shift(home, 'single', item.singles * births, [{ type: 'single_parent', per: 1 }]);
      const bornHere = couplesMoved * familyChildren + singlesMoved * parentChildren;
      // One death in a senior couple leaves a single senior.
      const seniorSinglesMoved = this.shift(home, 'senior_single', item.seniorSingles * deaths, []);
      const seniorCouplesMoved = this.shift(home, 'senior_couple', item.seniorCouples * deaths, [{ type: 'senior_single', per: 1 }]);
      const diedHere = seniorSinglesMoved + seniorCouplesMoved;
      this.totals.births += bornHere;
      this.totals.deaths += diedHere;
      if (bornHere !== diedHere) changes.push(Object.freeze({ ...home, residents: bornHere - diedHere }));

      this.totals.graduations += (item.youngWeight * HOUSEHOLD_RULES.youthStudentShare * month * graduationOpportunity) / LIFE_CYCLE_RULES.studyYears;
      const cameOfAgeMoved = this.shift(home, 'young_single', item.youngWeight * LIFE_CYCLE_RULES.comingOfAge * month, [{ type: 'single', per: 1 }]);
      const retiringSinglesMoved = this.shift(home, 'single', item.singleWeight * LIFE_CYCLE_RULES.retirement * month, [{ type: 'senior_single', per: 1 }]);
      const retiringCouplesMoved = this.shift(home, 'couple', item.coupleWeight * LIFE_CYCLE_RULES.retirement * month, [{ type: 'senior_couple', per: 1 }]);
      const leavingSavings = Math.round(startingSavings(home.band) * LIFE_CYCLE_RULES.leavingHomeSavingsShare);
      const familiesMoved = this.shift(home, 'family', item.familyWeight * LIFE_CYCLE_RULES.childrenLeaveHome * month, [{ type: 'couple', per: 1 }, { type: 'young_single', per: familyChildren, savings: leavingSavings }]);
      const singleParentsMoved = this.shift(home, 'single_parent', item.singleParentWeight * LIFE_CYCLE_RULES.childrenLeaveHome * month, [{ type: 'single', per: 1 }, { type: 'young_single', per: parentChildren, savings: leavingSavings }]);
      this.totals.cameOfAge += cameOfAgeMoved;
      this.totals.retirements += retiringSinglesMoved + 2 * retiringCouplesMoved;
      this.totals.leftHome += familiesMoved * familyChildren + singleParentsMoved * parentChildren;
    }
    this.lastMonthTick = tick;
    // Every month may shift cohort types/weights (coming of age, retirement,
    // children leaving, births, deaths), even when no home's headcount moves.
    this.cohortRevision++;
    return changes;
  }

  /**
   * The multiple of a month's expected events that happens now: the whole number of people
   * accrued with the carried fraction, as a share of the expected. None happen when the homes
   * could not hold that many events (a tiny city).
   */
  private eventMultiple(kind: 'births' | 'deaths', expected: number, maxMultiple: number): number {
    if (expected <= 0) return 0;
    const multiple = Math.floor(this.carried[kind] + expected + 1e-9) / expected;
    return multiple > maxMultiple ? 0 : multiple;
  }

  /** Carries the fraction of events that accrued but did not happen, up to one whole event. */
  private settleCarried(kind: 'births' | 'deaths', expected: number, happened: number): void {
    this.carried[kind] = Math.min(1, Math.max(0, this.carried[kind] + expected - happened));
  }

  lifeCycleTotals(): LifeCycleTotals {
    return Object.freeze({ ...this.totals });
  }

  lifeCycleSnapshot(): LifeCycleSnapshot {
    return { carriedBirths: this.carried.births, carriedDeaths: this.carried.deaths, totals: { ...this.totals }, lastMonthTick: this.lastMonthTick };
  }

  restoreLifeCycle(snapshot: LifeCycleSnapshot): void {
    const amount = (value: unknown, label: string, max = Number.POSITIVE_INFINITY): number => {
      if (typeof value !== 'number' || !Number.isFinite(value) || value < 0 || value > max) throw new Error(`invalid life cycle ${label}`);
      return value;
    };
    if (!snapshot || typeof snapshot.totals !== 'object' || snapshot.totals === null) throw new Error('invalid life cycle snapshot');
    if (!Number.isSafeInteger(snapshot.lastMonthTick) || snapshot.lastMonthTick < -1) throw new Error('invalid life cycle month');
    // A total can only have accrued over the months that have actually run, at the
    // per-month bound above; one extra month of slack covers cadence alignment.
    const monthsRun = snapshot.lastMonthTick < 0 ? 0 : Math.floor(snapshot.lastMonthTick / LIFE_CYCLE_RULES.cadenceTicks) + 1;
    const maxTotal = Math.min((monthsRun + 1) * MAX_LIFE_CYCLE_EVENTS_PER_MONTH, MAX_LIFE_CYCLE_TOTAL);
    const totals = { births: 0, deaths: 0, graduations: 0, cameOfAge: 0, retirements: 0, leftHome: 0 };
    for (const name of LIFE_CYCLE_TOTALS) totals[name] = amount(snapshot.totals[name], name, maxTotal);
    const carried = { births: amount(snapshot.carriedBirths, 'carried births', 1), deaths: amount(snapshot.carriedDeaths, 'carried deaths', 1) };
    this.carried = carried;
    this.totals = totals;
    this.lastMonthTick = snapshot.lastMonthTick;
    this.cohortRevision++;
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

  /**
   * Cohort change counter for derived-state caches: increases whenever cohort
   * types or weights change by any path (reconcile, life-cycle month, restore).
   * Not persisted — see cohortRevision. Reading it never changes anything.
   */
  revision(): number {
    return this.cohortRevision;
  }

  /** Weighted people living in registered households. */
  people(): number {
    let total = 0;
    for (const key of [...this.cohorts.keys()].sort()) total += this.cohorts.get(key)!.households * householdSize(this.cohorts.get(key)!.type);
    return total;
  }

  /** Derived elementary pupil weight; the household registry owns membership. */
  elementaryPupilsByHome(): ReadonlyMap<string, number> {
    const pupils = new Map<string, number>();
    for (const key of [...this.cohorts.keys()].sort()) {
      const cohort = this.cohorts.get(key);
      if (!cohort) continue;
      const children = cohort.households * HOUSEHOLD_RULES.members[cohort.type].child;
      if (children > 0) pupils.set(cohort.buildingId, (pupils.get(cohort.buildingId) ?? 0) + children);
    }
    // Older saves reconstruct cohort fractions by a different arithmetic path.
    // Normalize only the derived read boundary for byte-identical continuation.
    for (const [id, value] of pupils) pupils.set(id, Math.round(value * 1e9) / 1e9);
    return pupils;
  }

  /** The households living in one building, sorted by type. */
  householdsIn(buildingId: string): readonly HouseholdCohort[] {
    return [...this.cohorts.values()].filter((cohort) => cohort.buildingId === buildingId).sort((a, b) => compareCodeUnits(cohortKey(a), cohortKey(b))).map((cohort) => Object.freeze({ ...cohort }));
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
    if (!Number.isSafeInteger(snapshot.lastSettledTick) || snapshot.lastSettledTick < -1) throw new Error('invalid household settlement tick');
    const cents = (value: unknown, label: string): number => {
      if (typeof value !== 'number' || !Number.isSafeInteger(value) || value < 0) throw new Error(`invalid household ${label}`);
      return value;
    };
    // Per-household savings cannot exceed starting savings plus the largest
    // monthly surplus (full band income after living costs, before any housing
    // cost) for every month actually settled, plus one slack month: arrivals
    // blend starting savings in and every later blend averages member savings,
    // so no genuine cohort exceeds this at any run length. Debt has no such
    // income-only bound (it also accrues housing costs), so it keeps only the
    // finite non-negative check above.
    const settledMonths = snapshot.lastSettledTick < 0 ? 0 : Math.floor(snapshot.lastSettledTick / HOUSEHOLD_RULES.cadenceTicks) + 1;
    const maxSavings = (band: HousingIncomeBand): number =>
      startingSavings(band) + (settledMonths + 1) * Math.round(HOUSING_BAND_PROFILES[band].monthlyIncome * (1 - HOUSEHOLD_RULES.livingCostShare[band]) * 100);
    const cohorts = new Map<string, { -readonly [K in keyof HouseholdCohort]: HouseholdCohort[K] }>();
    for (const raw of snapshot.cohorts as readonly HouseholdCohort[]) {
      if (typeof raw?.buildingId !== 'string' || raw.buildingId.length === 0) throw new Error('invalid household building');
      if (!BANDS.includes(raw.band)) throw new Error('invalid household band');
      if (!TENURES.includes(raw.tenure)) throw new Error('invalid household tenure');
      if (!HOUSEHOLD_TYPES.includes(raw.type)) throw new Error('invalid household type');
      if (typeof raw.households !== 'number' || !Number.isFinite(raw.households) || raw.households <= 0) throw new Error('invalid household weight');
      const savings = cents(raw.savings, 'savings');
      if (savings > maxSavings(raw.band)) throw new Error('invalid household savings');
      const key = cohortKey(raw);
      if (cohorts.has(key)) throw new Error(`duplicate household cohort ${key}`);
      cohorts.set(key, { buildingId: raw.buildingId, band: raw.band, tenure: raw.tenure, type: raw.type, households: raw.households, savings, debt: cents(raw.debt, 'debt') });
    }
    if (typeof snapshot.formedHouseholds !== 'number' || !Number.isFinite(snapshot.formedHouseholds) || snapshot.formedHouseholds < 0) throw new Error('invalid formed households');
    this.cohorts = cohorts;
    this.reconciledWith = null;
    this.formedHouseholds = snapshot.formedHouseholds;
    this.lastSettledTick = snapshot.lastSettledTick;
    this.cohortRevision++;
  }
}

// ---- Personhood P1: derived person read model (spec 2026-12-15-personhood-design §3/§5/§6.2).
//
// `HouseholdRegistry` stays the sole authority for residents. The persons below are a
// derived integer read-model over its weighted cohorts plus the housing placements and
// unplaced residents: materializing them changes no registered state, persists nothing,
// and can be dropped without trace. P2 makes persons authoritative; P1 only proves the
// materialisation.

export type PersonId = `person:${number}`;
export type PersonHouseholdId = `household:${number}`;

/**
 * One derived person (the Inspector-facing clone shape; plan `PersonView`). `seq` is the
 * 1-based dense citywide sequence and the numeric suffix of `id`. `ageGroup` and `status`
 * are derived at the read tick/rate from `birthTick` and the seq's hash draws — never
 * stored separately beside them. `homeBuildingId: null` means unplaced (Q4: full
 * persons, formed derived households). Band/tenure are household attributes read through
 * the household, mirrored here for the clone. Household savings/debt are never split
 * per person.
 */
export type PersonView = Readonly<{
  id: PersonId;
  householdId: PersonHouseholdId;
  seq: number;
  birthTick: number;
  ageGroup: AgeGroup;
  sex: 'female' | 'male';
  band: HousingIncomeBand;
  tenure: HousingTenure;
  homeBuildingId: string | null;
  householdType: HouseholdType;
  education: EducationLevel;
  status: EmploymentStatus;
  displayName: string;
}>;

export type PersonReadModelDiagnostics = Readonly<{
  personsMaterialised: number;
  buildingsMaterialised: number;
  cacheBuilds: number;
}>;

/** The citywide materialised model: persons in seq order plus the per-building index. */
export type PersonReadModel = Readonly<{
  persons: readonly PersonView[];
  byBuilding: ReadonlyMap<string, readonly PersonView[]>;
  diagnostics: PersonReadModelDiagnostics;
}>;

/** Everyone the housing system could not place, in the housing snapshot's shape. */
export type UnplacedResidents = Readonly<{
  band: HousingIncomeBand;
  tenurePreference: HousingTenure;
  residents: number;
  displaced: boolean;
  displacedFromBuildingId?: string;
}>;

export type PersonMaterialisationInput = Readonly<{
  cohorts: readonly HouseholdCohort[];
  allocations: readonly HouseholdAllocation[];
  unplaced: readonly UnplacedResidents[];
  population: number;
  rootSeed: number;
  tick: number;
  employmentRate: number;
}>;

/** One derived household in a bucket plan: its actual composition type and member counts by age group. */
export type PersonDerivedHouseholdPlan = Readonly<{
  householdType: HouseholdType;
  counts: Readonly<Record<AgeGroup, number>>;
}>;

/** One source cohort's slot in a bucket plan (housed cohorts, or a residentShares-derived type for unplaced buckets). */
export type PersonCohortPlan = Readonly<{
  sourceType: HouseholdType;
  /** Fractional households this cohort represents (its registry weight, or the derived unplaced weight). */
  weight: number;
  people: number;
  ageCounts: Readonly<Record<AgeGroup, number>>;
  households: readonly PersonDerivedHouseholdPlan[];
}>;

export type PersonBucketPlan = Readonly<{
  key: string;
  kind: 'housed' | 'unplaced';
  buildingId: string | null;
  band: HousingIncomeBand;
  tenure: HousingTenure;
  residents: number;
  integerPeople: number;
  /** First person seq of this bucket (1-based; equal to the next bucket's start when empty). */
  seqStart: number;
  householdSeqStart: number;
  cohorts: readonly PersonCohortPlan[];
}>;

export type PersonPlanDiagnostics = Readonly<{
  /** Cohort examinations in the single grouping pass: exactly the cohort count, never cohorts × buildings. */
  cohortVisits: number;
  sortComparisons: number;
}>;

/**
 * The citywide apportionment plan: per-bucket integer targets and seq windows, computed
 * once per cache generation in O(cohorts + buckets + households). Individual bucket
 * windows are materialized lazily from it by `materialisePersonBucket`, identically to
 * the corresponding slice of a citywide `materialisePersons` at the same tick.
 */
export type PersonPlan = Readonly<{
  buckets: readonly PersonBucketPlan[];
  bucketIndex: ReadonlyMap<string, PersonBucketPlan>;
  population: number;
  totalPeople: number;
  diagnostics: PersonPlanDiagnostics;
}>;

const BIRTH_OFFSET_SALT_XOR = 0x165667b1;
const EMPLOYED_SALT_XOR = 0x9fb21c65;
const AGE_YEAR_RANGES: Readonly<Record<AgeGroup, readonly [number, number]>> = Object.freeze({
  child: Object.freeze([0, 17] as const),
  youth: Object.freeze([18, 24] as const),
  adult: Object.freeze([25, 64] as const),
  senior: Object.freeze([65, PERSONHOOD_RULES.seniorAgeCapYears] as const),
});
const SLOT_ORDER: readonly AgeGroup[] = Object.freeze(['adult', 'youth', 'senior', 'child']);
const primaryAgeForType = (type: HouseholdType): AgeGroup =>
  type === 'young_single' ? 'youth' : type === 'senior_single' || type === 'senior_couple' ? 'senior' : 'adult';
const ordinalStringCompare = (a: string, b: string): number => (a < b ? -1 : a > b ? 1 : 0);
const bandOrder = (band: HousingIncomeBand): number => (band === 'lower' ? 0 : band === 'middle' ? 1 : 2);
const tenureOrder = (tenure: HousingTenure): number => (tenure === 'renter' ? 0 : 1);

/** Exact age in years at `tick`. Negative only when `birthTick` lies after `tick`. */
export function ageYearsOf(birthTick: number, tick: number): number {
  if (!Number.isSafeInteger(birthTick)) throw new Error('invalid person birth tick');
  if (!Number.isSafeInteger(tick)) throw new Error('invalid personhood tick');
  return Math.floor((tick - birthTick) / PERSONHOOD_RULES.ticksPerYear);
}

/** Life stage at `tick`, derived from `birthTick` (never stored beside it). */
export function ageGroupOf(birthTick: number, tick: number): AgeGroup {
  const years = ageYearsOf(birthTick, tick);
  if (years < 0) throw new Error('person birth tick is after the current tick');
  return years < 18 ? 'child' : years < 25 ? 'youth' : years < 65 ? 'adult' : 'senior';
}

type ApportionItem = Readonly<{ key: string; weight: number; tie: number }>;

/**
 * Largest-remainder apportionment on ×10^6-quantised remainders (§6.2 note), so float
 * representation noise in placements cannot flip a unit between runs. The result sums
 * to `total` exactly; additions go to the largest remainders and removals (when floors
 * already exceed the target) leave from the smallest, ties always by the item's `tie`
 * rank then key ordinal.
 */
function apportionWeighted(items: readonly ApportionItem[], total: number): number[] {
  if (!Number.isSafeInteger(total) || total < 0) throw new Error(`invalid apportionment total ${total}`);
  const quantum = 1_000_000;
  const entries = items.map((item, index) => {
    if (typeof item.weight !== 'number' || !Number.isFinite(item.weight) || item.weight < 0) throw new Error(`invalid apportionment residents for ${item.key}`);
    const quantised = Math.round(item.weight * quantum);
    const base = Math.floor(quantised / quantum);
    return { index, base, remainder: quantised - base * quantum, tie: item.tie, key: item.key };
  });
  const result = entries.map((entry) => entry.base);
  let difference = total - result.reduce((sum, value) => sum + value, 0);
  if (difference > 0) {
    if (entries.length === 0) throw new Error(`cannot apportion ${total} people across no buckets`);
    const order = [...entries].sort((a, b) => b.remainder - a.remainder || a.tie - b.tie || ordinalStringCompare(a.key, b.key));
    let cursor = 0;
    while (difference > 0) {
      result[order[cursor % order.length]!.index]! += 1;
      difference--;
      cursor++;
    }
  } else if (difference < 0) {
    const order = [...entries].sort((a, b) => a.remainder - b.remainder || a.tie - b.tie || ordinalStringCompare(a.key, b.key));
    let cursor = 0;
    while (difference < 0) {
      const entry = order[cursor % order.length]!;
      cursor++;
      if (result[entry.index]! <= 0) {
        if (result.every((value) => value <= 0)) throw new Error(`cannot apportion ${total} people across buckets`);
        continue;
      }
      result[entry.index]! -= 1;
      difference++;
    }
  }
  return result;
}

/**
 * Apportions an integer `total` across named float buckets by largest remainder:
 * the result sums to `total` exactly, each bucket stays within 1 of its float, and
 * ties go to the ordinal-first key.
 */
export function apportionBuckets(buckets: readonly Readonly<{ key: string; residents: number }>[], total: number): Map<string, number> {
  const keys = new Set<string>();
  for (const bucket of buckets) {
    if (typeof bucket?.key !== 'string' || bucket.key.length === 0) throw new Error('invalid apportionment bucket key');
    if (keys.has(bucket.key)) throw new Error(`duplicate apportionment bucket ${bucket.key}`);
    keys.add(bucket.key);
  }
  const rank = new Map([...keys].sort(ordinalStringCompare).map((key, index) => [key, index] as const));
  const apportioned = apportionWeighted(buckets.map((bucket) => ({ key: bucket.key, weight: bucket.residents, tie: rank.get(bucket.key)! })), total);
  return new Map(buckets.map((bucket, index) => [bucket.key, apportioned[index]!] as const));
}

/**
 * A derived household's actual type from its member counts (spec §5.3 step 2): the
 * reported type is the real composition. Child-only households (a rounding edge with
 * no adult slot in the cohort) report `single_parent`; anything else that matches no
 * template throws. Used by grouping and by the validator, so the two cannot drift.
 */
function derivedHouseholdType(counts: Readonly<Record<AgeGroup, number>>): HouseholdType {
  const { child, youth, adult, senior } = counts;
  const total = child + youth + adult + senior;
  if (total === 1 && youth === 1) return 'young_single';
  if (total === 2 && senior === 2) return 'senior_couple';
  if (total === 1 && senior === 1) return 'senior_single';
  if (adult === 2 && child === 0 && total === 2) return 'couple';
  if (adult === 2 && child > 0 && youth === 0 && senior === 0) return 'family';
  if (adult === 1 && child > 0 && youth === 0 && senior === 0) return 'single_parent';
  if (total === 1 && adult === 1) return 'single';
  if (adult === 0 && youth === 0 && senior === 0 && child > 0) return 'single_parent';
  throw new Error(`invalid derived household composition child=${child} youth=${youth} adult=${adult} senior=${senior}`);
}

/**
 * Template repair after age-group apportionment (review finding: a tiny cohort must
 * never materialize as a child with no adult, or a senior outside a senior household).
 * Slots in age groups the cohort type does not have (apportionment can only produce
 * them from a mismatched target) move to the type's primary age; a children-only
 * result converts one child to the primary age. People total is unchanged and movement
 * is bounded by the slots already deviating from the float template.
 */
function repairAgeCounts(type: HouseholdType, counts: Record<AgeGroup, number>): void {
  const primary = primaryAgeForType(type);
  for (const age of AGE_GROUPS) {
    if (HOUSEHOLD_RULES.members[type][age] === 0 && counts[age] > 0) {
      counts[primary] += counts[age];
      counts[age] = 0;
    }
  }
  if (counts.child > 0 && counts.adult === 0 && counts.youth === 0 && counts.senior === 0) {
    counts.child -= 1;
    counts[primary] += 1;
  }
}

/**
 * Groups one cohort's integer age slots into derived households (spec §5.3 step 2):
 * partners pair before children attach, families take 2 adults + up to 2 children,
 * single parents 1 adult + up to 2 children, and leftovers form the nearest smaller
 * template (a lone adult is a `single`, a lone senior a `senior_single`). Children
 * left over after every adult pairing attach to the cohort's last household rather
 * than forming child-only households, keeping the household count within ±1 of the
 * fractional weight.
 */
function groupCohortHouseholds(sourceType: HouseholdType, ageCounts: Readonly<Record<AgeGroup, number>>): PersonDerivedHouseholdPlan[] {
  const remaining: Record<AgeGroup, number> = { ...ageCounts };
  const households: { counts: Record<AgeGroup, number> }[] = [];
  const take = (age: AgeGroup, wanted: number): number => {
    const taken = Math.min(wanted, remaining[age]);
    remaining[age] -= taken;
    return taken;
  };
  const push = (partial: Partial<Record<AgeGroup, number>>): void => {
    households.push({ counts: { child: 0, youth: 0, adult: 0, senior: 0, ...partial } });
  };
  const fallback = (): void => {
    for (const age of SLOT_ORDER) {
      while (remaining[age] > 0) {
        if (age === 'child' && households.length > 0) {
          const last = households[households.length - 1]!.counts;
          last.child += remaining.child;
          remaining.child = 0;
          break;
        }
        push({ [age]: take(age, age === 'child' ? 2 : 1) } as Partial<Record<AgeGroup, number>>);
      }
    }
  };
  if (sourceType === 'young_single') {
    while (remaining.youth > 0) push({ youth: take('youth', 1) });
    fallback();
  } else if (sourceType === 'single') {
    while (remaining.adult > 0) push({ adult: take('adult', 1) });
    fallback();
  } else if (sourceType === 'senior_single') {
    while (remaining.senior > 0) push({ senior: take('senior', 1) });
    fallback();
  } else if (sourceType === 'couple') {
    while (remaining.adult > 0) push({ adult: take('adult', 2) });
    fallback();
  } else if (sourceType === 'senior_couple') {
    while (remaining.senior > 0) push({ senior: take('senior', 2) });
    fallback();
  } else if (sourceType === 'family') {
    while (remaining.adult > 0) {
      const adults = take('adult', 2);
      const children = take('child', 2);
      push({ adult: adults, child: children });
    }
    fallback();
  } else {
    while (remaining.adult > 0) {
      take('adult', 1);
      const children = take('child', 2);
      push({ adult: 1, child: children });
    }
    fallback();
  }
  return households.map((household) => Object.freeze({ householdType: derivedHouseholdType(household.counts), counts: Object.freeze({ ...household.counts }) }));
}

type HousedBucketDraft = {
  buildingId: string;
  band: HousingIncomeBand;
  tenure: HousingTenure;
  residents: number;
  cohorts: { sourceType: HouseholdType; weight: number }[];
};
type UnplacedBucketDraft = {
  band: HousingIncomeBand;
  tenure: HousingTenure;
  displaced: boolean;
  displacedFromBuildingId: string | undefined;
  residents: number;
};

/**
 * Builds the citywide apportionment plan (§6.2): the integer population is apportioned
 * across allocation and unplaced buckets first (citywide, exactly — never per-building
 * independent rounding, which drifts), then each bucket across its cohort types, then
 * each cohort across age groups. Cohorts are grouped by building in one sorted pass
 * through nested maps (no per-building filter over all cohorts). Throws on cohorts
 * referencing no allocation, duplicate buckets/cohorts, or invalid inputs.
 */
export function planPersons(
  cohorts: readonly HouseholdCohort[],
  allocations: readonly HouseholdAllocation[],
  unplaced: readonly UnplacedResidents[],
  population: number,
): PersonPlan {
  if (!Number.isSafeInteger(population) || population < 0) throw new Error(`invalid personhood population ${population}`);
  if (!Array.isArray(cohorts) || !Array.isArray(allocations) || !Array.isArray(unplaced)) throw new Error('invalid personhood plan input');
  let sortComparisons = 0;
  const counted = <T,>(compare: (a: T, b: T) => number) => (a: T, b: T): number => {
    sortComparisons++;
    return compare(a, b);
  };
  const housedByBuilding = new Map<string, Map<HousingIncomeBand, Map<HousingTenure, HousedBucketDraft>>>();
  const housedDraftFor = (buildingId: string, band: HousingIncomeBand, tenure: HousingTenure): HousedBucketDraft => {
    let byBand = housedByBuilding.get(buildingId);
    if (!byBand) housedByBuilding.set(buildingId, (byBand = new Map()));
    let byTenure = byBand.get(band);
    if (!byTenure) byBand.set(band, (byTenure = new Map()));
    let draft = byTenure.get(tenure);
    if (!draft) byTenure.set(tenure, (draft = { buildingId, band, tenure, residents: 0, cohorts: [] }));
    return draft;
  };
  const housedDrafts: HousedBucketDraft[] = [];
  for (const allocation of allocations) {
    if (typeof allocation?.buildingId !== 'string' || allocation.buildingId.length === 0) throw new Error('invalid housing allocation building for persons');
    if (!BANDS.includes(allocation.band)) throw new Error('invalid housing allocation band for persons');
    if (!TENURES.includes(allocation.tenure)) throw new Error('invalid housing allocation tenure for persons');
    if (typeof allocation.residents !== 'number' || !Number.isFinite(allocation.residents) || allocation.residents < 0) throw new Error(`invalid residents for ${allocation.buildingId}`);
    const byBand = housedByBuilding.get(allocation.buildingId);
    if (byBand?.get(allocation.band)?.has(allocation.tenure)) throw new Error(`duplicate housing allocation: ${allocation.buildingId}|${allocation.band}|${allocation.tenure}`);
    housedDraftFor(allocation.buildingId, allocation.band, allocation.tenure).residents += allocation.residents;
    housedDrafts.push(housedByBuilding.get(allocation.buildingId)!.get(allocation.band)!.get(allocation.tenure)!);
  }
  const unplacedDraftFor = (band: HousingIncomeBand, tenure: HousingTenure, displaced: boolean, from: string | undefined): UnplacedBucketDraft => {
    const existing = unplacedDrafts.find((draft) => draft.band === band && draft.tenure === tenure && draft.displaced === displaced && draft.displacedFromBuildingId === from);
    if (existing) return existing;
    const draft: UnplacedBucketDraft = { band, tenure, displaced, displacedFromBuildingId: from, residents: 0 };
    unplacedDrafts.push(draft);
    return draft;
  };
  const unplacedDrafts: UnplacedBucketDraft[] = [];
  for (const item of unplaced) {
    if (!item || typeof item !== 'object') throw new Error('invalid unplaced residents for persons');
    if (!BANDS.includes(item.band)) throw new Error('invalid unplaced band for persons');
    if (!TENURES.includes(item.tenurePreference)) throw new Error('invalid unplaced tenure for persons');
    if (typeof item.residents !== 'number' || !Number.isFinite(item.residents) || item.residents < 0) throw new Error('invalid unplaced residents for persons');
    if (typeof item.displaced !== 'boolean') throw new Error('invalid unplaced displaced flag for persons');
    if (item.displacedFromBuildingId !== undefined && (typeof item.displacedFromBuildingId !== 'string' || item.displacedFromBuildingId.length === 0)) throw new Error('invalid unplaced source building for persons');
    unplacedDraftFor(item.band, item.tenurePreference, item.displaced, item.displacedFromBuildingId).residents += item.residents;
  }
  const housedKey = (draft: HousedBucketDraft): string => `${draft.buildingId}|${draft.band}|${draft.tenure}`;
  const unplacedKey = (draft: UnplacedBucketDraft): string => `unplaced|${draft.band}|${draft.tenure}|${draft.displaced ? 1 : 0}|${draft.displacedFromBuildingId ?? ''}`;
  const bucketTargets = apportionBuckets([
    ...housedDrafts.map((draft) => ({ key: housedKey(draft), residents: draft.residents })),
    ...unplacedDrafts.map((draft) => ({ key: unplacedKey(draft), residents: draft.residents })),
  ], population);
  // One canonical sort of every cohort, then one grouping pass into bucket drafts.
  const sortedCohorts = [...cohorts].sort(counted((a, b) =>
    ordinalStringCompare(a.buildingId, b.buildingId)
    || bandOrder(a.band) - bandOrder(b.band)
    || tenureOrder(a.tenure) - tenureOrder(b.tenure)
    || HOUSEHOLD_TYPES.indexOf(a.type) - HOUSEHOLD_TYPES.indexOf(b.type)));
  let cohortVisits = 0;
  const seenCohorts = new Set<string>();
  for (const cohort of sortedCohorts) {
    cohortVisits++;
    if (typeof cohort?.buildingId !== 'string' || cohort.buildingId.length === 0) throw new Error('invalid household building for persons');
    if (!BANDS.includes(cohort.band)) throw new Error('invalid household band for persons');
    if (!TENURES.includes(cohort.tenure)) throw new Error('invalid household tenure for persons');
    if (!HOUSEHOLD_TYPES.includes(cohort.type)) throw new Error('invalid household type for persons');
    if (typeof cohort.households !== 'number' || !Number.isFinite(cohort.households) || cohort.households <= 0) throw new Error('invalid household weight for persons');
    const cohortId = `${cohort.buildingId}|${cohort.band}|${cohort.tenure}|${cohort.type}`;
    if (seenCohorts.has(cohortId)) throw new Error(`duplicate household cohort ${cohortId}`);
    seenCohorts.add(cohortId);
    const draft = housedByBuilding.get(cohort.buildingId)?.get(cohort.band)?.get(cohort.tenure);
    if (!draft) throw new Error(`household cohort ${cohortId} references unknown housing allocation ${cohort.buildingId}|${cohort.band}|${cohort.tenure}`);
    draft.cohorts.push({ sourceType: cohort.type, weight: cohort.households });
  }
  const cohortPlanFor = (sourceType: HouseholdType, weight: number, people: number): PersonCohortPlan => {
    const expected = AGE_GROUPS.map((age) => weight * HOUSEHOLD_RULES.members[sourceType][age]);
    const apportioned = apportionWeighted(AGE_GROUPS.map((age, index) => ({ key: age, weight: expected[index]!, tie: index })), people);
    const ageCounts: Record<AgeGroup, number> = { child: apportioned[0]!, youth: apportioned[1]!, adult: apportioned[2]!, senior: apportioned[3]! };
    repairAgeCounts(sourceType, ageCounts);
    return Object.freeze({
      sourceType,
      weight,
      people,
      ageCounts: Object.freeze(ageCounts),
      households: Object.freeze(groupCohortHouseholds(sourceType, ageCounts)),
    });
  };
  const bucketCohorts = (ordered: readonly { sourceType: HouseholdType; weight: number }[], exactPeople: readonly number[], integerPeople: number): PersonCohortPlan[] => {
    const apportioned = apportionWeighted(ordered.map((cohort, index) => ({ key: cohort.sourceType, weight: exactPeople[index]!, tie: HOUSEHOLD_TYPES.indexOf(cohort.sourceType) })), integerPeople);
    return ordered.map((cohort, index) => cohortPlanFor(cohort.sourceType, cohort.weight, apportioned[index]!));
  };
  const housedInSeqOrder = [...housedDrafts].sort(counted((a, b) =>
    ordinalStringCompare(a.buildingId, b.buildingId) || bandOrder(a.band) - bandOrder(b.band) || tenureOrder(a.tenure) - tenureOrder(b.tenure)));
  const unplacedInSeqOrder = [...unplacedDrafts].sort(counted((a, b) =>
    bandOrder(a.band) - bandOrder(b.band)
    || tenureOrder(a.tenure) - tenureOrder(b.tenure)
    || ordinalStringCompare(a.displacedFromBuildingId ?? '', b.displacedFromBuildingId ?? '')
    || Number(a.displaced) - Number(b.displaced)));
  const buckets: PersonBucketPlan[] = [];
  let seqStart = 1;
  let householdSeqStart = 1;
  const appendBucket = (bucket: PersonBucketPlan): void => {
    buckets.push(bucket);
    seqStart += bucket.integerPeople;
    householdSeqStart += bucket.cohorts.reduce((sum, cohort) => sum + cohort.households.length, 0);
  };
  for (const draft of housedInSeqOrder) {
    const key = housedKey(draft);
    const integerPeople = bucketTargets.get(key)!;
    const ordered = [...draft.cohorts].sort(counted((a, b) => HOUSEHOLD_TYPES.indexOf(a.sourceType) - HOUSEHOLD_TYPES.indexOf(b.sourceType)));
    const cohortPlans = bucketCohorts(ordered, ordered.map((cohort) => cohort.weight * householdSize(cohort.sourceType)), integerPeople);
    appendBucket(Object.freeze({
      key, kind: 'housed' as const, buildingId: draft.buildingId, band: draft.band, tenure: draft.tenure,
      residents: draft.residents, integerPeople, seqStart, householdSeqStart, cohorts: Object.freeze(cohortPlans),
    }));
  }
  for (const draft of unplacedInSeqOrder) {
    const key = unplacedKey(draft);
    const integerPeople = bucketTargets.get(key)!;
    const shares = residentShares(draft.band);
    const ordered = HOUSEHOLD_TYPES.map((type) => {
      const exactPeople = draft.residents * shares[type];
      return { sourceType: type, weight: householdSize(type) > 0 ? exactPeople / householdSize(type) : 0, exactPeople };
    });
    const cohortPlans = bucketCohorts(ordered, ordered.map((cohort) => cohort.exactPeople), integerPeople);
    appendBucket(Object.freeze({
      key, kind: 'unplaced' as const, buildingId: null, band: draft.band, tenure: draft.tenure,
      residents: draft.residents, integerPeople, seqStart, householdSeqStart, cohorts: Object.freeze(cohortPlans),
    }));
  }
  const bucketIndex = new Map(buckets.map((bucket) => [bucket.key, bucket] as const));
  return Object.freeze({
    buckets: Object.freeze(buckets),
    bucketIndex,
    population,
    totalPeople: seqStart - 1,
    diagnostics: Object.freeze({ cohortVisits, sortComparisons }),
  });
}

function statusFor(ageGroup: AgeGroup, rootSeed: number, seq: number, employmentRate: number): EmploymentStatus {
  if (ageGroup === 'child') return 'student';
  if (ageGroup === 'senior') return 'retired';
  if (ageGroup === 'youth' && personHashU01(rootSeed, seq, PERSONHOOD_RULES.hashSalt.status) < HOUSEHOLD_RULES.youthStudentShare) return 'student';
  return personHashU01(rootSeed, seq, (PERSONHOOD_RULES.hashSalt.status ^ EMPLOYED_SALT_XOR) >>> 0) < employmentRate ? 'employed' : 'unemployed';
}

function educationFor(ageGroup: AgeGroup, band: HousingIncomeBand, rootSeed: number, seq: number): EducationLevel {
  if (ageGroup === 'child') return 'basic';
  const draw = personHashU01(rootSeed, seq, PERSONHOOD_RULES.hashSalt.education);
  const table = HOUSEHOLD_RULES.education[band];
  return draw < table.basic ? 'basic' : draw < table.basic + table.secondary ? 'secondary' : 'tertiary';
}

/**
 * Builds one frozen `PersonView` from its durable fields at a read tick/rate: age
 * group, status, education, sex and display name are all recomputed from `birthTick`
 * and the seq's hash draws, so a rate or clock change needs no re-materialisation.
 */
export function buildPersonView(
  fields: Readonly<{
    seq: number;
    householdId: PersonHouseholdId;
    householdType: HouseholdType;
    band: HousingIncomeBand;
    tenure: HousingTenure;
    homeBuildingId: string | null;
    birthTick: number;
  }>,
  rootSeed: number,
  tick: number,
  employmentRate: number,
): PersonView {
  if (!Number.isSafeInteger(fields.seq) || fields.seq < 1) throw new Error(`invalid person sequence ${fields.seq}`);
  if (typeof employmentRate !== 'number' || !Number.isFinite(employmentRate) || employmentRate < 0 || employmentRate > 1) throw new Error(`invalid employment rate ${employmentRate}`);
  const ageGroup = ageGroupOf(fields.birthTick, tick);
  return Object.freeze({
    id: `person:${fields.seq}` as PersonId,
    householdId: fields.householdId,
    seq: fields.seq,
    birthTick: fields.birthTick,
    ageGroup,
    sex: personHashU01(rootSeed, fields.seq, PERSONHOOD_RULES.hashSalt.sex) < 0.5 ? 'female' : 'male',
    band: fields.band,
    tenure: fields.tenure,
    homeBuildingId: fields.homeBuildingId,
    householdType: fields.householdType,
    education: educationFor(ageGroup, fields.band, rootSeed, fields.seq),
    status: statusFor(ageGroup, rootSeed, fields.seq, employmentRate),
    displayName: displayNameFor(rootSeed, fields.seq),
  });
}

function birthTickForSlot(rootSeed: number, seq: number, slotAge: AgeGroup, tick: number): number {
  const [low, high] = AGE_YEAR_RANGES[slotAge];
  const ageYears = low + personHashInt(rootSeed, seq, PERSONHOOD_RULES.hashSalt.birth, high - low + 1);
  const withinYear = Math.floor(personHashU01(rootSeed, seq, (PERSONHOOD_RULES.hashSalt.birth ^ BIRTH_OFFSET_SALT_XOR) >>> 0) * PERSONHOOD_RULES.ticksPerYear);
  return tick - ageYears * PERSONHOOD_RULES.ticksPerYear - withinYear;
}

/** Materializes one bucket window of a plan: exactly its apportioned people, in seq order. */
export function materialisePersonBucket(
  plan: PersonPlan,
  bucketKey: string,
  input: Readonly<{ rootSeed: number; tick: number; employmentRate: number }>,
): readonly PersonView[] {
  const bucket = plan.bucketIndex.get(bucketKey);
  if (!bucket) throw new Error(`unknown person bucket ${bucketKey}`);
  if (!Number.isSafeInteger(input.tick)) throw new Error('invalid personhood tick');
  const persons: PersonView[] = [];
  let seq = bucket.seqStart;
  let householdSeq = bucket.householdSeqStart;
  for (const cohort of bucket.cohorts) {
    for (const household of cohort.households) {
      const householdId = `household:${householdSeq}` as PersonHouseholdId;
      householdSeq++;
      for (const slotAge of SLOT_ORDER) {
        for (let member = 0; member < household.counts[slotAge]; member++) {
          persons.push(buildPersonView({
            seq,
            householdId,
            householdType: household.householdType,
            band: bucket.band,
            tenure: bucket.tenure,
            homeBuildingId: bucket.buildingId,
            birthTick: birthTickForSlot(input.rootSeed, seq, slotAge, input.tick),
          }, input.rootSeed, input.tick, input.employmentRate));
          seq++;
        }
      }
    }
  }
  return Object.freeze(persons);
}

/** The bucket key owning a person seq (for lazy `personAt` resolution), or undefined outside the plan. */
export function bucketKeyForSeq(plan: PersonPlan, seq: number): string | undefined {
  if (!Number.isSafeInteger(seq) || seq < 1) return undefined;
  return plan.buckets.find((bucket) => seq >= bucket.seqStart && seq < bucket.seqStart + bucket.integerPeople)?.key;
}

/**
 * Materializes the whole read model citywide from cohorts, allocations, unplaced
 * residents and the integer population (§6.2): the citywide count equals `population`
 * exactly and every bucket stays within 1 of its float residents. Pure: input order
 * never matters and nothing registered is touched.
 */
export function materialisePersons(input: PersonMaterialisationInput): PersonReadModel {
  if (!Number.isSafeInteger(input.tick)) throw new Error('invalid personhood tick');
  if (typeof input.employmentRate !== 'number' || !Number.isFinite(input.employmentRate) || input.employmentRate < 0 || input.employmentRate > 1) throw new Error(`invalid employment rate ${input.employmentRate}`);
  if (!Number.isSafeInteger(input.rootSeed)) throw new Error('invalid personhood root seed');
  const plan = planPersons(input.cohorts, input.allocations, input.unplaced, input.population);
  const persons: PersonView[] = [];
  for (const bucket of plan.buckets) {
    if (bucket.integerPeople > 0) persons.push(...materialisePersonBucket(plan, bucket.key, input));
  }
  const grouped = new Map<string, PersonView[]>();
  for (const person of persons) {
    if (person.homeBuildingId === null) continue;
    const list = grouped.get(person.homeBuildingId) ?? [];
    list.push(person);
    grouped.set(person.homeBuildingId, list);
  }
  const byBuilding = new Map<string, readonly PersonView[]>([...grouped.entries()].map(([buildingId, list]) => [buildingId, Object.freeze(list)] as const));
  return Object.freeze({
    persons: Object.freeze(persons),
    byBuilding,
    diagnostics: Object.freeze({
      personsMaterialised: persons.length,
      buildingsMaterialised: plan.buckets.filter((bucket) => bucket.integerPeople > 0).length,
      cacheBuilds: 1,
    }),
  });
}

/** Inputs to the pure read-model validator (spec §8: ships in P1, registered as a kernel invariant only in P2). */
export type PersonReadModelConsistencyInput = Readonly<{
  persons: readonly PersonView[];
  cohorts: readonly HouseholdCohort[];
  allocations: readonly HouseholdAllocation[];
  unplaced: readonly UnplacedResidents[];
  population: number;
  tick: number;
}>;

/**
 * Pure validator for a materialized read model at its materialisation tick: seqs and
 * household ids dense, the count equals the population, every home building exists,
 * household membership is reciprocal with each household's reported type matching its
 * actual composition, age groups agree with birthTicks, and per-bucket people and
 * age-group counts equal the §6.2 apportionment recomputed through `planPersons`.
 */
export function validatePersonReadModel(input: PersonReadModelConsistencyInput): void {
  if (!input || !Array.isArray(input.persons) || !Array.isArray(input.cohorts) || !Array.isArray(input.allocations) || !Array.isArray(input.unplaced)) throw new Error('invalid person read model input');
  if (!Number.isSafeInteger(input.tick)) throw new Error('invalid personhood tick');
  const plan = planPersons(input.cohorts, input.allocations, input.unplaced, input.population);
  if (input.persons.length !== input.population) throw new Error(`person count ${input.persons.length} does not equal population ${input.population}`);
  const housedBuildings = new Set(input.allocations.map((allocation) => allocation.buildingId));
  const seqs = new Set<number>();
  const households = new Map<string, PersonView[]>();
  const housedBucketPeople = new Map<string, number>();
  const unplacedPeople = new Map<string, number>();
  const housedBucketAges = new Map<string, Record<AgeGroup, number>>();
  const unplacedAges = new Map<string, Record<AgeGroup, number>>();
  const addAge = (map: Map<string, Record<AgeGroup, number>>, key: string, age: AgeGroup): void => {
    const counts = map.get(key) ?? { child: 0, youth: 0, adult: 0, senior: 0 };
    counts[age]++;
    map.set(key, counts);
  };
  for (const person of input.persons) {
    if (!Number.isSafeInteger(person?.seq) || person.seq < 1) throw new Error(`invalid person sequence ${person?.seq}`);
    if (seqs.has(person.seq)) throw new Error(`duplicate person sequence ${person.seq}`);
    seqs.add(person.seq);
    if (person.id !== `person:${person.seq}`) throw new Error(`person ${person.id} does not carry its sequence`);
    if (typeof person.householdId !== 'string' || !/^household:[1-9][0-9]*$/.test(person.householdId) || !Number.isSafeInteger(Number(person.householdId.slice('household:'.length)))) throw new Error(`person ${person.id} has an invalid household id ${person.householdId}`);
    const members = households.get(person.householdId) ?? [];
    members.push(person);
    households.set(person.householdId, members);
    if (!BANDS.includes(person.band)) throw new Error(`person ${person.id} has an invalid band`);
    if (!TENURES.includes(person.tenure)) throw new Error(`person ${person.id} has an invalid tenure`);
    if (!HOUSEHOLD_TYPES.includes(person.householdType)) throw new Error(`person ${person.id} has an invalid household type`);
    if (person.sex !== 'female' && person.sex !== 'male') throw new Error(`person ${person.id} has an invalid sex`);
    if (!(EDUCATION_LEVELS as readonly string[]).includes(person.education)) throw new Error(`person ${person.id} has an invalid education`);
    if (!(['student', 'employed', 'unemployed', 'retired'] as readonly string[]).includes(person.status)) throw new Error(`person ${person.id} has an invalid status`);
    if (typeof person.displayName !== 'string' || person.displayName.length === 0) throw new Error(`person ${person.id} has no display name`);
    if (!Number.isSafeInteger(person.birthTick)) throw new Error(`person ${person.id} has an invalid birth tick`);
    const derivedAge = ageGroupOf(person.birthTick, input.tick);
    if (person.ageGroup !== derivedAge) throw new Error(`person ${person.id} age group ${person.ageGroup} disagrees with birth tick (derived ${derivedAge})`);
    if (person.homeBuildingId === null) {
      const key = `${person.band}|${person.tenure}`;
      unplacedPeople.set(key, (unplacedPeople.get(key) ?? 0) + 1);
      addAge(unplacedAges, key, person.ageGroup);
    } else {
      if (typeof person.homeBuildingId !== 'string' || person.homeBuildingId.length === 0 || !housedBuildings.has(person.homeBuildingId)) throw new Error(`person ${person.id} references unknown home building ${person.homeBuildingId}`);
      const key = `${person.homeBuildingId}|${person.band}|${person.tenure}`;
      housedBucketPeople.set(key, (housedBucketPeople.get(key) ?? 0) + 1);
      addAge(housedBucketAges, key, person.ageGroup);
    }
  }
  for (let seq = 1; seq <= input.population; seq++) {
    if (!seqs.has(seq)) throw new Error(`person sequence ${seq} is missing (density)`);
  }
  const householdSeqs = [...households.keys()].map((id) => Number(id.slice('household:'.length))).sort((a, b) => a - b);
  for (const [position, householdSeq] of householdSeqs.entries()) {
    if (householdSeq !== position + 1) throw new Error(`household sequence ${householdSeq} breaks density`);
  }
  for (const [householdId, members] of households) {
    const first = members[0]!;
    for (const member of members) {
      if (member.band !== first.band || member.tenure !== first.tenure || member.homeBuildingId !== first.homeBuildingId) throw new Error(`household ${householdId} members disagree on band, tenure or home building`);
      if (member.householdType !== first.householdType) throw new Error(`household ${householdId} members disagree on household type`);
    }
    const counts: Record<AgeGroup, number> = { child: 0, youth: 0, adult: 0, senior: 0 };
    for (const member of members) counts[member.ageGroup]++;
    let actual: HouseholdType;
    try {
      actual = derivedHouseholdType(counts);
    } catch {
      throw new Error(`household ${householdId} has an invalid member composition`);
    }
    if (actual !== first.householdType) throw new Error(`household ${householdId} reported type ${first.householdType} does not match its composition (${actual})`);
  }
  const expectedAges = (cohorts: readonly PersonCohortPlan[]): Record<AgeGroup, number> => {
    const totals: Record<AgeGroup, number> = { child: 0, youth: 0, adult: 0, senior: 0 };
    for (const cohort of cohorts) for (const age of AGE_GROUPS) totals[age] += cohort.ageCounts[age];
    return totals;
  };
  const checkAges = (label: string, actual: Record<AgeGroup, number> | undefined, cohorts: readonly PersonCohortPlan[]): void => {
    const expected = expectedAges(cohorts);
    for (const age of AGE_GROUPS) {
      if ((actual?.[age] ?? 0) !== expected[age]) throw new Error(`${label} age group ${age} count ${actual?.[age] ?? 0} does not equal apportioned ${expected[age]}`);
    }
  };
  for (const bucket of plan.buckets) {
    if (bucket.kind === 'housed') {
      const count = housedBucketPeople.get(bucket.key) ?? 0;
      if (count !== bucket.integerPeople) throw new Error(`bucket ${bucket.key} person count ${count} does not equal apportioned ${bucket.integerPeople}`);
      checkAges(`bucket ${bucket.key}`, housedBucketAges.get(bucket.key), bucket.cohorts);
    }
  }
  const unplacedExpected = new Map<string, { people: number; cohorts: PersonCohortPlan[] }>();
  for (const bucket of plan.buckets) {
    if (bucket.kind !== 'unplaced') continue;
    const key = `${bucket.band}|${bucket.tenure}`;
    const entry = unplacedExpected.get(key) ?? { people: 0, cohorts: [] };
    entry.people += bucket.integerPeople;
    entry.cohorts.push(...bucket.cohorts);
    unplacedExpected.set(key, entry);
  }
  for (const [key, entry] of unplacedExpected) {
    const count = unplacedPeople.get(key) ?? 0;
    if (count !== entry.people) throw new Error(`unplaced bucket ${key} person count ${count} does not equal apportioned ${entry.people}`);
    checkAges(`unplaced bucket ${key}`, unplacedAges.get(key), entry.cohorts);
  }
  for (const key of unplacedPeople.keys()) {
    if (!unplacedExpected.has(key)) throw new Error(`unplaced bucket ${key} has persons with no apportioned bucket`);
  }
}

/** Inputs to the pure household–housing consistency check behind the `households-match-housing` invariant. */
export type HouseholdsHousingConsistencyInput = Readonly<{
  allocations: readonly HouseholdAllocation[];
  cohorts: readonly HouseholdCohort[];
  population: number;
  unplacedResidents: number;
}>;

/** Relative tolerance for household people against placed residents, per allocation and in total. */
const HOUSEHOLD_CONSISTENCY_TOLERANCE = 1e-6;
const byKey = (a: string, b: string): number => (a < b ? -1 : a > b ? 1 : 0);

/**
 * Pure per-allocation validator modelled on `validateCivicInstitutions`: every cohort must
 * reference a housing allocation, cohort membership and money must be intrinsically sound,
 * the weighted people of each allocation's cohorts must equal the residents housing placed
 * there (within tolerance), and housed plus unplaced residents must account for the city's
 * population. Unlike a single citywide sum, offsetting errors across buildings fail.
 */
export function validateHouseholdsAgainstHousing(input: HouseholdsHousingConsistencyInput): void {
  if (!input || !Array.isArray(input.allocations) || !Array.isArray(input.cohorts)) throw new Error('invalid household housing consistency input');
  if (typeof input.population !== 'number' || !Number.isFinite(input.population) || input.population < 0) throw new Error('invalid household housing population');
  if (typeof input.unplacedResidents !== 'number' || !Number.isFinite(input.unplacedResidents) || input.unplacedResidents < 0) throw new Error('invalid household housing unplaced residents');
  const cents = (value: unknown, label: string): void => {
    if (typeof value !== 'number' || !Number.isSafeInteger(value) || value < 0) throw new Error(`invalid household ${label}`);
  };
  const allocationByKey = new Map<string, HouseholdAllocation>();
  for (const allocation of input.allocations) {
    if (typeof allocation?.buildingId !== 'string' || allocation.buildingId.length === 0) throw new Error('invalid housing allocation building');
    if (!BANDS.includes(allocation.band)) throw new Error('invalid housing allocation band');
    if (!TENURES.includes(allocation.tenure)) throw new Error('invalid housing allocation tenure');
    if (typeof allocation.residents !== 'number' || !Number.isFinite(allocation.residents) || allocation.residents < 0) throw new Error(`invalid residents for ${allocation.buildingId}`);
    const key = cohortKey(allocation);
    if (allocationByKey.has(key)) throw new Error(`duplicate housing allocation: ${key}`);
    allocationByKey.set(key, allocation);
  }
  const peopleByAllocation = new Map<string, number>([...allocationByKey.keys()].map((key) => [key, 0]));
  const cohortKeys = new Set<string>();
  for (const cohort of [...input.cohorts].sort((a, b) => byKey(cohortKey(a), cohortKey(b)))) {
    if (typeof cohort?.buildingId !== 'string' || cohort.buildingId.length === 0) throw new Error('invalid household building');
    if (!BANDS.includes(cohort.band)) throw new Error('invalid household band');
    if (!TENURES.includes(cohort.tenure)) throw new Error('invalid household tenure');
    if (!HOUSEHOLD_TYPES.includes(cohort.type)) throw new Error('invalid household type');
    if (typeof cohort.households !== 'number' || !Number.isFinite(cohort.households) || cohort.households <= 0) throw new Error('invalid household weight');
    cents(cohort.savings, 'savings');
    cents(cohort.debt, 'debt');
    const key = cohortKey(cohort);
    if (cohortKeys.has(key)) throw new Error(`duplicate household cohort ${key}`);
    cohortKeys.add(key);
    const allocationKey = cohortKey({ buildingId: cohort.buildingId, band: cohort.band, tenure: cohort.tenure });
    if (!allocationByKey.has(allocationKey)) throw new Error(`household cohort ${key} references unknown housing allocation ${allocationKey}`);
    peopleByAllocation.set(allocationKey, (peopleByAllocation.get(allocationKey) ?? 0) + cohort.households * householdSize(cohort.type));
  }
  let housed = 0;
  for (const key of [...allocationByKey.keys()].sort(byKey)) {
    const residents = allocationByKey.get(key)!.residents;
    housed += residents;
    const people = peopleByAllocation.get(key) ?? 0;
    if (Math.abs(people - residents) > HOUSEHOLD_CONSISTENCY_TOLERANCE * Math.max(1, residents)) throw new Error(`household cohorts in ${key} hold ${people} people but housing placed ${residents} residents`);
  }
  const represented = housed + input.unplacedResidents;
  if (Math.abs(represented - input.population) > HOUSEHOLD_CONSISTENCY_TOLERANCE * Math.max(1, input.population)) throw new Error(`housed ${housed} plus unplaced ${input.unplacedResidents} residents does not equal population ${input.population}`);
}
