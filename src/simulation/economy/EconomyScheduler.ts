import type { FreightGateway } from "./TradeSystem.ts";
import {
  ARCHETYPES,
  BUSINESS_DYNAMICS,
  ECONOMY_CADENCE,
  ECONOMY_PRICES,
  FIRM_ACCOUNT_RULES,
  LABOR_RULES,
  LEDGER_ACCOUNTS,
  LIFECYCLE,
  SECTORS,
  SECTOR_IDS,
  SKILL_TIERS,
  SUPPLIER_RULES,
  type Commodity,
  type FirmArchetype,
  type SectorId,
  type SkillTier,
} from "../../data/economy.ts";
import type { Building } from "../buildings/BuildingSystem.ts";
import type { EmploymentSnapshot } from "../employment/EmploymentSystem.ts";
import { EmploymentSystem } from "../employment/EmploymentSystem.ts";
import type {
  PathfindingSystem,
  RouteResult,
} from "../traffic/PathfindingSystem.ts";
import type {
  TransportationEdge,
  TransportationGraph,
} from "../traffic/TransportationGraph.ts";
import {
  FIRM_EXIT_REASON,
  FirmSystem,
  isFirmPremises,
  readEconomicFirmExit,
  type EconomicFirmExit,
  type Firm,
} from "./FirmSystem.ts";
import {
  LaborMarketSystem,
  apportion,
  type SkilledLaborSnapshot,
} from "./LaborMarketSystem.ts";
import {
  InventorySystem,
  type InventoryStateSnapshot,
} from "./InventorySystem.ts";
import { ProductionSystem } from "./ProductionSystem.ts";
import { TradeSystem, type TradeStateSnapshot } from "./TradeSystem.ts";
import {
  FreightDemandSystem,
  type FreightCandidate,
  type FreightDemandStateSnapshot,
  type FreightMatch,
  type FreightOrder,
} from "./FreightDemandSystem.ts";
import {
  FreightVehicleSystem,
  type FreightLoadingPolicy,
  type FreightShipment,
  type FreightVehicleStateSnapshot,
} from "./FreightVehicleSystem.ts";
import {
  BusinessLifecycleSystem,
  type FirmCycleFinancials,
} from "./BusinessLifecycleSystem.ts";

export type BusinessTurnoverView = Readonly<{
  /** Occupied buildings missing a business during the interval after an economic exit. */
  heldPremises: number;
  nextApplicationTick: number | null;
  latestEconomicExit: Readonly<
    Pick<EconomicFirmExit, "reason" | "tick">
  > | null;
}>;

export type EconomyDomainSnapshot = Readonly<{
  activeFirms: number;
  formingFirms: number;
  distressedFirms: number;
  closedFirms: number;
  employment: EmploymentSnapshot;
  industrialOutput: number;
  wholesaleThroughput: number;
  retailSales: number;
  shortageRate: number;
  freightVolumeInTransit: number;
  averageFreightDelay: number;
  averageLogisticsCost: number;
  queuedOrders: number;
  queueDelay: number;
  cumulativeImports: number;
  cumulativeExports: number;
  cumulativeImportValue: number;
  cumulativeExportValue: number;
  businessFormations: number;
  businessClosures: number;
  aggregateFirmHealth: number;
  businessTurnover?: BusinessTurnoverView;
  /** Loss at the next stock check if present stock and business status stand. */
  projectedStockSpoilage?: Readonly<{ units: number; intervalTicks: number }>;
}>;
export type EconomySchedulerStateSnapshot = Readonly<{
  firms: ReturnType<FirmSystem["snapshotState"]>;
  inventories: InventoryStateSnapshot;
  trade: TradeStateSnapshot;
  orders: FreightDemandStateSnapshot;
  freightVehicles: FreightVehicleStateSnapshot;
  nextShipmentId: number;
  lastGraphRevision: number;
  financials: readonly Readonly<{
    firmId: string;
    values: FirmCycleFinancials;
  }>[];
  businessFormations: number;
  businessClosures: number;
  industrialOutput: number;
  wholesaleThroughput: number;
  retailSales: number;
  freightDelayTotal: number;
  freightDeliveries: number;
  logisticsCostTotal: number;
  logisticsShipments: number;
  employment: EmploymentSnapshot;
}>;
export type EconomyTickInputs = Readonly<{
  /** Revision that gates gateway rebuilds; defaults to graph.revision. */
  graphRevision?: number;
  tick: number;
  buildings?: readonly Building[];
  population: number;
  graph: TransportationGraph;
  pathfinding: PathfindingSystem;
  roadTravelTime: (edge: TransportationEdge) => number;
  utilityRatio: number;
  serviceRatio: number;
  personAccessibility: number;
  localDemand: number;
  width: number;
  height: number;
  taxRate: number;
}>;

type MutableFinancials = {
  revenue: number;
  inputCost: number;
  wageCost: number;
  utilityCost: number;
  taxCost: number;
  logisticsCost: number;
  shortagePenalty: number;
  operatingMargin: number;
};
type RoutedCandidate = Readonly<{
  originNode: string;
  destinationNode: string;
  route: RouteResult;
}>;
const CARDINAL = [
  [0, -1],
  [1, 0],
  [0, 1],
  [-1, 0],
] as const;

export class EconomyScheduler {
  readonly firms: FirmSystem;
  readonly labor = new LaborMarketSystem();
  readonly inventories = new InventorySystem();
  readonly production = new ProductionSystem();
  readonly trade = new TradeSystem();
  readonly freightDemand = new FreightDemandSystem();
  readonly freightVehicles = new FreightVehicleSystem();
  readonly lifecycle = new BusinessLifecycleSystem();
  private readonly employmentSystem = new EmploymentSystem();
  private cachedBuildings = new Map<string, Building>();
  private lastGraphRevision = -1;
  private nextShipmentId = 1;
  private financials = new Map<string, MutableFinancials>();
  private industrialOutput = 0;
  private wholesaleThroughput = 0;
  private retailSales = 0;
  private freightDelayTotal = 0;
  private freightDeliveries = 0;
  private logisticsCostTotal = 0;
  private logisticsShipments = 0;
  private businessFormations = 0;
  private businessClosures = 0;
  private employment: EmploymentSnapshot;
  private accountsPolicy: FirmAccountsPolicy | null = null;
  constructor(seed: number) {
    this.firms = new FirmSystem(seed);
    this.employment = this.employmentSystem.evaluate(0, 0);
  }
  /** 6R.3: live-only firm accounts. The frozen V7 oracle never installs one. */
  setAccountsPolicy(policy: FirmAccountsPolicy | null): void {
    this.accountsPolicy = policy;
  }
  private onProductionLabor?: (tick: number, unemployed: number) => void;

  setProductionLaborObserver(
    observer: (tick: number, unemployed: number) => void,
  ): void {
    this.onProductionLabor = observer;
  }

  private laborPolicy:
    | (Pick<LaborMarketSystem, "allocateDetailed"> & {
        requiresReallocation?: (population: number) => boolean;
      })
    | null = null;
  /** 6R.4: live-only skill-matched labor market. The frozen V7 oracle keeps the homogeneous pool. */
  setLaborPolicy(
    policy:
      | (Pick<LaborMarketSystem, "allocateDetailed"> & {
          requiresReallocation?: (population: number) => boolean;
        })
      | null,
  ): void {
    this.laborPolicy = policy;
  }
  private supplierPolicy: SupplierCostPolicy | null = null;
  /** 6R.6: live-only supplier choice by delivered cost. The V7 oracle picks the shortest route. */
  setSupplierPolicy(policy: SupplierCostPolicy | null): void {
    this.supplierPolicy = policy;
  }
  private entrepreneurshipPolicy: EntrepreneurshipPolicy | null = null;
  /** 6R.5: live-only entrepreneurs who weigh market gaps and local skills. */
  setEntrepreneurshipPolicy(policy: EntrepreneurshipPolicy | null): void {
    this.entrepreneurshipPolicy = policy;
  }

  private freightLoadingPolicy: FreightLoadingPolicy | undefined;

  setFreightLoadingPolicy(policy: FreightLoadingPolicy): void {
    this.freightLoadingPolicy = policy;
  }

  tick(input: EconomyTickInputs): EconomyDomainSnapshot {
    const productionTick = input.tick % ECONOMY_CADENCE.production === 0;
    // Run against opening shelves so deliveries, production and returned freight
    // added this tick wait until the next check. The frozen V7 oracle does not
    // install the live economy accounts policy.
    if (this.accountsPolicy && productionTick && input.tick > 0) {
      for (const firm of this.firms.list())
        this.inventories.applyConsumerGoodsSpoilage(firm);
    }
    // Gateways rebuild when the network revision changes. Callers may key this to a persisted
    // revision (graphRevision); the frozen V7 oracle keeps the graph's in-memory counter.
    this.refreshGateways(
      input.graph,
      input.width,
      input.height,
      input.graphRevision ?? input.graph.revision,
    );
    const events = this.freightVehicles.step(
      input.graph,
      input.roadTravelTime,
      input.tick,
      this.freightLoadingPolicy,
    );
    this.applyFreightEvents(events);
    if (input.tick % ECONOMY_CADENCE.lifecycle === 0 && input.buildings) {
      this.cachedBuildings = new Map(
        input.buildings.map((building) => [building.id, { ...building }]),
      );
      const removed = this.firms.syncEligibleBuildings(
        input.buildings,
        input.tick,
        this.accountsPolicy !== null,
      );
      for (const prior of removed)
        this.windUpClosedFirm(
          prior.id,
          prior.status === "operating" || prior.status === "distressed",
        );
      this.runLifecycle(input);
    }
    if (productionTick) {
      this.allocateLabor(input);
      this.onProductionLabor?.(input.tick, this.employment.unemployed);
      this.runProduction(input);
    } else if (this.laborPolicy?.requiresReallocation?.(input.population))
      this.allocateLabor(input);
    if (input.tick % ECONOMY_CADENCE.replenishment === 0) {
      this.freightDemand.createReplenishmentOrders(
        this.firms.list(),
        this.inventories,
        input.tick,
      );
      this.createExportOrders(input);
      this.dispatchWaitingOrders(input);
    }
    return this.snapshot(input.tick);
  }

