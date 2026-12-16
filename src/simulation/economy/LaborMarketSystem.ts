import type { EmploymentSnapshot } from '../employment/EmploymentSystem.ts';
import type { Firm } from './FirmSystem.ts';

export type LaborAllocation = Readonly<{ snapshot: EmploymentSnapshot; filledByFirm: Readonly<Record<string, number>> }>;

export class LaborMarketSystem {
  allocateDetailed(firms: readonly Firm[], population: number, inputs: { accessibility: number; utilityRatio: number; tick?: number }): LaborAllocation {
    const workforce = Math.floor(Math.max(0, population) * 0.5);
    const active = firms.filter((f) => f.status === 'operating' || f.status === 'distressed').sort((a, b) => b.cashHealth - a.cashHealth || a.id.localeCompare(b.id));
    const totalJobs = active.reduce((s, f) => s + f.jobCapacity, 0);
    const availability = Math.max(0, Math.min(1, inputs.accessibility)) * Math.max(0, Math.min(1, inputs.utilityRatio));
    let remaining = Math.floor(workforce * availability);
    const filledByFirm: Record<string, number> = {};
    for (const firm of active) { const filled = Math.min(firm.jobCapacity, remaining); filledByFirm[firm.id] = filled; remaining -= filled; }
    const employed = Object.values(filledByFirm).reduce((a, b) => a + b, 0);
    const unemployed = Math.max(0, workforce - employed);
    const snapshot: EmploymentSnapshot = { workforce, totalJobs, employed, unemployed, vacancies: Math.max(0, totalJobs - employed), unemploymentRate: workforce === 0 ? 0 : unemployed / workforce };
    return { snapshot, filledByFirm: Object.freeze(filledByFirm) };
  }
  allocate(firms: readonly Firm[], population: number, inputs: { accessibility: number; utilityRatio: number }): EmploymentSnapshot { return this.allocateDetailed(firms, population, inputs).snapshot; }
}

// ---- 6R.4 skill-matched labor market (live core only).
// The workforce (half the population, scaled by access and utilities, exactly as the
// transitional market) is split into residence pools by the income bands housed in
// each building, and each band supplies one skill tier. Each firm's jobs are split by
// its sector's skill mix. Workers fill jobs at or below their skill, within commuting
// range, nearest homes first. Allocation never exceeds the workers a pool has nor the
// jobs a firm offers, and it is a pure function of persisted state.
import { LABOR_RULES, OCCUPATIONS, SECTORS, SECTOR_OCCUPATION, SKILL_TIERS, type Occupation, type SectorId, type SkillTier } from '../../data/economy.ts';

