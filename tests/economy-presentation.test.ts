import test from "node:test";
import assert from "node:assert/strict";
import { EconomyPanel } from "../src/ui/EconomyPanel.ts";
import { deriveEconomyAdvice } from "../src/ui/EconomyPanel.ts";
import { hydrateCore, serializeCore } from "../src/save/save.ts";
import { OCCUPATIONS } from "../src/data/economy.ts";
import type { SkilledLaborSnapshot } from "../src/simulation/economy/LaborMarketSystem.ts";
import {
  renderFirmInspection,
  type FirmInspectionDto,
} from "../src/ui/Inspector.ts";
import {
  mapEconomyOverlay,
  type EconomyOverlayMode,
} from "../src/rendering/EconomyOverlayLayer.ts";
import { locateFreightVehicle } from "../src/rendering/FreightVehicleRenderer.ts";
import { collectHudMetrics } from "../src/ui/Hud.ts";
import type { EconomyDomainSnapshot } from "../src/simulation/economy/EconomyScheduler.ts";
import { SimulationCore } from "../src/simulation/core/SimulationCore.ts";
import {
  TerrainGrid,
  type TerrainCell,
} from "../src/world/terrain/TerrainGrid.ts";
import {
  FreightVehicleSystem,
  type FreightShipment,
} from "../src/simulation/economy/FreightVehicleSystem.ts";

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
  const core = new SimulationCore({ terrain: flat(), startingFunds: 100_000 });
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

function quietEconomy(): EconomyDomainSnapshot {
  return {
    ...sampleEconomySnapshot(),
    activeFirms: 2,
    formingFirms: 0,
    distressedFirms: 0,
    shortageRate: 0,
    queuedOrders: 0,
    employment: {
      workforce: 8,
      totalJobs: 8,
      employed: 8,
      unemployed: 0,
      vacancies: 0,
      unemploymentRate: 0,
    },
  };
}

function advisorLabor(): SkilledLaborSnapshot {
  return {
    tick: 200,
    supply: { low: 4, mid: 3, high: 1 },
    jobs: { low: 4, mid: 3, high: 1 },
    employed: { low: 4, mid: 3, high: 1 },
    filled: { low: 4, mid: 3, high: 1 },
    skillShortageVacancies: { low: 0, mid: 0, high: 0 },
    outOfReachVacancies: 0,
    overqualified: 0,
    averageCommuteCells: 4,
    byOccupation: Object.fromEntries(
      OCCUPATIONS.map((occupation) => [occupation, 0]),
    ) as SkilledLaborSnapshot["byOccupation"],
  };
}

test("economy advisor explains how to start businesses without calling an empty city healthy", () => {
  const core = new SimulationCore({ terrain: flat(), seed: 17 });
  const snapshot = core.economyDomain.snapshot(0);
  const advice = deriveEconomyAdvice(snapshot);
  assert.deepEqual(
    advice.map((item) => item.id),
    ["first-business"],
  );
  assert.match(advice[0]?.action ?? "", /Zones/);
  assert.match(advice[0]?.action ?? "", /homes/);
  assert.match(advice[0]?.watch ?? "", /forming firms/i);
  const html = new EconomyPanel().render(snapshot);
  assert.match(html, /Economy advisor/);
  assert.match(html, /What to try/);
  assert.match(html, /Watch for/);
  assert.ok(html.indexOf("Economy advisor") < html.indexOf("Active firms"));
});

test("economy advisor distinguishes pending formation from an economic re-letting hold", () => {
  const empty = { ...quietEconomy(), activeFirms: 0 };
  const forming = deriveEconomyAdvice({ ...empty, formingFirms: 2 });
  assert.deepEqual(
    forming.map((item) => item.id),
    ["forming"],
  );
  assert.match(forming[0]?.evidence ?? "", /2/);
  const held = deriveEconomyAdvice({
    ...empty,
    businessTurnover: {
      heldPremises: 1,
      nextApplicationTick: 750,
      latestEconomicExit: { reason: "insolvent", tick: 250 },
    },
  });
  assert.deepEqual(
    held.map((item) => item.id),
    ["reletting"],
  );
  assert.match(held[0]?.evidence ?? "", /750/);
  assert.match(held[0]?.watch ?? "", /application/);
});

test("economy advisor prioritizes observed supply and distress before commute issues and bounds the list", () => {
  const labor = {
    ...advisorLabor(),
    outOfReachVacancies: 4,
    skillShortageVacancies: { low: 0, mid: 2, high: 1 },
  };
  const advice = deriveEconomyAdvice(sampleEconomySnapshot(), labor);
  assert.deepEqual(
    advice.map((item) => item.id),
    ["inputs", "distress", "commute"],
  );
  assert.match(advice[0]?.evidence ?? "", /18%/);
  assert.match(advice[0]?.evidence ?? "", /4.*orders/);
  assert.match(advice[1]?.evidence ?? "", /3.*distressed/);
  assert.match(advice[2]?.evidence ?? "", /4.*jobs/);
  assert.match(advice[2]?.evidence ?? "", /200/);
  assert.doesNotMatch(advice[0]?.evidence ?? "", /disconnected|blocked/);
});

