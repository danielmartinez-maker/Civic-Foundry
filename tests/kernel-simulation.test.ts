import assert from "node:assert/strict";
import { performance } from "node:perf_hooks";
import test, { describe } from "node:test";
import { getBuildingDefinition } from "../src/data/buildings.ts";
import { serializeCoreV4 as serializeCore } from "../src/save/save.ts";
import { hydrateCoreV7, serializeCoreV7 } from "../src/save/saveV7.ts";
import {
  type Building,
  BuildingSystem,
} from "../src/simulation/buildings/BuildingSystem.ts";
import { SeededRandom } from "../src/simulation/core/SeededRandom.ts";
import { SimulationClock } from "../src/simulation/core/SimulationClock.ts";
import { SimulationCore } from "../src/simulation/core/SimulationCore.ts";
import { type ZoneType } from "../src/simulation/core/types.ts";
import { DemandSystem } from "../src/simulation/demand/DemandSystem.ts";
import { type DevelopmentAward } from "../src/simulation/development/DevelopmentTypes.ts";
import { EconomySystem } from "../src/simulation/economy/EconomySystem.ts";
import { EmploymentSystem } from "../src/simulation/employment/EmploymentSystem.ts";
import { GarbageSystem } from "../src/simulation/garbage/GarbageSystem.ts";
import { CommandBus } from "../src/simulation/kernel/CommandBus.ts";
import { DomainEventJournal } from "../src/simulation/kernel/DomainEventJournal.ts";
import { InvariantRunner } from "../src/simulation/kernel/InvariantRunner.ts";
import {
  type KernelStepContext,
  type KernelSystemDefinition,
} from "../src/simulation/kernel/KernelTypes.ts";
import { RandomStreamRegistry } from "../src/simulation/kernel/RandomStreamRegistry.ts";
import { SimulationKernel } from "../src/simulation/kernel/SimulationKernel.ts";
import { SnapshotRegistry } from "../src/simulation/kernel/SnapshotRegistry.ts";
import { SystemScheduler } from "../src/simulation/kernel/SystemScheduler.ts";
import { PopulationSystem } from "../src/simulation/population/PopulationSystem.ts";
import { TaxSystem } from "../src/simulation/tax/TaxSystem.ts";
import { TreasurySystem } from "../src/simulation/treasury/TreasurySystem.ts";
import { UtilitySystem } from "../src/simulation/utilities/UtilitySystem.ts";
import { ZoningSystem } from "../src/simulation/zoning/ZoningSystem.ts";
import { CadastralGraph } from "../src/world/cadastre/CadastralGraph.ts";
import { ParcelGenerationSystem } from "../src/world/cadastre/ParcelGenerationSystem.ts";
import { type Lot, LotSystem } from "../src/world/lots/LotSystem.ts";
import { RoadSystem } from "../src/world/roads/RoadSystem.ts";
import {
  type TerrainCell,
  TerrainGrid,
} from "../src/world/terrain/TerrainGrid.ts";
import { buildComparisonCity } from "./support/parcelTrafficFixture.ts";

describe("phase3-headless: determinism", () => {
  function stableHash(value: unknown): string {
    const text = JSON.stringify(value);
    let hash = 0x811c9dc5;
    for (let i = 0; i < text.length; i++) {
      hash ^= text.charCodeAt(i);
      hash = Math.imul(hash, 0x01000193) >>> 0;
    }
    return hash.toString(16).padStart(8, "0");
  }

  test("same seed and commands produce identical final V3 authoritative state hash", () => {
    const first = buildComparisonCity("collector", 777);
    const second = buildComparisonCity("collector", 777);
    first.step(8_000);
    second.step(8_000);
    const firstHash = stableHash(serializeCore(first));
    const secondHash = stableHash(serializeCore(second));
    assert.equal(firstHash, secondHash);
    console.log("PHASE3_DETERMINISTIC_HASH", firstHash);
  });
});

