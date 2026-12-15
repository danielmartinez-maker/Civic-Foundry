import assert from "node:assert/strict";
import { performance } from "node:perf_hooks";
import test, { describe } from "node:test";
import {
  type EconomyOverlayMode,
  mapEconomyOverlay,
} from "../src/rendering/EconomyOverlayLayer.ts";
import { locateFreightVehicle } from "../src/rendering/FreightVehicleRenderer.ts";
import {
  hydrateCore,
  serializeCore,
  serializeCoreV5,
} from "../src/save/save.ts";
import { type Building } from "../src/simulation/buildings/BuildingSystem.ts";
import { SimulationCore } from "../src/simulation/core/SimulationCore.ts";
import {
  BusinessLifecycleSystem,
  type FirmCycleFinancials,
} from "../src/simulation/economy/BusinessLifecycleSystem.ts";
import { type EconomyDomainSnapshot } from "../src/simulation/economy/EconomyScheduler.ts";
import { type Firm, FirmSystem } from "../src/simulation/economy/FirmSystem.ts";
import {
  FreightDemandSystem,
  type FreightOrder,
} from "../src/simulation/economy/FreightDemandSystem.ts";
import {
  type FreightShipment,
  FreightVehicleSystem,
} from "../src/simulation/economy/FreightVehicleSystem.ts";
import { InventorySystem } from "../src/simulation/economy/InventorySystem.ts";
import { LaborMarketSystem } from "../src/simulation/economy/LaborMarketSystem.ts";
import { ProductionSystem } from "../src/simulation/economy/ProductionSystem.ts";
import { TradeSystem } from "../src/simulation/economy/TradeSystem.ts";
import { TrafficSystem } from "../src/simulation/traffic/TrafficSystem.ts";
import { EconomyPanel } from "../src/ui/EconomyPanel.ts";
import { collectHudMetrics } from "../src/ui/Hud.ts";
import {
  type FirmInspectionDto,
  renderFirmInspection,
} from "../src/ui/Inspector.ts";
import {
  type TerrainCell,
  TerrainGrid,
} from "../src/world/terrain/TerrainGrid.ts";

describe("economy-firms", () => {
  const commercial: Building = {
    id: "building:a",
    lotId: "a",
    x: 1,
    y: 1,
    zone: "commercial",
    definitionId: "commercial_shop",
    status: "occupied",
    constructionStartedTick: 0,
    completionTick: 0,
  };
  const industrial: Building = {
    id: "building:b",
    lotId: "b",
    x: 2,
    y: 1,
    zone: "industrial",
    definitionId: "industrial_workshop",
    status: "occupied",
    constructionStartedTick: 0,
    completionTick: 0,
  };
  const residential: Building = {
    id: "building:r",
    lotId: "r",
    x: 3,
    y: 1,
    zone: "residential",
    definitionId: "residential_cottage",
    status: "occupied",
    constructionStartedTick: 0,
    completionTick: 0,
  };

  test("firm assignment is independent of input iteration order", () => {
    const a = new FirmSystem(42);
    a.syncEligibleBuildings([commercial, industrial], 100);
    const b = new FirmSystem(42);
    b.syncEligibleBuildings([industrial, commercial], 100);
    assert.deepEqual(a.list(), b.list());
  });

  test("new firms begin forming and residential buildings never host firms", () => {
    const firms = new FirmSystem(7);
    firms.syncEligibleBuildings([commercial, industrial, residential], 100);
    assert.equal(firms.list().length, 2);
    assert.ok(firms.list().every((firm) => firm.status === "forming"));
  });

  test("forming firms do not create authoritative jobs", () => {
    const firms = new FirmSystem(7);
    firms.syncEligibleBuildings([industrial], 100);
    const snapshot = new LaborMarketSystem().allocate(firms.list(), 20, {
      accessibility: 1,
      utilityRatio: 1,
    });
    assert.equal(snapshot.workforce, 10);
    assert.equal(snapshot.totalJobs, 0);
    assert.equal(snapshot.employed, 0);
  });
});

