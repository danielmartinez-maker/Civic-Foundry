import { clamp01 } from "../core/types.ts";
import {
  carMover,
  type PlannerStart,
  type RoutePlan,
  type RoutePlanner,
  type RouteResult,
} from "./PathfindingSystem.ts";
import type { TripPurpose, TripRequest } from "./TripGenerationSystem.ts";
import type { IntersectionSystem } from "./IntersectionSystem.ts";
import type {
  TransportationEdge,
  TransportationGraph,
} from "./TransportationGraph.ts";

export type TrafficVehicleStatus = "moving" | "queued";

export type TrafficVehicle = Readonly<{
  id: string;
  tripId: string;
  purpose: TripPurpose;
  travelerWeight: number;
  originBuildingId: string;
  destinationBuildingId: string;
  edgeIds: readonly string[];
  currentEdgeIndex: number;
  edgeProgressTicks: number;
  departureTick: number;
  accumulatedDelayTicks: number;
  freeFlowTicks: number;
  status: TrafficVehicleStatus;
  queuedNodeId?: string;
}>;

type MutableTrafficVehicle = {
  id: string;
  tripId: string;
  purpose: TripPurpose;
  travelerWeight: number;
  originBuildingId: string;
  destinationBuildingId: string;
  edgeIds: string[];
  currentEdgeIndex: number;
  edgeProgressTicks: number;
  departureTick: number;
  accumulatedDelayTicks: number;
  freeFlowTicks: number;
  status: TrafficVehicleStatus;
  queuedNodeId?: string;
};

export type EdgeTrafficMetric = Readonly<{
  edgeId: string;
  weightedVehicles: number;
  utilization: number;
  congestion: number;
  averageSpeedCellsPerSecond: number;
  travelTimeTicks: number;
}>;

export type TripOutcome = Readonly<{
  tripId: string;
  purpose: TripPurpose;
  travelerWeight: number;
  success: boolean;
  freeFlowTicks: number;
  actualTravelTicks: number;
}>;

export type TrafficStateSnapshot = Readonly<{
  vehicles: readonly TrafficVehicle[];
  outcomes: readonly TripOutcome[];
  nextVehicleId: number;
  completedTrips: number;
  failedTrips: number;
  congestionEpoch: number;
}>;

export class TrafficSystem {
  private readonly vehicles = new Map<string, MutableTrafficVehicle>();
  private orderedVehicles: readonly MutableTrafficVehicle[] | undefined;
  private readonly outcomes: TripOutcome[] = [];
  private nextVehicleId = 1;
  edgeMetrics: EdgeTrafficMetric[] = [];
  completedTrips = 0;
  failedTrips = 0;
  congestionEpoch = 0;

  get activeVehicles(): TrafficVehicle[] {
    return this.sortedVehicles().map((vehicle) => this.copyVehicle(vehicle));
  }

  private sortedVehicles(): readonly MutableTrafficVehicle[] {
    // Fractional weights must accumulate in the same order before and after
    // hydration. Keep only a derived cache, invalidated by membership edits.
    return (this.orderedVehicles ??= [...this.vehicles.values()].sort((a, b) =>
      a.id.localeCompare(b.id),
    ));
  }

  get recentOutcomes(): readonly TripOutcome[] {
    return this.outcomes.map((outcome) => ({ ...outcome }));
  }

  getVehicle(id: string): TrafficVehicle | undefined {
    const vehicle = this.vehicles.get(id);
    return vehicle ? this.copyVehicle(vehicle) : undefined;
  }

  submitTrip(
    trip: TripRequest,
    route: RouteResult,
    tick: number,
    freeFlowTicks = route.totalCost,
  ): string | null {
    if (trip.travelerWeight <= 0) return null;
    if (route.edgeIds.length === 0) {
      this.completedTrips++;
      this.recordOutcome({
        tripId: trip.id,
        purpose: trip.purpose,
        travelerWeight: trip.travelerWeight,
        success: true,
        freeFlowTicks: Math.max(0, freeFlowTicks),
        actualTravelTicks: 0,
      });
      return null;
    }
    if (this.nextVehicleId >= Number.MAX_SAFE_INTEGER)
      throw new Error("traffic vehicle ID space exhausted");
    const id = `vehicle:${this.nextVehicleId++}`;
    this.orderedVehicles = undefined;
    this.vehicles.set(id, {
      id,
      tripId: trip.id,
      purpose: trip.purpose,
      travelerWeight: trip.travelerWeight,
      originBuildingId: trip.originBuildingId,
      destinationBuildingId: trip.destinationBuildingId,
      edgeIds: [...route.edgeIds],
      currentEdgeIndex: 0,
      edgeProgressTicks: 0,
      departureTick: tick,
      accumulatedDelayTicks: 0,
      freeFlowTicks: Math.max(0, freeFlowTicks),
      status: "moving",
    });
    return id;
  }