describe("city-foundation", () => {
  function flatTerrain(width = 12, height = 8): TerrainGrid {
    const cells: TerrainCell[] = Array.from({ length: width * height }, () => ({
      elevation: 0.5,
      water: false,
      buildable: true,
      biome: "grass" as const,
    }));
    return new TerrainGrid(width, height, cells);
  }

  function awardForLot(
    lot: Lot,
    definitionId: string,
    tick = 0,
  ): DevelopmentAward {
    const definition = getBuildingDefinition(definitionId);
    const completionTick = tick + definition.constructionTicks;
    return {
      id: `bid:${lot.id}`,
      lotId: lot.id,
      definitionId,
      zone: lot.zone,
      developerId: "fixture_developer",
      expectedReturn: 0.2,
      expectedReturnMargin: 0.1,
      requiredEquity: 10_000,
      financingCost: 1_000,
      totalDevelopmentCost: 50_000,
      preferenceBonus: 0,
      capitalEfficiencyBonus: 0,
      residualValueBonus: 0,
      riskPenalty: 0,
      rankScore: 0.1,
      residualLandValue: 20_000,
      awardId: `award:${lot.id}`,
      buildingId: `building:${lot.id}`,
      awardTick: tick,
      completionTick,
      releaseTick: completionTick + 100,
    };
  }

  test("road placement validates terrain, charges exact cost, and increments revision", () => {
    const terrain = flatTerrain();
    const treasury = new TreasurySystem(1000);
    const roads = new RoadSystem(terrain);
    const cells = [
      { x: 2, y: 3 },
      { x: 3, y: 3 },
      { x: 4, y: 3 },
    ];
    const result = roads.placePath(cells, "local", treasury);
    assert.equal(result.ok, true);
    assert.equal(result.cost, 120);
    assert.equal(treasury.balance, 880);
    assert.equal(roads.revision, 1);
    assert.equal(roads.list().length, 3);
    const duplicate = roads.placePath([{ x: 3, y: 3 }], "local", treasury);
    assert.equal(duplicate.ok, false);
    assert.equal(treasury.balance, 880);
  });

  test("cadastral compatibility lots preserve legacy frontage cells while deriving from one parcel", () => {
    const terrain = flatTerrain();
    const treasury = new TreasurySystem(1000);
    const roads = new RoadSystem(terrain);
    roads.placePath(
      [
        { x: 2, y: 3 },
        { x: 3, y: 3 },
        { x: 4, y: 3 },
      ],
      "local",
      treasury,
    );
    const zoning = new ZoningSystem(terrain, roads);
    assert.equal(
      zoning.paint(
        [
          { x: 2, y: 2 },
          { x: 3, y: 2 },
        ],
        "residential",
      ).painted,
      2,
    );
    assert.equal(zoning.paint([{ x: 2, y: 3 }], "commercial").painted, 0);
    assert.equal(zoning.paint([{ x: 8, y: 1 }], "industrial").painted, 1);

    const graph = new CadastralGraph(
      new ParcelGenerationSystem().rebuild(terrain, roads, zoning),
    );
    assert.equal(
      graph.listParcels().length,
      2,
      "frontage pair plus isolated zoned cell should remain canonical parcels",
    );
    const frontageParcels = graph
      .listParcels()
      .filter((parcel) => parcel.frontageEdgeIds.length > 0);
    assert.equal(
      frontageParcels.length,
      1,
      "two compatible frontage cells should become one canonical cadastral parcel",
    );

    const lots = new LotSystem();
    lots.rebuildFromCadastre(
      graph,
      (parcel) => parcel.zoningDistrictId as ZoneType,
    );
    assert.deepEqual(lots.list(), [
      {
        id: "lot:2,2",
        x: 2,
        y: 2,
        zone: "residential",
        frontageRoadKey: "2,3",
      },
      {
        id: "lot:3,2",
        x: 3,
        y: 2,
        zone: "residential",
        frontageRoadKey: "3,3",
      },
    ]);
  });

  test("buildings move from construction to occupied and expose real capacities", () => {
    const terrain = flatTerrain();
    const treasury = new TreasurySystem(1000);
    const roads = new RoadSystem(terrain);
    roads.placePath(
      [
        { x: 2, y: 3 },
        { x: 3, y: 3 },
        { x: 4, y: 3 },
      ],
      "local",
      treasury,
    );
    const zoning = new ZoningSystem(terrain, roads);
    zoning.paint([{ x: 2, y: 2 }], "residential");
    zoning.paint([{ x: 3, y: 2 }], "commercial");
    const lots = new LotSystem();
    lots.rebuild(roads, zoning);
    const buildings = new BuildingSystem();
    for (const lot of lots.list()) {
      const definitionId =
        lot.zone === "residential" ? "residential_cottage" : "commercial_shop";
      buildings.startDevelopment(0, lot, awardForLot(lot, definitionId));
    }
    assert.equal(buildings.list().length, 2);
    assert.ok(buildings.list().every((b) => b.status === "construction"));
    buildings.tick(100);
    assert.ok(buildings.list().every((b) => b.status === "occupied"));
    assert.ok(buildings.residentialCapacity() > 0);
    assert.ok(buildings.jobCapacity() > 0);
  });

  test("population is bounded by occupied residential capacity and can decline", () => {
    const population = new PopulationSystem(0);
    population.update(10, 1);
    assert.equal(population.population, 2);
    for (let i = 0; i < 10; i++) population.update(10, 1);
    assert.equal(population.population, 10);
    population.update(10, 0);
    assert.equal(population.population, 8);
    population.update(0, 1);
    assert.equal(population.population, 0);
  });

  test("SimulationCore integrates roads, zoning, lots, development, and population", () => {
    const core = new SimulationCore({
      terrain: flatTerrain(),
      startingFunds: 100_000,
      seed: 9,
    });
    assert.equal(
      core.buildRoad(
        [
          { x: 2, y: 4 },
          { x: 3, y: 4 },
          { x: 4, y: 4 },
        ],
        "local",
      ).ok,
      true,
    );
    assert.equal(
      core.paintZone(
        [
          { x: 2, y: 3 },
          { x: 3, y: 3 },
        ],
        "residential",
      ).painted,
      2,
    );
    assert.equal(core.placeUtility("power", 2, 5).ok, true);
    assert.equal(core.placeUtility("water", 3, 5).ok, true);
    assert.equal(core.placeUtility("landfill", 4, 5).ok, true);
    core.step(120);
    assert.equal(
      core.cadastre.listParcels().length,
      1,
      "contiguous same-zone frontage is one canonical development site",
    );
    assert.deepEqual(
      core.lots.list().map((lot) => lot.id),
      ["lot:2,3", "lot:3,3"],
    );
    assert.equal(
      core.buildings.occupied().length,
      1,
      "development materializes once per canonical parcel",
    );
    assert.ok(core.population.population > 0);
  });
});

