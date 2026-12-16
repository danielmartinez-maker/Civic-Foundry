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
import { AGE_GROUPS, EDUCATION_LEVELS, HOUSEHOLD_RULES, HOUSEHOLD_TYPES, LIFE_CYCLE_RULES, MORTGAGE_RULES, type AgeGroup, type EducationLevel, type HouseholdType } from '../../data/economy.ts';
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
  lifeCycleMonth(tick: number, room: (buildingId: string, tenure: HousingTenure) => number = () => Number.POSITIVE_INFINITY): readonly HouseholdAllocation[] {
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

      this.totals.graduations += (item.youngWeight * HOUSEHOLD_RULES.youthStudentShare * month) / LIFE_CYCLE_RULES.studyYears;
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
