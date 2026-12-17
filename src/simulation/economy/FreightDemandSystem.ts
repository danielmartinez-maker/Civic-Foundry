import type { Commodity } from "../../data/economy.ts";
import type { Firm } from "./FirmSystem.ts";
import type { InventorySystem } from "./InventorySystem.ts";

export type FreightOrderStatus =
  "waiting" | "dispatched" | "delivered" | "cancelled";
function isActiveFreightOrder(
  order: Pick<FreightOrder, "status">,
): boolean {
  return order.status === "waiting" || order.status === "dispatched";
}

export type FreightOrder = Readonly<{
  id: string;
  commodity: Commodity;
  quantity: number;
  destinationKind: "firm" | "gateway";
  destinationId: string;
  createdTick: number;
  priority: number;
  status: FreightOrderStatus;
  assignedShipmentId?: string;
  originFirmId?: string;
}>;
export type FreightCandidate = Readonly<{
  kind: "firm" | "gateway";
  id: string;
  available: number;
}>;
export type FreightMatch = Readonly<{
  orderId: string;
  commodity: Commodity;
  quantity: number;
  originKind: "firm" | "gateway";
  originId: string;
  destinationKind: "firm" | "gateway";
  destinationId: string;
  generalizedCost: number;
}>;
export type FreightDemandStateSnapshot = Readonly<{
  orders: readonly FreightOrder[];
  nextOrderId: number;
}>;

type MutableOrder = {
  id: string;
  commodity: Commodity;
  quantity: number;
  destinationKind: "firm" | "gateway";
  destinationId: string;
  createdTick: number;
  priority: number;
  status: FreightOrderStatus;
  assignedShipmentId?: string;
  originFirmId?: string;
};

export class FreightDemandSystem {
  private readonly orders = new Map<string, MutableOrder>();
  // Derived indexes contain references to the authoritative records, never history.
  // Rebuilt from those records on hydrate and transaction rollback.
  private readonly active = new Set<MutableOrder>();
  private readonly inboundByFirm = new Map<string, Set<MutableOrder>>();
  private readonly exportsByFirm = new Map<string, Set<MutableOrder>>();
  private nextOrderId = 1;

  private trackActive(order: MutableOrder, add: boolean): void {
    if (add) this.active.add(order);
    else this.active.delete(order);
    const index =
      order.destinationKind === "firm"
        ? this.inboundByFirm
        : this.exportsByFirm;
    const firmId =
      order.destinationKind === "firm"
        ? order.destinationId
        : order.originFirmId;
    if (firmId === undefined) return;
    const group = index.get(firmId);
    if (add) {
      if (group) group.add(order);
      else index.set(firmId, new Set([order]));
    } else if (group) {
      group.delete(order);
      if (!group.size) index.delete(firmId);
    }
  }

  private addOrder(order: MutableOrder): void {
    this.orders.set(order.id, order);
    if (isActiveFreightOrder(order)) this.trackActive(order, true);
  }

  private updateStatus(order: MutableOrder, status: FreightOrderStatus): void {
    const wasActive = isActiveFreightOrder(order);
    order.status = status;
    const nowActive = isActiveFreightOrder(order);
    if (wasActive !== nowActive) this.trackActive(order, nowActive);
  }

  hasActiveExport(firmId: string): boolean {
    return this.exportsByFirm.has(firmId);
  }

  listActiveOrders(): FreightOrder[] {
    return [...this.active]
      .sort((a, b) => a.id.localeCompare(b.id))
      .map((order) => ({ ...order }));
  }

