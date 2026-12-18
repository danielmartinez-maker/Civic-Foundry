import {
  SERVICE_DEFINITIONS,
  type ServiceDepartment,
} from "../../data/services.ts";
import type { Building } from "../buildings/BuildingSystem.ts";
import type { ServiceFacilitySystem } from "./ServiceFacilitySystem.ts";
import type {
  ServiceVehicleEvent,
  ServiceVehicleSystem,
} from "./ServiceVehicleSystem.ts";
import type {
  PathfindingSystem,
  RouteResult,
} from "../traffic/PathfindingSystem.ts";
import type {
  TransportationEdge,
  TransportationGraph,
} from "../traffic/TransportationGraph.ts";

export type ServiceJobType =
  | "fire_response"
  | "police_response"
  | "medical_response"
  | "garbage_collection";
export type ServiceJobStatus =
  | "waiting"
  | "assigned"
  | "responding"
  | "servicing"
  | "returning"
  | "completed"
  | "failed";
/**
 * Explicit roadway destination for a crash-response job (3R.7), recorded once
 * by the code that creates the crash incident: the crash that owns the job,
 * the roadway segment (and lanes) it sits on, and the roadway anchor node its
 * responder must travel to. Jobs without a roadway target are dispatched to
 * their target building's road access nodes.
 */
export type RoadwayTarget = Readonly<{
  crashId: string;
  segmentId: string;
  anchorNodeId: string;
  laneIds: readonly string[];
}>;

export type ServiceJob = {
  id: string;
  type: ServiceJobType;
  department: ServiceDepartment;
  targetBuildingId: string;
  createdTick: number;
  severity: number;
  status: ServiceJobStatus;
  assignedFacilityId?: string;
  assignedVehicleId?: string;
  responseStartTick?: number;
  arrivalTick?: number;
  completionTick?: number;
  accumulatedDelayTicks: number;
  roadwayTarget?: RoadwayTarget;
};

/** Immutable terminal rows can be shared across rollback checkpoints. */
export type TerminalServiceHistory<T> = Readonly<{
  row: Readonly<T>;
  previous: TerminalServiceHistory<T> | null;
}>;

export function terminalServiceRows<T>(
  history: TerminalServiceHistory<T> | null,
): Readonly<T>[] {
  const rows: Readonly<T>[] = [];
  for (let entry = history; entry !== null; entry = entry.previous)
    rows.push(entry.row);
  return rows.reverse();
}

type MutableJob = ServiceJob;

function copyRoadwayTarget(target: RoadwayTarget): RoadwayTarget {
  return Object.freeze({
    crashId: target.crashId,
    segmentId: target.segmentId,
    anchorNodeId: target.anchorNodeId,
    laneIds: Object.freeze([...target.laneIds]),
  });
}

function copyJob(job: ServiceJob): ServiceJob {
  return {
    ...job,
    ...(job.roadwayTarget
      ? { roadwayTarget: copyRoadwayTarget(job.roadwayTarget) }
      : {}),
  };
}

function roadwayTargetsEqual(
  left: RoadwayTarget,
  right: RoadwayTarget,
): boolean {
  const leftLanes = [...left.laneIds].sort();
  const rightLanes = [...right.laneIds].sort();
  return (
    left.crashId === right.crashId &&
    left.segmentId === right.segmentId &&
    left.anchorNodeId === right.anchorNodeId &&
    leftLanes.length === rightLanes.length &&
    leftLanes.every((laneId, index) => laneId === rightLanes[index])
  );
}
const CARDINAL = [
  [0, -1],
  [1, 0],
  [0, 1],
  [-1, 0],
] as const;
export const FIRE_MUTUAL_AID_WAIT_TICKS = 20;
export const FIRE_MUTUAL_AID_URGENT_SEVERITY = 0.8;

const MEDICAL_FULL_WAIT_BOOST_TICKS = 300;

function waitTicks(job: ServiceJob, tick: number): number {
  return Math.max(0, tick - job.createdTick);
}

