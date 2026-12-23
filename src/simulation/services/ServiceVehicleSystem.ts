import {
  SERVICE_DEFINITIONS,
  type ServiceDepartment,
  type ServiceVehicleType,
} from "../../data/services.ts";
import type {
  ServiceFacility,
  ServiceFacilitySystem,
} from "./ServiceFacilitySystem.ts";
import type {
  RoutePlanner,
  RouteResult,
  PathfindingSystem,
} from "../traffic/PathfindingSystem.ts";
import type { IntersectionSystem } from "../traffic/IntersectionSystem.ts";
import type {
  TransportationEdge,
  TransportationGraph,
} from "../traffic/TransportationGraph.ts";

export type ServiceVehicleState =
  | "idle"
  | "outbound"
  | "servicing"
  | "returning"
  | "recovering"
  | "unavailable";

/**
 * 4R.4 dispatch chain, installed by the live core only. Scene service time and
 * post-call recovery (restock, clean, refuel) come from the incident and the
 * crew's institution; without a policy the legacy fixed 10-tick scene applies.
 */
export type ServiceOperationsPolicy = Readonly<{
  sceneServiceTicks(vehicle: ServiceVehicle, jobId: string): number;
  recoveryTicks(vehicle: ServiceVehicle): number;
}>;

export type ServiceVehicle = Readonly<{
  id: string;
  facilityId: string;
  department: ServiceDepartment;
  vehicleType: ServiceVehicleType;
  currentJobId: string | null;
  edgeIds: readonly string[];
  returnEdgeIds: readonly string[];
  currentEdgeIndex: number;
  edgeProgressTicks: number;
  currentSpeed: number;
  state: ServiceVehicleState;
  accumulatedDelayTicks: number;
  currentNodeId: string | null;
  destinationNodeId: string | null;
  homeNodeId: string | null;
  queuedNodeId?: string;
  serviceRemainingTicks: number;
}>;

type MutableVehicle = {
  id: string;
  facilityId: string;
  department: ServiceDepartment;
  vehicleType: ServiceVehicleType;
  currentJobId: string | null;
  edgeIds: string[];
  returnEdgeIds: string[];
  currentEdgeIndex: number;
  edgeProgressTicks: number;
  currentSpeed: number;
  state: ServiceVehicleState;
  accumulatedDelayTicks: number;
  currentNodeId: string | null;
  destinationNodeId: string | null;
  homeNodeId: string | null;
  queuedNodeId?: string;
  serviceRemainingTicks: number;
};

export type ServiceVehicleEvent = Readonly<{
  type: "arrived" | "returning" | "completed" | "failed";
  vehicleId: string;
  jobId: string;
}>;

const isEmergency = (type: ServiceVehicleType): boolean =>
  type !== "garbage_truck";

export class ServiceVehicleSystem {
  private readonly vehicles = new Map<string, MutableVehicle>();
  private operations: ServiceOperationsPolicy | null = null;

  setOperationsPolicy(policy: ServiceOperationsPolicy | null): void {
    this.operations = policy;
  }

  syncFleet(facilities: ServiceFacilitySystem): void {
    const valid = new Set<string>();
    for (const facility of facilities.listFacilities()) {
      if (!SERVICE_DEFINITIONS[facility.type].vehicleType) continue;
      this.syncFacility(
        facility,
        facilities.activeVehicleCount(facility.id),
        valid,
      );
    }
    for (const id of [...this.vehicles.keys()])
      if (!valid.has(id)) this.vehicles.delete(id);
  }

  /** Reconcile only this facility's slots. Busy and recovering units retain their identity and progress. */
  syncFacilityAvailability(
    facilityId: string,
    facilities: ServiceFacilitySystem,
  ): void {
    const facility = facilities.getFacility(facilityId);
    if (facility)
      this.syncFacility(facility, facilities.activeVehicleCount(facilityId));
  }