  waitingCount(): number {
    let count = 0;
    for (const order of this.active) if (order.status === "waiting") count++;
    return count;
  }
  createReplenishmentOrders(
    firms: readonly Firm[],
    inventories: InventorySystem,
    tick: number,
  ): FreightOrder[] {
    const created: FreightOrder[] = [];
    for (const firm of [...firms].sort((a, b) => a.id.localeCompare(b.id))) {
      if (firm.status !== "operating" && firm.status !== "distressed") continue;
      inventories.syncFirm(firm);
      const required: Commodity[] =
        firm.archetype === "retail_local"
          ? ["consumer_goods"]
          : firm.archetype === "wholesale_logistics"
            ? ["manufactured_goods"]
            : ["industrial_inputs"];
      for (const commodity of required) {
        const inv = inventories.get(firm.id, commodity);
        // Match the former history scan's canonical addition order exactly.
        const inFlight = [...(this.inboundByFirm.get(firm.id) ?? [])]
          .filter((order) => order.commodity === commodity)
          .sort((a, b) => a.id.localeCompare(b.id))
          .reduce((sum, order) => sum + order.quantity, 0);
        const shortage = Math.max(0, inv.targetStock - inv.onHand - inFlight);
        if (shortage <= 0.01) continue;
        if (this.nextOrderId >= Number.MAX_SAFE_INTEGER)
          throw new Error("freight order ID space exhausted");
        const order: MutableOrder = {
          id: `order:${this.nextOrderId++}`,
          commodity,
          quantity: shortage,
          destinationKind: "firm",
          destinationId: firm.id,
          createdTick: tick,
          priority: 1,
          status: "waiting",
        };
        this.addOrder(order);
        created.push({ ...order });
      }
    }
    return created;
  }
  createExportOrder(
    originFirmId: string,
    commodity: Commodity,
    quantity: number,
    gatewayId: string,
    tick: number,
  ): FreightOrder {
    if (this.nextOrderId >= Number.MAX_SAFE_INTEGER)
      throw new Error("freight order ID space exhausted");
    const order: MutableOrder = {
      id: `order:${this.nextOrderId++}`,
      commodity,
      quantity: Math.max(0, quantity),
      destinationKind: "gateway",
      destinationId: gatewayId,
      createdTick: tick,
      priority: 0.5,
      status: "waiting",
      originFirmId,
    };
    this.addOrder(order);
    return { ...order };
  }
  listOrders(): FreightOrder[] {
    return [...this.orders.values()]
      .map((o) => ({ ...o }))
      .sort((a, b) => a.id.localeCompare(b.id));
  }
  getOrder(id: string): FreightOrder | undefined {
    const o = this.orders.get(id);
    return o ? { ...o } : undefined;
  }
  matchOrder(
    order: FreightOrder,
    candidates: readonly FreightCandidate[],
    costFn: (candidate: FreightCandidate) => number,
  ): FreightMatch | undefined {
    const eligible = candidates
      .filter(
        (c) =>
          c.available + 1e-9 >= order.quantity &&
          (order.commodity !== "industrial_inputs" || c.kind === "gateway"),
      )
      .map((c) => ({ candidate: c, cost: costFn(c) }))
      .filter((x) => Number.isFinite(x.cost) && x.cost >= 0)
      .sort(
        (a, b) =>
          a.cost - b.cost || a.candidate.id.localeCompare(b.candidate.id),
      );
    const best = eligible[0];
    if (!best) return undefined;
    return {
      orderId: order.id,
      commodity: order.commodity,
      quantity: order.quantity,
      originKind: best.candidate.kind,
      originId: best.candidate.id,
      destinationKind: order.destinationKind,
      destinationId: order.destinationId,
      generalizedCost: best.cost,
    };
  }
  markDispatched(orderId: string, shipmentId: string): void {
    const o = this.orders.get(orderId);
    if (o) {
      this.updateStatus(o, "dispatched");
      o.assignedShipmentId = shipmentId;
    }
  }
  markDelivered(orderId: string): void {
    const o = this.orders.get(orderId);
    if (o) this.updateStatus(o, "delivered");
  }
  cancel(orderId: string): void {
    const o = this.orders.get(orderId);
    if (o) this.updateStatus(o, "cancelled");
  }
  retry(orderId: string): void {
    const o = this.orders.get(orderId);
    if (o) {
      this.updateStatus(o, "waiting");
      delete o.assignedShipmentId;
    }
  }
  cancelForFirm(firmId: string): void {
    for (const order of this.active)
      if (
        (order.destinationKind === "firm" && order.destinationId === firmId) ||
        order.originFirmId === firmId
      )
        this.updateStatus(order, "cancelled");
  }
  waitingAge(tick: number): number {
    const waiting = this.listActiveOrders().filter(
      (o) => o.status === "waiting",
    );
    return waiting.length === 0
      ? 0
      : waiting.reduce((s, o) => s + Math.max(0, tick - o.createdTick), 0) /
          waiting.length;
  }
  snapshotState(): FreightDemandStateSnapshot {
    return { orders: this.listOrders(), nextOrderId: this.nextOrderId };
  }
  restoreState(state: FreightDemandStateSnapshot): void {
    if (!Number.isSafeInteger(state.nextOrderId) || state.nextOrderId < 1)
      throw new Error("invalid freight order ID counter");
    const ids = new Set<string>();
    for (const o of state.orders) {
      if (ids.has(o.id)) throw new Error("duplicate freight order ID");
      ids.add(o.id);
      const match = /^order:([1-9]\d*)$/.exec(o.id);
      if (
        match &&
        (!Number.isSafeInteger(Number(match[1])) ||
          Number(match[1]) >= state.nextOrderId)
      )
        throw new Error("invalid freight order ID counter");
    }
    this.orders.clear();
    this.active.clear();
    this.inboundByFirm.clear();
    this.exportsByFirm.clear();
    for (const order of state.orders) this.addOrder({ ...order });
    this.nextOrderId = state.nextOrderId;
  }
}