function triagePriority(job: ServiceJob, tick: number): number {
  return job.type === "medical_response"
    ? Math.min(
        1,
        job.severity + waitTicks(job, tick) / MEDICAL_FULL_WAIT_BOOST_TICKS,
      )
    : job.severity;
}

function compareTriage(a: ServiceJob, b: ServiceJob, tick: number): number {
  return (
    triagePriority(b, tick) - triagePriority(a, tick) ||
    a.createdTick - b.createdTick ||
    a.id.localeCompare(b.id)
  );
}

const DEPARTMENT_BY_JOB: Readonly<Record<ServiceJobType, ServiceDepartment>> =
  Object.freeze({
    fire_response: "fire",
    police_response: "police",
    medical_response: "healthcare",
    garbage_collection: "garbage",
  });

export class ServiceDispatchSystem {
  private triage = false;
  private localResponse = false;
  private fireDistrictAt?: (x: number, y: number) => string | null;

  setFireDistrictResolver(
    resolve: (x: number, y: number) => string | null,
  ): void {
    this.fireDistrictAt = resolve;
  }

  setLocalResponse(enabled: boolean): void {
    this.localResponse = enabled;
  }

  /** Live triage factors in the ambulance queue age; the V7 oracle uses job order. */
  setTriage(enabled: boolean): void {
    this.triage = enabled;
  }

  private readonly jobs = new Map<string, MutableJob>();
  private readonly activeJobIds = new Set<string>();
  private terminalHistory: TerminalServiceHistory<ServiceJob> | null = null;
  private nextJobId = 1;

  createJob(
    type: ServiceJobType,
    targetBuildingId: string,
    tick: number,
    severity: number,
    roadwayTarget?: RoadwayTarget,
  ): string {
    if (this.nextJobId >= Number.MAX_SAFE_INTEGER)
      throw new Error("service job ID space exhausted");
    const id = `service-job:${this.nextJobId++}`;
    this.jobs.set(id, {
      id,
      type,
      department: DEPARTMENT_BY_JOB[type],
      targetBuildingId,
      createdTick: tick,
      severity: Math.max(
        0,
        Math.min(1, Number.isFinite(severity) ? severity : 0),
      ),
      status: "waiting",
      accumulatedDelayTicks: 0,
      ...(roadwayTarget
        ? { roadwayTarget: copyRoadwayTarget(roadwayTarget) }
        : {}),
    });
    this.activeJobIds.add(id);
    return id;
  }

  getJob(id: string): ServiceJob | undefined {
    const job = this.jobs.get(id);
    return job ? copyJob(job) : undefined;
  }

  /** Includes terminal records because the save loader preserves their references. */
  referencesFacility(id: string, vehicleIds: ReadonlySet<string>): boolean {
    for (const job of this.jobs.values()) {
      if (
        job.assignedFacilityId === id ||
        (job.assignedVehicleId !== undefined &&
          vehicleIds.has(job.assignedVehicleId))
      )
        return true;
    }
    return false;
  }

  listJobs(): ServiceJob[] {
    return [...this.jobs.values()]
      .map((job) => copyJob(job))
      .sort((a, b) => a.id.localeCompare(b.id));
  }

  listActiveJobs(): ServiceJob[] {
    return [...this.activeJobIds]
      .sort((a, b) => a.localeCompare(b))
      .map((id) => copyJob(this.jobs.get(id)!));
  }

  checkpointJobs(): Readonly<{
    active: readonly Readonly<ServiceJob>[];
    terminal: TerminalServiceHistory<ServiceJob> | null;
  }> {
    return Object.freeze({
      active: Object.freeze(
        this.listActiveJobs().map((job) => Object.freeze(job)),
      ),
      terminal: this.terminalHistory,
    });
  }

  restoreCheckpointJobs(
    checkpoint: ReturnType<ServiceDispatchSystem["checkpointJobs"]>,
    nextId: number,
  ): void {
    this.restore(
      [...terminalServiceRows(checkpoint.terminal), ...checkpoint.active],
      nextId,
    );
    this.terminalHistory = checkpoint.terminal;
  }