describe("core-city-loop", () => {
  function flatTerrain(width = 16, height = 10): TerrainGrid {
    const cells: TerrainCell[] = Array.from({ length: width * height }, () => ({
      elevation: 0.5,
      water: false,
      buildable: true,
      biome: "grass" as const,
    }));
    return new TerrainGrid(width, height, cells);
  }

  function building(
    id: string,
    x: number,
    y: number,
    zone: Building["zone"],
  ): Building {
    return {
      id,
      lotId: `lot:${id}`,
      x,
      y,
      zone,
      definitionId: `${zone}_fixture`,
      status: "occupied",
      constructionStartedTick: 0,
      completionTick: 0,
    };
  }

  test("employment derives workforce, employed workers, unemployment, and vacancies", () => {
    const system = new EmploymentSystem();
    assert.deepEqual(system.evaluate(20, 8), {
      workforce: 10,
      totalJobs: 8,
      employed: 8,
      unemployed: 2,
      vacancies: 0,
      unemploymentRate: 0.2,
    });
    assert.deepEqual(system.evaluate(10, 20), {
      workforce: 5,
      totalJobs: 20,
      employed: 5,
      unemployed: 0,
      vacancies: 15,
      unemploymentRate: 0,
    });
  });

  test("tax system clamps rates and derives revenue from occupied building tax bases", () => {
    const taxes = new TaxSystem();
    taxes.setRate("residential", 0.5);
    assert.equal(taxes.getRate("residential"), 0.25);
    taxes.setRate("commercial", 0.12);
    const revenue = taxes.calculateRevenue([
      building("r", 2, 2, "residential"),
      building("c", 3, 2, "commercial"),
    ]);
    assert.equal(revenue.residential, 30);
    assert.equal(revenue.commercial, 26.4);
    assert.equal(revenue.total, 56.4);
  });

  test("utility service is zero without capacity and full when connected capacity is sufficient", () => {
    const terrain = flatTerrain();
    const treasury = new TreasurySystem(100_000);
    const roads = new RoadSystem(terrain);
    roads.placePath(
      Array.from({ length: 10 }, (_, i) => ({ x: i + 2, y: 5 })),
      "local",
      treasury,
    );
    const utilities = new UtilitySystem(terrain, roads);
    const buildings = [
      building("r", 4, 4, "residential"),
      building("c", 5, 4, "commercial"),
    ];
    const empty = utilities.evaluate(buildings);
    assert.equal(empty.power.serviceRatio, 0);
    assert.equal(empty.water.serviceRatio, 0);
    assert.equal(utilities.placeFacility("power", 3, 6, treasury).ok, true);
    assert.equal(utilities.placeFacility("water", 6, 6, treasury).ok, true);
    const served = utilities.evaluate(buildings);
    assert.equal(served.power.serviceRatio, 1);
    assert.equal(served.water.serviceRatio, 1);
  });

  test("garbage backlog grows without landfill and clears with connected processing capacity", () => {
    const terrain = flatTerrain();
    const treasury = new TreasurySystem(100_000);
    const roads = new RoadSystem(terrain);
    roads.placePath(
      Array.from({ length: 10 }, (_, i) => ({ x: i + 2, y: 5 })),
      "local",
      treasury,
    );
    const utilities = new UtilitySystem(terrain, roads);
    const garbage = new GarbageSystem();
    const buildings = [building("r", 4, 4, "residential")];
    const first = garbage.evaluate(
      buildings,
      roads,
      utilities.listFacilities(),
    );
    assert.equal(first.generated, 2);
    assert.equal(first.processed, 0);
    assert.equal(first.backlog, 2);
    utilities.placeFacility("landfill", 8, 6, treasury);
    const second = garbage.evaluate(
      buildings,
      roads,
      utilities.listFacilities(),
    );
    assert.equal(second.serviceRatio, 1);
    assert.equal(second.backlog, 0);
  });

  test("demand responds to housing/jobs/services/taxes rather than arbitrary values", () => {
    const demand = new DemandSystem();
    const healthy = demand.evaluate({
      population: 10,
      housingCapacity: 10,
      workforce: 5,
      employed: 5,
      totalJobs: 8,
      powerRatio: 1,
      waterRatio: 1,
      garbageRatio: 1,
      taxRates: { residential: 0.1, commercial: 0.1, industrial: 0.1 },
      trafficJobAccessibility: 1,
      trafficCommercialAccessibility: 1,
    });
    const failing = demand.evaluate({
      population: 10,
      housingCapacity: 20,
      workforce: 5,
      employed: 1,
      totalJobs: 1,
      powerRatio: 0,
      waterRatio: 0,
      garbageRatio: 0,
      taxRates: { residential: 0.25, commercial: 0.25, industrial: 0.25 },
      trafficJobAccessibility: 1,
      trafficCommercialAccessibility: 1,
    });
    assert.ok(healthy.residential > failing.residential);
    assert.ok(healthy.commercial > failing.commercial);
    assert.ok(healthy.industrial > failing.industrial);
    for (const value of Object.values(healthy))
      assert.ok(value >= -1 && value <= 1);
  });

  test("economy settles taxes and operating costs without making treasury negative", () => {
    const treasury = new TreasurySystem(50);
    const economy = new EconomySystem();
    const settlement = economy.settle(
      treasury,
      { total: 30, residential: 10, commercial: 10, industrial: 10 },
      120,
    );
    assert.equal(settlement.taxRevenue, 30);
    assert.equal(settlement.paidOperatingCost, 80);
    assert.equal(settlement.unpaidOperatingCost, 40);
    assert.equal(treasury.balance, 0);
  });

  function buildManagedCore(withUtilities: boolean): SimulationCore {
    const core = new SimulationCore({
      terrain: flatTerrain(20, 12),
      startingFunds: 150_000,
      seed: 17,
    });
    core.buildRoad(
      Array.from({ length: 14 }, (_, i) => ({ x: i + 2, y: 6 })),
      "local",
    );
    core.paintZone(
      [
        { x: 3, y: 5 },
        { x: 4, y: 5 },
        { x: 5, y: 5 },
      ],
      "residential",
    );
    core.paintZone(
      [
        { x: 7, y: 5 },
        { x: 8, y: 5 },
      ],
      "commercial",
    );
    core.paintZone(
      [
        { x: 10, y: 5 },
        { x: 11, y: 5 },
      ],
      "industrial",
    );
    if (withUtilities) {
      assert.equal(core.placeUtility("power", 4, 7).ok, true);
      assert.equal(core.placeUtility("water", 8, 7).ok, true);
      assert.equal(core.placeUtility("landfill", 12, 7).ok, true);
    }
    return core;
  }

  test("SimulationCore city grows with managed services and stalls without them", () => {
    const managed = buildManagedCore(true);
    const unmanaged = buildManagedCore(false);
    managed.step(1200);
    unmanaged.step(1200);
    assert.ok(managed.population.population > 0);
    assert.equal(managed.utilitySnapshot.power.serviceRatio, 1);
    assert.equal(managed.utilitySnapshot.water.serviceRatio, 1);
    assert.equal(managed.garbageSnapshot.serviceRatio, 1);
    assert.equal(unmanaged.population.population, 0);
    assert.equal(unmanaged.buildings.list().length, 0);
    assert.equal(unmanaged.utilities.listFacilities().length, 0);
    assert.equal(unmanaged.garbageSnapshot.backlog, 0);
  });
});

describe("core-foundation", () => {
  test("seeded random reproduces the same sequence and state", () => {
    const a = new SeededRandom(12345);
    const b = new SeededRandom(12345);
    const seqA = [a.next(), a.next(), a.next(), a.next()];
    const seqB = [b.next(), b.next(), b.next(), b.next()];
    assert.deepEqual(seqA, seqB);
    const state = a.getState();
    const expected = a.next();
    a.setState(state);
    assert.equal(a.next(), expected);
  });

  test("terrain generation is deterministic and produces finite buildability data", () => {
    const a = TerrainGrid.generate(24, 16, 42);
    const b = TerrainGrid.generate(24, 16, 42);
    assert.deepEqual(a.snapshot(), b.snapshot());
    assert.equal(a.width, 24);
    assert.equal(a.height, 16);
    let buildable = 0;
    for (let y = 0; y < a.height; y++) {
      for (let x = 0; x < a.width; x++) {
        const cell = a.get(x, y);
        assert.ok(Number.isFinite(cell.elevation));
        if (cell.buildable) buildable++;
      }
    }
    assert.ok(buildable > 0 && buildable < a.width * a.height);
  });

  test("treasury refuses overspend and never becomes negative", () => {
    const treasury = new TreasurySystem(100);
    assert.equal(treasury.tryDebit(40, "road"), true);
    assert.equal(treasury.balance, 60);
    assert.equal(treasury.tryDebit(61, "too much"), false);
    assert.equal(treasury.balance, 60);
    treasury.credit(15, "tax");
    assert.equal(treasury.balance, 75);
    assert.ok(treasury.transactions.length === 2);
  });

  test("simulation clock advances deterministically and supports explicit speed modes", () => {
    const clock = new SimulationClock();
    clock.setSpeed(4);
    clock.step(7);
    assert.equal(clock.tick, 7);
    assert.equal(clock.speed, 4);
    clock.setSpeed(0);
    clock.step(3);
    assert.equal(clock.tick, 10);
  });
});

