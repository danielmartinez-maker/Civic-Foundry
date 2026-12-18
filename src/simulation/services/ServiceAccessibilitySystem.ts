import { SERVICE_DEFINITIONS, type ServiceDepartment } from '../../data/services.ts';
import type { Building } from '../buildings/BuildingSystem.ts';
import type { ServiceFacility, ServiceFacilitySystem } from './ServiceFacilitySystem.ts';
import type { TransportationEdge, TransportationGraph } from '../traffic/TransportationGraph.ts';
import type { PathfindingSystem, RouteLookup, RouteResult } from '../traffic/PathfindingSystem.ts';

import type { BuildingServiceDemand, ServiceAccessInputs } from './ServiceDemandSystem.ts';
import type { ServiceJob } from './ServiceDispatchSystem.ts';

type DistrictService = {
  facilities: number;
  staff: number;
  effectiveCapacity: number;
  measuredDemand: number;
  weightedAccess: number;
  waitingCalls: number;
  localCalls: number;
  servingOtherDistricts: number;
  servedFromOtherDistricts: number;
};

export type ServiceDistrictDepartment = Readonly<
  Omit<DistrictService, "weightedAccess"> & { coverage: number | null }
>;

type ServiceDistrictDepartments<T> = Record<ServiceDepartment, T>;

export type ServiceDistrictReport = Readonly<{
  districtId: string;
  occupiedBuildings: number;
  unassessedBuildings: number;
  departments: Readonly<ServiceDistrictDepartments<ServiceDistrictDepartment>>;
}>;

function districtDepartments<T>(
  make: (department: ServiceDepartment) => T,
): ServiceDistrictDepartments<T> {
  return {
    fire: make("fire"),
    police: make("police"),
    healthcare: make("healthcare"),
    education: make("education"),
    garbage: make("garbage"),
  };
}

const SERVICE_DISTRICT_DEPARTMENTS = [
  "fire",
  "police",
  "healthcare",
  "education",
  "garbage",
] as const;
const byStableId = (a: { id: string }, b: { id: string }): number =>
  a.id < b.id ? -1 : a.id > b.id ? 1 : 0;

