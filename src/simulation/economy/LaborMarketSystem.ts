import type { EmploymentSnapshot } from "../employment/EmploymentSystem.ts";
import type { Firm } from "./FirmSystem.ts";

export type LaborAllocation = Readonly<{
  snapshot: EmploymentSnapshot;
  filledByFirm: Readonly<Record<string, number>>;
}>;

export class LaborMarketSystem {
  allocateDetailed(
    firms: readonly Firm[],
    population: number,
    inputs: { accessibility: number; utilityRatio: number; tick?: number },
  ): LaborAllocation {
    const workforce = Math.floor(Math.max(0, population) * 0.5);
    const active = firms
      .filter((f) => f.status === "operating" || f.status === "distressed")
      .sort((a, b) => b.cashHealth - a.cashHealth || a.id.localeCompare(b.id));
    const totalJobs = active.reduce((s, f) => s + f.jobCapacity, 0);
    const availability =
      Math.max(0, Math.min(1, inputs.accessibility)) *
      Math.max(0, Math.min(1, inputs.utilityRatio));
    let remaining = Math.floor(workforce * availability);
    const filledByFirm: Record<string, number> = {};
    for (const firm of active) {
      const filled = Math.min(firm.jobCapacity, remaining);
      filledByFirm[firm.id] = filled;
      remaining -= filled;
    }
    const employed = Object.values(filledByFirm).reduce((a, b) => a + b, 0);
    const unemployed = Math.max(0, workforce - employed);
    const snapshot: EmploymentSnapshot = {
      workforce,
      totalJobs,
      employed,
      unemployed,
      vacancies: Math.max(0, totalJobs - employed),
      unemploymentRate: workforce === 0 ? 0 : unemployed / workforce,
    };
    return { snapshot, filledByFirm: Object.freeze(filledByFirm) };
  }
  allocate(
    firms: readonly Firm[],
    population: number,
    inputs: { accessibility: number; utilityRatio: number },
  ): EmploymentSnapshot {
    return this.allocateDetailed(firms, population, inputs).snapshot;
  }
}

// ---- 6R.4 skill-matched labor market (live core only).
// The workforce (half the population, scaled by access and utilities, exactly as the
// transitional market) is split into residence pools by the income bands housed in
// each building, and each band supplies one skill tier. Each firm's jobs are split by
// its sector's skill mix. Workers fill jobs at or below their skill, within commuting
// range, nearest homes first. Allocation never exceeds the workers a pool has nor the
// jobs a firm offers, and it is a pure function of persisted state.
import {
  LABOR_RULES,
  OCCUPATIONS,
  SECTORS,
  SECTOR_OCCUPATION,
  SKILL_TIERS,
  type Occupation,
  type SectorId,
  type SkillTier,
} from "../../data/economy.ts";

export type ResidencePool = Readonly<{
  id: string;
  x: number | null;
  y: number | null;
  lower: number;
  middle: number;
  upper: number;
}>;
export type SkilledLaborContext = Readonly<{
  pools: () => readonly ResidencePool[];
  firmCell: (firm: Firm) => Readonly<{ x: number; y: number }> | undefined;
  sectorOf: (firm: Firm) => SectorId;
  civicResidentStaff?: () => number;
}>;
type SkillCounts = Record<SkillTier, number>;
export type FirmLaborView = Readonly<{
  jobs: Readonly<SkillCounts>;
  filled: Readonly<SkillCounts>;
  overqualified: number;
  averageCommuteCells: number;
  occupation: Occupation;
}>;
export type SkilledLaborDerivedSnapshot = Readonly<{
  latest: SkilledLaborSnapshot | null;
  byFirm: ReadonlyMap<string, FirmLaborView>;
  lastCivicStaff: number | null;
}>;
export type SkilledLaborSnapshot = Readonly<{
  tick: number;
  /** Workers available per skill tier (worker tier). */
  supply: Readonly<SkillCounts>;
  /** Jobs offered per skill tier (job tier). */
  jobs: Readonly<SkillCounts>;
  /** Workers employed per skill tier (worker tier): a worker filling a job at or
   * below their skill counts here, so employed + idle == supply per tier. */
  employed: Readonly<SkillCounts>;
  /** Jobs filled per skill tier (job tier): filled + open == jobs per tier. */
  filled: Readonly<SkillCounts>;
  /** Jobs of each tier left open because no worker of that tier or above is idle anywhere. */
  skillShortageVacancies: Readonly<SkillCounts>;
  /** Jobs left open only because no qualified worker lived within commuting range. */
  outOfReachVacancies: number;
  overqualified: number;
  averageCommuteCells: number;
  byOccupation: Readonly<Record<Occupation, number>>;
}>;