describe("kernel-command-event", () => {
  function context(
    bus: CommandBus,
    events = new DomainEventJournal(),
    tick = 1,
  ): KernelStepContext {
    return {
      tick,
      commands: bus,
      events,
      random: new RandomStreamRegistry(1),
      snapshots: new SnapshotRegistry(),
    };
  }

  test("command sequences are monotonic and FIFO across command types", () => {
    const bus = new CommandBus();
    const seen: number[] = [];
    bus.registerHandler("a", (command) => seen.push(command.sequence));
    bus.registerHandler("b", (command) => seen.push(command.sequence));
    assert.equal(bus.enqueue({ type: "b", payload: { value: 1 } }, 1), 1);
    assert.equal(bus.enqueue({ type: "a", payload: { value: 2 } }, 1), 2);
    assert.equal(bus.enqueue({ type: "b", payload: { value: 3 } }, 1), 3);
    const dispatched = bus.dispatchReady(1, context(bus));
    assert.deepEqual(seen, [1, 2, 3]);
    assert.deepEqual(
      dispatched.map((item) => item.sequence),
      [1, 2, 3],
    );
    assert.equal(bus.getNextSequence(), 4);
  });

  test("queued command payload is deeply isolated from later external mutation", () => {
    const bus = new CommandBus();
    const payload = { nested: { value: 1 }, rows: [{ count: 2 }] };
    bus.enqueue({ type: "x", payload }, 1);
    payload.nested.value = 7;
    payload.rows[0]!.count = 9;
    const queued = bus.pending()[0]!;
    assert.deepEqual(queued.command.payload, {
      nested: { value: 1 },
      rows: [{ count: 2 }],
    });
    assert.equal(Object.isFrozen(queued.command.payload), true);
  });

  test("future-tick commands remain pending until eligible", () => {
    const bus = new CommandBus();
    const seen: number[] = [];
    bus.registerHandler("future", (command) => seen.push(command.sequence));
    bus.enqueue({ type: "future", payload: {} }, 5);
    bus.enqueue({ type: "future", payload: {} }, 2);
    assert.deepEqual(bus.dispatchReady(1, context(bus, undefined, 1)), []);
    assert.deepEqual(
      bus.pending().map((item) => item.sequence),
      [1, 2],
    );
    bus.dispatchReady(2, context(bus, undefined, 2));
    assert.deepEqual(seen, [2]);
    assert.deepEqual(
      bus.pending().map((item) => item.sequence),
      [1],
    );
    bus.dispatchReady(5, context(bus, undefined, 5));
    assert.deepEqual(seen, [2, 1]);
    assert.deepEqual(bus.pending(), []);
  });

  test("commands enqueued during dispatch wait for the next drain", () => {
    const bus = new CommandBus();
    const seen: number[] = [];
    bus.registerHandler("root", (command) => {
      seen.push(command.sequence);
      bus.enqueue({ type: "child", payload: {} }, command.enqueuedTick);
    });
    bus.registerHandler("child", (command) => seen.push(command.sequence));
    bus.enqueue({ type: "root", payload: {} }, 1);
    bus.dispatchReady(1, context(bus));
    assert.deepEqual(seen, [1]);
    assert.deepEqual(
      bus.pending().map((item) => item.sequence),
      [2],
    );
    bus.dispatchReady(1, context(bus));
    assert.deepEqual(seen, [1, 2]);
  });

  test("duplicate command handlers are rejected", () => {
    const bus = new CommandBus();
    bus.registerHandler("BuildRoad", () => {});
    assert.throws(
      () => bus.registerHandler("BuildRoad", () => {}),
      /duplicate command handler: BuildRoad/,
    );
    assert.throws(
      () => bus.registerHandler("", () => {}),
      /command type must not be empty/,
    );
  });

  test("handler exceptions abort the drain and restore undispatched ready commands", () => {
    const bus = new CommandBus();
    const seen: number[] = [];
    bus.registerHandler("ok", (command) => seen.push(command.sequence));
    bus.registerHandler("explode", (command) => {
      seen.push(command.sequence);
      throw new Error("boom");
    });
    bus.enqueue({ type: "ok", payload: {} }, 1);
    bus.enqueue({ type: "explode", payload: {} }, 1);
    bus.enqueue({ type: "ok", payload: {} }, 1);
    assert.throws(() => bus.dispatchReady(1, context(bus)), /boom/);
    assert.deepEqual(seen, [1, 2]);
    assert.deepEqual(
      bus.pending().map((item) => item.sequence),
      [3],
    );
  });

  test("missing handler fails without silently dropping later ready commands", () => {
    const bus = new CommandBus();
    const seen: number[] = [];
    bus.registerHandler("ok", (command) => seen.push(command.sequence));
    bus.enqueue({ type: "missing", payload: {} }, 1);
    bus.enqueue({ type: "ok", payload: {} }, 1);
    assert.throws(
      () => bus.dispatchReady(1, context(bus)),
      /no command handler: missing/,
    );
    assert.deepEqual(seen, []);
    assert.deepEqual(
      bus.pending().map((item) => item.sequence),
      [2],
    );
  });

  test("command enqueue and dispatch reject invalid ticks and empty types", () => {
    const bus = new CommandBus();
    assert.throws(
      () => bus.enqueue({ type: "", payload: {} }, 0),
      /command type must not be empty/,
    );
    assert.throws(
      () => bus.enqueue({ type: "x", payload: {} }, -1),
      /command tick must be a non-negative integer/,
    );
    assert.throws(
      () => bus.enqueue({ type: "x", payload: {} }, 1.5),
      /command tick must be a non-negative integer/,
    );
    assert.throws(
      () => bus.dispatchReady(-1, context(bus)),
      /command tick must be a non-negative integer/,
    );
  });

  test("domain events preserve monotonic sequence and stable append order", () => {
    const journal = new DomainEventJournal();
    const first = journal.append(3, {
      type: "FirmOpened",
      source: "economy",
      payload: { id: "a" },
    });
    const second = journal.append(3, {
      type: "FirmClosed",
      source: "economy",
      payload: { id: "b" },
    });
    assert.equal(first.sequence, 1);
    assert.equal(second.sequence, 2);
    assert.deepEqual(
      journal.list().map((event) => event.type),
      ["FirmOpened", "FirmClosed"],
    );
    assert.equal(journal.getNextSequence(), 3);
  });

  test("event since filtering and diagnostic clear do not rewind sequence", () => {
    const journal = new DomainEventJournal();
    journal.append(1, { type: "a", source: "test", payload: {} });
    journal.append(2, { type: "b", source: "test", payload: {} });
    journal.append(3, { type: "c", source: "test", payload: {} });
    assert.deepEqual(
      journal.since(1).map((event) => event.sequence),
      [2, 3],
    );
    journal.clearDiagnosticHistory();
    assert.deepEqual(journal.list(), []);
    assert.equal(journal.getNextSequence(), 4);
    assert.equal(
      journal.append(4, { type: "d", source: "test", payload: {} }).sequence,
      4,
    );
  });

  test("event payload is deeply isolated from later external mutation", () => {
    const journal = new DomainEventJournal();
    const payload = { nested: { value: 1 }, rows: [{ count: 2 }] };
    const event = journal.append(5, { type: "x", source: "test", payload });
    payload.nested.value = 2;
    payload.rows[0]!.count = 9;
    assert.deepEqual(event.payload, {
      nested: { value: 1 },
      rows: [{ count: 2 }],
    });
    assert.equal(Object.isFrozen(event.payload), true);
  });

  test("domain event journal validates event identity and tick", () => {
    const journal = new DomainEventJournal();
    assert.throws(
      () => journal.append(-1, { type: "x", source: "test", payload: {} }),
      /event tick must be a non-negative integer/,
    );
    assert.throws(
      () => journal.append(1.5, { type: "x", source: "test", payload: {} }),
      /event tick must be a non-negative integer/,
    );
    assert.throws(
      () => journal.append(1, { type: "", source: "test", payload: {} }),
      /event type must not be empty/,
    );
    assert.throws(
      () => journal.append(1, { type: "x", source: "", payload: {} }),
      /event source must not be empty/,
    );
  });
});

