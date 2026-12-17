import { SeededRandom } from "../core/SeededRandom.ts";
import type { Building } from "../buildings/BuildingSystem.ts";
import {
  fireRiskChanceMultiplier,
  type FireRiskAssessment,
  type ServiceDemandSnapshot,
} from "./ServiceDemandSystem.ts";
import {
  terminalServiceRows,
  type TerminalServiceHistory,
  type RoadwayTarget,
  type ServiceDispatchSystem,
  type ServiceJob,
  type ServiceJobType,
} from "./ServiceDispatchSystem.ts";

export type IncidentKind = "fire" | "police" | "medical";
export type IncidentStatus = "active" | "resolved";

export type ServiceIncident = Readonly<{
  id: string;
  kind: IncidentKind;
  targetBuildingId: string;
  createdTick: number;
  severity: number;
  intensity: number;
  damage: number;
  status: IncidentStatus;
  serviceJobId: string;
  spreadTriggered: boolean;
  /** Crash roadway destination recorded at creation; absent for non-crash incidents. */
  roadwayTarget?: RoadwayTarget;
}>;

type MutableIncident = {
  id: string;
  kind: IncidentKind;
  targetBuildingId: string;
  createdTick: number;
  severity: number;
  intensity: number;
  damage: number;
  status: IncidentStatus;
  serviceJobId: string;
  spreadTriggered: boolean;
  roadwayTarget?: RoadwayTarget;
};

function copyRoadwayTarget(target: RoadwayTarget): RoadwayTarget {
  return Object.freeze({
    crashId: target.crashId,
    segmentId: target.segmentId,
    anchorNodeId: target.anchorNodeId,
    laneIds: Object.freeze([...target.laneIds]),
  });
}

function copyIncident(incident: ServiceIncident): ServiceIncident {
  return {
    ...incident,
    ...(incident.roadwayTarget
      ? { roadwayTarget: copyRoadwayTarget(incident.roadwayTarget) }
      : {}),
  };
}

/**
 * Nearest occupied building to a cell (Manhattan; ties by building id in
 * code-unit order via `<`, independent of input order and locale);
 * undefined only when no building is occupied. Crash dispatch applies no
 * radius limit (3R audit F1): the building only carries the incident record
 * while the responder travels to the recorded roadway anchor, so its
 * distance from the crash must not decide whether the crash is answered.
 */
export function nearestOccupiedBuildingAt(
  buildings: readonly Building[],
  x: number,
  y: number,
): Building | undefined {
  let nearest: Building | undefined;
  let nearestDistance = Number.POSITIVE_INFINITY;
  for (const building of buildings) {
    if (building.status !== "occupied") continue;
    const distance = Math.abs(building.x - x) + Math.abs(building.y - y);
    if (
      distance < nearestDistance ||
      (distance === nearestDistance && nearest && building.id < nearest.id)
    ) {
      nearest = building;
      nearestDistance = distance;
    }
  }
  return nearest;
}

export type IncidentOutcome = Readonly<{
  kind: IncidentKind;
  success: boolean;
  responseTicks: number;
}>;

/** Cap on retained incident outcomes, shared by recording, restore and save validation. */
export const MAX_INCIDENT_OUTCOMES = 128;
const CARDINAL = [
  [0, -1],
  [1, 0],
  [0, 1],
  [-1, 0],
] as const;
const JOB_BY_KIND: Readonly<Record<IncidentKind, ServiceJobType>> =
  Object.freeze({
    fire: "fire_response",
    police: "police_response",
    medical: "medical_response",
  });

export class IncidentSystem {
  private readonly random: SeededRandom;
  private readonly incidents = new Map<string, MutableIncident>();
  private readonly activeIncidentIds = new Set<string>();
  private terminalHistory: TerminalServiceHistory<ServiceIncident> | null =
    null;
  private readonly outcomes: IncidentOutcome[] = [];
  private nextIncidentId = 1;
  private restoredExpiredFireJobs: string[] = [];

  constructor(seed: number) {
    this.random = new SeededRandom(seed ^ 0x4f2a9c17);
  }