  /**
   * Synchronous road-change settle for freight vehicles: repairs every
   * vehicle naming a demolished edge (see FreightVehicleSystem) and applies
   * the resulting events exactly as tick() applies step events — cargo
   * cancelled and the order returned to waiting unless its gate disappeared.
   * Reconcile the boundary endpoints too, even if an inbound vehicle has
   * already passed every demolished edge.
   */
  repairRoutesAfterRoadChange(
    graph: TransportationGraph,
    width: number,
    height: number,
  ): void {
    this.refreshGateways(graph, width, height, graph.sourceRoadRevision);
    const events = this.freightVehicles.repairRoutesAfterRoadChange(graph);
    this.applyFreightEvents(events);
  }

  private refreshGateways(
    graph: TransportationGraph,
    width: number,
    height: number,
    revision: number,
  ): void {
    if (revision === this.lastGraphRevision) return;
    this.trade.rebuildGateways(graph, width, height);
    this.lastGraphRevision = revision;
    const gateways = new Set(this.trade.listGateways().map(({ id }) => id));
    // Retire unavailable exports instead of pinning demand to an invalid destination.
    // The ordinary replenishment cadence can then quote an accessible gate.
    for (const vehicle of this.freightVehicles.listVehicles()) {
      const shipment = vehicle.shipment;
      if (
        (shipment.originKind !== "gateway" ||
          gateways.has(shipment.originId)) &&
        (shipment.destinationKind !== "gateway" ||
          gateways.has(shipment.destinationId))
      )
        continue;
      const cargo = this.inventories.getCargo(shipment.id);
      if (cargo) this.inventories.cancelCargo(cargo);
      this.freightVehicles.removeForShipment(shipment.id);
      this.freightDemand.retry(shipment.orderId);
    }
    for (const order of this.freightDemand.listActiveOrders()) {
      if (
        order.destinationKind === "gateway" &&
        !gateways.has(order.destinationId)
      )
        this.freightDemand.cancel(order.id);
    }
  }

  snapshot(
    tick = 0,
    options?: Readonly<{ includeStockSpoilage?: boolean }>,
  ): EconomyDomainSnapshot {
    const list = this.firms.list();
    const active = list.filter(
      (f) => f.status === "operating" || f.status === "distressed",
    );
    const shortage =
      active.length === 0
        ? 0
        : active.reduce((s, f) => s + this.inventories.shortageRatio(f.id), 0) /
          active.length;
    // The HUD asks for this snapshot every animation frame. Shelf projections
    // are read only for the Economy drawer and must not add work to those calls.
    const projectedStockSpoilage =
      options?.includeStockSpoilage && this.accountsPolicy
        ? {
            units: active.reduce(
              (sum, firm) =>
                sum + this.inventories.projectedConsumerGoodsSpoilage(firm),
              0,
            ),
            intervalTicks: ECONOMY_CADENCE.production,
          }
        : undefined;
    const inTransit = this.freightVehicles
      .listVehicles()
      .reduce((s, v) => s + v.shipment.quantity, 0);
    const closed = list.filter((firm) => firm.status === "closed");
    return Object.freeze({
      activeFirms: active.length,
      formingFirms: list.filter((f) => f.status === "forming").length,
      distressedFirms: list.filter((f) => f.status === "distressed").length,
      closedFirms: closed.length,
      employment: { ...this.employment },
      industrialOutput: this.industrialOutput,
      wholesaleThroughput: this.wholesaleThroughput,
      retailSales: this.retailSales,
      shortageRate: shortage,
      freightVolumeInTransit: inTransit,
      averageFreightDelay:
        this.freightDeliveries === 0
          ? 0
          : this.freightDelayTotal / this.freightDeliveries,
      averageLogisticsCost:
        this.logisticsShipments === 0
          ? 0
          : this.logisticsCostTotal / this.logisticsShipments,
      queuedOrders: this.freightDemand.waitingCount(),
      queueDelay: this.freightDemand.waitingAge(tick),
      cumulativeImports: this.trade.cumulativeImports,
      cumulativeExports: this.trade.cumulativeExports,
      cumulativeImportValue: this.trade.cumulativeImportValue,
      cumulativeExportValue: this.trade.cumulativeExportValue,
      businessFormations: this.businessFormations,
      businessClosures: this.businessClosures,
      aggregateFirmHealth:
        active.length === 0
          ? 0
          : active.reduce((s, f) => s + f.cashHealth, 0) / active.length,
      ...(this.accountsPolicy
        ? { businessTurnover: this.businessTurnover(list, closed, tick) }
        : {}),
      ...(projectedStockSpoilage && { projectedStockSpoilage }),
    });
  }

  private businessTurnover(
    firms: readonly Firm[],
    closed: readonly Firm[],
    tick: number,
  ): BusinessTurnoverView {
    let latest: BusinessTurnoverView["latestEconomicExit"] = null;
    const held = new Map<string, number>();
    for (const firm of closed) {
      const exit = readEconomicFirmExit(firm, tick);
      if (!exit) continue;
      if (!latest || exit.tick > latest.tick)
        latest = { tick: exit.tick, reason: exit.reason };
      if (exit.nextApplicationTick <= tick) continue;
      const building = this.cachedBuildings.get(firm.buildingId);
      if (!building || !isFirmPremises(firm, building)) continue;
      held.set(
        firm.buildingId,
        Math.max(held.get(firm.buildingId) ?? 0, exit.nextApplicationTick),
      );
    }
    // Earlier saves could reopen during what is now the hold window. Do not
    // treat any already-admitted successor as a held premise after loading.
    if (held.size > 0) {
      for (const firm of firms)
        if (firm.status !== "closed") held.delete(firm.buildingId);
    }
    let nextApplicationTick: number | null = null;
    for (const next of held.values())
      if (nextApplicationTick === null || next < nextApplicationTick)
        nextApplicationTick = next;
    return Object.freeze({
      heldPremises: held.size,
      nextApplicationTick,
      latestEconomicExit: latest ? Object.freeze(latest) : null,
    });
  }

  removeBuilding(buildingId: string, tick: number): void {
    if (this.accountsPolicy) this.cachedBuildings.delete(buildingId);
    const firm = this.firms.getByBuildingId(buildingId);
    if (!firm) return;
    const opened = firm.status === "operating" || firm.status === "distressed";
    this.firms.update(firm.id, {
      status: "closed",
      closureTick: tick,
      filledJobs: 0,
      vacancies: 0,
      distressReason: FIRM_EXIT_REASON.removed,
    });
    this.windUpClosedFirm(firm.id, opened);
  }
  getFirmAtBuilding(buildingId: string): Firm | undefined {
    return this.firms.getByBuildingId(buildingId);
  }
  getFirmInventories(firmId: string) {
    return this.inventories.listForFirm(firmId);
  }
  getFirmFinancials(firmId: string): FirmCycleFinancials {
    const values = this.financials.get(firmId) ?? this.blankFinancials();
    return {
      ...values,
      operatingMargin:
        values.revenue -
        values.inputCost -
        values.wageCost -
        values.utilityCost -
        values.taxCost -
        values.logisticsCost -
        values.shortagePenalty,
    };
  }
  snapshotState(): EconomySchedulerStateSnapshot {
    return {
      firms: this.firms.snapshotState(),
      inventories: this.inventories.snapshotState(),
      trade: this.trade.snapshotState(),
      orders: this.freightDemand.snapshotState(),
      freightVehicles: this.freightVehicles.snapshotState(),
      nextShipmentId: this.nextShipmentId,
      lastGraphRevision: this.lastGraphRevision,
      financials: [...this.financials.entries()]
        .sort(([a], [b]) => a.localeCompare(b))
        .map(([firmId, values]) => ({ firmId, values: { ...values } })),
      businessFormations: this.businessFormations,
      businessClosures: this.businessClosures,
      industrialOutput: this.industrialOutput,
      wholesaleThroughput: this.wholesaleThroughput,
      retailSales: this.retailSales,
      freightDelayTotal: this.freightDelayTotal,
      freightDeliveries: this.freightDeliveries,
      logisticsCostTotal: this.logisticsCostTotal,
      logisticsShipments: this.logisticsShipments,
      employment: { ...this.employment },
    };
  }
  restoreState(state: EconomySchedulerStateSnapshot): void {
    if (!Number.isSafeInteger(state.nextShipmentId) || state.nextShipmentId < 1)
      throw new Error("invalid shipment ID counter");
    for (const vehicle of state.freightVehicles.vehicles) {
      const match = /^shipment:([1-9]\d*)$/.exec(vehicle.shipment.id);
      if (
        match &&
        (!Number.isSafeInteger(Number(match[1])) ||
          Number(match[1]) >= state.nextShipmentId)
      )
        throw new Error("invalid shipment ID counter");
    }
    this.firms.restoreState(state.firms);
    this.inventories.restoreState(state.inventories);
    this.trade.restoreState(state.trade);
    this.freightDemand.restoreState(state.orders);
    this.freightVehicles.restoreState(state.freightVehicles);
    this.nextShipmentId = state.nextShipmentId;
    this.lastGraphRevision = state.lastGraphRevision;
    this.financials = new Map(
      state.financials.map((item) => [item.firmId, { ...item.values }]),
    );
    this.businessFormations = state.businessFormations;
    this.businessClosures = state.businessClosures;
    this.industrialOutput = state.industrialOutput;
    this.wholesaleThroughput = state.wholesaleThroughput;
    this.retailSales = state.retailSales;
    this.freightDelayTotal = state.freightDelayTotal;
    this.freightDeliveries = state.freightDeliveries;
    this.logisticsCostTotal = state.logisticsCostTotal;
    this.logisticsShipments = state.logisticsShipments;
    this.employment = { ...state.employment };
  }
  restoreDerivedContext(buildings: readonly Building[]): void {
    this.cachedBuildings = new Map(
      buildings.map((building) => [building.id, { ...building }]),
    );
  }