  private recordTerminal(job: ServiceJob): void {
    this.activeJobIds.delete(job.id);
    this.terminalHistory = Object.freeze({
      row: Object.freeze(copyJob(job)),
      previous: this.terminalHistory,
    });
  }

  /** Top citywide waiting ambulance call before vehicle and road feasibility checks. */
  peekMedicalTriage(
    tick: number,
  ): Readonly<{ priority: number; waitTicks: number }> | null {
    if (!this.triage) return null;
    let first: ServiceJob | undefined;
    for (const id of this.activeJobIds) {
      const job = this.jobs.get(id)!;
      if (job.type !== "medical_response" || job.status !== "waiting") continue;
      if (!first || compareTriage(job, first, tick) < 0) first = job;
    }
    return first
      ? Object.freeze({
          priority: triagePriority(first, tick),
          waitTicks: waitTicks(first, tick),
        })
      : null;
  }

  getNextJobId(): number {
    return this.nextJobId;
  }

  /** Remove dispatch history whose target building has been demolished. */
  removeJobsForBuilding(buildingId: string): readonly string[] {
    const removed = [...this.jobs.values()]
      .filter((job) => job.targetBuildingId === buildingId)
      .map((job) => job.id)
      .sort((a, b) => a.localeCompare(b));
    let removedTerminal = false;
    for (const jobId of removed) {
      if (!this.activeJobIds.delete(jobId)) removedTerminal = true;
      this.jobs.delete(jobId);
    }
    if (removedTerminal) {
      this.terminalHistory = null;
      for (const job of this.jobs.values())
        if (!this.activeJobIds.has(job.id)) this.recordTerminal(job);
    }
    return Object.freeze(removed);
  }

  restore(jobs: readonly ServiceJob[], nextJobId: number): void {
    if (!Number.isSafeInteger(nextJobId) || nextJobId < 1)
      throw new Error("invalid service job ID counter");
    const ids = new Set<string>();
    for (const job of jobs) {
      if (ids.has(job.id)) throw new Error("duplicate service job ID");
      ids.add(job.id);
      const match = /^service-job:([1-9]\d*)$/.exec(job.id);
      if (
        match &&
        (!Number.isSafeInteger(Number(match[1])) ||
          Number(match[1]) >= nextJobId)
      )
        throw new Error("invalid service job ID counter");
    }
    this.jobs.clear();
    this.activeJobIds.clear();
    this.terminalHistory = null;
    for (const job of jobs) {
      this.jobs.set(job.id, copyJob(job));
      if (job.status !== "completed" && job.status !== "failed")
        this.activeJobIds.add(job.id);
      else this.recordTerminal(job);
    }
    this.nextJobId = nextJobId;
  }

  /**
   * Cleanly cancels a job (3R.7): the crash roadway is gone or its crash record
   * no longer exists, so no responder should keep travelling to it. The job
   * becomes terminally failed; a vehicle already assigned to it is recalled by
   * the caller (ServiceVehicleSystem.recallToHome) before the assignment is
   * cleared here. Late vehicle events for a failed job are ignored, so the
   * recalled vehicle's home arrival cannot resurrect it as completed.
   */
  cancelJob(jobId: string, tick: number): boolean {
    const job = this.jobs.get(jobId);
    if (!job || job.status === "completed" || job.status === "failed")
      return false;
    job.status = "failed";
    job.completionTick = tick;
    job.accumulatedDelayTicks = Math.max(
      job.accumulatedDelayTicks,
      tick - job.createdTick,
    );
    delete job.assignedFacilityId;
    delete job.assignedVehicleId;
    delete job.responseStartTick;
    delete job.arrivalTick;
    this.recordTerminal(job);
    return true;
  }