describe("kernel-core-integration", () => {
  test("SimulationCore exposes the Phase 0A compatibility system plus the live Urban Fabric systems", () => {
    const core = new SimulationCore({ width: 12, height: 8, seed: 41 });
    assert.ok(core.kernel instanceof SimulationKernel);
    assert.equal(core.kernel.clock, core.clock);
    assert.deepEqual(
      core.kernel.scheduler.listSystems().map((system) => system.id),
      [
        "legacy-v7-city",
        "urban-fabric.lifecycle",
        "urban-fabric.market",
        "urban-fabric.renovation",
      ],
    );
  });

  test("SimulationCore step delegates clock advancement to its kernel", () => {
    const core = new SimulationCore({ width: 12, height: 8, seed: 42 });
    let clockSteps = 0;
    const originalStep = core.clock.step.bind(core.clock);
    core.clock.step = (ticks = 1): void => {
      clockSteps += ticks;
      originalStep(ticks);
    };
    core.step(7);
    assert.equal(core.clock.tick, 7);
    assert.equal(clockSteps, 7);
    assert.equal(core.kernel.diagnosticSnapshot().tick, 7);
  });

  test("Save V7 excludes all Phase 0A kernel diagnostic infrastructure", () => {
    const core = new SimulationCore({ width: 12, height: 8, seed: 43 });
    core.kernel.random.stream("diagnostic").next();
    core.kernel.events.append(0, {
      type: "Diagnostic",
      source: "test",
      payload: { value: 1 },
    });
    const save = serializeCoreV7(core) as unknown as Record<string, unknown>;
    for (const key of [
      "kernel",
      "commands",
      "events",
      "randomStreams",
      "invariants",
      "snapshots",
    ]) {
      assert.equal(
        Object.hasOwn(save, key),
        false,
        `Save V7 unexpectedly contains ${key}`,
      );
    }
  });

  test("hydrated V7 core receives a fresh diagnostic kernel around the restored shared clock", () => {
    const original = new SimulationCore({ width: 12, height: 8, seed: 44 });
    original.step(75);
    const save = serializeCoreV7(original);
    const hydrated = hydrateCoreV7(save);
    assert.equal(hydrated.clock.tick, 75);
    assert.equal(hydrated.kernel.clock, hydrated.clock);
    assert.equal(hydrated.kernel.diagnosticSnapshot().tick, 75);
    assert.equal(hydrated.kernel.events.list().length, 0);
    assert.deepEqual(hydrated.kernel.random.listNames(), []);
    original.step(25);
    hydrated.step(25);
    assert.deepEqual(serializeCoreV7(hydrated), serializeCoreV7(original));
  });
});