  private runLifecycle(input: EconomyTickInputs): void {
    const gateways = this.trade.listGateways();
    const atOpen = this.firms.list();
    const settle = (firm: Firm) =>
      (firm.status === "operating" || firm.status === "distressed") &&
      firm.formationTick < input.tick;
    // Today's entrants start operating with the production pass after this
    // settlement boundary. Older live applicants may have formed long ago.
    const liveSettlement = this.accountsPolicy
      ? atOpen.filter(settle)
      : undefined;
    let market = atOpen;
    for (const firm of atOpen) {
      if (firm.status !== "forming") continue;
      const access = this.accessNodesForFirm(firm, input.graph);
      const reachable = access.some((nodeId) =>
        gateways.some(
          (gateway) =>
            input.pathfinding.findRoute(input.graph, nodeId, gateway.nodeId, {
              costKey: "freight-free-flow",
            }) !== null,
        ),
      );
      if (!reachable) continue;
      const opportunity = this.entrepreneurshipPolicy?.evaluate(firm, market, {
        population: input.population,
        accessibility: input.personAccessibility,
        utilityRatio: input.utilityRatio,
        tick: input.tick,
      });
      const score = this.lifecycle.scoreFormation({
        reachableGateway: reachable,
        utilityRatio: input.utilityRatio,
        laborAvailability:
          this.employment.workforce === 0
            ? 1
            : Math.max(0, 1 - this.employment.unemploymentRate),
        accessibility: input.personAccessibility,
        localDemand: Math.min(1, input.localDemand),
        sectorGap: opportunity?.sectorGap ?? 1,
        taxRate: input.taxRate,
      });
      if (!(score >= LIFECYCLE.formationThreshold)) continue;
      this.firms.update(firm.id, {
        status: "operating",
        vacancies: firm.jobCapacity,
      });
      const opened = {
        ...firm,
        status: "operating" as const,
        vacancies: firm.jobCapacity,
      };
      this.inventories.syncFirm(opened);
      this.financials.set(firm.id, this.blankFinancials());
      this.accountsPolicy?.open(opened, opportunity?.sector);
      this.businessFormations++;
      // Keep the same input identity for rejected applications to share the
      // existing labor-fit cache, and refresh it whenever an entrant changes supply.
      if (this.entrepreneurshipPolicy)
        market = market.map((current) =>
          current.id === firm.id ? opened : current,
        );
    }
    // Keep the historical V7 oracle's original order and eligibility in the
    // absence of live firm accounts.
    for (const firm of liveSettlement ?? this.firms.list().filter(settle)) {
      const accrual = this.financials.get(firm.id) ?? this.blankFinancials();
      const taxCost = accrual.revenue * Math.max(0, input.taxRate);
      const values = {
        ...accrual,
        taxCost,
        operatingMargin:
          accrual.revenue -
          accrual.inputCost -
          accrual.wageCost -
          accrual.utilityCost -
          taxCost -
          accrual.logisticsCost -
          accrual.shortagePenalty,
      };
      const settlement = this.accountsPolicy?.settle(firm, values, {
        taxRate: input.taxRate,
        productionCycles:
          ECONOMY_CADENCE.lifecycle / ECONOMY_CADENCE.production,
        inventoryValue: this.inventoryValue(firm.id),
      });
      const evaluated = this.lifecycle.evaluateFirm(firm, values, input.tick);
      const closing = settlement?.insolvent
        ? {
            ...evaluated,
            status: "closed" as const,
            closureTick: input.tick,
            distressReason: FIRM_EXIT_REASON.insolvent,
          }
        : evaluated;
      if (closing.status === "closed") {
        this.firms.update(
          firm.id,
          this.accountsPolicy
            ? { ...closing, filledJobs: 0, vacancies: 0 }
            : closing,
        );
        this.windUpClosedFirm(firm.id, true);
        continue;
      }
      const jobCapacity = settlement?.jobCapacity;
      if (jobCapacity !== undefined && jobCapacity !== firm.jobCapacity) {
        const filledJobs = Math.min(firm.filledJobs, jobCapacity);
        this.firms.update(firm.id, {
          ...closing,
          jobCapacity,
          filledJobs,
          vacancies: jobCapacity - filledJobs,
        });
      } else {
        this.firms.update(firm.id, closing);
      }
      this.financials.set(firm.id, this.blankFinancials());
    }
  }
  private allocateLabor(input: EconomyTickInputs): void {
    const allocation = (this.laborPolicy ?? this.labor).allocateDetailed(
      this.firms.list(),
      input.population,
      {
        accessibility: input.personAccessibility,
        utilityRatio: input.utilityRatio,
        tick: input.tick,
      },
    );
    for (const firm of this.firms.list()) {
      const filled = allocation.filledByFirm[firm.id] ?? 0;
      if (firm.status === "operating" || firm.status === "distressed")
        this.firms.update(firm.id, {
          filledJobs: filled,
          vacancies: Math.max(0, firm.jobCapacity - filled),
        });
    }
    this.employment = allocation.snapshot;
  }
  private runProduction(input: EconomyTickInputs): void {
    for (const firm of this.firms
      .list()
      .filter((f) => f.status === "operating" || f.status === "distressed")) {
      const result = this.production.runFirmCycle(firm, this.inventories, {
        utilityRatio: input.utilityRatio,
        serviceRatio: input.serviceRatio,
        localDemand: input.localDemand,
        installedCapacity: this.accountsPolicy !== null,
      });
      const acc = this.accrual(firm.id);
      acc.wageCost += firm.filledJobs * ECONOMY_PRICES.wagePerJob;
      acc.utilityCost +=
        firm.filledJobs *
        ECONOMY_PRICES.utilityPerJob *
        (2 - Math.max(0, Math.min(1, input.utilityRatio)));
      acc.shortagePenalty += result.lostOutputFromInputShortage * 2;
      if (firm.archetype === "retail_local") {
        const revenue =
          result.soldConsumerGoods * ECONOMY_PRICES.consumer_goods;
        this.retailSales += revenue;
        acc.revenue += revenue;
      } else if (firm.archetype === "wholesale_logistics")
        this.wholesaleThroughput += result.throughput;
      else this.industrialOutput += result.throughput;
      this.financials.set(firm.id, acc);
    }
  }
  private createExportOrders(input: EconomyTickInputs): void {
    const gateways = this.trade
      .listGateways()
      .filter((gateway) => gateway.exportCapacity > 0);
    if (gateways.length === 0) return;
    for (const firm of this.firms
      .list()
      .filter(
        (f) =>
          f.status === "operating" &&
          (f.archetype === "light_manufacturing" ||
            f.archetype === "assembly_manufacturing"),
      )) {
      const inv = this.inventories.get(firm.id, "manufactured_goods");
      const existing = this.freightDemand.hasActiveExport(firm.id);
      const surplus = Math.max(0, inv.onHand - Math.max(5, inv.targetStock));
      if (existing || surplus < 5) continue;
      const starts = this.accessNodesForFirm(firm, input.graph);
      let best: { gatewayId: string; cost: number } | null = null;
      for (const gateway of gateways) {
        for (const start of starts) {
          const route = input.pathfinding.findRoute(
            input.graph,
            start,
            gateway.nodeId,
            {
              edgeCost: input.roadTravelTime,
              costKey: `freight:${Math.floor(input.tick / 10)}`,
            },
          );
          if (!route) continue;
          const cost = this.routeCost(route, input);
          if (
            !best ||
            cost < best.cost - 1e-9 ||
            (Math.abs(cost - best.cost) <= 1e-9 &&
              gateway.id.localeCompare(best.gatewayId) < 0)
          )
            best = { gatewayId: gateway.id, cost };
        }
      }
      if (best)
        this.freightDemand.createExportOrder(
          firm.id,
          "manufactured_goods",
          Math.min(10, surplus),
          best.gatewayId,
          input.tick,
        );
    }
  }
  private gatewayImportWorkPolicy?: (gateway: FreightGateway) => number | null;

  setGatewayImportWorkPolicy(
    policy: (gateway: FreightGateway) => number | null,
  ): void {
    this.gatewayImportWorkPolicy = policy;
  }