  assignWaiting(
    buildings: readonly Building[],
    facilities: ServiceFacilitySystem,
    vehicles: ServiceVehicleSystem,
    graph: TransportationGraph,
    pathfinding: PathfindingSystem,
    edgeCost: (edge: TransportationEdge) => number,
    tick: number,
  ): void {
    const byBuilding = new Map(
      buildings.map((building) => [building.id, building]),
    );
    const waiting = [...this.activeJobIds]
      .map((id) => this.jobs.get(id)!)
      .filter((candidate) => candidate.status === "waiting");
    // Ambulance calls gain queue priority with waiting time; other live priorities are unchanged.
    waiting.sort(
      this.triage
        ? (a, b) => compareTriage(a, b, tick)
        : (a, b) => a.id.localeCompare(b.id),
    );
    for (const job of waiting) {
      const target = byBuilding.get(job.targetBuildingId);
      if (!target) {
        job.status = "failed";
        job.completionTick = tick;
        job.accumulatedDelayTicks = Math.max(
          job.accumulatedDelayTicks,
          tick - job.createdTick,
        );
        this.recordTerminal(job);
        continue;
      }
      // Explicit rule (3R.7): a job carrying a roadway target travels to that
      // anchor node only; a job without one travels to the target building's
      // road access nodes. There is no re-derivation of the owning crash.
      const targetNodes = job.roadwayTarget
        ? graph.getNode(job.roadwayTarget.anchorNodeId)
          ? [job.roadwayTarget.anchorNodeId]
          : []
        : this.accessNodes(graph, target.x, target.y);
      if (targetNodes.length === 0) continue;
      const districtAt =
        job.type === "fire_response" ? this.fireDistrictAt : undefined;
      const targetDistrict = districtAt?.(target.x, target.y);
      const backupAllowed =
        job.severity >= FIRE_MUTUAL_AID_URGENT_SEVERITY ||
        waitTicks(job, tick) >= FIRE_MUTUAL_AID_WAIT_TICKS;
      let best: {
        districtPriority: number;
        facilityId: string;
        vehicleId: string;
        outbound: RouteResult;
        back: RouteResult;
        homeNode: string;
        targetNode: string;
        cost: number;
      } | null = null;
      for (const facility of facilities
        .listFacilities()
        .filter((candidate) => candidate.department === job.department)) {
        const sourceDistrict = targetDistrict
          ? districtAt?.(facility.x, facility.y)
          : undefined;
        // Preserve pooled dispatch for unknown targets. For a classified
        // target, prefer verified local, then pooled, then known aid.
        const districtPriority =
          !targetDistrict || sourceDistrict === targetDistrict
            ? 0
            : !sourceDistrict
              ? 1
              : 2;
        if (districtPriority === 2 && !backupAllowed) continue;
        const available = vehicles.availableVehicleIds(facility.id);
        if (available.length === 0) continue;
        const homeNodes = this.accessNodes(graph, facility.x, facility.y);
        if (homeNodes.length === 0) continue;
        const definition = SERVICE_DEFINITIONS[facility.type];
        const routeCost = (edge: TransportationEdge) =>
          this.responseEdgeCost(job.department, edge, edgeCost);
        const costKey = `service-dispatch:${job.department}:${Math.floor(tick / 10)}`;
        for (const homeNode of homeNodes) {
          for (const targetNode of targetNodes) {
            const outbound = pathfinding.findRoute(
              graph,
              homeNode,
              targetNode,
              { edgeCost: routeCost, costKey },
            );
            const back = pathfinding.findRoute(graph, targetNode, homeNode, {
              edgeCost: routeCost,
              costKey,
            });
            if (
              !outbound ||
              !back ||
              ((!this.localResponse || homeNode !== targetNode) &&
                (outbound.edgeIds.length === 0 || back.edgeIds.length === 0))
            )
              continue;
            const cost =
              outbound.totalCost +
              definition.dispatchTurnaroundTicks /
                facilities.fundingEffectiveness(job.department);
            const candidate = {
              districtPriority,
              facilityId: facility.id,
              vehicleId: available[0]!,
              outbound,
              back,
              homeNode,
              targetNode,
              cost,
            };
            if (
              !best ||
              candidate.districtPriority < best.districtPriority ||
              (best.districtPriority === candidate.districtPriority &&
                (candidate.cost < best.cost - 1e-9 ||
                  (Math.abs(candidate.cost - best.cost) <= 1e-9 &&
                    `${candidate.facilityId}|${candidate.homeNode}|${candidate.targetNode}`.localeCompare(
                      `${best.facilityId}|${best.homeNode}|${best.targetNode}`,
                    ) < 0)))
            )
              best = candidate;
          }
        }
      }
      if (!best) continue;
      job.status = "assigned";
      job.assignedFacilityId = best.facilityId;
      job.assignedVehicleId = best.vehicleId;
      job.responseStartTick = tick;
      if (
        vehicles.dispatchVehicle(
          best.vehicleId,
          job.id,
          best.outbound,
          best.back,
          best.homeNode,
          best.targetNode,
        )
      )
        job.status = "responding";
      else {
        job.status = "waiting";
        delete job.assignedFacilityId;
        delete job.assignedVehicleId;
        delete job.responseStartTick;
      }
    }
  }

