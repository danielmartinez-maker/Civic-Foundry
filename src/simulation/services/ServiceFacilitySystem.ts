import type { TerrainGrid } from '../../world/terrain/TerrainGrid.ts';
import type { RoadSystem } from '../../world/roads/RoadSystem.ts';
import type { TreasurySystem } from '../treasury/TreasurySystem.ts';
import {
  SERVICE_DEFINITIONS,
  type ServiceDepartment,
  type ServiceFacilityType,
} from '../../data/services.ts';

export type ServiceFacility = Readonly<{
  id: string;
  type: ServiceFacilityType;
  department: ServiceDepartment;
  x: number;
  y: number;
}>;

export type DepartmentFunding = Record<ServiceDepartment, number>;
export type DepartmentCosts = Record<ServiceDepartment, number>;

const DEPARTMENTS: readonly ServiceDepartment[] = ['fire', 'police', 'healthcare', 'education', 'garbage'];
const CARDINAL = [[0, -1], [1, 0], [0, 1], [-1, 0]] as const;

/**
 * Optional institutional model (4R). When installed, facility outputs come from
 * real staffing, condition and fleet state instead of the legacy funding formula.
 */
export type FacilityOperationsModel = Readonly<{
  effectiveStaffing(facility: ServiceFacility): number;
  effectiveCapacity(facility: ServiceFacility): number;
  activeVehicleCount(facility: ServiceFacility): number;
  departmentEffectiveness(department: ServiceDepartment): number | null;
}>;

export class ServiceFacilitySystem {
  private operations: FacilityOperationsModel | null = null;
  private readonly terrain: TerrainGrid;
  private readonly roads: RoadSystem;
  private readonly externallyOccupied: (x: number, y: number) => boolean;
  private readonly facilities: ServiceFacility[] = [];
  private readonly funding: DepartmentFunding = { fire: 100, police: 100, healthcare: 100, education: 100, garbage: 100 };
  private nextId = 1;
  private fiscalPaymentRatio = 1;
  private facilityRevision = 0;

  constructor(terrain: TerrainGrid, roads: RoadSystem, externallyOccupied: (x: number, y: number) => boolean = () => false) {
    this.terrain = terrain;
    this.roads = roads;
    this.externallyOccupied = externallyOccupied;
  }

  placeFacility(type: ServiceFacilityType, x: number, y: number, treasury: TreasurySystem): { ok: boolean; cost: number; reason?: string } {
    const definition = SERVICE_DEFINITIONS[type];
    const cost = definition.constructionCost;
    if (!this.terrain.isBuildable(x, y)) return { ok: false, cost, reason: 'unbuildable terrain' };
    if (this.roads.has(x, y)) return { ok: false, cost, reason: 'road occupies cell' };
    if (this.externallyOccupied(x, y) || this.facilities.some((facility) => facility.x === x && facility.y === y)) {
      return { ok: false, cost, reason: 'cell occupied' };
    }
    if (!CARDINAL.some(([dx, dy]) => this.roads.has(x + dx, y + dy))) return { ok: false, cost, reason: 'road access required' };
    if (!treasury.tryDebit(cost, `Build ${definition.label}`)) return { ok: false, cost, reason: 'insufficient funds' };
    this.facilities.push({ id: `service:${this.nextId++}`, type, department: definition.department, x, y });
    this.facilityRevision++;
    return { ok: true, cost };
  }

  listFacilities(): ServiceFacility[] {
    return this.facilities.map((facility) => ({ ...facility })).sort((a, b) => a.id.localeCompare(b.id));
  }

  getFacility(id: string): ServiceFacility | undefined {
    const facility = this.facilities.find((item) => item.id === id);
    return facility ? { ...facility } : undefined;
  }

  getAt(x: number, y: number): ServiceFacility | undefined {
    const facility = this.facilities.find((item) => item.x === x && item.y === y);
    return facility ? { ...facility } : undefined;
  }