  step(
    graph: TransportationGraph,
    intersections: IntersectionSystem,
    tick: number,
    extraEdgeLoads: Readonly<Record<string, number>> = {},
    crossings?: ReadonlySet<string>,
  ): void {
    this.invalidateMissingRoutes(graph, intersections, tick);
    this.recoverOrphanedQueues(intersections, tick);

    for (const vehicle of this.vehicles.values()) {
      if (vehicle.status === "queued") vehicle.accumulatedDelayTicks++;
    }

    const queuedNodes = Object.keys(intersections.snapshot()).sort();
    for (const nodeId of queuedNodes) {
      const released = intersections.stepNode(graph, nodeId, tick);
      for (const vehicleId of released) {
        const vehicle = this.vehicles.get(vehicleId);
        if (!vehicle || vehicle.status !== "queued") continue;
        vehicle.currentEdgeIndex++;
        vehicle.edgeProgressTicks = 0;
        vehicle.status = "moving";
        delete vehicle.queuedNodeId;
        intersections.removeVehicle(vehicleId);
      }
    }

    this.edgeMetrics = this.calculateEdgeMetrics(graph, extraEdgeLoads);
    if (tick % 10 === 0) this.congestionEpoch++;
    const metricByEdge = new Map(
      this.edgeMetrics.map((metric) => [metric.edgeId, metric]),
    );

    const moving = this.sortedVehicles().filter(
      (vehicle) => vehicle.status === "moving",
    );
    for (const vehicle of moving) {
      const edgeId = vehicle.edgeIds[vehicle.currentEdgeIndex];
      if (!edgeId) {
        this.complete(vehicle, tick);
        continue;
      }
      const edge = graph.getEdge(edgeId);
      if (!edge) {
        this.fail(vehicle, intersections, tick);
        continue;
      }
      const travelTimeTicks =
        metricByEdge.get(edge.id)?.travelTimeTicks ?? edge.freeFlowTicks;
      // Let vehicles already inside clear the junction. Hold new arrivals
      // on the approach without joining the intersection queue twice.
      const boundary = travelTimeTicks / 2;
      if (
        crossings?.has(edge.to) &&
        vehicle.edgeProgressTicks < boundary &&
        vehicle.edgeProgressTicks + 1 >= boundary
      ) {
        vehicle.accumulatedDelayTicks++;
        continue;
      }
      vehicle.edgeProgressTicks += 1;
      if (vehicle.edgeProgressTicks + 1e-9 < travelTimeTicks) continue;

      const isLastEdge = vehicle.currentEdgeIndex >= vehicle.edgeIds.length - 1;
      if (isLastEdge) {
        this.complete(vehicle, tick);
        continue;
      }

      const nextEdgeId = vehicle.edgeIds[vehicle.currentEdgeIndex + 1];
      const nextEdge = nextEdgeId ? graph.getEdge(nextEdgeId) : undefined;
      if (!nextEdge) {
        this.fail(vehicle, intersections, tick);
        continue;
      }

      const isIntersection = graph.outgoingEdges(edge.to).length > 2;
      if (isIntersection) {
        vehicle.status = "queued";
        vehicle.queuedNodeId = edge.to;
        vehicle.edgeProgressTicks = travelTimeTicks;
        intersections.enqueue(
          edge.to,
          edge.id,
          {
            vehicleId: vehicle.id,
            travelerWeight: vehicle.travelerWeight,
            queuedTick: tick,
          },
          nextEdge.id,
        );
      } else {
        vehicle.currentEdgeIndex++;
        vehicle.edgeProgressTicks = 0;
      }
    }
  }