  applyVehicleEvents(
    events: readonly ServiceVehicleEvent[],
    tick: number,
  ): void {
    for (const event of events) {
      const job = this.jobs.get(event.jobId);
      if (!job) continue;
      // A cancelled job stays cancelled: its recalled vehicle still reports
      // home arrival (or a failed return route), which must not resurrect it.
      if (job.status === "failed" || job.status === "completed") continue;
      job.accumulatedDelayTicks = Math.max(
        job.accumulatedDelayTicks,
        tick - job.createdTick,
      );
      if (event.type === "arrived") {
        job.status = "servicing";
        job.arrivalTick = tick;
      } else if (event.type === "returning") {
        job.status = "returning";
      } else if (event.type === "completed") {
        job.status = "completed";
        job.completionTick = tick;
        this.recordTerminal(job);
      } else if (event.type === "failed") {
        job.status = "waiting";
        delete job.assignedFacilityId;
        delete job.assignedVehicleId;
        delete job.responseStartTick;
        delete job.arrivalTick;
      }
    }
  }

  private responseEdgeCost(
    department: ServiceDepartment,
    edge: TransportationEdge,
    edgeCost: (edge: TransportationEdge) => number,
  ): number {
    const raw = Math.max(edge.freeFlowTicks, edgeCost(edge));
    if (department === "garbage" || department === "education") return raw;
    return edge.freeFlowTicks + (raw - edge.freeFlowTicks) * 0.55;
  }

  private accessNodes(
    graph: TransportationGraph,
    x: number,
    y: number,
  ): string[] {
    return CARDINAL.map(([dx, dy]) => graph.findNodeAt(x + dx, y + dy)?.id)
      .filter((id): id is string => id !== undefined)
      .sort();
  }
}

// ---- 3R.7 crash-response kernel invariant: crash-responders-consistent.

/** Structural view of a service incident for the crash-response invariant. */
export type CrashResponseServiceIncident = Readonly<{
  id: string;
  kind: string;
  status: string;
  serviceJobId: string;
  roadwayTarget?: RoadwayTarget;
}>;

/** Structural view of a service vehicle for the crash-response invariant. */
export type CrashResponseServiceVehicle = Readonly<{
  id: string;
  state: string;
  currentJobId: string | null;
}>;

/** Structural view of a transportation incident for the crash-response invariant. */
export type CrashResponseTransportationIncident = Readonly<{
  id: string;
  kind: string;
  segmentId: string;
  laneIds: readonly string[];
  startTick: number;
  endTick: number;
  requiredResponse: string;
}>;

export type CrashResponseConsistencyInput = Readonly<{
  tick: number;
  jobs: readonly ServiceJob[];
  serviceIncidents: readonly CrashResponseServiceIncident[];
  transportationIncidents: readonly CrashResponseTransportationIncident[];
  vehicles: readonly CrashResponseServiceVehicle[];
}>;