export type CivicEmploymentConsistencyInput = Readonly<{
  tick: number;
  residentStaff: number;
  employment: EmploymentSnapshot;
  firms: readonly Firm[];
  labor: SkilledLaborSnapshot | null;
}>;

/** Checks that resident civic jobs and private employment share one workforce. */
export function validateCivicEmployment(
  input: CivicEmploymentConsistencyInput,
): void {
  const fail = (message: string): never => {
    throw new Error(`civic employment inconsistent: ${message}`);
  };
  const count = (value: number, label: string): void => {
    if (!Number.isSafeInteger(value) || value < 0)
      fail(`${label} must be a non-negative safe integer`);
  };
  const { employment, residentStaff, tick } = input;
  count(residentStaff, "resident staff");
  for (const [label, value] of [
    ["workforce", employment.workforce],
    ["totalJobs", employment.totalJobs],
    ["employed", employment.employed],
    ["unemployed", employment.unemployed],
    ["vacancies", employment.vacancies],
  ] as const)
    count(value, `employment ${label}`);
  if (residentStaff > employment.workforce)
    fail("resident staff exceeds the cleared workforce");
  const labor = input.labor;
  if (labor === null)
    throw new Error("civic employment inconsistent: labor clearing is missing");
  if (labor.tick > tick) fail("labor clearing is from a future tick");
  // Between production ticks the clearing remains a valid snapshot, but firms
  // can change independently; compare cross-system totals only when fresh.
  if (labor.tick !== tick) return;
  const active = input.firms
    .filter(
      (firm) => firm.status === "operating" || firm.status === "distressed",
    )
    .sort((a, b) => a.id.localeCompare(b.id));
  const privateJobs = active.reduce((sum, firm) => sum + firm.jobCapacity, 0);
  const privateEmployed = active.reduce(
    (sum, firm) => sum + firm.filledJobs,
    0,
  );
  const skilledEmployed =
    labor.employed.low + labor.employed.mid + labor.employed.high;
  const availableWorkers =
    labor.supply.low + labor.supply.mid + labor.supply.high;
  if (privateEmployed !== skilledEmployed)
    fail("private firm employment does not match the labor clearing");
  if (residentStaff + availableWorkers > employment.workforce)
    fail("civic residents and available private workers exceed the workforce");
  if (employment.totalJobs !== privateJobs + residentStaff)
    fail(
      "citywide jobs do not equal private capacity plus resident civic staff",
    );
  if (employment.employed !== privateEmployed + residentStaff)
    fail("citywide employment double-counts or omits resident civic staff");
  if (
    employment.unemployed !==
    Math.max(0, employment.workforce - employment.employed)
  )
    fail("unemployment does not match workforce minus employment");
  if (
    employment.vacancies !==
    Math.max(0, employment.totalJobs - employment.employed)
  )
    fail("vacancies do not match citywide jobs minus employment");
}

const zeroSkills = (): SkillCounts => ({ low: 0, mid: 0, high: 0 });

/** Largest-remainder rounding: integers summing to `total`, ties broken by key order. */
export function apportion(
  total: number,
  weights: readonly (readonly [string, number])[],
): Map<string, number> {
  const result = new Map<string, number>();
  const sum = weights.reduce((s, [, w]) => s + Math.max(0, w), 0);
  if (total <= 0 || sum <= 0) {
    for (const [key] of weights) result.set(key, 0);
    return result;
  }
  const shares = weights.map(([key, w], index) => {
    const exact = (Math.max(0, w) / sum) * total;
    return {
      key,
      index,
      floor: Math.floor(exact),
      rest: exact - Math.floor(exact),
    };
  });
  let left = total - shares.reduce((s, item) => s + item.floor, 0);
  for (const item of shares) result.set(item.key, item.floor);
  for (const item of [...shares].sort(
    (a, b) => b.rest - a.rest || a.index - b.index,
  )) {
    if (left <= 0) break;
    result.set(item.key, result.get(item.key)! + 1);
    left--;
  }
  return result;
}

export class SkilledLaborMarket {
  private readonly context: SkilledLaborContext;
  private last: SkilledLaborSnapshot | null = null;
  private lastByFirm = new Map<string, FirmLaborView>();
  private lastCivicStaff: number | null = null;
  constructor(context: SkilledLaborContext) {
    this.context = context;
  }