  /**
   * CIV-03: when derived fire-risk assessments are supplied, the fire chance
   * is scaled by `fireRiskChanceMultiplier` (0.5x-2x, neutral at score 1/3);
   * a building with no assessment — or no map at all — keeps the historical
   * chance exactly. Police and medical chances and the seeded draw order are
   * unchanged either way.
   */
  generateFromDemand(
    tick: number,
    buildings: readonly Building[],
    demand: ServiceDemandSnapshot,
    dispatch: ServiceDispatchSystem,
    fireRiskByBuilding?: ReadonlyMap<string, FireRiskAssessment>,
  ): void {
    for (const building of [...buildings].sort((a, b) =>
      a.id.localeCompare(b.id),
    )) {
      if (building.status !== "occupied") continue;
      const load = demand.perBuilding[building.id];
      if (!load) continue;
      const exposures: Array<[IncidentKind, number]> = [
        ["fire", load.fire],
        ["police", load.police],
        ["medical", load.healthcare],
      ];
      for (const [kind, exposure] of exposures) {
        if (exposure <= 0 || this.hasActive(kind, building.id)) continue;
        const assessment =
          kind === "fire" ? fireRiskByBuilding?.get(building.id) : undefined;
        const riskMultiplier = assessment
          ? fireRiskChanceMultiplier(assessment.score)
          : 1;
        const chance = Math.min(
          0.4,
          Math.max(0, exposure) * 0.02 * riskMultiplier,
        );
        if (this.random.next() < chance)
          this.createIncident(
            kind,
            building,
            Math.min(1, Math.max(0.15, exposure)),
            tick,
            dispatch,
          );
      }
    }
  }

  createIncident(
    kind: IncidentKind,
    building: Building,
    severity: number,
    tick: number,
    dispatch: ServiceDispatchSystem,
    roadwayTarget?: RoadwayTarget,
  ): string {
    if (this.nextIncidentId >= Number.MAX_SAFE_INTEGER)
      throw new Error("incident ID space exhausted");
    const normalized = Math.max(
      0,
      Math.min(1, Number.isFinite(severity) ? severity : 0),
    );
    const id = `incident:${this.nextIncidentId}`;
    const serviceJobId = dispatch.createJob(
      JOB_BY_KIND[kind],
      building.id,
      tick,
      normalized,
      roadwayTarget,
    );
    this.nextIncidentId++;
    this.activeIncidentIds.add(id);
    this.incidents.set(id, {
      id,
      kind,
      targetBuildingId: building.id,
      createdTick: tick,
      severity: normalized,
      intensity: kind === "fire" ? 0.35 + normalized * 0.25 : normalized,
      damage: 0,
      status: "active",
      serviceJobId,
      spreadTriggered: false,
      ...(roadwayTarget
        ? { roadwayTarget: copyRoadwayTarget(roadwayTarget) }
        : {}),
    });
    return id;
  }

  advance(
    tick: number,
    jobs: readonly ServiceJob[] | ((id: string) => ServiceJob | undefined),
    buildings: readonly Building[],
    dispatch?: ServiceDispatchSystem,
    onFireExpired?: (job: ServiceJob) => void,
  ): void {
    if (this.activeIncidentIds.size === 0) return;
    const jobById =
      typeof jobs === "function"
        ? jobs
        : (() => {
            const indexed = new Map(jobs.map((job) => [job.id, job]));
            return (id: string) => indexed.get(id);
          })();
    const buildingById = new Map(
      buildings.map((building) => [building.id, building]),
    );
    for (const incident of this.activeRecords()) {
      const linked = jobById(incident.serviceJobId);
      if (
        !buildingById.has(incident.targetBuildingId) ||
        !linked ||
        linked.status === "failed"
      ) {
        this.resolve(incident, linked, tick, false);
        continue;
      }
      if (incident.kind === "fire") {
        const responderActive =
          linked.status === "servicing" ||
          linked.status === "returning" ||
          linked.status === "completed";
        if (responderActive)
          incident.intensity = Math.max(
            0,
            incident.intensity - 0.05 * (0.5 + incident.severity),
          );
        else
          incident.intensity = Math.min(
            1.5,
            incident.intensity + 0.015 * (0.5 + incident.severity),
          );
        incident.damage = Math.min(
          1.5,
          incident.damage + incident.intensity * 0.0015,
        );

        if (
          incident.intensity >= 0.75 &&
          !incident.spreadTriggered &&
          dispatch
        ) {
          incident.spreadTriggered = true;
          const source = buildingById.get(incident.targetBuildingId);
          if (source) {
            const adjacent = buildings
              .filter(
                (building) =>
                  building.status === "occupied" &&
                  CARDINAL.some(
                    ([dx, dy]) =>
                      building.x === source.x + dx &&
                      building.y === source.y + dy,
                  ),
              )
              .sort((a, b) => a.id.localeCompare(b.id));
            for (const building of adjacent) {
              if (!this.hasActive("fire", building.id))
                this.createIncident(
                  "fire",
                  building,
                  Math.max(0.2, incident.severity * 0.5),
                  tick,
                  dispatch,
                );
            }
          }
        }

        if (responderActive && incident.intensity <= 0.01)
          this.resolve(incident, linked, tick, true);
        else if (incident.damage >= 1) {
          this.resolve(incident, linked, tick, false);
          if (linked.status !== "completed") onFireExpired?.(linked);
        }
      } else if (linked.status === "completed") {
        this.resolve(incident, linked, tick, true);
      }
    }
  }