  private syncFacility(
    facility: ServiceFacility,
    active: number,
    valid?: Set<string>,
  ): void {
    const definition = SERVICE_DEFINITIONS[facility.type];
    if (!definition.vehicleType) return;
    for (let i = 1; i <= definition.baseVehicleCount; i++) {
      const id = `service-vehicle:${facility.id}:${i}`;
      valid?.add(id);
      const existing = this.vehicles.get(id);
      const shouldBeAvailable = i <= active;
      if (!existing) {
        this.vehicles.set(id, {
          id,
          facilityId: facility.id,
          department: facility.department,
          vehicleType: definition.vehicleType,
          currentJobId: null,
          edgeIds: [],
          returnEdgeIds: [],
          currentEdgeIndex: 0,
          edgeProgressTicks: 0,
          currentSpeed: 0,
          state: shouldBeAvailable ? "idle" : "unavailable",
          accumulatedDelayTicks: 0,
          currentNodeId: null,
          destinationNodeId: null,
          homeNodeId: null,
          serviceRemainingTicks: 0,
        });
      } else if (
        existing.currentJobId === null &&
        existing.state !== "recovering"
      ) {
        existing.state = shouldBeAvailable ? "idle" : "unavailable";
      }
    }
  }

  retireIdleFacility(facilityId: string): void {
    const owned = [...this.vehicles.values()].filter(
      (vehicle) => vehicle.facilityId === facilityId,
    );
    if (
      owned.some(
        (vehicle) =>
          vehicle.currentJobId !== null ||
          (vehicle.state !== "idle" && vehicle.state !== "unavailable"),
      )
    ) {
      throw new Error("cannot retire an active service vehicle");
    }
    for (const vehicle of owned) this.vehicles.delete(vehicle.id);
  }

  listVehicles(): ServiceVehicle[] {
    return [...this.vehicles.values()]
      .map((vehicle) => this.copy(vehicle))
      .sort((a, b) => a.id.localeCompare(b.id));
  }

  getVehicle(id: string): ServiceVehicle | undefined {
    const vehicle = this.vehicles.get(id);
    return vehicle ? this.copy(vehicle) : undefined;
  }

  restore(vehicles: readonly ServiceVehicle[]): void {
    this.vehicles.clear();
    for (const vehicle of vehicles) {
      const restored: MutableVehicle = {
        ...vehicle,
        edgeIds: [...vehicle.edgeIds],
        returnEdgeIds: [...vehicle.returnEdgeIds],
      };
      this.vehicles.set(restored.id, restored);
    }
  }

  /** Reset vehicles assigned to jobs removed with their target buildings. */
  removeJobs(
    jobIds: readonly string[],
    intersections: IntersectionSystem,
  ): void {
    if (jobIds.length === 0) return;
    const removed = new Set(jobIds);
    for (const vehicle of [...this.vehicles.values()].sort((a, b) =>
      a.id.localeCompare(b.id),
    )) {
      if (vehicle.currentJobId === null || !removed.has(vehicle.currentJobId))
        continue;
      intersections.removeVehicle(vehicle.id);
      this.resetIdle(vehicle);
    }
  }

  availableVehicleIds(facilityId: string): string[] {
    return [...this.vehicles.values()]
      .filter(
        (vehicle) =>
          vehicle.facilityId === facilityId &&
          vehicle.state === "idle" &&
          vehicle.currentJobId === null,
      )
      .map((vehicle) => vehicle.id)
      .sort();
  }