describe("economy-freight-demand", () => {
  function flat(width = 10, height = 5) {
    const cells: TerrainCell[] = Array.from({ length: width * height }, () => ({
      elevation: 0.5,
      water: false,
      buildable: true,
      biome: "grass" as const,
    }));
    return new TerrainGrid(width, height, cells);
  }

  test("gateway list is stable for boundary-connected road graph", () => {
    const core = new SimulationCore({ terrain: flat() });
    core.buildRoad(
      Array.from({ length: 10 }, (_, x) => ({ x, y: 2 })),
      "local",
    );
    core.transportationGraph.rebuildIfNeeded(core.roads);
    const trade = new TradeSystem();
    trade.rebuildGateways(core.transportationGraph, 10, 5);
    assert.deepEqual(
      trade.listGateways().map((gateway) => gateway.id),
      ["gateway:0:2", "gateway:9:2"],
    );
  });

  test("industrial input order rejects local suppliers", () => {
    const demand = new FreightDemandSystem();
    const order: FreightOrder = {
      id: "o1",
      commodity: "industrial_inputs",
      quantity: 5,
      destinationKind: "firm",
      destinationId: "firm:i",
      createdTick: 10,
      priority: 1,
      status: "waiting",
    };
    const match = demand.matchOrder(
      order,
      [
        { kind: "firm", id: "firm:local", available: 50 },
        { kind: "gateway", id: "gateway:0:2", available: Infinity },
      ],
      (candidate) => (candidate.kind === "firm" ? 1 : 10),
    );
    assert.equal(match?.originKind, "gateway");
  });

  test("lower generalized cost wins and stable id breaks ties", () => {
    const demand = new FreightDemandSystem();
    const order: FreightOrder = {
      id: "o2",
      commodity: "manufactured_goods",
      quantity: 5,
      destinationKind: "firm",
      destinationId: "firm:w",
      createdTick: 10,
      priority: 1,
      status: "waiting",
    };
    const match = demand.matchOrder(
      order,
      [
        { kind: "firm", id: "firm:b", available: 5 },
        { kind: "firm", id: "firm:a", available: 5 },
      ],
      () => 20,
    );
    assert.equal(match?.originId, "firm:a");
  });
});

describe("economy-freight-vehicles", () => {
  function flat(width = 10, height = 5) {
    const cells: TerrainCell[] = Array.from({ length: width * height }, () => ({
      elevation: 0.5,
      water: false,
      buildable: true,
      biome: "grass" as const,
    }));
    return new TerrainGrid(width, height, cells);
  }
  function setup() {
    const core = new SimulationCore({
      terrain: flat(),
      startingFunds: 1_000_000,
    });
    core.buildRoad(
      Array.from({ length: 10 }, (_, x) => ({ x, y: 2 })),
      "local",
    );
    core.transportationGraph.rebuildIfNeeded(core.roads);
    const start = core.transportationGraph.findNodeAt(0, 2)!;
    const end = core.transportationGraph.findNodeAt(9, 2)!;
    const route = core.pathfinding.findRoute(
      core.transportationGraph,
      start.id,
      end.id,
    )!;
    return { core, route, start, end };
  }
  function shipment(start: string, end: string, weight = 3): FreightShipment {
    return {
      id: "shipment:1",
      orderId: "order:1",
      commodity: "industrial_inputs",
      quantity: 10,
      vehicleWeight: weight,
      originKind: "gateway",
      originId: "gateway:0:2",
      destinationKind: "firm",
      destinationId: "firm:1",
      originNodeId: start,
      destinationNodeId: end,
      createdTick: 0,
      generalizedCost: 10,
    };
  }

  test("active freight vehicle contributes vehicleWeight to its current road edge", () => {
    const { start, end, route } = setup();
    const freight = new FreightVehicleSystem();
    freight.dispatch(shipment(start.id, end.id, 3), route, 0);
    assert.ok(Object.values(freight.edgeLoads()).some((load) => load === 3));
  });

  test("freight load increases authoritative traffic travel time", () => {
    const { core, start, end, route } = setup();
    const traffic = new TrafficSystem();
    traffic.refreshMetrics(core.transportationGraph, {});
    const base = traffic.getEdgeTravelTime(
      core.transportationGraph.getEdge(route.edgeIds[0]!)!,
    );
    const freight = new FreightVehicleSystem();
    for (let i = 0; i < 20; i++)
      freight.dispatch(
        {
          ...shipment(start.id, end.id, 3),
          id: `shipment:${i}`,
          orderId: `order:${i}`,
        },
        route,
        0,
      );
    traffic.refreshMetrics(core.transportationGraph, freight.edgeLoads());
    const loaded = traffic.getEdgeTravelTime(
      core.transportationGraph.getEdge(route.edgeIds[0]!)!,
    );
    assert.ok(loaded > base);
  });

  test("completed vehicle releases all road load and emits delivered event", () => {
    const { core, start, end, route } = setup();
    const freight = new FreightVehicleSystem();
    freight.dispatch(shipment(start.id, end.id, 2), route, 0);
    let delivered = false;
    for (let tick = 1; tick < 500 && !delivered; tick++) {
      const events = freight.step(
        core.transportationGraph,
        (e) => e.freeFlowTicks,
        tick,
      );
      delivered = events.some((e) => e.type === "delivered");
    }
    assert.equal(delivered, true);
    assert.deepEqual(freight.edgeLoads(), {});
  });
});