test("economy advisor uses actual labor classifications and does not promise transit or training will fix them", () => {
  const commute = deriveEconomyAdvice(quietEconomy(), {
    ...advisorLabor(),
    outOfReachVacancies: 4,
  });
  assert.equal(commute[0]?.id, "commute");
  assert.match(commute[0]?.action ?? "", /homes closer/);
  assert.doesNotMatch(commute[0]?.action ?? "", /bus|transit/);
  const skills = deriveEconomyAdvice(quietEconomy(), {
    ...advisorLabor(),
    skillShortageVacancies: { low: 1, mid: 2, high: 3 },
  });
  assert.equal(skills[0]?.id, "skills");
  assert.match(skills[0]?.evidence ?? "", /1 low.*2 mid.*3 high/);
  assert.doesNotMatch(skills[0]?.action ?? "", /train|school|university/);
  assert.deepEqual(
    deriveEconomyAdvice(quietEconomy(), null).map((item) => item.id),
    ["operating"],
  );
});

test("economy advisor separates too few jobs from unfilled jobs and missing residents", () => {
  const snapshot = quietEconomy();
  const jobs = deriveEconomyAdvice({
    ...snapshot,
    employment: {
      workforce: 12,
      totalJobs: 8,
      employed: 8,
      unemployed: 4,
      vacancies: 0,
      unemploymentRate: 1 / 3,
    },
  });
  assert.equal(jobs[0]?.id, "jobs");
  assert.match(jobs[0]?.evidence ?? "", /4.*without jobs/);
  const hiring = deriveEconomyAdvice({
    ...snapshot,
    employment: {
      workforce: 8,
      totalJobs: 8,
      employed: 4,
      unemployed: 4,
      vacancies: 4,
      unemploymentRate: 0.5,
    },
  });
  assert.equal(hiring[0]?.id, "hiring");
  assert.doesNotMatch(hiring[0]?.evidence ?? "", /skill|commut/);
  const residents = deriveEconomyAdvice({
    ...snapshot,
    employment: {
      workforce: 0,
      totalJobs: 8,
      employed: 0,
      unemployed: 0,
      vacancies: 8,
      unemploymentRate: 0,
    },
  });
  assert.equal(residents[0]?.id, "residents");
  assert.match(residents[0]?.action ?? "", /homes/);
});

test("economy advisor keeps tiny shortages visible and the fallback makes no citywide health claim", () => {
  const advice = deriveEconomyAdvice({
    ...quietEconomy(),
    shortageRate: 0.0001,
  });
  assert.equal(advice[0]?.id, "inputs");
  assert.match(advice[0]?.evidence ?? "", /less than 1%/);
  const fallback = deriveEconomyAdvice(quietEconomy());
  assert.equal(fallback[0]?.id, "operating");
  assert.match(fallback[0]?.watch ?? "", /shortage|unemployment/);
  assert.doesNotMatch(fallback[0]?.title ?? "", /healthy|perfect|complete/);
});

test("economy advisor explains when labor detail is awaiting its first update after loading", () => {
  const panel = new EconomyPanel();
  assert.match(
    panel.render(quietEconomy(), undefined, null),
    /Detailed labor figures are awaiting an update/,
  );
  assert.doesNotMatch(
    panel.render(quietEconomy(), undefined, advisorLabor()),
    /Detailed labor figures are awaiting an update/,
  );
});

test("economy advice directs players to visible closure and firm figures", () => {
  const distress = deriveEconomyAdvice(sampleEconomySnapshot()).find(
    (item) => item.id === "distress",
  );
  assert.match(distress?.action ?? "", /operating margin/);
  assert.doesNotMatch(distress?.action ?? "", /distress reason/);
  const held = deriveEconomyAdvice({
    ...quietEconomy(),
    activeFirms: 0,
    businessTurnover: {
      heldPremises: 1,
      nextApplicationTick: 750,
      latestEconomicExit: { reason: "insolvent", tick: 250 },
    },
  });
  assert.match(held[0]?.action ?? "", /Latest economic closure/);
  assert.doesNotMatch(held[0]?.action ?? "", /workplace.*closure reason/);
});

test("economy advice keeps the housing step when firms have shortages and distress but no workers", () => {
  const snapshot = {
    ...quietEconomy(),
    shortageRate: 0.1,
    distressedFirms: 2,
    employment: {
      workforce: 0,
      totalJobs: 8,
      employed: 0,
      unemployed: 0,
      vacancies: 8,
      unemploymentRate: 0,
    },
  };
  const labor = {
    ...advisorLabor(),
    supply: { low: 0, mid: 0, high: 0 },
    employed: { low: 0, mid: 0, high: 0 },
    filled: { low: 0, mid: 0, high: 0 },
    skillShortageVacancies: { low: 4, mid: 3, high: 1 },
  };
  assert.deepEqual(
    deriveEconomyAdvice(snapshot, labor).map((item) => item.id),
    ["inputs", "distress", "residents"],
  );
});

test("economy advice is deterministic, preserves input snapshots and leaves saved simulation state untouched", () => {
  const snapshot = structuredClone(sampleEconomySnapshot());
  const labor = advisorLabor();
  const before = structuredClone({ snapshot, labor });
  assert.deepEqual(
    deriveEconomyAdvice(snapshot, labor),
    deriveEconomyAdvice(snapshot, labor),
  );
  assert.deepEqual({ snapshot, labor }, before);
  const core = economyCore();
  const save = serializeCore(core);
  const panel = new EconomyPanel();
  const html = panel.render(
    core.economyDomain.snapshot(core.clock.tick),
    core.firmAccounts,
    core.skilledLabor.latest(),
    core.economyDomain.firms.list(),
    core.unemploymentDuration.snapshot(),
  );
  assert.match(html, /economy-advisor/);
  assert.deepEqual(serializeCore(core), save);
  const restored = hydrateCore(structuredClone(save));
  core.step(100);
  restored.step(100);
  assert.deepEqual(serializeCore(restored), serializeCore(core));
});