  /**
   * 3R.7 crash-response recall: sends a vehicle assigned to a cancelled job
   * back to its home node from wherever it is now (outbound or on scene),
   * rerouting on the current graph because the original return leg assumed
   * the crash roadway still exists. A vehicle whose current node or home
   * node has vanished from the graph (demolished roadway under it) is reset
   * idle, exactly as a failed route is. Returns false when the vehicle has
   * no active job to recall from.
   */
  recallToHome(
    vehicleId: string,
    graph: TransportationGraph,
    pathfinding: PathfindingSystem,
    edgeCost: (edge: TransportationEdge) => number,
    tick: number,
    intersections: IntersectionSystem,
  ): boolean {
    const vehicle = this.vehicles.get(vehicleId);
    if (!vehicle || vehicle.currentJobId === null) return false;
    if (vehicle.state !== "outbound" && vehicle.state !== "servicing")
      return false;
    intersections.removeVehicle(vehicle.id);
    delete vehicle.queuedNodeId;
    const start = vehicle.currentNodeId ?? vehicle.destinationNodeId;
    const home = vehicle.homeNodeId;
    if (!start || !home || !graph.getNode(start) || !graph.getNode(home)) {
      this.resetIdle(vehicle);
      return true;
    }
    if (start === home) {
      this.resetIdle(vehicle);
      return true;
    }
    const reroute = pathfinding.findRoute(graph, start, home, {
      edgeCost: (edge) => this.edgeTravelTicks(vehicle, edge, edgeCost),
      costKey: `service-recall:${vehicle.vehicleType}:${Math.floor(tick / 10)}`,
    });
    if (!reroute || reroute.edgeIds.length === 0) {
      this.resetIdle(vehicle);
      return true;
    }
    vehicle.state = "returning";
    vehicle.edgeIds = [];
    vehicle.returnEdgeIds = [...reroute.edgeIds];
    vehicle.currentEdgeIndex = 0;
    vehicle.edgeProgressTicks = 0;
    vehicle.serviceRemainingTicks = 0;
    return true;
  }

  /**
   * Road-change route repair: a demolished road can strand edge ids in a
   * vehicle's travelled outbound leg or its not-yet-driven return leg,
   * which step()'s ensureValidRoute never rechecks (it only validates the
   * route slice ahead of the current edge index), while a save validates
   * every edge a vehicle names. Repairs run in sorted vehicle order and
   * never touch dispatch/job state: no job is cancelled, completed, or
   * reassigned here. Outbound vehicles reroute to their destination; one
   * whose destination is unreachable from its current node fails its leg
   * exactly as step()'s ensureValidRoute failure does (vehicle reset home
   * idle, naming no edges — an empty leg would read as arrived and
   * teleport it to the scene), and its job id is returned for the caller
   * to disposition. Servicing vehicles keep their scene work
   * with a cleared outbound leg and a rerouted return leg; returning
   * vehicles reroute home (or, when no route home exists, clear the
   * return leg and snap `currentNodeId` to the home node, so the next
   * step's finishLeg completes the call); idle,
   * recovering, and unavailable vehicles simply clear stale edge lists.
   * Vehicles naming only live edges are untouched.
   */
  repairRoutesAfterRoadChange(
    graph: TransportationGraph,
    pathfinding: PathfindingSystem,
    edgeCost: (edge: TransportationEdge) => number,
    tick: number,
    intersections: IntersectionSystem,
  ): readonly string[] {
    const failedOutboundJobIds: string[] = [];
    for (const vehicle of [...this.vehicles.values()].sort((a, b) =>
      a.id.localeCompare(b.id),
    )) {
      const namesMissingEdge = [
        ...vehicle.edgeIds,
        ...vehicle.returnEdgeIds,
      ].some((edgeId) => !graph.getEdge(edgeId));
      const queuedAtMissingNode =
        vehicle.queuedNodeId !== undefined &&
        !graph.getNode(vehicle.queuedNodeId);
      const lostLocalDeparture =
        vehicle.state === "outbound" &&
        vehicle.edgeIds.length === 0 &&
        vehicle.homeNodeId === vehicle.destinationNodeId &&
        (!vehicle.homeNodeId || !graph.getNode(vehicle.homeNodeId));
      if (!namesMissingEdge && !queuedAtMissingNode && !lostLocalDeparture)
        continue;
      intersections.removeVehicle(vehicle.id);
      delete vehicle.queuedNodeId;
      if (vehicle.state === "servicing") {
        vehicle.edgeIds = [];
        vehicle.returnEdgeIds = this.findRouteOrEmpty(
          vehicle,
          graph,
          pathfinding,
          edgeCost,
          tick,
          vehicle.destinationNodeId,
          vehicle.homeNodeId,
        );
        continue;
      }
      if (vehicle.state === "outbound") {
        const start = vehicle.currentNodeId ?? vehicle.homeNodeId;
        const outboundRoute = this.findRouteOrEmpty(
          vehicle,
          graph,
          pathfinding,
          edgeCost,
          tick,
          start,
          vehicle.destinationNodeId,
        );
        if (outboundRoute.length === 0) {
          // Destination unreachable: fail the leg (vehicle reset home,
          // naming no edges) instead of clearing it — step() reads an
          // empty route at the current index as arrival and would
          // teleport the vehicle to the scene it never reached.
          const jobId = vehicle.currentJobId;
          this.resetIdle(vehicle);
          if (jobId !== null) failedOutboundJobIds.push(jobId);
          continue;
        }
        vehicle.edgeIds = outboundRoute;
        vehicle.returnEdgeIds = this.findRouteOrEmpty(
          vehicle,
          graph,
          pathfinding,
          edgeCost,
          tick,
          vehicle.destinationNodeId,
          vehicle.homeNodeId,
        );
        vehicle.currentEdgeIndex = 0;
        vehicle.edgeProgressTicks = 0;
        continue;
      }
      if (vehicle.state === "returning") {
        const start = vehicle.currentNodeId ?? vehicle.homeNodeId;
        const rerouted = this.findRouteOrEmpty(
          vehicle,
          graph,
          pathfinding,
          edgeCost,
          tick,
          start,
          vehicle.homeNodeId,
        );
        vehicle.edgeIds = [];
        vehicle.returnEdgeIds = rerouted;
        vehicle.currentEdgeIndex = 0;
        vehicle.edgeProgressTicks = 0;
        vehicle.serviceRemainingTicks = 0;
        if (rerouted.length === 0 && vehicle.homeNodeId)
          vehicle.currentNodeId = vehicle.homeNodeId;
        continue;
      }
      vehicle.edgeIds = [];
      vehicle.returnEdgeIds = [];
      vehicle.currentEdgeIndex = 0;
      vehicle.edgeProgressTicks = 0;
    }
    return failedOutboundJobIds;
  }