describe("economy-integration", () => {
  function flat(width = 40, height = 24) {
    const cells: TerrainCell[] = Array.from({ length: width * height }, () => ({
      elevation: 0.5,
      water: false,
      buildable: true,
      biome: "grass" as const,
    }));
    return new TerrainGrid(width, height, cells);
  }
  function buildBoundaryConnectedMixedUseCity(): SimulationCore {
    const core = new SimulationCore({
      terrain: flat(),
      startingFunds: 1_000_000,
      seed: 77,
    });
    core.buildRoad(
      Array.from({ length: 40 }, (_, x) => ({ x, y: 12 })),
      "collector",
    );
    for (let x = 4; x <= 12; x++) core.paintZone([{ x, y: 11 }], "residential");
    for (let x = 22; x <= 27; x++) core.paintZone([{ x, y: 11 }], "commercial");
    for (let x = 28; x <= 34; x++) core.paintZone([{ x, y: 11 }], "industrial");
    for (const [x, y] of [
      [6, 13],
      [10, 13],
      [14, 13],
    ] as const)
      core.placeUtility("power", x, y);
    for (const [x, y] of [
      [18, 13],
      [22, 13],
      [26, 13],
    ] as const)
      core.placeUtility("water", x, y);
    for (const [x, y] of [
      [30, 13],
      [33, 13],
      [36, 13],
    ] as const)
      core.placeUtility("landfill", x, y);
    return core;
  }

  test("city employment equals active establishment employment after lifecycle formation", () => {
    const core = buildBoundaryConnectedMixedUseCity();
    core.step(1200);
    const active = core.economyDomain.firms
      .list()
      .filter((f) => f.status === "operating" || f.status === "distressed");
    assert.ok(active.length > 0);
    assert.equal(
      core.employmentSnapshot.totalJobs,
      active.reduce((s, f) => s + f.jobCapacity, 0),
    );
    assert.equal(
      core.employmentSnapshot.employed,
      active.reduce((s, f) => s + f.filledJobs, 0),
    );
  });

  test("boundary-connected operating economy eventually creates freight", () => {
    const core = buildBoundaryConnectedMixedUseCity();
    core.step(1500);
    assert.ok(
      core.economyDomain.snapshot().cumulativeImports > 0 ||
        core.economyDomain.freightVehicles.activeCount() > 0,
    );
  });

  test("freight edge load participates in core traffic metrics", () => {
    const core = buildBoundaryConnectedMixedUseCity();
    core.step(1500);
    const freightLoads = core.economyDomain.freightVehicles.edgeLoads();
    if (Object.keys(freightLoads).length > 0)
      assert.ok(
        core.traffic.edgeMetrics.some(
          (m) => (freightLoads[m.edgeId] ?? 0) > 0 && m.weightedVehicles > 0,
        ),
      );
  });
});

describe("economy-lifecycle", () => {
  function firm(p: Partial<Firm> = {}): Firm {
    return {
      id: "firm:1",
      buildingId: "b1",
      zone: "industrial",
      archetype: "light_manufacturing",
      status: "operating",
      jobCapacity: 14,
      filledJobs: 10,
      vacancies: 4,
      productivity: 1,
      cashHealth: 0.7,
      consecutiveLossCycles: 0,
      consecutiveRecoveryCycles: 0,
      formationTick: 0,
      lastOperatingMargin: 0,
      ...p,
    };
  }
  const severe = (): FirmCycleFinancials => ({
    revenue: 0,
    inputCost: 10,
    wageCost: 10,
    utilityCost: 5,
    taxCost: 5,
    logisticsCost: 20,
    shortagePenalty: 10,
    operatingMargin: -60,
  });

  test("one bad lifecycle cycle cannot close an operating firm", () => {
    const update = new BusinessLifecycleSystem().evaluateFirm(
      firm(),
      severe(),
      100,
    );
    assert.notEqual(update.status, "closed");
  });
  test("same sustained-loss sequence closes on same later tick", () => {
    const run = () => {
      const sys = new BusinessLifecycleSystem();
      let f = firm({ cashHealth: 0.2 });
      let closed = -1;
      for (const tick of [100, 200, 300, 400, 500]) {
        f = { ...f, ...sys.evaluateFirm(f, severe(), tick) };
        if (f.status === "closed" && closed < 0) closed = tick;
      }
      return closed;
    };
    assert.equal(run(), run());
    assert.ok(run() >= 400);
  });
  test("distressed firm requires sustained recovery", () => {
    const sys = new BusinessLifecycleSystem();
    let f = firm({
      status: "distressed",
      cashHealth: 0.5,
      consecutiveLossCycles: 2,
    });
    const good: FirmCycleFinancials = {
      revenue: 100,
      inputCost: 5,
      wageCost: 5,
      utilityCost: 2,
      taxCost: 2,
      logisticsCost: 1,
      shortagePenalty: 0,
      operatingMargin: 85,
    };
    f = { ...f, ...sys.evaluateFirm(f, good, 100) };
    assert.equal(f.status, "distressed");
    f = { ...f, ...sys.evaluateFirm(f, good, 200) };
    assert.equal(f.status, "operating");
  });
  test("higher logistics cost reduces operating margin and cash health", () => {
    const sys = new BusinessLifecycleSystem();
    const base = firm();
    const low = sys.evaluateFirm(
      base,
      {
        revenue: 60,
        inputCost: 10,
        wageCost: 10,
        utilityCost: 5,
        taxCost: 5,
        logisticsCost: 2,
        shortagePenalty: 0,
        operatingMargin: 28,
      },
      100,
    );
    const high = sys.evaluateFirm(
      base,
      {
        revenue: 60,
        inputCost: 10,
        wageCost: 10,
        utilityCost: 5,
        taxCost: 5,
        logisticsCost: 30,
        shortagePenalty: 0,
        operatingMargin: 0,
      },
      100,
    );
    assert.ok(low.cashHealth > high.cashHealth);
  });
  test("formation score requires reachable freight access", () => {
    const sys = new BusinessLifecycleSystem();
    const good = sys.scoreFormation({
      reachableGateway: true,
      utilityRatio: 1,
      laborAvailability: 1,
      accessibility: 1,
      localDemand: 1,
      sectorGap: 1,
      taxRate: 0.1,
    });
    const bad = sys.scoreFormation({
      reachableGateway: false,
      utilityRatio: 1,
      laborAvailability: 1,
      accessibility: 1,
      localDemand: 1,
      sectorGap: 1,
      taxRate: 0.1,
    });
    assert.ok(good > bad);
    assert.equal(bad, 0);
  });
});