  setFunding(department: ServiceDepartment, percent: number): number {
    const finite = Number.isFinite(percent) ? percent : 100;
    this.funding[department] = Math.max(50, Math.min(150, finite));
    return this.funding[department];
  }

  getFunding(department: ServiceDepartment): number {
    return this.funding[department];
  }

  fundingSnapshot(): DepartmentFunding {
    return { ...this.funding };
  }

  setOperationsModel(model: FacilityOperationsModel | null): void {
    this.operations = model;
  }

  fundingEffectiveness(department: ServiceDepartment): number {
    const operational = this.operations?.departmentEffectiveness(department);
    if (operational !== undefined && operational !== null) return operational;
    return this.legacyFundingEffectiveness(department);
  }

  /** The legacy (V7) funding-only effectiveness, before 4R institutions. */
  legacyFundingEffectiveness(department: ServiceDepartment): number {
    const ratio = this.funding[department] / 100;
    const funding = Math.max(0.5, Math.min(1.25, 0.35 + 0.65 * ratio));
    return Math.max(0.35, funding * this.fiscalPaymentRatio);
  }

  effectiveStaffing(facilityId: string): number {
    const facility = this.requireFacility(facilityId);
    if (this.operations) return this.operations.effectiveStaffing(facility);
    const definition = SERVICE_DEFINITIONS[facility.type];
    return definition.staffingRequired * this.fundingEffectiveness(facility.department);
  }

  effectiveCapacity(facilityId: string): number {
    const facility = this.requireFacility(facilityId);
    if (this.operations) return this.operations.effectiveCapacity(facility);
    const definition = SERVICE_DEFINITIONS[facility.type];
    return definition.baseCapacity * this.fundingEffectiveness(facility.department);
  }

  activeVehicleCount(facilityId: string): number {
    const facility = this.requireFacility(facilityId);
    const definition = SERVICE_DEFINITIONS[facility.type];
    if (definition.baseVehicleCount === 0) return 0;
    if (this.operations) return this.operations.activeVehicleCount(facility);
    return Math.max(0, Math.min(definition.baseVehicleCount, Math.floor(definition.baseVehicleCount * this.fundingEffectiveness(facility.department) + 1e-9)));
  }


  setFiscalPaymentRatio(ratio: number): number {
    this.fiscalPaymentRatio = Math.max(0, Math.min(1, Number.isFinite(ratio) ? ratio : 1));
    return this.fiscalPaymentRatio;
  }

  getFiscalPaymentRatio(): number {
    return this.fiscalPaymentRatio;
  }

  operatingCostByDepartment(): DepartmentCosts {
    const costs: DepartmentCosts = { fire: 0, police: 0, healthcare: 0, education: 0, garbage: 0 };
    for (const facility of this.facilities) {
      costs[facility.department] += SERVICE_DEFINITIONS[facility.type].monthlyOperatingCost * (this.funding[facility.department] / 100);
    }
    return costs;
  }

  totalOperatingCost(): number {
    return Object.values(this.operatingCostByDepartment()).reduce((sum, value) => sum + value, 0);
  }

  /** Bumped whenever the set of facilities changes (placement or restore). */
  get revision(): number {
    return this.facilityRevision;
  }

  getNextId(): number {
    return this.nextId;
  }

  restore(facilities: readonly ServiceFacility[], funding: Partial<DepartmentFunding>, nextId: number, fiscalPaymentRatio = 1): void {
    this.facilities.length = 0;
    this.facilities.push(...facilities.map((facility) => ({ ...facility })));
    this.facilityRevision++;
    for (const department of DEPARTMENTS) this.setFunding(department, funding[department] ?? 100);
    this.nextId = Math.max(1, Math.floor(nextId));
    this.setFiscalPaymentRatio(fiscalPaymentRatio);
  }

  private requireFacility(id: string): ServiceFacility {
    const facility = this.facilities.find((item) => item.id === id);
    if (!facility) throw new Error(`unknown service facility: ${id}`);
    return facility;
  }
}

