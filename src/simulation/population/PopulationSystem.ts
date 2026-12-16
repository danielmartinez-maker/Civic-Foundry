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
  private shift(home: Home, from: HouseholdType, households: number, to: readonly Readonly<{ type: HouseholdType; per: number; savings?: number }>[]): void {
    const source = this.cohorts.get(cohortKey({ ...home, type: from }));
    if (!source || households <= 0) return;
    const moved = Math.min(households, source.households);
    const { savings, debt } = source;
    source.households -= moved;
    if (source.households <= 1e-12) this.cohorts.delete(cohortKey({ ...home, type: from }));
    for (const target of to) this.add(home, target.type, moved * target.per, target.savings ?? savings, target.savings === undefined ? debt : 0);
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
    const ordered = [...homes.entries()].sort((a, b) => a[0].localeCompare(b[0])).map(([, home]) => home);
    // Births and deaths are drawn from the households living here at the start of the month.
    const expected = ordered.map((home) => ({
      home,
      couples: this.weightOf(home, 'couple') * LIFE_CYCLE_RULES.coupleBirths * month,
      singles: this.weightOf(home, 'single') * LIFE_CYCLE_RULES.singleBirths * month,
      seniorSingles: this.weightOf(home, 'senior_single') * LIFE_CYCLE_RULES.seniorDeaths * month,
      seniorCouples: this.weightOf(home, 'senior_couple') * seniorCouple * LIFE_CYCLE_RULES.seniorDeaths * month,
    }));
    const expectedBirths = expected.reduce((sum, item) => sum + item.couples * familyChildren + item.singles * parentChildren, 0);
    const expectedDeaths = expected.reduce((sum, item) => sum + item.seniorSingles + item.seniorCouples, 0);
    // No more than every eligible household can have a child or lose a member this month.
    const birthMultiple = this.eventMultiple('births', expectedBirths, 1 / (Math.max(LIFE_CYCLE_RULES.coupleBirths, LIFE_CYCLE_RULES.singleBirths) * month));
    const deaths = this.eventMultiple('deaths', expectedDeaths, 1 / (seniorCouple * LIFE_CYCLE_RULES.seniorDeaths * month));
    this.settleCarried('deaths', expectedDeaths, deaths * expectedDeaths);
    // A home's children need room in their building: births beyond it do not happen, and the
    // rest are scaled down to a whole number of people.
    const planned = new Map<string, number>();
    for (const item of expected) {
      const key = `${item.home.buildingId}|${item.home.tenure}`;
      planned.set(key, (planned.get(key) ?? 0) + (item.couples * familyChildren + item.singles * parentChildren) * birthMultiple);
    }
    const fit = new Map<string, number>();
    let fitting = 0;
    for (const [key, people] of [...planned.entries()].sort((a, b) => a[0].localeCompare(b[0]))) {
      const [buildingId, tenure] = key.split('|') as [string, HousingTenure];
      const share = people > 0 ? Math.min(1, Math.max(0, room(buildingId, tenure)) / people) : 0;
      fit.set(key, share);
      fitting += people * share;
    }
    const wholeBirths = Math.floor(fitting + 1e-9);
    const birthScale = fitting > 0 ? wholeBirths / fitting : 0;
    this.settleCarried('births', expectedBirths, wholeBirths);
    const changes: HouseholdAllocation[] = [];
    for (const item of expected) {
      const { home } = item;
      const births = birthMultiple * (fit.get(`${home.buildingId}|${home.tenure}`) ?? 0) * birthScale;
      const couples = item.couples * births;
      const singles = item.singles * births;
      this.shift(home, 'couple', couples, [{ type: 'family', per: 1 }]);
      this.shift(home, 'single', singles, [{ type: 'single_parent', per: 1 }]);
      const bornHere = couples * familyChildren + singles * parentChildren;
      const seniorSingles = item.seniorSingles * deaths;
      // One death in a senior couple leaves a single senior.
      const seniorCouples = item.seniorCouples * deaths;
      this.shift(home, 'senior_single', seniorSingles, []);
      this.shift(home, 'senior_couple', seniorCouples, [{ type: 'senior_single', per: 1 }]);
      const diedHere = seniorSingles + seniorCouples;
      this.totals.births += bornHere;
      this.totals.deaths += diedHere;
      if (bornHere !== diedHere) changes.push(Object.freeze({ ...home, residents: bornHere - diedHere }));

      const youth = this.weightOf(home, 'young_single');
      this.totals.graduations += (youth * HOUSEHOLD_RULES.youthStudentShare * month) / LIFE_CYCLE_RULES.studyYears;
      const cameOfAge = youth * LIFE_CYCLE_RULES.comingOfAge * month;
      this.shift(home, 'young_single', cameOfAge, [{ type: 'single', per: 1 }]);
      const retiringSingles = this.weightOf(home, 'single') * LIFE_CYCLE_RULES.retirement * month;
      const retiringCouples = this.weightOf(home, 'couple') * LIFE_CYCLE_RULES.retirement * month;
      this.shift(home, 'single', retiringSingles, [{ type: 'senior_single', per: 1 }]);
      this.shift(home, 'couple', retiringCouples, [{ type: 'senior_couple', per: 1 }]);
      const leavingSavings = Math.round(startingSavings(home.band) * LIFE_CYCLE_RULES.leavingHomeSavingsShare);
      const families = this.weightOf(home, 'family') * LIFE_CYCLE_RULES.childrenLeaveHome * month;
      const singleParents = this.weightOf(home, 'single_parent') * LIFE_CYCLE_RULES.childrenLeaveHome * month;
      this.shift(home, 'family', families, [{ type: 'couple', per: 1 }, { type: 'young_single', per: familyChildren, savings: leavingSavings }]);
      this.shift(home, 'single_parent', singleParents, [{ type: 'single', per: 1 }, { type: 'young_single', per: parentChildren, savings: leavingSavings }]);
      this.totals.cameOfAge += cameOfAge;
      this.totals.retirements += retiringSingles + 2 * retiringCouples;
      this.totals.leftHome += families * familyChildren + singleParents * parentChildren;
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

// ---- Personhood P1: persons materialized from household cohorts (derived; no authority change).
//
// `HouseholdRegistry` stays the sole authority for residents. The persons below are a
// read-model over its weighted cohorts plus the housing placements: materializing them
// changes no registered state, persists nothing, and can be dropped without trace.

/** Role of a person inside their household. Youth (18-24) are adult household members; `ageBand` keeps the finer distinction. */
export type PersonRole = 'adult' | 'child' | 'senior';
/**
 * One materialized person of a household cohort. `id` is
 * `person:<buildingId>:<band>:<tenure>:<type>:<index>` with a per-cohort ordinal, and
 * `householdId` is `household:<buildingId>:<band>:<tenure>:<type>:<ordinal>`. Savings and
 * debt stay household money and are never split per person. `employed` is present only when
 * the caller supplies per-building employment (see `materializePersons`); the live core
 * supplies none (the labor market exposes no per-home-building employment) and omits it.
 */
export type Person = Readonly<{
  id: string;
  householdId: string;
  householdType: HouseholdType;
  ageBand: AgeGroup;
  role: PersonRole;
  homeBuildingId: string;
  band: HousingIncomeBand;
  tenure: HousingTenure;
  employed?: boolean;
}>;

/** Per-building rounding account: persons are `Math.round(housedResidents)` whenever the building has a placement. */
export type MaterializedPersonBuilding = Readonly<{
  buildingId: string;
  housedResidents: number;
  weightedPeople: number;
  persons: number;
  /** `persons - housedResidents`: the largest-remainder residual, reported rather than hidden. */
  residual: number;
}>;

/** Everything materialized from one snapshot: the persons, the per-building residual account, and the citywide residual. */
export type MaterializedPersons = Readonly<{
  persons: readonly Person[];
  buildings: readonly MaterializedPersonBuilding[];
  totalPersons: number;
  /** `totalPersons` minus every housed resident accounted for in `buildings`. */
  roundingResidual: number;
}>;

export type MaterializePersonsOptions = Readonly<{
  /**
   * Employed residents per home building, when a caller can expose them read-only. The
   * first that many working-age (youth/adult) people of each building, in deterministic
   * person order, are marked `employed: true` and the rest `false`; children and seniors
   * carry no mark. This is a display convention over derived people, never a labor
   * matching outcome.
   */
  employedByBuildingId?: ReadonlyMap<string, number>;
}>;

const personRoleForAge = (ageBand: AgeGroup): PersonRole => (ageBand === 'child' ? 'child' : ageBand === 'senior' ? 'senior' : 'adult');
const workingAge = (ageBand: AgeGroup): boolean => ageBand === 'youth' || ageBand === 'adult';
/**
 * Integer members of one age group in one materialized household. Fractional membership
 * (single parents average 1.5 children) is spread by cumulative rounding, so their
 * households alternate 2, 1, 2, 1... children and every household is whole.
 */
function membersInHousehold(type: HouseholdType, ageBand: AgeGroup, householdOrdinal: number): number {
  const nominal = HOUSEHOLD_RULES.members[type][ageBand];
  return Math.round((householdOrdinal + 1) * nominal) - Math.round(householdOrdinal * nominal);
}

/**
 * Materializes the individual people of a household snapshot, deterministically and
 * without touching authoritative state.
 *
 * Rounding (persons first, per building, so conservation holds by construction): a
 * building's person target is its housed residents `Math.round`ed (half up), or its
 * weighted cohort people rounded when it has no placement at all. Each cohort starts at
 * the floor of its weighted people (`households × householdSize(type)`); the difference
 * to the target is handed out one person at a time by largest fractional remainder,
 * ties by sorted cohort key (and taken away, smallest remainder first, if a building's
 * cohorts outweigh its placements). People of a cohort then fill households in
 * `HOUSEHOLD_RULES` membership order (`AGE_GROUPS` order, fractional
 * counts spread by cumulative rounding); rounding may leave a cohort's last household
 * part-filled, which is the visible price of exact per-building conservation. Ids are
 * per-cohort ordinals, so changing one building never renumbers another. The residual
 * (`persons − housedResidents`, per building and citywide) is returned in the result.
 * Input order never matters: cohorts, allocations and buildings are summed and emitted
 * in sorted key order.
 */
export function materializePersons(snapshot: HouseholdSnapshot, allocations: readonly HouseholdAllocation[], options: MaterializePersonsOptions = {}): MaterializedPersons {
  if (!snapshot || !Array.isArray(snapshot.cohorts)) throw new Error('invalid household snapshot for persons');
  if (!Array.isArray(allocations)) throw new Error('invalid housing allocations for persons');
  const employedByBuildingId = options.employedByBuildingId;
  if (employedByBuildingId) {
    for (const [buildingId, count] of employedByBuildingId) {
      if (typeof buildingId !== 'string' || buildingId.length === 0) throw new Error('invalid person employment building');
      if (!Number.isSafeInteger(count) || count < 0) throw new Error(`invalid employed count for ${buildingId}`);
    }
  }
  const housedByBuilding = new Map<string, number>();
  const placedBuildings = new Set<string>();
  for (const allocation of [...allocations].sort((a, b) => byKey(cohortKey(a), cohortKey(b)))) {
    if (typeof allocation?.buildingId !== 'string' || allocation.buildingId.length === 0) throw new Error('invalid housing allocation building for persons');
    if (!BANDS.includes(allocation.band)) throw new Error('invalid housing allocation band for persons');
    if (!TENURES.includes(allocation.tenure)) throw new Error('invalid housing allocation tenure for persons');
    if (typeof allocation.residents !== 'number' || !Number.isFinite(allocation.residents) || allocation.residents < 0) throw new Error(`invalid residents for ${allocation.buildingId}`);
    placedBuildings.add(allocation.buildingId);
    housedByBuilding.set(allocation.buildingId, (housedByBuilding.get(allocation.buildingId) ?? 0) + allocation.residents);
  }
  const cohorts = [...snapshot.cohorts].sort((a, b) => byKey(cohortKey(a), cohortKey(b)));
  const cohortKeys = new Set<string>();
  for (const cohort of cohorts) {
    if (typeof cohort?.buildingId !== 'string' || cohort.buildingId.length === 0) throw new Error('invalid household building for persons');
    if (!BANDS.includes(cohort.band)) throw new Error('invalid household band for persons');
    if (!TENURES.includes(cohort.tenure)) throw new Error('invalid household tenure for persons');
    if (!HOUSEHOLD_TYPES.includes(cohort.type)) throw new Error('invalid household type for persons');
    if (typeof cohort.households !== 'number' || !Number.isFinite(cohort.households) || cohort.households <= 0) throw new Error('invalid household weight for persons');
    const key = cohortKey(cohort);
    if (cohortKeys.has(key)) throw new Error(`duplicate household cohort ${key}`);
    cohortKeys.add(key);
  }
  const buildingIds = [...new Set([...housedByBuilding.keys(), ...cohorts.map((cohort) => cohort.buildingId)])].sort(byKey);
  const persons: { -readonly [K in keyof Person]: Person[K] }[] = [];
  const buildings: MaterializedPersonBuilding[] = [];
  for (const buildingId of buildingIds) {
    const housed = housedByBuilding.get(buildingId) ?? 0;
    const placed = cohorts.filter((cohort) => cohort.buildingId === buildingId);
    const exactPeople = placed.map((cohort) => cohort.households * householdSize(cohort.type));
    const weightedPeople = exactPeople.reduce((sum, value) => sum + value, 0);
    const target = placedBuildings.has(buildingId) ? Math.round(housed) : Math.round(weightedPeople);
    const counts = exactPeople.map((value) => Math.floor(value));
    let difference = target - counts.reduce((sum, value) => sum + value, 0);
    if (placed.length > 0 && difference > 0) {
      const order = placed.map((_, index) => index).sort((a, b) => (exactPeople[b]! - Math.floor(exactPeople[b]!)) - (exactPeople[a]! - Math.floor(exactPeople[a]!)) || byKey(cohortKey(placed[a]!), cohortKey(placed[b]!)));
      let cursor = 0;
      while (difference > 0) {
        const slot = order[cursor % order.length]!;
        counts[slot] = counts[slot]! + 1;
        difference--;
        cursor++;
      }
    } else if (placed.length > 0 && difference < 0) {
      const order = placed.map((_, index) => index).sort((a, b) => (exactPeople[a]! - Math.floor(exactPeople[a]!)) - (exactPeople[b]! - Math.floor(exactPeople[b]!)) || byKey(cohortKey(placed[a]!), cohortKey(placed[b]!)));
      let cursor = 0;
      while (difference < 0) {
        const index = order[cursor % order.length]!;
        cursor++;
        if (counts[index]! <= 0) {
          if (counts.every((value) => value <= 0)) throw new Error(`cannot materialize ${target} persons for ${buildingId}`);
          continue;
        }
        counts[index] = counts[index]! - 1;
        difference++;
      }
    }
    const buildingStart = persons.length;
    for (const [cohortIndex, cohort] of placed.entries()) {
      let remaining = counts[cohortIndex]!;
      let personIndex = 0;
      let householdOrdinal = 0;
      while (remaining > 0) {
        let generated = 0;
        for (const ageBand of AGE_GROUPS) {
          const members = membersInHousehold(cohort.type, ageBand, householdOrdinal);
          for (let member = 0; member < members && remaining > 0; member++) {
            const cohortPart = `${cohort.buildingId}:${cohort.band}:${cohort.tenure}:${cohort.type}`;
            persons.push({
              id: `person:${cohortPart}:${personIndex}`,
              householdId: `household:${cohortPart}:${householdOrdinal}`,
              householdType: cohort.type,
              ageBand,
              role: personRoleForAge(ageBand),
              homeBuildingId: cohort.buildingId,
              band: cohort.band,
              tenure: cohort.tenure,
            });
            personIndex++;
            remaining--;
            generated++;
          }
          if (remaining === 0) break;
        }
        if (generated === 0) throw new Error(`household type ${cohort.type} has no members to materialize`);
        householdOrdinal++;
      }
    }
    const employedCount = employedByBuildingId?.get(buildingId);
    if (employedCount !== undefined) {
      let remainingEmployed = employedCount;
      for (let index = buildingStart; index < persons.length; index++) {
        const person = persons[index]!;
        if (!workingAge(person.ageBand)) continue;
        const employed = remainingEmployed > 0;
        if (employed) remainingEmployed--;
        person.employed = employed;
      }
    }
    const count = persons.length - buildingStart;
    buildings.push(Object.freeze({ buildingId, housedResidents: housed, weightedPeople, persons: count, residual: count - housed }));
  }
  const frozenPersons = persons.map((person) => Object.freeze(person));
  const totalHoused = buildings.reduce((sum, row) => sum + row.housedResidents, 0);
  return Object.freeze({
    persons: Object.freeze(frozenPersons),
    buildings: Object.freeze(buildings),
    totalPersons: frozenPersons.length,
    roundingResidual: frozenPersons.length - totalHoused,
  });
}

/** Inputs to the pure persons–households check behind the `persons-match-households` invariant. */
export type PersonsHouseholdsConsistencyInput = Readonly<{
  allocations: readonly HouseholdAllocation[];
  cohorts: readonly HouseholdCohort[];
  persons: readonly Person[];
}>;

/**
 * Pure validator for materialized persons, modelled on `validateHouseholdsAgainstHousing`:
 * every person must reference a real cohort, carry the cohort's id prefix with a contiguous
 * per-cohort ordinal and a household id used by that cohort alone, belong to an age band
 * the household type actually has (with the matching role), and each building's persons
 * must equal its housed residents within 1.
 */
export function validatePersonsAgainstHouseholds(input: PersonsHouseholdsConsistencyInput): void {
  if (!input || !Array.isArray(input.allocations) || !Array.isArray(input.cohorts) || !Array.isArray(input.persons)) throw new Error('invalid persons consistency input');
  const allocationKeys = new Set<string>();
  const housedByBuilding = new Map<string, number>();
  for (const allocation of [...input.allocations].sort((a, b) => byKey(cohortKey(a), cohortKey(b)))) {
    if (typeof allocation?.buildingId !== 'string' || allocation.buildingId.length === 0) throw new Error('invalid housing allocation building');
    if (!BANDS.includes(allocation.band)) throw new Error('invalid housing allocation band');
    if (!TENURES.includes(allocation.tenure)) throw new Error('invalid housing allocation tenure');
    if (typeof allocation.residents !== 'number' || !Number.isFinite(allocation.residents) || allocation.residents < 0) throw new Error(`invalid residents for ${allocation.buildingId}`);
    const key = cohortKey(allocation);
    if (allocationKeys.has(key)) throw new Error(`duplicate housing allocation: ${key}`);
    allocationKeys.add(key);
    housedByBuilding.set(allocation.buildingId, (housedByBuilding.get(allocation.buildingId) ?? 0) + allocation.residents);
  }
  const cohortKeys = new Set<string>();
  for (const cohort of input.cohorts) {
    if (typeof cohort?.buildingId !== 'string' || cohort.buildingId.length === 0) throw new Error('invalid household building');
    if (!BANDS.includes(cohort.band)) throw new Error('invalid household band');
    if (!TENURES.includes(cohort.tenure)) throw new Error('invalid household tenure');
    if (!HOUSEHOLD_TYPES.includes(cohort.type)) throw new Error('invalid household type');
    if (typeof cohort.households !== 'number' || !Number.isFinite(cohort.households) || cohort.households <= 0) throw new Error('invalid household weight');
    const key = cohortKey(cohort);
    if (cohortKeys.has(key)) throw new Error(`duplicate household cohort ${key}`);
    cohortKeys.add(key);
  }
  const ordinal = (value: string, label: string): number => {
    if (!/^(0|[1-9][0-9]*)$/.test(value)) throw new Error(`invalid ${label} ordinal ${value}`);
    const parsed = Number(value);
    if (!Number.isSafeInteger(parsed)) throw new Error(`invalid ${label} ordinal ${value}`);
    return parsed;
  };
  const personIds = new Set<string>();
  const householdCohort = new Map<string, string>();
  const indexesByCohort = new Map<string, number[]>();
  const personsByBuilding = new Map<string, number>();
  for (const person of input.persons) {
    if (typeof person?.id !== 'string' || person.id.length === 0) throw new Error('invalid person id');
    if (personIds.has(person.id)) throw new Error(`duplicate person id ${person.id}`);
    personIds.add(person.id);
    if (typeof person.homeBuildingId !== 'string' || person.homeBuildingId.length === 0) throw new Error('invalid person home building');
    if (!BANDS.includes(person.band)) throw new Error('invalid person band');
    if (!TENURES.includes(person.tenure)) throw new Error('invalid person tenure');
    if (!HOUSEHOLD_TYPES.includes(person.householdType)) throw new Error('invalid person household type');
    const key = cohortKey({ buildingId: person.homeBuildingId, band: person.band, tenure: person.tenure, type: person.householdType });
    if (!cohortKeys.has(key)) throw new Error(`person ${person.id} references unknown household cohort ${key}`);
    const cohortPart = `${person.homeBuildingId}:${person.band}:${person.tenure}:${person.householdType}`;
    const idPrefix = `person:${cohortPart}:`;
    if (!person.id.startsWith(idPrefix)) throw new Error(`person ${person.id} does not carry its cohort key`);
    const index = ordinal(person.id.slice(idPrefix.length), 'person');
    indexesByCohort.set(key, [...(indexesByCohort.get(key) ?? []), index]);
    if (typeof person.householdId !== 'string' || !person.householdId.startsWith(`household:${cohortPart}:`)) throw new Error(`person ${person.id} has an invalid household id ${person.householdId}`);
    ordinal(person.householdId.slice(`household:${cohortPart}:`.length), 'household');
    const existingCohort = householdCohort.get(person.householdId);
    if (existingCohort !== undefined && existingCohort !== key) throw new Error(`household id ${person.householdId} is reused across cohorts ${existingCohort} and ${key}`);
    householdCohort.set(person.householdId, key);
    if (!AGE_GROUPS.includes(person.ageBand)) throw new Error(`person ${person.id} has an invalid age band`);
    const householdType: HouseholdType = person.householdType;
    const ageBand: AgeGroup = person.ageBand;
    if (HOUSEHOLD_RULES.members[householdType][ageBand] <= 0) throw new Error(`person ${person.id} age band ${ageBand} is not a member age of ${householdType} households`);
    if (person.role !== personRoleForAge(ageBand)) throw new Error(`person ${person.id} role ${person.role} does not follow age band ${ageBand}`);
    if ('employed' in person) {
      if (typeof person.employed !== 'boolean') throw new Error(`person ${person.id} has an invalid employed mark`);
      if (!workingAge(person.ageBand)) throw new Error(`person ${person.id} carries an employed mark outside working age`);
    }
    personsByBuilding.set(person.homeBuildingId, (personsByBuilding.get(person.homeBuildingId) ?? 0) + 1);
  }
  for (const [key, indexes] of [...indexesByCohort.entries()].sort(([a], [b]) => byKey(a, b))) {
    const sorted = [...indexes].sort((a, b) => a - b);
    for (const [position, index] of sorted.entries()) {
      if (index !== position) throw new Error(`person indexes for cohort ${key} are not contiguous from zero`);
    }
  }
  const buildingIds = [...new Set([...housedByBuilding.keys(), ...personsByBuilding.keys()])].sort(byKey);
  for (const buildingId of buildingIds) {
    const housed = housedByBuilding.get(buildingId) ?? 0;
    const count = personsByBuilding.get(buildingId) ?? 0;
    if (Math.abs(count - housed) > 1 + 1e-9) throw new Error(`persons in ${buildingId} hold ${count} people but housing placed ${housed} residents (outside 1)`);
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