  /**
   * 3R.7: resolves the active incident linked to a cancelled crash-response
   * job as failed, in incident-id order. A road removal settles a crash
   * response synchronously between ticks through this method; the
   * tick-start reconcile instead leaves resolution to advance() later in
   * that same tick. Returns true when an active incident was resolved.
   */
  resolveFailedJobIncident(serviceJobId: string, tick: number): boolean {
    const linked = this.activeRecords().filter(
      (incident) => incident.serviceJobId === serviceJobId,
    );
    if (linked.length === 0) return false;
    for (const incident of linked)
      this.resolve(incident, undefined, tick, false);
    return true;
  }

  /**
   * 3R.7 (audit F1): records a crash response that could not be dispatched at
   * creation — no occupied building anywhere to carry the incident record, or
   * no roadway anchor — as a failed outcome in the existing outcomes list, so
   * the crash is counted unanswered (visible in `recentOutcomeScore`, and
   * persisted with the outcomes) instead of being silently dropped.
   * `responseTicks` is 1, mirroring a same-tick failed resolution.
   */
  recordUnansweredCrashResponse(kind: IncidentKind): void {
    this.recordOutcome(kind, false, 1);
  }

  /** Remove incident records for a demolished target without changing recorded outcomes. */
  removeForBuilding(
    buildingId: string,
    serviceJobIds: ReadonlySet<string>,
  ): void {
    let removedTerminal = false;
    for (const incident of [...this.incidents.values()].sort((a, b) =>
      a.id.localeCompare(b.id),
    )) {
      if (
        incident.targetBuildingId === buildingId ||
        serviceJobIds.has(incident.serviceJobId)
      ) {
        if (!this.activeIncidentIds.delete(incident.id)) removedTerminal = true;
        this.incidents.delete(incident.id);
      }
    }
    if (removedTerminal) {
      this.terminalHistory = null;
      for (const incident of this.incidents.values())
        if (!this.activeIncidentIds.has(incident.id))
          this.recordTerminal(incident);
    }
  }

  getIncident(id: string): ServiceIncident | undefined {
    const incident = this.incidents.get(id);
    return incident ? copyIncident(incident) : undefined;
  }

  listIncidents(): ServiceIncident[] {
    return [...this.incidents.values()]
      .map((incident) => copyIncident(incident))
      .sort((a, b) => a.id.localeCompare(b.id));
  }

  private activeRecords(): MutableIncident[] {
    return [...this.activeIncidentIds]
      .sort((a, b) => a.localeCompare(b))
      .map((id) => this.incidents.get(id)!);
  }

  listActiveIncidents(): ServiceIncident[] {
    return this.activeRecords().map(copyIncident);
  }

  checkpointIncidents(): Readonly<{
    active: readonly ServiceIncident[];
    terminal: TerminalServiceHistory<ServiceIncident> | null;
  }> {
    return Object.freeze({
      active: Object.freeze(
        [...this.activeIncidentIds].map((id) =>
          Object.freeze(copyIncident(this.incidents.get(id)!)),
        ),
      ),
      terminal: this.terminalHistory,
    });
  }

  restoreCheckpointIncidents(
    checkpoint: ReturnType<IncidentSystem["checkpointIncidents"]>,
    outcomes: readonly IncidentOutcome[],
    rngState: number,
    nextId: number,
  ): void {
    this.restore(
      [...terminalServiceRows(checkpoint.terminal), ...checkpoint.active],
      outcomes,
      rngState,
      nextId,
    );
    this.terminalHistory = checkpoint.terminal;
  }