  private dispatchWaitingOrders(input: EconomyTickInputs): void {
    const workAllowance = new Map<string, number>();
    if (this.gatewayImportWorkPolicy) {
      for (const gateway of this.trade.listGateways()) {
        const quantity = this.gatewayImportWorkPolicy(gateway);
        if (quantity !== null) workAllowance.set(gateway.id, quantity);
      }
    }
    for (const order of this.freightDemand
      .listActiveOrders()
      .filter((o) => o.status === "waiting")
      .sort((a, b) => b.priority - a.priority || a.id.localeCompare(b.id))) {
      if (!this.freightVehicles.hasDispatchCapacity()) break;
      const destinationNodes = this.destinationNodes(order, input.graph);
      if (destinationNodes.length === 0) continue;
      const candidates = this.candidates(order, workAllowance);
      const policy = this.supplierPolicy;
      const quoted = policy
        ? new Map<string, { candidate: FreightCandidate; routeCost: number }>()
        : undefined;
      const choice = this.freightDemand.matchOrder(
        order,
        candidates,
        (candidate) => {
          const routed = this.bestCandidateRoute(
            candidate,
            destinationNodes,
            input,
          );
          if (!routed) return Infinity;
          const routeCost = this.routeCost(routed.route, input);
          if (!policy) return routeCost;
          quoted?.set(`${candidate.kind}:${candidate.id}`, {
            candidate,
            routeCost,
          });
          return policy.deliveredCost(order, candidate, routeCost);
        },
      );
      if (!choice) continue;
      const routed = this.bestCandidateRoute(
        {
          kind: choice.originKind,
          id: choice.originId,
          available: choice.quantity,
        },
        destinationNodes,
        input,
      );
      if (!routed) continue;
      // The shipment's generalized cost stays the congested route cost, which logistics accounting uses.
      const match = policy
        ? { ...choice, generalizedCost: this.routeCost(routed.route, input) }
        : choice;
      if (!this.dispatchMatch(order, match, routed, input)) continue;
      policy?.recordChoice(
        order,
        choice.originKind,
        choice.originId,
        choice.generalizedCost,
        quoted?.get(`${choice.originKind}:${choice.originId}`),
      );
      const remaining = workAllowance.get(match.originId);
      if (match.originKind === "gateway" && remaining !== undefined)
        workAllowance.set(match.originId, remaining - match.quantity);
    }
  }
  private dispatchMatch(
    order: FreightOrder,
    match: FreightMatch,
    routed: RoutedCandidate,
    input: EconomyTickInputs,
  ): boolean {
    if (this.nextShipmentId >= Number.MAX_SAFE_INTEGER) return false;
    const shipmentId = `shipment:${this.nextShipmentId++}`;
    try {
      if (match.originKind === "firm")
        this.inventories.dispatchCargo(
          match.originId,
          match.commodity,
          match.quantity,
          shipmentId,
        );
      else
        this.inventories.createExternalCargo(
          match.commodity,
          match.quantity,
          shipmentId,
        );
    } catch {
      return false;
    }
    const shipment: FreightShipment = {
      id: shipmentId,
      orderId: order.id,
      commodity: match.commodity,
      quantity: match.quantity,
      vehicleWeight: Math.max(1, match.quantity / 10),
      originKind: match.originKind,
      originId: match.originId,
      destinationKind: match.destinationKind,
      destinationId: match.destinationId,
      originNodeId: routed.originNode,
      destinationNodeId: routed.destinationNode,
      createdTick: input.tick,
      generalizedCost: match.generalizedCost,
    };
    this.freightVehicles.dispatch(shipment, routed.route, input.tick);
    this.freightDemand.markDispatched(order.id, shipmentId);
    this.logisticsCostTotal += match.generalizedCost;
    this.logisticsShipments++;
    const costTarget =
      match.destinationKind === "firm"
        ? match.destinationId
        : (order.originFirmId ?? "");
    if (costTarget) {
      const acc = this.accrual(costTarget);
      acc.logisticsCost += match.generalizedCost * 0.1;
      this.financials.set(costTarget, acc);
    }
    return true;
  }
  private applyFreightEvents(
    events: ReturnType<FreightVehicleSystem["step"]>,
  ): void {
    for (const event of events) {
      const token = this.inventories.getCargo(event.shipment.id);
      if (!token) continue;
      if (event.type === "delivered") {
        if (event.shipment.destinationKind === "firm")
          this.inventories.receiveCargo(event.shipment.destinationId, token);
        else this.inventories.completeExport(token);
        if (event.shipment.originKind === "gateway")
          this.trade.recordImport(
            event.shipment.quantity,
            event.shipment.quantity * ECONOMY_PRICES[event.shipment.commodity],
          );
        if (event.shipment.destinationKind === "gateway")
          this.trade.recordExport(
            event.shipment.quantity,
            event.shipment.quantity * ECONOMY_PRICES[event.shipment.commodity],
          );
        if (event.shipment.originKind === "firm") {
          const acc = this.accrual(event.shipment.originId);
          acc.revenue +=
            event.shipment.quantity * ECONOMY_PRICES[event.shipment.commodity];
          this.financials.set(event.shipment.originId, acc);
        }
        if (event.shipment.destinationKind === "firm") {
          const acc = this.accrual(event.shipment.destinationId);
          acc.inputCost +=
            event.shipment.quantity * ECONOMY_PRICES[event.shipment.commodity];
          this.financials.set(event.shipment.destinationId, acc);
        }
        this.freightDemand.markDelivered(event.shipment.orderId);
        this.freightDelayTotal += event.delayTicks;
        this.freightDeliveries++;
      } else {
        this.inventories.cancelCargo(token);
        this.freightDemand.retry(event.shipment.orderId);
      }
    }
  }
  /** Market value of the goods a firm holds: collateral against its working-capital debt. */
  inventoryValue(firmId: string): number {
    const held = this.inventories.listForFirm(firmId);
    return (Object.keys(held) as Commodity[]).reduce(
      (sum, commodity) =>
        sum + Math.max(0, held[commodity].onHand) * ECONOMY_PRICES[commodity],
      0,
    );
  }
  private accrual(firmId: string): MutableFinancials {
    return { ...(this.financials.get(firmId) ?? this.blankFinancials()) };
  }
  private blankFinancials(): MutableFinancials {
    return {
      revenue: 0,
      inputCost: 0,
      wageCost: 0,
      utilityCost: 0,
      taxCost: 0,
      logisticsCost: 0,
      shortagePenalty: 0,
      operatingMargin: 0,
    };
  }
  /**
   * The one wind-up every closure path runs: settle the firm's account through
   * the accounts policy (cash repays lenders, remaining debt is written off),
   * cancel its freight and drop its inventories and accrual financials. The
   * firm record itself is closed by the caller before this runs. Only a firm
   * that had opened (operating/distressed) counts as a business closure: a
   * forming firm was never counted as a formation, so closing it must not
   * count as a closure either.
   */
  private windUpClosedFirm(firmId: string, countClosure: boolean): void {
    this.accountsPolicy?.close(firmId);
    this.cleanupClosedFirm(firmId);
    this.financials.delete(firmId);
    if (countClosure) this.businessClosures++;
  }
  private cleanupClosedFirm(firmId: string): void {
    this.freightDemand.cancelForFirm(firmId);
    for (const vehicle of this.freightVehicles.listVehicles()) {
      const s = vehicle.shipment;
      if (s.originId !== firmId && s.destinationId !== firmId) continue;
      const token = this.inventories.getCargo(s.id);
      if (token) {
        try {
          this.inventories.cancelCargo(token);
        } catch {
          /* intentional: token may already be settled; vehicle/order removal below proceeds regardless */
        }
      }
      this.freightVehicles.removeForShipment(s.id);
      this.freightDemand.cancel(s.orderId);
    }
    this.inventories.removeFirm(firmId);
  }
  private candidates(
    order: FreightOrder,
    workAllowance: ReadonlyMap<string, number>,
  ): FreightCandidate[] {
    if (order.destinationKind === "gateway" && order.originFirmId) {
      const inv = this.inventories.get(order.originFirmId, order.commodity);
      return [{ kind: "firm", id: order.originFirmId, available: inv.onHand }];
    }
    const result: FreightCandidate[] = [];
    if (order.commodity !== "industrial_inputs") {
      for (const firm of this.firms
        .list()
        .filter((f) => f.status === "operating" || f.status === "distressed")) {
        if (firm.id === order.destinationId) continue;
        const available = this.inventories.get(firm.id, order.commodity).onHand;
        if (available >= order.quantity)
          result.push({ kind: "firm", id: firm.id, available });
      }
    }
    for (const gateway of this.trade.listGateways())
      result.push({
        kind: "gateway",
        id: gateway.id,
        available: workAllowance.get(gateway.id) ?? Infinity,
      });
    return result;
  }
  private destinationNodes(
    order: FreightOrder,
    graph: TransportationGraph,
  ): string[] {
    if (order.destinationKind === "gateway") {
      const node = this.trade.getGateway(order.destinationId)?.nodeId;
      return node ? [node] : [];
    }
    return this.accessNodesForFirm(this.firms.get(order.destinationId), graph);
  }
  private candidateNodes(
    id: string,
    kind: "firm" | "gateway",
    graph: TransportationGraph,
  ): string[] {
    if (kind === "gateway") {
      const node = this.trade.getGateway(id)?.nodeId;
      return node ? [node] : [];
    }
    return this.accessNodesForFirm(this.firms.get(id), graph);
  }
  private accessNodesForFirm(
    firm: Firm | undefined,
    graph: TransportationGraph,
  ): string[] {
    if (!firm) return [];
    const building = this.cachedBuildings.get(firm.buildingId);
    if (!building) return [];
    return CARDINAL.map(
      ([dx, dy]) => graph.findNodeAt(building.x + dx, building.y + dy)?.id,
    )
      .filter((id): id is string => id !== undefined)
      .sort();
  }
  private bestCandidateRoute(
    candidate: FreightCandidate,
    destinationNodes: readonly string[],
    input: EconomyTickInputs,
  ): RoutedCandidate | null {
    const origins = this.candidateNodes(
      candidate.id,
      candidate.kind,
      input.graph,
    );
    let best: RoutedCandidate | null = null;
    for (const originNode of origins) {
      for (const destinationNode of destinationNodes) {
        const route = input.pathfinding.findRoute(
          input.graph,
          originNode,
          destinationNode,
          {
            edgeCost: input.roadTravelTime,
            costKey: `freight:${Math.floor(input.tick / 10)}`,
          },
        );
        if (!route) continue;
        if (
          !best ||
          route.totalCost < best.route.totalCost - 1e-9 ||
          (Math.abs(route.totalCost - best.route.totalCost) <= 1e-9 &&
            `${originNode}|${destinationNode}`.localeCompare(
              `${best.originNode}|${best.destinationNode}`,
            ) < 0)
        )
          best = { originNode, destinationNode, route };
      }
    }
    return best;
  }
  private routeCost(route: RouteResult, input: EconomyTickInputs): number {
    return route.edgeIds.reduce((s, id) => {
      const edge = input.graph.getEdge(id);
      return s + (edge ? input.roadTravelTime(edge) : 0);
    }, 0);
  }
}