const CRASH_JOB_TYPE_BY_INCIDENT_KIND: Readonly<Record<string, string>> =
  Object.freeze({
    fire: "fire_response",
    police: "police_response",
    medical: "medical_response",
  });

const ACTIVE_CRASH_JOB_STATUSES: ReadonlySet<string> = new Set([
  "waiting",
  "assigned",
  "responding",
  "servicing",
  "returning",
]);

/** Terminal job statuses: a cancelled crash job is stored as failed. */
const TERMINAL_CRASH_JOB_STATUSES: ReadonlySet<string> = new Set([
  "failed",
  "cancelled",
  "completed",
]);

/**
 * Vehicle states that are actively serving their job. A recalled vehicle
 * keeps its (now terminal) job id while returning home, and a finished
 * vehicle is reset idle with no job id, so only outbound/servicing may
 * never reference a terminal job.
 */
const ACTIVELY_SERVING_VEHICLE_STATES: ReadonlySet<string> = new Set([
  "outbound",
  "servicing",
]);

/**
 * Pure snapshot validator behind the `crash-responders-consistent` kernel
 * invariant: every active crash-response job (one carrying a roadway target
 * and not yet completed or failed) references exactly one service incident
 * carrying the identical roadway target, no two active jobs claim the same
 * crash, and — except for a returning vehicle whose crash already ended and
 * may since have been pruned from history — the referenced transportation
 * crash still exists with a matching segment, lanes and required response.
 * Job status alone does not settle liveness: a terminal job still
 * referenced by an outbound/servicing vehicle is rejected by name (only a
 * returning or idle vehicle may hold a failed job, matching the recall
 * semantics that keep `currentJobId` while driving home; a completed job
 * may be held by no vehicle at all, since finishLeg resets the vehicle
 * before dispatch marks the job completed), and any pair a vehicle is
 * actively serving receives full target validation even if the job status
 * has already flipped to returning; and a returning targeted job must be
 * held by exactly one returning vehicle (held by none, it would stick in
 * returning forever). It only reads the assembled snapshots and never
 * re-derives a job's crash.
 */