  private findRouteOrEmpty(
    vehicle: MutableVehicle,
    graph: TransportationGraph,
    pathfinding: PathfindingSystem,
    edgeCost: (edge: TransportationEdge) => number,
    tick: number,
    start: string | null,
    end: string | null,
  ): string[] {
    if (!start || !end || !graph.getNode(start) || !graph.getNode(end))
      return [];
    const route = pathfinding.findRoute(graph, start, end, {
      edgeCost: (edge) => this.edgeTravelTicks(vehicle, edge, edgeCost),
      costKey: `service-road-repair:${vehicle.vehicleType}:${Math.floor(tick / 10)}`,
    });
    return route && route.edgeIds.length > 0 ? [...route.edgeIds] : [];
  }

  dispatchVehicle(
    vehicleId: string,
    jobId: string,
    outbound: RouteResult,
    returnRoute: RouteResult,
    homeNodeId: string,
    destinationNodeId: string,
  ): boolean {
    const vehicle = this.vehicles.get(vehicleId);
    if (
      !vehicle ||
      vehicle.state !== "idle" ||
      vehicle.currentJobId !== null ||
      ((outbound.edgeIds.length === 0 || returnRoute.edgeIds.length === 0) &&
        (homeNodeId !== destinationNodeId ||
          outbound.edgeIds.length !== 0 ||
          returnRoute.edgeIds.length !== 0 ||
          outbound.nodeIds.length !== 1 ||
          outbound.nodeIds[0] !== homeNodeId ||
          returnRoute.nodeIds.length !== 1 ||
          returnRoute.nodeIds[0] !== homeNodeId))
    )
      return false;
    vehicle.currentJobId = jobId;
    vehicle.edgeIds = [...outbound.edgeIds];
    vehicle.returnEdgeIds = [...returnRoute.edgeIds];
    vehicle.currentEdgeIndex = 0;
    vehicle.edgeProgressTicks = 0;
    vehicle.currentSpeed = 0;
    vehicle.state = "outbound";
    vehicle.accumulatedDelayTicks = 0;
    vehicle.currentNodeId = homeNodeId;
    vehicle.homeNodeId = homeNodeId;
    vehicle.destinationNodeId = destinationNodeId;
    vehicle.serviceRemainingTicks = 0;
    delete vehicle.queuedNodeId;
    return true;
  }