// ---- 6R.3 firm accounts and the economic ledger.
// Every material cash movement is a transfer between two ledger accounts, held in
// integer cents, so the ledger always sums to zero: money is conserved by
// construction. Firms post the closed lifecycle cycle's accruals (the same ones the
// business lifecycle evaluates) against households, landlords, utilities, lenders,
// the municipality and the wider region. Negative cash is financed by lenders; a firm
// whose debt passes its credit limit is insolvent and closes.
/** inventoryValue: goods on hand at market value, which secures working-capital borrowing. */
export type SettlementContext = Readonly<{
  taxRate: number;
  productionCycles: number;
  inventoryValue: number;
}>;
export type FirmAccountsPolicy = {
  open(firm: Firm, sector?: SectorId): void;
  /** jobCapacity: the capacity the firm expands or contracts to, when it changes. */
  settle(
    firm: Firm,
    values: FirmCycleFinancials,
    context: SettlementContext,
  ): Readonly<{ insolvent: boolean; jobCapacity?: number }>;
  close(firmId: string): void;
};
export const STATEMENT_LINES = [
  "revenue",
  "inputs",
  "payroll",
  "rent",
  "utilities",
  "logistics",
  "taxes",
  "interest",
  "capex",
] as const;
export type StatementLine = (typeof STATEMENT_LINES)[number];
export type FirmStatement = Readonly<Record<StatementLine | "profit", number>>;
type NamedAccount = (typeof LEDGER_ACCOUNTS)[number];
type AccountRecord = {
  firmId: string;
  sector: SectorId;
  cash: number;
  debt: number;
  last: Record<StatementLine, number>;
  cumulativeRevenue: number;
  cumulativeProfit: number;
  cycles: number;
};
export type FirmAccountView = Readonly<{
  firmId: string;
  sector: SectorId;
  sectorLabel: string;
  cash: number;
  debt: number;
  creditLimit: number;
  lastCycle: FirmStatement;
  cumulativeRevenue: number;
  cumulativeProfit: number;
  cycles: number;
}>;
export type SectorSummary = Readonly<{
  sector: SectorId;
  label: string;
  firms: number;
  cash: number;
  debt: number;
  lastProfit: number;
}>;
export type FirmAccountsSnapshot = Readonly<{
  accounts: readonly Readonly<AccountRecord>[];
  balances: Readonly<Record<NamedAccount, number>>;
  flows: Readonly<Record<StatementLine, number>>;
  writtenOff: number;
  insolvencies: number;
}>;

const blankLines = (): Record<StatementLine, number> => ({
  revenue: 0,
  inputs: 0,
  payroll: 0,
  rent: 0,
  utilities: 0,
  logistics: 0,
  taxes: 0,
  interest: 0,
  capex: 0,
});
const cents = (value: number): number =>
  Number.isFinite(value) ? Math.max(0, Math.round(value * 100)) : 0;
const profitOf = (lines: Record<StatementLine, number>): number =>
  lines.revenue -
  lines.inputs -
  lines.payroll -
  lines.rent -
  lines.utilities -
  lines.logistics -
  lines.taxes -
  lines.interest;
const COUNTERPARTY: Readonly<
  Record<Exclude<StatementLine, "revenue">, NamedAccount>
> = {
  inputs: "region",
  payroll: "households",
  rent: "landlords",
  utilities: "utilities",
  logistics: "region",
  taxes: "municipal",
  interest: "lenders",
  capex: "region",
};
const PRODUCTION_CYCLES =
  ECONOMY_CADENCE.lifecycle / ECONOMY_CADENCE.production;

/** Stable FNV-1a hash: the same firm id always maps to the same sector. */
function stableHash(text: string): number {
  let hash = 0x811c9dc5;
  for (let i = 0; i < text.length; i++)
    hash = Math.imul(hash ^ text.charCodeAt(i), 0x01000193) >>> 0;
  return hash;
}
export function sectorCandidates(
  archetype: FirmArchetype,
): readonly SectorId[] {
  return SECTOR_IDS.filter(
    (id) =>
      SECTORS[id].operatesAs === "firm" &&
      SECTORS[id].archetypes.includes(archetype),
  );
}
/** 6R.1 transitional mapping: a V7 firm joins a sector its current goods flows support. */
export function sectorForFirm(
  firmId: string,
  archetype: FirmArchetype,
): SectorId {
  const candidates = sectorCandidates(archetype);
  return candidates[stableHash(firmId) % candidates.length] ?? "retail";
}

export class FirmAccountsSystem implements FirmAccountsPolicy {
  private accounts = new Map<string, AccountRecord>();
  private balances = new Map<NamedAccount, number>(
    LEDGER_ACCOUNTS.map((name) => [name, 0]),
  );
  private flows = blankLines();
  private writtenOff = 0;
  private insolvencies = 0;

  open(firm: Firm, sector?: SectorId): void {
    if (this.accounts.has(firm.id)) return;
    const chosen =
      sector &&
      SECTORS[sector].operatesAs === "firm" &&
      SECTORS[sector].archetypes.includes(firm.archetype)
        ? sector
        : sectorForFirm(firm.id, firm.archetype);
    // No fabricated history: a new or migrated firm starts with zero cash, zero debt.
    this.accounts.set(firm.id, {
      firmId: firm.id,
      sector: chosen,
      cash: 0,
      debt: 0,
      last: blankLines(),
      cumulativeRevenue: 0,
      cumulativeProfit: 0,
      cycles: 0,
    });
  }

  settle(
    firm: Firm,
    values: FirmCycleFinancials,
    context: SettlementContext,
  ): Readonly<{ insolvent: boolean; jobCapacity?: number }> {
    this.open(firm);
    const account = this.accounts.get(firm.id)!;
    const sector = SECTORS[account.sector];
    const cycles = Math.max(0, context.productionCycles);
    const lines = blankLines();
    lines.revenue = cents(values.revenue * sector.priceMultiplier);
    lines.inputs = cents(values.inputCost);
    lines.payroll = cents(values.wageCost * sector.wageMultiplier);
    lines.rent = cents(firm.jobCapacity * sector.rentPerJob * cycles);
    lines.utilities = cents(values.utilityCost * sector.energyIntensity);
    lines.logistics = cents(values.logisticsCost);
    lines.taxes = Math.round(lines.revenue * Math.max(0, context.taxRate));
    lines.interest = Math.round(
      account.debt * FIRM_ACCOUNT_RULES.interestRatePerCycle,
    );
    lines.capex = cents(firm.jobCapacity * sector.capexPerJob * cycles);
    this.transfer(
      firm.archetype === "retail_local" ? "households" : "region",
      account,
      lines.revenue,
    );
    for (const line of STATEMENT_LINES) {
      if (line === "revenue") continue;
      this.transfer(account, COUNTERPARTY[line], lines[line]);
    }
    for (const line of STATEMENT_LINES) this.flows[line] += lines[line];
    if (account.cash < 0) {
      const borrow = -account.cash;
      this.transfer("lenders", account, borrow);
      account.debt += borrow;
    } else {
      const repay = Math.min(
        account.debt,
        Math.max(
          0,
          account.cash -
            this.payrollCents(
              firm,
              account.sector,
              FIRM_ACCOUNT_RULES.cashBufferPayrollCycles,
            ),
        ),
      );
      if (repay > 0) {
        this.transfer(account, "lenders", repay);
        account.debt -= repay;
      }
    }
    account.last = lines;
    account.cycles++;
    account.cumulativeRevenue += lines.revenue;
    account.cumulativeProfit += profitOf(lines);
    const insolvent =
      account.debt >
      this.payrollCents(
        firm,
        account.sector,
        FIRM_ACCOUNT_RULES.creditLimitPayrollCycles,
      ) +
        cents(context.inventoryValue);
    if (insolvent) {
      this.insolvencies++;
      return { insolvent };
    }
    const jobCapacity = this.resize(firm, account);
    return jobCapacity === undefined
      ? { insolvent }
      : { insolvent, jobCapacity };
  }