export function deriveServiceDistrictReports(
  input: Readonly<{
    districtIds: readonly string[];
    districtAt: (x: number, y: number) => string | null;
    buildings: readonly Building[];
    facilities: readonly (ServiceFacility &
      Readonly<{ staff: number; effectiveCapacity: number }>)[];
    activeJobs: readonly ServiceJob[];
    demand: Readonly<Record<string, BuildingServiceDemand>>;
    access: Readonly<Record<string, ServiceAccessInputs>>;
  }>,
): readonly ServiceDistrictReport[] {
  const districts = new Map<string, {
    districtId: string;
    occupiedBuildings: number;
    unassessedBuildings: number;
    departments: ServiceDistrictDepartments<DistrictService>;
  }>();
  for (const districtId of input.districtIds) {
    districts.set(districtId, {
      districtId,
      occupiedBuildings: 0,
      unassessedBuildings: 0,
      departments: districtDepartments<DistrictService>(() => ({
        facilities: 0,
        staff: 0,
        effectiveCapacity: 0,
        measuredDemand: 0,
        weightedAccess: 0,
        waitingCalls: 0,
        localCalls: 0,
        servingOtherDistricts: 0,
        servedFromOtherDistricts: 0,
      })),
    });
  }
  const buildingDistricts = new Map<string, string>();
  for (const building of [...input.buildings].sort(byStableId)) {
    if (building.status !== "occupied") continue;
    const id = input.districtAt(building.x, building.y);
    const district = id === null ? undefined : districts.get(id);
    if (!district) continue;
    buildingDistricts.set(building.id, district.districtId);
    district.occupiedBuildings++;
    const demand = input.demand[building.id];
    const access = input.access[building.id];
    if (!demand || !access) {
      district.unassessedBuildings++;
      continue;
    }
    for (const department of SERVICE_DISTRICT_DEPARTMENTS) {
      const measured = access[department];
      const load =
        department === "education"
          ? demand.educationStudents
          : demand[department];
      if (
        measured === undefined ||
        !Number.isFinite(measured) ||
        !Number.isFinite(load) ||
        load <= 0
      )
        continue;
      const row = district.departments[department];
      row.measuredDemand += load;
      row.weightedAccess += load * clamp01(measured);
    }
  }
  const facilityDistricts = new Map<string, string>();
  for (const facility of [...input.facilities].sort(byStableId)) {
    const id = input.districtAt(facility.x, facility.y);
    const district = id === null ? undefined : districts.get(id);
    if (!district) continue;
    facilityDistricts.set(facility.id, district.districtId);
    const row = district.departments[facility.department];
    row.facilities++;
    row.staff += facility.staff;
    row.effectiveCapacity += facility.effectiveCapacity;
  }
  for (const job of input.activeJobs) {
    const targetId = buildingDistricts.get(job.targetBuildingId);
    const target = targetId === undefined ? undefined : districts.get(targetId);
    if (!target) continue;
    const row = target.departments[job.department];
    if (job.status === "waiting") {
      row.waitingCalls++;
      continue;
    }
    if (
      job.status === "completed" ||
      job.status === "failed" ||
      !job.assignedFacilityId
    )
      continue;
    const sourceId = facilityDistricts.get(job.assignedFacilityId);
    const source = sourceId === undefined ? undefined : districts.get(sourceId);
    if (!source) continue;
    if (sourceId === targetId) row.localCalls++;
    else {
      row.servedFromOtherDistricts++;
      source.departments[job.department].servingOtherDistricts++;
    }
  }
  return Object.freeze(
    [...districts.values()].map((district) =>
      Object.freeze({
        districtId: district.districtId,
        occupiedBuildings: district.occupiedBuildings,
        unassessedBuildings: district.unassessedBuildings,
        departments: Object.freeze(
          districtDepartments((department) => {
            const { weightedAccess, ...metrics } =
              district.departments[department];
            return Object.freeze({
              ...metrics,
              coverage:
                metrics.measuredDemand > 0
                  ? clamp01(weightedAccess / metrics.measuredDemand)
                  : null,
            });
          }),
        ),
      }),
    ),
  );
}

export type ServiceAccessResult = Readonly<{
  department: ServiceDepartment;
  facilityId: string | null;
  reachable: boolean;
  travelTicks: number;
  candidateCostTicks: number;
  accessibility: number;
  capacityFactor: number;
  serviceAccess: number;
  routeEdgeIds: readonly string[];
}>;

export type ServiceAccessibilityOptions = Readonly<{
  /** Absolute committed workload units at each facility, not a normalized ratio. */
  utilizationByFacility?: Readonly<Record<string, number>>;
  predictedIntersectionDelayTicks?: (edgeIds: readonly string[]) => number;
  costKey?: string;
  routeLookup?: RouteLookup;
}>;

const MAX_USEFUL_TRAVEL: Readonly<Record<ServiceDepartment, number>> = Object.freeze({
  fire: 180,
  police: 220,
  healthcare: 240,
  education: 300,
  garbage: 300,
});

const CARDINAL = [[0, -1], [1, 0], [0, 1], [-1, 0]] as const;
const clamp01 = (value: number): number => Math.max(0, Math.min(1, Number.isFinite(value) ? value : 0));