  step(
    graph: TransportationGraph,
    intersections: IntersectionSystem,
    pathfinding: PathfindingSystem,
    edgeCost: (edge: TransportationEdge) => number,
    tick: number,
  ): ServiceVehicleEvent[] {
    const events: ServiceVehicleEvent[] = [];

    for (const vehicle of this.vehicles.values()) {
      const wasQueued = vehicle.queuedNodeId !== undefined;
      if (wasQueued) vehicle.accumulatedDelayTicks++;
      if (
        (vehicle.state === "outbound" || vehicle.state === "returning") &&
        !this.ensureValidRoute(vehicle, graph, pathfinding, edgeCost, tick)
      ) {
        if (vehicle.currentJobId)
          events.push({
            type: "failed",
            vehicleId: vehicle.id,
            jobId: vehicle.currentJobId,
          });
        intersections.removeVehicle(vehicle.id);
        this.resetIdle(vehicle);
      } else if (wasQueued && !vehicle.queuedNodeId) {
        // Rerouted away from its turn: an entry left behind would block the
        // junction and make the save impossible to load.
        intersections.removeVehicle(vehicle.id);
      }
    }

    for (const nodeId of Object.keys(intersections.snapshot()).sort()) {
      for (const vehicleId of intersections.stepNode(graph, nodeId, tick)) {
        const vehicle = this.vehicles.get(vehicleId);
        if (!vehicle || !vehicle.queuedNodeId) continue;
        vehicle.currentEdgeIndex++;
        vehicle.edgeProgressTicks = 0;
        vehicle.currentNodeId = vehicle.queuedNodeId;
        delete vehicle.queuedNodeId;
        intersections.removeVehicle(vehicleId);
      }
    }

    for (const vehicle of [...this.vehicles.values()].sort((a, b) =>
      a.id.localeCompare(b.id),
    )) {
      if (vehicle.state === "recovering") {
        vehicle.serviceRemainingTicks--;
        if (vehicle.serviceRemainingTicks <= 0) {
          vehicle.serviceRemainingTicks = 0;
          vehicle.state = "idle";
        }
        continue;
      }
      if (vehicle.state === "servicing") {
        vehicle.serviceRemainingTicks--;
        if (vehicle.serviceRemainingTicks <= 0 && vehicle.currentJobId) {
          vehicle.state = "returning";
          vehicle.currentEdgeIndex = 0;
          vehicle.edgeProgressTicks = 0;
          vehicle.currentNodeId = vehicle.destinationNodeId;
          delete vehicle.queuedNodeId;
          events.push({
            type: "returning",
            vehicleId: vehicle.id,
            jobId: vehicle.currentJobId,
          });
        }
        continue;
      }
      if (vehicle.state !== "outbound" && vehicle.state !== "returning")
        continue;
      if (vehicle.queuedNodeId) continue;
      const route =
        vehicle.state === "outbound" ? vehicle.edgeIds : vehicle.returnEdgeIds;
      const edgeId = route[vehicle.currentEdgeIndex];
      if (!edgeId) {
        this.finishLeg(vehicle, events);
        continue;
      }
      const edge = graph.getEdge(edgeId);
      if (!edge) continue;
      const travelTicks = this.edgeTravelTicks(vehicle, edge, edgeCost);
      vehicle.currentSpeed = edge.lengthCells / Math.max(0.1, travelTicks / 10);
      vehicle.edgeProgressTicks++;
      if (vehicle.edgeProgressTicks + 1e-9 < travelTicks) continue;
      vehicle.currentNodeId = edge.to;
      const isLast = vehicle.currentEdgeIndex >= route.length - 1;
      if (isLast) {
        this.finishLeg(vehicle, events);
        continue;
      }
      const isIntersection = graph.outgoingEdges(edge.to).length > 2;
      if (isIntersection) {
        vehicle.queuedNodeId = edge.to;
        vehicle.edgeProgressTicks = travelTicks;
        const nextEdgeId = route[vehicle.currentEdgeIndex + 1];
        intersections.enqueue(
          edge.to,
          edge.id,
          {
            vehicleId: vehicle.id,
            travelerWeight: vehicle.vehicleType === "garbage_truck" ? 2 : 1,
            queuedTick: tick,
            priority: isEmergency(vehicle.vehicleType) ? "emergency" : "normal",
          },
          nextEdgeId,
        );
      } else {
        vehicle.currentEdgeIndex++;
        vehicle.edgeProgressTicks = 0;
      }
    }
    return events;
  }