  allocateDetailed(
    firms: readonly Firm[],
    population: number,
    inputs: { accessibility: number; utilityRatio: number; tick?: number },
  ): LaborAllocation {
    const workforce = Math.floor(Math.max(0, population) * 0.5);
    const active = firms
      .filter((f) => f.status === "operating" || f.status === "distressed")
      .sort((a, b) => b.cashHealth - a.cashHealth || a.id.localeCompare(b.id));
    const civicStaff = Math.min(
      workforce,
      Math.max(0, Math.floor(this.context.civicResidentStaff?.() ?? 0)),
    );
    this.lastCivicStaff = civicStaff;
    const totalJobs =
      active.reduce((s, f) => s + f.jobCapacity, 0) + civicStaff;
    const availability =
      Math.max(0, Math.min(1, inputs.accessibility)) *
      Math.max(0, Math.min(1, inputs.utilityRatio));
    const available = Math.min(
      workforce - civicStaff,
      Math.floor(workforce * availability),
    );

    // Supply: residence pools × skill tiers, apportioned from the available workforce.
    const rawPools = [...this.context.pools()]
      .filter((pool) => pool.lower + pool.middle + pool.upper > 0)
      .sort((a, b) => a.id.localeCompare(b.id));
    const pools =
      rawPools.length > 0
        ? rawPools
        : [
            {
              id: "city",
              x: null,
              y: null,
              lower: 0.35,
              middle: 0.45,
              upper: 0.2,
            },
          ];
    const weights: [string, number][] = [];
    for (const pool of pools)
      for (const band of ["lower", "middle", "upper"] as const)
        weights.push([
          `${pool.id}|${LABOR_RULES.skillByBand[band]}`,
          pool[band],
        ]);
    const supplyByKey = apportion(available, weights);
    const remaining = new Map(
      pools.map((pool) => [
        pool.id,
        {
          pool,
          workers: Object.fromEntries(
            SKILL_TIERS.map((tier) => [
              tier,
              supplyByKey.get(`${pool.id}|${tier}`) ?? 0,
            ]),
          ) as SkillCounts,
        },
      ]),
    );
    const supply = zeroSkills();
    for (const entry of remaining.values())
      for (const tier of SKILL_TIERS) supply[tier] += entry.workers[tier];

    // Demand: each firm's jobs split by its sector's skill mix.
    const demand = active.map((firm) => {
      const sector = this.context.sectorOf(firm);
      const split = apportion(
        firm.jobCapacity,
        SKILL_TIERS.map(
          (tier) => [tier, SECTORS[sector].skills[tier]] as const,
        ),
      );
      const jobs = Object.fromEntries(
        SKILL_TIERS.map((tier) => [tier, split.get(tier) ?? 0]),
      ) as SkillCounts;
      const cell = this.context.firmCell(firm);
      const reachable = [...remaining.values()]
        .map((entry) => ({
          entry,
          distance:
            cell && entry.pool.x !== null && entry.pool.y !== null
              ? Math.abs(cell.x - entry.pool.x) +
                Math.abs(cell.y - entry.pool.y)
              : 0,
        }))
        .filter((item) => item.distance <= LABOR_RULES.maxCommuteCells)
        .sort(
          (a, b) =>
            a.distance - b.distance ||
            a.entry.pool.id.localeCompare(b.entry.pool.id),
        );
      return {
        firm,
        sector,
        jobs,
        filled: zeroSkills(),
        hiredByWorker: zeroSkills(),
        overqualified: 0,
        commute: 0,
        reachable,
      };
    });
    const hire = (
      item: (typeof demand)[number],
      jobTier: SkillTier,
      workerTier: SkillTier,
    ) => {
      for (const { entry, distance } of item.reachable) {
        const open = item.jobs[jobTier] - item.filled[jobTier];
        if (open <= 0) return;
        const take = Math.min(open, entry.workers[workerTier]);
        if (take <= 0) continue;
        entry.workers[workerTier] -= take;
        item.filled[jobTier] += take;
        item.hiredByWorker[workerTier] += take;
        item.commute += take * distance;
        if (workerTier !== jobTier) item.overqualified += take;
      }
    };
    // Matching skills first, in firm priority order; then overqualified workers fill what remains.
    for (const item of demand)
      for (const tier of SKILL_TIERS) hire(item, tier, tier);
    for (const item of demand)
      for (const tier of SKILL_TIERS)
        for (const worker of LABOR_RULES.substitution[tier])
          if (worker !== tier) hire(item, tier, worker);

    const filledByFirm: Record<string, number> = {};
    const jobs = zeroSkills();
    const filledByJobTier = zeroSkills();
    const employedByWorkerTier = zeroSkills();
    const shortage = zeroSkills();
    const byOccupation = Object.fromEntries(
      OCCUPATIONS.map((o) => [o, 0]),
    ) as Record<Occupation, number>;
    let outOfReach = 0;
    let commuteTotal = 0;
    let overqualified = 0;
    const unemployedAnywhere = zeroSkills();
    for (const entry of remaining.values())
      for (const tier of SKILL_TIERS)
        unemployedAnywhere[tier] += entry.workers[tier];
    this.lastByFirm = new Map();
    for (const item of demand) {
      const filled = item.filled.low + item.filled.mid + item.filled.high;
      filledByFirm[item.firm.id] = filled;
      commuteTotal += item.commute;
      overqualified += item.overqualified;
      byOccupation[SECTOR_OCCUPATION[item.sector]] += filled;
      for (const tier of SKILL_TIERS) {
        jobs[tier] += item.jobs[tier];
        filledByJobTier[tier] += item.filled[tier];
        employedByWorkerTier[tier] += item.hiredByWorker[tier];
        const open = item.jobs[tier] - item.filled[tier];
        if (open <= 0) continue;
        // Every reachable qualified worker was hired, so an open job means either no
        // qualified worker is idle anywhere (a skill shortage) or the idle ones live too far.
        const qualifiedIdle = LABOR_RULES.substitution[tier].reduce(
          (s, worker) => s + unemployedAnywhere[worker],
          0,
        );
        if (qualifiedIdle > 0) outOfReach += open;
        else shortage[tier] += open;
      }
      this.lastByFirm.set(
        item.firm.id,
        Object.freeze({
          jobs: { ...item.jobs },
          filled: { ...item.filled },
          overqualified: item.overqualified,
          averageCommuteCells: filled === 0 ? 0 : item.commute / filled,
          occupation: SECTOR_OCCUPATION[item.sector],
        }),
      );
    }
    const privateEmployed = Object.values(filledByFirm).reduce(
      (a, b) => a + b,
      0,
    );
    const employed = privateEmployed + civicStaff;
    const unemployed = Math.max(0, workforce - employed);
    this.last = Object.freeze({
      tick: inputs.tick ?? 0,
      supply,
      jobs,
      employed: employedByWorkerTier,
      filled: filledByJobTier,
      skillShortageVacancies: shortage,
      outOfReachVacancies: outOfReach,
      overqualified,
      averageCommuteCells:
        privateEmployed === 0 ? 0 : commuteTotal / privateEmployed,
      byOccupation,
    });
    const snapshot: EmploymentSnapshot = {
      workforce,
      totalJobs,
      employed,
      unemployed,
      vacancies: Math.max(0, totalJobs - employed),
      unemploymentRate: workforce === 0 ? 0 : unemployed / workforce,
    };
    return { snapshot, filledByFirm: Object.freeze(filledByFirm) };
  }
  /** Workers of each skill a clearing would leave idle, without changing the displayed clearing.
   * Both counts are worker-tier, so idle is never negative and employed + idle == supply. */
  idleBySkill(
    firms: readonly Firm[],
    population: number,
    inputs: { accessibility: number; utilityRatio: number },
  ): Readonly<SkillCounts> {
    const last = this.last;
    const byFirm = this.lastByFirm;
    const civicStaff = this.lastCivicStaff;
    this.allocateDetailed(firms, population, inputs);
    const cleared = this.last!;
    this.last = last;
    this.lastByFirm = byFirm;
    this.lastCivicStaff = civicStaff;
    return Object.freeze({
      low: cleared.supply.low - cleared.employed.low,
      mid: cleared.supply.mid - cleared.employed.mid,
      high: cleared.supply.high - cleared.employed.high,
    });
  }
  /** Refresh the clearing on the same tick that civic resident staffing changes. */
  requiresReallocation(population: number): boolean {
    const workforce = Math.floor(Math.max(0, population) * 0.5);
    const current = Math.min(
      workforce,
      Math.max(0, Math.floor(this.context.civicResidentStaff?.() ?? 0)),
    );
    return current !== (this.lastCivicStaff ?? 0);
  }
  /** Restore persisted resident staffing without clearing labor during hydration. */
  adoptCivicBaseline(): void {
    this.lastCivicStaff = Math.max(
      0,
      Math.floor(this.context.civicResidentStaff?.() ?? 0),
    );
  }
  /** Latest clearing, for display. Derived: recomputed every production cycle, never saved. */
  latest(): SkilledLaborSnapshot | null {
    return this.last;
  }
  firmView(firmId: string): FirmLaborView | undefined {
    return this.lastByFirm.get(firmId);
  }
  /** Derived views for the transaction checkpoint: a failed tick must restore
   * the clearing as it stood before the tick, not the failed tick's clearing.
   * Never persisted in a save. Capture is by reference, O(1): allocateDetailed
   * replaces `last`/`lastByFirm` wholesale with fresh frozen views and never
   * mutates a published map or view (idleBySkill only swaps and restores the
   * references), so a captured snapshot cannot change under the checkpoint.
   * The kernel captures this every tick, so sorting/cloning per firm here
   * would be pure per-tick overhead. Restore copies the map (rollback path). */
  snapshotDerived(): SkilledLaborDerivedSnapshot {
    return Object.freeze({
      latest: this.last,
      byFirm: this.lastByFirm,
      lastCivicStaff: this.lastCivicStaff,
    });
  }
  restoreDerived(snapshot: SkilledLaborDerivedSnapshot): void {
    this.last = snapshot.latest;
    this.lastByFirm = new Map(snapshot.byFirm);
    this.lastCivicStaff = snapshot.lastCivicStaff;
  }
}