// ---- 4R Civic Institutions: facility operations (folded here; the TypeScript file count is frozen).

/** One operating institution: real headcount, building condition and fleet condition. */
export type FacilityOperationsRecord = Readonly<{
  facilityId: string;
  /** Hired headcount (integer). Capacity cannot exist without it. */
  staff: number;
  /** Building and equipment condition, 0..100. */
  condition: number;
  /** Fleet condition, 0..100 (100 for facilities without vehicles). */
  fleetCondition: number;
}>;

export type CivicInstitutionsSnapshot = Readonly<{
  lastShiftTick: number;
  facilities: readonly FacilityOperationsRecord[];
}>;

export type CivicLaborPool = Readonly<{
  /** Unemployed residents the city could hire. */
  unemployedResidents: number;
}>;

export type FacilityOperationsView = Readonly<{
  facilityId: string;
  staff: number;
  staffingRequired: number;
  staffingRatio: number;
  condition: number;
  fleetCondition: number;
  vehiclesInService: number;
  fleetSize: number;
  effectiveCapacity: number;
  physicalCapacity: number;
  effectiveness: number;
  limitingFactor: "staff" | "condition" | "fleet" | "none";
}>;

/** Operations advance once per shift; staffing and condition move gradually. */
export const CIVIC_SHIFT_TICKS = 25;
const MAX_HIRES_PER_SHIFT = 3;
const MAX_STAFF_RATIO = 1.25;
/** Share of each facility's required staff it can always recruit from the region (commuters). */
const REGIONAL_RECRUITMENT_SHARE = 0.5;
const CONDITION_DECAY_PER_SHIFT = 0.6;
const FLEET_DECAY_PER_SHIFT = 0.8;
const MAINTENANCE_PER_SHIFT_AT_FULL_FUNDING = 0.75;
const FLEET_OUT_OF_SERVICE_CONDITION = 40;

function clamp(value: number, min: number, max: number): number {
  return Math.max(min, Math.min(max, value));
}

function round3(value: number): number {
  return Math.round(value * 1000) / 1000;
}

function openingRecord(facility: ServiceFacility): FacilityOperationsRecord {
  const definition = SERVICE_DEFINITIONS[facility.type];
  return Object.freeze({
    facilityId: facility.id,
    staff: Math.ceil(definition.staffingRequired * REGIONAL_RECRUITMENT_SHARE),
    condition: 100,
    fleetCondition: 100,
  });
}

export class CivicInstitutionSystem implements FacilityOperationsModel {
  private readonly records = new Map<string, FacilityOperationsRecord>();
  private lastShiftTick = -1;
  private readonly facilities: ServiceFacilitySystem;
  /** Derived views are pure functions of the records; dispatch reads them per job, so cache them. */
  private readonly viewCache = new Map<string, FacilityOperationsView>();
  private readonly departmentCache = new Map<ServiceDepartment, number | null>();
  private cacheRevision = -1;

  constructor(facilities: ServiceFacilitySystem) {
    this.facilities = facilities;
  }

  /** Total civic headcount; civic employees are drawn from the same labor pool as firms. */
  totalStaff(): number {
    let total = 0;
    for (const record of this.records.values()) total += record.staff;
    return total;
  }

  record(facilityId: string): FacilityOperationsRecord | undefined {
    return this.records.get(facilityId);
  }

  /**
   * Keeps one record per placed facility. A newly opened facility starts in a new
   * building with its opening crew (the regional recruitment share of required
   * staff); the rest are hired over the following shifts.
   */
  syncFacilities(): void {
    const live = new Set<string>();
    for (const facility of this.facilities.listFacilities()) {
      live.add(facility.id);
      if (!this.records.has(facility.id)) this.records.set(facility.id, openingRecord(facility));
    }
    for (const id of [...this.records.keys()]) if (!live.has(id)) this.records.delete(id);
    this.invalidate();
  }

  private invalidate(): void {
    this.viewCache.clear();
    this.departmentCache.clear();
    this.cacheRevision = this.facilities.revision;
  }