  /** Winds a closed firm up: cash repays lenders, unpaid debt is written off, the rest returns to owners. */
  close(firmId: string): void {
    const account = this.accounts.get(firmId);
    if (!account) return;
    const repay = Math.min(Math.max(0, account.cash), account.debt);
    this.transfer(account, "lenders", repay);
    account.debt -= repay;
    this.writtenOff += account.debt;
    if (account.cash > 0) this.transfer(account, "households", account.cash);
    this.accounts.delete(firmId);
  }

  /** The sector a firm's account is in, or the stable transitional mapping before it has one. */
  sectorOf(firm: Firm): SectorId {
    return (
      this.accounts.get(firm.id)?.sector ??
      sectorForFirm(firm.id, firm.archetype)
    );
  }

  /** Opens zero-balance accounts for active firms and winds up accounts of firms that are gone. */
  reconcile(firms: readonly Firm[]): void {
    const active = new Map(
      firms
        .filter(
          (firm) => firm.status === "operating" || firm.status === "distressed",
        )
        .map((firm) => [firm.id, firm]),
    );
    for (const firmId of [...this.accounts.keys()].sort())
      if (!active.has(firmId)) this.close(firmId);
    for (const firm of [...active.values()].sort((a, b) =>
      a.id.localeCompare(b.id),
    ))
      this.open(firm);
  }

  view(firm: Firm): FirmAccountView | undefined {
    const account = this.accounts.get(firm.id);
    if (!account) return undefined;
    const last = Object.fromEntries(
      STATEMENT_LINES.map((line) => [line, account.last[line] / 100]),
    ) as Record<StatementLine, number>;
    return Object.freeze({
      firmId: account.firmId,
      sector: account.sector,
      sectorLabel: SECTORS[account.sector].label,
      cash: account.cash / 100,
      debt: account.debt / 100,
      creditLimit:
        this.payrollCents(
          firm,
          account.sector,
          FIRM_ACCOUNT_RULES.creditLimitPayrollCycles,
        ) / 100,
      lastCycle: Object.freeze({
        ...last,
        profit: profitOf(account.last) / 100,
      }),
      cumulativeRevenue: account.cumulativeRevenue / 100,
      cumulativeProfit: account.cumulativeProfit / 100,
      cycles: account.cycles,
    });
  }

  sectorSummary(): readonly SectorSummary[] {
    const totals = new Map<
      SectorId,
      { firms: number; cash: number; debt: number; lastProfit: number }
    >();
    for (const account of this.accounts.values()) {
      const total = totals.get(account.sector) ?? {
        firms: 0,
        cash: 0,
        debt: 0,
        lastProfit: 0,
      };
      total.firms++;
      total.cash += account.cash;
      total.debt += account.debt;
      total.lastProfit += profitOf(account.last);
      totals.set(account.sector, total);
    }
    return SECTOR_IDS.filter((id) => totals.has(id)).map((id) => {
      const total = totals.get(id)!;
      return Object.freeze({
        sector: id,
        label: SECTORS[id].label,
        firms: total.firms,
        cash: total.cash / 100,
        debt: total.debt / 100,
        lastProfit: total.lastProfit / 100,
      });
    });
  }

  ledger(): Readonly<{
    balances: Readonly<Record<NamedAccount, number>>;
    firmCash: number;
    total: number;
    flows: Readonly<Record<StatementLine, number>>;
    writtenOff: number;
    insolvencies: number;
    firmDebt: number;
  }> {
    const balances = Object.fromEntries(
      LEDGER_ACCOUNTS.map((name) => [
        name,
        (this.balances.get(name) ?? 0) / 100,
      ]),
    ) as Record<NamedAccount, number>;
    const firmCash = [...this.accounts.values()].reduce(
      (sum, account) => sum + account.cash,
      0,
    );
    const firmDebt = [...this.accounts.values()].reduce(
      (sum, account) => sum + account.debt,
      0,
    );
    return Object.freeze({
      balances,
      firmCash: firmCash / 100,
      firmDebt: firmDebt / 100,
      total: this.ledgerTotalCents() / 100,
      flows: Object.freeze(
        Object.fromEntries(
          STATEMENT_LINES.map((line) => [line, this.flows[line] / 100]),
        ) as Record<StatementLine, number>,
      ),
      writtenOff: this.writtenOff / 100,
      insolvencies: this.insolvencies,
    });
  }

  /** Sum of every ledger balance in cents. Zero whenever the ledger is consistent. */
  ledgerTotalCents(): number {
    let total = 0;
    for (const value of this.balances.values()) total += value;
    for (const account of this.accounts.values()) total += account.cash;
    return total;
  }

  snapshot(): FirmAccountsSnapshot {
    return {
      accounts: [...this.accounts.values()]
        .sort((a, b) => a.firmId.localeCompare(b.firmId))
        .map((account) => ({ ...account, last: { ...account.last } })),
      balances: Object.fromEntries(
        LEDGER_ACCOUNTS.map((name) => [name, this.balances.get(name) ?? 0]),
      ) as Record<NamedAccount, number>,
      flows: { ...this.flows },
      writtenOff: this.writtenOff,
      insolvencies: this.insolvencies,
    };
  }

  restore(snapshot: FirmAccountsSnapshot): void {
    const integer = (
      value: unknown,
      label: string,
      min = -Infinity,
    ): number => {
      if (
        typeof value !== "number" ||
        !Number.isSafeInteger(value) ||
        value < min
      )
        throw new Error(`invalid firm accounts ${label}`);
      return value;
    };
    if (
      !snapshot ||
      !Array.isArray(snapshot.accounts) ||
      !snapshot.balances ||
      typeof snapshot.balances !== "object" ||
      !snapshot.flows ||
      typeof snapshot.flows !== "object"
    )
      throw new Error("invalid firm accounts snapshot");
    const accounts = new Map<string, AccountRecord>();
    for (const raw of snapshot.accounts as readonly Readonly<AccountRecord>[]) {
      if (typeof raw?.firmId !== "string" || accounts.has(raw.firmId))
        throw new Error("invalid firm accounts firm id");
      if (
        !SECTOR_IDS.includes(raw.sector) ||
        SECTORS[raw.sector].operatesAs !== "firm"
      )
        throw new Error(`invalid firm accounts sector: ${String(raw.sector)}`);
      const last = blankLines();
      for (const line of STATEMENT_LINES)
        last[line] = integer(raw.last?.[line], `last.${line}`, 0);
      // Cash may not stay negative after a settlement (settlement borrows back to
      // zero in the same cycle), so a negative-cash snapshot is corrupt.
      accounts.set(raw.firmId, {
        firmId: raw.firmId,
        sector: raw.sector,
        cash: integer(raw.cash, "cash", 0),
        debt: integer(raw.debt, "debt", 0),
        last,
        cumulativeRevenue: integer(
          raw.cumulativeRevenue,
          "cumulativeRevenue",
          0,
        ),
        cumulativeProfit: integer(raw.cumulativeProfit, "cumulativeProfit"),
        cycles: integer(raw.cycles, "cycles", 0),
      });
    }
    const balances = new Map<NamedAccount, number>(
      LEDGER_ACCOUNTS.map((name) => [
        name,
        integer(snapshot.balances[name], `balance ${name}`),
      ]),
    );
    const flows = blankLines();
    for (const line of STATEMENT_LINES)
      flows[line] = integer(snapshot.flows[line], `flow ${line}`, 0);
    let total = 0;
    for (const value of balances.values()) total += value;
    for (const account of accounts.values()) total += account.cash;
    if (total !== 0) throw new Error("firm accounts ledger does not balance");
    // Every field is parsed and validated above; only now is anything committed,
    // so a rejected snapshot leaves the previous state untouched.
    const writtenOff = integer(snapshot.writtenOff, "writtenOff", 0);
    const insolvencies = integer(snapshot.insolvencies, "insolvencies", 0);
    this.accounts = accounts;
    this.balances = balances;
    this.flows = flows;
    this.writtenOff = writtenOff;
    this.insolvencies = insolvencies;
  }

  /** Every account must belong to an active firm of the archetype its sector
   * supports, and every active firm must hold an account. */
  assertBoundTo(firms: readonly Firm[]): void {
    const byId = new Map(firms.map((firm) => [firm.id, firm]));
    for (const account of this.accounts.values()) {
      const firm = byId.get(account.firmId);
      if (
        !firm ||
        (firm.status !== "operating" && firm.status !== "distressed")
      )
        throw new Error(`firm account has no active firm: ${account.firmId}`);
      if (!SECTORS[account.sector].archetypes.includes(firm.archetype))
        throw new Error(
          `firm account sector does not fit its firm: ${account.firmId}`,
        );
    }
    for (const firm of firms) {
      if (
        (firm.status === "operating" || firm.status === "distressed") &&
        !this.accounts.has(firm.id)
      )
        throw new Error(`active firm has no firm account: ${firm.id}`);
    }
  }