export class ServiceAccessibilitySystem {
  evaluateBuilding(
    department: ServiceDepartment,
    building: Building,
    localDemand: number,
    facilities: ServiceFacilitySystem,
    graph: TransportationGraph,
    pathfinding: PathfindingSystem,
    edgeCost: (edge: TransportationEdge) => number,
    options: ServiceAccessibilityOptions = {},
  ): ServiceAccessResult {
    const targetNodes = this.accessNodes(graph, building.x, building.y);
    if (targetNodes.length === 0) return this.unreachable(department);
    const candidates = facilities.listFacilities().filter((facility) => facility.department === department);
    let best: ServiceAccessResult | null = null;
    for (const facility of candidates) {
      const facilityNodes = this.accessNodes(graph, facility.x, facility.y);
      if (facilityNodes.length === 0) continue;
      const route = this.bestRoute(graph, pathfinding, facilityNodes, targetNodes, edgeCost, options.costKey, options.routeLookup);
      if (!route) continue;
      const definition = SERVICE_DEFINITIONS[facility.type];
      const intersectionDelay = Math.max(0, options.predictedIntersectionDelayTicks?.(route.edgeIds) ?? 0);
      const turnaround = department === 'education' ? 0 : definition.dispatchTurnaroundTicks / facilities.fundingEffectiveness(department);
      const candidateCostTicks = route.totalCost + intersectionDelay + turnaround;
      const accessibility = clamp01(1 - route.totalCost / MAX_USEFUL_TRAVEL[department]);
      const effectiveCapacity = facilities.effectiveCapacity(facility.id);
      const committed = Math.max(0, Number.isFinite(options.utilizationByFacility?.[facility.id]) ? options.utilizationByFacility?.[facility.id] ?? 0 : 0);
      const availableCapacity = Math.max(0, effectiveCapacity - committed);
      const capacityFactor = localDemand <= 0 ? 1 : clamp01(availableCapacity / localDemand);
      const result: ServiceAccessResult = Object.freeze({
        department,
        facilityId: facility.id,
        reachable: true,
        travelTicks: route.totalCost,
        candidateCostTicks,
        accessibility,
        capacityFactor,
        serviceAccess: accessibility * capacityFactor,
        routeEdgeIds: Object.freeze([...route.edgeIds]),
      });
      if (!best || result.candidateCostTicks < best.candidateCostTicks - 1e-9
        || (Math.abs(result.candidateCostTicks - best.candidateCostTicks) <= 1e-9 && (result.facilityId ?? '').localeCompare(best.facilityId ?? '') < 0)) {
        best = result;
      }
    }
    return best ?? this.unreachable(department);
  }

  accessNodes(graph: TransportationGraph, x: number, y: number): string[] {
    return CARDINAL
      .map(([dx, dy]) => graph.findNodeAt(x + dx, y + dy)?.id)
      .filter((id): id is string => id !== undefined)
      .sort();
  }

  private bestRoute(
    graph: TransportationGraph,
    pathfinding: PathfindingSystem,
    starts: readonly string[],
    ends: readonly string[],
    edgeCost: (edge: TransportationEdge) => number,
    costKey?: string,
    routeLookup?: RouteLookup,
  ): RouteResult | null {
    let best: RouteResult | null = null;
    for (const start of starts) {
      for (const end of ends) {
        const route = routeLookup ? routeLookup(start, end) : pathfinding.findRoute(graph, start, end, {
          edgeCost,
          ...(costKey !== undefined ? { costKey } : {}),
        });
        if (!route) continue;
        if (!best || route.totalCost < best.totalCost - 1e-9
          || (Math.abs(route.totalCost - best.totalCost) <= 1e-9 && route.edgeIds.join('|').localeCompare(best.edgeIds.join('|')) < 0)) best = route;
      }
    }
    return best;
  }

  private unreachable(department: ServiceDepartment): ServiceAccessResult {
    return Object.freeze({
      department,
      facilityId: null,
      reachable: false,
      travelTicks: Number.POSITIVE_INFINITY,
      candidateCostTicks: Number.POSITIVE_INFINITY,
      accessibility: 0,
      capacityFactor: 0,
      serviceAccess: 0,
      routeEdgeIds: Object.freeze([]),
    });
  }
}