  /** Lets vehicles that lose time go another way if that is clearly better. */
  divertVehicles(planner: RoutePlanner): void {
    for (const vehicle of this.vehicles.values()) {
      if (
        (vehicle.state !== "outbound" && vehicle.state !== "returning") ||
        vehicle.queuedNodeId !== undefined
      )
        continue;
      const leg = vehicle.state === "outbound" ? "edgeIds" : "returnEdgeIds";
      const edges = planner.divertedEdges(
        vehicle[leg].slice(vehicle.currentEdgeIndex),
        vehicle.edgeProgressTicks,
        {
          weight: vehicle.vehicleType === "garbage_truck" ? 2 : 1,
          queues: true,
          hasSiren: isEmergency(vehicle.vehicleType),
          isPrivate: false,
        },
      );
      if (edges)
        vehicle[leg] = [
          ...vehicle[leg].slice(0, vehicle.currentEdgeIndex + 1),
          ...edges,
        ];
    }
  }

  edgeLoads(): Record<string, number> {
    const result: Record<string, number> = {};
    for (const vehicle of this.vehicles.values()) {
      if (vehicle.state !== "outbound" && vehicle.state !== "returning")
        continue;
      const route =
        vehicle.state === "outbound" ? vehicle.edgeIds : vehicle.returnEdgeIds;
      const edgeId = route[vehicle.currentEdgeIndex];
      if (!edgeId) continue;
      result[edgeId] =
        (result[edgeId] ?? 0) +
        (vehicle.vehicleType === "garbage_truck" ? 2 : 1);
    }
    return result;
  }

  private ensureValidRoute(
    vehicle: MutableVehicle,
    graph: TransportationGraph,
    pathfinding: PathfindingSystem,
    edgeCost: (edge: TransportationEdge) => number,
    tick: number,
  ): boolean {
    const route =
      vehicle.state === "outbound" ? vehicle.edgeIds : vehicle.returnEdgeIds;
    if (vehicle.state === "outbound" && route.length === 0)
      return (
        vehicle.homeNodeId !== null &&
        vehicle.homeNodeId === vehicle.destinationNodeId &&
        vehicle.currentNodeId === vehicle.homeNodeId &&
        graph.getNode(vehicle.homeNodeId) !== undefined
      );
    if (
      route.slice(vehicle.currentEdgeIndex).every((edgeId) => {
        const edge = graph.getEdge(edgeId);
        return (
          edge !== undefined &&
          Number.isFinite(this.edgeTravelTicks(vehicle, edge, edgeCost))
        );
      })
    )
      return true;
    const start = vehicle.currentNodeId;
    const end =
      vehicle.state === "outbound"
        ? vehicle.destinationNodeId
        : vehicle.homeNodeId;
    if (!start || !end || !graph.getNode(start) || !graph.getNode(end))
      return false;
    const reroute = pathfinding.findRoute(graph, start, end, {
      edgeCost: (edge) => this.edgeTravelTicks(vehicle, edge, edgeCost),
      costKey: `service-reroute:${vehicle.vehicleType}:${Math.floor(tick / 10)}`,
    });
    if (!reroute || reroute.edgeIds.length === 0) return false;
    if (vehicle.state === "outbound") vehicle.edgeIds = [...reroute.edgeIds];
    else vehicle.returnEdgeIds = [...reroute.edgeIds];
    vehicle.currentEdgeIndex = 0;
    vehicle.edgeProgressTicks = 0;
    delete vehicle.queuedNodeId;
    return true;
  }