describe("kernel-random-invariant-snapshot", () => {
  const context = (tick: number): KernelStepContext => ({
    tick,
    commands: new CommandBus(),
    events: new DomainEventJournal(),
    random: new RandomStreamRegistry(1),
    snapshots: new SnapshotRegistry(),
  });

  test("named random streams are deterministic and isolated", () => {
    const a = new RandomStreamRegistry(42);
    const b = new RandomStreamRegistry(42);
    assert.equal(a.stream("traffic").next(), b.stream("traffic").next());
    assert.equal(
      a.stream("demographics").next(),
      b.stream("demographics").next(),
    );
    const demographicBefore = a.stream("demographics").getState();
    for (let i = 0; i < 100; i++) a.stream("traffic").next();
    assert.equal(a.stream("demographics").getState(), demographicBefore);
  });

  test("different names derive independent deterministic sequences", () => {
    const registry = new RandomStreamRegistry(99);
    const traffic = Array.from({ length: 4 }, () =>
      registry.stream("traffic").next(),
    );
    const housing = Array.from({ length: 4 }, () =>
      registry.stream("housing").next(),
    );
    assert.notDeepEqual(traffic, housing);
    const repeat = new RandomStreamRegistry(99);
    assert.deepEqual(
      traffic,
      Array.from({ length: 4 }, () => repeat.stream("traffic").next()),
    );
    assert.deepEqual(
      housing,
      Array.from({ length: 4 }, () => repeat.stream("housing").next()),
    );
  });

  test("random stream snapshot and restore reproduce continuation exactly", () => {
    const registry = new RandomStreamRegistry(7);
    registry.stream("traffic").next();
    registry.stream("housing").next();
    const snapshot = registry.snapshot();
    const expectedTraffic = registry.stream("traffic").next();
    const expectedHousing = registry.stream("housing").next();
    registry.stream("traffic").next();
    registry.restore(snapshot);
    assert.equal(registry.stream("traffic").next(), expectedTraffic);
    assert.equal(registry.stream("housing").next(), expectedHousing);
  });

  test("random stream listing and snapshot keys use ordinal deterministic order", () => {
    const registry = new RandomStreamRegistry(11);
    registry.stream("zeta");
    registry.stream("alpha");
    registry.stream("Beta");
    assert.deepEqual(registry.listNames(), ["Beta", "alpha", "zeta"]);
    assert.deepEqual(Object.keys(registry.snapshot()), [
      "Beta",
      "alpha",
      "zeta",
    ]);
    assert.throws(
      () => registry.stream("   "),
      /random stream name must not be empty/,
    );
  });

  test("invariant runner honors cadence and deterministic registration order", () => {
    const runner = new InvariantRunner();
    const seen: string[] = [];
    runner.register({
      id: "zeta",
      cadence: { every: 2, offset: 0 },
      check: ({ tick }) => seen.push(`z:${tick}`),
    });
    runner.register({
      id: "alpha",
      cadence: { every: 1 },
      check: ({ tick }) => seen.push(`a:${tick}`),
    });
    runner.runDue(1, context(1));
    runner.runDue(2, context(2));
    assert.deepEqual(seen, ["a:1", "a:2", "z:2"]);
    assert.deepEqual(
      runner.list().map((item) => item.id),
      ["alpha", "zeta"],
    );
  });

  test("invariant runner rejects duplicates and invalid cadence", () => {
    const runner = new InvariantRunner();
    runner.register({ id: "x", cadence: { every: 1 }, check: () => {} });
    assert.throws(
      () =>
        runner.register({ id: "x", cadence: { every: 1 }, check: () => {} }),
      /duplicate invariant: x/,
    );
    assert.throws(
      () => runner.register({ id: "", cadence: { every: 1 }, check: () => {} }),
      /invariant id must not be empty/,
    );
    assert.throws(
      () =>
        runner.register({ id: "bad", cadence: { every: 0 }, check: () => {} }),
      /invalid cadence/,
    );
  });

  test("invariant failure includes invariant id tick and original detail", () => {
    const runner = new InvariantRunner();
    runner.register({
      id: "population-conservation",
      cadence: { every: 1 },
      check: () => {
        throw new Error("population mismatch");
      },
    });
    assert.throws(
      () => runner.runDue(10, context(10)),
      /invariant failed \[population-conservation\] at tick 10: population mismatch/,
    );
  });

  test("snapshot registry rejects duplicate ids and captures in ordinal id order", () => {
    const snapshots = new SnapshotRegistry();
    snapshots.register("zeta", () => ({ value: 3 }));
    snapshots.register("alpha", () => ({ value: 1 }));
    snapshots.register("Beta", () => ({ value: 2 }));
    assert.deepEqual(snapshots.listIds(), ["Beta", "alpha", "zeta"]);
    assert.deepEqual(Object.keys(snapshots.captureAll()), [
      "Beta",
      "alpha",
      "zeta",
    ]);
    assert.deepEqual(snapshots.capture("alpha"), { value: 1 });
    assert.throws(
      () => snapshots.register("alpha", () => ({})),
      /duplicate snapshot provider: alpha/,
    );
    assert.throws(
      () => snapshots.register("", () => ({})),
      /snapshot provider id must not be empty/,
    );
    assert.throws(
      () => snapshots.capture("missing"),
      /unknown snapshot provider: missing/,
    );
  });

  test("snapshot capture returns isolated diagnostic values", () => {
    const snapshots = new SnapshotRegistry();
    const source = { nested: { value: 1 } };
    snapshots.register("state", () => source);
    const captured = snapshots.capture("state") as {
      nested: { value: number };
    };
    captured.nested.value = 8;
    assert.equal(source.nested.value, 1);
  });
});