  /**
   * Road-change route repair, run synchronously when a road is built or
   * demolished through the core API instead of waiting for the next tick's
   * `invalidateMissingRoutes`: a save taken between ticks validates every
   * edge a vehicle names, so a vehicle must not keep naming a demolished
   * edge until the next traffic step. Repairs run in sorted vehicle order.
   * A vehicle whose remaining route (or queued node) names a demolished
   * edge looks for another way from where it is. Without a planner, or if
   * there is none, it fails exactly as `invalidateMissingRoutes` would fail
   * it at this tick — same outcome record, same queue removal. A vehicle naming only
   * already-traversed edges keeps its trip: the traversed prefix is pruned
   * and indexing restarts at its current edge, so its remaining route,
   * progress and queued state are unchanged. Vehicles naming only live
   * edges are untouched.
   */
  repairRoutesAfterRoadChange(
    graph: TransportationGraph,
    intersections: IntersectionSystem,
    tick: number,
    createPlanner?: () => RoutePlanner,
  ): void {
    const stranded = new Set<MutableTrafficVehicle>();
    for (const vehicle of this.sortedVehicles()) {
      const namesMissingEdge = vehicle.edgeIds.some(
        (edgeId) => !graph.getEdge(edgeId),
      );
      const queuedAtMissingNode =
        vehicle.status === "queued" &&
        (!vehicle.queuedNodeId || !graph.getNode(vehicle.queuedNodeId));
      if (!namesMissingEdge && !queuedAtMissingNode) continue;
      const remainingMissingEdge =
        vehicle.currentEdgeIndex >= vehicle.edgeIds.length ||
        vehicle.edgeIds
          .slice(vehicle.currentEdgeIndex)
          .some((edgeId) => !graph.getEdge(edgeId));
      const isStranded = remainingMissingEdge || queuedAtMissingNode;
      if (isStranded && !createPlanner) {
        this.fail(vehicle, intersections, tick);
        continue;
      }
      if (
        vehicle.edgeIds
          .slice(0, vehicle.currentEdgeIndex)
          .some((edgeId) => !graph.getEdge(edgeId))
      ) {
        vehicle.edgeIds = vehicle.edgeIds.slice(vehicle.currentEdgeIndex);
        vehicle.currentEdgeIndex = 0;
      }
      if (isStranded) stranded.add(vehicle);
    }
    if (!createPlanner || stranded.size === 0) return;
    const planner = createPlanner();
    const plans = this.forecast(planner, stranded);
    for (const [vehicle, { start }] of plans) {
      if (!stranded.has(vehicle)) continue;
      const edgeId = vehicle.edgeIds.at(-1);
      // The node that it goes to, from the name of the edge.
      const end = edgeId?.slice(edgeId.indexOf(">") + 1);
      const mover = carMover(vehicle.travelerWeight);
      const ways =
        start && end && graph.getNode(end)
          ? planner.bestWay(start, end, mover)
          : null;
      if (!start || !ways) {
        this.fail(vehicle, intersections, tick);
        continue;
      }
      intersections.removeVehicle(vehicle.id);
      this.turnOff(vehicle, planner.edgesOf(ways));
      // It gets to the junction again, to wait for its new turn.
      vehicle.status = "moving";
      delete vehicle.queuedNodeId;
      planner.add(planner.follow(start, ways, mover), mover.weight);
    }
  }

  /** Goes another way after the street it is on. */
  private turnOff(
    vehicle: MutableTrafficVehicle,
    edgeIds: readonly string[],
  ): void {
    vehicle.edgeIds = [
      ...vehicle.edgeIds.slice(0, vehicle.currentEdgeIndex + 1),
      ...edgeIds,
    ];
  }

  /**
   * Tells a planner about all cars on their way but some. Returns where they are and
   * their plans, in the order of their names.
   */
  forecast(
    planner: RoutePlanner,
    leftOut: ReadonlySet<unknown> = new Set(),
  ): ReadonlyMap<
    MutableTrafficVehicle,
    Readonly<{ start: PlannerStart | null; plan: RoutePlan | null }>
  > {
    const { streetByEdge } = planner.network;
    const vehicles = this.sortedVehicles();
    const streetOf = (vehicle: MutableTrafficVehicle): number | undefined =>
      streetByEdge.get(vehicle.edgeIds[vehicle.currentEdgeIndex] ?? "");
    const weights = new Map<number, number>();
    for (const vehicle of vehicles) {
      const street = streetOf(vehicle);
      if (street !== undefined)
        weights.set(
          street,
          (weights.get(street) ?? 0) + vehicle.travelerWeight,
        );
    }
    const plans = new Map<
      MutableTrafficVehicle,
      { start: PlannerStart | null; plan: RoutePlan | null }
    >();
    for (const vehicle of vehicles) {
      const street = streetOf(vehicle);
      const start =
        street === undefined
          ? null
          : {
              street,
              ticksLeft:
                vehicle.status === "queued"
                  ? 0
                  : Math.max(
                      0,
                      planner.ticksWith(street, weights.get(street) ?? 0) -
                        vehicle.edgeProgressTicks,
                    ),
            };
      const ahead = leftOut.has(vehicle)
        ? null
        : planner.waysOf(vehicle.edgeIds.slice(vehicle.currentEdgeIndex + 1));
      if (!start || !ahead) {
        plans.set(vehicle, { start, plan: null });
        continue;
      }
      const weight = vehicle.travelerWeight;
      const plan = planner.follow(start, ahead, carMover(weight));
      planner.add(plan, weight);
      plans.set(vehicle, { start, plan });
    }
    return plans;
  }