export const UNEMPLOYMENT_OVERFLOW_TICKS = 1200;
type UnemploymentCohort = readonly [age: number, workers: number];
export type UnemploymentDurationSnapshot = Readonly<{
  lastTick: number | null;
  cohorts: readonly UnemploymentCohort[];
}>;

export class UnemploymentDuration {
  private state: UnemploymentDurationSnapshot = Object.freeze({
    lastTick: null,
    cohorts: Object.freeze([]),
  });

  snapshot(): UnemploymentDurationSnapshot {
    return this.state;
  }

  observe(tick: number, unemployed: number): void {
    const previous = this.state;
    if (
      !Number.isSafeInteger(tick) ||
      tick < 0 ||
      !Number.isSafeInteger(unemployed) ||
      unemployed < 0 ||
      (previous.lastTick !== null && tick <= previous.lastTick)
    )
      throw new Error("invalid unemployment duration observation");
    const delta = previous.lastTick === null ? 0 : tick - previous.lastTick;
    const priorCount = previous.cohorts.reduce((n, [, count]) => n + count, 0);
    let exits = Math.max(0, priorCount - unemployed);
    const buckets = new Map<number, number>();
    for (const [age, count] of previous.cohorts) {
      const retire = Math.min(exits, count);
      exits -= retire;
      const survivors = count - retire;
      if (!survivors) continue;
      const cappedAge = Math.min(UNEMPLOYMENT_OVERFLOW_TICKS, age + delta);
      buckets.set(cappedAge, (buckets.get(cappedAge) ?? 0) + survivors);
    }
    if (unemployed > priorCount) buckets.set(0, unemployed - priorCount);
    this.state = Object.freeze({
      lastTick: tick,
      cohorts: Object.freeze(
        [...buckets].map(([age, count]) =>
          Object.freeze([age, count] as const),
        ),
      ),
    });
  }

