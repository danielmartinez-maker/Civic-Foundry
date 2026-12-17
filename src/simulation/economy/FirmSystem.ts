import type { Building } from '../buildings/BuildingSystem.ts';
import { ARCHETYPES, LIFECYCLE, type FirmArchetype } from '../../data/economy.ts';

export type FirmStatus = 'forming' | 'operating' | 'distressed' | 'closed';
export const FIRM_EXIT_REASON = Object.freeze({
  removed: "building removed",
  losses: "sustained negative operating health",
  insolvent: "insolvent: debt above credit limit",
});
export type EconomicFirmExit = Readonly<{
  reason: "losses" | "insolvent";
  tick: number;
  nextApplicationTick: number;
}>;
export type Firm = Readonly<{
  id: string;
  buildingId: string;
  zone: 'commercial' | 'industrial';
  archetype: FirmArchetype;
  status: FirmStatus;
  jobCapacity: number;
  filledJobs: number;
  vacancies: number;
  productivity: number;
  cashHealth: number;
  consecutiveLossCycles: number;
  consecutiveRecoveryCycles: number;
  formationTick: number;
  closureTick?: number;
  lastOperatingMargin: number;
  distressReason?: string;
}>;

type MutableFirm = { -readonly [K in keyof Firm]: Firm[K] };

/** The actual recorded business failure, not removal of its physical building. */
export function readEconomicFirmExit(
  firm: Firm,
  tick: number,
): EconomicFirmExit | undefined {
  const closedAt = firm.closureTick;
  if (
    firm.status !== "closed" ||
    closedAt === undefined ||
    !Number.isSafeInteger(closedAt) ||
    closedAt < 0 ||
    closedAt > tick
  )
    return undefined;
  const reason =
    firm.distressReason === FIRM_EXIT_REASON.losses
      ? "losses"
      : firm.distressReason === FIRM_EXIT_REASON.insolvent
        ? "insolvent"
        : undefined;
  if (!reason) return undefined;
  return {
    reason,
    tick: closedAt,
    nextApplicationTick: Math.min(
      Number.MAX_SAFE_INTEGER,
      closedAt + LIFECYCLE.relettingDelayTicks,
    ),
  };
}

/** A rebuilt structure can reuse the lot-derived building ID but not its occupancy history. */
export function isFirmPremises(firm: Firm, building: Building): boolean {
  return building.id === firm.buildingId &&
    building.zone === firm.zone &&
    building.status === "occupied" &&
    building.completionTick <= firm.formationTick;
}

function stableNumber(text: string, seed: number): number {
  let h = (2166136261 ^ seed) >>> 0;
  for (let i = 0; i < text.length; i++) { h ^= text.charCodeAt(i); h = Math.imul(h, 16777619) >>> 0; }
  return h >>> 0;
}

export class FirmSystem {
  private readonly firms = new Map<string, MutableFirm>();
  private nextId = 1;
  readonly seed: number;
  constructor(seed: number) { this.seed = seed; }

  /** Returns pre-closure records so the scheduler can wind up the correct owners once. */
  syncEligibleBuildings(
    buildings: readonly Building[],
    tick: number,
    holdEconomicReletting = false,
  ): readonly Firm[] {
    const eligible = buildings
      .filter(
        (b) =>
          b.status === "occupied" &&
          (b.zone === "commercial" || b.zone === "industrial"),
      )
      .sort((a, b) => a.id.localeCompare(b.id));
    const eligibleById = new Map(eligible.map((b) => [b.id, b]));
    const occupied = new Set<string>();
    const held = new Set<string>();
    const removed: Firm[] = [];
    for (const firm of this.firms.values()) {
      if (firm.status === "closed") {
        const building = eligibleById.get(firm.buildingId);
        if (!holdEconomicReletting || !building || !isFirmPremises(firm, building)) continue;
        const exit = readEconomicFirmExit(firm, tick);
        if (exit && tick < exit.nextApplicationTick) held.add(firm.buildingId);
      } else if (eligibleById.has(firm.buildingId)) {
        occupied.add(firm.buildingId);
      } else {
        removed.push({ ...firm });
        this.update(firm.id, {
          status: "closed",
          closureTick: tick,
          filledJobs: 0,
          vacancies: 0,
          distressReason: FIRM_EXIT_REASON.removed,
        });
      }
    }
    for (const building of eligible) {
      if (occupied.has(building.id) || held.has(building.id)) continue;
      occupied.add(building.id);
      const zone = building.zone as "commercial" | "industrial";
      const choices: FirmArchetype[] =
        zone === "commercial"
          ? ["retail_local", "wholesale_logistics"]
          : ["light_manufacturing", "assembly_manufacturing"];
      const archetype =
        choices[stableNumber(building.id, this.seed) % choices.length]!;
      const definition = ARCHETYPES[archetype];
      if (this.nextId >= Number.MAX_SAFE_INTEGER) throw new Error('firm ID space exhausted');
      const id = `firm:${this.nextId++}`;
      this.firms.set(id, {
        id,
        buildingId: building.id,
        zone,
        archetype,
        status: "forming",
        jobCapacity: definition.jobCapacity,
        filledJobs: 0,
        vacancies: 0,
        productivity: definition.baseProductivity,
        cashHealth: LIFECYCLE.initialCashHealth,
        consecutiveLossCycles: 0,
        consecutiveRecoveryCycles: 0,
        formationTick: tick,
        lastOperatingMargin: 0,
      });
    }
    return removed.sort((a, b) => a.id.localeCompare(b.id));
  }

  list(): Firm[] { return [...this.firms.values()].map((f) => ({ ...f })).sort((a, b) => a.id.localeCompare(b.id)); }
  get(id: string): Firm | undefined { const f = this.firms.get(id); return f ? { ...f } : undefined; }
  getByBuildingId(buildingId: string): Firm | undefined { const f = [...this.firms.values()].find((x) => x.buildingId === buildingId && x.status !== 'closed'); return f ? { ...f } : undefined; }
  update(id: string, patch: Partial<Omit<Firm, 'id' | 'buildingId' | 'zone' | 'archetype'>>): void { const f = this.firms.get(id); if (f) { Object.assign(f, patch); if (patch.status === 'operating') delete f.distressReason; } }
  snapshotState(): { firms: Firm[]; nextId: number; seed: number } { return { firms: this.list(), nextId: this.nextId, seed: this.seed }; }
  restoreState(state: { firms: readonly Firm[]; nextId: number }): void {
    if (!Number.isSafeInteger(state.nextId) || state.nextId < 1) throw new Error('invalid firm ID counter');
    const ids = new Set<string>();
    for (const f of state.firms) {
      if (ids.has(f.id)) throw new Error('duplicate firm ID');
      ids.add(f.id);
      const match = /^firm:([1-9]\d*)$/.exec(f.id);
      if (match && (!Number.isSafeInteger(Number(match[1])) || Number(match[1]) >= state.nextId)) throw new Error('invalid firm ID counter');
    }
    this.firms.clear(); for (const f of state.firms) this.firms.set(f.id, { ...f }); this.nextId = state.nextId;
  }
}