describe("kernel-scheduler", () => {
  const noop = (): void => {};

  function system(
    id: string,
    options: Partial<KernelSystemDefinition> = {},
  ): KernelSystemDefinition {
    return {
      id,
      reads: [],
      writes: [],
      cadence: { every: 1 },
      execute: noop,
      ...options,
    };
  }

  test("scheduler order is independent of registration order", () => {
    const a = new SystemScheduler();
    a.register(system("zeta"));
    a.register(system("alpha"));
    const b = new SystemScheduler();
    b.register(system("alpha"));
    b.register(system("zeta"));
    assert.deepEqual(
      a.compile().map((item) => item.id),
      ["alpha", "zeta"],
    );
    assert.deepEqual(
      b.compile().map((item) => item.id),
      ["alpha", "zeta"],
    );
  });

  test("order then ordinal id deterministically break ties for independent systems", () => {
    const scheduler = new SystemScheduler();
    scheduler.register(system("beta", { order: 5 }));
    scheduler.register(system("gamma", { order: -1 }));
    scheduler.register(system("alpha", { order: 5 }));
    assert.deepEqual(
      scheduler.compile().map((item) => item.id),
      ["gamma", "alpha", "beta"],
    );
  });

  test("after and before dependencies constrain topological order", () => {
    const scheduler = new SystemScheduler();
    scheduler.register(system("analytics", { after: ["traffic"] }));
    scheduler.register(system("traffic"));
    scheduler.register(system("commands", { before: ["traffic"] }));
    assert.deepEqual(
      scheduler.compile().map((item) => item.id),
      ["commands", "traffic", "analytics"],
    );
  });

  test("dueSystems honors cadence and offset", () => {
    const scheduler = new SystemScheduler();
    scheduler.register(system("every-tick"));
    scheduler.register(system("even", { cadence: { every: 2, offset: 0 } }));
    scheduler.register(system("odd", { cadence: { every: 2, offset: 1 } }));
    scheduler.register(
      system("five-offset-two", { cadence: { every: 5, offset: 2 } }),
    );
    assert.deepEqual(
      scheduler.dueSystems(1).map((item) => item.id),
      ["every-tick", "odd"],
    );
    assert.deepEqual(
      scheduler.dueSystems(2).map((item) => item.id),
      ["even", "every-tick", "five-offset-two"],
    );
    assert.deepEqual(
      scheduler.dueSystems(7).map((item) => item.id),
      ["every-tick", "five-offset-two", "odd"],
    );
  });

  test("registration rejects invalid ids cadence domains and self dependencies", () => {
    const scheduler = new SystemScheduler();
    assert.throws(
      () => scheduler.register(system("")),
      /kernel system id must not be empty/,
    );
    assert.throws(
      () => scheduler.register(system("bad-every", { cadence: { every: 0 } })),
      /invalid cadence/,
    );
    assert.throws(
      () =>
        scheduler.register(
          system("bad-offset", { cadence: { every: 2, offset: 2 } }),
        ),
      /invalid cadence/,
    );
    assert.throws(
      () =>
        scheduler.register(
          system("dup-read", { reads: ["traffic", "traffic"] }),
        ),
      /duplicate read domain/,
    );
    assert.throws(
      () =>
        scheduler.register(
          system("dup-write", { writes: ["traffic", "traffic"] }),
        ),
      /duplicate write domain/,
    );
    assert.throws(
      () =>
        scheduler.register(
          system("read-write", { reads: ["traffic"], writes: ["traffic"] }),
        ),
      /domain declared as read and write/,
    );
    assert.throws(
      () => scheduler.register(system("self-after", { after: ["self-after"] })),
      /self dependency/,
    );
    assert.throws(
      () =>
        scheduler.register(system("self-before", { before: ["self-before"] })),
      /self dependency/,
    );
  });

  test("registration rejects duplicate system ids", () => {
    const scheduler = new SystemScheduler();
    scheduler.register(system("traffic"));
    assert.throws(
      () => scheduler.register(system("traffic")),
      /duplicate kernel system: traffic/,
    );
  });

  test("compile rejects unknown dependencies before execution", () => {
    const scheduler = new SystemScheduler();
    scheduler.register(system("traffic", { after: ["roads"] }));
    assert.throws(
      () => scheduler.compile(),
      /unknown kernel dependency: roads -> traffic/,
    );
  });

  test("compile rejects dependency cycles and names participants", () => {
    const scheduler = new SystemScheduler();
    scheduler.register(system("a", { after: ["c"] }));
    scheduler.register(system("b", { after: ["a"] }));
    scheduler.register(system("c", { after: ["b"] }));
    assert.throws(
      () => scheduler.compile(),
      /kernel dependency cycle:.*a.*b.*c/,
    );
  });

  test("overlapping same-domain writers require an explicit dependency path", () => {
    const scheduler = new SystemScheduler();
    scheduler.register(system("traffic-flow", { writes: ["traffic"] }));
    scheduler.register(system("road-closure", { writes: ["traffic"] }));
    assert.throws(
      () => scheduler.compile(),
      /ambiguous write conflict on domain traffic: road-closure, traffic-flow|ambiguous write conflict on domain traffic: traffic-flow, road-closure/,
    );
  });

  test("explicit dependency path permits overlapping same-domain writers", () => {
    const scheduler = new SystemScheduler();
    scheduler.register(system("base", { writes: ["traffic"] }));
    scheduler.register(system("middle", { after: ["base"] }));
    scheduler.register(
      system("closure", { writes: ["traffic"], after: ["middle"] }),
    );
    assert.deepEqual(
      scheduler.compile().map((item) => item.id),
      ["base", "middle", "closure"],
    );
  });

  test("mathematically non-overlapping writers do not conflict", () => {
    const scheduler = new SystemScheduler();
    scheduler.register(
      system("even", { writes: ["market"], cadence: { every: 2, offset: 0 } }),
    );
    scheduler.register(
      system("odd", { writes: ["market"], cadence: { every: 2, offset: 1 } }),
    );
    assert.deepEqual(
      scheduler.compile().map((item) => item.id),
      ["even", "odd"],
    );
  });

  test("listSystems returns deterministic copies without depending on registration order", () => {
    const scheduler = new SystemScheduler();
    scheduler.register(system("z"));
    scheduler.register(system("a"));
    assert.deepEqual(
      scheduler.listSystems().map((item) => item.id),
      ["a", "z"],
    );
  });
});