  /**
   * 6R.5 business dynamics: a fully staffed, profitable firm with cash to spare
   * pays to expand; a firm whose jobs stood half empty sheds them. Capacity stays
   * within a band around its archetype's base.
   */
  private resize(firm: Firm, account: AccountRecord): number | undefined {
    const rules = BUSINESS_DYNAMICS;
    const base = ARCHETYPES[firm.archetype].jobCapacity;
    const step = rules.capacityStep;
    const max = Math.round(base * rules.maxCapacityScale);
    const min = Math.max(1, Math.round(base * rules.minCapacityScale));
    if (
      firm.jobCapacity > min &&
      firm.vacancies >=
        Math.ceil(firm.jobCapacity * rules.contractionVacancyShare)
    ) {
      return Math.max(min, firm.jobCapacity - step);
    }
    if (
      firm.jobCapacity >= max ||
      firm.vacancies > 0 ||
      firm.filledJobs < firm.jobCapacity ||
      profitOf(account.last) <= 0
    )
      return undefined;
    const added = Math.min(step, max - firm.jobCapacity);
    const cost = cents(
      added *
        SECTORS[account.sector].capexPerJob *
        rules.expansionCapexMultiple,
    );
    const buffer = this.payrollCents(
      { ...firm, jobCapacity: firm.jobCapacity + added },
      account.sector,
      rules.expansionCashBufferPayrollCycles,
    );
    if (account.cash < cost + buffer) return undefined;
    this.transfer(account, "region", cost);
    this.flows.capex += cost;
    account.last.capex += cost;
    return firm.jobCapacity + added;
  }

  private payrollCents(
    firm: Firm,
    sector: SectorId,
    payrollCycles: number,
  ): number {
    return cents(
      firm.jobCapacity *
        ECONOMY_PRICES.wagePerJob *
        SECTORS[sector].wageMultiplier *
        PRODUCTION_CYCLES *
        payrollCycles,
    );
  }
  private transfer(
    from: AccountRecord | NamedAccount,
    to: AccountRecord | NamedAccount,
    amount: number,
  ): void {
    if (amount <= 0) return;
    if (typeof from === "string")
      this.balances.set(from, (this.balances.get(from) ?? 0) - amount);
    else from.cash -= amount;
    if (typeof to === "string")
      this.balances.set(to, (this.balances.get(to) ?? 0) + amount);
    else to.cash += amount;
  }
}

// ---- 6R kernel invariant: economy-accounts-consistent.
// Pure snapshot validator behind the live-core kernel invariant registered in
// SimulationCoreBase (see the households-match-housing pattern). It only reads
// the assembled firm, account and labor snapshots, so it cannot perturb state:
// the ledger must balance to zero, every operating/distressed firm must hold
// exactly one account in a sector that fits its archetype (and no account may
// exist without such a firm), cash and debt are non-negative integer cents
// (settlement finances any shortfall back to zero in-cycle), job capacity stays
// in its 0.5x-2x archetype band with filled jobs within it, and the latest
// labor clearing is internally consistent in both tier axes: worker-tier
// employed never exceeds supply (so idle = supply - employed is never negative)
// and job-tier filled never exceeds jobs. The labor checks are internal to the
// clearing snapshot, so a clearing from the last production tick stays valid
// between production ticks even if firms changed since.
export type EconomyAccountsConsistencyInput = Readonly<{
  tick: number;
  firms: readonly Firm[];
  accounts: FirmAccountsSnapshot;
  labor: SkilledLaborSnapshot | null;
}>;

export function validateEconomyAccounts(
  input: EconomyAccountsConsistencyInput,
): void {
  const fail = (message: string): never => {
    throw new Error(`economy accounts inconsistent: ${message}`);
  };
  const nonNegativeInteger = (value: number, label: string): void => {
    if (!Number.isSafeInteger(value) || value < 0)
      fail(`${label} ${value} is not a non-negative safe integer`);
  };
  const firmsById = new Map(input.firms.map((firm) => [firm.id, firm]));
  const accountCounts = new Map<string, number>();
  const sectorByFirm = new Map<string, SectorId>();
  let ledgerTotal = 0;
  for (const name of LEDGER_ACCOUNTS) {
    const balance = input.accounts.balances[name];
    if (!Number.isSafeInteger(balance))
      fail(`ledger balance ${name} ${balance} is not a safe integer`);
    ledgerTotal += balance;
  }
  for (const account of input.accounts.accounts) {
    accountCounts.set(
      account.firmId,
      (accountCounts.get(account.firmId) ?? 0) + 1,
    );
    nonNegativeInteger(account.cash, `firm account ${account.firmId} cash`);
    nonNegativeInteger(account.debt, `firm account ${account.firmId} debt`);
    ledgerTotal += account.cash;
    const firm = firmsById.get(account.firmId);
    if (!firm || (firm.status !== "operating" && firm.status !== "distressed"))
      throw new Error(
        `economy accounts inconsistent: firm account ${account.firmId} has no operating or distressed firm`,
      );
    const sector = SECTORS[account.sector];
    if (
      !sector ||
      sector.operatesAs !== "firm" ||
      !sector.archetypes.includes(firm.archetype)
    )
      fail(
        `firm account ${account.firmId} sector ${account.sector} does not fit archetype ${firm.archetype}`,
      );
    sectorByFirm.set(account.firmId, account.sector);
  }
  if (ledgerTotal !== 0)
    fail(`ledger total ${ledgerTotal} cents does not balance to zero`);
  for (const firm of input.firms) {
    // Older saves can contain archived payroll counts. Enforce release on
    // this boundary without rewriting those records during hydration.
    if (
      firm.status === "closed" &&
      firm.closureTick === input.tick &&
      (firm.filledJobs !== 0 || firm.vacancies !== 0)
    ) {
      fail(`newly closed firm ${firm.id} retains jobs or vacancies`);
    }
    if (firm.status !== "operating" && firm.status !== "distressed") continue;
    const count = accountCounts.get(firm.id) ?? 0;
    if (count !== 1)
      fail(`firm ${firm.id} has ${count} firm accounts, expected exactly one`);
    const base = ARCHETYPES[firm.archetype].jobCapacity;
    const min = Math.max(
      1,
      Math.round(base * BUSINESS_DYNAMICS.minCapacityScale),
    );
    const max = Math.round(base * BUSINESS_DYNAMICS.maxCapacityScale);
    nonNegativeInteger(firm.jobCapacity, `firm ${firm.id} job capacity`);
    if (firm.jobCapacity < min || firm.jobCapacity > max)
      fail(
        `firm ${firm.id} job capacity ${firm.jobCapacity} outside [${min}, ${max}]`,
      );
    nonNegativeInteger(firm.filledJobs, `firm ${firm.id} filled jobs`);
    if (firm.filledJobs > firm.jobCapacity)
      fail(
        `firm ${firm.id} filled jobs ${firm.filledJobs} exceed job capacity ${firm.jobCapacity}`,
      );
  }
  const labor = input.labor;
  if (labor) {
    for (const tier of SKILL_TIERS) {
      nonNegativeInteger(labor.supply[tier], `labor ${tier} supply`);
      nonNegativeInteger(labor.employed[tier], `labor ${tier} employed`);
      nonNegativeInteger(labor.filled[tier], `labor ${tier} filled`);
      nonNegativeInteger(labor.jobs[tier], `labor ${tier} jobs`);
      if (labor.employed[tier] > labor.supply[tier])
        fail(
          `labor ${tier} employed ${labor.employed[tier]} exceeds supply ${labor.supply[tier]}`,
        );
      if (labor.filled[tier] > labor.jobs[tier])
        fail(
          `labor ${tier} filled ${labor.filled[tier]} exceeds jobs ${labor.jobs[tier]}`,
        );
    }
    // Cross-system drift, only against a clearing made this very tick: at the
    // lifecycle cadence the production allocation runs after formation,
    // settlement/resize and sync closures in the same tick, so a fresh
    // clearing's job tiers equal the active firms' capacities split by each
    // account sector's skill mix, and its filled total equals summed
    // filledJobs. Between clearings firms can legitimately change outside a
    // tick (a bulldoze winds a firm up synchronously), so a stale clearing
    // (labor.tick !== input.tick) is exempt here and bounded only by the
    // internal checks above. Every operating/distressed firm holds an account
    // at this point (checked above), so its sector is known.
    if (labor.tick === input.tick) {
      const expectedJobs: Record<SkillTier, number> = {
        low: 0,
        mid: 0,
        high: 0,
      };
      let expectedFilled = 0;
      for (const firm of input.firms) {
        if (firm.status !== "operating" && firm.status !== "distressed")
          continue;
        const sector = SECTORS[sectorByFirm.get(firm.id)!];
        const split = apportion(
          firm.jobCapacity,
          SKILL_TIERS.map((tier) => [tier, sector.skills[tier]] as const),
        );
        for (const tier of SKILL_TIERS)
          expectedJobs[tier] += split.get(tier) ?? 0;
        expectedFilled += firm.filledJobs;
      }
      for (const tier of SKILL_TIERS) {
        if (labor.jobs[tier] !== expectedJobs[tier])
          fail(
            `labor ${tier} jobs ${labor.jobs[tier]} does not match summed firm job capacity ${expectedJobs[tier]} at tick ${input.tick}`,
          );
      }
      const filledTotal = SKILL_TIERS.reduce(
        (sum, tier) => sum + labor.filled[tier],
        0,
      );
      if (filledTotal !== expectedFilled)
        fail(
          `labor filled total ${filledTotal} does not match summed firm filledJobs ${expectedFilled} at tick ${input.tick}`,
        );
    }
  }
}

