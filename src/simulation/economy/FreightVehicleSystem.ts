import type { Commodity } from "../../data/economy.ts";
import type {
  RoutePlanner,
  RouteResult,
} from "../traffic/PathfindingSystem.ts";
import type {
  TransportationEdge,
  TransportationGraph,
} from "../traffic/TransportationGraph.ts";

export type FreightShipment = Readonly<{
  id: string;
  orderId: string;
  commodity: Commodity;
  quantity: number;
  vehicleWeight: number;
  originKind: "firm" | "gateway";
  originId: string;
  destinationKind: "firm" | "gateway";
  destinationId: string;
  originNodeId: string;
  destinationNodeId: string;
  createdTick: number;
  generalizedCost: number;
}>;
export type FreightVehicleStatus = "moving" | "failed";
export type FreightVehicle = Readonly<{
  id: string;
  shipment: FreightShipment;
  routeEdgeIds: readonly string[];
  currentEdgeIndex: number;
  edgeProgressTicks: number;
  departureTick: number;
  expectedArrivalTick: number;
  delayTicks: number;
  status: FreightVehicleStatus;
}>;
type MutableFreightVehicle = {
  id: string;
  shipment: FreightShipment;
  routeEdgeIds: string[];
  currentEdgeIndex: number;
  edgeProgressTicks: number;
  departureTick: number;
  expectedArrivalTick: number;
  delayTicks: number;
  status: FreightVehicleStatus;
};
export type FreightVehicleEvent = Readonly<{
  type: "delivered" | "failed" | "needs-replan";
  vehicleId: string;
  shipment: FreightShipment;
  delayTicks: number;
  currentNodeId?: string;
}>;
export type FreightLoadingPolicy = (
  destinationFirmId: string,
  vehicleId: string,
  tick: number,
) => "no-bay" | "full" | "loaded";
const MAX_LOADING_WAIT_TICKS = 24;
export type FreightVehicleStateSnapshot = Readonly<{
  nextVehicleId: number;
  dispatchCapacity: number;
  vehicles: readonly FreightVehicle[];
}>;