  private ensureFreshCache(): void {
    if (this.cacheRevision !== this.facilities.revision) this.invalidate();
  }

  /** Migration from pre-4R saves: every placed facility keeps working at full required staff. */
  seedFullyStaffed(): void {
    this.syncFacilities();
    for (const facility of this.facilities.listFacilities()) {
      const definition = SERVICE_DEFINITIONS[facility.type];
      this.records.set(
        facility.id,
        Object.freeze({ facilityId: facility.id, staff: definition.staffingRequired, condition: 100, fleetCondition: 100 }),
      );
    }
    this.invalidate();
  }

  /**
   * One shift: recruit toward the funded staffing target (limited by unemployed
   * residents plus a regional commuter allowance), let attrition shed staff above
   * target, wear the building and fleet, and spend maintenance in proportion to
   * department funding and the city's ability to pay.
   */
  advance(tick: number, labor: CivicLaborPool): boolean {
    if (this.lastShiftTick >= 0 && tick - this.lastShiftTick < CIVIC_SHIFT_TICKS) return false;
    this.syncFacilities();
    this.lastShiftTick = tick;
    let residentPool = Math.max(0, Math.floor(labor.unemployedResidents) - this.totalStaff());
    for (const facility of this.facilities.listFacilities()) {
      const current = this.records.get(facility.id)!;
      const definition = SERVICE_DEFINITIONS[facility.type];
      const funding = this.facilities.getFunding(facility.department) / 100;
      const paying = this.facilities.getFiscalPaymentRatio();
      const target = Math.round(clamp(definition.staffingRequired * funding * paying, 0, definition.staffingRequired * MAX_STAFF_RATIO));
      let staff = current.staff;
      if (staff < target) {
        const regionalRoom = Math.max(0, Math.ceil(definition.staffingRequired * REGIONAL_RECRUITMENT_SHARE) - staff);
        const hires = Math.min(MAX_HIRES_PER_SHIFT, target - staff, residentPool + regionalRoom);
        const fromResidents = Math.min(residentPool, Math.max(0, hires - regionalRoom));
        residentPool -= fromResidents;
        staff += Math.max(0, hires);
      } else if (staff > target) {
        staff -= 1;
      }
      const maintenance = MAINTENANCE_PER_SHIFT_AT_FULL_FUNDING * funding * paying;
      const condition = round3(clamp(current.condition - CONDITION_DECAY_PER_SHIFT + maintenance, 0, 100));
      const fleetCondition = definition.baseVehicleCount > 0
        ? round3(clamp(current.fleetCondition - FLEET_DECAY_PER_SHIFT + maintenance, 0, 100))
        : 100;
      this.records.set(facility.id, Object.freeze({ facilityId: facility.id, staff, condition, fleetCondition }));
    }
    this.invalidate();
    return true;
  }

  view(facility: ServiceFacility): FacilityOperationsView {
    this.ensureFreshCache();
    const cached = this.viewCache.get(facility.id);
    if (cached) return cached;
    const computed = this.computeView(facility);
    // Facilities placed since the last shift run on their opening crew until the next shift syncs them.
    if (this.records.has(facility.id)) this.viewCache.set(facility.id, computed);
    return computed;
  }