// ---- 6R.6 supplier choice by delivered cost.
// A buyer compares suppliers on the price it would pay at its own door: the seller's
// unit price (its sector's price, or the regional import price plus gateway handling),
// transport over the congested route, and a risk premium when the seller's spare stock
// barely covers the order. Congestion therefore changes who supplies whom.
export type SupplierCostPolicy = {
  deliveredCost(
    order: FreightOrder,
    candidate: FreightCandidate,
    routeCost: number,
  ): number;
  recordChoice(
    order: FreightOrder,
    originKind: "firm" | "gateway",
    originId: string,
    deliveredCost: number,
    scored?: Readonly<{ candidate: FreightCandidate; routeCost: number }>,
  ): void;
};
export type SupplierQuoteComponents = Readonly<{
  commodity: Commodity;
  bookedCommodityBasis: number;
  supplierUnitPrice: number;
  supplierAdjustment: number;
  handlingPerUnit: number;
  routePerUnit: number;
  stockRiskPerUnit: number;
}>;
export type SupplierChoiceView = Readonly<{
  originKind: "firm" | "gateway";
  originId: string;
  unitDeliveredCost: number;
  tick: number;
  components?: SupplierQuoteComponents;
}>;
export type SupplierChoiceDerivedSnapshot = ReadonlyMap<
  string,
  SupplierChoiceView
>;

export class SupplierChoiceSystem implements SupplierCostPolicy {
  private readonly sectorOfFirm: (firmId: string) => SectorId | undefined;
  private readonly now: () => number;
  private lastChoice = new Map<string, SupplierChoiceView>();
  constructor(
    sectorOfFirm: (firmId: string) => SectorId | undefined,
    now: () => number,
  ) {
    this.sectorOfFirm = sectorOfFirm;
    this.now = now;
  }

  unitPrice(
    commodity: Commodity,
    candidate: Pick<FreightCandidate, "kind" | "id">,
  ): number {
    const base = ECONOMY_PRICES[commodity];
    if (candidate.kind === "gateway")
      return (
        base * SUPPLIER_RULES.importPriceMultiplier +
        ECONOMY_PRICES.gatewayHandlingPerUnit
      );
    const sector = this.sectorOfFirm(candidate.id);
    return base * (sector ? SECTORS[sector].priceMultiplier : 1);
  }

  deliveredCost(
    order: FreightOrder,
    candidate: FreightCandidate,
    routeCost: number,
  ): number {
    if (!Number.isFinite(routeCost) || routeCost < 0) return Infinity;
    // Exports have one possible origin; their cost is just the route.
    if (order.destinationKind === "gateway") return routeCost;
    const quantity = Math.max(1e-9, order.quantity);
    const perUnit =
      this.unitPrice(order.commodity, candidate) +
      routeCost * SUPPLIER_RULES.transportPerUnitTick +
      this.stockRiskPerUnit(candidate.available, quantity);
    return perUnit * quantity;
  }

  private stockRiskPerUnit(available: number, quantity: number): number {
    const spare = Number.isFinite(available)
      ? Math.max(0, available - quantity) / quantity
      : Infinity;
    return (
      Math.max(0, 1 - spare / SUPPLIER_RULES.comfortableStockMultiple) *
      SUPPLIER_RULES.inventoryRiskPerUnit
    );
  }

  private quoteComponents(
    order: FreightOrder,
    candidate: FreightCandidate,
    routeCost: number,
  ): SupplierQuoteComponents {
    const bookedCommodityBasis = ECONOMY_PRICES[order.commodity];
    const supplierUnitPrice = this.unitPrice(order.commodity, candidate);
    const handlingPerUnit =
      candidate.kind === "gateway" ? ECONOMY_PRICES.gatewayHandlingPerUnit : 0;
    return {
      commodity: order.commodity,
      bookedCommodityBasis,
      supplierUnitPrice,
      supplierAdjustment:
        supplierUnitPrice - bookedCommodityBasis - handlingPerUnit,
      handlingPerUnit,
      routePerUnit: routeCost * SUPPLIER_RULES.transportPerUnitTick,
      stockRiskPerUnit: this.stockRiskPerUnit(
        candidate.available,
        Math.max(1e-9, order.quantity),
      ),
    };
  }

  recordChoice(
    order: FreightOrder,
    originKind: "firm" | "gateway",
    originId: string,
    deliveredCost: number,
    scored?: Readonly<{ candidate: FreightCandidate; routeCost: number }>,
  ): void {
    if (order.destinationKind !== "firm") return;
    const components =
      scored && this.quoteComponents(order, scored.candidate, scored.routeCost);
    this.lastChoice.set(
      order.destinationId,
      Object.freeze({
        originKind,
        originId,
        unitDeliveredCost: deliveredCost / Math.max(1e-9, order.quantity),
        tick: this.now(),
        ...(components && { components: Object.freeze(components) }),
      }),
    );
  }

  /** The supplier a firm last chose, for display. Derived and not saved. */
  lastSupplier(firmId: string): SupplierChoiceView | undefined {
    return this.lastChoice.get(firmId);
  }

  /** Derived views for the transaction checkpoint: a failed tick must restore
   * the choices recorded before the tick, not the failed tick's dispatch.
   * Never persisted in a save. The choice map mutates in place on recordChoice,
   * so capture copies the map (O(firms) references, no sort); the views are
   * frozen scalars, shared by reference. Restore copies again. */
  snapshotDerived(): SupplierChoiceDerivedSnapshot {
    return new Map(this.lastChoice);
  }
  restoreDerived(snapshot: SupplierChoiceDerivedSnapshot): void {
    this.lastChoice = new Map(snapshot);
  }
}

// ---- 6R.5 entrepreneurship.
// A forming firm's founder weighs the market gap for its line of business against
// how well idle local workers fit each sector it could enter, then enters the sector
// with the best labor fit. The opportunity replaces the transitional constant sector gap.
export type EntrepreneurshipInputs = Readonly<{
  population: number;
  accessibility: number;
  utilityRatio: number;
  tick: number;
}>;
export type EntrepreneurshipPolicy = {
  evaluate(
    firm: Firm,
    firms: readonly Firm[],
    input: EntrepreneurshipInputs,
  ): Readonly<{ sectorGap: number; sector: SectorId }>;
};
export type IdleSkillSource = (
  firms: readonly Firm[],
  population: number,
  inputs: Readonly<{ accessibility: number; utilityRatio: number }>,
) => Readonly<Record<SkillTier, number>>;

export class EntrepreneurshipSystem implements EntrepreneurshipPolicy {
  private readonly idleSkills: IdleSkillSource;
  private cache: {
    tick: number;
    firms: readonly Firm[];
    idle: Readonly<Record<SkillTier, number>>;
  } | null = null;
  constructor(idleSkills: IdleSkillSource) {
    this.idleSkills = idleSkills;
  }

  evaluate(
    firm: Firm,
    firms: readonly Firm[],
    input: EntrepreneurshipInputs,
  ): Readonly<{ sectorGap: number; sector: SectorId }> {
    if (
      !this.cache ||
      this.cache.tick !== input.tick ||
      this.cache.firms !== firms
    )
      this.cache = {
        tick: input.tick,
        firms,
        idle: this.idleSkills(firms, input.population, input),
      };
    const idle = this.cache.idle;
    const candidates = sectorCandidates(firm.archetype);
    let best: { sector: SectorId; fit: number } = {
      sector: candidates[0] ?? "retail",
      fit: -1,
    };
    for (const sector of candidates) {
      const fit = laborFit(sector, firm.jobCapacity, idle);
      if (fit > best.fit + 1e-12) best = { sector, fit };
    }
    const rules = BUSINESS_DYNAMICS;
    const gap = marketGap(firm.archetype, firms, input.population);
    const sectorGap = Math.max(
      0,
      Math.min(
        1,
        rules.marketGapWeight * gap +
          rules.laborFitWeight * Math.max(0, best.fit),
      ),
    );
    return Object.freeze({ sectorGap, sector: best.sector });
  }
}

/** Share of a sector's jobs, weighted by skill, that idle qualified workers could fill. */
export function laborFit(
  sector: SectorId,
  jobs: number,
  idle: Readonly<Record<SkillTier, number>>,
): number {
  let fit = 0;
  for (const tier of SKILL_TIERS) {
    const share = SECTORS[sector].skills[tier];
    if (share <= 0) continue;
    const needed = Math.max(1, jobs * share);
    const qualified = LABOR_RULES.substitution[tier].reduce(
      (sum, worker) => sum + Math.max(0, idle[worker]),
      0,
    );
    fit += share * Math.min(1, qualified / needed);
  }
  return fit;
}

/** Unserved demand for a line of business, 0 (saturated) to 1 (wide open). */
export function marketGap(
  archetype: FirmArchetype,
  firms: readonly Firm[],
  population: number,
): number {
  const active = firms.filter(
    (firm) => firm.status === "operating" || firm.status === "distressed",
  );
  const clamp = (value: number) => Math.max(0, Math.min(1, value));
  const jobsOf = (kinds: readonly FirmArchetype[]) =>
    active
      .filter((firm) => kinds.includes(firm.archetype))
      .reduce((sum, firm) => sum + firm.jobCapacity, 0);
  const rules = BUSINESS_DYNAMICS;
  if (archetype === "retail_local") {
    const demand = Math.max(0, population) * rules.retailJobsPerResident;
    return demand <= 0 ? 0 : clamp(1 - jobsOf(["retail_local"]) / demand);
  }
  if (archetype === "wholesale_logistics") {
    const retailers = active.filter(
      (firm) => firm.archetype === "retail_local",
    ).length;
    const wholesalers = active.filter(
      (firm) => firm.archetype === "wholesale_logistics",
    ).length;
    return retailers === 0
      ? 0.3
      : clamp(1 - wholesalers / Math.ceil(retailers / 2));
  }
  const capacity =
    Math.max(0, population) * 0.5 * rules.industrialJobsPerWorker;
  return capacity <= 0
    ? 0.3
    : clamp(
        1 -
          jobsOf(["light_manufacturing", "assembly_manufacturing"]) / capacity,
      );
}