  /**
   * Lets cars that lose time go another way if that is clearly better. They look around
   * one after the other, and know what those before them have chosen.
   */
  divertVehicles(planner: RoutePlanner): void {
    for (const [vehicle, { start, plan }] of this.forecast(planner)) {
      if (
        !start ||
        !plan ||
        vehicle.status === "queued" ||
        !planner.isHeldUp(plan)
      )
        continue;
      const weight = vehicle.travelerWeight;
      const mover = carMover(weight);
      planner.remove(plan, weight);
      const ahead = vehicle.edgeIds.slice(vehicle.currentEdgeIndex + 1);
      const ways = planner.diversion(start, planner.waysOf(ahead) ?? [], mover);
      if (ways) this.turnOff(vehicle, planner.edgesOf(ways));
      planner.add(ways ? planner.follow(start, ways, mover) : plan, weight);
    }
  }

  getEdgeTravelTime(edge: TransportationEdge): number {
    return (
      this.edgeMetrics.find((metric) => metric.edgeId === edge.id)
        ?.travelTimeTicks ?? edge.freeFlowTicks
    );
  }

  snapshotState(): TrafficStateSnapshot {
    return {
      vehicles: this.activeVehicles,
      outcomes: this.recentOutcomes,
      nextVehicleId: this.nextVehicleId,
      completedTrips: this.completedTrips,
      failedTrips: this.failedTrips,
      congestionEpoch: this.congestionEpoch,
    };
  }

  restoreState(state: TrafficStateSnapshot): void {
    if (!Number.isSafeInteger(state.nextVehicleId) || state.nextVehicleId < 1)
      throw new Error("invalid traffic vehicle ID counter");
    const seenIds = new Set<string>();
    for (const vehicle of state.vehicles) {
      if (seenIds.has(vehicle.id))
        throw new Error("duplicate traffic vehicle ID");
      seenIds.add(vehicle.id);
      const match = /^vehicle:([1-9]\d*)$/.exec(vehicle.id);
      if (
        match &&
        (!Number.isSafeInteger(Number(match[1])) ||
          Number(match[1]) >= state.nextVehicleId)
      )
        throw new Error("invalid traffic vehicle ID counter");
    }
    this.orderedVehicles = undefined;
    this.vehicles.clear();
    for (const vehicle of state.vehicles) {
      const restored: MutableTrafficVehicle = {
        id: vehicle.id,
        tripId: vehicle.tripId,
        purpose: vehicle.purpose,
        travelerWeight: vehicle.travelerWeight,
        originBuildingId: vehicle.originBuildingId,
        destinationBuildingId: vehicle.destinationBuildingId,
        edgeIds: [...vehicle.edgeIds],
        currentEdgeIndex: vehicle.currentEdgeIndex,
        edgeProgressTicks: vehicle.edgeProgressTicks,
        departureTick: vehicle.departureTick,
        accumulatedDelayTicks: vehicle.accumulatedDelayTicks,
        freeFlowTicks: vehicle.freeFlowTicks,
        status: vehicle.status,
      };
      if (vehicle.queuedNodeId !== undefined)
        restored.queuedNodeId = vehicle.queuedNodeId;
      this.vehicles.set(restored.id, restored);
    }
    this.outcomes.length = 0;
    this.outcomes.push(...state.outcomes.map((outcome) => ({ ...outcome })));
    this.nextVehicleId = state.nextVehicleId;
    this.completedTrips = Math.max(0, Math.floor(state.completedTrips));
    this.failedTrips = Math.max(0, Math.floor(state.failedTrips));
    this.congestionEpoch = Math.max(0, Math.floor(state.congestionEpoch));
  }

  refreshMetrics(
    graph: TransportationGraph,
    extraEdgeLoads: Readonly<Record<string, number>> = {},
  ): void {
    this.edgeMetrics = this.calculateEdgeMetrics(graph, extraEdgeLoads);
  }