  private computeView(facility: ServiceFacility): FacilityOperationsView {
    const definition = SERVICE_DEFINITIONS[facility.type];
    const record = this.records.get(facility.id) ?? openingRecord(facility);
    const staffingRatio = definition.staffingRequired > 0 ? clamp(record.staff / definition.staffingRequired, 0, MAX_STAFF_RATIO) : 1;
    const conditionFactor = 0.5 + 0.5 * (record.condition / 100);
    const effectiveness = round3(staffingRatio * conditionFactor);
    const fleetSize = definition.baseVehicleCount;
    let vehiclesInService = 0;
    if (fleetSize > 0) {
      // Each vehicle needs a crew; the remainder of the staff runs the building.
      const crew = Math.max(1, Math.floor(definition.staffingRequired / (fleetSize + 1)));
      const crewed = Math.floor(record.staff / crew);
      const outOfService = record.fleetCondition < FLEET_OUT_OF_SERVICE_CONDITION ? Math.ceil(fleetSize / 2) : 0;
      vehiclesInService = clamp(Math.min(fleetSize - outOfService, crewed), 0, fleetSize);
    }
    const limits: Array<[FacilityOperationsView["limitingFactor"], number]> = [
      ["staff", staffingRatio],
      ["condition", conditionFactor],
      ["fleet", fleetSize > 0 ? vehiclesInService / fleetSize : 1],
    ];
    const worst = limits.reduce((a, b) => (b[1] < a[1] ? b : a));
    return Object.freeze({
      facilityId: facility.id,
      staff: record.staff,
      staffingRequired: definition.staffingRequired,
      staffingRatio: round3(staffingRatio),
      condition: record.condition,
      fleetCondition: record.fleetCondition,
      vehiclesInService,
      fleetSize,
      physicalCapacity: definition.baseCapacity,
      effectiveCapacity: round3(definition.baseCapacity * effectiveness),
      effectiveness,
      limitingFactor: worst[1] >= 0.999 ? "none" : worst[0],
    });
  }

  effectiveStaffing(facility: ServiceFacility): number {
    return this.records.get(facility.id)?.staff ?? 0;
  }

  effectiveCapacity(facility: ServiceFacility): number {
    return this.view(facility).effectiveCapacity;
  }

  activeVehicleCount(facility: ServiceFacility): number {
    return this.view(facility).vehiclesInService;
  }

  /** Department-wide operating effectiveness (drives dispatch turnaround); null without facilities. */
  departmentEffectiveness(department: ServiceDepartment): number | null {
    this.ensureFreshCache();
    if (this.departmentCache.has(department)) return this.departmentCache.get(department)!;
    const value = this.computeDepartmentEffectiveness(department);
    this.departmentCache.set(department, value);
    return value;
  }

  private computeDepartmentEffectiveness(department: ServiceDepartment): number | null {
    const views = this.facilities
      .listFacilities()
      .filter((facility) => facility.department === department)
      .map((facility) => this.view(facility).effectiveness);
    if (views.length === 0) return null;
    return clamp(views.reduce((sum, value) => sum + value, 0) / views.length, 0.35, MAX_STAFF_RATIO);
  }

  snapshot(): CivicInstitutionsSnapshot {
    this.syncFacilities();
    return Object.freeze({
      lastShiftTick: this.lastShiftTick,
      facilities: Object.freeze([...this.records.values()].sort((a, b) => a.facilityId.localeCompare(b.facilityId))),
    });
  }

  restore(snapshot: CivicInstitutionsSnapshot): void {
    if (!Number.isInteger(snapshot.lastShiftTick) || snapshot.lastShiftTick < -1)
      throw new Error("civic institutions lastShiftTick must be an integer >= -1");
    const known = new Set(this.facilities.listFacilities().map((facility) => facility.id));
    const next = new Map<string, FacilityOperationsRecord>();
    for (const record of snapshot.facilities) {
      if (!known.has(record.facilityId)) throw new Error(`civic institution references unknown facility: ${record.facilityId}`);
      if (next.has(record.facilityId)) throw new Error(`duplicate civic institution record: ${record.facilityId}`);
      if (!Number.isSafeInteger(record.staff) || record.staff < 0) throw new Error("civic staff must be a non-negative integer");
      for (const [label, value] of [["condition", record.condition], ["fleetCondition", record.fleetCondition]] as const)
        if (!Number.isFinite(value) || value < 0 || value > 100) throw new Error(`civic ${label} must be within 0..100`);
      next.set(record.facilityId, Object.freeze({ ...record }));
    }
    this.records.clear();
    for (const [id, record] of next) this.records.set(id, record);
    this.lastShiftTick = snapshot.lastShiftTick;
    this.syncFacilities();
  }
}