describe("kernel-simulation", () => {
  function flatTerrain(width = 40, height = 24): TerrainGrid {
    const cells: TerrainCell[] = Array.from({ length: width * height }, () => ({
      elevation: 0.5,
      water: false,
      buildable: true,
      biome: "grass" as const,
    }));
    return new TerrainGrid(width, height, cells);
  }

  function median(values: readonly number[]): number {
    const sorted = [...values].sort((a, b) => a - b);
    return sorted[Math.floor(sorted.length / 2)]!;
  }

  function measure(operation: () => void): number {
    const start = performance.now();
    operation();
    return performance.now() - start;
  }

  function samples(operation: () => void, count = 3): number[] {
    return Array.from({ length: count }, () => measure(operation));
  }

  function timeCityTicks(ticks: number): number {
    const core = new SimulationCore({
      terrain: flatTerrain(),
      seed: 42,
      startingFunds: 5_000_000,
    });
    core.step(100);
    const start = performance.now();
    core.step(ticks);
    return performance.now() - start;
  }

  test("kernel advances shared clock and executes due systems exactly once per tick", () => {
    const clock = new SimulationClock();
    const kernel = new SimulationKernel({ clock, seed: 42 });
    const seen: number[] = [];
    kernel.registerSystem({
      id: "every-tick",
      reads: [],
      writes: ["test"],
      cadence: { every: 1 },
      execute: ({ tick }) => seen.push(tick),
    });
    kernel.step(3);
    assert.equal(clock.tick, 3);
    assert.deepEqual(seen, [1, 2, 3]);
  });

  test("kernel fixed tick order is clock then commands then systems then invariants", () => {
    const clock = new SimulationClock();
    const kernel = new SimulationKernel({ clock, seed: 7 });
    const order: string[] = [];
    kernel.commands.registerHandler("Ping", (command, context) =>
      order.push(`command:${command.sequence}:${context.tick}`),
    );
    kernel.commands.enqueue({ type: "Ping", payload: null }, 1);
    kernel.registerSystem({
      id: "system",
      reads: [],
      writes: ["test"],
      cadence: { every: 1 },
      execute: ({ tick }) => order.push(`system:${tick}`),
    });
    kernel.invariants.register({
      id: "test-order",
      cadence: { every: 1 },
      check: ({ tick }) => order.push(`invariant:${tick}`),
    });
    kernel.step(1);
    assert.deepEqual(order, ["command:1:1", "system:1", "invariant:1"]);
  });

  test("kernel validates requested tick count before any state mutation", () => {
    for (const ticks of [-1, 1.5, Number.NaN, Number.POSITIVE_INFINITY]) {
      const clock = new SimulationClock();
      const kernel = new SimulationKernel({ clock, seed: 1 });
      assert.throws(
        () => kernel.step(ticks),
        /ticks must be a non-negative integer/,
      );
      assert.equal(clock.tick, 0);
    }
    const clock = new SimulationClock();
    const kernel = new SimulationKernel({ clock, seed: 1 });
    kernel.step(0);
    assert.equal(clock.tick, 0);
  });

  test("invalid scheduler configuration fails before a tick advances", () => {
    const clock = new SimulationClock();
    const kernel = new SimulationKernel({ clock, seed: 1 });
    kernel.registerSystem({
      id: "a",
      reads: [],
      writes: ["shared"],
      cadence: { every: 1 },
      execute: () => {},
    });
    kernel.registerSystem({
      id: "b",
      reads: [],
      writes: ["shared"],
      cadence: { every: 1 },
      execute: () => {},
    });
    assert.throws(() => kernel.step(1), /ambiguous write conflict/);
    assert.equal(clock.tick, 0);
  });

  test("registering after compile invalidates and recompiles scheduler once before next tick", () => {
    const clock = new SimulationClock();
    const kernel = new SimulationKernel({ clock, seed: 1 });
    const seen: string[] = [];
    kernel.registerSystem({
      id: "a",
      reads: [],
      writes: ["a"],
      cadence: { every: 1 },
      execute: () => seen.push("a"),
    });
    kernel.compile();
    kernel.step(1);
    kernel.registerSystem({
      id: "b",
      reads: [],
      writes: ["b"],
      cadence: { every: 1 },
      execute: () => seen.push("b"),
    });
    kernel.step(1);
    assert.deepEqual(seen, ["a", "a", "b"]);
    assert.equal(clock.tick, 2);
  });

  test("kernel exposes built-in clock invariant and deterministic diagnostic snapshot", () => {
    const clock = new SimulationClock();
    const kernel = new SimulationKernel({ clock, seed: 9 });
    kernel.registerSystem({
      id: "zeta",
      reads: [],
      writes: ["z"],
      cadence: { every: 1 },
      execute: () => {},
    });
    kernel.registerSystem({
      id: "alpha",
      reads: [],
      writes: ["a"],
      cadence: { every: 2 },
      execute: () => {},
    });
    kernel.random.stream("traffic").next();
    kernel.events.append(0, {
      type: "Diagnostic",
      source: "test",
      payload: { ok: true },
    });
    kernel.commands.registerHandler("Future", () => {});
    kernel.commands.enqueue({ type: "Future", payload: null }, 5);
    const snapshot = kernel.diagnosticSnapshot();
    assert.deepEqual(snapshot.systems, ["alpha", "zeta"]);
    assert.equal(snapshot.tick, 0);
    assert.equal(snapshot.pendingCommands, 1);
    assert.equal(snapshot.nextCommandSequence, 2);
    assert.equal(snapshot.retainedEvents, 1);
    assert.equal(snapshot.nextEventSequence, 2);
    assert.deepEqual(
      Object.keys(snapshot.randomStreams as Record<string, number>),
      ["traffic"],
    );
    assert.ok(
      kernel.invariants.list().some((item) => item.id === "kernel-clock-valid"),
    );
    assert.deepEqual(kernel.snapshots.capture("kernel"), snapshot);
  });

  test("system exceptions roll back the current tick and prevent later systems", () => {
    const clock = new SimulationClock();
    const kernel = new SimulationKernel({ clock, seed: 1 });
    const seen: string[] = [];
    kernel.registerSystem({
      id: "a-fail",
      reads: [],
      writes: ["a"],
      cadence: { every: 1 },
      execute: () => {
        seen.push("fail");
        throw new Error("system boom");
      },
    });
    kernel.registerSystem({
      id: "z-later",
      reads: [],
      writes: ["z"],
      cadence: { every: 1 },
      execute: () => seen.push("later"),
    });
    assert.throws(() => kernel.step(1), /system boom/);
    assert.equal(clock.tick, 0);
    assert.deepEqual(seen, ["fail"]);
  });

  test("Phase 0A compatibility stepping remains finite across repeated deterministic headless runs", () => {
    const values = [
      timeCityTicks(1_000),
      timeCityTicks(1_000),
      timeCityTicks(1_000),
    ];
    assert.ok(values.every((value) => Number.isFinite(value) && value >= 0));
    console.log(
      "PHASE0A_KERNEL_CITY_BENCHMARK",
      JSON.stringify({
        ticks: 1_000,
        samplesMs: values.map((value) => Number(value.toFixed(2))),
        medianMs: Number(median(values).toFixed(2)),
      }),
    );
  });

  test("Phase 0A profiles per-tick kernel collection overhead without changing behavior", () => {
    const iterations = 100_000;
    const rawClock = samples(() => {
      const clock = new SimulationClock();
      for (let i = 0; i < iterations; i++) clock.step(1);
    });

    const emptyKernel = samples(() => {
      const kernel = new SimulationKernel({
        clock: new SimulationClock(),
        seed: 1,
      });
      kernel.step(iterations);
    });

    const oneSystemKernel = samples(() => {
      const kernel = new SimulationKernel({
        clock: new SimulationClock(),
        seed: 1,
      });
      kernel.registerSystem({
        id: "noop",
        reads: [],
        writes: ["noop"],
        cadence: { every: 1 },
        execute: () => {},
      });
      kernel.step(iterations);
    });

    const bus = new CommandBus();
    const events = new DomainEventJournal();
    const random = new RandomStreamRegistry(1);
    const snapshots = new SnapshotRegistry();
    const context: KernelStepContext = {
      tick: 0,
      commands: bus,
      events,
      random,
      snapshots,
    };
    const emptyCommandBus = samples(() => {
      for (let i = 0; i < iterations; i++) bus.dispatchReady(i, context);
    });

    const scheduler = new SystemScheduler();
    scheduler.register({
      id: "noop",
      reads: [],
      writes: ["noop"],
      cadence: { every: 1 },
      execute: () => {},
    });
    scheduler.compile();
    const dueSystems = samples(() => {
      for (let i = 1; i <= iterations; i++) scheduler.dueSystems(i);
    });

    const invariantRunner = new InvariantRunner();
    invariantRunner.register({
      id: "noop",
      cadence: { every: 1 },
      check: () => {},
    });
    const invariants = samples(() => {
      for (let i = 1; i <= iterations; i++) invariantRunner.runDue(i, context);
    });

    const result = {
      iterations,
      rawClockMedianMs: Number(median(rawClock).toFixed(2)),
      emptyKernelMedianMs: Number(median(emptyKernel).toFixed(2)),
      oneSystemKernelMedianMs: Number(median(oneSystemKernel).toFixed(2)),
      emptyCommandBusMedianMs: Number(median(emptyCommandBus).toFixed(2)),
      dueSystemsMedianMs: Number(median(dueSystems).toFixed(2)),
      invariantRunnerMedianMs: Number(median(invariants).toFixed(2)),
    };
    assert.ok(Object.values(result).every((value) => Number.isFinite(value)));
    console.log("PHASE0A_KERNEL_HOT_PATH_PROFILE", JSON.stringify(result));
  });
});