  private calculateEdgeMetrics(
    graph: TransportationGraph,
    extraEdgeLoads: Readonly<Record<string, number>> = {},
  ): EdgeTrafficMetric[] {
    const weightByEdge = new Map<string, number>();
    for (const vehicle of this.sortedVehicles()) {
      const edgeId = vehicle.edgeIds[vehicle.currentEdgeIndex];
      if (!edgeId || !graph.getEdge(edgeId)) continue;
      weightByEdge.set(
        edgeId,
        (weightByEdge.get(edgeId) ?? 0) + vehicle.travelerWeight,
      );
    }

    return graph.edges.map((edge) => {
      const weightedVehicles =
        (weightByEdge.get(edge.id) ?? 0) +
        Math.max(0, extraEdgeLoads[edge.id] ?? 0);
      const utilization =
        edge.capacityPerMinute <= 0
          ? 0
          : weightedVehicles / edge.capacityPerMinute;
      const delayMultiplier = 1 + 3 * Math.pow(Math.max(0, utilization), 4);
      const averageSpeedCellsPerSecond =
        edge.freeFlowSpeedCellsPerSecond / delayMultiplier;
      const travelTimeTicks = edge.freeFlowTicks * delayMultiplier;
      const congestion = clamp01(
        1 - averageSpeedCellsPerSecond / edge.freeFlowSpeedCellsPerSecond,
      );
      return {
        edgeId: edge.id,
        weightedVehicles,
        utilization,
        congestion,
        averageSpeedCellsPerSecond,
        travelTimeTicks,
      };
    });
  }

  private recoverOrphanedQueues(
    intersections: IntersectionSystem,
    tick: number,
  ): void {
    const represented = new Set<string>();
    for (const approaches of Object.values(intersections.snapshot())) {
      for (const approach of approaches)
        for (const entry of approach.entries) represented.add(entry.vehicleId);
    }
    for (const vehicle of [...this.vehicles.values()]) {
      if (vehicle.status === "queued" && !represented.has(vehicle.id))
        this.fail(vehicle, intersections, tick);
    }
  }

  private invalidateMissingRoutes(
    graph: TransportationGraph,
    intersections: IntersectionSystem,
    tick: number,
  ): void {
    for (const vehicle of [...this.vehicles.values()]) {
      const remaining = vehicle.edgeIds.slice(vehicle.currentEdgeIndex);
      if (remaining.some((edgeId) => !graph.getEdge(edgeId)))
        this.fail(vehicle, intersections, tick);
    }
  }

  private complete(vehicle: MutableTrafficVehicle, tick: number): void {
    this.orderedVehicles = undefined;
    this.vehicles.delete(vehicle.id);
    this.completedTrips++;
    this.recordOutcome({
      tripId: vehicle.tripId,
      purpose: vehicle.purpose,
      travelerWeight: vehicle.travelerWeight,
      success: true,
      freeFlowTicks: vehicle.freeFlowTicks,
      actualTravelTicks: Math.max(
        vehicle.freeFlowTicks,
        tick - vehicle.departureTick + 1,
      ),
    });
  }

  private fail(
    vehicle: MutableTrafficVehicle,
    intersections: IntersectionSystem,
    tick: number,
  ): void {
    intersections.removeVehicle(vehicle.id);
    this.orderedVehicles = undefined;
    this.vehicles.delete(vehicle.id);
    this.failedTrips++;
    this.recordOutcome({
      tripId: vehicle.tripId,
      purpose: vehicle.purpose,
      travelerWeight: vehicle.travelerWeight,
      success: false,
      freeFlowTicks: vehicle.freeFlowTicks,
      actualTravelTicks: Math.max(1, tick - vehicle.departureTick + 1),
    });
  }

  private recordOutcome(outcome: TripOutcome): void {
    this.outcomes.push(Object.freeze({ ...outcome }));
    while (this.outcomes.length > 128) this.outcomes.shift();
  }

  private copyVehicle(vehicle: MutableTrafficVehicle): TrafficVehicle {
    const base = {
      id: vehicle.id,
      tripId: vehicle.tripId,
      purpose: vehicle.purpose,
      travelerWeight: vehicle.travelerWeight,
      originBuildingId: vehicle.originBuildingId,
      destinationBuildingId: vehicle.destinationBuildingId,
      edgeIds: [...vehicle.edgeIds],
      currentEdgeIndex: vehicle.currentEdgeIndex,
      edgeProgressTicks: vehicle.edgeProgressTicks,
      departureTick: vehicle.departureTick,
      accumulatedDelayTicks: vehicle.accumulatedDelayTicks,
      freeFlowTicks: vehicle.freeFlowTicks,
      status: vehicle.status,
    } as const;
    return vehicle.queuedNodeId === undefined
      ? base
      : { ...base, queuedNodeId: vehicle.queuedNodeId };
  }
}