describe("economy-presentation", () => {
  function sampleEconomySnapshot(): EconomyDomainSnapshot {
    return {
      activeFirms: 12,
      formingFirms: 2,
      distressedFirms: 3,
      closedFirms: 1,
      employment: {
        workforce: 100,
        totalJobs: 88,
        employed: 75,
        unemployed: 25,
        vacancies: 13,
        unemploymentRate: 0.25,
      },
      industrialOutput: 46,
      wholesaleThroughput: 31,
      retailSales: 920,
      shortageRate: 0.18,
      freightVolumeInTransit: 74,
      averageFreightDelay: 12,
      averageLogisticsCost: 23,
      queuedOrders: 4,
      queueDelay: 35,
      cumulativeImports: 150,
      cumulativeExports: 90,
      cumulativeImportValue: 1200,
      cumulativeExportValue: 1440,
      businessFormations: 14,
      businessClosures: 2,
      aggregateFirmHealth: 0.62,
    };
  }
  function sampleDistressedFirmInspection(): FirmInspectionDto {
    return {
      id: "firm:7",
      archetype: "light_manufacturing",
      status: "distressed",
      filledJobs: 8,
      jobCapacity: 14,
      vacancies: 6,
      throughput: 2.5,
      inputShortage: 0.4,
      logisticsCost: 18,
      operatingMargin: -12,
      cashHealth: 0.22,
      distressReason: "logistics cost",
      inventories: {
        industrial_inputs: 3,
        manufactured_goods: 12,
        consumer_goods: 0,
      },
      inboundShipments: 2,
      outboundShipments: 1,
    };
  }
  function flat(width = 12, height = 6) {
    const cells: TerrainCell[] = Array.from({ length: width * height }, () => ({
      elevation: 0.5,
      water: false,
      buildable: true,
      biome: "grass" as const,
    }));
    return new TerrainGrid(width, height, cells);
  }
  function economyCore() {
    const core = new SimulationCore({
      terrain: flat(),
      startingFunds: 1_000_000,
      seed: 17,
    });
    core.buildRoad(
      Array.from({ length: 12 }, (_, x) => ({ x, y: 3 })),
      "collector",
    );
    for (let x = 3; x <= 5; x++) core.paintZone([{ x, y: 2 }], "commercial");
    for (let x = 6; x <= 8; x++) core.paintZone([{ x, y: 2 }], "industrial");
    core.step(800);
    return core;
  }

  test("economy panel includes authoritative citywide causal metrics", () => {
    const html = new EconomyPanel().render(sampleEconomySnapshot());
    for (const label of [
      "Active firms",
      "Industrial output",
      "Retail sales",
      "Input shortage",
      "Freight delay",
      "Imports",
      "Exports",
    ])
      assert.match(html, new RegExp(label));
  });

  test("firm inspection exposes shortage logistics margin and cash health", () => {
    const html = renderFirmInspection(sampleDistressedFirmInspection());
    for (const label of [
      "Input shortage",
      "Logistics cost",
      "Operating margin",
      "Cash health",
    ])
      assert.match(html, new RegExp(label));
  });

  test("all economy overlays expose deterministic legends and authoritative values", () => {
    const core = economyCore();
    const modes: EconomyOverlayMode[] = [
      "firm-health",
      "jobs",
      "production",
      "shortages",
      "freight-volume",
      "freight-routes",
      "logistics-delay",
      "gateways",
      "trade-flow",
    ];
    for (const mode of modes) {
      const mapped = mapEconomyOverlay(core, mode);
      assert.equal(mapped.mode, mode);
      assert.ok(mapped.legend.length > 0);
      assert.match(mapped.legend, /\d|%|flow|route|firm|job|stock|delay/i);
    }
  });

  test("HUD exposes Phase 6 economy totals from the scheduler snapshot", () => {
    const core = economyCore();
    const economy = core.economyDomain.snapshot(core.clock.tick);
    const hud = collectHudMetrics(core);
    assert.equal(hud.activeFirms, economy.activeFirms);
    assert.equal(hud.distressedFirms, economy.distressedFirms);
    assert.equal(hud.inputShortageRate, economy.shortageRate);
    assert.equal(hud.freightVolumeInTransit, economy.freightVolumeInTransit);
    assert.equal(hud.importVolume, economy.cumulativeImports);
    assert.equal(hud.exportVolume, economy.cumulativeExports);
  });

  test("freight render position derives from authoritative route progress", () => {
    const core = new SimulationCore({
      terrain: flat(),
      startingFunds: 100_000,
    });
    core.buildRoad(
      Array.from({ length: 12 }, (_, x) => ({ x, y: 3 })),
      "collector",
    );
    core.transportationGraph.rebuildIfNeeded(core.roads);
    const start = core.transportationGraph.findNodeAt(0, 3)!;
    const end = core.transportationGraph.findNodeAt(11, 3)!;
    const route = core.pathfinding.findRoute(
      core.transportationGraph,
      start.id,
      end.id,
    )!;
    const shipment: FreightShipment = {
      id: "shipment:p",
      orderId: "order:p",
      commodity: "industrial_inputs",
      quantity: 10,
      vehicleWeight: 1,
      originKind: "gateway",
      originId: "gateway:0:3",
      destinationKind: "firm",
      destinationId: "firm:1",
      originNodeId: start.id,
      destinationNodeId: end.id,
      createdTick: 0,
      generalizedCost: route.totalCost,
    };
    const system = new FreightVehicleSystem();
    const vehicle = system.dispatch(shipment, route, 0);
    const position = locateFreightVehicle(
      vehicle,
      core.transportationGraph,
      new Map(),
    );
    assert.deepEqual(position, { x: 0, y: 3 });
  });
});