export function validateCrashResponses(
  input: CrashResponseConsistencyInput,
): void {
  if (!Number.isSafeInteger(input.tick) || input.tick < 0)
    throw new Error("crash response tick must be a non-negative safe integer");

  const jobIds = new Set<string>();
  for (const job of input.jobs) {
    if (jobIds.has(job.id)) throw new Error(`duplicate service job: ${job.id}`);
    jobIds.add(job.id);
  }
  const serviceIncidentIds = new Set<string>();
  for (const incident of input.serviceIncidents) {
    if (serviceIncidentIds.has(incident.id))
      throw new Error(`duplicate service incident: ${incident.id}`);
    serviceIncidentIds.add(incident.id);
  }
  const crashById = new Map<string, CrashResponseTransportationIncident>();
  for (const incident of input.transportationIncidents) {
    if (crashById.has(incident.id))
      throw new Error(`duplicate transportation incident: ${incident.id}`);
    crashById.set(incident.id, incident);
  }
  const vehiclesByJobId = new Map<string, CrashResponseServiceVehicle[]>();
  for (const vehicle of input.vehicles) {
    if (vehicle.currentJobId === null) continue;
    const held = vehiclesByJobId.get(vehicle.currentJobId);
    if (held) held.push(vehicle);
    else vehiclesByJobId.set(vehicle.currentJobId, [vehicle]);
  }
  // A completed job is never held in a genuine state (finishLeg resets the
  // vehicle to idle with no job id before dispatch applies the completed
  // event), so any vehicle referencing one — in any state — is rejected.
  // The returning-hold exemption below applies to failed jobs only.
  const jobById = new Map(input.jobs.map((job) => [job.id, job] as const));
  for (const vehicle of [...input.vehicles].sort((a, b) =>
    a.id.localeCompare(b.id),
  )) {
    if (vehicle.currentJobId === null) continue;
    const heldJob = jobById.get(vehicle.currentJobId);
    if (heldJob?.status === "completed")
      throw new Error(
        `${heldJob.roadwayTarget ? "crash response job" : "service job"} ${heldJob.id} is a completed job still referenced by ${vehicle.state} vehicle ${vehicle.id}`,
      );
  }

  const activeJobsByCrashId = new Map<string, string>();
  for (const job of [...input.jobs].sort((a, b) => a.id.localeCompare(b.id))) {
    const target = job.roadwayTarget;
    if (!target) continue;
    const servingVehicles = [...(vehiclesByJobId.get(job.id) ?? [])]
      .filter((vehicle) => ACTIVELY_SERVING_VEHICLE_STATES.has(vehicle.state))
      .sort((a, b) => a.id.localeCompare(b.id));
    if (TERMINAL_CRASH_JOB_STATUSES.has(job.status)) {
      const vehicle = servingVehicles[0];
      if (vehicle)
        throw new Error(
          `crash response job ${job.id} is a terminal job (${job.status}) still referenced by ${vehicle.state} vehicle ${vehicle.id}`,
        );
      continue;
    }
    if (!ACTIVE_CRASH_JOB_STATUSES.has(job.status)) continue;
    if (job.status === "returning") {
      // A returning targeted job is driven by exactly one returning
      // vehicle; held by none (or by a vehicle in any other state, or by
      // several), nothing will ever complete it and it would stick in
      // returning forever.
      const holders = vehiclesByJobId.get(job.id) ?? [];
      const holder = holders[0];
      if (holders.length !== 1 || !holder || holder.state !== "returning")
        throw new Error(
          `crash response job ${job.id} is returning but is not held by exactly one returning vehicle (found ${holders.length})`,
        );
    }
    if (
      target.crashId.length === 0 ||
      target.segmentId.length === 0 ||
      target.anchorNodeId.length === 0 ||
      target.laneIds.some((laneId) => laneId.length === 0) ||
      new Set(target.laneIds).size !== target.laneIds.length
    )
      throw new Error(
        `crash response job ${job.id} has an invalid roadway target`,
      );

    const claimed = activeJobsByCrashId.get(target.crashId);
    if (claimed !== undefined)
      throw new Error(
        `duplicate active crash response job ${job.id} for crash ${target.crashId} (already claimed by ${claimed})`,
      );
    activeJobsByCrashId.set(target.crashId, job.id);

    const claims = input.serviceIncidents.filter(
      (incident) => incident.serviceJobId === job.id,
    );
    if (claims.length !== 1)
      throw new Error(
        `crash response job ${job.id} must reference exactly one service incident (found ${claims.length})`,
      );
    const incident = claims[0]!;
    if (
      !incident.roadwayTarget ||
      !roadwayTargetsEqual(incident.roadwayTarget, target)
    )
      throw new Error(
        `crash response job ${job.id} roadway mismatch with service incident ${incident.id}`,
      );
    if (CRASH_JOB_TYPE_BY_INCIDENT_KIND[incident.kind] !== job.type)
      throw new Error(
        `crash response job ${job.id} type ${job.type} does not match service incident ${incident.id} kind ${incident.kind}`,
      );

    const crash = crashById.get(target.crashId);
    if (!crash) {
      // A returning vehicle already serviced the scene; its crash may have
      // ended and been pruned from history while it drives home. The
      // exemption holds only while no vehicle is actively serving the job:
      // an outbound/servicing vehicle makes the pair fully validated.
      if (job.status !== "returning" || servingVehicles.length > 0)
        throw new Error(
          `crash response job ${job.id} references missing incident ${target.crashId}`,
        );
      continue;
    }
    const laneIdsMatch =
      [...crash.laneIds].sort().join("\n") ===
      [...target.laneIds].sort().join("\n");
    if (
      crash.kind !== "crash" ||
      crash.segmentId !== target.segmentId ||
      !laneIdsMatch ||
      crash.requiredResponse !== incident.kind
    )
      throw new Error(
        `crash response job ${job.id} roadway mismatch with incident ${crash.id}`,
      );
  }
}