  private edgeTravelTicks(
    vehicle: MutableVehicle,
    edge: TransportationEdge,
    edgeCost: (edge: TransportationEdge) => number,
  ): number {
    const raw = Math.max(edge.freeFlowTicks, edgeCost(edge));
    if (!isEmergency(vehicle.vehicleType)) return raw;
    return edge.freeFlowTicks + (raw - edge.freeFlowTicks) * 0.55;
  }

  private finishLeg(
    vehicle: MutableVehicle,
    events: ServiceVehicleEvent[],
  ): void {
    const jobId = vehicle.currentJobId;
    if (!jobId) return;
    if (vehicle.state === "outbound") {
      vehicle.state = "servicing";
      vehicle.currentEdgeIndex = 0;
      vehicle.edgeProgressTicks = 0;
      vehicle.currentNodeId = vehicle.destinationNodeId;
      vehicle.serviceRemainingTicks = this.operations
        ? Math.max(
            1,
            Math.round(
              this.operations.sceneServiceTicks(this.copy(vehicle), jobId),
            ),
          )
        : 10;
      events.push({ type: "arrived", vehicleId: vehicle.id, jobId });
    } else if (vehicle.state === "returning") {
      events.push({ type: "completed", vehicleId: vehicle.id, jobId });
      this.resetIdle(vehicle);
      const recovery = this.operations
        ? Math.max(
            0,
            Math.round(this.operations.recoveryTicks(this.copy(vehicle))),
          )
        : 0;
      if (recovery > 0) {
        vehicle.state = "recovering";
        vehicle.serviceRemainingTicks = recovery;
      }
    }
  }

  private resetIdle(vehicle: MutableVehicle): void {
    vehicle.currentJobId = null;
    vehicle.edgeIds = [];
    vehicle.returnEdgeIds = [];
    vehicle.currentEdgeIndex = 0;
    vehicle.edgeProgressTicks = 0;
    vehicle.currentSpeed = 0;
    vehicle.state = "idle";
    vehicle.currentNodeId = vehicle.homeNodeId;
    vehicle.destinationNodeId = null;
    vehicle.serviceRemainingTicks = 0;
    delete vehicle.queuedNodeId;
  }

  private copy(vehicle: MutableVehicle): ServiceVehicle {
    const base: ServiceVehicle = {
      id: vehicle.id,
      facilityId: vehicle.facilityId,
      department: vehicle.department,
      vehicleType: vehicle.vehicleType,
      currentJobId: vehicle.currentJobId,
      edgeIds: [...vehicle.edgeIds],
      returnEdgeIds: [...vehicle.returnEdgeIds],
      currentEdgeIndex: vehicle.currentEdgeIndex,
      edgeProgressTicks: vehicle.edgeProgressTicks,
      currentSpeed: vehicle.currentSpeed,
      state: vehicle.state,
      accumulatedDelayTicks: vehicle.accumulatedDelayTicks,
      currentNodeId: vehicle.currentNodeId,
      destinationNodeId: vehicle.destinationNodeId,
      homeNodeId: vehicle.homeNodeId,
      serviceRemainingTicks: vehicle.serviceRemainingTicks,
      ...(vehicle.queuedNodeId ? { queuedNodeId: vehicle.queuedNodeId } : {}),
    };
    return base;
  }
}