export class FreightVehicleSystem {
  private vehicles = new Map<string, MutableFreightVehicle>();
  private nextVehicleId = 1;
  private dispatchCapacity = 100;
  setDispatchCapacity(count: number): void {
    this.dispatchCapacity = Math.max(
      0,
      Math.floor(Number.isFinite(count) ? count : 0),
    );
  }
  getDispatchCapacity(): number {
    return this.dispatchCapacity;
  }
  hasDispatchCapacity(): boolean {
    return this.activeCount() < this.dispatchCapacity;
  }
  dispatch(
    shipment: FreightShipment,
    route: RouteResult,
    tick: number,
  ): FreightVehicle {
    if (!this.hasDispatchCapacity())
      throw new Error("freight dispatch capacity exhausted");
    if (this.nextVehicleId >= Number.MAX_SAFE_INTEGER)
      throw new Error("freight vehicle ID space exhausted");
    const id = `freight-vehicle:${this.nextVehicleId++}`;
    const v: MutableFreightVehicle = {
      id,
      shipment: { ...shipment },
      routeEdgeIds: [...route.edgeIds],
      currentEdgeIndex: 0,
      edgeProgressTicks: 0,
      departureTick: tick,
      expectedArrivalTick: tick + route.totalCost,
      delayTicks: 0,
      status: "moving",
    };
    this.vehicles.set(id, v);
    return this.copy(v);
  }
  activeCount(): number {
    return this.vehicles.size;
  }
  listVehicles(): FreightVehicle[] {
    return [...this.vehicles.values()]
      .map((v) => this.copy(v))
      .sort((a, b) => a.id.localeCompare(b.id));
  }
  getVehicle(id: string): FreightVehicle | undefined {
    const v = this.vehicles.get(id);
    return v ? this.copy(v) : undefined;
  }
  /** Lets trucks that lose time go another way if that is clearly better. */
  divertVehicles(planner: RoutePlanner): void {
    for (const v of this.vehicles.values()) {
      if (v.status !== "moving") continue;
      const edges = planner.divertedEdges(
        v.routeEdgeIds.slice(v.currentEdgeIndex),
        v.edgeProgressTicks,
        {
          weight: v.shipment.vehicleWeight,
          queues: false,
          hasSiren: false,
          isPrivate: false,
        },
      );
      if (edges)
        v.routeEdgeIds = [
          ...v.routeEdgeIds.slice(0, v.currentEdgeIndex + 1),
          ...edges,
        ];
    }
  }
  edgeLoads(): Record<string, number> {
    const result: Record<string, number> = {};
    for (const v of this.vehicles.values()) {
      if (v.status !== "moving") continue;
      const edge = v.routeEdgeIds[v.currentEdgeIndex];
      if (edge)
        result[edge] =
          (result[edge] ?? 0) + Math.max(0, v.shipment.vehicleWeight);
    }
    return result;
  }
  step(
    graph: TransportationGraph,
    roadTravelTime: (edge: TransportationEdge) => number,
    tick: number,
    tryLoading?: FreightLoadingPolicy,
  ): FreightVehicleEvent[] {
    const events: FreightVehicleEvent[] = [];
    for (const v of [...this.vehicles.values()].sort((a, b) =>
      a.id.localeCompare(b.id),
    )) {
      if (v.routeEdgeIds.length === 0) {
        events.push({
          type: "delivered",
          vehicleId: v.id,
          shipment: { ...v.shipment },
          delayTicks: 0,
        });
        this.vehicles.delete(v.id);
        continue;
      }
      const edgeId = v.routeEdgeIds[v.currentEdgeIndex];
      const edge = edgeId ? graph.getEdge(edgeId) : undefined;
      if (!edge) {
        const prior =
          v.currentEdgeIndex > 0
            ? graph.getEdge(v.routeEdgeIds[v.currentEdgeIndex - 1]!)
            : undefined;
        const event: FreightVehicleEvent = prior
          ? {
              type: "needs-replan",
              vehicleId: v.id,
              shipment: { ...v.shipment },
              delayTicks: v.delayTicks,
              currentNodeId: prior.to,
            }
          : {
              type: "failed",
              vehicleId: v.id,
              shipment: { ...v.shipment },
              delayTicks: v.delayTicks,
            };
        events.push(event);
        this.vehicles.delete(v.id);
        continue;
      }
      const travel = Math.max(edge.freeFlowTicks, roadTravelTime(edge));
      v.edgeProgressTicks++;
      // A closed street takes forever, so the whole tick is lost.
      const roadDelay = Number.isFinite(travel)
        ? Math.max(0, travel - edge.freeFlowTicks) / Math.max(1, travel)
        : 1;
      if (v.edgeProgressTicks + 1e-9 < travel) {
        v.delayTicks += roadDelay;
        continue;
      }
      if (
        tryLoading &&
        v.shipment.destinationKind === "firm" &&
        v.currentEdgeIndex + 1 === v.routeEdgeIds.length
      ) {
        const receiving = tryLoading(v.shipment.destinationId, v.id, tick);
        // After a short wait, use the ordinary receiving path. Never strand goods.
        // Progress on this edge already survives save/load and rollback.
        if (
          receiving === "full" &&
          v.edgeProgressTicks <
            Math.ceil(edge.freeFlowTicks) + MAX_LOADING_WAIT_TICKS
        ) {
          // The full tick was a berth wait, not also a road-travel delay.
          ++v.delayTicks;
          continue;
        }
      }
      v.delayTicks += roadDelay;
      v.edgeProgressTicks = 0;
      v.currentEdgeIndex++;
      if (v.currentEdgeIndex >= v.routeEdgeIds.length) {
        events.push({
          type: "delivered",
          vehicleId: v.id,
          shipment: { ...v.shipment },
          delayTicks: Math.max(0, tick - v.expectedArrivalTick),
        });
        this.vehicles.delete(v.id);
      }
    }
    return events;
  }
  /**
   * Road-change route repair, run synchronously when a road is demolished
   * through the core API: step() only checks the current edge, but a save
   * taken between ticks validates every edge a vehicle names, so a vehicle
   * must not keep naming a demolished edge until it drives onto it.
   * Repairs run in sorted vehicle order and return the same events step()
   * emits when a vehicle reaches a demolished edge — `needs-replan` with
   * the last live node as context when one exists before the first missing
   * edge, otherwise `failed` — with the delay accumulated so far; the
   * caller applies them exactly as step events are applied (cargo
   * cancelled, order retried). A vehicle naming only already-traversed
   * edges keeps its shipment with the traversed prefix pruned.
   */
  repairRoutesAfterRoadChange(
    graph: TransportationGraph,
  ): FreightVehicleEvent[] {
    const events: FreightVehicleEvent[] = [];
    for (const v of [...this.vehicles.values()].sort((a, b) =>
      a.id.localeCompare(b.id),
    )) {
      if (!v.routeEdgeIds.some((id) => !graph.getEdge(id))) continue;
      const firstMissing = v.routeEdgeIds.findIndex(
        (id, index) => index >= v.currentEdgeIndex && !graph.getEdge(id),
      );
      if (firstMissing === -1) {
        v.routeEdgeIds = v.routeEdgeIds.slice(v.currentEdgeIndex);
        v.currentEdgeIndex = 0;
        continue;
      }
      const prior =
        firstMissing > 0
          ? graph.getEdge(v.routeEdgeIds[firstMissing - 1]!)
          : undefined;
      events.push(
        prior
          ? {
              type: "needs-replan",
              vehicleId: v.id,
              shipment: { ...v.shipment },
              delayTicks: v.delayTicks,
              currentNodeId: prior.to,
            }
          : {
              type: "failed",
              vehicleId: v.id,
              shipment: { ...v.shipment },
              delayTicks: v.delayTicks,
            },
      );
      this.vehicles.delete(v.id);
    }
    return events;
  }
  snapshotState(): FreightVehicleStateSnapshot {
    return {
      nextVehicleId: this.nextVehicleId,
      dispatchCapacity: this.dispatchCapacity,
      vehicles: this.listVehicles(),
    };
  }
  restoreState(state: FreightVehicleStateSnapshot): void {
    if (!Number.isSafeInteger(state.nextVehicleId) || state.nextVehicleId < 1)
      throw new Error("invalid freight vehicle ID counter");
    if (!Number.isInteger(state.dispatchCapacity) || state.dispatchCapacity < 0)
      throw new Error("invalid freight dispatch capacity");
    const ids = new Set<string>();
    for (const v of state.vehicles) {
      if (ids.has(v.id)) throw new Error("duplicate freight vehicle ID");
      ids.add(v.id);
      const match = /^freight-vehicle:([1-9]\d*)$/.exec(v.id);
      if (
        match &&
        (!Number.isSafeInteger(Number(match[1])) ||
          Number(match[1]) >= state.nextVehicleId)
      )
        throw new Error("invalid freight vehicle ID counter");
    }
    this.vehicles.clear();
    for (const v of state.vehicles)
      this.vehicles.set(v.id, {
        ...v,
        shipment: { ...v.shipment },
        routeEdgeIds: [...v.routeEdgeIds],
      });
    this.nextVehicleId = state.nextVehicleId;
    this.dispatchCapacity = state.dispatchCapacity;
  }
  removeForShipment(shipmentId: string): void {
    for (const [id, v] of this.vehicles)
      if (v.shipment.id === shipmentId) this.vehicles.delete(id);
  }
  private copy(v: MutableFreightVehicle): FreightVehicle {
    return {
      ...v,
      shipment: { ...v.shipment },
      routeEdgeIds: [...v.routeEdgeIds],
    };
  }
}