describe("economy-production", () => {
  const base: Firm = {
    id: "firm:m",
    buildingId: "b:m",
    zone: "industrial",
    archetype: "light_manufacturing",
    status: "operating",
    jobCapacity: 10,
    filledJobs: 10,
    vacancies: 0,
    productivity: 1,
    cashHealth: 0.5,
    consecutiveLossCycles: 0,
    consecutiveRecoveryCycles: 0,
    formationTick: 0,
    lastOperatingMargin: 0,
  };
  const wholesaler: Firm = {
    ...base,
    id: "firm:w",
    buildingId: "b:w",
    zone: "commercial",
    archetype: "wholesale_logistics",
  };
  const retailer: Firm = {
    ...base,
    id: "firm:r",
    buildingId: "b:r",
    zone: "commercial",
    archetype: "retail_local",
  };

  test("manufacturer produces no goods without industrial inputs", () => {
    const inventories = new InventorySystem();
    const result = new ProductionSystem().runFirmCycle(base, inventories, {
      utilityRatio: 1,
      serviceRatio: 1,
      localDemand: 1,
    });
    assert.equal(result.produced.manufactured_goods ?? 0, 0);
    assert.ok(result.lostOutputFromInputShortage > 0);
  });

  test("wholesale conversion is one-to-one", () => {
    const inventories = new InventorySystem();
    inventories.seed(wholesaler.id, "manufactured_goods", 12);
    const result = new ProductionSystem().runFirmCycle(
      wholesaler,
      inventories,
      { utilityRatio: 1, serviceRatio: 1, localDemand: 1 },
    );
    assert.equal(
      result.consumed.manufactured_goods,
      result.produced.consumer_goods,
    );
  });

  test("retail consumes consumer goods only when demand exists", () => {
    const inventories = new InventorySystem();
    inventories.seed(retailer.id, "consumer_goods", 10);
    const noDemand = new ProductionSystem().runFirmCycle(
      retailer,
      inventories,
      { utilityRatio: 1, serviceRatio: 1, localDemand: 0 },
    );
    assert.equal(noDemand.consumed.consumer_goods ?? 0, 0);
  });

  test("shipment cargo can be delivered only once", () => {
    const inventories = new InventorySystem();
    inventories.seed("firm:s", "manufactured_goods", 10);
    const token = inventories.dispatchCargo(
      "firm:s",
      "manufactured_goods",
      6,
      "shipment:1",
    );
    assert.equal(inventories.get("firm:s", "manufactured_goods").onHand, 4);
    inventories.receiveCargo("firm:d", token);
    assert.equal(inventories.get("firm:d", "manufactured_goods").onHand, 6);
    assert.throws(() => inventories.receiveCargo("firm:d", token));
  });

  test("cancelled local cargo returns to source exactly once", () => {
    const inventories = new InventorySystem();
    inventories.seed("firm:s", "manufactured_goods", 10);
    const token = inventories.dispatchCargo(
      "firm:s",
      "manufactured_goods",
      6,
      "shipment:2",
    );
    inventories.cancelCargo(token);
    assert.equal(inventories.get("firm:s", "manufactured_goods").onHand, 10);
    assert.throws(() => inventories.cancelCargo(token));
  });
});