  private recordTerminal(incident: ServiceIncident): void {
    this.activeIncidentIds.delete(incident.id);
    this.terminalHistory = Object.freeze({
      row: Object.freeze(copyIncident(incident)),
      previous: this.terminalHistory,
    });
  }

  unresolvedLoad(kind: IncidentKind): number {
    let sum = 0;
    // Insertion order preserves the original summation order.
    for (const id of this.activeIncidentIds) {
      const incident = this.incidents.get(id)!;
      if (incident.kind === kind) sum += incident.severity;
    }
    return sum;
  }

  recentOutcomeScore(kind: IncidentKind): number {
    const relevant = this.outcomes.filter((outcome) => outcome.kind === kind);
    if (relevant.length === 0) return 0.5;
    return (
      relevant.reduce(
        (sum, outcome) =>
          sum +
          (outcome.success
            ? Math.max(0.5, 1 - outcome.responseTicks / 300)
            : 0),
        0,
      ) / relevant.length
    );
  }

  getRandomState(): number {
    return this.random.getState();
  }
  getNextIncidentId(): number {
    return this.nextIncidentId;
  }

  restore(
    incidents: readonly ServiceIncident[],
    outcomes: readonly IncidentOutcome[],
    rngState: number,
    nextIncidentId: number,
  ): void {
    if (!Number.isSafeInteger(nextIncidentId) || nextIncidentId < 1)
      throw new Error("invalid incident ID counter");
    const ids = new Set<string>();
    for (const incident of incidents) {
      if (ids.has(incident.id)) throw new Error("duplicate incident ID");
      ids.add(incident.id);
      const match = /^incident:([1-9]\d*)$/.exec(incident.id);
      if (
        match &&
        (!Number.isSafeInteger(Number(match[1])) ||
          Number(match[1]) >= nextIncidentId)
      )
        throw new Error("invalid incident ID counter");
    }
    this.incidents.clear();
    this.activeIncidentIds.clear();
    this.terminalHistory = null;
    this.restoredExpiredFireJobs = [];
    for (const incident of incidents) {
      this.incidents.set(incident.id, copyIncident(incident));
      if (incident.status === "active") this.activeIncidentIds.add(incident.id);
      else {
        this.recordTerminal(incident);
        if (
          incident.kind === "fire" &&
          incident.damage >= 1 &&
          incident.intensity > 0.01
        )
          this.restoredExpiredFireJobs.push(incident.serviceJobId);
      }
    }
    this.restoredExpiredFireJobs.sort((a, b) => a.localeCompare(b));
    this.outcomes.length = 0;
    this.outcomes.push(
      ...outcomes
        .slice(-MAX_INCIDENT_OUTCOMES)
        .map((outcome) => ({ ...outcome })),
    );
    this.random.setState(rngState);
    this.nextIncidentId = nextIncidentId;
  }

  /** Old saves can contain a resolved fire whose dispatch job never retired. */
  takeRestoredExpiredFireJobs(): readonly string[] {
    const pending = this.restoredExpiredFireJobs;
    this.restoredExpiredFireJobs = [];
    return pending;
  }

  snapshotOutcomes(): IncidentOutcome[] {
    return this.outcomes.map((outcome) => ({ ...outcome }));
  }

  private hasActive(kind: IncidentKind, buildingId: string): boolean {
    for (const id of this.activeIncidentIds) {
      const incident = this.incidents.get(id)!;
      if (incident.kind === kind && incident.targetBuildingId === buildingId)
        return true;
    }
    return false;
  }

  private resolve(
    incident: MutableIncident,
    job: ServiceJob | undefined,
    tick: number,
    success: boolean,
  ): void {
    incident.status = "resolved";
    this.recordTerminal(incident);
    const responseTicks = Math.max(
      1,
      (job?.arrivalTick ?? job?.completionTick ?? tick) - incident.createdTick,
    );
    this.recordOutcome(incident.kind, success, responseTicks);
  }

  private recordOutcome(
    kind: IncidentKind,
    success: boolean,
    responseTicks: number,
  ): void {
    this.outcomes.push({ kind, success, responseTicks });
    while (this.outcomes.length > MAX_INCIDENT_OUTCOMES) this.outcomes.shift();
  }
}