export type ResidencePool = Readonly<{ id: string; x: number | null; y: number | null; lower: number; middle: number; upper: number }>;
export type SkilledLaborContext = Readonly<{
  pools: () => readonly ResidencePool[];
  firmCell: (firm: Firm) => Readonly<{ x: number; y: number }> | undefined;
  sectorOf: (firm: Firm) => SectorId;
}>;
type SkillCounts = Record<SkillTier, number>;
export type FirmLaborView = Readonly<{ jobs: Readonly<SkillCounts>; filled: Readonly<SkillCounts>; overqualified: number; averageCommuteCells: number; occupation: Occupation }>;
export type SkilledLaborDerivedSnapshot = Readonly<{
  latest: SkilledLaborSnapshot | null;
  byFirm: readonly Readonly<FirmLaborView & { firmId: string }>[];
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

const zeroSkills = (): SkillCounts => ({ low: 0, mid: 0, high: 0 });

/** Largest-remainder rounding: integers summing to `total`, ties broken by key order. */
export function apportion(total: number, weights: readonly (readonly [string, number])[]): Map<string, number> {
  const result = new Map<string, number>();
  const sum = weights.reduce((s, [, w]) => s + Math.max(0, w), 0);
  if (total <= 0 || sum <= 0) { for (const [key] of weights) result.set(key, 0); return result; }
  const shares = weights.map(([key, w], index) => { const exact = (Math.max(0, w) / sum) * total; return { key, index, floor: Math.floor(exact), rest: exact - Math.floor(exact) }; });
  let left = total - shares.reduce((s, item) => s + item.floor, 0);
  for (const item of shares) result.set(item.key, item.floor);
  for (const item of [...shares].sort((a, b) => b.rest - a.rest || a.index - b.index)) { if (left <= 0) break; result.set(item.key, result.get(item.key)! + 1); left--; }
  return result;
}

export class SkilledLaborMarket {
  private readonly context: SkilledLaborContext;
  private last: SkilledLaborSnapshot | null = null;
  private lastByFirm = new Map<string, FirmLaborView>();
  constructor(context: SkilledLaborContext) { this.context = context; }

  allocateDetailed(firms: readonly Firm[], population: number, inputs: { accessibility: number; utilityRatio: number; tick?: number }): LaborAllocation {
    const workforce = Math.floor(Math.max(0, population) * 0.5);
    const active = firms.filter((f) => f.status === 'operating' || f.status === 'distressed').sort((a, b) => b.cashHealth - a.cashHealth || a.id.localeCompare(b.id));
    const totalJobs = active.reduce((s, f) => s + f.jobCapacity, 0);
    const availability = Math.max(0, Math.min(1, inputs.accessibility)) * Math.max(0, Math.min(1, inputs.utilityRatio));
    const available = Math.floor(workforce * availability);

    // Supply: residence pools × skill tiers, apportioned from the available workforce.
    const rawPools = [...this.context.pools()].filter((pool) => pool.lower + pool.middle + pool.upper > 0).sort((a, b) => a.id.localeCompare(b.id));
    const pools = rawPools.length > 0 ? rawPools : [{ id: 'city', x: null, y: null, lower: 0.35, middle: 0.45, upper: 0.2 }];
    const weights: [string, number][] = [];
    for (const pool of pools) for (const band of ['lower', 'middle', 'upper'] as const) weights.push([`${pool.id}|${LABOR_RULES.skillByBand[band]}`, pool[band]]);
    const supplyByKey = apportion(available, weights);
    const remaining = new Map(pools.map((pool) => [pool.id, { pool, workers: Object.fromEntries(SKILL_TIERS.map((tier) => [tier, supplyByKey.get(`${pool.id}|${tier}`) ?? 0])) as SkillCounts }]));
    const supply = zeroSkills();
    for (const entry of remaining.values()) for (const tier of SKILL_TIERS) supply[tier] += entry.workers[tier];

    // Demand: each firm's jobs split by its sector's skill mix.
    const demand = active.map((firm) => {
      const sector = this.context.sectorOf(firm);
      const split = apportion(firm.jobCapacity, SKILL_TIERS.map((tier) => [tier, SECTORS[sector].skills[tier]] as const));
      const jobs = Object.fromEntries(SKILL_TIERS.map((tier) => [tier, split.get(tier) ?? 0])) as SkillCounts;
      const cell = this.context.firmCell(firm);
      const reachable = [...remaining.values()]
        .map((entry) => ({ entry, distance: cell && entry.pool.x !== null && entry.pool.y !== null ? Math.abs(cell.x - entry.pool.x) + Math.abs(cell.y - entry.pool.y) : 0 }))
        .filter((item) => item.distance <= LABOR_RULES.maxCommuteCells)
        .sort((a, b) => a.distance - b.distance || a.entry.pool.id.localeCompare(b.entry.pool.id));
      return { firm, sector, jobs, filled: zeroSkills(), hiredByWorker: zeroSkills(), overqualified: 0, commute: 0, reachable };
    });
    const hire = (item: (typeof demand)[number], jobTier: SkillTier, workerTier: SkillTier) => {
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
    for (const item of demand) for (const tier of SKILL_TIERS) hire(item, tier, tier);
    for (const item of demand) for (const tier of SKILL_TIERS) for (const worker of LABOR_RULES.substitution[tier]) if (worker !== tier) hire(item, tier, worker);

    const filledByFirm: Record<string, number> = {};
    const jobs = zeroSkills(); const filledByJobTier = zeroSkills(); const employedByWorkerTier = zeroSkills(); const shortage = zeroSkills();
    const byOccupation = Object.fromEntries(OCCUPATIONS.map((o) => [o, 0])) as Record<Occupation, number>;
    let outOfReach = 0; let commuteTotal = 0; let overqualified = 0;
    const unemployedAnywhere = zeroSkills();
    for (const entry of remaining.values()) for (const tier of SKILL_TIERS) unemployedAnywhere[tier] += entry.workers[tier];
    this.lastByFirm = new Map();
    for (const item of demand) {
      const filled = item.filled.low + item.filled.mid + item.filled.high;
      filledByFirm[item.firm.id] = filled;
      commuteTotal += item.commute; overqualified += item.overqualified;
      byOccupation[SECTOR_OCCUPATION[item.sector]] += filled;
      for (const tier of SKILL_TIERS) {
        jobs[tier] += item.jobs[tier]; filledByJobTier[tier] += item.filled[tier]; employedByWorkerTier[tier] += item.hiredByWorker[tier];
        const open = item.jobs[tier] - item.filled[tier];
        if (open <= 0) continue;
        // Every reachable qualified worker was hired, so an open job means either no
        // qualified worker is idle anywhere (a skill shortage) or the idle ones live too far.
        const qualifiedIdle = LABOR_RULES.substitution[tier].reduce((s, worker) => s + unemployedAnywhere[worker], 0);
        if (qualifiedIdle > 0) outOfReach += open;
        else shortage[tier] += open;
      }
      this.lastByFirm.set(item.firm.id, Object.freeze({ jobs: { ...item.jobs }, filled: { ...item.filled }, overqualified: item.overqualified, averageCommuteCells: filled === 0 ? 0 : item.commute / filled, occupation: SECTOR_OCCUPATION[item.sector] }));
    }
    const employed = Object.values(filledByFirm).reduce((a, b) => a + b, 0);
    const unemployed = Math.max(0, workforce - employed);
    this.last = Object.freeze({ tick: inputs.tick ?? 0, supply, jobs, employed: employedByWorkerTier, filled: filledByJobTier, skillShortageVacancies: shortage, outOfReachVacancies: outOfReach, overqualified, averageCommuteCells: employed === 0 ? 0 : commuteTotal / employed, byOccupation });
    const snapshot: EmploymentSnapshot = { workforce, totalJobs, employed, unemployed, vacancies: Math.max(0, totalJobs - employed), unemploymentRate: workforce === 0 ? 0 : unemployed / workforce };
    return { snapshot, filledByFirm: Object.freeze(filledByFirm) };
  }
  /** Workers of each skill a clearing would leave idle, without changing the displayed clearing.
   * Both counts are worker-tier, so idle is never negative and employed + idle == supply. */
  idleBySkill(firms: readonly Firm[], population: number, inputs: { accessibility: number; utilityRatio: number }): Readonly<SkillCounts> {
    const last = this.last;
    const byFirm = this.lastByFirm;
    this.allocateDetailed(firms, population, inputs);
    const cleared = this.last!;
    this.last = last;
    this.lastByFirm = byFirm;
    return Object.freeze({ low: cleared.supply.low - cleared.employed.low, mid: cleared.supply.mid - cleared.employed.mid, high: cleared.supply.high - cleared.employed.high });
  }
  /** Latest clearing, for display. Derived: recomputed every production cycle, never saved. */
  latest(): SkilledLaborSnapshot | null { return this.last; }
  firmView(firmId: string): FirmLaborView | undefined { return this.lastByFirm.get(firmId); }
  /** Derived views for the transaction checkpoint: a failed tick must restore
   * the clearing as it stood before the tick, not the failed tick's clearing.
   * Never persisted in a save. */
  snapshotDerived(): SkilledLaborDerivedSnapshot {
    return Object.freeze({
      latest: this.last ? Object.freeze({ ...this.last, supply: { ...this.last.supply }, jobs: { ...this.last.jobs }, employed: { ...this.last.employed }, filled: { ...this.last.filled }, skillShortageVacancies: { ...this.last.skillShortageVacancies }, byOccupation: { ...this.last.byOccupation } }) : null,
      byFirm: Object.freeze([...this.lastByFirm.entries()].sort(([a], [b]) => a.localeCompare(b)).map(([firmId, view]) => Object.freeze({ firmId, jobs: Object.freeze({ ...view.jobs }), filled: Object.freeze({ ...view.filled }), overqualified: view.overqualified, averageCommuteCells: view.averageCommuteCells, occupation: view.occupation }))),
    });
  }
  restoreDerived(snapshot: SkilledLaborDerivedSnapshot): void {
    const last = snapshot.latest ? Object.freeze({ ...snapshot.latest, supply: { ...snapshot.latest.supply }, jobs: { ...snapshot.latest.jobs }, employed: { ...snapshot.latest.employed }, filled: { ...snapshot.latest.filled }, skillShortageVacancies: { ...snapshot.latest.skillShortageVacancies }, byOccupation: { ...snapshot.latest.byOccupation } }) : null;
    const byFirm = new Map(snapshot.byFirm.map((entry) => [entry.firmId, Object.freeze({ jobs: { ...entry.jobs }, filled: { ...entry.filled }, overqualified: entry.overqualified, averageCommuteCells: entry.averageCommuteCells, occupation: entry.occupation })]));
    this.last = last;
    this.lastByFirm = byFirm;
  }
}