  restore(input: unknown, currentTick: number): void {
    if (
      typeof input !== "object" ||
      input === null ||
      !("lastTick" in input) ||
      !("cohorts" in input) ||
      !Array.isArray(input.cohorts)
    )
      throw new Error("invalid unemployment duration snapshot");
    const tick = input.lastTick;
    if (
      tick !== null &&
      (typeof tick !== "number" ||
        !Number.isSafeInteger(tick) ||
        tick < 0 ||
        tick > currentTick)
    )
      throw new Error("invalid unemployment duration observation tick");
    if (
      input.cohorts.length > UNEMPLOYMENT_OVERFLOW_TICKS + 1 ||
      (tick === null && input.cohorts.length > 0)
    )
      throw new Error("invalid unemployment duration cohort count");
    let priorAge = UNEMPLOYMENT_OVERFLOW_TICKS + 1;
    let total = 0;
    const cohorts: UnemploymentCohort[] = [];
    for (const row of input.cohorts) {
      if (!Array.isArray(row) || row.length !== 2)
        throw new Error("invalid unemployment duration cohort");
      const [age, count] = row as [number, number];
      if (
        !Number.isSafeInteger(age) ||
        age < 0 ||
        age >= priorAge ||
        age > (tick ?? 0) ||
        !Number.isSafeInteger(count) ||
        count <= 0 ||
        !Number.isSafeInteger(total + count)
      )
        throw new Error("invalid unemployment duration cohort");
      priorAge = age;
      total += count;
      cohorts.push(Object.freeze([age, count] as const));
    }
    this.state = Object.freeze({
      lastTick: tick,
      cohorts: Object.freeze(cohorts),
    });
  }
}
