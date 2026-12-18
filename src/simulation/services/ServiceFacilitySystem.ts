import type { TerrainGrid } from "../../world/terrain/TerrainGrid.ts";
import type { RoadSystem } from "../../world/roads/RoadSystem.ts";
import type {
  ServiceJobStatus,
  ServiceJobType,
} from "./ServiceDispatchSystem.ts";
import type { TreasurySystem } from "../treasury/TreasurySystem.ts";
import {
  SERVICE_DEFINITIONS,
  type ServiceDepartment,
  type ServiceFacilityType,
  type ServiceVehicleType,
} from "../../data/services.ts";

export type ServiceFacility = Readonly<{
  id: string;
  type: ServiceFacilityType;
  department: ServiceDepartment;
  x: number;
  y: number;
}>;

export type DepartmentFunding = Record<ServiceDepartment, number>;
export type DepartmentCosts = Record<ServiceDepartment, number>;

const DEPARTMENTS: readonly ServiceDepartment[] = [
  "fire",
  "police",
  "healthcare",
  "education",
  "garbage",
];
const CARDINAL = [
  [0, -1],
  [1, 0],
  [0, 1],
  [-1, 0],
] as const;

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
  private readonly funding: DepartmentFunding = {
    fire: 100,
    police: 100,
    healthcare: 100,
    education: 100,
    garbage: 100,
  };
  private nextId = 1;
  private fiscalPaymentRatio = 1;
  private facilityRevision = 0;

  constructor(
    terrain: TerrainGrid,
    roads: RoadSystem,
    externallyOccupied: (x: number, y: number) => boolean = () => false,
  ) {
    this.terrain = terrain;
    this.roads = roads;
    this.externallyOccupied = externallyOccupied;
  }

  placeFacility(
    type: ServiceFacilityType,
    x: number,
    y: number,
    treasury: TreasurySystem,
  ): { ok: boolean; cost: number; reason?: string } {
    const definition = SERVICE_DEFINITIONS[type];
    const cost = definition.constructionCost;
    if (this.nextId >= Number.MAX_SAFE_INTEGER)
      return { ok: false, cost, reason: "service facility ID space exhausted" };
    if (!this.terrain.isBuildable(x, y))
      return { ok: false, cost, reason: "unbuildable terrain" };
    if (this.roads.has(x, y))
      return { ok: false, cost, reason: "road occupies cell" };
    if (
      this.externallyOccupied(x, y) ||
      this.facilities.some((facility) => facility.x === x && facility.y === y)
    ) {
      return { ok: false, cost, reason: "cell occupied" };
    }
    if (!CARDINAL.some(([dx, dy]) => this.roads.has(x + dx, y + dy)))
      return { ok: false, cost, reason: "road access required" };
    if (!treasury.tryDebit(cost, `Build ${definition.label}`))
      return { ok: false, cost, reason: "insufficient funds" };
    this.facilities.push({
      id: `service:${this.nextId++}`,
      type,
      department: definition.department,
      x,
      y,
    });
    this.facilityRevision++;
    return { ok: true, cost };
  }

  /** Facility ownership mutation; the live command validates waste and references first. */
  removeLandfill(id: string): boolean {
    const index = this.facilities.findIndex(
      (site) => site.id === id && site.type === "landfill",
    );
    if (index < 0) return false;
    this.facilities.splice(index, 1);
    this.facilityRevision++;
    return true;
  }

  listFacilities(): ServiceFacility[] {
    return this.facilities
      .map((facility) => ({ ...facility }))
      .sort((a, b) => a.id.localeCompare(b.id));
  }

  getFacility(id: string): ServiceFacility | undefined {
    const facility = this.facilities.find((item) => item.id === id);
    return facility ? { ...facility } : undefined;
  }

  getAt(x: number, y: number): ServiceFacility | undefined {
    const facility = this.facilities.find(
      (item) => item.x === x && item.y === y,
    );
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
    return (
      definition.staffingRequired *
      this.fundingEffectiveness(facility.department)
    );
  }

  effectiveCapacity(facilityId: string): number {
    const facility = this.requireFacility(facilityId);
    if (this.operations) return this.operations.effectiveCapacity(facility);
    const definition = SERVICE_DEFINITIONS[facility.type];
    return (
      definition.baseCapacity * this.fundingEffectiveness(facility.department)
    );
  }

  activeVehicleCount(facilityId: string): number {
    const facility = this.requireFacility(facilityId);
    const definition = SERVICE_DEFINITIONS[facility.type];
    if (definition.baseVehicleCount === 0) return 0;
    if (this.operations) return this.operations.activeVehicleCount(facility);
    return Math.max(
      0,
      Math.min(
        definition.baseVehicleCount,
        Math.floor(
          definition.baseVehicleCount *
            this.fundingEffectiveness(facility.department) +
            1e-9,
        ),
      ),
    );
  }

  setFiscalPaymentRatio(ratio: number): number {
    this.fiscalPaymentRatio = Math.max(
      0,
      Math.min(1, Number.isFinite(ratio) ? ratio : 1),
    );
    return this.fiscalPaymentRatio;
  }

  getFiscalPaymentRatio(): number {
    return this.fiscalPaymentRatio;
  }

  operatingCostByDepartment(): DepartmentCosts {
    const costs: DepartmentCosts = {
      fire: 0,
      police: 0,
      healthcare: 0,
      education: 0,
      garbage: 0,
    };
    for (const facility of this.facilities) {
      costs[facility.department] +=
        SERVICE_DEFINITIONS[facility.type].monthlyOperatingCost *
        (this.funding[facility.department] / 100);
    }
    return costs;
  }

  totalOperatingCost(): number {
    return Object.values(this.operatingCostByDepartment()).reduce(
      (sum, value) => sum + value,
      0,
    );
  }

  /** Bumped whenever the set of facilities changes (placement or restore). */
  get revision(): number {
    return this.facilityRevision;
  }

  getNextId(): number {
    return this.nextId;
  }

  restore(
    facilities: readonly ServiceFacility[],
    funding: Partial<DepartmentFunding>,
    nextId: number,
    fiscalPaymentRatio = 1,
  ): void {
    if (!Number.isSafeInteger(nextId) || nextId < 1)
      throw new Error("invalid service facility ID counter");
    const ids = new Set<string>();
    for (const facility of facilities) {
      if (ids.has(facility.id))
        throw new Error("duplicate service facility ID");
      ids.add(facility.id);
      const match = /^service:([1-9]\d*)$/.exec(facility.id);
      if (
        match &&
        (!Number.isSafeInteger(Number(match[1])) || Number(match[1]) >= nextId)
      )
        throw new Error("invalid service facility ID counter");
    }
    this.facilities.length = 0;
    this.facilities.push(...facilities.map((facility) => ({ ...facility })));
    this.facilityRevision++;
    for (const department of DEPARTMENTS)
      this.setFunding(department, funding[department] ?? 100);
    this.nextId = nextId;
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

export type ServiceRenewalAsset = "building" | "fleet";

type ServiceRenewalImpact = Readonly<{
  effectiveCapacity: number;
  vehiclesInService: number;
  recoveryTicks: number;
}>;

/** Current condition, signed-off price and projected operating effects; no persisted quote state. */
export type ServiceRenewalAssessment = Readonly<{
  facilityId: string;
  asset: ServiceRenewalAsset;
  condition: number;
  threshold: number;
  eligible: boolean;
  cost: number;
  before: ServiceRenewalImpact;
  after: ServiceRenewalImpact;
}>;

/** Patients occupying staffed beds until their release tick (4R.2). */
export type HealthcareStay = Readonly<{
  facilityId: string;
  patients: number;
  releaseTick: number;
}>;
/** Patients waiting at intake for a free staffed bed, in arrival order. */
export type HealthcareWaiting = Readonly<{
  facilityId: string;
  patients: number;
  arrivedTick: number;
  stayTicks: number;
}>;

export type HealthcareIntakeSnapshot = Readonly<{
  stays: readonly HealthcareStay[];
  waiting: readonly HealthcareWaiting[];
  /** Patients admitted to a bed since the city began. */
  admitted: number;
  /** Patients who gave up after waiting the maximum intake time. */
  turnedAway: number;
  /** Moving average of intake wait, in ticks. */
  recentWaitTicks: number;
}>;

/** One waste facility's logistics state (4R.5). */
export type WasteFacilityRecord = Readonly<{
  facilityId: string;
  /** Waste unloaded by trucks or transfer hauls, waiting to be processed here. */
  intake: number;
  /** Recycling residue waiting to be hauled to a landfill. */
  residue: number;
  /** Landfill volume already filled (waste depots only). */
  landfillUsed: number;
}>;

export type WasteLogisticsSnapshot = Readonly<{
  facilities: readonly WasteFacilityRecord[];
  recycled: number;
  landfilled: number;
}>;

export type WasteFacilityView = Readonly<{
  intake: number;
  residue: number;
  landfillUsed: number;
  landfillVolume: number;
  recycles: boolean;
}>;

export type LandfillClosureBlocker =
  "queued-waste" | "deposited-waste" | "replacement-headroom";

export type LandfillClosureReadiness = Readonly<{
  facilityId: string;
  x: number;
  y: number;
  queued: number;
  deposited: number;
  capacity: number;
  alternateHeadroom: number;
  blockers: readonly LandfillClosureBlocker[];
}>;

export type CivicInstitutionsSnapshot = Readonly<{
  lastShiftTick: number;
  facilities: readonly FacilityOperationsRecord[];
  /** Absent in V11 saves written before healthcare intake; treated as empty. */
  healthcare?: HealthcareIntakeSnapshot;
  /** Absent in V11 saves written before waste logistics; treated as empty. */
  waste?: WasteLogisticsSnapshot;
}>;

/** One service vehicle's assignment, as seen by the civic-institutions invariant. */
export type CivicInstitutionVehicleAssignment = Readonly<{
  id: string;
  facilityId: string;
  currentJobId: string | null;
}>;

/** One service job's assignment, as seen by the civic-institutions invariant. */
export type CivicInstitutionJobAssignment = Readonly<{
  id: string;
  status: ServiceJobStatus;
  assignedVehicleId?: string;
  assignedFacilityId?: string;
}>;

/** Pupils enrolled at one school in the last education evaluation. */
export type CivicSchoolEnrollment = Readonly<{
  facilityId: string;
  enrolled: number;
}>;

/**
 * Everything the civic-institutions invariant checks, assembled from the owning
 * systems' snapshot/read APIs (facilities, institution snapshot and views,
 * vehicles, jobs, school enrollment).
 */
export type CivicInstitutionsConsistencyInput = Readonly<{
  facilities: readonly ServiceFacility[];
  institutions: CivicInstitutionsSnapshot;
  views: readonly FacilityOperationsView[];
  vehicles: readonly CivicInstitutionVehicleAssignment[];
  jobs: readonly CivicInstitutionJobAssignment[];
  schoolEnrollment: readonly CivicSchoolEnrollment[];
}>;

export type CivicLaborPool = Readonly<{
  /** Unemployed residents the city could hire. */
  unemployedResidents: number;
  /** Residents who generate walk-in patients; omitted means none. */
  residents?: number;
}>;

export type HealthcareIntakeView = Readonly<{
  beds: number;
  occupiedBeds: number;
  waitingPatients: number;
}>;

export type FacilityOperationsView = Readonly<{
  facilityId: string;
  staff: number;
  residentStaff: number;
  regionalStaff: number;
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
  /** Schools only: classrooms in the building and teachers to staff them (0 elsewhere). */
  classrooms: number;
  teachers: number;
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
const BUILDING_OVERHAUL_THRESHOLD = 80;
const FLEET_REPLACEMENT_THRESHOLD = 70;
/** One-time purchase price per existing fleet slot, in whole city dollars. */
const FLEET_UNIT_REPLACEMENT_COST: Readonly<
  Record<ServiceVehicleType, number>
> = Object.freeze({
  fire_engine: 5_000,
  patrol_car: 3_000,
  ambulance: 5_500,
  garbage_truck: 4_200,
});

/** Round the single quote to cents, without introducing a second municipal ledger. */
function buildingOverhaulCost(
  constructionCost: number,
  condition: number,
): number {
  // Restoring a fully worn shell costs half as much as a new building.
  // Multiplying by the missing percentage (and by 100 cents per dollar) cancels the percent divisor.
  return Math.round(constructionCost * 0.5 * (100 - condition)) / 100;
}

/** Schools: a classroom is designed for 24 pupils and can be crowded up to 32. */
export const DESIGN_CLASS_SIZE = 24;
export const MAX_CLASS_SIZE = 32;
/** 4R.4 time on scene at average severity and full strength, by call type. */
const SCENE_SERVICE_BASE_TICKS: Readonly<Record<ServiceJobType, number>> =
  Object.freeze({
    fire_response: 16,
    police_response: 10,
    medical_response: 12,
    garbage_collection: 10,
  });
/** Waste logistics (4R.5). */
export const LANDFILL_VOLUME = 150_000;
const RECYCLING_RECOVERY_SHARE = 0.6;
/** Haul capacity per source per tick for residue and overflow transfers. */
const TRANSFER_HAUL_PER_TICK = 6;
/** Healthcare intake. */
const WALK_INS_PER_RESIDENT_PER_SHIFT = 0.003;
const WALK_IN_STAY_TICKS = 50;
const AMBULANCE_STAY_BASE_TICKS = 100;
const AMBULANCE_STAY_SEVERITY_TICKS = 200;
export const MAX_INTAKE_WAIT_TICKS = 240;
const INTAKE_WAIT_SMOOTHING = 0.1;
/** Waits at or above this many ticks halve the healthcare outcome score. */
const INTAKE_WAIT_OUTCOME_TICKS = 120;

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
  private residentStaff = new Map<string, number>();
  private lastShiftTick = -1;
  private readonly facilities: ServiceFacilitySystem;
  /** Derived views are pure functions of the records; dispatch reads them per job, so cache them. */
  private readonly viewCache = new Map<string, FacilityOperationsView>();
  private readonly departmentCache = new Map<
    ServiceDepartment,
    number | null
  >();
  private cacheRevision = -1;
  private syncedFacilityRevision = -1;
  private stays: HealthcareStay[] = [];
  private waiting: HealthcareWaiting[] = [];
  private admitted = 0;
  private turnedAway = 0;
  private recentWaitTicks = 0;
  private wasteRecords = new Map<
    string,
    { intake: number; residue: number; landfillUsed: number }
  >();
  private recycled = 0;
  private landfilled = 0;

  constructor(facilities: ServiceFacilitySystem) {
    this.facilities = facilities;
  }

  /** Total civic headcount; civic employees are drawn from the same labor pool as firms. */
  totalStaff(): number {
    let total = 0;
    for (const record of this.records.values()) total += record.staff;
    return total;
  }

  /** Resident employees are tracked separately so legacy institution snapshots remain unchanged. */
  residentStaffTotal(): number {
    if (this.syncedFacilityRevision !== this.facilities.revision)
      this.syncFacilities();
    let total = 0;
    for (const count of this.residentStaff.values()) total += count;
    return total;
  }

  residentStaffSnapshot(): readonly Readonly<{
    facilityId: string;
    residents: number;
  }>[] {
    this.syncFacilities();
    return Object.freeze(
      [...this.residentStaff.entries()]
        .sort(([a], [b]) => a.localeCompare(b))
        .map(([facilityId, residents]) =>
          Object.freeze({ facilityId, residents }),
        ),
    );
  }

  restoreResidentStaff(input: unknown): void {
    if (!Array.isArray(input))
      throw new Error("invalid civic resident staffing");
    this.syncFacilities();
    const next = new Map<string, number>();
    for (const value of input as readonly unknown[]) {
      if (value === null || typeof value !== "object" || Array.isArray(value))
        throw new Error("invalid civic resident staffing");
      const row = value as Record<string, unknown>;
      if (
        typeof row.facilityId !== "string" ||
        typeof row.residents !== "number"
      )
        throw new Error("invalid civic resident staffing");
      const record = this.records.get(row.facilityId);
      if (
        !record ||
        next.has(row.facilityId) ||
        !Number.isSafeInteger(row.residents) ||
        row.residents < 0 ||
        row.residents > record.staff
      )
        throw new Error("invalid civic resident staffing");
      next.set(row.facilityId, row.residents);
    }
    if (next.size !== this.records.size)
      throw new Error("incomplete civic resident staffing");
    this.residentStaff = next;
    this.invalidate();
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
    let changed = false;
    for (const facility of this.facilities.listFacilities()) {
      live.add(facility.id);
      if (!this.records.has(facility.id)) {
        this.records.set(facility.id, openingRecord(facility));
        this.residentStaff.set(facility.id, 0);
        changed = true;
      }
    }
    for (const id of [...this.records.keys()])
      if (!live.has(id)) {
        this.records.delete(id);
        this.residentStaff.delete(id);
        changed = true;
      }
    if (this.stays.some((stay) => !live.has(stay.facilityId)))
      this.stays = this.stays.filter((stay) => live.has(stay.facilityId));
    if (this.waiting.some((group) => !live.has(group.facilityId)))
      this.waiting = this.waiting.filter((group) => live.has(group.facilityId));
    for (const id of [...this.wasteRecords.keys()])
      if (!live.has(id)) this.wasteRecords.delete(id);
    this.syncedFacilityRevision = this.facilities.revision;
    if (changed) this.invalidate();
    else this.ensureFreshCache();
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
        Object.freeze({
          facilityId: facility.id,
          staff: definition.staffingRequired,
          condition: 100,
          fleetCondition: 100,
        }),
      );
    }
    this.invalidate();
  }

  /** Lay off excess resident employees in stable facility order if the resident workforce contracts. */
  reconcileResidentWorkforce(workforce: number): void {
    let total = 0;
    for (const count of this.residentStaff.values()) total += count;
    let excess = Math.max(0, total - workforce);
    if (excess === 0) return;
    for (const id of [...this.residentStaff.keys()].sort((a, b) =>
      b.localeCompare(a),
    )) {
      const current = this.residentStaff.get(id) ?? 0;
      const removed = Math.min(current, excess);
      if (removed === 0) continue;
      const record = this.records.get(id);
      if (!record)
        throw new Error("civic staffing references missing facility");
      this.residentStaff.set(id, current - removed);
      this.records.set(
        id,
        Object.freeze({ ...record, staff: record.staff - removed }),
      );
      excess -= removed;
      if (excess === 0) break;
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
    if (this.syncedFacilityRevision !== this.facilities.revision)
      this.syncFacilities();
    if (labor.residents !== undefined)
      this.reconcileResidentWorkforce(
        Math.floor(Math.max(0, labor.residents) * 0.5),
      );
    if (
      this.lastShiftTick >= 0 &&
      tick - this.lastShiftTick < CIVIC_SHIFT_TICKS
    )
      return false;
    this.syncFacilities();
    this.lastShiftTick = tick;
    let residentPool = Math.max(0, Math.floor(labor.unemployedResidents));
    if (labor.residents !== undefined) {
      const workforce = Math.floor(Math.max(0, labor.residents) * 0.5);
      residentPool = Math.min(
        residentPool,
        Math.max(0, workforce - this.residentStaffTotal()),
      );
    }
    for (const facility of this.facilities.listFacilities()) {
      const current = this.records.get(facility.id)!;
      const definition = SERVICE_DEFINITIONS[facility.type];
      const funding = this.facilities.getFunding(facility.department) / 100;
      const paying = this.facilities.getFiscalPaymentRatio();
      const target = Math.round(
        clamp(
          definition.staffingRequired * funding * paying,
          0,
          definition.staffingRequired * MAX_STAFF_RATIO,
        ),
      );
      let staff = current.staff;
      let residents = this.residentStaff.get(facility.id) ?? 0;
      if (staff < target) {
        const regionalRoom = Math.max(
          0,
          Math.ceil(definition.staffingRequired * REGIONAL_RECRUITMENT_SHARE) -
            (staff - residents),
        );
        const hires = Math.min(
          MAX_HIRES_PER_SHIFT,
          target - staff,
          residentPool + regionalRoom,
        );
        const fromResidents = Math.min(
          residentPool,
          Math.max(0, hires - regionalRoom),
        );
        residentPool -= fromResidents;
        residents += fromResidents;
        staff += Math.max(0, hires);
      } else if (staff > target) {
        staff -= 1;
        if (residents > 0) residents -= 1;
      }
      this.residentStaff.set(facility.id, residents);
      const maintenance =
        MAINTENANCE_PER_SHIFT_AT_FULL_FUNDING * funding * paying;
      const condition = round3(
        clamp(
          current.condition - CONDITION_DECAY_PER_SHIFT + maintenance,
          0,
          100,
        ),
      );
      const fleetCondition =
        definition.baseVehicleCount > 0
          ? round3(
              clamp(
                current.fleetCondition - FLEET_DECAY_PER_SHIFT + maintenance,
                0,
                100,
              ),
            )
          : 100;
      this.records.set(
        facility.id,
        Object.freeze({
          facilityId: facility.id,
          staff,
          condition,
          fleetCondition,
        }),
      );
    }
    this.invalidate();
    this.arriveWalkIns(tick, labor.residents ?? 0);
    return true;
  }

  view(facility: ServiceFacility): FacilityOperationsView {
    this.ensureFreshCache();
    const cached = this.viewCache.get(facility.id);
    if (cached) return cached;
    const computed = this.computeView(facility);
    // Facilities placed since the last shift run on their opening crew until the next shift syncs them.
    if (this.records.has(facility.id))
      this.viewCache.set(facility.id, computed);
    return computed;
  }

  /** Pure capital-maintenance assessment for a live facility and an actual asset. */
  assessRenewal(
    facilityId: string,
    asset: ServiceRenewalAsset,
  ): ServiceRenewalAssessment | null {
    const facility = this.facilities.getFacility(facilityId);
    if (!facility || (asset !== "building" && asset !== "fleet")) return null;
    const definition = SERVICE_DEFINITIONS[facility.type];
    if (asset === "fleet" && !definition.vehicleType) return null;
    const current = this.records.get(facilityId) ?? openingRecord(facility);
    const condition =
      asset === "building" ? current.condition : current.fleetCondition;
    const threshold =
      asset === "building"
        ? BUILDING_OVERHAUL_THRESHOLD
        : FLEET_REPLACEMENT_THRESHOLD;
    const eligible = condition <= threshold;
    const restored =
      asset === "building"
        ? { ...current, condition: 100 }
        : { ...current, fleetCondition: 100 };
    const impact = (record: FacilityOperationsRecord): ServiceRenewalImpact => {
      const view = this.computeView(facility, record);
      return Object.freeze({
        effectiveCapacity: view.effectiveCapacity,
        vehiclesInService: view.vehiclesInService,
        recoveryTicks: this.recoveryTicksForView(facility, view),
      });
    };
    const before = impact(current);
    const cost = eligible
      ? asset === "fleet" && definition.vehicleType
        ? definition.baseVehicleCount *
          FLEET_UNIT_REPLACEMENT_COST[definition.vehicleType]
        : buildingOverhaulCost(definition.constructionCost, condition)
      : 0;
    return Object.freeze({
      facilityId,
      asset,
      condition,
      threshold,
      eligible,
      cost,
      before,
      after: eligible ? impact(restored) : before,
    });
  }

  /** Apply an authorized purchase without resetting staffing, queues or the wear cadence. */
  renewAsset(facilityId: string, asset: ServiceRenewalAsset): void {
    const assessment = this.assessRenewal(facilityId, asset);
    const record = this.records.get(facilityId);
    if (!assessment?.eligible || !record)
      throw new Error("facility asset is not eligible for renewal");
    this.records.set(
      facilityId,
      Object.freeze(
        asset === "building"
          ? { ...record, condition: 100 }
          : { ...record, fleetCondition: 100 },
      ),
    );
    this.invalidate();
  }

  private computeView(
    facility: ServiceFacility,
    record = this.records.get(facility.id) ?? openingRecord(facility),
  ): FacilityOperationsView {
    const definition = SERVICE_DEFINITIONS[facility.type];
    const staffingRatio =
      definition.staffingRequired > 0
        ? clamp(record.staff / definition.staffingRequired, 0, MAX_STAFF_RATIO)
        : 1;
    const conditionFactor = 0.5 + 0.5 * (record.condition / 100);
    const effectiveness = round3(staffingRatio * conditionFactor);
    const fleetSize = definition.baseVehicleCount;
    let vehiclesInService = 0;
    if (fleetSize > 0) {
      // Each vehicle needs a crew; the remainder of the staff runs the building.
      const crew = Math.max(
        1,
        Math.floor(definition.staffingRequired / (fleetSize + 1)),
      );
      const crewed = Math.floor(record.staff / crew);
      const outOfService =
        record.fleetCondition < FLEET_OUT_OF_SERVICE_CONDITION
          ? Math.floor(fleetSize / 2)
          : 0;
      vehiclesInService = clamp(
        Math.min(fleetSize - outOfService, crewed),
        0,
        fleetSize,
      );
    }
    let classrooms = 0;
    let teachers = 0;
    let effectiveCapacity = definition.baseCapacity * effectiveness;
    if (definition.studentCapacity > 0) {
      // A classroom needs a teacher; seats are classrooms with teachers, crowded up to the maximum class size.
      classrooms = Math.ceil(definition.studentCapacity / DESIGN_CLASS_SIZE);
      teachers = Math.min(
        classrooms,
        Math.floor(
          (record.staff * classrooms) /
            Math.max(1, definition.staffingRequired) +
            1e-9,
        ),
      );
      effectiveCapacity = teachers * MAX_CLASS_SIZE * conditionFactor;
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
      residentStaff: this.residentStaff.get(facility.id) ?? 0,
      regionalStaff: record.staff - (this.residentStaff.get(facility.id) ?? 0),
      staffingRequired: definition.staffingRequired,
      staffingRatio: round3(staffingRatio),
      condition: record.condition,
      fleetCondition: record.fleetCondition,
      vehiclesInService,
      fleetSize,
      physicalCapacity: definition.baseCapacity,
      effectiveCapacity: round3(effectiveCapacity),
      effectiveness,
      limitingFactor: worst[1] >= 0.999 ? "none" : worst[0],
      classrooms,
      teachers,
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
    if (this.departmentCache.has(department))
      return this.departmentCache.get(department)!;
    const value = this.computeDepartmentEffectiveness(department);
    this.departmentCache.set(department, value);
    return value;
  }

  private computeDepartmentEffectiveness(
    department: ServiceDepartment,
  ): number | null {
    const views = this.facilities
      .listFacilities()
      .filter((facility) => facility.department === department)
      .map((facility) => this.view(facility).effectiveness);
    if (views.length === 0) return null;
    return clamp(
      views.reduce((sum, value) => sum + value, 0) / views.length,
      0.35,
      MAX_STAFF_RATIO,
    );
  }

  /**
   * Education quality for one school (4R.3): 1 at the design class size, falling
   * to 0.75 when every teacher has a full class of the maximum size.
   */
  schoolQuality(facility: ServiceFacility, enrolled: number): number {
    const view = this.view(facility);
    if (view.teachers <= 0 || enrolled <= 0) return 1;
    const classSize = enrolled / view.teachers;
    const crowding = clamp(
      (classSize - DESIGN_CLASS_SIZE) / (MAX_CLASS_SIZE - DESIGN_CLASS_SIZE),
      0,
      1,
    );
    return round3(1 - 0.25 * crowding);
  }

  /**
   * 4R.4 scene service: time on scene grows with incident severity and shrinks
   * with the crew's operating effectiveness (staffing and condition).
   */
  sceneServiceTicks(
    facility: ServiceFacility,
    jobType: ServiceJobType,
    severity: number,
  ): number {
    // Waste collection keeps its own loading and unloading model (4R.5).
    if (jobType === "garbage_collection")
      return SCENE_SERVICE_BASE_TICKS.garbage_collection;
    const crew = clamp(this.view(facility).effectiveness, 0.5, MAX_STAFF_RATIO);
    const base = SCENE_SERVICE_BASE_TICKS[jobType];
    const severityFactor = 0.6 + 0.8 * clamp(severity, 0, 1);
    return Math.max(3, Math.round((base * severityFactor) / crew));
  }

  /** 4R.4 resource recovery: restock, clean and refuel at base before the unit is available again. */
  recoveryTicks(facility: ServiceFacility): number {
    return this.recoveryTicksForView(facility, this.view(facility));
  }

  private recoveryTicksForView(
    facility: ServiceFacility,
    view: FacilityOperationsView,
  ): number {
    const definition = SERVICE_DEFINITIONS[facility.type];
    if (facility.department === "garbage") return 0;
    const crew = clamp(view.effectiveness, 0.5, MAX_STAFF_RATIO);
    const fleet = 0.5 + 0.5 * (view.fleetCondition / 100);
    return Math.round(definition.dispatchTurnaroundTicks / crew / fleet);
  }

  /** A truck unloads at its own depot or recycling center (4R.5). */
  deliverWaste(facilityId: string, cargo: number): boolean {
    const facility = this.facilities.getFacility(facilityId);
    if (!facility || facility.department !== "garbage" || !(cargo > 0))
      return false;
    this.wasteRecord(facilityId).intake += cargo;
    return true;
  }

  private wasteRecord(facilityId: string): {
    intake: number;
    residue: number;
    landfillUsed: number;
  } {
    let record = this.wasteRecords.get(facilityId);
    if (!record) {
      record = { intake: 0, residue: 0, landfillUsed: 0 };
      this.wasteRecords.set(facilityId, record);
    }
    return record;
  }

  /**
   * One tick of linked waste operations. Each facility processes its own intake at
   * its staffed rate: a depot fills its finite landfill, a recycling center
   * diverts 60% and leaves residue. Residue, and the intake of a full depot, are
   * hauled to the depot with the most room left. Returns the waste disposed of.
   */
  processWaste(): number {
    if (this.wasteRecords.size === 0) return 0;
    const facilities = this.facilities
      .listFacilities()
      .filter((facility) => facility.department === "garbage");
    let disposed = 0;
    for (const facility of facilities) {
      const record = this.wasteRecords.get(facility.id);
      if (!record || record.intake <= 0) continue;
      const definition = SERVICE_DEFINITIONS[facility.type];
      const rate =
        this.view(facility).effectiveCapacity * definition.processingEfficiency;
      if (facility.type === "recycling_center") {
        const take = Math.min(record.intake, rate);
        record.intake -= take;
        record.residue += take * (1 - RECYCLING_RECOVERY_SHARE);
        this.recycled += take * RECYCLING_RECOVERY_SHARE;
        disposed += take * RECYCLING_RECOVERY_SHARE;
      } else {
        const take = Math.min(
          record.intake,
          rate,
          LANDFILL_VOLUME - record.landfillUsed,
        );
        if (take <= 0) continue;
        record.intake -= take;
        record.landfillUsed += take;
        this.landfilled += take;
        disposed += take;
      }
    }
    for (const facility of facilities) {
      const record = this.wasteRecords.get(facility.id);
      if (!record) continue;
      const landfillFull =
        facility.type !== "recycling_center" &&
        record.landfillUsed >= LANDFILL_VOLUME;
      const outbound = record.residue + (landfillFull ? record.intake : 0);
      if (outbound <= 0) continue;
      const destination = this.depotWithMostRoom(facilities, facility.id);
      if (!destination) continue;
      let haul = Math.min(TRANSFER_HAUL_PER_TICK, outbound);
      const fromResidue = Math.min(haul, record.residue);
      record.residue -= fromResidue;
      haul -= fromResidue;
      record.intake -= haul;
      this.wasteRecord(destination).intake += fromResidue + haul;
    }
    return disposed;
  }

  private depotWithMostRoom(
    facilities: readonly ServiceFacility[],
    excludeId: string,
  ): string | null {
    let best: string | null = null;
    let bestRoom = 0;
    for (const facility of facilities) {
      if (facility.id === excludeId || facility.type === "recycling_center")
        continue;
      const record = this.wasteRecords.get(facility.id);
      const room =
        LANDFILL_VOLUME - (record?.landfillUsed ?? 0) - (record?.intake ?? 0);
      if (room > bestRoom) {
        best = facility.id;
        bestRoom = room;
      }
    }
    return best;
  }

  /** Waste unloaded or hauled but not yet disposed of. */
  queuedWaste(): number {
    let total = 0;
    for (const record of this.wasteRecords.values())
      total += record.intake + record.residue;
    return total;
  }

  wasteView(facility: ServiceFacility): WasteFacilityView {
    const record = this.wasteRecords.get(facility.id);
    const recycles = facility.type === "recycling_center";
    return Object.freeze({
      intake: record?.intake ?? 0,
      residue: record?.residue ?? 0,
      landfillUsed: record?.landfillUsed ?? 0,
      landfillVolume:
        facility.department === "garbage" && !recycles ? LANDFILL_VOLUME : 0,
      recycles,
    });
  }

  /**
   * Read the current depot ledger without changing waste flow or permitting a
   * closure. Replacement headroom is physical storage, not haul availability.
   */
  landfillClosureReadiness(): readonly LandfillClosureReadiness[] {
    const sites = this.facilities
      .listFacilities()
      .filter((facility) => facility.type === "landfill")
      .map((facility) => {
        const waste = this.wasteView(facility);
        const queued = waste.intake + waste.residue;
        return {
          facilityId: facility.id,
          x: facility.x,
          y: facility.y,
          queued,
          deposited: waste.landfillUsed,
          capacity: waste.landfillVolume,
          ownHeadroom: Math.max(
            0,
            waste.landfillVolume - waste.landfillUsed - queued,
          ),
        };
      });
    const totalHeadroom = sites.reduce(
      (sum, site) => sum + site.ownHeadroom,
      0,
    );
    return Object.freeze(
      sites.map(({ ownHeadroom, ...site }) => {
        const alternateHeadroom = totalHeadroom - ownHeadroom;
        const blockers: LandfillClosureBlocker[] = [];
        if (site.queued > 0) blockers.push("queued-waste");
        if (site.deposited > 0) blockers.push("deposited-waste");
        // Replacement sites need enough storage for the pending diversion, with
        // capacity still left over; equality is insufficient for that check.
        if (alternateHeadroom <= site.queued)
          blockers.push("replacement-headroom");
        return Object.freeze({
          ...site,
          alternateHeadroom,
          blockers: Object.freeze(blockers),
        });
      }),
    );
  }

  wasteTotals(): Readonly<{
    recycled: number;
    landfilled: number;
    queued: number;
  }> {
    return Object.freeze({
      recycled: this.recycled,
      landfilled: this.landfilled,
      queued: this.queuedWaste(),
    });
  }

  /** Ambulance intake (4R.2): a patient delivered to its healthcare facility waits for a staffed bed. */
  admitAmbulancePatient(
    facilityId: string,
    tick: number,
    severity: number,
  ): boolean {
    const facility = this.facilities.getFacility(facilityId);
    if (!facility || facility.department !== "healthcare") return false;
    const stayTicks = Math.round(
      AMBULANCE_STAY_BASE_TICKS +
        AMBULANCE_STAY_SEVERITY_TICKS * clamp(severity, 0, 1),
    );
    this.waiting.push(
      Object.freeze({ facilityId, patients: 1, arrivedTick: tick, stayTicks }),
    );
    return true;
  }

  /** Walk-in patients arrive each shift in proportion to residents, shared by physical bed count. */
  private arriveWalkIns(tick: number, residents: number): void {
    const total = Math.floor(
      Math.max(0, residents) * WALK_INS_PER_RESIDENT_PER_SHIFT,
    );
    if (total <= 0) return;
    const facilities = this.facilities
      .listFacilities()
      .filter((facility) => facility.department === "healthcare");
    const capacity = facilities.reduce(
      (sum, facility) => sum + SERVICE_DEFINITIONS[facility.type].baseCapacity,
      0,
    );
    if (capacity <= 0) return;
    const shares = facilities.map((facility) => {
      const raw =
        (total * SERVICE_DEFINITIONS[facility.type].baseCapacity) / capacity;
      return {
        facility,
        base: Math.floor(raw),
        remainder: raw - Math.floor(raw),
      };
    });
    let left = total - shares.reduce((sum, share) => sum + share.base, 0);
    for (const share of [...shares].sort(
      (a, b) =>
        b.remainder - a.remainder || a.facility.id.localeCompare(b.facility.id),
    )) {
      if (left <= 0) break;
      share.base++;
      left--;
    }
    for (const share of shares)
      if (share.base > 0)
        this.waiting.push(
          Object.freeze({
            facilityId: share.facility.id,
            patients: share.base,
            arrivedTick: tick,
            stayTicks: WALK_IN_STAY_TICKS,
          }),
        );
  }

  /** Discharges finished stays and admits waiting patients, first come first served, into free staffed beds. */
  advanceIntake(tick: number): void {
    if (this.stays.length === 0 && this.waiting.length === 0) return;
    if (this.stays.some((stay) => stay.releaseTick <= tick))
      this.stays = this.stays.filter((stay) => stay.releaseTick > tick);
    if (this.waiting.length === 0) return;
    const occupied = new Map<string, number>();
    for (const stay of this.stays)
      occupied.set(
        stay.facilityId,
        (occupied.get(stay.facilityId) ?? 0) + stay.patients,
      );
    const beds = new Map<string, number>();
    const stillWaiting: HealthcareWaiting[] = [];
    // First come first served by arrival tick; ties keep insertion order, which is
    // the waiting array's own order (the persisted order after a restore).
    const ordered = this.waiting
      .map((group, sequence) => ({ group, sequence }))
      .sort(
        (a, b) =>
          a.group.arrivedTick - b.group.arrivedTick || a.sequence - b.sequence,
      );
    for (const { group } of ordered) {
      const waited = tick - group.arrivedTick;
      if (!beds.has(group.facilityId)) {
        const facility = this.facilities.getFacility(group.facilityId);
        beds.set(
          group.facilityId,
          facility
            ? Math.floor(this.view(facility).effectiveCapacity + 1e-9)
            : 0,
        );
      }
      const free =
        beds.get(group.facilityId)! - (occupied.get(group.facilityId) ?? 0);
      const admitNow = Math.min(group.patients, Math.max(0, free));
      if (admitNow > 0) {
        this.stays.push(
          Object.freeze({
            facilityId: group.facilityId,
            patients: admitNow,
            releaseTick: tick + group.stayTicks,
          }),
        );
        occupied.set(
          group.facilityId,
          (occupied.get(group.facilityId) ?? 0) + admitNow,
        );
        this.admitted += admitNow;
        this.recordWait(waited);
      }
      const remaining = group.patients - admitNow;
      if (remaining <= 0) continue;
      if (waited >= MAX_INTAKE_WAIT_TICKS) {
        this.turnedAway += remaining;
        this.recordWait(MAX_INTAKE_WAIT_TICKS);
        continue;
      }
      stillWaiting.push(
        admitNow > 0 ? Object.freeze({ ...group, patients: remaining }) : group,
      );
    }
    this.waiting = stillWaiting;
  }

  private recordWait(ticks: number): void {
    this.recentWaitTicks = round3(
      this.recentWaitTicks +
        (ticks - this.recentWaitTicks) * INTAKE_WAIT_SMOOTHING,
    );
  }

  intakeView(facility: ServiceFacility): HealthcareIntakeView {
    let occupiedBeds = 0;
    let waitingPatients = 0;
    for (const stay of this.stays)
      if (stay.facilityId === facility.id) occupiedBeds += stay.patients;
    for (const group of this.waiting)
      if (group.facilityId === facility.id) waitingPatients += group.patients;
    const beds =
      facility.department === "healthcare"
        ? Math.floor(this.view(facility).effectiveCapacity + 1e-9)
        : 0;
    return Object.freeze({ beds, occupiedBeds, waitingPatients });
  }

  healthcareTotals(): Readonly<{
    admitted: number;
    turnedAway: number;
    recentWaitTicks: number;
    waitingPatients: number;
  }> {
    return Object.freeze({
      admitted: this.admitted,
      turnedAway: this.turnedAway,
      recentWaitTicks: this.recentWaitTicks,
      waitingPatients: this.waiting.reduce(
        (sum, group) => sum + group.patients,
        0,
      ),
    });
  }

  /** Multiplies the healthcare outcome score: long intake waits cut it by up to half. */
  healthcareOutcomeFactor(): number {
    return round3(
      1 - 0.5 * clamp(this.recentWaitTicks / INTAKE_WAIT_OUTCOME_TICKS, 0, 1),
    );
  }

  snapshot(): CivicInstitutionsSnapshot {
    this.syncFacilities();
    return Object.freeze({
      lastShiftTick: this.lastShiftTick,
      facilities: Object.freeze(
        [...this.records.values()].sort((a, b) =>
          a.facilityId.localeCompare(b.facilityId),
        ),
      ),
      healthcare: Object.freeze({
        stays: Object.freeze([...this.stays]),
        waiting: Object.freeze([...this.waiting]),
        admitted: this.admitted,
        turnedAway: this.turnedAway,
        recentWaitTicks: this.recentWaitTicks,
      }),
      waste: Object.freeze({
        facilities: Object.freeze(
          [...this.wasteRecords.entries()]
            .sort((a, b) => a[0].localeCompare(b[0]))
            .map(([facilityId, record]) =>
              Object.freeze({
                facilityId,
                intake: record.intake,
                residue: record.residue,
                landfillUsed: record.landfillUsed,
              }),
            ),
        ),
        recycled: this.recycled,
        landfilled: this.landfilled,
      }),
    });
  }

  restore(snapshot: CivicInstitutionsSnapshot): void {
    if (
      !Number.isInteger(snapshot.lastShiftTick) ||
      snapshot.lastShiftTick < -1
    )
      throw new Error(
        "civic institutions lastShiftTick must be an integer >= -1",
      );
    const known = new Set(
      this.facilities.listFacilities().map((facility) => facility.id),
    );
    const next = new Map<string, FacilityOperationsRecord>();
    for (const record of snapshot.facilities) {
      if (!known.has(record.facilityId))
        throw new Error(
          `civic institution references unknown facility: ${record.facilityId}`,
        );
      if (next.has(record.facilityId))
        throw new Error(
          `duplicate civic institution record: ${record.facilityId}`,
        );
      if (!Number.isSafeInteger(record.staff) || record.staff < 0)
        throw new Error("civic staff must be a non-negative integer");
      for (const [label, value] of [
        ["condition", record.condition],
        ["fleetCondition", record.fleetCondition],
      ] as const)
        if (!Number.isFinite(value) || value < 0 || value > 100)
          throw new Error(`civic ${label} must be within 0..100`);
      next.set(record.facilityId, Object.freeze({ ...record }));
    }
    const healthcare = snapshot.healthcare;
    const healthcareFacility = (id: string): void => {
      const facility = this.facilities.getFacility(id);
      if (!facility || facility.department !== "healthcare")
        throw new Error(
          `healthcare intake references a non-healthcare facility: ${id}`,
        );
    };
    const count = (value: number, label: string): number => {
      if (!Number.isSafeInteger(value) || value < 0)
        throw new Error(`healthcare ${label} must be a non-negative integer`);
      return value;
    };
    const stays: HealthcareStay[] = [];
    const waiting: HealthcareWaiting[] = [];
    if (healthcare) {
      for (const stay of healthcare.stays) {
        healthcareFacility(stay.facilityId);
        if (count(stay.patients, "patients") === 0)
          throw new Error("healthcare stay must hold patients");
        count(stay.releaseTick, "releaseTick");
        stays.push(
          Object.freeze({
            facilityId: stay.facilityId,
            patients: stay.patients,
            releaseTick: stay.releaseTick,
          }),
        );
      }
      for (const group of healthcare.waiting) {
        healthcareFacility(group.facilityId);
        if (count(group.patients, "patients") === 0)
          throw new Error("waiting group must hold patients");
        count(group.arrivedTick, "arrivedTick");
        count(group.stayTicks, "stayTicks");
        waiting.push(
          Object.freeze({
            facilityId: group.facilityId,
            patients: group.patients,
            arrivedTick: group.arrivedTick,
            stayTicks: group.stayTicks,
          }),
        );
      }
      count(healthcare.admitted, "admitted");
      count(healthcare.turnedAway, "turnedAway");
      if (
        !Number.isFinite(healthcare.recentWaitTicks) ||
        healthcare.recentWaitTicks < 0 ||
        healthcare.recentWaitTicks > MAX_INTAKE_WAIT_TICKS
      )
        throw new Error("healthcare recentWaitTicks must be within 0..240");
    }
    const wasteRecords = new Map<
      string,
      { intake: number; residue: number; landfillUsed: number }
    >();
    const amount = (
      value: number,
      label: string,
      max = Number.MAX_VALUE,
    ): number => {
      if (!Number.isFinite(value) || value < 0 || value > max)
        throw new Error(`waste ${label} must be a finite non-negative amount`);
      return value;
    };
    if (snapshot.waste) {
      for (const record of snapshot.waste.facilities) {
        const facility = this.facilities.getFacility(record.facilityId);
        if (!facility || facility.department !== "garbage")
          throw new Error(
            `waste logistics references a non-waste facility: ${record.facilityId}`,
          );
        if (wasteRecords.has(record.facilityId))
          throw new Error(`duplicate waste record: ${record.facilityId}`);
        wasteRecords.set(record.facilityId, {
          intake: amount(record.intake, "intake"),
          residue: amount(record.residue, "residue"),
          landfillUsed: amount(
            record.landfillUsed,
            "landfillUsed",
            LANDFILL_VOLUME,
          ),
        });
      }
      amount(snapshot.waste.recycled, "recycled");
      amount(snapshot.waste.landfilled, "landfilled");
    }
    this.residentStaff.clear();
    this.records.clear();
    this.syncedFacilityRevision = -1;
    for (const [id, record] of next) {
      this.records.set(id, record);
      this.residentStaff.set(id, 0);
    }
    this.lastShiftTick = snapshot.lastShiftTick;
    this.wasteRecords = wasteRecords;
    this.recycled = snapshot.waste?.recycled ?? 0;
    this.landfilled = snapshot.waste?.landfilled ?? 0;
    this.stays = stays;
    this.waiting = waiting;
    this.admitted = healthcare?.admitted ?? 0;
    this.turnedAway = healthcare?.turnedAway ?? 0;
    this.recentWaitTicks = healthcare?.recentWaitTicks ?? 0;
    this.syncFacilities();
    this.invalidate();
  }
}

const ACTIVE_JOB_STATUSES: ReadonlySet<ServiceJobStatus> = new Set([
  "assigned",
  "responding",
  "servicing",
  "returning",
]);

/**
 * Pure snapshot validator behind the `civic-institutions-consistent` kernel
 * invariant: one record and view per placed facility, sane staffing and
 * conditions, crews for the vehicles in service, healthcare and waste queue
 * references, no vehicle booked on two active jobs, landfill bounds, school
 * enrollment references, and job/vehicle references to existing records. It
 * deliberately does not bound occupied beds by staffed beds (admitted patients
 * stay until their release tick when staffing drops) nor enrollment by current
 * classrooms (enrollment is from the last education evaluation, which can
 * precede a shift that removes a classroom).
 */
export function validateCivicInstitutions(
  input: CivicInstitutionsConsistencyInput,
): void {
  const facilityById = new Map<string, ServiceFacility>();
  for (const facility of input.facilities) {
    if (facilityById.has(facility.id))
      throw new Error(`duplicate service facility: ${facility.id}`);
    facilityById.set(facility.id, facility);
  }
  const facilityIds = [...facilityById.keys()].sort((a, b) =>
    a.localeCompare(b),
  );

  const { institutions } = input;
  if (
    !Number.isInteger(institutions.lastShiftTick) ||
    institutions.lastShiftTick < -1
  )
    throw new Error(
      "civic institutions lastShiftTick must be an integer >= -1",
    );
  const recordById = new Map<string, FacilityOperationsRecord>();
  for (const record of institutions.facilities) {
    if (!facilityById.has(record.facilityId))
      throw new Error(
        `civic institution references unknown facility: ${record.facilityId}`,
      );
    if (recordById.has(record.facilityId))
      throw new Error(
        `duplicate civic institution record: ${record.facilityId}`,
      );
    if (!Number.isSafeInteger(record.staff) || record.staff < 0)
      throw new Error(
        `civic institution ${record.facilityId} staff must be a non-negative integer`,
      );
    for (const [label, value] of [
      ["condition", record.condition],
      ["fleetCondition", record.fleetCondition],
    ] as const)
      if (!Number.isFinite(value) || value < 0 || value > 100)
        throw new Error(
          `civic institution ${record.facilityId} ${label} must be within 0..100`,
        );
    recordById.set(record.facilityId, record);
  }
  for (const facilityId of facilityIds)
    if (!recordById.has(facilityId))
      throw new Error(
        `service facility ${facilityId} has no civic institution record`,
      );

  const viewById = new Map<string, FacilityOperationsView>();
  for (const view of input.views) {
    if (!facilityById.has(view.facilityId))
      throw new Error(
        `civic institution view references unknown facility: ${view.facilityId}`,
      );
    if (viewById.has(view.facilityId))
      throw new Error(`duplicate civic institution view: ${view.facilityId}`);
    viewById.set(view.facilityId, view);
  }
  for (const facilityId of facilityIds)
    if (!viewById.has(facilityId))
      throw new Error(
        `service facility ${facilityId} has no civic institution view`,
      );
  for (const view of [...input.views].sort((a, b) =>
    a.facilityId.localeCompare(b.facilityId),
  )) {
    const record = recordById.get(view.facilityId)!;
    if (!Number.isInteger(view.vehiclesInService) || view.vehiclesInService < 0)
      throw new Error(
        `civic institution ${view.facilityId} vehicles in service must be a non-negative integer`,
      );
    if (view.vehiclesInService > view.fleetSize)
      throw new Error(
        `civic institution ${view.facilityId} has ${view.vehiclesInService} vehicles in service, exceeding its fleet size ${view.fleetSize}`,
      );
    if (view.fleetSize > 0) {
      const crewSize = Math.max(
        1,
        Math.floor(view.staffingRequired / (view.fleetSize + 1)),
      );
      const crewed = Math.floor(record.staff / crewSize);
      if (view.vehiclesInService > crewed)
        throw new Error(
          `civic institution ${view.facilityId} has ${view.vehiclesInService} vehicles in service but ${record.staff} staff crews only ${crewed}`,
        );
    }
  }

  const healthcare = institutions.healthcare;
  if (healthcare) {
    const healthcareFacility = (id: string): void => {
      const facility = facilityById.get(id);
      if (!facility || facility.department !== "healthcare")
        throw new Error(
          `healthcare intake references a non-healthcare facility: ${id}`,
        );
    };
    const count = (value: number, label: string): number => {
      if (!Number.isSafeInteger(value) || value < 0)
        throw new Error(`healthcare ${label} must be a non-negative integer`);
      return value;
    };
    for (const stay of healthcare.stays) {
      healthcareFacility(stay.facilityId);
      if (count(stay.patients, "patients") === 0)
        throw new Error("healthcare stay must hold patients");
      count(stay.releaseTick, "releaseTick");
    }
    for (const group of healthcare.waiting) {
      healthcareFacility(group.facilityId);
      if (count(group.patients, "patients") === 0)
        throw new Error("waiting group must hold patients");
      count(group.arrivedTick, "arrivedTick");
      count(group.stayTicks, "stayTicks");
    }
    count(healthcare.admitted, "admitted");
    count(healthcare.turnedAway, "turnedAway");
    if (
      !Number.isFinite(healthcare.recentWaitTicks) ||
      healthcare.recentWaitTicks < 0 ||
      healthcare.recentWaitTicks > MAX_INTAKE_WAIT_TICKS
    )
      throw new Error("healthcare recentWaitTicks must be within 0..240");
  }

  const waste = institutions.waste;
  if (waste) {
    const amount = (
      value: number,
      label: string,
      facilityId?: string,
    ): void => {
      if (!Number.isFinite(value) || value < 0)
        throw new Error(
          facilityId
            ? `waste ${label} must be a finite non-negative amount for facility ${facilityId}`
            : `waste ${label} must be a finite non-negative amount`,
        );
    };
    const wasteFacilityIds = new Set<string>();
    for (const record of waste.facilities) {
      const facility = facilityById.get(record.facilityId);
      if (!facility || facility.department !== "garbage")
        throw new Error(
          `waste logistics references a non-waste facility: ${record.facilityId}`,
        );
      if (wasteFacilityIds.has(record.facilityId))
        throw new Error(`duplicate waste record: ${record.facilityId}`);
      wasteFacilityIds.add(record.facilityId);
      amount(record.intake, "intake", record.facilityId);
      amount(record.residue, "residue", record.facilityId);
      amount(record.landfillUsed, "landfillUsed", record.facilityId);
      if (record.landfillUsed > LANDFILL_VOLUME)
        throw new Error(
          `waste landfillUsed ${record.landfillUsed} exceeds landfill capacity ${LANDFILL_VOLUME} for facility ${record.facilityId}`,
        );
    }
    amount(waste.recycled, "recycled");
    amount(waste.landfilled, "landfilled");
  }

  const jobById = new Map<string, CivicInstitutionJobAssignment>();
  for (const job of input.jobs) {
    if (jobById.has(job.id))
      throw new Error(`duplicate service job: ${job.id}`);
    jobById.set(job.id, job);
  }
  const vehicleById = new Map<string, CivicInstitutionVehicleAssignment>();
  for (const vehicle of input.vehicles) {
    if (vehicleById.has(vehicle.id))
      throw new Error(`duplicate service vehicle: ${vehicle.id}`);
    vehicleById.set(vehicle.id, vehicle);
  }
  const claimedJobs = new Map<string, string>();
  for (const vehicle of [...input.vehicles].sort((a, b) =>
    a.id.localeCompare(b.id),
  )) {
    if (!facilityById.has(vehicle.facilityId))
      throw new Error(
        `service vehicle ${vehicle.id} references unknown facility: ${vehicle.facilityId}`,
      );
    if (vehicle.currentJobId !== null) {
      if (!jobById.has(vehicle.currentJobId))
        throw new Error(
          `service vehicle ${vehicle.id} references unknown job: ${vehicle.currentJobId}`,
        );
      if (claimedJobs.has(vehicle.currentJobId))
        throw new Error(
          `service job ${vehicle.currentJobId} is assigned to multiple vehicles`,
        );
      claimedJobs.set(vehicle.currentJobId, vehicle.id);
    }
  }
  for (const job of [...input.jobs].sort((a, b) => a.id.localeCompare(b.id))) {
    if (
      job.assignedFacilityId !== undefined &&
      !facilityById.has(job.assignedFacilityId)
    )
      throw new Error(
        `service job ${job.id} references unknown facility: ${job.assignedFacilityId}`,
      );
  }
  const activeVehicleByJob = new Map<string, string>();
  for (const job of input.jobs) {
    if (
      !ACTIVE_JOB_STATUSES.has(job.status) ||
      job.assignedVehicleId === undefined
    )
      continue;
    if (activeVehicleByJob.has(job.assignedVehicleId))
      throw new Error(
        `service vehicle ${job.assignedVehicleId} is assigned to multiple active jobs`,
      );
    activeVehicleByJob.set(job.assignedVehicleId, job.id);
  }
  for (const job of [...input.jobs].sort((a, b) => a.id.localeCompare(b.id))) {
    if (!ACTIVE_JOB_STATUSES.has(job.status)) continue;
    if (job.assignedVehicleId === undefined)
      throw new Error(
        `service job ${job.id} is ${job.status} without an assigned vehicle`,
      );
    const vehicle = vehicleById.get(job.assignedVehicleId);
    if (!vehicle)
      throw new Error(
        `service job ${job.id} references unknown vehicle: ${job.assignedVehicleId}`,
      );
    if (vehicle.currentJobId !== job.id)
      throw new Error(
        `service vehicle ${vehicle.id} is not assigned to job ${job.id}`,
      );
  }

  const enrollmentIds = new Set<string>();
  for (const enrollment of input.schoolEnrollment) {
    const facility = facilityById.get(enrollment.facilityId);
    if (!facility || SERVICE_DEFINITIONS[facility.type].studentCapacity === 0)
      throw new Error(
        `school enrollment references a non-school facility: ${enrollment.facilityId}`,
      );
    if (enrollmentIds.has(enrollment.facilityId))
      throw new Error(`duplicate school enrollment: ${enrollment.facilityId}`);
    enrollmentIds.add(enrollment.facilityId);
    if (!Number.isFinite(enrollment.enrolled) || enrollment.enrolled < 0)
      throw new Error(
        `school enrollment for facility ${enrollment.facilityId} must be a finite non-negative amount`,
      );
  }
}