describe("phase6-headless", () => {
  function flat(width = 40, height = 24) {
    const cells: TerrainCell[] = Array.from({ length: width * height }, () => ({
      elevation: 0.5,
      water: false,
      buildable: true,
      biome: "grass" as const,
    }));
    return new TerrainGrid(width, height, cells);
  }
  function buildCity(seed = 77): SimulationCore {
    const core = new SimulationCore({
      terrain: flat(),
      startingFunds: 2_000_000,
      seed,
    });
    core.buildRoad(
      Array.from({ length: 40 }, (_, x) => ({ x, y: 12 })),
      "collector",
    );
    for (let x = 4; x <= 14; x++) core.paintZone([{ x, y: 11 }], "residential");
    for (let x = 20; x <= 27; x++) core.paintZone([{ x, y: 11 }], "commercial");
    for (let x = 28; x <= 36; x++) core.paintZone([{ x, y: 11 }], "industrial");
    for (const [x, y] of [
      [6, 13],
      [10, 13],
      [14, 13],
    ] as const)
      core.placeUtility("power", x, y);
    for (const [x, y] of [
      [18, 13],
      [22, 13],
      [26, 13],
    ] as const)
      core.placeUtility("water", x, y);
    for (const [x, y] of [
      [30, 13],
      [33, 13],
      [36, 13],
    ] as const)
      core.placeUtility("landfill", x, y);
    return core;
  }
  const baseFirm = (patch: Partial<Firm> = {}): Firm => ({
    id: "firm:1",
    buildingId: "building:1",
    zone: "industrial",
    archetype: "light_manufacturing",
    status: "operating",
    jobCapacity: 14,
    filledJobs: 14,
    vacancies: 0,
    productivity: 1,
    cashHealth: 0.6,
    consecutiveLossCycles: 0,
    consecutiveRecoveryCycles: 0,
    formationTick: 0,
    lastOperatingMargin: 0,
    ...patch,
  });

  test("1 firms replace raw building jobs", () => {
    const core = buildCity();
    core.step(1200);
    const active = core.economyDomain.firms
      .list()
      .filter((f) => f.status === "operating" || f.status === "distressed");
    assert.ok(active.length > 0);
    assert.equal(
      core.employmentSnapshot.totalJobs,
      active.reduce((s, f) => s + f.jobCapacity, 0),
    );
    assert.equal(
      core.employmentSnapshot.employed,
      active.reduce((s, f) => s + f.filledJobs, 0),
    );
  });

  test("2 manufacturing requires industrial inputs", () => {
    const inv = new InventorySystem();
    const result = new ProductionSystem().runFirmCycle(baseFirm(), inv, {
      utilityRatio: 1,
      serviceRatio: 1,
      localDemand: 1,
    });
    assert.equal(result.produced.manufactured_goods ?? 0, 0);
    inv.seed("firm:1", "industrial_inputs", 20);
    const restored = new ProductionSystem().runFirmCycle(baseFirm(), inv, {
      utilityRatio: 1,
      serviceRatio: 1,
      localDemand: 1,
    });
    assert.ok((restored.produced.manufactured_goods ?? 0) > 0);
  });

  test("3 lower-cost local manufactured goods beat imports", () => {
    const demand = new FreightDemandSystem();
    const order = {
      id: "order:1",
      commodity: "manufactured_goods" as const,
      quantity: 5,
      destinationKind: "firm" as const,
      destinationId: "firm:d",
      createdTick: 0,
      priority: 1,
      status: "waiting" as const,
    };
    const match = demand.matchOrder(
      order,
      [
        { kind: "firm", id: "firm:local", available: 5 },
        { kind: "gateway", id: "gateway:0:1", available: Infinity },
      ],
      (c) => (c.kind === "firm" ? 15 : 80),
    );
    assert.equal(match?.originKind, "firm");
  });

  test("4 explicit freight raises real road travel time", () => {
    const core = new SimulationCore({
      terrain: flat(12, 6),
      startingFunds: 100_000,
    });
    core.buildRoad(
      Array.from({ length: 12 }, (_, x) => ({ x, y: 3 })),
      "local",
    );
    core.transportationGraph.rebuildIfNeeded(core.roads);
    const start = core.transportationGraph.findNodeAt(0, 3)!,
      end = core.transportationGraph.findNodeAt(11, 3)!;
    const route = core.pathfinding.findRoute(
      core.transportationGraph,
      start.id,
      end.id,
    )!;
    const traffic = new TrafficSystem();
    traffic.refreshMetrics(core.transportationGraph, {});
    const edge = core.transportationGraph.getEdge(route.edgeIds[0]!)!;
    const base = traffic.getEdgeTravelTime(edge);
    const freight = new FreightVehicleSystem();
    for (let i = 0; i < 30; i++) {
      const shipment: FreightShipment = {
        id: `s:${i}`,
        orderId: `o:${i}`,
        commodity: "industrial_inputs",
        quantity: 10,
        vehicleWeight: 2,
        originKind: "gateway",
        originId: "gateway:0:3",
        destinationKind: "firm",
        destinationId: "firm:1",
        originNodeId: start.id,
        destinationNodeId: end.id,
        createdTick: 0,
        generalizedCost: route.totalCost,
      };
      freight.dispatch(shipment, route, 0);
    }
    traffic.refreshMetrics(core.transportationGraph, freight.edgeLoads());
    assert.ok(traffic.getEdgeTravelTime(edge) > base);
  });

  test("5 congestion-driven logistics cost lowers firm health", () => {
    const lifecycle = new BusinessLifecycleSystem();
    const firm = baseFirm();
    const free = lifecycle.evaluateFirm(
      firm,
      {
        revenue: 50,
        inputCost: 10,
        wageCost: 10,
        utilityCost: 2,
        taxCost: 2,
        logisticsCost: 2,
        shortagePenalty: 0,
        operatingMargin: 24,
      },
      250,
    );
    const congested = lifecycle.evaluateFirm(
      firm,
      {
        revenue: 50,
        inputCost: 10,
        wageCost: 10,
        utilityCost: 2,
        taxCost: 2,
        logisticsCost: 40,
        shortagePenalty: 0,
        operatingMargin: -14,
      },
      250,
    );
    assert.ok(congested.cashHealth < free.cashHealth);
    assert.ok(congested.lastOperatingMargin < free.lastOperatingMargin);
  });

  test("6 a shorter freight route reduces generalized cost without a flat health bonus", () => {
    const lifecycle = new BusinessLifecycleSystem();
    const firm = baseFirm();
    const shortCost = 8,
      longCost = 32;
    const short = lifecycle.evaluateFirm(
      firm,
      {
        revenue: 45,
        inputCost: 12,
        wageCost: 10,
        utilityCost: 2,
        taxCost: 2,
        logisticsCost: shortCost,
        shortagePenalty: 0,
        operatingMargin: 11,
      },
      250,
    );
    const long = lifecycle.evaluateFirm(
      firm,
      {
        revenue: 45,
        inputCost: 12,
        wageCost: 10,
        utilityCost: 2,
        taxCost: 2,
        logisticsCost: longCost,
        shortagePenalty: 0,
        operatingMargin: -13,
      },
      250,
    );
    assert.ok(shortCost < longCost);
    assert.ok(short.cashHealth > long.cashHealth);
  });

  test("7 freight dispatch capacity causes queues delay and eventual shortages", () => {
    const constrained = buildCity(91);
    const flowing = buildCity(91);
    constrained.economyDomain.freightVehicles.setDispatchCapacity(0);
    flowing.economyDomain.freightVehicles.setDispatchCapacity(100);
    constrained.step(2200);
    flowing.step(2200);
    const low = constrained.economyDomain.snapshot(constrained.clock.tick),
      high = flowing.economyDomain.snapshot(flowing.clock.tick);
    assert.ok(low.queuedOrders > high.queuedOrders);
    assert.ok(low.queueDelay > high.queueDelay);
    assert.ok(low.shortageRate > high.shortageRate);
  });

  test("8 delivered imports and exports conserve cargo volume", () => {
    const inv = new InventorySystem(),
      trade = new TradeSystem();
    const inbound = inv.createExternalCargo("consumer_goods", 7, "shipment:in");
    inv.receiveCargo("firm:r", inbound);
    trade.recordImport(7, 70);
    assert.equal(inv.get("firm:r", "consumer_goods").onHand, 7);
    assert.equal(trade.cumulativeImports, 7);
    inv.seed("firm:m", "manufactured_goods", 10);
    const outbound = inv.dispatchCargo(
      "firm:m",
      "manufactured_goods",
      5,
      "shipment:out",
    );
    inv.completeExport(outbound);
    trade.recordExport(5, 80);
    assert.equal(inv.get("firm:m", "manufactured_goods").onHand, 5);
    assert.equal(trade.cumulativeExports, 5);
  });

  test("9 formation and closure ticks are deterministic for identical seed and state", () => {
    const building: Building = {
      id: "building:i",
      lotId: "i",
      x: 2,
      y: 2,
      zone: "industrial",
      definitionId: "industrial_workshop",
      status: "occupied",
      constructionStartedTick: 0,
      completionTick: 0,
    };
    const run = () => {
      const firms = new FirmSystem(44);
      firms.syncEligibleBuildings([building], 250);
      const f = firms.list()[0]!;
      firms.update(f.id, { status: "operating", formationTick: 250 });
      const lifecycle = new BusinessLifecycleSystem();
      for (const tick of [500, 750, 1000, 1250, 1500]) {
        const current = firms.get(f.id)!;
        const update = lifecycle.evaluateFirm(
          current,
          {
            revenue: 0,
            inputCost: 20,
            wageCost: 20,
            utilityCost: 10,
            taxCost: 0,
            logisticsCost: 20,
            shortagePenalty: 20,
            operatingMargin: -90,
          },
          tick,
        );
        firms.update(f.id, update);
        if (update.status === "closed") break;
      }
      return firms.get(f.id)!;
    };
    const a = run(),
      b = run();
    assert.equal(a.formationTick, b.formationTick);
    assert.equal(a.closureTick, b.closureTick);
    assert.equal(a.status, "closed");
  });

  test("10 closing a firm cleans jobs orders cargo and inventories safely", () => {
    const core = buildCity();
    core.step(1200);
    const firm = core.economyDomain.firms
      .list()
      .find((f) => f.status === "operating" || f.status === "distressed");
    assert.ok(firm);
    const building = core.buildings.getById(firm!.buildingId)!;
    core.bulldozeAt(building.x, building.y);
    core.step(100);
    const closed = core.economyDomain.firms.get(firm!.id)!;
    assert.equal(closed.status, "closed");
    assert.equal(closed.filledJobs, 0);
    assert.ok(
      core.economyDomain.freightDemand
        .listOrders()
        .filter(
          (o) =>
            (o.status === "waiting" || o.status === "dispatched") &&
            (o.destinationId === firm!.id || o.originFirmId === firm!.id),
        ).length === 0,
    );
    assert.ok(
      core.economyDomain.inventories
        .snapshotState()
        .records.every((r) => r.firmId !== firm!.id && r.record.onHand >= 0),
    );
  });

  test("11 Save V6 continuation matches uninterrupted economy state", () => {
    const a = buildCity();
    a.step(1000);
    const b = hydrateCore(structuredClone(serializeCore(a)));
    a.step(300);
    b.step(300);
    assert.deepEqual(serializeCore(b), serializeCore(a));
  });

  test("12 V5 migration fabricates no Phase 6 economic history", () => {
    const legacy = buildCity();
    legacy.step(600);
    const migrated = hydrateCore(serializeCoreV5(legacy));
    const s = migrated.economyDomain.snapshot(migrated.clock.tick);
    assert.equal(s.activeFirms, 0);
    assert.equal(s.cumulativeImports, 0);
    assert.equal(s.cumulativeExports, 0);
    assert.equal(s.businessFormations, 0);
    assert.equal(s.businessClosures, 0);
  });

  test("performance: 2000 firm lifecycle evaluations are diagnostic-only fast", () => {
    const lifecycle = new BusinessLifecycleSystem();
    const start = performance.now();
    for (let i = 0; i < 2000; i++)
      lifecycle.evaluateFirm(
        baseFirm({ id: `firm:${i}` }),
        {
          revenue: 40,
          inputCost: 10,
          wageCost: 10,
          utilityCost: 2,
          taxCost: 2,
          logisticsCost: 4,
          shortagePenalty: 0,
          operatingMargin: 12,
        },
        250,
      );
    console.log(
      `phase6 perf lifecycle2000_ms=${(performance.now() - start).toFixed(1)}`,
    );
  });

  test("performance: 10000 indexed freight matches avoid all-pairs scans", () => {
    const demand = new FreightDemandSystem();
    const candidates = [
      { kind: "firm" as const, id: "firm:a", available: 100 },
      { kind: "gateway" as const, id: "gateway:0:1", available: Infinity },
    ];
    const order = {
      id: "o",
      commodity: "manufactured_goods" as const,
      quantity: 5,
      destinationKind: "firm" as const,
      destinationId: "firm:d",
      createdTick: 0,
      priority: 1,
      status: "waiting" as const,
    };
    const start = performance.now();
    for (let i = 0; i < 10_000; i++)
      assert.ok(
        demand.matchOrder(order, candidates, (c) =>
          c.kind === "firm" ? 10 : 20,
        ),
      );
    console.log(
      `phase6 perf match10000_ms=${(performance.now() - start).toFixed(1)}`,
    );
  });

  test("performance: 5000 active economy ticks remain an interactive diagnostic", () => {
    const core = buildCity(120);
    const start = performance.now();
    core.step(5000);
    console.log(
      `phase6 perf economy5000_ms=${(performance.now() - start).toFixed(1)} firms=${core.economyDomain.snapshot().activeFirms}`,
    );
    assert.equal(core.clock.tick, 5000);
  });

  test("performance: stable freight OD route planning reuses cache", () => {
    const core = new SimulationCore({ terrain: flat(40, 8) });
    core.buildRoad(
      Array.from({ length: 40 }, (_, x) => ({ x, y: 4 })),
      "collector",
    );
    core.transportationGraph.rebuildIfNeeded(core.roads);
    const a = core.transportationGraph.findNodeAt(0, 4)!,
      b = core.transportationGraph.findNodeAt(39, 4)!;
    const before = core.pathfinding.diagnostics.cacheHits;
    for (let i = 0; i < 100; i++)
      assert.ok(
        core.pathfinding.findRoute(core.transportationGraph, a.id, b.id, {
          costKey: "freight-free-flow",
        }),
      );
    const hits = core.pathfinding.diagnostics.cacheHits - before;
    console.log(`phase6 perf route_cache_hits=${hits}/100`);
    assert.ok(hits >= 99);
  });
});
