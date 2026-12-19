import test from "node:test";
import assert from "node:assert/strict";
import { SimulationCore } from "../src/simulation/core/SimulationCore.ts";
import {
  TerrainGrid,
  type TerrainCell,
} from "../src/world/terrain/TerrainGrid.ts";

function flat(width = 40, height = 24) {
  const cells: TerrainCell[] = Array.from({ length: width * height }, () => ({
    elevation: 0.5,
    water: false,
    buildable: true,
    biome: "grass" as const,
  }));
  return new TerrainGrid(width, height, cells);
}
export function buildBoundaryConnectedMixedUseCity(): SimulationCore {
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

// ---- 6R Economy 2.0: sectors, firm accounts and the economic ledger.
import {
  ECONOMY_CADENCE,
  FIRM_ACCOUNT_RULES,
  SECTORS,
  SECTOR_IDS,
  type Occupation,
  type SkillTier,
} from "../src/data/economy.ts";
import {
  EconomyScheduler,
  EntrepreneurshipSystem,
  FirmAccountsSystem,
  sectorCandidates,
  sectorForFirm,
  validateEconomyAccounts,
  type EconomyAccountsConsistencyInput,
  type StatementLine,
} from "../src/simulation/economy/EconomyScheduler.ts";
import { TransportationGraph } from "../src/simulation/traffic/TransportationGraph.ts";
import { PathfindingSystem } from "../src/simulation/traffic/PathfindingSystem.ts";
import type { Firm } from "../src/simulation/economy/FirmSystem.ts";
import type { FirmCycleFinancials } from "../src/simulation/economy/BusinessLifecycleSystem.ts";
import { LegacySimulationCore } from "../src/simulation/core/LegacySimulationCore.ts";
import {
  hydrateCore,
  hydrateCoreV7,
  serializeCore,
  serializeCoreV12,
  serializeCoreV7,
} from "../src/save/save.ts";
{
  const firm6R = (p: Partial<Firm> = {}): Firm =>
    ({
      id: "firm:1",
      buildingId: "b1",
      zone: "commercial",
      archetype: "retail_local",
      status: "operating",
      jobCapacity: 8,
      filledJobs: 8,
      vacancies: 0,
      productivity: 1,
      cashHealth: 0.7,
      consecutiveLossCycles: 0,
      consecutiveRecoveryCycles: 0,
      formationTick: 0,
      lastOperatingMargin: 0,
      ...p,
    }) as Firm;
  const cycle = (
    p: Partial<FirmCycleFinancials> = {},
  ): FirmCycleFinancials => ({
    revenue: 0,
    inputCost: 0,
    wageCost: 14,
    utilityCost: 3,
    taxCost: 0,
    logisticsCost: 1,
    shortagePenalty: 0,
    operatingMargin: 0,
    ...p,
  });
  const context = { taxRate: 0.1, productionCycles: 5, inventoryValue: 0 };

  test("6R.1 sector catalog covers all 16 sectors with balanced recipes and a home for every V7 firm", () => {
    assert.equal(SECTOR_IDS.length, 16);
    for (const id of SECTOR_IDS) {
      const sector = SECTORS[id];
      assert.ok(
        Math.abs(sector.recipe.reduce((s, input) => s + input.share, 0) - 1) <
          1e-9,
        `${id} recipe shares sum to 1`,
      );
      assert.ok(
        Math.abs(
          sector.skills.low + sector.skills.mid + sector.skills.high - 1,
        ) < 1e-9,
        `${id} skill mix sums to 1`,
      );
      assert.equal(
        sector.archetypes.length > 0,
        sector.operatesAs === "firm",
        `${id} runs on V7 goods flows exactly when it operates as firms`,
      );
    }
    for (const archetype of [
      "retail_local",
      "wholesale_logistics",
      "light_manufacturing",
      "assembly_manufacturing",
    ] as const) {
      assert.ok(sectorCandidates(archetype).length > 0);
      for (let i = 0; i < 40; i++) {
        const sector = sectorForFirm(`firm:${i}`, archetype);
        assert.ok(SECTORS[sector].archetypes.includes(archetype));
        assert.equal(
          sectorForFirm(`firm:${i}`, archetype),
          sector,
          "mapping is stable",
        );
      }
    }
    assert.deepEqual(
      new Set(
        Array.from({ length: 40 }, (_, i) =>
          sectorForFirm(`firm:${i}`, "assembly_manufacturing"),
        ),
      ),
      new Set(["steel_metals", "machinery", "automotive"]),
    );
  });

  test("6R.3 firm accounts post double-entry transfers that conserve money and repay debt from profit", () => {
    const accounts = new FirmAccountsSystem();
    const firm = firm6R();
    accounts.open(firm);
    assert.equal(accounts.view(firm)!.cash, 0);
    assert.equal(accounts.view(firm)!.debt, 0);
    accounts.settle(firm, cycle(), context);
    const losing = accounts.view(firm)!;
    assert.ok(losing.debt > 0, "losses are financed by lenders");
    assert.equal(losing.cash, 0);
    assert.ok(losing.lastCycle.profit < 0);
    assert.equal(accounts.ledgerTotalCents(), 0);
    for (let i = 0; i < 4; i++)
      accounts.settle(firm, cycle({ revenue: 120 }), context);
    const earning = accounts.view(firm)!;
    assert.equal(earning.debt, 0, "profit repays debt");
    assert.ok(earning.cash > 0);
    assert.ok(earning.lastCycle.profit > 0);
    const ledger = accounts.ledger();
    assert.equal(accounts.ledgerTotalCents(), 0);
    assert.ok(
      ledger.balances.households < 0,
      "retail customers are households; they paid more than they earned in wages here",
    );
    assert.ok(
      ledger.balances.municipal > 0 &&
        ledger.balances.landlords > 0 &&
        ledger.balances.utilities > 0,
    );
    assert.ok(
      Math.abs(
        ledger.flows.payroll - 5 * 14 * SECTORS[earning.sector].wageMultiplier,
      ) < 0.05,
    );
    accounts.close(firm.id);
    assert.equal(accounts.view(firm), undefined);
    assert.equal(accounts.ledgerTotalCents(), 0);
  });

  test("6R.3 a firm whose debt passes its credit limit is insolvent; closure writes the debt off and still balances", () => {
    const accounts = new FirmAccountsSystem();
    const firm = firm6R({
      archetype: "assembly_manufacturing",
      zone: "industrial",
    });
    let insolvent = false;
    let cycles = 0;
    while (!insolvent && cycles < 60) {
      insolvent = accounts.settle(
        firm,
        cycle({ wageCost: 30, inputCost: 20 }),
        context,
      ).insolvent;
      cycles++;
    }
    assert.ok(
      insolvent && cycles > 1,
      "insolvency takes several losing cycles",
    );
    const view = accounts.view(firm)!;
    assert.ok(view.debt > view.creditLimit);
    assert.equal(FIRM_ACCOUNT_RULES.creditLimitPayrollCycles > 0, true);
    // Inventory on hand secures working-capital debt, so a stocked firm survives the same losses.
    const stocked = new FirmAccountsSystem();
    for (let i = 0; i < cycles; i++)
      assert.equal(
        stocked.settle(firm, cycle({ wageCost: 30, inputCost: 20 }), {
          ...context,
          inventoryValue: 1e6,
        }).insolvent,
        false,
      );
    accounts.close(firm.id);
    assert.ok(accounts.ledger().writtenOff > 0);
    assert.equal(accounts.ledgerTotalCents(), 0);
  });

  test("6R.3 F3 firm accounts restore is atomic and rejects negative cash and invalid counters without committing anything", () => {
    const accounts = new FirmAccountsSystem();
    const firm = firm6R();
    accounts.settle(firm, cycle(), context);
    accounts.settle(firm, cycle({ revenue: 120 }), context);
    const genuine = accounts.snapshot();
    // The forged accounts differ from the genuine ones, so a restore that commits
    // before parsing writtenOff/insolvencies is caught by the snapshot comparison.
    const badWriteOff = structuredClone(genuine) as unknown as {
      writtenOff: number;
      accounts: { cash: number }[];
      balances: { region: number };
    };
    badWriteOff.writtenOff = -5;
    badWriteOff.accounts[0]!.cash += 100;
    badWriteOff.balances.region -= 100;
    assert.throws(() => accounts.restore(badWriteOff as never), /writtenOff/);
    assert.deepEqual(
      accounts.snapshot(),
      genuine,
      "a snapshot rejected for writtenOff commits nothing",
    );
    const badInsolvencies = structuredClone(genuine) as unknown as {
      insolvencies: number;
      accounts: { cash: number }[];
      balances: { region: number };
    };
    badInsolvencies.insolvencies = -1;
    badInsolvencies.accounts[0]!.cash += 100;
    badInsolvencies.balances.region -= 100;
    assert.throws(
      () => accounts.restore(badInsolvencies as never),
      /insolvencies/,
    );
    assert.deepEqual(
      accounts.snapshot(),
      genuine,
      "a snapshot rejected for insolvencies commits nothing",
    );
    // Negative cash, balanced by a forged named balance, is not a state settlement
    // can produce: settlement always borrows back to zero within the same cycle.
    const negativeCash = structuredClone(genuine) as unknown as {
      accounts: { cash: number }[];
      balances: { region: number };
    };
    negativeCash.accounts[0]!.cash = -500;
    negativeCash.balances.region += 500;
    assert.throws(() => accounts.restore(negativeCash as never), /cash/);
    assert.deepEqual(
      accounts.snapshot(),
      genuine,
      "negative cash is rejected atomically",
    );
    const fractional = structuredClone(genuine) as unknown as {
      accounts: { debt: number }[];
    };
    fractional.accounts[0]!.debt = 0.5;
    assert.throws(() => accounts.restore(fractional as never), /debt/);
    const duplicate = structuredClone(genuine) as unknown as {
      accounts: unknown[];
    };
    duplicate.accounts.push(structuredClone(duplicate.accounts[0]));
    assert.throws(() => accounts.restore(duplicate as never), /firm id/);
    // Forged flows, balances and statement lines with otherwise valid accounts:
    // the forged account differs, so any partial commit shows in the snapshot.
    const badFlows = structuredClone(genuine) as unknown as {
      flows: { revenue: number };
      accounts: { cash: number }[];
      balances: { region: number };
    };
    badFlows.flows.revenue = -1;
    badFlows.accounts[0]!.cash += 100;
    badFlows.balances.region -= 100;
    assert.throws(() => accounts.restore(badFlows as never), /flow revenue/);
    assert.deepEqual(
      accounts.snapshot(),
      genuine,
      "a snapshot rejected for flows commits nothing",
    );
    const badBalances = structuredClone(genuine) as unknown as {
      balances: { region: number };
      accounts: { cash: number }[];
    };
    badBalances.balances.region = 0.5;
    badBalances.accounts[0]!.cash += 100;
    assert.throws(
      () => accounts.restore(badBalances as never),
      /balance region/,
    );
    assert.deepEqual(
      accounts.snapshot(),
      genuine,
      "a snapshot rejected for balances commits nothing",
    );
    const badLastLine = structuredClone(genuine) as unknown as {
      accounts: { cash: number; last: { capex: number } }[];
      balances: { region: number };
    };
    badLastLine.accounts[0]!.last.capex = 1.5;
    badLastLine.accounts[0]!.cash += 100;
    badLastLine.balances.region -= 100;
    assert.throws(() => accounts.restore(badLastLine as never), /last\.capex/);
    assert.deepEqual(
      accounts.snapshot(),
      genuine,
      "a snapshot rejected for a statement line commits nothing",
    );
    assert.deepEqual(
      accounts.snapshot(),
      genuine,
      "every rejected restore leaves the previous state untouched",
    );
    // The genuine snapshot still restores and round-trips exactly.
    accounts.restore(structuredClone(genuine));
    assert.deepEqual(accounts.snapshot(), genuine);
    assert.equal(accounts.ledgerTotalCents(), 0);
  });

  test("6R.3 F3 firm accounts bound check is two-directional: every active firm must hold an account", () => {
    const accounts = new FirmAccountsSystem();
    const firm = firm6R();
    const other = firm6R({ id: "firm:2", buildingId: "b2" });
    accounts.open(firm);
    assert.doesNotThrow(() => accounts.assertBoundTo([firm]));
    assert.throws(
      () => accounts.assertBoundTo([firm, other]),
      /has no firm account/,
      "an active firm with no account cannot erase its history silently",
    );
    accounts.open(other);
    assert.throws(() => accounts.assertBoundTo([firm]), /no active firm/);
    assert.throws(
      () => accounts.assertBoundTo([firm, { ...other, status: "closed" }]),
      /no active firm/,
    );
    assert.doesNotThrow(() => accounts.assertBoundTo([firm, other]));
  });

  test("6R.3 F3 restoring firms without an accounts policy never trips the account binding", () => {
    // Only operating/distressed firms need accounts: an empty ledger binds cleanly
    // to a city whose firms are all forming or closed.
    const accounts = new FirmAccountsSystem();
    assert.doesNotThrow(() =>
      accounts.assertBoundTo([
        firm6R({ status: "forming" }),
        firm6R({ id: "firm:2", buildingId: "b2", status: "closed" }),
      ]),
    );
    assert.doesNotThrow(() => accounts.assertBoundTo([]));
    // The frozen V7 oracle restores operating firms with no accounts policy
    // installed at all: its scheduler ticks (settlement skipped, closures wound
    // up against a null policy) without ever consulting the binding — the binding
    // is only asserted by the V13+ live hydrate, after restore/reconcile.
    const legacyCity = new LegacySimulationCore({
      terrain: flat(),
      startingFunds: 1_000_000,
      seed: 77,
    });
    legacyCity.buildRoad(
      Array.from({ length: 40 }, (_, x) => ({ x, y: 12 })),
      "collector",
    );
    for (let x = 4; x <= 12; x++)
      legacyCity.paintZone([{ x, y: 11 }], "residential");
    for (let x = 22; x <= 27; x++)
      legacyCity.paintZone([{ x, y: 11 }], "commercial");
    for (let x = 28; x <= 34; x++)
      legacyCity.paintZone([{ x, y: 11 }], "industrial");
    for (const [x, y] of [
      [6, 13],
      [10, 13],
      [14, 13],
    ] as const)
      legacyCity.placeUtility("power", x, y);
    for (const [x, y] of [
      [18, 13],
      [22, 13],
      [26, 13],
    ] as const)
      legacyCity.placeUtility("water", x, y);
    for (const [x, y] of [
      [30, 13],
      [33, 13],
      [36, 13],
    ] as const)
      legacyCity.placeUtility("landfill", x, y);
    legacyCity.step(1200);
    assert.ok(
      legacyCity.economyDomain.firms
        .list()
        .some((f) => f.status === "operating" || f.status === "distressed"),
      "the oracle city has operating firms",
    );
    assert.equal(
      (legacyCity as unknown as Record<string, unknown>).firmAccounts,
      undefined,
      "the V7 oracle installs no firm accounts",
    );
    // Its V7 save hydrates through the direct V7 hydrator into a live core with
    // an empty accounts system; firms are restored, stepping opens accounts
    // lazily at settlement, and the binding holds afterwards without ever
    // having been consulted during the load. (This is the direct-hydrator path:
    // accounts.length === 0 here is correct, not a reconcile miss.)
    const migrated = hydrateCoreV7(
      structuredClone(serializeCoreV7(legacyCity as unknown as SimulationCore)),
    );
    assert.ok(
      migrated.economyDomain.firms
        .list()
        .some((f) => f.status === "operating" || f.status === "distressed"),
      "firms restored across the V7 load",
    );
    assert.equal(
      migrated.firmAccounts.snapshot().accounts.length,
      0,
      "no accounts before the first settlement on the direct V7 hydrator path",
    );
    assert.doesNotThrow(() => migrated.step(600));
    assert.doesNotThrow(() =>
      migrated.firmAccounts.assertBoundTo(migrated.economyDomain.firms.list()),
    );
    // The same V7 save through the full current chain instead passes the V13
    // migration (hydrateCoreV13 in saveV9.ts), whose reconcile opens a
    // zero-balance account for every operating/distressed firm at load.
    const chained = hydrateCore(
      structuredClone(serializeCoreV7(legacyCity as unknown as SimulationCore)),
    );
    const chainedActive = chained.economyDomain.firms
      .list()
      .filter((f) => f.status === "operating" || f.status === "distressed");
    assert.ok(
      chainedActive.length > 0,
      "firms restored across the full-chain V7 load",
    );
    assert.equal(
      chained.firmAccounts.snapshot().accounts.length,
      chainedActive.length,
      "full-chain load reconciles accounts at load; the direct V7 hydrator above does not",
    );
    assert.doesNotThrow(() =>
      chained.firmAccounts.assertBoundTo(chained.economyDomain.firms.list()),
    );
    // A genuine early-city current-version load with no firms and no accounts hydrates strictly.
    const early = buildBoundaryConnectedMixedUseCity();
    early.step(200);
    const restored = hydrateCore(structuredClone(serializeCore(early)));
    assert.equal(restored.firmAccounts.snapshot().accounts.length, 0);
    assert.doesNotThrow(() =>
      restored.firmAccounts.assertBoundTo(restored.economyDomain.firms.list()),
    );
  });

  test("6R.3 F4 every firm closure path winds up the firm account: sync, building removal and lifecycle insolvency", () => {
    const building: Building = {
      id: "b1",
      lotId: "l1",
      x: 2,
      y: 2,
      zone: "commercial",
      definitionId: "retail",
      status: "occupied",
      constructionStartedTick: 0,
      completionTick: 0,
    };
    const graph = new TransportationGraph();
    const pathfinding = new PathfindingSystem();
    const tick250 = (
      scheduler: EconomyScheduler,
      buildings: readonly Building[],
    ) =>
      scheduler.tick({
        tick: 250,
        buildings,
        population: 0,
        graph,
        pathfinding,
        roadTravelTime: () => 1,
        utilityRatio: 1,
        serviceRatio: 1,
        personAccessibility: 1,
        localDemand: 0,
        width: 10,
        height: 10,
        taxRate: 0.1,
      });
    const setup = () => {
      const scheduler = new EconomyScheduler(7);
      const accounts = new FirmAccountsSystem();
      scheduler.setAccountsPolicy(accounts);
      scheduler.firms.syncEligibleBuildings([building], 0);
      const forming = scheduler.firms.list()[0]!;
      scheduler.firms.update(forming.id, {
        status: "operating",
        filledJobs: forming.jobCapacity,
        vacancies: 0,
      });
      const operating = scheduler.firms.get(forming.id)!;
      accounts.settle(operating, cycle(), context);
      assert.ok(
        accounts.view(operating)!.debt > 0,
        "the firm is settled into debt before it closes",
      );
      assert.equal(accounts.ledgerTotalCents(), 0);
      return { scheduler, accounts, firm: operating };
    };
    const assertWoundUp = (
      accounts: FirmAccountsSystem,
      firm: Firm,
      scheduler: EconomyScheduler,
    ) => {
      assert.equal(scheduler.firms.get(firm.id)!.status, "closed");
      assert.equal(
        accounts.view(firm),
        undefined,
        "a closed firm keeps no account",
      );
      assert.ok(
        accounts.ledger().writtenOff > 0,
        "its unpaid debt is written off",
      );
      assert.equal(accounts.ledgerTotalCents(), 0);
      assert.doesNotThrow(
        () => accounts.assertBoundTo(scheduler.firms.list()),
        "no orphaned account remains",
      );
    };
    // Path 1: the building leaves the eligible set and the scheduler sync closes the firm.
    {
      const { scheduler, accounts, firm } = setup();
      tick250(scheduler, []);
      assertWoundUp(accounts, firm, scheduler);
      assert.equal(scheduler.snapshot().businessClosures, 1);
    }
    // Path 2: synchronous building removal.
    {
      const { scheduler, accounts, firm } = setup();
      scheduler.removeBuilding(building.id, 250);
      assertWoundUp(accounts, firm, scheduler);
      assert.equal(scheduler.snapshot().businessClosures, 1);
    }
    // Path 3: lifecycle evaluation settles a catastrophic cycle and closes the firm as insolvent.
    {
      const { scheduler, accounts, firm } = setup();
      const state = {
        ...structuredClone(scheduler.snapshotState()),
        financials: [
          {
            firmId: firm.id,
            values: {
              revenue: 0,
              inputCost: 9000,
              wageCost: 9000,
              utilityCost: 0,
              taxCost: 0,
              logisticsCost: 0,
              shortagePenalty: 0,
              operatingMargin: -18000,
            },
          },
        ],
      };
      scheduler.restoreState(state);
      tick250(scheduler, [building]);
      assertWoundUp(accounts, firm, scheduler);
    }
    // Paths 4/5: a forming firm never opened (no account, no formation counted), so
    // closing it is not a business closure — on the sync path or the removal path.
    const formingSetup = () => {
      const scheduler = new EconomyScheduler(7);
      const accounts = new FirmAccountsSystem();
      scheduler.setAccountsPolicy(accounts);
      scheduler.firms.syncEligibleBuildings([building], 0);
      const forming = scheduler.firms.list()[0]!;
      assert.equal(forming.status, "forming");
      return { scheduler, accounts, forming };
    };
    {
      const { scheduler, accounts, forming } = formingSetup();
      tick250(scheduler, []);
      assert.equal(scheduler.firms.get(forming.id)!.status, "closed");
      assert.equal(
        accounts.view(forming),
        undefined,
        "a forming firm never had an account",
      );
      assert.equal(
        scheduler.snapshot().businessClosures,
        0,
        "the sync path does not count a never-opened firm as a closure",
      );
      assert.equal(scheduler.snapshot().businessFormations, 0);
      assert.equal(accounts.ledgerTotalCents(), 0);
      assert.doesNotThrow(() => accounts.assertBoundTo(scheduler.firms.list()));
    }
    {
      const { scheduler, accounts, forming } = formingSetup();
      scheduler.removeBuilding(building.id, 250);
      assert.equal(scheduler.firms.get(forming.id)!.status, "closed");
      assert.equal(
        scheduler.snapshot().businessClosures,
        0,
        "the removal path agrees with the sync path",
      );
      assert.equal(scheduler.snapshot().businessFormations, 0);
      assert.equal(accounts.ledgerTotalCents(), 0);
    }
  });

  test("6R.3 F4 genuine play reaches closure only through removeBuilding: rezone cannot strand a firm, bulldoze winds up exactly once", () => {
    const core = buildBoundaryConnectedMixedUseCity();
    core.step(1200);
    const firm = core.economyDomain.firms
      .list()
      .find((f) => f.status === "operating" || f.status === "distressed")!;
    assert.ok(firm, "the city has an operating firm");
    const building = core.buildings.getById(firm.buildingId)!;
    assert.ok(
      core.firmAccounts.view(firm),
      "the operating firm holds an account",
    );
    // paintZone refuses occupied cells, so rezoning can never strand the firm
    // into the eligible-building sync.
    assert.equal(
      core.paintZone([{ x: building.x, y: building.y }], "residential").painted,
      0,
    );
    core.step(250);
    const afterRezone = core.economyDomain.firms.get(firm.id)!;
    if (
      afterRezone.status === "operating" ||
      afterRezone.status === "distressed"
    )
      assert.ok(
        core.firmAccounts.view(afterRezone),
        "still-active firm still holds its account",
      );
    else
      assert.equal(
        core.firmAccounts.view(afterRezone),
        undefined,
        "a lifecycle-closed firm was wound up by the lifecycle, not orphaned by the sync",
      );
    assert.deepEqual(
      afterRezone.distressReason === "building removed",
      false,
      "the sync did not close it",
    );
    assert.doesNotThrow(() =>
      core.firmAccounts.assertBoundTo(core.economyDomain.firms.list()),
    );
    // Bulldozing is the genuine removal path: the account winds up synchronously,
    // before any later sync could see the firm.
    const closuresBefore = core.economyDomain.snapshot().businessClosures;
    const wasOpened =
      afterRezone.status === "operating" || afterRezone.status === "distressed";
    const result = core.bulldozeAt(building.x, building.y);
    assert.equal(result.ok, true);
    assert.equal(result.kind, "building");
    const closed = core.economyDomain.firms.get(firm.id)!;
    assert.equal(closed.status, "closed");
    assert.equal(
      core.firmAccounts.view(closed),
      undefined,
      "bulldozed firm keeps no account",
    );
    assert.equal(core.firmAccounts.ledgerTotalCents(), 0);
    assert.equal(
      core.economyDomain.snapshot().businessClosures,
      closuresBefore + (wasOpened ? 1 : 0),
      "exactly its own closure is counted, synchronously",
    );
    assert.doesNotThrow(() =>
      core.firmAccounts.assertBoundTo(core.economyDomain.firms.list()),
    );
    // Stepping past further lifecycle ticks: the sync sees an already-closed firm
    // and winds nothing up a second time.
    core.step(500);
    assert.equal(core.economyDomain.firms.get(firm.id)!.status, "closed");
    assert.equal(core.firmAccounts.view(closed), undefined);
    assert.doesNotThrow(() =>
      core.firmAccounts.assertBoundTo(core.economyDomain.firms.list()),
    );
  });

  test("6R live economy keeps one balanced account per active firm, closes insolvent firms, and leaves the V7 oracle untouched", () => {
    const core = buildBoundaryConnectedMixedUseCity();
    core.step(3000);
    assert.equal(core.firmAccounts.ledgerTotalCents(), 0);
    const active = core.economyDomain.firms
      .list()
      .filter((f) => f.status === "operating" || f.status === "distressed");
    for (const firm of active) {
      const view = core.firmAccounts.view(firm);
      assert.ok(view, `${firm.id} has an account`);
      assert.ok(SECTORS[view.sector].archetypes.includes(firm.archetype));
    }
    core.firmAccounts.assertBoundTo(core.economyDomain.firms.list());
    assert.ok(
      core.firmAccounts.ledger().flows.inputs > 0,
      "materials purchases post to the ledger",
    );
    const legacy = new LegacySimulationCore({
      terrain: flat(),
      startingFunds: 1_000_000,
      seed: 77,
    }) as unknown as Record<string, unknown>;
    assert.equal(
      legacy.firmAccounts,
      undefined,
      "the frozen V7 oracle keeps no firm accounts",
    );
  });

  // ---- 6R kernel invariant: economy-accounts-consistent (audit F2).
  const consistencyInput = (
    core: SimulationCore,
  ): EconomyAccountsConsistencyInput => ({
    tick: core.clock.tick,
    firms: core.economyDomain.firms.list(),
    accounts: core.firmAccounts.snapshot(),
    labor: core.skilledLabor.latest(),
  });
  const invariantContext = (core: SimulationCore) => ({
    tick: core.clock.tick,
    commands: core.kernel.commands,
    events: core.kernel.events,
    random: core.kernel.random,
    snapshots: core.kernel.snapshots,
  });

  test("6R invariant economy-accounts-consistent is registered on the live core only and passes a long genuine soak", () => {
    const core = buildBoundaryConnectedMixedUseCity();
    core.step(600);
    const invariant = core.kernel.invariants
      .list()
      .find((item) => item.id === "economy-accounts-consistent");
    assert.ok(invariant, "live core registers the economy accounts invariant");
    assert.equal(
      invariant.cadence.every,
      ECONOMY_CADENCE.lifecycle,
      "invariant cadence is derived from ECONOMY_CADENCE.lifecycle and must not diverge from the settlement cadence",
    );
    const legacy = new LegacySimulationCore({
      terrain: flat(),
      startingFunds: 1_000_000,
      seed: 77,
    });
    assert.equal(
      legacy.kernel.invariants
        .list()
        .some((item) => item.id === "economy-accounts-consistent"),
      false,
      "the frozen V7 oracle keeps no economy accounts invariant",
    );
    // The genuine city really exercises settlements and labor clearing.
    const input = consistencyInput(core);
    assert.ok(
      input.accounts.accounts.length > 0,
      "settled firm accounts exist",
    );
    assert.ok(
      input.accounts.accounts.some((account) => account.cycles > 0),
      "at least one account has settled",
    );
    assert.ok(
      input.labor &&
        input.labor.supply.low +
          input.labor.supply.mid +
          input.labor.supply.high >
          0,
      "labor clearing has supply",
    );
    assert.doesNotThrow(() => validateEconomyAccounts(input));
    assert.doesNotThrow(
      () => invariant.check(invariantContext(core)),
      "the registered check passes on genuine state",
    );
    // Long soak: every due tick (every 250, after settlement and the production
    // clearing of the same tick) runs the invariant inside step(); any trip
    // would fault the kernel and throw here.
    core.step(2400);
    assert.equal(core.clock.tick, 3000);
    assert.equal(
      core.skilledLabor.latest()?.tick,
      3000,
      "the tick-3000 clearing is fresh, so the invariant cross-checks labor against firms at every due tick of the soak",
    );
    assert.doesNotThrow(
      () => invariant.check(invariantContext(core)),
      "invariant still passes after 3,000 ticks",
    );
    assert.equal(core.firmAccounts.ledgerTotalCents(), 0);
  });

  test("6R invariant validator rejects corrupted accounts, firms and labor snapshots", () => {
    const core = buildBoundaryConnectedMixedUseCity();
    core.step(600);
    const genuine = consistencyInput(core);
    assert.ok(genuine.accounts.accounts.length > 0);
    assert.ok(genuine.labor);
    // Plain mutable row types (no conditional/mapped-type gymnastics, which
    // Node 22's type stripper in CI cannot parse unspaced).
    type MutableFirmRow = {
      id: string;
      buildingId: string;
      zone: Firm["zone"];
      archetype: Firm["archetype"];
      status: Firm["status"];
      jobCapacity: number;
      filledJobs: number;
      vacancies: number;
      productivity: number;
      cashHealth: number;
      consecutiveLossCycles: number;
      consecutiveRecoveryCycles: number;
      formationTick: number;
      closureTick?: number;
      lastOperatingMargin: number;
      distressReason?: string;
    };
    type MutableAccountRow = {
      firmId: string;
      sector: keyof typeof SECTORS;
      cash: number;
      debt: number;
      last: Record<StatementLine, number>;
      cumulativeRevenue: number;
      cumulativeProfit: number;
      cycles: number;
    };
    type MutableLabor = {
      tick: number;
      supply: Record<SkillTier, number>;
      jobs: Record<SkillTier, number>;
      employed: Record<SkillTier, number>;
      filled: Record<SkillTier, number>;
      skillShortageVacancies: Record<SkillTier, number>;
      outOfReachVacancies: number;
      overqualified: number;
      averageCommuteCells: number;
      byOccupation: Record<Occupation, number>;
    };
    type MutableConsistencyInput = {
      tick: number;
      firms: MutableFirmRow[];
      accounts: {
        accounts: MutableAccountRow[];
        balances: Record<
          | "households"
          | "landlords"
          | "utilities"
          | "lenders"
          | "municipal"
          | "region",
          number
        >;
        flows: Record<StatementLine, number>;
        writtenOff: number;
        insolvencies: number;
      };
      labor: MutableLabor;
    };
    const corrupted = (): MutableConsistencyInput =>
      structuredClone(genuine) as unknown as MutableConsistencyInput;
    const activeFirmId = genuine.accounts.accounts[0]!.firmId;

    // Forged-input only: live accounts are Map-backed (snapshot() cannot emit a
    // duplicate) and restore() rejects duplicate firm ids, so this case exists
    // solely to pin the validator's snapshot-array contract.
    const duplicate = corrupted();
    duplicate.accounts.accounts.push(
      structuredClone(duplicate.accounts.accounts[0]!),
    );
    assert.throws(
      () => validateEconomyAccounts(duplicate),
      /has 2 firm accounts, expected exactly one/,
      "duplicate account for one firm (forged snapshot input only)",
    );

    const missing = corrupted();
    const [removed] = missing.accounts.accounts.splice(0, 1);
    missing.accounts.balances.region! += removed!.cash;
    assert.throws(
      () => validateEconomyAccounts(missing),
      /has 0 firm accounts, expected exactly one/,
      "operating firm with no account",
    );

    const orphan = corrupted();
    orphan.accounts.accounts[0]!.firmId = "firm:404";
    assert.throws(
      () => validateEconomyAccounts(orphan),
      /has no operating or distressed firm/,
      "account with no active firm",
    );

    const negativeCash = corrupted();
    negativeCash.accounts.accounts[0]!.cash = -1;
    negativeCash.accounts.balances.region! += 1;
    assert.throws(
      () => validateEconomyAccounts(negativeCash),
      /cash .* is not a non-negative safe integer/,
      "negative cash even when the ledger would balance",
    );

    const fractionCash = corrupted();
    fractionCash.accounts.accounts[0]!.cash = 0.5;
    assert.throws(
      () => validateEconomyAccounts(fractionCash),
      /cash .* is not a non-negative safe integer/,
      "fractional cash cents",
    );

    const nanCash = corrupted();
    nanCash.accounts.accounts[0]!.cash = Number.NaN;
    assert.throws(
      () => validateEconomyAccounts(nanCash),
      /cash .* is not a non-negative safe integer/,
      "non-finite cash",
    );

    const negativeDebt = corrupted();
    negativeDebt.accounts.accounts[0]!.debt = -5;
    assert.throws(
      () => validateEconomyAccounts(negativeDebt),
      /debt .* is not a non-negative safe integer/,
      "negative debt",
    );

    const unbalanced = corrupted();
    unbalanced.accounts.balances.region! += 100;
    assert.throws(
      () => validateEconomyAccounts(unbalanced),
      /ledger total .* does not balance to zero/,
      "unbalanced ledger",
    );

    const wrongSector = corrupted();
    const firmArchetype = wrongSector.firms.find(
      (firm) => firm.id === activeFirmId,
    )!.archetype;
    const wrongId = SECTOR_IDS.find(
      (id) =>
        SECTORS[id].operatesAs === "firm" &&
        !SECTORS[id].archetypes.includes(firmArchetype as never),
    )!;
    wrongSector.accounts.accounts[0]!.sector = wrongId;
    assert.throws(
      () => validateEconomyAccounts(wrongSector),
      /sector .* does not fit/,
      "account sector that does not fit the firm archetype",
    );

    const overCapacity = corrupted();
    overCapacity.firms.find((firm) => firm.id === activeFirmId)!.jobCapacity =
      999;
    assert.throws(
      () => validateEconomyAccounts(overCapacity),
      /job capacity 999 outside/,
      "capacity above the 2x band",
    );

    const overFilled = corrupted();
    const overFirm = overFilled.firms.find((firm) => firm.id === activeFirmId)!;
    overFirm.filledJobs = overFirm.jobCapacity + 1;
    assert.throws(
      () => validateEconomyAccounts(overFilled),
      /filled jobs .* exceed job capacity/,
      "filled jobs above capacity",
    );

    const employedOverSupply = corrupted();
    employedOverSupply.labor.employed.low =
      employedOverSupply.labor.supply.low! + 1;
    assert.throws(
      () => validateEconomyAccounts(employedOverSupply),
      /labor low employed .* exceeds supply/,
      "worker-tier employed above supply (negative idle)",
    );

    const filledOverJobs = corrupted();
    filledOverJobs.labor.filled.high = filledOverJobs.labor.jobs.high! + 1;
    assert.throws(
      () => validateEconomyAccounts(filledOverJobs),
      /labor high filled .* exceeds jobs/,
      "job-tier filled above jobs",
    );

    const negativeSupply = corrupted();
    negativeSupply.labor.supply.mid = -1;
    assert.throws(
      () => validateEconomyAccounts(negativeSupply),
      /labor mid supply .* is not a non-negative safe integer/,
      "negative labor supply",
    );

    // Cross-system drift (fresh clearing, labor.tick === tick): job-tier demand
    // must equal the firms' summed capacity split by sector skill mix (via each
    // account's sector), and total filled jobs must equal summed filledJobs.
    assert.equal(
      genuine.labor.tick,
      genuine.tick,
      "the genuine tick-600 snapshot is a fresh clearing, so the cross-checks are active",
    );
    const jobsDrift = corrupted();
    jobsDrift.labor.jobs.low += 1;
    assert.throws(
      () => validateEconomyAccounts(jobsDrift),
      /labor low jobs .* does not match summed firm job capacity/,
      "job-tier demand drifted from firm capacities",
    );

    const filledDrift = corrupted();
    filledDrift.labor.filled.low += 1;
    // Keep the internal bounds intact so only the cross-check can trip: filled
    // stays within jobs (and employed/supply are untouched); only the filled
    // total no longer equals the firms' summed filledJobs.
    assert.ok(
      genuine.labor.filled.low < genuine.labor.jobs.low,
      "fixture headroom for the filled drift",
    );
    assert.throws(
      () => validateEconomyAccounts(filledDrift),
      /labor filled total .* does not match summed firm filledJobs/,
      "filled drifted from summed filledJobs",
    );

    // A stale clearing (labor.tick < tick) legitimately lags firm changes made
    // between clearings (e.g. a bulldoze outside a tick), so the cross-checks
    // stand down while the internal snapshot bounds above still apply.
    const stale = corrupted();
    stale.labor.jobs.low += 1;
    stale.tick = stale.labor.tick + 50;
    assert.doesNotThrow(
      () => validateEconomyAccounts(stale),
      "a stale clearing is exempt from cross-system drift checks",
    );

    assert.doesNotThrow(
      () => validateEconomyAccounts(genuine),
      "the uncorrupted snapshot still passes",
    );
  });

  test("6R invariant throws when live account state is corrupted and faults the next due tick", () => {
    const core = buildBoundaryConnectedMixedUseCity();
    core.step(600);
    // Orphan the account: restore accepts the forged snapshot (the ledger still
    // balances and the sector is valid), and settlement cannot heal an orphan
    // the way it lazily reopens a missing account, so the invariant still
    // reports it at the next lifecycle tick.
    const forged = structuredClone(core.firmAccounts.snapshot()) as unknown as {
      accounts: { firmId: string; cash: number }[];
    };
    forged.accounts[0]!.firmId = "firm:404";
    core.firmAccounts.restore(forged as never);
    const invariant = core.kernel.invariants
      .list()
      .find((item) => item.id === "economy-accounts-consistent");
    assert.ok(invariant);
    assert.throws(
      () => invariant.check(invariantContext(core)),
      /has no operating or distressed firm/,
      "the registered check rejects the corrupted live state",
    );
    assert.throws(
      () => core.step(150),
      /invariant failed \[economy-accounts-consistent\] at tick 750/,
      "the kernel faults at the next lifecycle tick",
    );
    assert.equal(core.clock.tick, 749, "the faulted tick rolls back");
  });

  test("6R Save V13 round-trips the ledger, continues identically, migrates V12 without invented history and rejects forgeries", () => {
    const core = buildBoundaryConnectedMixedUseCity();
    core.step(1200);
    const save = serializeCore(core);
    assert.equal(save.saveVersion, 34);
    assert.equal(save.gameVersion, "0.34.0-alternate-feeder-isolation");
    assert.ok(save.firmAccounts.accounts.length > 0);
    const restored = hydrateCore(structuredClone(save));
    assert.deepEqual(serializeCore(restored), save);
    core.step(600);
    restored.step(600);
    assert.deepEqual(serializeCore(restored), serializeCore(core));

    const migrated = hydrateCore(structuredClone(serializeCoreV12(core)));
    const active = migrated.economyDomain.firms
      .list()
      .filter((f) => f.status === "operating" || f.status === "distressed");
    assert.equal(
      migrated.firmAccounts.snapshot().accounts.length,
      active.length,
    );
    for (const account of migrated.firmAccounts.snapshot().accounts) {
      assert.equal(account.cash, 0);
      assert.equal(account.debt, 0);
      assert.equal(account.cycles, 0);
      assert.equal(account.cumulativeRevenue, 0);
    }
    assert.equal(migrated.firmAccounts.ledgerTotalCents(), 0);

    const unbalanced = structuredClone(save) as unknown as {
      firmAccounts: { balances: { region: number } };
    };
    unbalanced.firmAccounts.balances.region += 100;
    assert.throws(() => hydrateCore(unbalanced), /does not balance/);
    const badSector = structuredClone(save) as unknown as {
      firmAccounts: { accounts: { sector: string }[] };
    };
    badSector.firmAccounts.accounts[0]!.sector = "finance";
    assert.throws(() => hydrateCore(badSector), /invalid firm accounts sector/);
    const orphan = structuredClone(save) as unknown as {
      firmAccounts: { accounts: { firmId: string }[] };
    };
    orphan.firmAccounts.accounts[0]!.firmId = "firm:999";
    assert.throws(() => hydrateCore(orphan), /no active firm/);
    const negativeCash = structuredClone(save) as unknown as {
      firmAccounts: {
        accounts: { cash: number }[];
        balances: { region: number };
      };
    };
    negativeCash.firmAccounts.accounts[0]!.cash = -500;
    negativeCash.firmAccounts.balances.region += 500;
    assert.throws(
      () => hydrateCore(negativeCash),
      /invalid firm accounts cash/,
      "a balanced snapshot with negative cash is still corrupt",
    );
    const badWriteOff = structuredClone(save) as unknown as {
      firmAccounts: { writtenOff: number };
    };
    badWriteOff.firmAccounts.writtenOff = -1;
    assert.throws(() => hydrateCore(badWriteOff), /writtenOff/);
    const duplicated = structuredClone(save) as unknown as {
      firmAccounts: { accounts: unknown[] };
    };
    duplicated.firmAccounts.accounts.push(
      structuredClone(duplicated.firmAccounts.accounts[0]),
    );
    assert.throws(() => hydrateCore(duplicated), /firm id/);
    const missing = structuredClone(save) as unknown as {
      firmAccounts: {
        accounts: { cash: number }[];
        balances: { region: number };
      };
    };
    const [removedAccount] = missing.firmAccounts.accounts.splice(0, 1);
    missing.firmAccounts.balances.region += removedAccount!.cash;
    assert.throws(
      () => hydrateCore(missing),
      /has no firm account/,
      "deleting a firm account from a balanced save is rejected",
    );
  });
}

import { EconomyPanel } from "../src/ui/EconomyPanel.ts";
test("6R economy panel lists operating sectors and the ledger totals", () => {
  const core = buildBoundaryConnectedMixedUseCity();
  core.step(1200);
  const html = new EconomyPanel().render(
    core.economyDomain.snapshot(core.clock.tick),
    core.firmAccounts,
  );
  for (const sector of core.firmAccounts.sectorSummary())
    assert.ok(html.includes(sector.label));
  assert.ok(html.includes("Payroll paid") && html.includes("Insolvencies"));
  assert.ok(
    !new EconomyPanel()
      .render(core.economyDomain.snapshot(core.clock.tick))
      .includes("Payroll paid"),
  );
});

// ---- 6R.4 skill-matched labor market.
import {
  SkilledLaborMarket,
  apportion,
  type ResidencePool,
} from "../src/simulation/economy/LaborMarketSystem.ts";
import { LABOR_RULES, type SectorId } from "../src/data/economy.ts";
{
  const firmAt = (id: string, x: number, p: Partial<Firm> = {}): Firm =>
    ({
      id,
      buildingId: `b:${id}`,
      zone: "industrial",
      archetype: "assembly_manufacturing",
      status: "operating",
      jobCapacity: 10,
      filledJobs: 0,
      vacancies: 10,
      productivity: 1,
      cashHealth: 0.5,
      consecutiveLossCycles: 0,
      consecutiveRecoveryCycles: 0,
      formationTick: 0,
      lastOperatingMargin: 0,
      ...p,
      x,
    }) as unknown as Firm;
  const market = (pools: ResidencePool[], sectors: Record<string, SectorId>) =>
    new SkilledLaborMarket({
      pools: () => pools,
      firmCell: (firm) => ({ x: (firm as unknown as { x: number }).x, y: 0 }),
      sectorOf: (firm) => sectors[firm.id]!,
    });
  const inputs = { accessibility: 1, utilityRatio: 1, tick: 50 };

  test("6R.4 apportion yields integers that sum exactly to the total", () => {
    const split = apportion(10, [
      ["a", 1],
      ["b", 1],
      ["c", 1],
    ]);
    assert.deepEqual([...split.values()], [4, 3, 3]);
    assert.equal(
      [
        ...apportion(7, [
          ["x", 0.35],
          ["y", 0.45],
          ["z", 0.2],
        ]).values(),
      ].reduce((a, b) => a + b, 0),
      7,
    );
    assert.deepEqual(
      [
        ...apportion(5, [
          ["x", 0],
          ["y", 0],
        ]).values(),
      ],
      [0, 0],
    );
  });

  test("6R.4 labor clears by skill: never above supply or demand, overqualified fill down, never up", () => {
    // 40 workers, all upper income (high skill), next to a retail firm (mostly low-skill jobs).
    const pools = [{ id: "home", x: 0, y: 0, lower: 0, middle: 0, upper: 10 }];
    const firm = firmAt("firm:1", 2, {
      archetype: "retail_local",
      zone: "commercial",
    });
    const result = market(pools, { "firm:1": "retail" }).allocateDetailed(
      [firm],
      80,
      inputs,
    );
    assert.equal(
      result.filledByFirm["firm:1"],
      10,
      "high-skill workers can take any job",
    );
    // Only low-skill workers, at a firm with high-skill jobs: they cannot fill them.
    const lowOnly = market(
      [{ id: "home", x: 0, y: 0, lower: 10, middle: 0, upper: 0 }],
      { "firm:2": "automotive" },
    );
    const firm2 = firmAt("firm:2", 2);
    const low = lowOnly.allocateDetailed([firm2], 80, inputs);
    const view = lowOnly.firmView("firm:2")!;
    assert.equal(view.filled.high, 0);
    assert.equal(view.filled.mid, 0);
    assert.equal(view.filled.low, view.jobs.low);
    assert.equal(low.filledByFirm["firm:2"], view.jobs.low);
    const latest = lowOnly.latest()!;
    assert.equal(latest.skillShortageVacancies.high, view.jobs.high);
    assert.equal(latest.skillShortageVacancies.mid, view.jobs.mid);
    for (const tier of ["low", "mid", "high"] as const) {
      assert.ok(
        latest.employed[tier] <= latest.supply[tier],
        "employed is worker-tier",
      );
      assert.ok(latest.filled[tier] <= latest.jobs[tier], "filled is job-tier");
    }
    assert.equal(
      low.snapshot.employed + low.snapshot.unemployed,
      low.snapshot.workforce,
    );
  });

  test("6R.4 F1 idle by skill counts workers in their own tier: overqualified hires reduce the worker-tier supply, never below zero", () => {
    // The audit reproduction: 40 high-skill workers, one retail firm with 10 jobs
    // (7 low / 3 mid / 0 high). Every job is filled by a high-skill worker, so the
    // true idle counts are {0, 0, 30} — not the job-tier subtraction {-7, -3, 40}.
    const highOnly = market(
      [{ id: "home", x: 0, y: 0, lower: 0, middle: 0, upper: 10 }],
      { "firm:1": "retail" },
    );
    const firm = firmAt("firm:1", 2, {
      archetype: "retail_local",
      zone: "commercial",
    });
    const result = highOnly.allocateDetailed([firm], 80, inputs);
    const latest = highOnly.latest()!;
    assert.equal(result.filledByFirm["firm:1"], 10);
    assert.deepEqual(latest.supply, { low: 0, mid: 0, high: 40 });
    assert.deepEqual(latest.jobs, { low: 7, mid: 3, high: 0 });
    assert.deepEqual(
      latest.filled,
      { low: 7, mid: 3, high: 0 },
      "filled counts filled jobs by job tier",
    );
    assert.deepEqual(
      latest.employed,
      { low: 0, mid: 0, high: 10 },
      "employed counts workers by worker tier",
    );
    const idle = highOnly.idleBySkill([firm], 80, {
      accessibility: 1,
      utilityRatio: 1,
    });
    assert.deepEqual(idle, { low: 0, mid: 0, high: 30 });
    for (const tier of ["low", "mid", "high"] as const) {
      assert.ok(idle[tier] >= 0, `${tier} idle is never negative`);
      assert.equal(
        latest.employed[tier] + idle[tier],
        latest.supply[tier],
        `${tier} employed + idle == supply`,
      );
      assert.ok(
        latest.employed[tier] <= latest.supply[tier],
        `${tier} employed never exceeds worker-tier supply`,
      );
      assert.ok(
        latest.filled[tier] <= latest.jobs[tier],
        `${tier} filled never exceeds job-tier demand`,
      );
    }
    assert.equal(
      latest.employed.low + latest.employed.mid + latest.employed.high,
      result.filledByFirm["firm:1"],
    );
    // Mid-skill workers filling low jobs reduce mid supply, not low supply.
    const midOnly = market(
      [{ id: "home", x: 0, y: 0, lower: 0, middle: 10, upper: 0 }],
      { "firm:1": "retail" },
    );
    midOnly.allocateDetailed([firm], 80, inputs);
    assert.deepEqual(midOnly.latest()!.employed, { low: 0, mid: 10, high: 0 });
    assert.deepEqual(
      midOnly.idleBySkill([firm], 80, { accessibility: 1, utilityRatio: 1 }),
      { low: 0, mid: 30, high: 0 },
    );
  });

  test("6R.4 F1 idle feeding entrepreneurship: exact-tier counts unchanged, overqualified hires corrected", () => {
    // Exact-tier matching only: 30 workers split 10/10/10 fill a machinery firm's
    // 3/5/2 jobs in their own tiers, so the idle counts are the ones the old
    // subtraction already produced.
    const exact = market(
      [{ id: "home", x: 0, y: 0, lower: 1, middle: 1, upper: 1 }],
      { "firm:1": "machinery" },
    );
    const firm = firmAt("firm:1", 2);
    exact.allocateDetailed([firm], 60, inputs);
    assert.deepEqual(
      exact.idleBySkill([firm], 60, { accessibility: 1, utilityRatio: 1 }),
      { low: 7, mid: 5, high: 8 },
    );
    // Where substitution hires happen the old mixed-axis subtraction overstated the
    // high-skill idle entrepreneurship sees. Reproduce it end to end: 10 high-skill
    // workers fill a retail firm's 10 jobs, leaving nobody idle. The old counts
    // (supply minus job-tier fills, from each firm's view) claim 10 idle high-skill
    // workers; the live idleBySkill must say zero, and the formation opportunity
    // scored from it must drop by exactly the labor-fit weight.
    const over = market(
      [{ id: "home", x: 0, y: 0, lower: 0, middle: 0, upper: 10 }],
      { "firm:1": "retail" },
    );
    const retailFirm = firmAt("firm:1", 2, {
      archetype: "retail_local",
      zone: "commercial",
    });
    over.allocateDetailed([retailFirm], 20, inputs);
    const latest = over.latest()!;
    const view = over.firmView("firm:1")!;
    const oldIdle = {
      low: latest.supply.low - view.filled.low,
      mid: latest.supply.mid - view.filled.mid,
      high: latest.supply.high - view.filled.high,
    };
    assert.deepEqual(
      oldIdle,
      { low: -7, mid: -3, high: 10 },
      "the old mixed-axis counts, for contrast",
    );
    const liveIdle = over.idleBySkill([retailFirm], 20, {
      accessibility: 1,
      utilityRatio: 1,
    });
    assert.deepEqual(liveIdle, { low: 0, mid: 0, high: 0 });
    const forming = firmAt("firm:9", 2, {
      status: "forming",
      archetype: "assembly_manufacturing",
      zone: "industrial",
      jobCapacity: 14,
    });
    const input = {
      population: 20,
      accessibility: 1,
      utilityRatio: 1,
      tick: 250,
    };
    const live = new EntrepreneurshipSystem((firms, population, ctx) =>
      over.idleBySkill(firms, population, ctx),
    ).evaluate(forming, [retailFirm], input);
    const old = new EntrepreneurshipSystem(() => oldIdle).evaluate(
      forming,
      [retailFirm],
      input,
    );
    assert.equal(
      live.sectorGap,
      0.5 * marketGap("assembly_manufacturing", [retailFirm], 20),
      "with nobody idle the labor fit is zero",
    );
    assert.equal(live.sectorGap, 0.5);
    assert.equal(
      old.sectorGap,
      1,
      "the old counts scored a perfect labor fit from phantom idle workers",
    );
    assert.ok(live.sectorGap < old.sectorGap);
  });

  test("6R.4 derived-view capture for the transaction checkpoint is by reference, not a per-tick sort/clone", () => {
    const m = market(
      [{ id: "home", x: 0, y: 0, lower: 1, middle: 1, upper: 1 }],
      { "firm:1": "machinery" },
    );
    const firm = firmAt("firm:1", 2);
    m.allocateDetailed([firm], 60, inputs);
    const latestBefore = m.latest();
    const viewBefore = m.firmView("firm:1");
    assert.ok(latestBefore && viewBefore);
    const snap = m.snapshotDerived();
    assert.strictEqual(
      snap.latest,
      latestBefore,
      "the clearing is captured by reference (replaced wholesale per clearing, never mutated in place)",
    );
    assert.strictEqual(
      snap.byFirm.get("firm:1"),
      viewBefore,
      "per-firm views are captured by reference, not cloned per tick",
    );
    // Suppliers: the choice map mutates in place on recordChoice, so capture
    // copies the map entries — but the frozen views themselves are shared.
    const supplier = new SupplierChoiceSystem(
      () => "retail",
      () => 50,
    );
    supplier.recordChoice(
      {
        id: "order:1",
        commodity: "consumer_goods",
        quantity: 2,
        destinationKind: "firm",
        destinationId: "firm:1",
        createdTick: 50,
        priority: 1,
        status: "waiting",
      } as never,
      "gateway",
      "gateway:0:0",
      10,
    );
    const supplierBefore = supplier.lastSupplier("firm:1");
    assert.ok(supplierBefore);
    const supplierSnap = supplier.snapshotDerived();
    assert.strictEqual(
      supplierSnap.get("firm:1"),
      supplierBefore,
      "supplier views are captured by reference",
    );
    // Restore after a later clearing returns the exact captured views.
    m.allocateDetailed([firm], 0, {
      accessibility: 1,
      utilityRatio: 1,
      tick: 999,
    });
    assert.notStrictEqual(m.latest(), latestBefore);
    m.restoreDerived(snap);
    assert.strictEqual(
      m.latest(),
      latestBefore,
      "restore returns the captured clearing object",
    );
    assert.strictEqual(m.firmView("firm:1"), viewBefore);
    supplier.recordChoice(
      {
        id: "order:2",
        commodity: "consumer_goods",
        quantity: 2,
        destinationKind: "firm",
        destinationId: "firm:1",
        createdTick: 60,
        priority: 1,
        status: "waiting",
      } as never,
      "firm",
      "firm:9",
      99,
    );
    supplier.restoreDerived(supplierSnap);
    assert.strictEqual(
      supplier.lastSupplier("firm:1"),
      supplierBefore,
      "supplier restore returns the captured view",
    );
  });

  test("6R.4 commuting range: workers beyond it are not hired, nearer homes are hired first", () => {
    const far = LABOR_RULES.maxCommuteCells + 5;
    const pools = [
      { id: "far", x: far, y: 0, lower: 5, middle: 5, upper: 5 },
      { id: "near", x: 3, y: 0, lower: 1, middle: 1, upper: 1 },
    ];
    const labor = market(pools, { "firm:1": "machinery" });
    const result = labor.allocateDetailed([firmAt("firm:1", 0)], 60, inputs);
    const latest = labor.latest()!;
    assert.ok(result.filledByFirm["firm:1"]! <= 10);
    assert.ok(
      latest.outOfReachVacancies > 0,
      "idle workers beyond commuting range leave jobs open",
    );
    assert.equal(labor.firmView("firm:1")!.averageCommuteCells, 3);
    // Deterministic: the same inputs clear the same way.
    assert.deepEqual(
      market(pools, { "firm:1": "machinery" }).allocateDetailed(
        [firmAt("firm:1", 0)],
        60,
        inputs,
      ),
      result,
    );
  });

  test("6R.4 live city clears labor by skill and location; the V7 oracle keeps its homogeneous pool", () => {
    const core = buildBoundaryConnectedMixedUseCity();
    core.step(1500);
    const latest = core.skilledLabor.latest();
    assert.ok(latest, "the live core clears skilled labor");
    for (const tier of ["low", "mid", "high"] as const) {
      assert.ok(
        latest.employed[tier] <= latest.supply[tier],
        `${tier} employed (worker tier) within supply`,
      );
      assert.ok(
        latest.filled[tier] <= latest.jobs[tier],
        `${tier} filled (job tier) within jobs`,
      );
      assert.ok(
        latest.supply[tier] - latest.employed[tier] >= 0,
        `${tier} idle never negative`,
      );
    }
    const active = core.economyDomain.firms
      .list()
      .filter((f) => f.status === "operating" || f.status === "distressed");
    assert.equal(
      core.employmentSnapshot.employed,
      active.reduce((s, f) => s + f.filledJobs, 0),
    );
    assert.equal(
      latest.employed.low + latest.employed.mid + latest.employed.high,
      core.employmentSnapshot.employed,
    );
    for (const firm of active) {
      const view = core.skilledLabor.firmView(firm.id)!;
      assert.equal(
        view.filled.low + view.filled.mid + view.filled.high,
        firm.filledJobs,
      );
      assert.ok(view.averageCommuteCells <= LABOR_RULES.maxCommuteCells);
    }
    const html = new EconomyPanel().render(
      core.economyDomain.snapshot(core.clock.tick),
      core.firmAccounts,
      latest,
    );
    assert.ok(
      html.includes("High-skill labor") &&
        html.includes("Out of commuting range"),
    );
    const legacy = new LegacySimulationCore({
      terrain: flat(),
      startingFunds: 1_000_000,
      seed: 77,
    }) as unknown as Record<string, unknown>;
    assert.equal(legacy.skilledLabor, undefined);
  });
}

// ---- 6R.5 entrepreneurship and business dynamics, 6R.6 supplier choice.
import {
  SupplierChoiceSystem,
  laborFit,
  marketGap,
} from "../src/simulation/economy/EconomyScheduler.ts";
import {
  FreightDemandSystem,
  type FreightCandidate,
  type FreightOrder,
} from "../src/simulation/economy/FreightDemandSystem.ts";
import {
  ARCHETYPES,
  BUSINESS_DYNAMICS,
  ECONOMY_PRICES,
  SUPPLIER_RULES,
} from "../src/data/economy.ts";
{
  const order: FreightOrder = {
    id: "order:1",
    commodity: "manufactured_goods",
    quantity: 10,
    destinationKind: "firm",
    destinationId: "firm:buyer",
    createdTick: 0,
    priority: 1,
    status: "waiting",
  };
  const sectors: Record<string, SectorId> = {
    "firm:food": "food_processing",
    "firm:auto": "automotive",
  };
  const choice = () =>
    new SupplierChoiceSystem(
      (id) => sectors[id],
      () => 0,
    );
  const pick = (
    candidates: FreightCandidate[],
    routes: Record<string, number>,
  ) => {
    const s = choice();
    return new FreightDemandSystem().matchOrder(order, candidates, (c) =>
      s.deliveredCost(order, c, routes[c.id]!),
    );
  };
  const cycle = (
    p: Partial<FirmCycleFinancials> = {},
  ): FirmCycleFinancials => ({
    revenue: 0,
    inputCost: 0,
    wageCost: 14,
    utilityCost: 3,
    taxCost: 0,
    logisticsCost: 1,
    shortagePenalty: 0,
    operatingMargin: 0,
    ...p,
  });
  const context = { taxRate: 0.1, productionCycles: 5, inventoryValue: 0 };
  const firmBase = (p: Partial<Firm> = {}): Firm =>
    ({
      id: "firm:1",
      buildingId: "b1",
      zone: "industrial",
      archetype: "assembly_manufacturing",
      status: "operating",
      jobCapacity: 14,
      filledJobs: 14,
      vacancies: 0,
      productivity: 1,
      cashHealth: 0.7,
      consecutiveLossCycles: 0,
      consecutiveRecoveryCycles: 0,
      formationTick: 0,
      lastOperatingMargin: 0,
      ...p,
    }) as Firm;

  test("6R.6 buyers choose suppliers by delivered cost: price, congested transport and stock risk", () => {
    const s = choice();
    assert.equal(
      s.unitPrice("manufactured_goods", { kind: "gateway", id: "g" }),
      ECONOMY_PRICES.manufactured_goods * SUPPLIER_RULES.importPriceMultiplier +
        ECONOMY_PRICES.gatewayHandlingPerUnit,
    );
    assert.ok(
      s.unitPrice("manufactured_goods", { kind: "firm", id: "firm:food" }) <
        s.unitPrice("manufactured_goods", { kind: "firm", id: "firm:auto" }),
    );
    const candidates: FreightCandidate[] = [
      { kind: "firm", id: "firm:food", available: 100 },
      { kind: "gateway", id: "gateway:0", available: Infinity },
    ];
    // A cheaper local producer wins on a free-flowing route, even when the gateway is closer.
    assert.equal(
      pick(candidates, { "firm:food": 40, "gateway:0": 10 })!.originId,
      "firm:food",
    );
    // Congestion on the local route raises its delivered cost until imports win.
    assert.equal(
      pick(candidates, { "firm:food": 400, "gateway:0": 10 })!.originId,
      "gateway:0",
    );
    // A dearer local producer loses to imports at equal distance.
    assert.equal(
      pick(
        [
          { kind: "firm", id: "firm:auto", available: 100 },
          { kind: "gateway", id: "gateway:0", available: Infinity },
        ],
        { "firm:auto": 10, "gateway:0": 10 },
      )!.originId,
      "gateway:0",
    );
    // A supplier whose stock barely covers the order carries a risk premium.
    assert.ok(
      s.deliveredCost(
        order,
        { kind: "firm", id: "firm:food", available: 10 },
        20,
      ) >
        s.deliveredCost(
          order,
          { kind: "firm", id: "firm:food", available: 100 },
          20,
        ),
    );
    // Exports have one origin and cost only their route.
    assert.equal(
      s.deliveredCost(
        { ...order, destinationKind: "gateway" },
        { kind: "firm", id: "firm:food", available: 100 },
        25,
      ),
      25,
    );
  });

  test("6R.5 entrepreneurs weigh market gaps and enter the sector idle local skills fit best", () => {
    const lowOnly = { low: 30, mid: 0, high: 0 };
    const plenty = { low: 50, mid: 50, high: 50 };
    assert.ok(
      laborFit("hospitality", 8, lowOnly) > laborFit("retail", 8, lowOnly),
    );
    assert.equal(laborFit("software_technology", 8, plenty), 1);
    assert.equal(laborFit("automotive", 14, { low: 0, mid: 0, high: 0 }), 0);
    const retail = firmBase({
      id: "firm:9",
      archetype: "retail_local",
      zone: "commercial",
      jobCapacity: 8,
      status: "forming",
    });
    assert.equal(marketGap("retail_local", [], 1000), 1);
    const saturated = Array.from({ length: 10 }, (_, i) =>
      firmBase({
        id: `firm:r${i}`,
        archetype: "retail_local",
        zone: "commercial",
        jobCapacity: 8,
      }),
    );
    assert.equal(marketGap("retail_local", saturated, 1000), 0);
    const lowCity = new EntrepreneurshipSystem(() => lowOnly);
    const open = lowCity.evaluate(retail, [], {
      population: 1000,
      accessibility: 1,
      utilityRatio: 1,
      tick: 250,
    });
    assert.equal(open.sector, "hospitality");
    const crowded = lowCity.evaluate(retail, saturated, {
      population: 1000,
      accessibility: 1,
      utilityRatio: 1,
      tick: 500,
    });
    assert.ok(
      crowded.sectorGap < open.sectorGap,
      "a saturated market is a weaker opportunity",
    );
    const steel = new EntrepreneurshipSystem(() => lowOnly).evaluate(
      firmBase({ status: "forming" }),
      [],
      { population: 100, accessibility: 1, utilityRatio: 1, tick: 250 },
    );
    assert.equal(steel.sector, "steel_metals");
    // An account opened in a chosen sector keeps it; a sector that does not fit the firm is refused.
    const accounts = new FirmAccountsSystem();
    accounts.open(retail, "hospitality");
    assert.equal(accounts.sectorOf(retail), "hospitality");
    const other = firmBase({
      id: "firm:10",
      archetype: "retail_local",
      zone: "commercial",
    });
    accounts.open(other, "automotive");
    assert.ok(
      SECTORS[accounts.sectorOf(other)].archetypes.includes("retail_local"),
    );
  });

  test("6R.5 profitable full firms pay to expand, half-empty firms contract, within bounds and in balance", () => {
    const accounts = new FirmAccountsSystem();
    let firm = firmBase();
    const base = ARCHETYPES[firm.archetype].jobCapacity;
    const max = Math.round(base * BUSINESS_DYNAMICS.maxCapacityScale);
    const min = Math.round(base * BUSINESS_DYNAMICS.minCapacityScale);
    const profitable = cycle({ revenue: 400, wageCost: 20 });
    let expanded = 0;
    for (let i = 0; i < 40; i++) {
      const result = accounts.settle(firm, profitable, context);
      if (result.jobCapacity !== undefined) {
        assert.ok(result.jobCapacity > firm.jobCapacity);
        expanded++;
        firm = firmBase({
          jobCapacity: result.jobCapacity,
          filledJobs: result.jobCapacity,
        });
      }
      assert.equal(accounts.ledgerTotalCents(), 0);
    }
    assert.ok(expanded > 0);
    assert.equal(firm.jobCapacity, max, "expansion stops at the cap");
    assert.ok(accounts.ledger().flows.capex > 0);
    assert.equal(
      accounts.settle(
        firmBase({ jobCapacity: 14, filledJobs: 12, vacancies: 2 }),
        profitable,
        context,
      ).jobCapacity,
      undefined,
      "a firm with vacancies does not expand",
    );
    let shrinking = firmBase({ id: "firm:2", filledJobs: 3, vacancies: 11 });
    for (let i = 0; i < 10; i++) {
      const result = accounts.settle(
        shrinking,
        cycle({ revenue: 30 }),
        context,
      );
      assert.equal(result.insolvent, false);
      if (result.jobCapacity !== undefined)
        shrinking = firmBase({
          id: "firm:2",
          jobCapacity: result.jobCapacity,
          filledJobs: 3,
          vacancies: Math.max(0, result.jobCapacity - 3),
        });
    }
    assert.equal(shrinking.jobCapacity, min, "contraction stops at the floor");
    assert.equal(accounts.ledgerTotalCents(), 0);
  });

  test("ECO-06 dispatch quotes separate scoring inputs from booked commodity basis and restore exactly", () => {
    const s = choice();
    const candidate: FreightCandidate = {
      kind: "firm",
      id: "firm:food",
      available: 10,
    };
    const routeCost = 20;
    const total = s.deliveredCost(order, candidate, routeCost);
    s.recordChoice(order, candidate.kind, candidate.id, total, {
      candidate,
      routeCost,
    });
    const view = s.lastSupplier(order.destinationId);
    assert.ok(view?.components);
    const quote = view.components;
    assert.equal(quote.commodity, order.commodity);
    assert.equal(quote.bookedCommodityBasis, ECONOMY_PRICES[order.commodity]);
    assert.equal(
      quote.supplierUnitPrice,
      s.unitPrice(order.commodity, candidate),
    );
    assert.equal(
      quote.routePerUnit,
      routeCost * SUPPLIER_RULES.transportPerUnitTick,
    );
    assert.ok(quote.stockRiskPerUnit > 0);
    assert.equal(
      (quote.supplierUnitPrice + quote.routePerUnit + quote.stockRiskPerUnit) *
        order.quantity,
      total,
    );
    assert.ok(Object.isFrozen(quote));
    const checkpoint = s.snapshotDerived();
    const gate: FreightCandidate = {
      kind: "gateway",
      id: "gateway:0",
      available: Infinity,
    };
    s.recordChoice(
      order,
      gate.kind,
      gate.id,
      s.deliveredCost(order, gate, 10),
      { candidate: gate, routeCost: 10 },
    );
    assert.equal(
      s.lastSupplier(order.destinationId)?.components?.stockRiskPerUnit,
      0,
    );
    s.restoreDerived(checkpoint);
    assert.equal(s.lastSupplier(order.destinationId), view);
  });

  test("6R live economy: capacities stay in bounds, suppliers are chosen by delivered cost, saves continue identically", () => {
    const core = buildBoundaryConnectedMixedUseCity();
    core.step(2000);
    for (const firm of core.economyDomain.firms
      .list()
      .filter((f) => f.status === "operating" || f.status === "distressed")) {
      const base = ARCHETYPES[firm.archetype].jobCapacity;
      assert.ok(
        firm.jobCapacity >=
          Math.round(base * BUSINESS_DYNAMICS.minCapacityScale) &&
          firm.jobCapacity <=
            Math.round(base * BUSINESS_DYNAMICS.maxCapacityScale),
      );
      assert.ok(firm.filledJobs <= firm.jobCapacity);
    }
    assert.equal(core.firmAccounts.ledgerTotalCents(), 0);
    const html = new EconomyPanel().render(
      core.economyDomain.snapshot(core.clock.tick),
      core.firmAccounts,
      core.skilledLabor.latest(),
      core.economyDomain.firms.list(),
    );
    assert.ok(html.includes("Job capacity"));
    const save = serializeCore(core);
    const restored = hydrateCore(structuredClone(save));
    core.step(750);
    restored.step(750);
    assert.deepEqual(serializeCore(restored), serializeCore(core));
    const legacy = new LegacySimulationCore({
      terrain: flat(),
      startingFunds: 1_000_000,
      seed: 77,
    }) as unknown as Record<string, unknown>;
    assert.equal(legacy.supplierChoice, undefined);
  });
}

// ---- 7R Real Estate slice 1: ownership, housing units and the property ledger.
import {
  RealEstateRegistry,
  residentialUnits,
  type PropertyTransaction,
} from "../src/simulation/development/PropertyMarketSystem.ts";
import {
  OWNER_KINDS,
  REAL_ESTATE_RULES,
  UNIT_STATES,
} from "../src/data/economy.ts";
import { LandHousingPanel } from "../src/ui/LandHousingPanel.ts";
import { serializeCoreV13 } from "../src/save/save.ts";
{
  const stockInput = {
    buildingId: "b",
    intensity: "medium" as const,
    capacity: 30,
    ownerResidents: 0,
    renterResidents: 0,
    rentalShare: 0.6,
    available: true,
    marketable: true,
    condition: 80,
  };
  const sumStates = (states: Readonly<Record<string, number>>) =>
    Object.values(states).reduce((a, b) => a + b, 0);
  const tx = (
    n: number,
    buyerId: string,
    sellerId: string,
    price: number,
  ): PropertyTransaction => ({
    id: `property:tx:${n}`,
    tick: n,
    parcelIds: [`p${n}`],
    buyerId,
    sellerId,
    purpose: "sale",
    price,
    landValue: price / 2,
    improvementValue: price / 2,
  });

  test("7R.2 every residential unit is in exactly one occupancy state", () => {
    for (const [owner, renter] of [
      [0, 0],
      [1, 0],
      [4.9, 7.6],
      [30, 30],
      [2.5, 0],
    ] as const) {
      const stock = residentialUnits({
        ...stockInput,
        ownerResidents: owner,
        renterResidents: renter,
      });
      assert.equal(
        stock.units,
        Math.round(30 / REAL_ESTATE_RULES.residentsPerUnit),
      );
      assert.equal(sumStates(stock.states), stock.units);
      for (const state of UNIT_STATES)
        assert.ok(
          Number.isInteger(stock.states[state]) && stock.states[state] >= 0,
        );
      if (owner > 0)
        assert.ok(
          stock.states.owner_occupied > 0,
          "a unit with any owner resident is occupied",
        );
    }
    const partly = residentialUnits({
      ...stockInput,
      ownerResidents: 2.5,
      renterResidents: 5,
    });
    assert.deepEqual(
      [
        partly.states.owner_occupied,
        partly.states.rented,
        partly.states.listed_for_rent + partly.states.listed_for_sale,
      ],
      [1, 2, 9],
    );
    assert.equal(partly.states.listed_for_rent, Math.round(9 * 0.6));
    assert.equal(
      residentialUnits({ ...stockInput, available: false, renterResidents: 5 })
        .states.unavailable,
      10,
    );
    assert.equal(
      residentialUnits({ ...stockInput, marketable: false }).states.vacant,
      12,
    );
    assert.equal(partly.unitType, "standard");
    assert.equal(partly.quality, "premium");
    assert.equal(
      residentialUnits({ ...stockInput, intensity: "high", condition: 20 })
        .quality,
      "basic",
    );
  });

  test("7R.1 property transfers reconcile buyer, seller and ledger; history is never replayed", () => {
    const registry = new RealEstateRegistry();
    registry.registerOwner("owner:a", "landlord");
    registry.adoptHistory(1);
    assert.equal(
      registry.postTransactions(
        [tx(1, "owner:b", "owner:a", 500)],
        () => "household",
      ),
      0,
      "adopted history is not posted",
    );
    assert.equal(
      registry.postTransactions(
        [
          tx(1, "owner:b", "owner:a", 500),
          tx(2, "investor:1", "owner:a", 1000),
        ],
        () => "institutional",
      ),
      1,
    );
    const buyer = registry.ownerView("investor:1")!;
    const seller = registry.ownerView("owner:a")!;
    assert.equal(buyer.kind, "institutional");
    assert.equal(seller.kind, "landlord", "a registered owner keeps its kind");
    assert.equal(
      buyer.debt,
      1000 * (1 + REAL_ESTATE_RULES.transferTaxRate),
      "lenders finance the price and the transfer tax",
    );
    assert.equal(buyer.cash, 0);
    assert.equal(seller.cash, 1000);
    assert.equal(registry.ledgerTotalCents(), 0);
    // The investor sells on: proceeds repay its debt first.
    registry.postTransactions(
      [tx(3, "owner:c", "investor:1", 1500)],
      () => "household",
    );
    const resold = registry.ownerView("investor:1")!;
    assert.equal(resold.debt, 0);
    assert.equal(resold.cash, 1500 - 1010);
    assert.equal(registry.ledgerTotalCents(), 0);
    assert.equal(registry.summary().transfers, 2);
    assert.equal(registry.summary().transferTaxes, 25);
    const restored = new RealEstateRegistry();
    restored.restore(structuredClone(registry.snapshot()));
    assert.deepEqual(restored.snapshot(), registry.snapshot());
    const unbalanced = structuredClone(registry.snapshot()) as unknown as {
      balances: { municipal: number };
    };
    unbalanced.balances.municipal += 1;
    assert.throws(
      () => new RealEstateRegistry().restore(unbalanced as never),
      /does not balance/,
    );
    const badKind = structuredClone(registry.snapshot()) as unknown as {
      owners: { kind: string }[];
    };
    badKind.owners[0]!.kind = "pirate";
    assert.throws(
      () => new RealEstateRegistry().restore(badKind as never),
      /owner kind/,
    );
    assert.throws(
      () => registry.assertBoundTo([tx(1, "a", "b", 1)]),
      /does not hold/,
    );
  });

  test("7R.1 owner kinds come from the buyer id prefix and persist across save and load", () => {
    const core = buildBoundaryConnectedMixedUseCity();
    core.step(1000);
    const holdings = [...core.propertyMarket.snapshot().holdings].sort((a, b) =>
      a.parcelId.localeCompare(b.parcelId),
    );
    assert.ok(holdings.length > 0);
    const buyers = [
      ["firm:buyer", "firm"],
      ["investor:buyer", "institutional"],
      ["landlord:buyer", "landlord"],
      ["municipal:buyer", "government"],
    ] as const;
    let sellerId = holdings[0]!.ownerId;
    for (const [buyerId] of buyers) {
      core.propertyMarket.transact({
        tick: core.clock.tick,
        parcelIds: [holdings[0]!.parcelId],
        buyerId,
        sellerId,
        purpose: "sale",
        price: 10_000,
        landValue: 4_000,
        improvementValue: 6_000,
      });
      sellerId = buyerId;
    }
    core.step(REAL_ESTATE_RULES.cadenceTicks);
    for (const [buyerId, kind] of buyers)
      assert.equal(
        core.realEstate.kindOf(buyerId),
        kind,
        `${buyerId} is a ${kind}`,
      );
    assert.equal(core.classifyOwner("city"), "government");
    assert.equal(core.classifyOwner("developer:buyer"), "developer");
    assert.equal(core.classifyOwner("household:buyer"), "household");
    assert.equal(
      core.classifyOwner("industrial_specialist"),
      "developer",
      "a seeded developer keeps its kind from the developer market",
    );
    assert.throws(
      () => core.classifyOwner("pirate:buyer"),
      /unrecognized property owner id/,
    );
    const save = serializeCore(core);
    const restored = hydrateCore(structuredClone(save));
    for (const [buyerId, kind] of buyers)
      assert.equal(
        restored.realEstate.kindOf(buyerId),
        kind,
        `${buyerId} keeps its kind after save and load`,
      );
    assert.deepEqual(serializeCore(restored), save);
  });

  test("7R live city registers every holder, posts real sales, and saves the ledger", () => {
    const core = buildBoundaryConnectedMixedUseCity();
    core.step(1000);
    const holdings = core.propertyMarket.snapshot().holdings;
    assert.ok(holdings.length > 0);
    for (const holding of holdings)
      assert.ok(
        OWNER_KINDS.includes(core.realEstate.kindOf(holding.ownerId)!),
        `${holding.ownerId} is a registered owner`,
      );
    for (const stock of core.residentialUnitStock())
      assert.equal(sumStates(stock.states), stock.units);
    // A sale recorded in the property market posts to the ledger on the next registry pass.
    const holding = [...holdings].sort((a, b) =>
      a.parcelId.localeCompare(b.parcelId),
    )[0]!;
    core.propertyMarket.transact({
      tick: core.clock.tick,
      parcelIds: [holding.parcelId],
      buyerId: "investor:test",
      sellerId: holding.ownerId,
      purpose: "sale",
      price: 250_000,
      landValue: 100_000,
      improvementValue: 150_000,
    });
    core.step(REAL_ESTATE_RULES.cadenceTicks);
    assert.equal(core.realEstate.summary().transfers, 1);
    assert.equal(core.realEstate.ownerView(holding.ownerId)!.cash, 250_000);
    assert.equal(core.realEstate.kindOf("investor:test"), "institutional");
    assert.equal(core.realEstate.ledgerTotalCents(), 0);
    const html = new LandHousingPanel().render(
      core.landHousingMarketSnapshot,
      core.housingChoiceSnapshot,
      core.housingTenureSnapshot,
      core.housingRelocationSnapshot,
      core.redevelopmentPressureSnapshot,
      core.redevelopmentExecutionSnapshot,
      {
        ...core.realEstate.summary(),
        units: core.residentialUnitStock(),
        owners: core.realEstate.kindCounts(),
      },
    );
    assert.ok(
      html.includes("Housing units") && html.includes("Property transfers"),
    );

    const save = serializeCore(core);
    assert.equal(save.saveVersion, 34);
    assert.equal(save.realEstate.transfers, 1);
    const restored = hydrateCore(structuredClone(save));
    assert.deepEqual(serializeCore(restored), save);
    core.step(300);
    restored.step(300);
    assert.deepEqual(serializeCore(restored), serializeCore(core));

    // V13 migration: holders become zero-balance owners; the recorded sale is adopted, not replayed.
    const migrated = hydrateCore(structuredClone(serializeCoreV13(core)));
    assert.equal(migrated.realEstate.summary().transfers, 0);
    assert.equal(migrated.realEstate.summary().lastPostedTransaction, 1);
    for (const owner of migrated.realEstate.snapshot().owners) {
      assert.equal(owner.cash, 0);
      assert.equal(owner.debt, 0);
    }
    for (const item of migrated.propertyMarket.snapshot().holdings)
      assert.ok(migrated.realEstate.kindOf(item.ownerId));
    const ahead = structuredClone(save) as unknown as {
      realEstate: { lastPostedTransaction: number };
    };
    ahead.realEstate.lastPostedTransaction = 99;
    assert.throws(() => hydrateCore(ahead), /does not hold/);
  });
}

// ---- 7R Real Estate slice 2: rental market (7R.3) and for-sale market (7R.4).
import {
  PropertyMarkets,
  type BuildingUnits,
  type MarketBuildingInput,
} from "../src/simulation/development/PropertyMarketSystem.ts";
import { PROPERTY_MARKET_RULES } from "../src/data/economy.ts";
import { serializeCoreV14 } from "../src/save/save.ts";
import { inspectCell } from "../src/ui/Inspector.ts";
{
  const units = (
    rented: number,
    forRent: number,
    owned: number,
    forSale: number,
  ): BuildingUnits => ({
    buildingId: "b1",
    unitType: "standard",
    quality: "standard",
    units: rented + forRent + owned + forSale,
    states: {
      owner_occupied: owned,
      rented,
      listed_for_rent: forRent,
      listed_for_sale: forSale,
      vacant: 0,
      unavailable: 0,
    },
  });
  const input = (
    stock: BuildingUnits,
    postedRent = 1000,
    impliedPricePerUnit = 100_000,
  ): MarketBuildingInput => ({
    stock,
    postedRent,
    impliedPricePerUnit,
    ownerId: "landlord:b1",
  });
  const ledger = () => {
    const registry = new RealEstateRegistry();
    registry.registerOwner("landlord:b1", "landlord");
    return registry;
  };

  test("7R.3 landlords cut rents into vacancy, raise them in a tight market, within bounds", () => {
    const slack = new PropertyMarkets();
    const registry = ledger();
    slack.clear([input(units(4, 6, 0, 0))], 0, registry);
    assert.equal(slack.rentPremium("b1"), 1, "first sight lists at appraisal");
    assert.equal(
      registry.ownerView("landlord:b1")!.cash,
      0,
      "first sight collects nothing and signs no leases",
    );
    let previous = 1;
    for (let cycle = 1; cycle <= 40; cycle++) {
      slack.clear([input(units(4, 6, 0, 0))], cycle, registry);
      const premium = slack.rentPremium("b1");
      assert.ok(premium <= previous);
      previous = premium;
    }
    assert.equal(previous, PROPERTY_MARKET_RULES.minPremium);
    assert.equal(
      registry.ownerView("landlord:b1")!.cash,
      40 * 4 * 1000,
      "rent roll is rented units times posted rent",
    );
    assert.equal(slack.summary().leasesSigned, 0);

    const tight = new PropertyMarkets();
    const second = ledger();
    tight.clear([input(units(5, 5, 0, 0))], 0, second);
    tight.clear([input(units(10, 0, 0, 0))], 1, second);
    assert.equal(
      tight.rentPremium("b1"),
      1 + PROPERTY_MARKET_RULES.tightMarketRaise,
    );
    assert.equal(tight.summary().leasesSigned, 5);
    for (let cycle = 2; cycle < 80; cycle++)
      tight.clear([input(units(10, 0, 0, 0))], cycle, second);
    assert.equal(tight.rentPremium("b1"), PROPERTY_MARKET_RULES.maxPremium);
    // Inside the healthy vacancy band the posted rent holds.
    const steady = new PropertyMarkets();
    steady.clear([input(units(19, 1, 0, 0))], 0, ledger());
    steady.clear([input(units(19, 1, 0, 0))], 1, ledger());
    assert.equal(steady.rentPremium("b1"), 1);
    assert.equal(second.ledgerTotalCents(), 0);
  });

  test("7R.4 home sales settle between offer and reservation, feed comparables and the index", () => {
    const market = new PropertyMarkets();
    const registry = ledger();
    market.clear([input(units(0, 0, 0, 4))], 0, registry);
    market.clear([input(units(0, 0, 2, 2))], 1, registry);
    // Half the for-sale stock is still listed: the offer (87.5%) is under the seller's 90% reservation.
    const summary = market.summary();
    assert.equal(summary.homesSold, 2);
    assert.equal(summary.saleVolume, 2 * 0.9 * 100_000);
    assert.equal(registry.ownerView("landlord:b1")!.cash, 180_000);
    assert.equal(registry.ledgerTotalCents(), 0);
    // One comparable carries 1/8 weight; the rest leans on appraisal.
    const weight = 1 / PROPERTY_MARKET_RULES.comparablesForFullWeight;
    assert.equal(
      summary.priceIndex,
      Math.round((weight * 0.9 + (1 - weight)) * 10_000) / 10_000,
    );
    assert.equal(summary.comparables, 1);
    const view = market.listingView("b1", 100_000)!;
    assert.equal(view.sales, 2);
    assert.ok(
      view.pricePremium < 1,
      "a building with half its homes unsold trims its asking price",
    );
    // Comparables are a bounded ring; the index stays within its bounds.
    for (let cycle = 2; cycle < 200; cycle++)
      market.clear([input(units(0, 0, cycle, 1))], cycle, registry);
    assert.equal(
      market.summary().comparables,
      PROPERTY_MARKET_RULES.comparablesKept,
    );
    assert.ok(
      market.summary().priceIndex >= PROPERTY_MARKET_RULES.minPriceIndex &&
        market.summary().priceIndex <= PROPERTY_MARKET_RULES.maxPriceIndex,
    );
    assert.equal(registry.ledgerTotalCents(), 0);
    // A demolished building's listing is dropped.
    market.clear([], 300, registry);
    assert.equal(market.summary().listings, 0);
  });

  test("7R.4 ownerless sales move no proceeds and count no sale volume", () => {
    const market = new PropertyMarkets();
    const registry = ledger();
    market.clear(
      [{ ...input(units(0, 0, 0, 4)), ownerId: undefined }],
      0,
      registry,
    );
    const sales = market.clear(
      [{ ...input(units(0, 0, 2, 2)), ownerId: undefined }],
      1,
      registry,
    );
    // No owner collects, so no proceeds move and no sale is recorded anywhere:
    // saleVolume must equal the ledger proceeds actually moved (zero).
    assert.deepEqual(
      sales,
      [],
      "an ownerless sale is not returned for mortgage financing",
    );
    assert.equal(registry.ownerView("landlord:b1")!.cash, 0);
    const summary = market.summary();
    assert.equal(summary.homesSold, 0);
    assert.equal(summary.saleVolume, registry.ownerView("landlord:b1")!.cash);
    assert.equal(summary.comparables, 0);
    assert.equal(summary.priceIndex, 1, "no comparable feeds the index");
    assert.equal(market.listingView("b1", 100_000)!.sales, 0);
    assert.equal(registry.ledgerTotalCents(), 0);
    // The same building with an owner counts its next sale, and the volume
    // recorded is exactly the proceeds the ledger moved to that owner.
    market.clear([input(units(0, 0, 4, 0))], 2, registry);
    assert.equal(market.summary().homesSold, 2);
    assert.equal(
      market.summary().saleVolume,
      registry.ownerView("landlord:b1")!.cash,
    );
    assert.ok(market.summary().saleVolume > 0);
    assert.equal(registry.ledgerTotalCents(), 0);
  });

  test("7R.3/7R.4 market snapshots round-trip and reject forged values", () => {
    const market = new PropertyMarkets();
    const registry = ledger();
    market.clear([input(units(2, 3, 1, 2))], 0, registry);
    market.clear([input(units(4, 1, 2, 1))], 1, registry);
    const restored = new PropertyMarkets();
    restored.restore(structuredClone(market.snapshot()));
    assert.deepEqual(restored.snapshot(), market.snapshot());
    const forged = structuredClone(market.snapshot()) as unknown as {
      listings: { rentPremium: number }[];
    };
    forged.listings[0]!.rentPremium = 99_999;
    assert.throws(
      () => new PropertyMarkets().restore(forged as never),
      /rent premium/,
    );
    const index = structuredClone(market.snapshot()) as unknown as {
      priceIndex: number;
    };
    index.priceIndex = 0;
    assert.throws(
      () => new PropertyMarkets().restore(index as never),
      /price index/,
    );
    const fractional = structuredClone(market.snapshot()) as unknown as {
      rentCollected: number;
    };
    fractional.rentCollected = 0.5;
    assert.throws(
      () => new PropertyMarkets().restore(fractional as never),
      /rent collected/,
    );
  });

  test("7R live markets post rents, sell homes, save and migrate V14 without inventing history", () => {
    const core = buildBoundaryConnectedMixedUseCity();
    core.step(1500);
    const summary = core.propertyMarkets.summary();
    assert.ok(summary.listings > 0);
    assert.ok(
      summary.leasesSigned + summary.homesSold > 0,
      "the growing city signs leases or sells homes",
    );
    assert.equal(core.realEstate.ledgerTotalCents(), 0);
    // The inspector shows the building's listing; the housing panel shows both markets.
    const stock = core.residentialUnitStock()[0]!;
    const building = core.buildings.getById(stock.buildingId)!;
    const lines = inspectCell(core, building.x, building.y).lines.join("\n");
    assert.ok(
      lines.includes("Posted rent") && lines.includes("Asking price"),
      lines,
    );
    const html = new LandHousingPanel().render(
      core.landHousingMarketSnapshot,
      core.housingChoiceSnapshot,
      core.housingTenureSnapshot,
      core.housingRelocationSnapshot,
      core.redevelopmentPressureSnapshot,
      core.redevelopmentExecutionSnapshot,
      {
        ...core.realEstate.summary(),
        units: core.residentialUnitStock(),
        owners: core.realEstate.kindCounts(),
        markets: summary,
      },
    );
    assert.ok(html.includes("Rental market") && html.includes("Home sales"));

    const save = serializeCore(core);
    assert.equal(save.saveVersion, 34);
    assert.equal(save.gameVersion, "0.34.0-alternate-feeder-isolation");
    assert.deepEqual(save.propertyMarkets, core.propertyMarkets.snapshot());
    const restored = hydrateCore(structuredClone(save));
    assert.deepEqual(serializeCore(restored), save);
    core.step(400);
    restored.step(400);
    assert.deepEqual(serializeCore(restored), serializeCore(core));

    const migrated = hydrateCore(structuredClone(serializeCoreV14(core)));
    assert.equal(migrated.propertyMarkets.summary().listings, 0);
    migrated.step(REAL_ESTATE_RULES.cadenceTicks);
    const first = migrated.propertyMarkets.summary();
    assert.ok(first.listings > 0);
    assert.equal(
      first.leasesSigned + first.homesSold,
      0,
      "occupancy found on migration is not counted as new leases or sales",
    );
    const forged = structuredClone(save) as unknown as {
      propertyMarkets: unknown;
    };
    forged.propertyMarkets = 7;
    assert.throws(
      () => hydrateCore(forged),
      /propertyMarkets must be an object/,
    );
  });
}

// ---- 7R slice 3: mortgages and household finance (7R.5).
import {
  MortgageBook,
  amortizedPayment,
  carryingCost,
  underwrite,
  type HomeSale,
} from "../src/simulation/development/PropertyMarketSystem.ts";
import { MORTGAGE_RULES } from "../src/data/economy.ts";
import { HOUSING_BAND_PROFILES } from "../src/simulation/housing/HousingEconomics.ts";
import { serializeCoreV15 } from "../src/save/save.ts";
{
  const book = () => ({
    book: new MortgageBook(),
    ledger: new RealEstateRegistry(),
  });
  const sale = (price: number, units = 1, buildingId = "b1"): HomeSale => ({
    buildingId,
    units,
    pricePerUnit: price * 100,
  });
  const cycle = (
    b: MortgageBook,
    ledger: RealEstateRegistry,
    sales: readonly HomeSale[],
    owned: number,
    mix = { lower: 0, middle: 1, upper: 0 },
    tick = 0,
  ) =>
    b.cycle({
      tick,
      marketRate: 0.045,
      sales,
      ownedHomes: new Map([["b1", owned]]),
      buyerMix: mix,
      ledger,
    });

  test("7R.5 underwriting weighs down payment, income, debt service, rate and loan-to-value", () => {
    const upper = underwrite("upper", 200_000, 0.045);
    assert.ok(upper.qualified);
    assert.ok(
      Math.abs(upper.loan - 160_000) < 1e-6,
      "upper-income buyers borrow their 80% target",
    );
    assert.ok(
      Math.abs(upper.rate - (0.045 + MORTGAGE_RULES.baseSpread)) < 1e-12,
      "no high loan-to-value premium at 80%",
    );
    const middle = underwrite("middle", 100_000, 0.045);
    assert.ok(middle.qualified);
    assert.ok(
      Math.abs(
        middle.rate -
          (0.045 +
            MORTGAGE_RULES.baseSpread +
            MORTGAGE_RULES.highLoanToValueSpread),
      ) < 1e-12,
      "a 90% loan pays the high loan-to-value premium",
    );
    // An expensive home: debt-to-income caps the loan, and the down payment outruns lower-income savings.
    const lower = underwrite("lower", 200_000, 0.045);
    assert.equal(lower.qualified, false);
    assert.ok(
      lower.payment + lower.carrying <=
        HOUSING_BAND_PROFILES.lower.monthlyIncome *
          MORTGAGE_RULES.maxDebtToIncome +
          1e-6,
    );
    assert.ok(
      lower.downPayment >
        HOUSING_BAND_PROFILES.lower.monthlyIncome *
          MORTGAGE_RULES.savingsMonths.lower,
    );
    const starter = underwrite("lower", 30_000, 0.045);
    assert.ok(starter.qualified);
    assert.ok(
      Math.abs(starter.loan / 30_000 - MORTGAGE_RULES.targetLoanToValue.lower) <
        1e-9,
    );
    // A higher rate shrinks what the same income can borrow.
    assert.ok(
      underwrite("middle", 400_000, 0.09).loan <
        underwrite("middle", 400_000, 0.03).loan,
    );
    const carry = carryingCost(120_000);
    assert.ok(
      Math.abs(
        carry.propertyTax +
          carry.insurance +
          carry.maintenance -
          (120_000 * 0.015) / 12,
      ) < 1e-9,
      "owner carrying costs match the V7 1.5% rate",
    );
    assert.ok(Math.abs(amortizedPayment(1200, 0, 12) - 100) < 1e-12);
  });

  test("7R.5 the mortgage book finances sales, falls back up the income bands, and balances the ledger", () => {
    const { book: b, ledger } = book();
    cycle(b, ledger, [sale(200_000, 3)], 3, { lower: 1, middle: 1, upper: 1 });
    const first = b.summary();
    // The lower-income buyer cannot finance a $200k home and gives way to a middle-income buyer.
    assert.equal(first.rejectedApplications.lower, 1);
    assert.equal(first.originated, 3);
    assert.equal(first.activeLoans, 3);
    assert.equal(first.cashPurchases, 0);
    assert.equal(ledger.ledgerTotalCents(), 0);
    assert.equal(
      b.outstandingCents(),
      Math.round(first.originatedVolume * 100),
    );
    // A home no band can finance is bought with cash.
    const { book: cash, ledger: cashLedger } = book();
    cycle(cash, cashLedger, [sale(5_000_000)], 1);
    assert.equal(cash.summary().cashPurchases, 1);
    assert.equal(cash.summary().activeLoans, 0);
    assert.deepEqual(cash.summary().rejectedApplications, {
      lower: 0,
      middle: 1,
      upper: 1,
    });
    // Monthly service amortizes; owners leaving pay off the newest loans.
    const before = b.outstandingCents();
    cycle(b, ledger, [], 3, { lower: 1, middle: 1, upper: 1 }, 1);
    assert.ok(b.outstandingCents() < before);
    assert.ok(b.summary().interestPaid > 0);
    cycle(b, ledger, [], 1, { lower: 1, middle: 1, upper: 1 }, 2);
    assert.equal(b.summary().activeLoans, 1);
    assert.equal(b.summary().prepaid, 2);
    assert.equal(ledger.ledgerTotalCents(), 0);
    // A loan is fully repaid at the end of its term.
    const { book: small, ledger: smallLedger } = book();
    cycle(small, smallLedger, [sale(20_000)], 1);
    for (let month = 1; month <= MORTGAGE_RULES.termMonths; month++)
      cycle(small, smallLedger, [], 1, undefined, month);
    assert.equal(small.summary().activeLoans, 0);
    assert.ok(
      Math.abs(
        small.summary().principalRepaid - small.summary().originatedVolume,
      ) < 1e-9,
    );
    assert.equal(smallLedger.ledgerTotalCents(), 0);
    // The owner cost view breaks out financing, tax, insurance and upkeep.
    const cost = b.ownerCost("b1", 200_000);
    assert.equal(cost.loans, 1);
    assert.ok(cost.financing > 0);
    assert.ok(
      Math.abs(
        cost.total -
          (cost.financing +
            cost.propertyTax +
            cost.insurance +
            cost.maintenance),
      ) < 1e-9,
    );
  });

  test("REA-03 mortgage equity separates underwater, above-policy and unavailable appraisals", () => {
    const { book: b, ledger } = book();
    b.cycle({
      tick: 1,
      marketRate: 0.045,
      sales: [sale(90_000)],
      ownedHomes: new Map([["b1", 1]]),
      buyerMix: { lower: 0, middle: 1, upper: 0 },
      ledger,
    });
    const before = b.snapshot();
    const loan = before.loans[0]!;
    assert.ok(loan);
    const balance = loan.balance / 100;
    assert.deepEqual(b.equityExposure("other", balance), {
      loans: 0,
      status: "no-loans",
    });
    assert.deepEqual(b.equityExposure("b1", NaN), {
      loans: 1,
      status: "appraisal-unavailable",
    });
    const even = b.equityExposure("b1", balance);
    assert.equal(even.status, "measured");
    if (even.status !== "measured") return;
    assert.equal(even.aboveUnderwritingLimit, 1);
    assert.equal(even.underwater, 0);
    assert.equal(even.estimatedEquity, 0);
    const stressed = b.equityExposure("b1", balance / 2);
    assert.equal(stressed.status, "measured");
    if (stressed.status !== "measured") return;
    assert.equal(stressed.underwater, 1);
    assert.equal(stressed.estimatedEquity, -balance / 2);
    assert.deepEqual(b.snapshot(), before);

    const restored = new MortgageBook();
    restored.restore(before);
    assert.deepEqual(restored.equityExposure("b1", balance / 2), stressed);
    b.payOffBuilding("b1", ledger);
    assert.deepEqual(b.equityExposure("b1", balance), {
      loans: 0,
      status: "no-loans",
    });
  });

  test("REA-03 refinances only a current beneficial quote and never extends payoff", () => {
    const { book: b, ledger } = book();
    const ownedHomes = new Map([["b1", 1]]);
    const buyerMix = { lower: 0, middle: 1, upper: 0 };
    const inputs = { ownedHomes, buyerMix, ledger };
    b.cycle({ ...inputs, tick: 1, marketRate: 0.085, sales: [sale(90_000)] });
    for (let month = 1; month <= 60; month++)
      b.cycle({ ...inputs, tick: month + 1, marketRate: 0.085, sales: [] });
    const original = b.snapshot();
    const loan = original.loans[0]!;
    const currentLedger = ledger.snapshot();

    assert.equal(
      b.quoteRefinance("b1", loan.loanId, 50_000, 0.045)?.eligible,
      false,
    );
    assert.equal(
      b.quoteRefinance("b1", loan.loanId, 90_000, 0.085)?.eligible,
      false,
    );
    assert.equal(
      b.quoteRefinance("wrong-building", loan.loanId, 90_000, 0.045),
      undefined,
    );
    const quote = b.quoteRefinance("b1", loan.loanId, 90_000, 0.045);
    assert.ok(quote?.eligible);
    assert.ok(quote.newMonthlyPayment < quote.currentMonthlyPayment);
    assert.ok(quote.interestSaved > 0);
    assert.ok(
      quote.payoffMonths <= MORTGAGE_RULES.termMonths - loan.monthsPaid,
    );
    assert.equal(b.refinance(quote, 90_000, 0.047, 62, ledger).ok, false);
    assert.deepEqual(
      b.snapshot(),
      original,
      "no stale quote changes loan state",
    );
    assert.deepEqual(ledger.snapshot(), currentLedger);
    assert.equal(b.refinance(quote, 90_000, 0.045, 62, ledger).ok, true);

    const after = b.snapshot();
    assert.equal(after.loans.length, 1);
    assert.notEqual(after.loans[0]?.loanId, loan.loanId);
    assert.equal(after.loans[0]?.principal, loan.balance);
    assert.equal(after.loans[0]?.balance, loan.balance);
    assert.equal(
      after.originated,
      original.originated,
      "this is not a new home sale",
    );
    assert.equal(
      after.originatedVolume - after.principalRepaid,
      b.outstandingCents(),
    );
    assert.deepEqual(
      ledger.snapshot(),
      currentLedger,
      "matched runoff and funding do not create cash",
    );
    assert.equal(b.refinance(quote, 90_000, 0.045, 62, ledger).ok, false);

    const reloaded = book();
    reloaded.book.restore(structuredClone(after));
    reloaded.ledger.restore(structuredClone(ledger.snapshot()));
    const retained = book();
    retained.book.restore(original);
    retained.ledger.restore(currentLedger);
    for (let month = 1; month <= quote.payoffMonths; month++) {
      const common = {
        tick: 62 + month,
        marketRate: 0.045,
        sales: [],
        ownedHomes,
        buyerMix,
      };
      b.cycle({ ...common, ledger });
      reloaded.book.cycle({ ...common, ledger: reloaded.ledger });
      retained.book.cycle({ ...common, ledger: retained.ledger });
    }
    assert.equal(b.outstandingCents(), 0);
    assert.deepEqual(reloaded.book.snapshot(), b.snapshot());
    assert.deepEqual(reloaded.ledger.snapshot(), ledger.snapshot());
    assert.equal(ledger.ledgerTotalCents(), 0);
    assert.ok(
      b.snapshot().interestPaid < retained.book.snapshot().interestPaid,
    );
  });

  test("REA-03 loan list defers quotes and pages in existing stable book order", () => {
    const { book: b, ledger } = book();
    b.cycle({
      tick: 1,
      marketRate: 0.085,
      sales: [sale(90_000, 29)],
      ownedHomes: new Map([["b1", 29]]),
      buyerMix: { lower: 0, middle: 0, upper: 29 },
      ledger,
    });
    const before = b.snapshot();
    const unopened = b.refinanceQuotePage("b1", 90_000, 0.045, 0, false);
    assert.equal(unopened.total, 29);
    assert.deepEqual(unopened.quotes, []);
    const middle = b.refinanceQuotePage("b1", 90_000, 0.045, 1, true);
    assert.equal(middle.pageCount, 3);
    assert.deepEqual(
      middle.quotes.map((row) => row.loanId),
      before.loans.slice(12, 24).map((row) => row.loanId),
    );
    const last = b.refinanceQuotePage("b1", 90_000, 0.045, 1000, true);
    assert.equal(last.page, 2);
    assert.equal(last.quotes.length, 5);
    assert.deepEqual(b.snapshot(), before);
  });

  test("7R.5 mortgage snapshots round-trip and reject forged loans", () => {
    const { book: b, ledger } = book();
    cycle(b, ledger, [sale(90_000, 2)], 2);
    cycle(b, ledger, [], 2, undefined, 1);
    const restored = new MortgageBook();
    restored.restore(structuredClone(b.snapshot()));
    assert.deepEqual(restored.snapshot(), b.snapshot());
    const over = structuredClone(b.snapshot()) as unknown as {
      loans: { balance: number; principal: number }[];
    };
    over.loans[0]!.balance = over.loans[0]!.principal + 1;
    assert.throws(() => new MortgageBook().restore(over as never), /balance/);
    const dup = structuredClone(b.snapshot()) as unknown as {
      loans: { loanId: string }[];
    };
    dup.loans[1]!.loanId = dup.loans[0]!.loanId;
    assert.throws(() => new MortgageBook().restore(dup as never), /loan id/);
    const band = structuredClone(b.snapshot()) as unknown as {
      loans: { band: string }[];
    };
    band.loans[0]!.band = "royal";
    assert.throws(() => new MortgageBook().restore(band as never), /band/);
    // A payment below the first month's interest would negative-amortize: balance grows
    // past principal in service and the loan then fails its own restore balance check.
    const underpaid = structuredClone(b.snapshot()) as unknown as {
      loans: { payment: number }[];
    };
    underpaid.loans[0]!.payment = 1;
    assert.throws(
      () => new MortgageBook().restore(underpaid as never),
      /payment/,
    );
  });

  test("REA-03 city applies the current property quote without changing title or municipal cash", () => {
    const core = buildBoundaryConnectedMixedUseCity();
    core.step(1500);
    const home = core
      .residentialUnitStock()
      .find((row) => row.states.owner_occupied > 0);
    assert.ok(home);
    const building = core.buildings.getById(home.buildingId);
    assert.ok(building);
    const appraisal =
      core.housingTenureSnapshot.byBuilding[home.buildingId]
        ?.impliedPurchasePrice;
    assert.ok(appraisal && appraisal > 0);
    core.mortgages.payOffBuilding(home.buildingId, core.realEstate);
    const marketRate = core.housingTenureSnapshot.marketInterestRate;
    core.mortgages.cycle({
      tick: core.clock.tick,
      marketRate: marketRate + 0.05,
      sales: [
        sale(Math.min(60_000, Math.round(appraisal)), 1, home.buildingId),
      ],
      ownedHomes: new Map(
        core
          .residentialUnitStock()
          .map((row) => [row.buildingId, row.states.owner_occupied]),
      ),
      buyerMix: { lower: 0, middle: 0, upper: 1 },
      ledger: core.realEstate,
    });
    const before = serializeCore(core);
    const offers = core.mortgageRefinancePageAt(
      building.x,
      building.y,
      0,
      true,
    ).quotes;
    const offer = offers.find((row) => row.eligible);
    assert.ok(offer?.eligible);
    assert.deepEqual(
      serializeCore(core),
      before,
      "quote collection is read-only",
    );
    const unchanged = core.refinanceMortgageAt(-1, -1, offer);
    assert.equal(unchanged.ok, false);
    assert.deepEqual(serializeCore(core), before);
    assert.equal(
      core.refinanceMortgageAt(building.x, building.y, offer).ok,
      true,
    );
    const after = serializeCore(core);
    assert.equal(after.saveVersion, before.saveVersion);
    assert.notDeepEqual(after.mortgages, before.mortgages);
    assert.deepEqual({ ...after, mortgages: before.mortgages }, before);
    const resumed = hydrateCore(structuredClone(after));
    assert.deepEqual(serializeCore(resumed), after);
    core.step(55);
    resumed.step(55);
    assert.deepEqual(serializeCore(core), serializeCore(resumed));
  });

  test("7R.5 live city finances home sales, saves as V16 and migrates owners as debt-free", () => {
    const core = buildBoundaryConnectedMixedUseCity();
    core.step(1500);
    const summary = core.mortgages.summary();
    assert.ok(
      summary.originated + summary.cashPurchases > 0,
      "every live home sale is financed or paid in cash",
    );
    assert.equal(
      summary.originated + summary.cashPurchases,
      core.propertyMarkets.summary().homesSold,
    );
    assert.equal(core.realEstate.ledgerTotalCents(), 0);
    const owned = core
      .residentialUnitStock()
      .find((stock) => stock.states.owner_occupied > 0)!;
    const building = core.buildings.getById(owned.buildingId)!;
    const lines = inspectCell(core, building.x, building.y).lines.join("\n");
    assert.ok(
      lines.includes("Mortgages:") && lines.includes("Owner cost per month"),
      lines,
    );
    const html = new LandHousingPanel().render(
      core.landHousingMarketSnapshot,
      core.housingChoiceSnapshot,
      core.housingTenureSnapshot,
      core.housingRelocationSnapshot,
      core.redevelopmentPressureSnapshot,
      core.redevelopmentExecutionSnapshot,
      {
        ...core.realEstate.summary(),
        units: core.residentialUnitStock(),
        owners: core.realEstate.kindCounts(),
        mortgages: summary,
      },
    );
    assert.ok(html.includes("Mortgages") && html.includes("Loans turned down"));

    const save = serializeCore(core);
    assert.equal(save.saveVersion, 34);
    assert.equal(save.gameVersion, "0.34.0-alternate-feeder-isolation");
    assert.deepEqual(save.mortgages, core.mortgages.snapshot());
    const restored = hydrateCore(structuredClone(save));
    assert.deepEqual(serializeCore(restored), save);
    core.step(400);
    restored.step(400);
    assert.deepEqual(serializeCore(restored), serializeCore(core));

    const migrated = hydrateCore(structuredClone(serializeCoreV15(core)));
    assert.equal(
      migrated.mortgages.summary().activeLoans,
      0,
      "homes owned before mortgages existed carry no invented debt",
    );
    migrated.step(REAL_ESTATE_RULES.cadenceTicks);
    assert.equal(migrated.realEstate.ledgerTotalCents(), 0);
    const forged = structuredClone(save) as unknown as { mortgages: unknown };
    forged.mortgages = [];
    assert.throws(() => hydrateCore(forged), /mortgage/);
  });
}

// ---- 7R slice 4: developer finance, lenders and contractors (7R.6, 7R.7).
import {
  DevelopmentFinanceBook,
  constructionBoom,
  crewsFor,
  type DevelopmentFinanceInput,
} from "../src/simulation/development/PropertyMarketSystem.ts";
import { DEVELOPMENT_FINANCE_RULES } from "../src/data/economy.ts";
import { serializeCoreV16 } from "../src/save/save.ts";
import type {
  DevelopmentAward,
  DevelopmentFeasibilityResult,
} from "../src/simulation/development/DevelopmentTypes.ts";
{
  const opportunity = (hard: number, noi: number, value = hard * 4) =>
    ({
      lotId: "lot",
      definitionId: "def",
      landValue: 100_000,
      hardConstructionCost: hard,
      softCosts: hard * 0.15,
      sitePreparationCost: 20_000,
      netOperatingIncome: noi,
      capRate: 0.065,
      stabilizedValue: value,
    }) as unknown as DevelopmentFeasibilityResult;
  let serial = 0;
  const input = (
    hard: number,
    noi: number,
    options: {
      tick?: number;
      capital?: number;
      leverage?: number;
      requiredEquity?: number;
    } = {},
  ): DevelopmentFinanceInput => {
    const tick = options.tick ?? 0;
    serial += 1;
    const award = {
      awardId: `development:${serial}`,
      buildingId: `building:${serial}`,
      developerId: "local_builder",
      awardTick: tick,
      completionTick: tick + 200,
      requiredEquity: options.requiredEquity ?? hard,
    } as unknown as DevelopmentAward;
    return {
      award,
      opportunity: opportunity(hard, noi),
      constructionTicks: 200,
      marketRate: 0.045,
      developerLeverage: options.leverage ?? 0.65,
      developerCapital: options.capital ?? 1_000_000,
    };
  };

  test("7R.6 a financed project carries a complete pro forma", () => {
    const book = new DevelopmentFinanceBook();
    const decision = book.underwrite(input(300_000, 80_000));
    assert.ok(decision.admitted);
    assert.equal(decision.reason, "financed");
    const terms = decision.proForma!;
    // The cheapest lender that accepts lends, and the cheapest contractor with free crews builds.
    assert.equal(decision.lenderId, "lender:pension_fund");
    assert.equal(decision.contractorId, "contractor:metro_construction");
    assert.equal(decision.crews, 3);
    assert.ok(
      Math.abs(terms.hardCost - 300_000 * 1.06) < 1e-6,
      "hard cost carries the contractor markup",
    );
    assert.ok(
      Math.abs(
        terms.fees - terms.hardCost * DEVELOPMENT_FINANCE_RULES.permitFeeRate,
      ) < 1e-6,
    );
    const parts =
      terms.landAcquisition +
      terms.demolition +
      terms.hardCost +
      terms.sitePreparation +
      terms.softCost +
      terms.fees +
      terms.interestCarry;
    assert.ok(
      Math.abs(parts - terms.totalCost) < 1e-6,
      "line items sum to the total cost",
    );
    assert.ok(
      Math.abs(terms.loan + terms.equity - terms.totalCost) < 1e-6,
      "debt and equity fund the total cost",
    );
    assert.ok(Math.abs(terms.loan / terms.totalCost - 0.65) < 1e-9);
    assert.ok(Math.abs(terms.rate - (0.045 + 0.018)) < 1e-12);
    assert.ok(
      terms.debtServiceCoverage >= 1.2 &&
        terms.irr > 0 &&
        terms.equityMultiple > 1,
    );
    assert.equal(terms.scheduleTicks, 200);
    assert.equal(terms.delayTicks, 0);
  });

  test("7R.7 lenders refuse thin coverage, cap exposure, and developers must bring the equity", () => {
    const book = new DevelopmentFinanceBook();
    const thin = book.underwrite(input(300_000, 5_000));
    assert.equal(thin.admitted, false);
    assert.equal(thin.reason, "no-lender");
    // A developer without the extra equity a lower loan-to-cost needs is refused.
    const short = book.underwrite(
      input(300_000, 80_000, { leverage: 0.75, capital: 0, requiredEquity: 0 }),
    );
    assert.equal(short.admitted, false);
    assert.equal(short.reason, "no-equity");
    // Exposure limits move later loans to costlier lenders.
    const large = new DevelopmentFinanceBook();
    const lenders: string[] = [];
    for (let i = 0; i < 4; i++) {
      const decision = large.underwrite(
        input(3_000_000, 1_500_000, { tick: i * 300, capital: 10_000_000 }),
      );
      assert.ok(decision.admitted);
      lenders.push(decision.lenderId!);
    }
    assert.equal(lenders[0], "lender:pension_fund");
    assert.notEqual(
      lenders.at(-1),
      "lender:pension_fund",
      "a full lender sends the next project elsewhere",
    );
    for (const [id, loans] of large.lenderExposure())
      assert.ok(
        loans <=
          DEVELOPMENT_FINANCE_RULES.lenders.find((lender) => lender.id === id)!
            .maxExposure,
      );
    const summary = book.summary(0);
    assert.equal(summary.refusedFinancing, 1);
    assert.equal(summary.refusedEquity, 1);
    assert.equal(summary.activeProjects, 0);
  });

  test("7R.7 a construction boom escalates costs, stretches schedules and runs out of crews", () => {
    assert.deepEqual(constructionBoom(0.5), { escalation: 0, delayShare: 0 });
    assert.deepEqual(constructionBoom(1), {
      escalation: DEVELOPMENT_FINANCE_RULES.maxEscalation,
      delayShare: DEVELOPMENT_FINANCE_RULES.maxDelayShare,
    });
    assert.equal(crewsFor(10_000), 1);
    assert.equal(crewsFor(10_000_000), 8);
    const book = new DevelopmentFinanceBook();
    const decisions = Array.from({ length: 8 }, () =>
      book.underwrite(input(300_000, 80_000)),
    );
    const admitted = decisions.filter((decision) => decision.admitted);
    assert.equal(
      admitted.length,
      5,
      "crews of 4, 6 and 8 fit five three-crew projects",
    );
    assert.equal(decisions.at(-1)!.reason, "no-contractor");
    assert.equal(book.summary(0).deferredForContractors, 3);
    assert.equal(admitted[0]!.escalation, 0);
    assert.ok(admitted.at(-1)!.escalation > 0, "late projects pay boom prices");
    assert.ok(
      admitted.at(-1)!.proForma!.hardCost > admitted[0]!.proForma!.hardCost,
    );
    assert.ok(admitted.at(-1)!.proForma!.delayTicks > 0);
    assert.equal(book.summary(0).crewsInUse, 15);
    // Crews free up at completion.
    const after = book.underwrite(input(300_000, 80_000, { tick: 400 }));
    assert.ok(after.admitted);
    assert.equal(after.escalation, 0);
    // Projects close as completed or cancelled when the developer commitment goes.
    const live = new Set(
      book.snapshot().projects.map((project) => project.awardId),
    );
    const [first, second] = [...live];
    live.delete(first!);
    book.reconcile(live, 150);
    live.delete(second!);
    book.reconcile(live, 1000);
    assert.equal(book.summary(1000).cancelled, 1);
    assert.equal(book.summary(1000).completed, 1);
    const restored = new DevelopmentFinanceBook();
    restored.restore(structuredClone(book.snapshot()));
    assert.deepEqual(restored.snapshot(), book.snapshot());
    const forged = structuredClone(book.snapshot()) as unknown as {
      projects: { lenderId: string }[];
    };
    forged.projects[0]!.lenderId = "lender:moon";
    assert.throws(
      () => new DevelopmentFinanceBook().restore(forged as never),
      /lender/,
    );
    const overLoan = structuredClone(book.snapshot()) as unknown as {
      projects: { proForma: { loan: number; totalCost: number } }[];
    };
    overLoan.projects[0]!.proForma.loan =
      overLoan.projects[0]!.proForma.totalCost + 1;
    assert.throws(
      () => new DevelopmentFinanceBook().restore(overLoan as never),
      /loan/,
    );
    const counts = structuredClone(book.snapshot()) as unknown as {
      admitted: number;
    };
    counts.admitted = 0;
    assert.throws(
      () => new DevelopmentFinanceBook().restore(counts as never),
      /counts/,
    );
    // Aggregate caps: summed crews of overlapping projects cannot exceed the contractor's
    // crews, and summed loans cannot exceed the lender's exposure limit. Disjoint projects
    // (the second admitted after the first completes) may sum past a cap in the snapshot.
    const pair = new DevelopmentFinanceBook();
    assert.ok(pair.underwrite(input(300_000, 80_000)).admitted);
    assert.ok(pair.underwrite(input(300_000, 80_000)).admitted);
    assert.equal(
      pair.snapshot().projects[0]!.contractorId,
      "contractor:metro_construction",
    );
    const overCrews = structuredClone(pair.snapshot()) as unknown as {
      projects: { crews: number }[];
    };
    overCrews.projects[0]!.crews = 4; // 4 + 3 overlapping crews on a 6-crew contractor
    assert.throws(
      () => new DevelopmentFinanceBook().restore(overCrews as never),
      /crews/,
    );
    const sequential = new DevelopmentFinanceBook();
    assert.ok(sequential.underwrite(input(300_000, 80_000)).admitted);
    assert.ok(sequential.underwrite(input(300_000, 80_000)).admitted);
    assert.ok(
      sequential.underwrite(input(300_000, 80_000, { tick: 400 })).admitted,
      "crews are free again after completion",
    );
    const sequentialRestored = new DevelopmentFinanceBook();
    sequentialRestored.restore(structuredClone(sequential.snapshot()));
    assert.deepEqual(
      sequentialRestored.snapshot(),
      sequential.snapshot(),
      "disjoint projects summing past one contractor cap restore fine",
    );
    const overExposure = structuredClone(pair.snapshot()) as unknown as {
      projects: { proForma: { loan: number; totalCost: number } }[];
    };
    const pension = DEVELOPMENT_FINANCE_RULES.lenders.find(
      (lender) => lender.id === "lender:pension_fund",
    )!;
    overExposure.projects[0]!.proForma.loan = pension.maxExposure + 1;
    overExposure.projects[0]!.proForma.totalCost = pension.maxExposure + 1;
    assert.throws(
      () => new DevelopmentFinanceBook().restore(overExposure as never),
      /exposure/,
    );
  });

  test("7R.6/7R.7 live awards are underwritten, saved, and the V7 oracle has no finance book", () => {
    const core = buildBoundaryConnectedMixedUseCity();
    core.step(80);
    const commitments = core.developerMarket.listCommitments();
    assert.ok(commitments.length > 0);
    for (const commitment of commitments)
      assert.ok(
        core.developmentFinance.project(commitment.awardId),
        `${commitment.awardId} has a pro forma`,
      );
    const building = core.buildings
      .list()
      .find((item) => core.developmentProjectAt(item.x, item.y))!;
    const lines = inspectCell(core, building.x, building.y).lines.join("\n");
    assert.ok(
      lines.includes("Pro forma") &&
        lines.includes("Financing") &&
        lines.includes("Contractor"),
      lines,
    );
    const html = new LandHousingPanel().render(
      core.landHousingMarketSnapshot,
      core.housingChoiceSnapshot,
      core.housingTenureSnapshot,
      core.housingRelocationSnapshot,
      core.redevelopmentPressureSnapshot,
      core.redevelopmentExecutionSnapshot,
      {
        ...core.realEstate.summary(),
        units: core.residentialUnitStock(),
        owners: core.realEstate.kindCounts(),
        development: core.developmentFinance.summary(core.clock.tick),
      },
    );
    assert.ok(
      html.includes("Development pipeline") &&
        html.includes("Projects stopped"),
    );
    assert.equal(
      "developmentFinance" in
        new LegacySimulationCore({
          terrain: flat(),
          startingFunds: 1_000_000,
          seed: 77,
        }),
      false,
    );

    const save = serializeCore(core);
    assert.equal(save.saveVersion, 34);
    assert.equal(save.gameVersion, "0.34.0-alternate-feeder-isolation");
    const restored = hydrateCore(structuredClone(save));
    assert.deepEqual(serializeCore(restored), save);
    core.step(600);
    restored.step(600);
    assert.deepEqual(serializeCore(restored), serializeCore(core));
    assert.equal(
      core.developmentFinance.summary(core.clock.tick).completed,
      commitments.length,
      "released commitments close as completed",
    );

    const migrated = hydrateCore(structuredClone(serializeCoreV16(core)));
    assert.equal(
      migrated.developmentFinance.summary(migrated.clock.tick).admitted,
      0,
      "no pro forma is invented for older projects",
    );
    migrated.step(REAL_ESTATE_RULES.cadenceTicks);
    const forged = structuredClone(save) as unknown as {
      developmentFinance: unknown;
    };
    forged.developmentFinance = null;
    assert.throws(
      () => hydrateCore(forged),
      /developmentFinance must be an object/,
    );
  });
}

// ---- 7R follow-up: construction finance posts to the property ledger (Save V22 posted balances).
{
  const opportunity = (hard: number, noi: number) =>
    ({
      lotId: "lot",
      definitionId: "def",
      landValue: 100_000,
      hardConstructionCost: hard,
      softCosts: hard * 0.15,
      sitePreparationCost: 20_000,
      netOperatingIncome: noi,
      capRate: 0.065,
      stabilizedValue: hard * 4,
    }) as unknown as DevelopmentFeasibilityResult;
  let serial = 1000;
  const input = (
    developerId: string,
    hard = 300_000,
    noi = 80_000,
    tick = 0,
    options: { constructionTicks?: number; marketRate?: number } = {},
  ): DevelopmentFinanceInput => {
    serial += 1;
    const award = {
      awardId: `development:${serial}`,
      buildingId: `building:${serial}`,
      developerId,
      awardTick: tick,
      completionTick: tick + 200,
      requiredEquity: hard,
    } as unknown as DevelopmentAward;
    return {
      award,
      opportunity: opportunity(hard, noi),
      constructionTicks: options.constructionTicks ?? 200,
      marketRate: options.marketRate ?? 0.045,
      developerLeverage: 0.65,
      developerCapital: 1_000_000,
    };
  };
  const debtCents = (registry: RealEstateRegistry, developerId: string) =>
    Math.round((registry.ownerView(developerId)?.debt ?? 0) * 100);
  const constructionDebtCentsOf = (
    registry: RealEstateRegistry,
    developerId: string,
  ) => registry.ownerView(developerId)?.constructionDebtCents ?? 0;
  const cashCents = (registry: RealEstateRegistry, developerId: string) =>
    Math.round((registry.ownerView(developerId)?.cash ?? 0) * 100);
  const liveOf = (book: DevelopmentFinanceBook) =>
    new Set(book.snapshot().projects.map((project) => project.awardId));
  const postedOf = (book: DevelopmentFinanceBook, awardId: string) => {
    const project = book
      .snapshot()
      .projects.find((item) => item.awardId === awardId);
    assert.ok(project, `${awardId} is tracked`);
    return {
      draw: project.postedDrawCents,
      interest: project.postedInterestCents,
    };
  };

  test("7R.6 completion debt equals the pro forma loan exactly and the developer bears the interest carry", () => {
    const run = (options: { marketRate?: number }) => {
      const book = new DevelopmentFinanceBook();
      const registry = new RealEstateRegistry();
      const decision = book.underwrite(
        input("developer:a", 300_000, 80_000, 0, options),
      );
      assert.ok(decision.admitted);
      const terms = decision.proForma!;
      const awardId = book.snapshot().projects[0]!.awardId;
      const live = new Set([awardId]);
      let previousDebt = 0;
      for (const tick of [50, 100, 150, 200, 250]) {
        book.advance(tick, registry, live);
        const posted = postedOf(book, awardId);
        assert.equal(
          registry.kindOf("developer:a"),
          "developer",
          "the draw registers the developer",
        );
        assert.equal(
          constructionDebtCentsOf(registry, "developer:a"),
          posted.draw + posted.interest,
          `tick ${tick}: construction debt is exactly the posted book balances`,
        );
        assert.equal(
          debtCents(registry, "developer:a"),
          0,
          `tick ${tick}: construction postings never touch general ledger debt`,
        );
        assert.equal(
          cashCents(registry, "developer:a"),
          posted.draw,
          `tick ${tick}: lenders advanced cash only for the principal draws, interest is capitalized`,
        );
        assert.equal(
          registry.snapshot().balances.lenders,
          -posted.draw,
          `tick ${tick}: lenders funded only the draws in cash`,
        );
        assert.ok(
          constructionDebtCentsOf(registry, "developer:a") >= previousDebt,
          `tick ${tick}: construction debt never falls while the build draws`,
        );
        previousDebt = constructionDebtCentsOf(registry, "developer:a");
        assert.equal(
          book.outstandingCents(),
          posted.draw + posted.interest,
          `tick ${tick}: book outstanding is the posted balances`,
        );
        assert.equal(
          registry.ledgerTotalCents(),
          0,
          `tick ${tick}: the ledger balances`,
        );
      }
      assert.equal(
        constructionDebtCentsOf(registry, "developer:a"),
        Math.round(terms.loan * 100),
        "at completion the construction debt is the pro forma loan to the cent, not the loan plus the carry again",
      );
      assert.ok(
        Math.abs(
          constructionDebtCentsOf(registry, "developer:a") /
            (terms.totalCost * 100) -
            0.65,
        ) < 1e-6,
        "completion construction debt is 65% loan-to-cost",
      );
      book.reconcile(new Set(), 250, registry);
      assert.equal(book.summary(250).completed, 1);
      assert.equal(
        constructionDebtCentsOf(registry, "developer:a"),
        0,
        "repayment clears the construction debt exactly",
      );
      assert.equal(
        debtCents(registry, "developer:a"),
        0,
        "repayment clears no general debt",
      );
      assert.equal(book.outstandingCents(), 0);
      assert.equal(registry.ledgerTotalCents(), 0);
      return {
        terms,
        cash: cashCents(registry, "developer:a"),
        lenders: registry.snapshot().balances.lenders,
      };
    };
    const withInterest = run({});
    const withoutInterest = run({ marketRate: -0.018 });
    assert.equal(
      withoutInterest.terms.interestCarry,
      0,
      "the comparator project carries no interest",
    );
    assert.equal(
      withoutInterest.cash,
      0,
      "with no carry the drawn cash repays itself",
    );
    assert.equal(withoutInterest.lenders, 0);
    assert.equal(
      withInterest.cash,
      -Math.round(withInterest.terms.interestCarry * 100),
      "the developer pays the whole carry out of its own cash at settlement",
    );
    assert.equal(
      withInterest.cash - withoutInterest.cash,
      -Math.round(withInterest.terms.interestCarry * 100),
      "net developer cash is lower by exactly the interest carry",
    );
    assert.equal(
      withInterest.lenders,
      Math.round(withInterest.terms.interestCarry * 100),
      "the lenders receive the carry in cash at settlement",
    );
  });

  test("7R.6 advance is idempotent, tolerates misaligned ticks and a schedule the cadence does not divide", () => {
    const fixture = input("developer:a", 300_000, 80_000, 0, {
      constructionTicks: 170,
    });
    const run = (ticks: readonly number[]) => {
      const book = new DevelopmentFinanceBook();
      const registry = new RealEstateRegistry();
      const decision = book.underwrite(structuredClone(fixture));
      assert.ok(decision.admitted);
      for (const tick of ticks) book.advance(tick, registry, liveOf(book));
      return {
        book: book.snapshot(),
        registry: registry.snapshot(),
        terms: decision.proForma!,
      };
    };
    const straight = run([50, 100, 150, 200]);
    const repeated = run([50, 50, 100, 100, 100, 150, 200, 200]);
    const misaligned = run([37, 50, 123, 150, 171, 200]);
    assert.deepEqual(
      repeated.book,
      straight.book,
      "repeating a pass posts nothing twice",
    );
    assert.deepEqual(repeated.registry, straight.registry);
    assert.deepEqual(
      misaligned.book,
      straight.book,
      "misaligned passes catch up to the same posted balances",
    );
    assert.deepEqual(misaligned.registry, straight.registry);
    const project = straight.book.projects[0]!;
    const constructionDebt = straight.registry.owners.reduce(
      (sum, owner) => sum + owner.constructionDebtCents,
      0,
    );
    assert.equal(
      project.postedDrawCents + project.postedInterestCents,
      constructionDebt,
      "posted balances are the construction debt",
    );
    assert.equal(
      straight.registry.owners.reduce((sum, owner) => sum + owner.debt, 0),
      0,
      "construction postings never touch general ledger debt",
    );
    assert.equal(
      constructionDebt,
      Math.round(straight.terms.loan * 100),
      "completion inside a cadence gap still ends at exactly the pro forma loan",
    );
    assert.equal(
      straight.registry.balances.lenders,
      -project.postedDrawCents,
      "lenders advanced only the cash draws",
    );
    assert.equal(
      straight.registry.owners.reduce((sum, owner) => sum + owner.cash, 0) +
        Object.values(straight.registry.balances).reduce(
          (sum, value) => sum + value,
          0,
        ),
      0,
    );
  });

  test("7R.6 a cancellation between passes stops postings and repays exactly the posted balance", () => {
    const book = new DevelopmentFinanceBook();
    const registry = new RealEstateRegistry();
    const decision = book.underwrite(input("developer:a"));
    assert.ok(decision.admitted);
    const awardId = book.snapshot().projects[0]!.awardId;
    const live = new Set([awardId]);
    book.advance(50, registry, live);
    book.advance(100, registry, live);
    const before = { book: book.snapshot(), registry: registry.snapshot() };
    const posted = postedOf(book, awardId);
    assert.ok(
      posted.draw > 0 && posted.interest > 0,
      "both draws and capitalized interest have posted by tick 100",
    );
    // The commitment is cancelled at tick 130, between registry passes: it is no longer live.
    book.advance(130, registry, new Set());
    book.advance(150, registry, new Set());
    assert.deepEqual(
      book.snapshot(),
      before.book,
      "no posting lands after the cancellation tick",
    );
    assert.deepEqual(registry.snapshot(), before.registry);
    assert.equal(
      constructionDebtCentsOf(registry, "developer:a"),
      posted.draw + posted.interest,
    );
    assert.equal(debtCents(registry, "developer:a"), 0);
    book.reconcile(new Set(), 150, registry);
    assert.equal(book.summary(150).cancelled, 1);
    assert.equal(
      constructionDebtCentsOf(registry, "developer:a"),
      0,
      "zero residual construction debt for the cancelled project",
    );
    assert.equal(
      cashCents(registry, "developer:a"),
      -posted.interest,
      "the developer pays out only the capitalized interest it posted, in cash",
    );
    assert.equal(registry.snapshot().balances.lenders, posted.interest);
    assert.equal(book.outstandingCents(), 0);
    assert.equal(registry.ledgerTotalCents(), 0);
  });

  test("7R.6 repayment beyond the construction debt throws instead of clamping and inventing lender profit", () => {
    const registry = new RealEstateRegistry();
    registry.drawDevelopmentLoan("developer:a", 500);
    assert.throws(
      () => registry.repayDevelopmentLoan("developer:a", 501),
      /construction debt/,
    );
    assert.equal(
      constructionDebtCentsOf(registry, "developer:a"),
      500,
      "a rejected repayment leaves the construction debt untouched",
    );
    assert.equal(
      debtCents(registry, "developer:a"),
      0,
      "construction draws never touch general ledger debt",
    );
    assert.equal(cashCents(registry, "developer:a"), 500);
    assert.equal(registry.snapshot().balances.lenders, -500);
    registry.repayDevelopmentLoan("developer:a", 500);
    assert.equal(constructionDebtCentsOf(registry, "developer:a"), 0);
    assert.equal(registry.snapshot().balances.lenders, 0);
    assert.equal(registry.ledgerTotalCents(), 0);
  });

  test("7R.6 a failed repayment, a zero draw and a zero interest charge register no developer", () => {
    const registry = new RealEstateRegistry();
    registry.registerOwner("landlord:a", "landlord");
    const before = registry.snapshot();
    assert.throws(
      () => registry.repayDevelopmentLoan("developer:unknown", 1),
      /construction debt/,
    );
    assert.deepEqual(
      registry.snapshot(),
      before,
      "a failed repayment for an unknown developer leaves the ledger snapshot unchanged",
    );
    assert.equal(
      registry.kindOf("developer:unknown"),
      undefined,
      "the failed repayment registered nobody",
    );
    registry.drawDevelopmentLoan("developer:unknown", 0);
    assert.deepEqual(
      registry.snapshot(),
      before,
      "a zero-cent draw leaves the ledger snapshot unchanged",
    );
    assert.equal(
      registry.kindOf("developer:unknown"),
      undefined,
      "the zero-cent draw registered nobody",
    );
    registry.chargeDevelopmentInterest("developer:unknown", 0);
    assert.deepEqual(
      registry.snapshot(),
      before,
      "a zero-cent interest charge leaves the ledger snapshot unchanged",
    );
    assert.equal(
      registry.kindOf("developer:unknown"),
      undefined,
      "the zero-cent interest charge registered nobody",
    );
    // A real positive posting still registers the developer, and a zero repayment of a
    // project that posted nothing (so its developer was never registered) stays a no-op
    // that the finance book's reconcile relies on when closing such a project.
    registry.drawDevelopmentLoan("developer:unknown", 250);
    assert.equal(
      registry.kindOf("developer:unknown"),
      "developer",
      "a positive draw registers the developer",
    );
    assert.equal(constructionDebtCentsOf(registry, "developer:unknown"), 250);
    registry.repayDevelopmentLoan("developer:never-drew", 0);
    assert.equal(
      registry.kindOf("developer:never-drew"),
      undefined,
      "a zero repayment registers nobody",
    );
    assert.equal(registry.ledgerTotalCents(), 0);
  });

  test("7R.6 ledger construction debt equals the posted book balances on every pass, deterministically", () => {
    const run = () => {
      const book = new DevelopmentFinanceBook();
      const registry = new RealEstateRegistry();
      assert.ok(book.underwrite(input("developer:a")).admitted);
      assert.ok(
        book.underwrite(input("developer:b", 200_000, 60_000, 50)).admitted,
      );
      for (let tick = 0; tick <= 600; tick += REAL_ESTATE_RULES.cadenceTicks) {
        book.advance(tick, registry, liveOf(book));
        if (tick === 300) {
          const live = liveOf(book);
          const cancelled = [...live].sort()[0]!;
          live.delete(cancelled);
          book.reconcile(live, tick, registry);
        }
        assert.equal(
          registry
            .snapshot()
            .owners.reduce(
              (sum, owner) => sum + owner.constructionDebtCents,
              0,
            ),
          book.outstandingCents(),
          `tick ${tick}: construction debt equals posted book balances`,
        );
        assert.equal(
          registry
            .snapshot()
            .owners.reduce((sum, owner) => sum + owner.debt, 0),
          0,
          `tick ${tick}: general ledger debt is untouched by construction finance`,
        );
        for (const developerId of ["developer:a", "developer:b"]) {
          const posted = book
            .snapshot()
            .projects.filter((project) => project.developerId === developerId)
            .reduce(
              (sum, project) =>
                sum + project.postedDrawCents + project.postedInterestCents,
              0,
            );
          assert.equal(
            constructionDebtCentsOf(registry, developerId),
            posted,
            `tick ${tick}: ${developerId} construction debt is its posted construction balances`,
          );
        }
        assert.equal(registry.ledgerTotalCents(), 0, `tick ${tick}`);
        for (const owner of registry.snapshot().owners)
          assert.ok(
            Number.isInteger(owner.cash) &&
              Number.isInteger(owner.debt) &&
              Number.isSafeInteger(owner.constructionDebtCents) &&
              owner.constructionDebtCents >= 0,
            "amounts stay in integer cents",
          );
      }
      book.reconcile(new Set(), 600, registry);
      assert.equal(book.outstandingCents(), 0);
      for (const owner of registry.snapshot().owners) {
        assert.equal(owner.debt, 0);
        assert.equal(
          owner.constructionDebtCents,
          0,
          "no residual construction debt",
        );
      }
      assert.equal(registry.ledgerTotalCents(), 0);
      return { book: book.snapshot(), registry: registry.snapshot() };
    };
    assert.deepEqual(
      run(),
      run(),
      "two books and ledgers with the same inputs stay identical",
    );
  });

  test("7R.6 live construction finance reaches the ledger and continues identically after save/load", () => {
    const core = buildBoundaryConnectedMixedUseCity();
    core.step(200);
    const active = core.developmentFinance.snapshot().projects;
    assert.ok(active.length > 0, "live projects are under way");
    const postedByDeveloper = new Map<string, number>();
    for (const project of active) {
      assert.ok(
        Number.isSafeInteger(project.postedDrawCents) &&
          project.postedDrawCents >= 0,
        `${project.awardId} posted draws are persisted cents`,
      );
      assert.ok(
        Number.isSafeInteger(project.postedInterestCents) &&
          project.postedInterestCents >= 0,
        `${project.awardId} posted interest is persisted cents`,
      );
      assert.ok(
        project.postedDrawCents + project.postedInterestCents <=
          Math.round(project.proForma.loan * 100),
        `${project.awardId} posted no more than the pro forma loan`,
      );
      postedByDeveloper.set(
        project.developerId,
        (postedByDeveloper.get(project.developerId) ?? 0) +
          project.postedDrawCents +
          project.postedInterestCents,
      );
    }
    for (const [developerId, posted] of postedByDeveloper) {
      assert.ok(
        core.realEstate.kindOf(developerId) !== undefined,
        `${developerId} is registered`,
      );
      assert.equal(
        core.realEstate.ownerView(developerId)?.constructionDebtCents ?? 0,
        posted,
        `${developerId}: construction debt equals its posted construction balances exactly`,
      );
    }
    for (const owner of core.realEstate.snapshot().owners) {
      const posted = postedByDeveloper.get(owner.ownerId) ?? 0;
      assert.equal(
        owner.constructionDebtCents,
        posted,
        `${owner.ownerId}: every owner's construction debt equals its open posted balances`,
      );
    }
    assert.equal(core.realEstate.ledgerTotalCents(), 0);
    const save = serializeCore(core);
    const restored = hydrateCore(structuredClone(save));
    assert.deepEqual(
      serializeCore(restored),
      save,
      "Save V22 round-trips deep-equal",
    );
    assert.deepEqual(
      restored.developmentFinance.snapshot(),
      core.developmentFinance.snapshot(),
      "posted balances survive save and load exactly",
    );
    core.step(600);
    restored.step(600);
    assert.deepEqual(
      serializeCore(restored),
      serializeCore(core),
      "posting continues identically after load",
    );
    assert.equal(core.realEstate.ledgerTotalCents(), 0);
    assert.ok(
      core.developmentFinance.summary(core.clock.tick).completed >= 1,
      "finished projects were repaid and closed",
    );
    const twin = buildBoundaryConnectedMixedUseCity();
    twin.step(800);
    assert.deepEqual(
      twin.realEstate.snapshot(),
      core.realEstate.snapshot(),
      "same seed, same ledger",
    );
    assert.deepEqual(
      twin.developmentFinance.snapshot(),
      core.developmentFinance.snapshot(),
      "same seed, same finance book",
    );
  });

  test("7R.6 a V21 save with a mid-construction project and no postings posts at load and finishes with no residual construction debt", () => {
    const core = buildBoundaryConnectedMixedUseCity();
    core.step(200);
    const save = serializeCore(core);
    assert.ok(
      save.developmentFinance.projects.length > 0,
      "a project is mid-construction",
    );
    // Reconstruct the pre-posting V21 world: the save carries no posted balances and its
    // ledger never received the draws, so reverse exactly those postings from the snapshot.
    type V21Project = {
      developerId: string;
      postedDrawCents?: number;
      postedInterestCents?: number;
      [key: string]: unknown;
    };
    const v21 = structuredClone(save) as unknown as {
      saveVersion: number;
      gameVersion: string;
      developmentFinance: { projects: V21Project[] };
      realEstate: {
        owners: {
          ownerId: string;
          cash: number;
          debt: number;
          constructionDebtCents?: number;
        }[];
        balances: Record<string, number>;
      };
    };
    const originalAwardIds = new Set(
      v21.developmentFinance.projects.map(
        (project) => project.awardId as string,
      ),
    );
    const originalDevelopers = new Set<string>();
    for (const project of v21.developmentFinance.projects) {
      const draw = project.postedDrawCents ?? 0;
      const interest = project.postedInterestCents ?? 0;
      if (draw + interest > 0) {
        const owner = v21.realEstate.owners.find(
          (item) => item.ownerId === project.developerId,
        );
        assert.ok(
          owner,
          `${project.developerId} has the draw postings to reverse`,
        );
        owner.cash -= draw;
        owner.constructionDebtCents =
          (owner.constructionDebtCents ?? 0) - (draw + interest);
        v21.realEstate.balances.lenders =
          (v21.realEstate.balances.lenders ?? 0) + draw;
      }
      originalDevelopers.add(project.developerId);
      delete project.postedDrawCents;
      delete project.postedInterestCents;
    }
    for (const owner of v21.realEstate.owners)
      delete owner.constructionDebtCents;
    assert.equal(
      v21.realEstate.owners.reduce((sum, owner) => sum + owner.cash, 0) +
        Object.values(v21.realEstate.balances).reduce(
          (sum, value) => sum + value,
          0,
        ),
      0,
      "the reversed V21 ledger still balances",
    );
    v21.saveVersion = 21;
    v21.gameVersion = "0.21.0-life-cycle";
    const migrated = hydrateCore(v21);
    assert.deepEqual(migrated.unemploymentDuration.snapshot(), {
      lastTick: null,
      cohorts: [],
    });
    // The old envelope did not record duration. Compare both timelines from the same observation baseline.
    core.unemploymentDuration.restore(
      { lastTick: null, cohorts: [] },
      core.clock.tick,
    );

    // The V21 -> V22 migration posts the most recent registry pass during hydration,
    // restoring exactly the finance book and ledger the no-save run had at the save tick.
    assert.deepEqual(
      serializeCore(migrated),
      serializeCore(core),
      "migration posts once at load, restoring the original V22 save exactly",
    );
    assert.ok(
      migrated.developmentFinance
        .snapshot()
        .projects.some(
          (project) =>
            project.postedDrawCents + project.postedInterestCents > 0,
        ),
      "a mid-build project has posted balances after migration",
    );
    assert.equal(migrated.realEstate.ledgerTotalCents(), 0);
    // Continue in lockstep with the never-saved reference run until every migrated
    // project has closed; stepping throws if a repayment would drive any developer
    // debt negative, and the kernel invariant guards each pass.
    for (
      let waited = 0;
      waited < 3000 &&
      migrated.developmentFinance
        .snapshot()
        .projects.some((project) => originalAwardIds.has(project.awardId));
      waited += 100
    ) {
      migrated.step(100);
      core.step(100);
    }
    assert.deepEqual(
      migrated.realEstate.snapshot(),
      core.realEstate.snapshot(),
      "the migrated run reaches the same final ledger, cent for cent, as the run that never saved",
    );
    assert.deepEqual(
      migrated.developmentFinance.snapshot(),
      core.developmentFinance.snapshot(),
      "the migrated run reaches the same final finance book as the run that never saved",
    );
    assert.equal(
      migrated.developmentFinance
        .snapshot()
        .projects.filter((project) => originalAwardIds.has(project.awardId))
        .length,
      0,
      "every migrated project closed",
    );
    assert.equal(migrated.realEstate.ledgerTotalCents(), 0);
    for (const developerId of originalDevelopers) {
      const posted = migrated.developmentFinance
        .snapshot()
        .projects.filter((project) => project.developerId === developerId)
        .reduce(
          (sum, project) =>
            sum + project.postedDrawCents + project.postedInterestCents,
          0,
        );
      assert.equal(
        migrated.realEstate.ownerView(developerId)?.constructionDebtCents ?? 0,
        posted,
        `${developerId}: construction debt equals the posted construction balances exactly`,
      );
    }
  });

  test("7R.6 Save V22 forged posted balances are rejected and leave the live core untouched", () => {
    const core = buildBoundaryConnectedMixedUseCity();
    core.step(200);
    const save = serializeCore(core);
    const target = save.developmentFinance.projects[0]!;
    assert.ok(target, "a live project carries the balances to forge");
    type ForgedProject = {
      postedDrawCents?: number;
      postedInterestCents?: number;
    };
    const forgeries: ReadonlyArray<
      readonly [(project: ForgedProject) => void, RegExp]
    > = [
      [
        (project) => {
          project.postedDrawCents = -1;
        },
        /posted/,
      ],
      [
        (project) => {
          project.postedDrawCents = 1.5;
        },
        /posted/,
      ],
      [
        (project) => {
          project.postedDrawCents = Number.MAX_SAFE_INTEGER;
        },
        /posted/,
      ],
      [
        (project) => {
          project.postedInterestCents = -5;
        },
        /posted/,
      ],
      [
        (project) => {
          delete project.postedDrawCents;
        },
        /posted/,
      ],
      [
        (project) => {
          delete project.postedInterestCents;
        },
        /posted/,
      ],
    ];
    for (const [forge, pattern] of forgeries) {
      const forged = structuredClone(save) as unknown as {
        developmentFinance: { projects: ForgedProject[] };
      };
      forge(
        forged.developmentFinance.projects.find(
          (project) =>
            project.postedDrawCents !== undefined ||
            project.postedInterestCents !== undefined,
        )!,
      );
      const liveBefore = serializeCore(core);
      assert.throws(() => hydrateCore(forged), pattern);
      assert.deepEqual(
        serializeCore(core),
        liveBefore,
        "a forged V22 save leaves the live core untouched",
      );
    }
  });
  test("7R.6 completion debt equals round(loan*100) exactly for seeded loan/carry pairs, with monotone posted targets", () => {
    // A template project admitted through the real underwrite supplies every field the
    // strict restore validates; each pair then replaces only loan, carry and schedule.
    const templateBook = new DevelopmentFinanceBook();
    assert.ok(templateBook.underwrite(input("developer:a")).admitted);
    type MutableSnapshot = {
      projects: {
        awardId: string;
        developerId: string;
        startTick: number;
        completionTick: number;
        postedDrawCents: number;
        postedInterestCents: number;
        proForma: Record<string, number>;
      }[];
      admitted: number;
      completed: number;
      cancelled: number;
      deferredForContractors: number;
      refusedFinancing: number;
      refusedEquity: number;
    };
    const template = structuredClone(
      templateBook.snapshot(),
    ) as unknown as MutableSnapshot;
    const schedules = [1, 2, 3, 7, 17, 50, 170, 200, 251] as const;
    const pairs: { loan: number; carry: number; schedule: number }[] = [
      { loan: 0, carry: 0, schedule: 200 },
      { loan: 0.01, carry: 0, schedule: 7 },
      { loan: 0.01, carry: 0.01, schedule: 7 },
      { loan: 1.005, carry: 0.004, schedule: 17 },
      { loan: 10.004, carry: 9.996, schedule: 50 },
      { loan: 100.005, carry: 50.002, schedule: 170 },
      { loan: 123.456, carry: 78.901, schedule: 251 },
      { loan: 500.575, carry: 500.574, schedule: 200 },
      { loan: 999_999.995, carry: 123_456.789, schedule: 200 },
      { loan: 250_000.005, carry: 249_999.995, schedule: 3 },
    ];
    // Seeded LCG (never Math.random): fractional-cent loans and carries up to the loan
    // itself, including carry shares well above half the loan.
    let rngState = 0x2545f491;
    const nextRandom = () => {
      rngState = (rngState * 1103515245 + 12345) & 0x7fffffff;
      return rngState / 0x7fffffff;
    };
    for (let index = 0; index < 200; index++) {
      const loan = (Math.floor(nextRandom() * 10_000_000) + nextRandom()) / 100;
      const carry = loan * nextRandom() * nextRandom();
      pairs.push({
        loan,
        carry,
        schedule: schedules[Math.floor(nextRandom() * schedules.length)]!,
      });
    }
    for (const { loan, carry, schedule } of pairs) {
      const snapshot = structuredClone(template);
      const project = snapshot.projects[0]!;
      project.startTick = 0;
      project.completionTick = schedule;
      project.postedDrawCents = 0;
      project.postedInterestCents = 0;
      project.proForma.loan = loan;
      project.proForma.interestCarry = carry;
      project.proForma.totalCost = loan;
      project.proForma.scheduleTicks = schedule;
      const book = new DevelopmentFinanceBook();
      book.restore(snapshot as never);
      const registry = new RealEstateRegistry();
      const live = new Set([project.awardId]);
      const loanCents = Math.round(loan * 100);
      const carryCents = Math.round(carry * 100);
      let previousDraw = 0;
      let previousInterest = 0;
      for (let tick = 0; tick <= schedule; tick++) {
        book.advance(tick, registry, live);
        const posted = postedOf(book, project.awardId);
        assert.ok(
          posted.draw >= previousDraw && posted.interest >= previousInterest,
          `loan ${loan} carry ${carry} tick ${tick}: posted targets are non-decreasing`,
        );
        assert.ok(
          posted.draw >= 0 && posted.interest >= 0,
          `loan ${loan} carry ${carry} tick ${tick}: posted targets are non-negative`,
        );
        assert.ok(
          posted.draw + posted.interest <= loanCents,
          `loan ${loan} carry ${carry} tick ${tick}: posted no more than the completed loan`,
        );
        assert.equal(
          constructionDebtCentsOf(registry, project.developerId),
          posted.draw + posted.interest,
          `loan ${loan} carry ${carry} tick ${tick}: construction debt is the posted balances`,
        );
        assert.equal(
          debtCents(registry, project.developerId),
          0,
          `loan ${loan} carry ${carry} tick ${tick}: general ledger debt is untouched`,
        );
        assert.equal(
          registry.ledgerTotalCents(),
          0,
          `loan ${loan} carry ${carry} tick ${tick}: the ledger balances`,
        );
        previousDraw = posted.draw;
        previousInterest = posted.interest;
      }
      book.advance(schedule + 100, registry, live);
      const posted = postedOf(book, project.awardId);
      assert.equal(
        posted.interest,
        carryCents,
        `loan ${loan} carry ${carry}: completion interest is the carry in cents`,
      );
      assert.equal(
        posted.draw,
        loanCents - carryCents,
        `loan ${loan} carry ${carry}: completion draws are the loan net of the carry in cents`,
      );
      assert.equal(
        posted.draw + posted.interest,
        loanCents,
        `loan ${loan} carry ${carry}: completion debt equals round(loan*100) exactly`,
      );
      assert.equal(
        constructionDebtCentsOf(registry, project.developerId),
        loanCents,
      );
      book.reconcile(new Set(), schedule + 100, registry);
      assert.equal(
        constructionDebtCentsOf(registry, project.developerId),
        0,
        `loan ${loan} carry ${carry}: repayment clears the construction debt exactly`,
      );
      assert.equal(
        cashCents(registry, project.developerId),
        0 - carryCents,
        `loan ${loan} carry ${carry}: the developer bears exactly the carry in cash`,
      );
      assert.equal(registry.ledgerTotalCents(), 0);
    }
  });

  test("7R.6 sale and rent repayment during construction never touch construction debt, and closing repays exactly the posted total", () => {
    const book = new DevelopmentFinanceBook();
    const registry = new RealEstateRegistry();
    assert.ok(book.underwrite(input("developer:a")).admitted);
    const awardId = book.snapshot().projects[0]!.awardId;
    const live = new Set([awardId]);
    book.advance(100, registry, live);
    const postedAt100 = postedOf(book, awardId);
    const constructionAt100 = postedAt100.draw + postedAt100.interest;
    assert.ok(
      postedAt100.draw > 0 && postedAt100.interest > 0,
      "draws and interest have posted by tick 100",
    );
    assert.equal(
      constructionDebtCentsOf(registry, "developer:a"),
      constructionAt100,
    );
    assert.equal(debtCents(registry, "developer:a"), 0);
    // General (non-construction) debt: the developer pays households more than its cash.
    registry.payHouseholds(
      "developer:a",
      cashCents(registry, "developer:a") + 500_000,
    );
    assert.equal(
      debtCents(registry, "developer:a"),
      500_000,
      "lenders financed the shortfall as general debt",
    );
    assert.equal(
      constructionDebtCentsOf(registry, "developer:a"),
      constructionAt100,
      "general borrowing leaves construction debt unchanged",
    );
    // Rent during construction: proceeds repay general debt only.
    registry.collectFromHouseholds("developer:a", 200_000);
    assert.equal(
      debtCents(registry, "developer:a"),
      300_000,
      "rent proceeds repaid general debt first",
    );
    assert.equal(
      constructionDebtCentsOf(registry, "developer:a"),
      constructionAt100,
      "rent repayment leaves construction debt unchanged",
    );
    // A property sale during construction: proceeds repay general debt only.
    const sale: PropertyTransaction = {
      id: "property:tx:1",
      tick: 100,
      parcelIds: ["parcel:1"],
      buyerId: "investor:z",
      sellerId: "developer:a",
      purpose: "sale",
      price: 4000,
      landValue: 2000,
      improvementValue: 2000,
    };
    registry.postTransactions([sale], () => "institutional");
    assert.equal(
      debtCents(registry, "developer:a"),
      0,
      "sale proceeds cleared the general debt",
    );
    assert.equal(
      cashCents(registry, "developer:a"),
      100_000,
      "sale cash is what remains after repaying general debt",
    );
    assert.equal(
      constructionDebtCentsOf(registry, "developer:a"),
      constructionAt100,
      "sale repayment leaves construction debt unchanged",
    );
    assert.equal(registry.ledgerTotalCents(), 0);
    book.advance(250, registry, live);
    const postedFinal = postedOf(book, awardId);
    assert.equal(
      constructionDebtCentsOf(registry, "developer:a"),
      postedFinal.draw + postedFinal.interest,
      "completion construction debt is exactly the posted total",
    );
    book.reconcile(new Set(), 250, registry);
    assert.equal(book.summary(250).completed, 1);
    assert.equal(
      constructionDebtCentsOf(registry, "developer:a"),
      0,
      "closing repaid exactly the posted total without throwing",
    );
    assert.equal(debtCents(registry, "developer:a"), 0);
    assert.equal(book.outstandingCents(), 0);
    assert.equal(registry.ledgerTotalCents(), 0);
  });

  test("7R.6 a migrated V21 mid-build project catches up exactly once, identically across a save between postings", () => {
    const liveCore = buildBoundaryConnectedMixedUseCity();
    liveCore.step(200);
    const save = serializeCore(liveCore);
    assert.ok(
      save.developmentFinance.projects.length > 0,
      "a project is mid-construction",
    );
    type V21Project = {
      developerId: string;
      postedDrawCents?: number;
      postedInterestCents?: number;
      [key: string]: unknown;
    };
    const v21 = structuredClone(save) as unknown as {
      saveVersion: number;
      gameVersion: string;
      developmentFinance: { projects: V21Project[] };
      realEstate: {
        owners: {
          ownerId: string;
          cash: number;
          debt: number;
          constructionDebtCents?: number;
        }[];
        balances: Record<string, number>;
      };
    };
    for (const project of v21.developmentFinance.projects) {
      const draw = project.postedDrawCents ?? 0;
      const interest = project.postedInterestCents ?? 0;
      if (draw + interest > 0) {
        const owner = v21.realEstate.owners.find(
          (item) => item.ownerId === project.developerId,
        );
        assert.ok(
          owner,
          `${project.developerId} has the draw postings to reverse`,
        );
        owner.cash -= draw;
        owner.constructionDebtCents =
          (owner.constructionDebtCents ?? 0) - (draw + interest);
        v21.realEstate.balances.lenders =
          (v21.realEstate.balances.lenders ?? 0) + draw;
      }
      delete project.postedDrawCents;
      delete project.postedInterestCents;
    }
    for (const owner of v21.realEstate.owners)
      delete owner.constructionDebtCents;
    v21.saveVersion = 21;
    v21.gameVersion = "0.21.0-life-cycle";
    const migrated = hydrateCore(v21);
    assert.deepEqual(migrated.unemploymentDuration.snapshot(), {
      lastTick: null,
      cohorts: [],
    });
    // The old envelope did not record duration. Compare both timelines from the same observation baseline.
    liveCore.unemploymentDuration.restore(
      { lastTick: null, cohorts: [] },
      liveCore.clock.tick,
    );

    const postedTotals = (candidate: SimulationCore) => {
      const posted = new Map<string, number>();
      for (const project of candidate.developmentFinance.snapshot().projects)
        posted.set(
          project.developerId,
          (posted.get(project.developerId) ?? 0) +
            project.postedDrawCents +
            project.postedInterestCents,
        );
      return Object.fromEntries(
        [...posted].sort(([a], [b]) => a.localeCompare(b)),
      );
    };
    const assertExactConstruction = (candidate: SimulationCore) => {
      const posted = new Map<string, number>();
      for (const project of candidate.developmentFinance.snapshot().projects)
        posted.set(
          project.developerId,
          (posted.get(project.developerId) ?? 0) +
            project.postedDrawCents +
            project.postedInterestCents,
        );
      for (const owner of candidate.realEstate.snapshot().owners)
        assert.equal(
          owner.constructionDebtCents,
          posted.get(owner.ownerId) ?? 0,
          `${owner.ownerId}: construction debt equals its open posted balances`,
        );
      for (const [developerId, total] of posted)
        assert.equal(
          candidate.realEstate.ownerView(developerId)?.constructionDebtCents ??
            0,
          total,
          `${developerId}: construction debt equals its posted total`,
        );
    };
    // Posting now happens during hydration, at the most recent registry pass, so the
    // migrated core already matches the no-save run before any further step.
    assert.deepEqual(
      postedTotals(migrated),
      postedTotals(liveCore),
      "migration posts exactly the no-save run totals at load, once",
    );
    assertExactConstruction(migrated);
    assert.deepEqual(
      serializeCore(migrated),
      serializeCore(liveCore),
      "migration at load restores the original V22 save exactly",
    );
    const cadence = REAL_ESTATE_RULES.cadenceTicks;
    const remainder = migrated.clock.tick % cadence;
    const toNextPass = remainder === 0 ? cadence : cadence - remainder;
    migrated.step(toNextPass);
    liveCore.step(toNextPass);
    assert.deepEqual(
      postedTotals(migrated),
      postedTotals(liveCore),
      "the catch-up is not posted a second time at the first pass after load",
    );
    assertExactConstruction(migrated);
    const restored = hydrateCore(structuredClone(serializeCore(migrated)));
    assert.deepEqual(
      postedTotals(restored),
      postedTotals(migrated),
      "the save between postings preserved the posted totals",
    );
    migrated.step(100);
    restored.step(100);
    liveCore.step(100);
    assert.deepEqual(
      postedTotals(restored),
      postedTotals(migrated),
      "posting continues identically after the save",
    );
    assert.deepEqual(
      postedTotals(migrated),
      postedTotals(liveCore),
      "the migrated run still matches the run with no save",
    );
    assertExactConstruction(restored);
    assertExactConstruction(migrated);
    assert.equal(migrated.realEstate.ledgerTotalCents(), 0);
    assert.equal(restored.realEstate.ledgerTotalCents(), 0);
  });

  test("7R.6 V22 forgeries of construction debt, progress-inconsistent postings and above-loan postings are rejected", () => {
    const core = buildBoundaryConnectedMixedUseCity();
    core.step(200);
    const save = serializeCore(core);
    type ForgeProject = {
      awardId: string;
      developerId: string;
      startTick: number;
      postedDrawCents: number;
      postedInterestCents: number;
      proForma: { loan: number; interestCarry: number; scheduleTicks: number };
    };
    type ForgeSave = {
      clock: { tick: number };
      developmentFinance: { projects: ForgeProject[] };
      realEstate: {
        owners: { ownerId: string; constructionDebtCents?: number }[];
      };
    };
    const completionTargets = (project: ForgeProject) => {
      const loanCents = Math.round(project.proForma.loan * 100);
      const interestCents = Math.min(
        loanCents,
        Math.max(0, Math.round(project.proForma.interestCarry * 100)),
      );
      return { loanCents, drawCents: loanCents - interestCents, interestCents };
    };
    const progressDrawTarget = (project: ForgeProject, tick: number) => {
      const schedule = project.proForma.scheduleTicks;
      const fraction =
        schedule <= 0
          ? tick >= project.startTick
            ? 1
            : 0
          : Math.max(0, Math.min(1, (tick - project.startTick) / schedule));
      return Math.round(completionTargets(project).drawCents * fraction);
    };
    const midBuild = save.developmentFinance.projects.find(
      (project) =>
        completionTargets(project as unknown as ForgeProject).drawCents >
        progressDrawTarget(project as unknown as ForgeProject, save.clock.tick),
    );
    assert.ok(
      midBuild,
      "a mid-build project has headroom below its completion draw target",
    );
    const clonedProject = (forged: ForgeSave) =>
      forged.developmentFinance.projects.find(
        (project) => project.awardId === midBuild.awardId,
      )!;
    const adjustConstruction = (
      forged: ForgeSave,
      project: ForgeProject,
      delta: number,
    ) => {
      const owner = forged.realEstate.owners.find(
        (item) => item.ownerId === project.developerId,
      );
      assert.ok(owner, `${project.developerId} is a ledger owner`);
      owner.constructionDebtCents = (owner.constructionDebtCents ?? 0) + delta;
    };
    // (i) Construction debt in range but not equal to the posted sum.
    {
      const forged = structuredClone(save) as unknown as ForgeSave;
      adjustConstruction(forged, clonedProject(forged), 1);
      assert.throws(
        () => hydrateCore(forged),
        /construction debt.*does not equal/,
      );
      const malformed = structuredClone(save) as unknown as ForgeSave;
      const owner = malformed.realEstate.owners.find(
        (item) => item.ownerId === midBuild.developerId,
      )!;
      owner.constructionDebtCents = -1;
      assert.throws(() => hydrateCore(malformed), /construction debt/);
      const fractional = structuredClone(save) as unknown as ForgeSave;
      fractional.realEstate.owners.find(
        (item) => item.ownerId === midBuild.developerId,
      )!.constructionDebtCents = 1.5;
      assert.throws(() => hydrateCore(fractional), /construction debt/);
    }
    // (ii) Posted balances inconsistent with the project tick and progress — above the
    // progress target, or below what the last registry pass posted — with construction
    // debt adjusted to match either way.
    {
      const forged = structuredClone(save) as unknown as ForgeSave;
      const project = clonedProject(forged);
      const completionDraw = completionTargets(project).drawCents;
      adjustConstruction(
        forged,
        project,
        completionDraw - project.postedDrawCents,
      );
      project.postedDrawCents = completionDraw;
      assert.throws(
        () => hydrateCore(forged),
        /inconsistent with project progress/,
      );
      const lowered = structuredClone(save) as unknown as ForgeSave;
      const loweredProject = clonedProject(lowered);
      assert.ok(
        loweredProject.postedDrawCents > 0,
        "the mid-build project has posted draws to lower",
      );
      adjustConstruction(lowered, loweredProject, -1);
      loweredProject.postedDrawCents -= 1;
      assert.throws(
        () => hydrateCore(lowered),
        /inconsistent with project progress/,
      );
    }
    // (iii) Posted balances above the completion loan target, with construction debt adjusted to match.
    {
      const forged = structuredClone(save) as unknown as ForgeSave;
      const project = clonedProject(forged);
      const completionDraw = completionTargets(project).drawCents;
      adjustConstruction(
        forged,
        project,
        completionDraw + 1 - project.postedDrawCents,
      );
      project.postedDrawCents = completionDraw + 1;
      assert.throws(
        () => hydrateCore(forged),
        /exceeds its completion loan target/,
      );
    }
  });

  test("7R.6 zeroing every posted balance and construction debt in a V22 save is rejected with no wholly-unposted exemption", () => {
    const core = buildBoundaryConnectedMixedUseCity();
    core.step(200);
    const save = serializeCore(core);
    assert.ok(
      save.developmentFinance.projects.some(
        (project) => project.postedDrawCents + project.postedInterestCents > 0,
      ),
      "a mid-build project carries postings to zero",
    );
    type ZeroedSave = {
      developmentFinance: {
        projects: { postedDrawCents: number; postedInterestCents: number }[];
      };
      realEstate: { owners: { constructionDebtCents: number; cash: number }[] };
    };
    const forged = structuredClone(save) as unknown as ZeroedSave;
    for (const project of forged.developmentFinance.projects) {
      project.postedDrawCents = 0;
      project.postedInterestCents = 0;
    }
    for (const owner of forged.realEstate.owners)
      owner.constructionDebtCents = 0;
    assert.deepEqual(
      forged.realEstate.owners.map((owner) => owner.cash),
      save.realEstate.owners.map((owner) => owner.cash),
      "the forgery leaves cash untouched",
    );
    assert.throws(
      () => hydrateCore(forged),
      /invalid development finance posted balance inconsistent with project progress at tick 200/,
    );
  });

  test("7R.6 V22 live projects must match their developer-market commitment and developer owner", () => {
    const core = buildBoundaryConnectedMixedUseCity();
    core.step(200);
    const save = serializeCore(core);
    type ForgeProject = {
      awardId: string;
      developerId: string;
      startTick: number;
      completionTick: number;
      postedDrawCents: number;
      postedInterestCents: number;
      proForma: {
        loan: number;
        interestCarry: number;
        scheduleTicks: number;
        delayTicks: number;
      };
    };
    type ForgeSave = {
      clock: { tick: number };
      developmentMarket: {
        commitments: {
          awardId: string;
          developerId: string;
          awardTick: number;
          completionTick: number;
        }[];
      };
      developmentFinance: { projects: ForgeProject[] };
      realEstate: {
        owners: {
          ownerId: string;
          cash: number;
          constructionDebtCents: number;
        }[];
        balances: Record<string, number>;
      };
    };
    const completionTargets = (project: ForgeProject) => {
      const loanCents = Math.round(project.proForma.loan * 100);
      const interestCents = Math.min(
        loanCents,
        Math.max(0, Math.round(project.proForma.interestCarry * 100)),
      );
      return { drawCents: loanCents - interestCents, interestCents };
    };
    const progressDrawTarget = (project: ForgeProject, tick: number) => {
      const schedule = project.proForma.scheduleTicks;
      const fraction =
        schedule <= 0
          ? tick >= project.startTick
            ? 1
            : 0
          : Math.max(0, Math.min(1, (tick - project.startTick) / schedule));
      return Math.round(completionTargets(project).drawCents * fraction);
    };
    const midBuild = save.developmentFinance.projects.find(
      (project) =>
        completionTargets(project as unknown as ForgeProject).drawCents >
        progressDrawTarget(project as unknown as ForgeProject, save.clock.tick),
    )!;
    assert.ok(
      midBuild,
      "a live mid-build project carries the commitment fields to forge",
    );
    assert.ok(
      midBuild.postedDrawCents + midBuild.postedInterestCents > 0,
      "the live project has posted balances",
    );
    const clonedProject = (forged: ForgeSave) =>
      forged.developmentFinance.projects.find(
        (project) => project.awardId === midBuild.awardId,
      )!;
    const assertCommitment = (forged: ForgeSave) =>
      forged.developmentMarket.commitments.find(
        (commitment) => commitment.awardId === midBuild.awardId,
      )!;
    assert.ok(
      assertCommitment(save as unknown as ForgeSave),
      "the project is live: its award has a developer-market commitment",
    );
    // The untouched save hydrates, so each rejection below is the named cross-check.
    assert.doesNotThrow(() => hydrateCore(structuredClone(save)));
    {
      const forged = structuredClone(save) as unknown as ForgeSave;
      clonedProject(forged).startTick += 1;
      assert.throws(
        () => hydrateCore(forged),
        /startTick .*does not match commitment awardTick/,
      );
    }
    {
      const forged = structuredClone(save) as unknown as ForgeSave;
      clonedProject(forged).completionTick += 1;
      assert.throws(
        () => hydrateCore(forged),
        /completionTick .*does not match commitment completionTick/,
      );
    }
    {
      const forged = structuredClone(save) as unknown as ForgeSave;
      clonedProject(forged).proForma.scheduleTicks += 1;
      assert.throws(
        () => hydrateCore(forged),
        /scheduleTicks .*does not match completionTick - startTick/,
      );
    }
    {
      const forged = structuredClone(save) as unknown as ForgeSave;
      clonedProject(forged).developerId = "developer:forged";
      assert.throws(
        () => hydrateCore(forged),
        /developerId .*does not match commitment developerId/,
      );
    }
    {
      const forged = structuredClone(save) as unknown as ForgeSave;
      forged.realEstate.owners = forged.realEstate.owners.filter(
        (owner) => owner.ownerId !== midBuild.developerId,
      );
      assert.throws(
        () => hydrateCore(forged),
        /construction finance developer .* is not a real estate owner/,
      );
    }
  });

  test("7R.6 a boom-delayed live project whose completion runs past its commitment by delayTicks hydrates", () => {
    const core = buildBoundaryConnectedMixedUseCity();
    core.step(200);
    const save = serializeCore(core);
    type ForgeProject = {
      awardId: string;
      developerId: string;
      startTick: number;
      completionTick: number;
      postedDrawCents: number;
      postedInterestCents: number;
      proForma: {
        loan: number;
        interestCarry: number;
        scheduleTicks: number;
        delayTicks: number;
      };
    };
    type ForgeSave = {
      developmentFinance: { projects: ForgeProject[] };
      realEstate: {
        owners: {
          ownerId: string;
          cash: number;
          constructionDebtCents: number;
        }[];
        balances: Record<string, number>;
      };
    };
    const forged = structuredClone(save) as unknown as ForgeSave;
    const project = forged.developmentFinance.projects.find(
      (item) => item.postedDrawCents + item.postedInterestCents > 0,
    )!;
    assert.ok(
      project,
      "a posted live project can be re-based onto a delayed schedule",
    );
    // Re-base the project exactly as a boom underwrite would have: the pro forma schedule
    // and the project completion stretch by delayTicks past the commitment completion,
    // and the posted balances are the new schedule's targets at the most recent pass.
    const loanCents = Math.round(project.proForma.loan * 100);
    const interestCents = Math.min(
      loanCents,
      Math.max(0, Math.round(project.proForma.interestCarry * 100)),
    );
    const drawCents = loanCents - interestCents;
    project.proForma.delayTicks += 17;
    project.proForma.scheduleTicks += 17;
    project.completionTick += 17;
    const fraction = Math.max(
      0,
      Math.min(1, (200 - project.startTick) / project.proForma.scheduleTicks),
    );
    const newDraw = Math.round(drawCents * fraction);
    const newInterest = Math.round(interestCents * fraction * fraction);
    const owner = forged.realEstate.owners.find(
      (item) => item.ownerId === project.developerId,
    )!;
    owner.cash += newDraw - project.postedDrawCents;
    owner.constructionDebtCents +=
      newDraw -
      project.postedDrawCents +
      (newInterest - project.postedInterestCents);
    forged.realEstate.balances.lenders =
      (forged.realEstate.balances.lenders ?? 0) -
      (newDraw - project.postedDrawCents);
    project.postedDrawCents = newDraw;
    project.postedInterestCents = newInterest;
    const restored = hydrateCore(forged);
    assert.deepEqual(
      restored.developmentFinance
        .snapshot()
        .projects.find((item) => item.awardId === project.awardId),
      project,
      "the delayed project hydrates with its re-based schedule intact",
    );
    assert.equal(
      restored.realEstate.ownerView(project.developerId)?.constructionDebtCents,
      owner.constructionDebtCents,
    );
  });

  test("7R.6 failing ledger and book restores are atomic", () => {
    const registry = new RealEstateRegistry();
    registry.drawDevelopmentLoan("developer:a", 500);
    registry.chargeDevelopmentInterest("developer:a", 125);
    const before = registry.snapshot();
    const forgedConstruction = structuredClone(before) as unknown as {
      owners: { ownerId: string; constructionDebtCents: number }[];
    };
    forgedConstruction.owners.find(
      (owner) => owner.ownerId === "developer:a",
    )!.constructionDebtCents = -1;
    assert.throws(
      () => registry.restore(forgedConstruction as never),
      /construction debt/,
    );
    assert.deepEqual(
      registry.snapshot(),
      before,
      "a forged construction debt leaves the ledger snapshot unchanged",
    );
    const forgedScalar = structuredClone(before) as unknown as {
      owners: { ownerId: string; cash: number }[];
      balances: Record<string, number>;
      lastPostedTransaction: number;
    };
    forgedScalar.owners.find(
      (owner) => owner.ownerId === "developer:a",
    )!.cash += 100;
    forgedScalar.balances.lenders = (forgedScalar.balances.lenders ?? 0) - 100;
    forgedScalar.lastPostedTransaction = -1;
    assert.throws(
      () => registry.restore(forgedScalar as never),
      /lastPostedTransaction/,
    );
    assert.deepEqual(
      registry.snapshot(),
      before,
      "a forged scalar leaves the ledger snapshot unchanged",
    );
    const book = new DevelopmentFinanceBook();
    assert.ok(book.underwrite(input("developer:a")).admitted);
    const bookBefore = book.snapshot();
    const forgedBook = structuredClone(bookBefore) as unknown as {
      projects: { postedDrawCents: number }[];
    };
    forgedBook.projects[0]!.postedDrawCents = Number.MAX_SAFE_INTEGER;
    assert.throws(() => book.restore(forgedBook as never), /posted/);
    assert.deepEqual(
      book.snapshot(),
      bookBefore,
      "a forged posted balance leaves the book snapshot unchanged",
    );
  });

  test("7R.6 the kernel invariant throws when live construction debt is corrupted by one cent", () => {
    const core = buildBoundaryConnectedMixedUseCity();
    core.step(200);
    const ledger = structuredClone(core.realEstate.snapshot()) as unknown as {
      owners: { ownerId: string; constructionDebtCents: number }[];
    };
    const owner = ledger.owners.find((item) => item.constructionDebtCents > 0);
    assert.ok(owner, "a developer carries construction debt to corrupt");
    owner.constructionDebtCents += 1;
    core.realEstate.restore(ledger as never);
    assert.throws(
      () => core.step(REAL_ESTATE_RULES.cadenceTicks),
      /construction debt/,
    );
  });

  // ---- Release-time settlement: a finance project must not outlive its commitment.
  // Pre-change, a released or cancelled commitment left its project (with frozen posted
  // balances and construction debt) in the book until the next 50-tick registry pass
  // reconciled it, so a save in that window carried a project with no live commitment.

  test("7R.6 cancelling a mid-build commitment settles its finance project in the same tick", () => {
    const core = buildBoundaryConnectedMixedUseCity();
    core.step(200);
    const target = core.developmentFinance
      .snapshot()
      .projects.find(
        (project) => project.postedDrawCents + project.postedInterestCents > 0,
      )!;
    assert.ok(target, "a mid-build project carries posted balances to settle");
    const commitment = core.developerMarket
      .listCommitments()
      .find((item) => item.awardId === target.awardId)!;
    assert.ok(commitment, "the mid-build project has a live commitment");
    assert.ok(
      core.planning.approval(target.awardId),
      "the mid-build project has a planning approval",
    );
    const posted = target.postedDrawCents + target.postedInterestCents;
    const debtBefore = constructionDebtCentsOf(
      core.realEstate,
      target.developerId,
    );
    const cashBefore = cashCents(core.realEstate, target.developerId);
    const cancelledBefore = core.developmentFinance.summary(
      core.clock.tick,
    ).cancelled;
    const tickBefore = core.clock.tick;
    assert.equal(
      core.developerMarket.cancelProject(commitment.buildingId, 0.5),
      true,
    );
    assert.equal(
      core.clock.tick,
      tickBefore,
      "settlement happens in the same tick as the cancellation",
    );
    assert.equal(
      core.developmentFinance.project(target.awardId),
      undefined,
      "the cancelled project is removed immediately, not at the next registry pass",
    );
    assert.equal(
      core.developmentFinance.summary(tickBefore).cancelled,
      cancelledBefore + 1,
      "the cancellation is counted at cancel time",
    );
    assert.equal(
      constructionDebtCentsOf(core.realEstate, target.developerId),
      debtBefore - posted,
      "construction debt drops by exactly the posted total",
    );
    assert.equal(
      cashCents(core.realEstate, target.developerId),
      cashBefore - posted,
      "the developer repays exactly the posted total in cash",
    );
    assert.equal(
      core.planning.approval(target.awardId),
      undefined,
      "the planning approval is forgotten with the commitment",
    );
    assert.equal(
      core.realEstate.ledgerTotalCents(),
      0,
      "the ledger stays zero-sum",
    );
    const save = serializeCore(core);
    assert.deepEqual(
      serializeCore(hydrateCore(structuredClone(save))),
      save,
      "a save taken right after the cancellation hydrates and round-trips",
    );
  });

  test("7R.6 bulldozing a mid-build building settles its finance project in the same tick", () => {
    const core = buildBoundaryConnectedMixedUseCity();
    core.step(200);
    const target = core.developmentFinance
      .snapshot()
      .projects.find(
        (project) => project.postedDrawCents + project.postedInterestCents > 0,
      )!;
    assert.ok(target, "a mid-build project carries posted balances to settle");
    const commitment = core.developerMarket
      .listCommitments()
      .find((item) => item.awardId === target.awardId)!;
    const building = core.buildings
      .list()
      .find(
        (item) =>
          core.buildings.getV2At(item.x, item.y)?.id === commitment.buildingId,
      )!;
    assert.ok(building, "the mid-build project has a building to bulldoze");
    const posted = target.postedDrawCents + target.postedInterestCents;
    const debtBefore = constructionDebtCentsOf(
      core.realEstate,
      target.developerId,
    );
    const tickBefore = core.clock.tick;
    assert.deepEqual(core.bulldozeAt(building.x, building.y), {
      ok: true,
      kind: "building",
    });
    assert.equal(
      core.clock.tick,
      tickBefore,
      "settlement happens in the same tick as the bulldoze",
    );
    assert.equal(
      core.developerMarket.commitmentForBuilding(commitment.buildingId),
      undefined,
      "bulldozing cancels the building commitment",
    );
    assert.equal(
      core.developmentFinance.project(target.awardId),
      undefined,
      "the bulldozed project is settled and removed immediately",
    );
    assert.equal(
      constructionDebtCentsOf(core.realEstate, target.developerId),
      debtBefore - posted,
      "construction debt drops by exactly the posted total",
    );
    assert.equal(
      core.realEstate.ledgerTotalCents(),
      0,
      "the ledger stays zero-sum",
    );
    const save = serializeCore(core);
    assert.deepEqual(
      serializeCore(hydrateCore(structuredClone(save))),
      save,
      "a save taken right after the bulldoze hydrates and round-trips",
    );
  });

  test("7R.6 released commitments settle in their release tick and no tick carries an orphan project", () => {
    const core = buildBoundaryConnectedMixedUseCity();
    const previous = new Map<string, string>();
    let releases = 0;
    for (let stepped = 0; stepped < 400; stepped++) {
      core.step(1);
      const tick = core.clock.tick;
      const commitments = new Map(
        core.developerMarket
          .listCommitments()
          .map((commitment) => [commitment.awardId, commitment] as const),
      );
      const projects = core.developmentFinance.snapshot().projects;
      for (const project of projects)
        assert.ok(
          commitments.has(project.awardId),
          `tick ${tick}: project ${project.awardId} has a live commitment`,
        );
      for (const awardId of previous.keys()) {
        if (commitments.has(awardId)) continue;
        releases += 1;
        assert.equal(
          projects.find((project) => project.awardId === awardId),
          undefined,
          `tick ${tick}: released project ${awardId} is settled in its release tick`,
        );
      }
      const postedByDeveloper = new Map<string, number>();
      for (const project of projects)
        postedByDeveloper.set(
          project.developerId,
          (postedByDeveloper.get(project.developerId) ?? 0) +
            project.postedDrawCents +
            project.postedInterestCents,
        );
      for (const owner of core.realEstate.snapshot().owners)
        assert.equal(
          owner.constructionDebtCents,
          postedByDeveloper.get(owner.ownerId) ?? 0,
          `tick ${tick}: ${owner.ownerId} construction debt equals its open posted balances`,
        );
      previous.clear();
      for (const project of projects)
        previous.set(project.awardId, project.developerId);
    }
    assert.ok(
      releases >= 2,
      `both reference-city commitments were released and settled in their release ticks (saw ${releases})`,
    );
  });

  test("7R.6 completion finance stays exact while ECO-03 shifts a conserved rent payment", () => {
    // The pre-ECO-03 city reopens its failed establishment at tick 1500
    // with six employees. The re-letting hold prevents this, changing that
    // boundary's housing-market rent by 4,286 cents. All construction and
    // lender postings remain exactly the pre-change amounts.
    const core = buildBoundaryConnectedMixedUseCity();
    core.step(1500);
    const summary = core.developmentFinance.summary(core.clock.tick);
    assert.equal(summary.admitted, 2);
    assert.equal(summary.completed, 2);
    assert.equal(summary.cancelled, 0);
    assert.equal(summary.activeProjects, 0);
    assert.equal(
      core.economyDomain.snapshot(core.clock.tick).businessTurnover
        ?.nextApplicationTick,
      1750,
    );
    assert.equal(core.employmentSnapshot.employed, 0);
    const rentDelta = 4_449_302 - core.propertyMarkets.snapshot().rentCollected;
    assert.equal(rentDelta, 4_286, "the recorded rent difference is exact");
    const owners = new Map(
      core.realEstate
        .snapshot()
        .owners.map((owner) => [owner.ownerId, owner] as const),
    );
    assert.equal(
      owners.get("institutional_developer")?.cash,
      -2316676,
      "developer cash matches the pre-change final balance",
    );
    assert.equal(
      owners.get("institutional_developer")?.constructionDebtCents,
      0,
      "no residual construction debt",
    );
    assert.equal(
      owners.get("owner:legacy-parcel:0:8:parcel:4,11")?.cash,
      41340289 - rentDelta,
      "rent is not posted to the landlord",
    );
    assert.equal(
      core.realEstate.snapshot().balances.lenders,
      -28651935,
      "lender balance matches the pre-change final balance",
    );
    assert.equal(
      core.realEstate.snapshot().balances.households,
      -10371678 + rentDelta,
      "uncollected rent stays with households",
    );
    assert.equal(
      core.realEstate.ledgerTotalCents(),
      0,
      "the ledger stays zero-sum",
    );
  });

  test("7R.6 a V22 project without a live commitment is rejected, however its balances are forged", () => {
    const core = buildBoundaryConnectedMixedUseCity();
    core.step(200);
    const save = serializeCore(core);
    type ForgeSave = {
      developmentMarket: { commitments: { awardId: string }[] };
      developmentFinance: {
        projects: {
          awardId: string;
          developerId: string;
          postedDrawCents: number;
          postedInterestCents: number;
        }[];
      };
      realEstate: {
        owners: { ownerId: string; constructionDebtCents: number }[];
      };
    };
    const target = save.developmentFinance.projects.find(
      (project) => project.postedDrawCents + project.postedInterestCents > 0,
    )!;
    assert.ok(target, "a mid-build project carries the balances to forge");
    assert.ok(
      target.postedDrawCents > 0,
      "the mid-build project has posted draws to lower",
    );
    const withoutCommitment = (forged: ForgeSave) => {
      forged.developmentMarket.commitments =
        forged.developmentMarket.commitments.filter(
          (commitment) => commitment.awardId !== target.awardId,
        );
    };
    const forgedProject = (forged: ForgeSave) =>
      forged.developmentFinance.projects.find(
        (project) => project.awardId === target.awardId,
      )!;
    const adjustDebt = (forged: ForgeSave, delta: number) => {
      const owner = forged.realEstate.owners.find(
        (item) => item.ownerId === target.developerId,
      )!;
      owner.constructionDebtCents += delta;
    };
    const noLiveCommitment = new RegExp(
      `project ${target.awardId.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")} has no live developer commitment`,
    );
    // Deleting the commitment alone: the balances still equal the progress targets and
    // the debt still matches them, so only the missing commitment condemns the save.
    {
      const forged = structuredClone(save) as unknown as ForgeSave;
      withoutCommitment(forged);
      assert.throws(() => hydrateCore(forged), noLiveCommitment);
    }
    // Deleting the commitment and zeroing the project's posted balances and its share
    // of construction debt, to hide the debt entirely.
    {
      const forged = structuredClone(save) as unknown as ForgeSave;
      withoutCommitment(forged);
      const project = forgedProject(forged);
      adjustDebt(
        forged,
        -(project.postedDrawCents + project.postedInterestCents),
      );
      project.postedDrawCents = 0;
      project.postedInterestCents = 0;
      assert.throws(() => hydrateCore(forged), noLiveCommitment);
    }
    // Deleting the commitment and lowering the posted balance by one cent, inside what
    // the old bound for non-live projects allowed, with the debt adjusted to match.
    {
      const forged = structuredClone(save) as unknown as ForgeSave;
      withoutCommitment(forged);
      forgedProject(forged).postedDrawCents -= 1;
      adjustDebt(forged, -1);
      assert.throws(() => hydrateCore(forged), noLiveCommitment);
    }
    // Deleting every commitment and zeroing every posted balance and construction debt.
    {
      const forged = structuredClone(save) as unknown as ForgeSave;
      forged.developmentMarket.commitments = [];
      for (const project of forged.developmentFinance.projects) {
        project.postedDrawCents = 0;
        project.postedInterestCents = 0;
      }
      for (const owner of forged.realEstate.owners)
        owner.constructionDebtCents = 0;
      assert.throws(
        () => hydrateCore(forged),
        /has no live developer commitment/,
      );
    }
  });

  test("7R.6 every tick of a bulldozing construction boom hydrates under the strict V22 rules", () => {
    const core = buildBoundaryConnectedMixedUseCity();
    let bulldozed = 0;
    for (let stepped = 0; stepped < 400; stepped++) {
      core.step(1);
      if (core.clock.tick === 200) {
        const target = core.developmentFinance
          .snapshot()
          .projects.find(
            (project) =>
              project.postedDrawCents + project.postedInterestCents > 0,
          )!;
        const commitment = core.developerMarket
          .listCommitments()
          .find((item) => item.awardId === target.awardId)!;
        const building = core.buildings
          .list()
          .find(
            (item) =>
              core.buildings.getV2At(item.x, item.y)?.id ===
              commitment.buildingId,
          )!;
        assert.deepEqual(core.bulldozeAt(building.x, building.y), {
          ok: true,
          kind: "building",
        });
        bulldozed += 1;
      }
      const save = serializeCore(core);
      const restored = hydrateCore(structuredClone(save));
      assert.deepEqual(
        serializeCore(restored),
        save,
        `tick ${core.clock.tick}: the save hydrates and round-trips under the strict V22 rules`,
      );
    }
    assert.equal(
      bulldozed,
      1,
      "the mid-build bulldoze happened inside the window",
    );
    assert.equal(
      core.clock.tick,
      400,
      "the old lingering window (ticks 337-399) was serialized at every tick",
    );
  });
}

// ---- 7R slice 5: planning and approval (7R.8).
import {
  PlanningPipeline,
  needsVariance,
} from "../src/simulation/development/PropertyMarketSystem.ts";
import { PLANNING_RULES } from "../src/data/economy.ts";
import { serializeCoreV17 } from "../src/save/save.ts";
{
  const application = (
    overrides: Partial<{
      lotId: string;
      definitionId: string;
      zone: "residential" | "commercial" | "industrial";
      intensity: "low" | "medium" | "high";
      tick: number;
      densityBonus: boolean;
      permittingReduction: number;
    }> = {},
  ) => ({
    lotId: "lot:1",
    definitionId: "residential_rowhouse",
    zone: "residential" as const,
    intensity: "medium" as const,
    tick: 0,
    densityBonus: false,
    permittingReduction: 0,
    ...overrides,
  });

  test("7R.8 projects pass concept, zoning, review and permit in order before financing", () => {
    const pipeline = new PlanningPipeline();
    const filed = pipeline.file(application());
    assert.equal(filed.stage, "concept");
    assert.equal(filed.variance, false);
    const stages: string[] = [];
    for (let tick = 0; tick <= filed.permitTick; tick++) {
      const stage = pipeline.entitlement(
        "lot:1",
        "residential_rowhouse",
        tick,
      )!.stage;
      if (stages.at(-1) !== stage) stages.push(stage);
    }
    assert.deepEqual(stages, [
      "concept",
      "zoning",
      "planning-review",
      "permit",
      "financing",
    ]);
    assert.equal(
      filed.permitTick,
      PLANNING_RULES.conceptTicks +
        PLANNING_RULES.zoningTicks +
        PLANNING_RULES.reviewTicks +
        PLANNING_RULES.permitTicks,
    );
    // Filing again returns the same entitlement.
    assert.equal(pipeline.file(application({ tick: 5 })).filedTick, 0);
    assert.throws(
      () =>
        pipeline.startConstruction(
          "lot:1",
          "residential_rowhouse",
          "award:1",
          filed.permitTick - 1,
        ),
      /no issued permit/,
    );
    pipeline.recordFinancingFailure();
    pipeline.startConstruction(
      "lot:1",
      "residential_rowhouse",
      "award:1",
      filed.permitTick,
    );
    assert.equal(
      pipeline.entitlement("lot:1", "residential_rowhouse", filed.permitTick),
      undefined,
      "a permit is used once",
    );
    assert.equal(pipeline.approval("award:1")!.permitTick, filed.permitTick);
    const summary = pipeline.summary(filed.permitTick);
    assert.deepEqual(
      [
        summary.filed,
        summary.started,
        summary.financingFailed,
        summary.applications,
      ],
      [1, 1, 1, 0],
    );
    pipeline.reconcile(new Set());
    assert.equal(pipeline.approval("award:1"), undefined);
  });

  test("7R.8 variances, administrative approval, policy levers and lapsed permits", () => {
    assert.equal(needsVariance("residential", "high", false), true);
    assert.equal(
      needsVariance("residential", "high", true),
      false,
      "the density bonus makes high-intensity housing by right",
    );
    assert.equal(needsVariance("commercial", "medium", false), false);
    assert.equal(needsVariance("industrial", "high", false), false);
    const pipeline = new PlanningPipeline();
    const tower = pipeline.file(
      application({
        lotId: "lot:tower",
        definitionId: "residential_apartment",
        intensity: "high",
      }),
    );
    assert.ok(tower.variance);
    assert.equal(
      pipeline.entitlement(
        "lot:tower",
        "residential_apartment",
        PLANNING_RULES.conceptTicks,
      )!.stage,
      "variance",
    );
    const rowhouse = pipeline.file(application());
    assert.ok(
      tower.permitTick - rowhouse.permitTick ===
        PLANNING_RULES.varianceTicks - PLANNING_RULES.zoningTicks,
    );
    const cottage = pipeline.file(
      application({
        lotId: "lot:small",
        definitionId: "residential_cottage",
        intensity: "low",
      }),
    );
    assert.equal(
      cottage.permitTick,
      PLANNING_RULES.conceptTicks +
        PLANNING_RULES.zoningTicks +
        PLANNING_RULES.permitTicks,
      "small by-right homes skip planning review",
    );
    const fast = pipeline.file(
      application({ lotId: "lot:fast", permittingReduction: 0.5 }),
    );
    assert.ok(
      fast.permitTick < rowhouse.permitTick,
      "the permitting reduction policy shortens review and permit",
    );
    pipeline.sweep(rowhouse.expiresTick);
    assert.equal(
      pipeline.entitlement(
        "lot:1",
        "residential_rowhouse",
        rowhouse.expiresTick,
      ),
      undefined,
    );
    assert.ok(pipeline.summary(rowhouse.expiresTick).expired >= 1);
    const restored = new PlanningPipeline();
    restored.restore(structuredClone(pipeline.snapshot()));
    assert.deepEqual(restored.snapshot(), pipeline.snapshot());
    const forged = structuredClone(pipeline.snapshot()) as unknown as {
      entitlements: { permitTick: number; reviewTick: number }[];
    };
    forged.entitlements[0]!.permitTick = forged.entitlements[0]!.reviewTick - 1;
    assert.throws(
      () => new PlanningPipeline().restore(forged as never),
      /permit tick/,
    );
    const badKey = structuredClone(pipeline.snapshot()) as unknown as {
      entitlements: { key: string }[];
    };
    badKey.entitlements[0]!.key = "elsewhere";
    assert.throws(() => new PlanningPipeline().restore(badKey as never), /key/);
    const counts = structuredClone(pipeline.snapshot()) as unknown as {
      filed: number;
    };
    counts.filed = 0;
    assert.throws(
      () => new PlanningPipeline().restore(counts as never),
      /counts/,
    );
  });

  test("7R.8 permits lapse on the registry cadence with no intervening awards", () => {
    const core = buildBoundaryConnectedMixedUseCity();
    const filed = core.planning.file(application({ lotId: "lot:lapsed" }));
    assert.equal(core.planning.summary(core.clock.tick).expired, 0);
    // Jump the clock to the exact expiry tick and run only the registry pass
    // (advanceRealEstate, the 50-tick kernel system): no legacy tick and no
    // award admission runs, so nothing sweeps through that path.
    core.clock.restore(filed.expiresTick, 1);
    core.advanceRealEstate();
    assert.equal(
      core.planning.entitlement(
        "lot:lapsed",
        "residential_rowhouse",
        core.clock.tick,
      ),
      undefined,
      "the expired permit is gone",
    );
    assert.equal(
      core.planning.summary(core.clock.tick).expired,
      1,
      "expired increments on the cadence sweep",
    );
    // A second sweep in the same tick (e.g. at award admission) must not double-count.
    core.planning.sweep(core.clock.tick);
    core.advanceRealEstate();
    assert.equal(
      core.planning.summary(core.clock.tick).expired,
      1,
      "sweeping twice in one tick counts the lapse once",
    );
  });

  test("7R.8 live awards wait for permits, then build; saves as V18 and V17 migrates with no applications", () => {
    const core = buildBoundaryConnectedMixedUseCity();
    core.step(20);
    // The first awards file applications instead of building.
    assert.equal(
      core.developerMarket.listCommitments().length,
      0,
      "no construction before a permit",
    );
    const early = core.planning.summary(core.clock.tick);
    assert.ok(early.filed > 0);
    assert.equal(early.started, 0);
    core.step(60);
    const commitments = core.developerMarket.listCommitments();
    assert.ok(commitments.length > 0, "permitted projects reach construction");
    for (const commitment of commitments)
      assert.ok(
        core.planning.approval(commitment.awardId),
        `${commitment.awardId} was approved`,
      );
    const building = core.buildings
      .list()
      .find((item) => core.developmentApprovalAt(item.x, item.y))!;
    assert.ok(
      inspectCell(core, building.x, building.y).lines.some((line) =>
        line.startsWith("Approval:"),
      ),
    );
    const html = new LandHousingPanel().render(
      core.landHousingMarketSnapshot,
      core.housingChoiceSnapshot,
      core.housingTenureSnapshot,
      core.housingRelocationSnapshot,
      core.redevelopmentPressureSnapshot,
      core.redevelopmentExecutionSnapshot,
      {
        ...core.realEstate.summary(),
        units: core.residentialUnitStock(),
        owners: core.realEstate.kindCounts(),
        planning: core.planning.summary(core.clock.tick),
      },
    );
    assert.ok(
      html.includes("Planning applications") && html.includes("Permits"),
    );

    const save = serializeCore(core);
    assert.equal(save.saveVersion, 34);
    assert.equal(save.gameVersion, "0.34.0-alternate-feeder-isolation");
    const restored = hydrateCore(structuredClone(save));
    assert.deepEqual(serializeCore(restored), save);
    core.step(400);
    restored.step(400);
    assert.deepEqual(serializeCore(restored), serializeCore(core));

    const migrated = hydrateCore(structuredClone(serializeCoreV17(core)));
    assert.equal(
      migrated.planning.summary(migrated.clock.tick).filed,
      0,
      "no applications are invented",
    );
    const forged = structuredClone(save) as unknown as { planning: unknown };
    forged.planning = "approved";
    assert.throws(() => hydrateCore(forged), /planning must be an object/);
  });

  test("7R.8 live awards with no matching opportunity or developer are cancelled, never admitted past the gates", () => {
    const core = buildBoundaryConnectedMixedUseCity();
    const admit = (
      awards: DevelopmentAward[],
      opportunities: readonly DevelopmentFeasibilityResult[],
    ) =>
      (
        core as unknown as {
          admitDevelopmentAwards: (
            items: DevelopmentAward[],
            feasibility: readonly DevelopmentFeasibilityResult[],
            rate: number,
          ) => DevelopmentAward[];
        }
      ).admitDevelopmentAwards(awards, opportunities, 0.05);
    const lot = core.lots.list().sort((a, b) => a.id.localeCompare(b.id))[0]!;
    const feasibility = {
      lotId: lot.id,
      definitionId: "residential_cottage",
      zone: "residential",
      legal: true,
      feasible: true,
      landValue: 10_000,
      residualLandValue: 50_000,
      preFinanceDevelopmentCost: 100_000,
      stabilizedValue: 400_000,
      riskScore: 0.1,
    } as unknown as DevelopmentFeasibilityResult;
    const capitalBefore = new Map(
      core.developerMarket
        .listDevelopers()
        .map(
          (developer) => [developer.id, developer.availableCapital] as const,
        ),
    );
    const allocate = () => {
      const [award] = core.developerMarket.allocate([feasibility], {
        tick: core.clock.tick,
        marketInterestRate: 0.05,
      });
      assert.ok(award, "allocation produced an award to gate");
      assert.ok(
        core.developerMarket.commitmentForBuilding(award.buildingId),
        "the award holds a developer commitment",
      );
      return award;
    };
    const assertCancelled = (
      awardId: string,
      buildingId: string,
      developerId: string,
    ) => {
      assert.equal(
        core.developerMarket.commitmentForBuilding(buildingId),
        undefined,
        "the unmatched award is cancelled",
      );
      const developer = core.developerMarket.getDeveloperState(developerId)!;
      assert.ok(
        Math.abs(developer.availableCapital - capitalBefore.get(developerId)!) <
          1e-6,
        "capital is recovered in full",
      );
      assert.equal(developer.committedCapital, 0);
      assert.equal(
        core.planning.entitlement(
          lot.id,
          "residential_cottage",
          core.clock.tick,
        ),
        undefined,
        "no planning record was filed for the unmatched award",
      );
      assert.equal(
        core.planning.approval(awardId),
        undefined,
        "no planning approval was issued",
      );
      assert.equal(
        core.developmentFinance.project(awardId),
        undefined,
        "no finance project was underwritten",
      );
      assert.equal(
        core.redevelopmentSafeguards.caseFor(awardId),
        undefined,
        "no displacement case was settled",
      );
    };

    const unmatchedOpportunity = allocate();
    assert.deepEqual(
      admit([unmatchedOpportunity], []),
      [],
      "an award whose opportunity lookup misses is not admitted",
    );
    assertCancelled(
      unmatchedOpportunity.awardId,
      unmatchedOpportunity.buildingId,
      unmatchedOpportunity.developerId,
    );

    const matched = allocate();
    const unmatchedDeveloper = { ...matched, developerId: "developer:ghost" };
    assert.deepEqual(
      admit([unmatchedDeveloper], [feasibility]),
      [],
      "an award whose developer lookup misses is not admitted",
    );
    assertCancelled(matched.awardId, matched.buildingId, matched.developerId);
  });
}

import {
  RedevelopmentSafeguards,
  redevelopmentBlock,
  type DisplacementCheck,
} from "../src/simulation/development/PropertyMarketSystem.ts";
import { REDEVELOPMENT_RULES } from "../src/data/economy.ts";
import { serializeCoreV18 } from "../src/save/save.ts";
{
  const check = (
    overrides: Partial<DisplacementCheck> = {},
  ): DisplacementCheck => ({
    displacedRenters: 4,
    displacedOwners: 2,
    replacementUnits: 12,
    openHomesElsewhere: 10,
    affordableRentalsElsewhere: 4,
    lowerIncomeRenterShare: 0.5,
    lowerIncomeProtection: 1,
    ...overrides,
  });

  test("7R.9 redevelopment safeguards check relocation room, affordable rentals and net homes", () => {
    assert.equal(redevelopmentBlock(check()), undefined);
    assert.equal(
      redevelopmentBlock(
        check({
          displacedRenters: 0,
          displacedOwners: 0,
          openHomesElsewhere: 0,
          replacementUnits: 0,
        }),
      ),
      undefined,
      "a vacant building displaces no one",
    );
    assert.equal(
      redevelopmentBlock(check({ openHomesElsewhere: 5 })),
      "relocation-capacity",
    );
    assert.equal(
      redevelopmentBlock(check({ affordableRentalsElsewhere: 1 })),
      "lower-income-protection",
    );
    assert.equal(
      redevelopmentBlock(
        check({ affordableRentalsElsewhere: 1, lowerIncomeProtection: 0 }),
      ),
      undefined,
      "without the protection policy lower-income renters are not reserved rentals",
    );
    assert.equal(
      redevelopmentBlock(
        check({ affordableRentalsElsewhere: 1, lowerIncomeProtection: 0.5 }),
      ),
      undefined,
      "half protection reserves half as many",
    );
    assert.equal(
      redevelopmentBlock(check({ replacementUnits: 5 })),
      "net-loss-of-homes",
    );
    const safeguards = new RedevelopmentSafeguards();
    assert.equal(
      safeguards.screen(check({ openHomesElsewhere: 0 })),
      "relocation-capacity",
    );
    assert.equal(safeguards.screen(check()), undefined);
    assert.equal(safeguards.summary().blocked["relocation-capacity"], 1);
  });

  test("7R.9 displaced renters get relocation aid, owners are bought out and their mortgages repaid", () => {
    const ledger = new RealEstateRegistry();
    const mortgages = new MortgageBook();
    mortgages.cycle({
      tick: 0,
      marketRate: 0.045,
      sales: [{ buildingId: "b1", units: 2, pricePerUnit: 100_000 * 100 }],
      ownedHomes: new Map([["b1", 2]]),
      buyerMix: { lower: 0, middle: 1, upper: 0 },
      ledger,
    });
    assert.equal(mortgages.summary().activeLoans, 2);
    const safeguards = new RedevelopmentSafeguards();
    safeguards.settle(
      {
        tick: 10,
        buildingId: "b1",
        awardId: "award:1",
        developerId: "developer:a",
        displacedRenters: 3,
        displacedOwners: 2,
        postedRent: 900,
        askingPrice: 100_000,
      },
      ledger,
      mortgages,
    );
    const record = safeguards.caseFor("award:1")!;
    assert.equal(
      record.assistance,
      3 * 900 * REDEVELOPMENT_RULES.assistanceMonths * 100,
    );
    assert.equal(
      record.buyouts,
      Math.round(2 * 100_000 * (1 + REDEVELOPMENT_RULES.buyoutPremium) * 100),
    );
    assert.equal(record.loansRepaid, 2);
    assert.equal(mortgages.summary().activeLoans, 0);
    assert.equal(mortgages.outstandingCents(), 0);
    assert.equal(
      ledger.ledgerTotalCents(),
      0,
      "the property ledger stays balanced",
    );
    assert.equal(ledger.kindOf("developer:a"), "developer");
    const summary = safeguards.summary();
    assert.deepEqual(
      [summary.approved, summary.displacedRenters, summary.displacedOwners],
      [1, 3, 2],
    );
    assert.equal(summary.assistancePaid, record.assistance / 100);
    assert.equal(summary.buyoutsPaid, record.buyouts / 100);
    // Only the most recent cases are kept.
    for (let index = 0; index < REDEVELOPMENT_RULES.casesKept + 3; index++)
      safeguards.settle(
        {
          tick: 20 + index,
          buildingId: `b${index + 2}`,
          awardId: `award:${index + 2}`,
          developerId: "developer:a",
          displacedRenters: 1,
          displacedOwners: 0,
          postedRent: 500,
          askingPrice: 0,
        },
        ledger,
        mortgages,
      );
    assert.equal(safeguards.caseFor("award:1"), undefined);
    assert.equal(
      safeguards.latestCase()!.awardId,
      `award:${REDEVELOPMENT_RULES.casesKept + 4}`,
    );
    assert.equal(
      safeguards.snapshot().cases.length,
      REDEVELOPMENT_RULES.casesKept,
    );
    assert.equal(ledger.ledgerTotalCents(), 0);
    const restored = new RedevelopmentSafeguards();
    restored.restore(structuredClone(safeguards.snapshot()));
    assert.deepEqual(restored.snapshot(), safeguards.snapshot());
    const negative = structuredClone(safeguards.snapshot()) as unknown as {
      assistancePaid: number;
    };
    negative.assistancePaid = -1;
    assert.throws(
      () => new RedevelopmentSafeguards().restore(negative as never),
      /assistance/,
    );
    const counts = structuredClone(safeguards.snapshot()) as unknown as {
      approved: number;
    };
    counts.approved = 0;
    assert.throws(
      () => new RedevelopmentSafeguards().restore(counts as never),
      /counts/,
    );
  });

  test("7R.9 settle records the clamped payment actually moved", () => {
    const ledger = new RealEstateRegistry();
    const mortgages = new MortgageBook();
    const safeguards = new RedevelopmentSafeguards();
    // A negative posted rent makes the raw assistance negative; the ledger
    // payment clamps at zero, so the case record and totals must clamp too.
    safeguards.settle(
      {
        tick: 10,
        buildingId: "b1",
        awardId: "award:clamped",
        developerId: "developer:a",
        displacedRenters: 2,
        displacedOwners: 0,
        postedRent: -900,
        askingPrice: 0,
      },
      ledger,
      mortgages,
    );
    const clamped = safeguards.caseFor("award:clamped")!;
    assert.equal(clamped.assistance, 0);
    assert.equal(clamped.buyouts, 0);
    assert.equal(safeguards.summary().assistancePaid, 0);
    assert.equal(safeguards.summary().buyoutsPaid, 0);
    assert.equal(ledger.ledgerTotalCents(), 0);
    // Clamped assistance does not offset a buyout that is actually paid.
    safeguards.settle(
      {
        tick: 11,
        buildingId: "b2",
        awardId: "award:mixed",
        developerId: "developer:a",
        displacedRenters: 1,
        displacedOwners: 1,
        postedRent: -900,
        askingPrice: 100_000,
      },
      ledger,
      mortgages,
    );
    const mixed = safeguards.caseFor("award:mixed")!;
    const buyouts = Math.round(
      100_000 * (1 + REDEVELOPMENT_RULES.buyoutPremium) * 100,
    );
    assert.equal(mixed.assistance, 0);
    assert.equal(mixed.buyouts, buyouts);
    assert.equal(safeguards.summary().buyoutsPaid, buyouts / 100);
    assert.equal(
      ledger.ownerView("developer:a")!.debt,
      buyouts / 100,
      "lenders financed exactly the recorded buyout",
    );
    assert.equal(ledger.ledgerTotalCents(), 0);
    const restored = new RedevelopmentSafeguards();
    restored.restore(structuredClone(safeguards.snapshot()));
    assert.deepEqual(restored.snapshot(), safeguards.snapshot());
  });

  test("7R.9 live displacement checks read unit stock; saves as V19 and V18 migrates with no cases", () => {
    const core = buildBoundaryConnectedMixedUseCity();
    const occupiedHome = () =>
      core.buildings
        .occupied()
        .find(
          (building) =>
            building.zone === "residential" &&
            core
              .residentialUnitStock()
              .some((stock) => stock.buildingId === building.id),
        );
    for (let ticks = 0; ticks < 600 && !occupiedHome(); ticks += 20)
      core.step(20);
    const home = occupiedHome();
    assert.ok(home, "the city has an occupied home");
    const result = core.displacementCheck({
      lotId: home.lotId,
      definitionId: "residential_apartment",
    })!;
    const stock = core
      .residentialUnitStock()
      .find((item) => item.buildingId === result.buildingId)!;
    assert.equal(result.check.displacedRenters, stock.states.rented);
    assert.equal(result.check.displacedOwners, stock.states.owner_occupied);
    assert.ok(result.check.replacementUnits > 0);
    assert.equal(
      core.displacementCheck({
        lotId: "lot:nowhere",
        definitionId: "residential_apartment",
      }),
      undefined,
      "a vacant lot displaces no one",
    );
    const html = new LandHousingPanel().render(
      core.landHousingMarketSnapshot,
      core.housingChoiceSnapshot,
      core.housingTenureSnapshot,
      core.housingRelocationSnapshot,
      core.redevelopmentPressureSnapshot,
      core.redevelopmentExecutionSnapshot,
      {
        ...core.realEstate.summary(),
        units: core.residentialUnitStock(),
        owners: core.realEstate.kindCounts(),
        redevelopment: core.redevelopmentSafeguards.summary(),
      },
    );
    assert.ok(
      html.includes("Redevelopment safeguards") &&
        html.includes("Displacement"),
    );

    const save = serializeCore(core);
    assert.equal(save.saveVersion, 34);
    const restored = hydrateCore(structuredClone(save));
    assert.deepEqual(serializeCore(restored), save);
    core.step(200);
    restored.step(200);
    assert.deepEqual(serializeCore(restored), serializeCore(core));

    const migrated = hydrateCore(structuredClone(serializeCoreV18(core)));
    assert.equal(
      migrated.redevelopmentSafeguards.summary().approved,
      0,
      "no displacement cases are invented",
    );
    const forged = structuredClone(save) as unknown as {
      redevelopmentSafeguards: unknown;
    };
    forged.redevelopmentSafeguards = 7;
    assert.throws(
      () => hydrateCore(forged),
      /redevelopmentSafeguards must be an object/,
    );
  });
}

// ---- 7R performance budget: the 50-tick registry/markets/mortgage pass.
import { BUILDING_DEFINITION_BY_ID } from "../src/data/buildings.ts";
import type { Building } from "../src/simulation/buildings/BuildingSystem.ts";
{
  test("7R performance budget: one registry pass scans each holding and history entry once at hundreds scale", () => {
    // Recorded Phase 7R performance budget (tests/kernel-performance-evidence.md).
    // Deterministic work counts observed through the core's public API only:
    // test-side wrappers on public methods count calls and argument sizes, and
    // public summaries pin the posted results. No production counters, no
    // wall-clock assertions (timings below are logged, never asserted).
    const core = new SimulationCore({
      terrain: flat(120, 40),
      startingFunds: 10_000_000,
      seed: 77,
    });
    const roadRows = [6, 13, 20, 27, 34] as const;
    for (const y of roadRows) {
      core.buildRoad(
        Array.from({ length: 120 }, (_, x) => ({ x, y })),
        "collector",
      );
    }
    for (const y of roadRows) {
      const cells: { x: number; y: number }[] = [];
      for (let x = 2; x < 118; x++) cells.push({ x, y: y - 1 });
      core.paintZone(cells, "residential");
      for (let x = 3; x < 118; x += 8) core.placeUtility("power", x, y + 1);
      for (let x = 7; x < 118; x += 8) core.placeUtility("water", x, y + 1);
    }
    const lots = core.lots.list().filter((lot) => lot.zone === "residential");
    assert.equal(
      lots.length,
      580,
      "fixture scale: 580 residential lots on five collector rows",
    );
    const definitionIds = [
      "residential_cottage",
      "residential_rowhouse",
      "residential_apartment",
    ] as const;
    const homes: Building[] = lots.map((lot, index) => ({
      id: `budget-home:${index}`,
      lotId: lot.id,
      x: lot.x,
      y: lot.y,
      zone: "residential",
      definitionId: definitionIds[index % definitionIds.length]!,
      status: "occupied",
      constructionStartedTick: 0,
      completionTick: 0,
    }));
    core.buildings.restore(homes);
    // Seed the public tenure snapshot the same way the tick refresh does, so
    // every restored home is a market input without stepping hundreds of
    // buildings through the whole city simulation.
    core.housingTenure.evaluate(
      0.045,
      homes.map((home) => {
        const definition = BUILDING_DEFINITION_BY_ID[home.definitionId];
        if (!definition)
          throw new Error(`unknown fixture definition: ${home.definitionId}`);
        return {
          buildingId: home.id,
          intensity: definition.intensity,
          capacity: definition.residentCapacity,
          askingRent: definition.baseRent,
          personAccessibility: 0.5,
          serviceQuality: 0.5,
          neighborhoodQuality: 0.5,
          utilityRatio: 1,
        };
      }),
    );

    // 240 property-market parcels (one holding each, distinct owners) and 60
    // committed sales of the first 60 parcels to distinct buyers.
    const PARCELS = 240;
    const SALES = 60;
    for (let index = 0; index < PARCELS; index++) {
      core.propertyMarket.registerHolding({
        parcelId: `parcel:budget:${index}`,
        ownerId: `owner:budget:${index}`,
        reservationValue: 50_000 + index * 100,
      });
    }
    for (let index = 0; index < SALES; index++) {
      core.propertyMarket.transact({
        tick: core.clock.tick,
        parcelIds: [`parcel:budget:${index}`],
        buyerId: `investor:budget:${index}`,
        sellerId: `owner:budget:${index}`,
        purpose: "sale",
        price: 100_000 + index * 1_000,
        landValue: 40_000,
        improvementValue: 60_000 + index * 1_000,
      });
    }

    const holdings = core.propertyMarket.snapshot().holdings.length;
    const history = core.propertyMarket.listTransactions().length;
    const tenureBuildings = Object.keys(
      core.housingTenureSnapshot.byBuilding,
    ).length;
    const stocks = core.residentialUnitStock().length;
    assert.equal(holdings, PARCELS);
    assert.equal(
      new Set(
        core.propertyMarket
          .snapshot()
          .holdings.map((holding) => holding.ownerId),
      ).size,
      PARCELS,
    );
    assert.equal(history, SALES);
    assert.equal(tenureBuildings, 580);
    assert.equal(stocks, 580);
    const transfersBefore = core.realEstate.summary().transfers;
    assert.equal(transfersBefore, 0);

    type PassCounts = {
      registerOwner: number;
      kindOf: number;
      classifyOwner: number;
      postCalls: number;
      transactionsScanned: number;
      transactionsPosted: number;
      clearCalls: number;
      marketInputsEvaluated: number;
      mortgageCalls: number;
      mortgageSalesEvaluated: number;
    };
    const freshCounts = (): PassCounts => ({
      registerOwner: 0,
      kindOf: 0,
      classifyOwner: 0,
      postCalls: 0,
      transactionsScanned: 0,
      transactionsPosted: 0,
      clearCalls: 0,
      marketInputsEvaluated: 0,
      mortgageCalls: 0,
      mortgageSalesEvaluated: 0,
    });
    let counts = freshCounts();
    const originalRegisterOwner = core.realEstate.registerOwner.bind(
      core.realEstate,
    );
    core.realEstate.registerOwner = (ownerId, kind) => {
      counts.registerOwner++;
      return originalRegisterOwner(ownerId, kind);
    };
    const originalKindOf = core.realEstate.kindOf.bind(core.realEstate);
    core.realEstate.kindOf = (ownerId) => {
      counts.kindOf++;
      return originalKindOf(ownerId);
    };
    const originalClassifyOwner = core.classifyOwner.bind(core);
    core.classifyOwner = (ownerId) => {
      counts.classifyOwner++;
      return originalClassifyOwner(ownerId);
    };
    const originalPostTransactions = core.realEstate.postTransactions.bind(
      core.realEstate,
    );
    core.realEstate.postTransactions = (transactions, classifyOwner) => {
      counts.postCalls++;
      counts.transactionsScanned += transactions.length;
      const posted = originalPostTransactions(transactions, classifyOwner);
      counts.transactionsPosted += posted;
      return posted;
    };
    const originalClear = core.propertyMarkets.clear.bind(core.propertyMarkets);
    core.propertyMarkets.clear = (inputs, tick, ledger) => {
      counts.clearCalls++;
      counts.marketInputsEvaluated += inputs.length;
      return originalClear(inputs, tick, ledger);
    };
    const originalCycle = core.mortgages.cycle.bind(core.mortgages);
    core.mortgages.cycle = (input) => {
      counts.mortgageCalls++;
      counts.mortgageSalesEvaluated += input.sales.length;
      return originalCycle(input);
    };

    const runPass = () => {
      counts = freshCounts();
      const started = performance.now();
      core.advanceRealEstate();
      return { counts: { ...counts }, elapsedMs: performance.now() - started };
    };
    const assertPassCeilings = (pass: PassCounts, label: string) => {
      assert.equal(
        pass.postCalls,
        1,
        `${label}: exactly one ledger posting call`,
      );
      assert.equal(pass.clearCalls, 1, `${label}: exactly one market clear`);
      assert.equal(
        pass.mortgageCalls,
        1,
        `${label}: exactly one mortgage cycle`,
      );
      assert.ok(
        pass.kindOf <= holdings,
        `${label}: holding scans (${pass.kindOf}) exceed parcels (${holdings})`,
      );
      assert.ok(
        pass.transactionsScanned <= history,
        `${label}: scanned transactions (${pass.transactionsScanned}) exceed history (${history})`,
      );
      assert.ok(
        pass.transactionsPosted <= pass.transactionsScanned,
        `${label}: posted more transactions than scanned`,
      );
      assert.ok(
        pass.registerOwner <= holdings + 2 * pass.transactionsScanned,
        `${label}: owner registrations (${pass.registerOwner}) exceed holdings + 2 per scanned transaction`,
      );
      assert.ok(
        pass.classifyOwner <= holdings + 2 * pass.transactionsScanned,
        `${label}: owner classifications (${pass.classifyOwner}) exceed holdings + 2 per scanned transaction`,
      );
      assert.ok(
        pass.marketInputsEvaluated <= tenureBuildings,
        `${label}: market inputs (${pass.marketInputsEvaluated}) exceed tenure buildings (${tenureBuildings})`,
      );
      assert.ok(
        pass.mortgageSalesEvaluated <= pass.marketInputsEvaluated,
        `${label}: mortgage sales exceed market inputs`,
      );
    };

    // First pass on the seeded state: every holding owner and every new
    // transaction participant is classified and registered exactly as counted.
    const first = runPass();
    assert.deepEqual(first.counts, {
      registerOwner: 360,
      kindOf: 240,
      classifyOwner: 360,
      postCalls: 1,
      transactionsScanned: 60,
      transactionsPosted: 60,
      clearCalls: 1,
      marketInputsEvaluated: 580,
      mortgageCalls: 1,
      mortgageSalesEvaluated: 0,
    });
    assertPassCeilings(first.counts, "first pass");
    const summaryAfterFirst = core.realEstate.summary();
    assert.equal(
      summaryAfterFirst.transfers - transfersBefore,
      first.counts.transactionsPosted,
    );
    assert.equal(summaryAfterFirst.owners, 300);
    assert.equal(summaryAfterFirst.transferVolume, 7_770_000);
    assert.equal(summaryAfterFirst.transferTaxes, 77_700);
    assert.equal(summaryAfterFirst.lastPostedTransaction, 60);
    assert.equal(
      core.propertyMarkets.summary().listings,
      580,
      "one listing per evaluated market input",
    );
    assert.equal(core.realEstate.ledgerTotalCents(), 0);

    // Steady-state pass with nothing new: registrations and classifications
    // drop to zero and nothing posts, but the scan work is unchanged — holding
    // owners are still probed once each, the whole transaction history is
    // still handed to the ledger, and every market input is still evaluated.
    const second = runPass();
    assert.deepEqual(second.counts, {
      registerOwner: 0,
      kindOf: 240,
      classifyOwner: 0,
      postCalls: 1,
      transactionsScanned: 60,
      transactionsPosted: 0,
      clearCalls: 1,
      marketInputsEvaluated: 580,
      mortgageCalls: 1,
      mortgageSalesEvaluated: 0,
    });
    assertPassCeilings(second.counts, "steady-state pass");
    assert.equal(
      core.realEstate.summary().transfers,
      60,
      "history is never replayed",
    );
    assert.equal(core.realEstate.ledgerTotalCents(), 0);

    console.log(
      "# REALESTATE7R_PASS_BUDGET",
      JSON.stringify({
        seed: 77,
        parcels: holdings,
        transactionHistory: history,
        tenureBuildings,
        firstPass: first.counts,
        firstPassMs: Number(first.elapsedMs.toFixed(2)),
        steadyPass: second.counts,
        steadyPassMs: Number(second.elapsedMs.toFixed(2)),
      }),
    );
  });
}

import { serializeCoreV19 } from "../src/save/save.ts";
{
  test("8.1 live households follow housing every tick, show in the panel and inspector, and save as V22", () => {
    const core = buildBoundaryConnectedMixedUseCity();
    for (
      let ticks = 0;
      ticks < 600 && core.households.people() === 0;
      ticks += 20
    )
      core.step(20);
    core.step(137);
    const housed = core.housingRelocation
      .snapshotState()
      .allocations.reduce((sum, item) => sum + item.residents, 0);
    assert.ok(housed > 0);
    assert.ok(
      Math.abs(core.households.people() - housed) < 1e-6,
      "household members are the housed residents",
    );
    const people = core.peopleSummary();
    assert.ok(Math.abs(people.people - housed) < 1e-6);
    assert.ok(people.households > 0 && people.averageHouseholdSize > 1);
    const home = core.buildings
      .list()
      .find(
        (building) => core.households.householdsIn(building.id).length > 0,
      )!;
    assert.ok(
      inspectCell(core, home.x, home.y).lines.some((line) =>
        line.startsWith("Households:"),
      ),
    );
    const html = new LandHousingPanel().render(
      core.landHousingMarketSnapshot,
      core.housingChoiceSnapshot,
      core.housingTenureSnapshot,
      core.housingRelocationSnapshot,
      core.redevelopmentPressureSnapshot,
      core.redevelopmentExecutionSnapshot,
      undefined,
      people,
    );
    assert.ok(
      html.includes("Households") &&
        html.includes("People by age") &&
        html.includes("Household money"),
    );

    const save = serializeCore(core);
    assert.equal(save.saveVersion, 34);
    assert.equal(save.gameVersion, "0.34.0-alternate-feeder-isolation");
    const restored = hydrateCore(structuredClone(save));
    assert.deepEqual(serializeCore(restored), save);
    core.step(300);
    restored.step(300);
    assert.deepEqual(serializeCore(restored), serializeCore(core));

    const migrated = hydrateCore(structuredClone(serializeCoreV19(core)));
    const migratedHoused = migrated.housingRelocation
      .snapshotState()
      .allocations.reduce((sum, item) => sum + item.residents, 0);
    assert.ok(
      Math.abs(migrated.households.people() - migratedHoused) < 1e-6,
      "V19 migration forms households from placed residents",
    );
    const forged = structuredClone(save) as unknown as { households: unknown };
    forged.households = [];
    assert.throws(() => hydrateCore(forged), /households must be an object/);
  });
}

test("8.2 births claim death vacancies in a saturated live city", () => {
  const core = buildBoundaryConnectedMixedUseCity();
  for (
    let month = 0;
    month < 200 &&
    core.population.population < core.buildings.residentialCapacity();
    month++
  )
    core.step(50);
  assert.ok(
    core.population.population >= core.buildings.residentialCapacity(),
    "the city saturates",
  );
  const atSaturation = core.households.lifeCycleTotals();
  const vacancyAtSaturation = Math.max(
    0,
    core.buildings.residentialCapacity() - core.population.population,
  );
  const capacityAtSaturation = core.buildings.residentialCapacity();
  core.step(20000);
  const totals = core.households.lifeCycleTotals();
  const births = totals.births - atSaturation.births;
  const deaths = totals.deaths - atSaturation.deaths;
  assert.ok(births > 0, "births happen in a full city as deaths free room");
  assert.ok(
    births <=
      deaths +
        vacancyAtSaturation +
        Math.max(
          0,
          core.buildings.residentialCapacity() - capacityAtSaturation,
        ),
    "births are bounded by the deaths and vacancies that made room for them",
  );
  const housed = core.housingRelocation
    .allocationsView()
    .reduce((sum, item) => sum + item.residents, 0);
  assert.ok(
    Math.abs(core.households.people() - housed) < 1e-6,
    "households still match housing",
  );
});

import { serializeCoreV20 } from "../src/save/save.ts";
{
  test("8.2 a live city has whole births and deaths, keeps households matched, and saves as V22", () => {
    const core = buildBoundaryConnectedMixedUseCity();
    core.step(4100);
    const totals = core.households.lifeCycleTotals();
    assert.ok(totals.deaths >= 1, "seniors die");
    assert.ok(
      Math.abs(totals.births - Math.round(totals.births)) < 1e-6 &&
        Math.abs(totals.deaths - Math.round(totals.deaths)) < 1e-6,
    );
    assert.ok(
      totals.retirements > 0 && totals.leftHome > 0 && totals.cameOfAge > 0,
    );
    const housed = core.housingRelocation
      .allocationsView()
      .reduce((sum, item) => sum + item.residents, 0);
    assert.ok(Math.abs(core.households.people() - housed) < 1e-6);
    const html = new LandHousingPanel().render(
      core.landHousingMarketSnapshot,
      core.housingChoiceSnapshot,
      core.housingTenureSnapshot,
      core.housingRelocationSnapshot,
      core.redevelopmentPressureSnapshot,
      core.redevelopmentExecutionSnapshot,
      undefined,
      core.peopleSummary(),
    );
    assert.ok(html.includes("Life events"));

    const save = serializeCore(core);
    assert.equal(save.saveVersion, 34);
    assert.equal(save.gameVersion, "0.34.0-alternate-feeder-isolation");
    const restored = hydrateCore(structuredClone(save));
    assert.deepEqual(serializeCore(restored), save);
    core.step(600);
    restored.step(600);
    assert.deepEqual(serializeCore(restored), serializeCore(core));

    const migrated = hydrateCore(structuredClone(serializeCoreV20(core)));
    assert.equal(
      migrated.households.lifeCycleTotals().births,
      0,
      "no life events are invented",
    );
    const forged = structuredClone(save) as unknown as {
      householdLifeCycle: unknown;
    };
    forged.householdLifeCycle = null;
    assert.throws(
      () => hydrateCore(forged),
      /householdLifeCycle must be an object/,
    );
  });
}

import { validateHouseholdsAgainstHousing } from "../src/simulation/population/PopulationSystem.ts";
import { hydrateCoreV21, serializeCoreV21 } from "../src/save/save.ts";
{
  test("8.1/8.2 forged household saves are rejected at hydration while a genuine aged city still continues identically", () => {
    const core = buildBoundaryConnectedMixedUseCity();
    core.step(4100);
    assert.ok(
      core.households.lifeCycleTotals().deaths >= 1,
      "months of life cycle have run before saving",
    );
    const housing = core.housingRelocation.snapshotState();
    assert.doesNotThrow(
      () =>
        validateHouseholdsAgainstHousing({
          allocations: housing.allocations,
          cohorts: core.households.snapshot().cohorts,
          population: core.population.population,
          unplacedResidents: housing.unplaced.reduce(
            (sum, item) => sum + item.residents,
            0,
          ),
        }),
      "the genuine live state passes per-building validation",
    );
    const save = serializeCore(core);
    const liveBefore = serializeCore(core);
    type ForgedHouseholdSave = {
      households: { cohorts: { buildingId: string; households: number }[] };
      householdLifeCycle: { totals: { births: number }; lastMonthTick: number };
    };
    const unknownBuilding = structuredClone(
      save,
    ) as unknown as ForgedHouseholdSave;
    unknownBuilding.households.cohorts[0]!.buildingId =
      "building:does-not-exist";
    assert.throws(
      () => hydrateCore(unknownBuilding),
      /references unknown housing allocation/,
      "a cohort whose building was never placed fails",
    );
    const tripled = structuredClone(save) as unknown as ForgedHouseholdSave;
    tripled.households.cohorts[0]!.households *= 3;
    assert.throws(
      () => hydrateCore(tripled),
      /hold .* people but housing placed/,
      "tripled cohort weight no longer matches placed residents",
    );
    const emptied = structuredClone(save) as unknown as ForgedHouseholdSave;
    emptied.households.cohorts = [];
    assert.throws(
      () => hydrateCore(emptied),
      /hold 0 people but housing placed/,
      "empty cohorts while residents are housed fail",
    );
    const inflatedTotals = structuredClone(
      save,
    ) as unknown as ForgedHouseholdSave;
    inflatedTotals.householdLifeCycle.totals.births = 1e15;
    assert.throws(
      () => hydrateCore(inflatedTotals),
      /invalid life cycle births/,
      "life-event totals beyond any accrueable bound fail",
    );
    const inflatedMonthAndTotals = structuredClone(
      save,
    ) as unknown as ForgedHouseholdSave;
    inflatedMonthAndTotals.householdLifeCycle.totals.births = 1e15;
    inflatedMonthAndTotals.householdLifeCycle.lastMonthTick = 5e9;
    assert.throws(
      () => hydrateCore(inflatedMonthAndTotals),
      /invalid life cycle month/,
      "a last month tick beyond the save clock tick fails even with inflated totals",
    );
    const inflatedClockToo = structuredClone(
      serializeCoreV21(core),
    ) as unknown as ForgedHouseholdSave & { clock: { tick: number } };
    inflatedClockToo.householdLifeCycle.totals.births = 1e15;
    inflatedClockToo.householdLifeCycle.lastMonthTick = 5e9;
    inflatedClockToo.clock.tick = 5e9 + 1000;
    assert.throws(
      () => hydrateCoreV21(inflatedClockToo),
      /invalid life cycle births/,
      "inflating the clock tick too still fails the absolute totals ceiling",
    );
    assert.deepEqual(
      serializeCore(core),
      liveBefore,
      "every forged save leaves the live core untouched",
    );

    const restored = hydrateCore(structuredClone(save));
    assert.deepEqual(
      serializeCore(restored),
      save,
      "a genuine save taken after months of life cycle round-trips",
    );
    core.step(600);
    restored.step(600);
    assert.deepEqual(
      serializeCore(restored),
      serializeCore(core),
      "the genuine save continues identically",
    );
  });
}

{
  test("8.1 saves taken immediately after outside-tick housing mutations load and continue identically", () => {
    const survived = (core: SimulationCore, label: string) => {
      const save = serializeCore(core);
      const restored = hydrateCore(structuredClone(save));
      assert.deepEqual(
        serializeCore(restored),
        save,
        `${label}: the save taken immediately after the mutation round-trips`,
      );
      core.step(300);
      restored.step(300);
      assert.deepEqual(
        serializeCore(restored),
        serializeCore(core),
        `${label}: the restored core continues identically`,
      );
    };

    // Bulldozing a residential building displaces its residents from housing right
    // away; households must follow in the same call, or the save in between ticks
    // holds cohorts for a building housing no longer places anyone in.
    const bulldozed = buildBoundaryConnectedMixedUseCity();
    bulldozed.step(180);
    const home = bulldozed.buildings
      .list()
      .find(
        (building) =>
          building.zone === "residential" &&
          bulldozed.households.householdsIn(building.id).length > 0,
      )!;
    assert.ok(home, "fixture has a residential building with households");
    assert.equal(bulldozed.bulldozeAt(home.x, home.y).ok, true);
    assert.equal(
      bulldozed.households.householdsIn(home.id).length,
      0,
      "households leave the bulldozed building immediately",
    );
    survived(bulldozed, "bulldoze residential building");

    // The same bulldoze on an aged city whose building already carries service
    // jobs/incidents: the save must load immediately (the reported regression),
    // and households, housing and population must continue identically. Full
    // serialize equality is not asserted here because paused saves deliberately
    // sanitize orphaned service jobs in the save only (see the audit-hardening
    // bulldoze-sanitize test); that pre-existing services divergence is separate
    // from the household desync fixed here.
    const aged = buildBoundaryConnectedMixedUseCity();
    aged.step(1200);
    const agedHome = aged.buildings
      .list()
      .find(
        (building) =>
          building.zone === "residential" &&
          aged.households.householdsIn(building.id).length > 0,
      )!;
    assert.ok(
      agedHome,
      "aged fixture has a residential building with households",
    );
    assert.equal(aged.bulldozeAt(agedHome.x, agedHome.y).ok, true);
    assert.equal(
      aged.households.householdsIn(agedHome.id).length,
      0,
      "households leave the aged bulldozed building immediately",
    );
    const agedRestored = hydrateCore(structuredClone(serializeCore(aged)));
    aged.step(300);
    agedRestored.step(300);
    assert.deepEqual(
      agedRestored.households.snapshot(),
      aged.households.snapshot(),
      "households continue identically after the aged bulldoze save",
    );
    assert.equal(
      agedRestored.population.population,
      aged.population.population,
    );
    assert.deepEqual(
      agedRestored.housingRelocation.snapshotState(),
      aged.housingRelocation.snapshotState(),
      "housing continues identically after the aged bulldoze save",
    );

    // Building a road and painting new residential zoning between ticks.
    const built = buildBoundaryConnectedMixedUseCity();
    built.step(1200);
    assert.equal(
      built.buildRoad(
        Array.from({ length: 10 }, (_, x) => ({ x, y: 5 })),
        "local",
      ).ok,
      true,
    );
    assert.equal(
      built.paintZone(
        [
          { x: 4, y: 4 },
          { x: 5, y: 4 },
          { x: 6, y: 4 },
        ],
        "residential",
      ).painted,
      3,
    );
    survived(built, "build road and paint zone");

    // Changing development/relocation policy between ticks (its housing sync may
    // re-place residents under the new tenure options).
    const policy = buildBoundaryConnectedMixedUseCity();
    policy.step(1200);
    policy.setDevelopmentPolicy({
      permittingCostReduction: 0.5,
      affordableHousingShare: 0.2,
    });
    survived(policy, "set development policy");

    // Restoring a housing state that no longer places the households' building.
    const restored = buildBoundaryConnectedMixedUseCity();
    restored.step(1200);
    const housing = restored.housingRelocation.snapshotState();
    const removedBuilding = housing.allocations[0]!.buildingId;
    const removed = housing.allocations.filter(
      (allocation) => allocation.buildingId === removedBuilding,
    );
    assert.ok(
      removed.length > 0 &&
        restored.households.householdsIn(removedBuilding).length > 0,
      "fixture building is placed and housed",
    );
    restored.restoreHousingState({
      allocations: housing.allocations.filter(
        (allocation) => allocation.buildingId !== removedBuilding,
      ),
      unplaced: [
        ...housing.unplaced,
        ...removed.map((allocation) => ({
          band: allocation.band,
          tenurePreference: allocation.tenure,
          residents: allocation.residents,
          displaced: false,
        })),
      ],
      totals: housing.totals,
    });
    assert.equal(
      restored.households.householdsIn(removedBuilding).length,
      0,
      "households follow the restored housing state immediately",
    );
    survived(restored, "restore housing state");

    // Executing a site assembly on a populated city between ticks.
    const assembled = new SimulationCore({
      terrain: flat(),
      startingFunds: 5_000_000,
      seed: 5,
    });
    assert.equal(
      assembled.buildRoad(
        Array.from({ length: 40 }, (_, x) => ({ x, y: 12 })),
        "collector",
      ).ok,
      true,
    );
    assert.equal(
      assembled.paintZone(
        Array.from({ length: 6 }, (_, index) => ({ x: 4 + index, y: 11 })),
        "residential",
      ).painted,
      6,
    );
    for (const [x, y] of [
      [6, 13],
      [10, 13],
    ] as const)
      assembled.placeUtility("power", x, y);
    assembled.placeUtility("water", 18, 13);
    assembled.placeUtility("landfill", 30, 13);
    assembled.step(1200);
    assert.ok(
      assembled.households.people() > 0,
      "fixture city is populated before assembly",
    );
    const [parcel] = assembled.cadastre.listParcels();
    assert.ok(parcel);
    const split = assembled.cadastralMutations.splitParcel(parcel.id, [
      { x: 140, y: 220 },
      { x: 140, y: 240 },
    ]);
    assert.equal(split.committed, true, split.rejectionReasons.join(","));
    const [west] = split.resultingParcelIds;
    assert.ok(west);
    const candidate = assembled.siteAssemblyCandidates(west)[0]!;
    assert.ok(candidate, "fixture yields an assembly candidate");
    assert.equal(assembled.executeSiteAssembly(candidate).committed, true);
    survived(assembled, "execute site assembly");
  });
}

// ---- 6R performance budget (audit follow-up F6): deterministic work counts
// for one formation lifecycle tick (250) and one settle+dispatch lifecycle
// tick (500), observed through test-side wrappers on public methods. No
// wall-clock assertion (elapsedMs is logged, informational only); see the 6R
// section of tests/kernel-performance-evidence.md. Assertions are the stated
// structural ceilings in forming firms/firms/pools/gateways/dispatches —
// exact seed-77 counts are deliberately not pinned, except ONE documented
// drift alarm: tick-500 routes === 3 must be updated consciously if dispatch
// routing work changes.
{
  test("6R performance budget: lifecycle tick work counts scale with firms, pools and dispatches", () => {
    const core = buildBoundaryConnectedMixedUseCity();
    const counts = {
      allocate: 0,
      allocateFirmArguments: 0,
      idle: 0,
      settle: 0,
      open: 0,
      production: 0,
      routes: 0,
      delivered: 0,
      record: 0,
      dispatch: 0,
    };
    const reset = () => {
      counts.allocate =
        counts.allocateFirmArguments =
        counts.idle =
        counts.settle =
        counts.open =
        counts.production =
        counts.routes =
        counts.delivered =
        counts.record =
        counts.dispatch =
          0;
    };
    const snapshotCounts = () => ({ ...counts });
    const originalAllocate = core.skilledLabor.allocateDetailed.bind(
      core.skilledLabor,
    );
    core.skilledLabor.allocateDetailed = (firms, population, inputs) => {
      counts.allocate++;
      counts.allocateFirmArguments += firms.length;
      return originalAllocate(firms, population, inputs);
    };
    const originalIdle = core.skilledLabor.idleBySkill.bind(core.skilledLabor);
    core.skilledLabor.idleBySkill = (firms, population, inputs) => {
      counts.idle++;
      return originalIdle(firms, population, inputs);
    };
    const originalSettle = core.firmAccounts.settle.bind(core.firmAccounts);
    core.firmAccounts.settle = (firm, values, context) => {
      counts.settle++;
      return originalSettle(firm, values, context);
    };
    const originalOpen = core.firmAccounts.open.bind(core.firmAccounts);
    core.firmAccounts.open = (firm, sector) => {
      counts.open++;
      return originalOpen(firm, sector);
    };
    const originalProduction = core.economyDomain.production.runFirmCycle.bind(
      core.economyDomain.production,
    );
    core.economyDomain.production.runFirmCycle = (
      firm,
      inventories,
      context,
    ) => {
      counts.production++;
      return originalProduction(firm, inventories, context);
    };
    const originalRoute = core.pathfinding.findRoute.bind(core.pathfinding);
    core.pathfinding.findRoute = (graph, start, end, options) => {
      counts.routes++;
      return originalRoute(graph, start, end, options);
    };
    const originalDelivered = core.supplierChoice.deliveredCost.bind(
      core.supplierChoice,
    );
    core.supplierChoice.deliveredCost = (order, candidate, routeCost) => {
      counts.delivered++;
      return originalDelivered(order, candidate, routeCost);
    };
    const originalRecord = core.supplierChoice.recordChoice.bind(
      core.supplierChoice,
    );
    core.supplierChoice.recordChoice = (...args) => {
      counts.record++;
      const [order, kind, id, cost, scored] = args;
      assert.ok(
        scored,
        "each committed supplier has its original scored inputs",
      );
      assert.ok(
        counts.dispatch >= counts.record,
        "recorded choices follow successful dispatch",
      );
      return originalRecord(order, kind, id, cost, scored);
    };
    const originalDispatch = core.economyDomain.freightVehicles.dispatch.bind(
      core.economyDomain.freightVehicles,
    );
    core.economyDomain.freightVehicles.dispatch = (shipment, route, tick) => {
      counts.dispatch++;
      return originalDispatch(shipment, route, tick);
    };
    // Residence pools for the labor clearing, derived exactly as
    // SimulationCoreBase.residencePools() derives them: distinct housed
    // buildings among the housing allocations.
    const poolsAt = () =>
      new Set(
        core.housingRelocation
          .snapshotState()
          .allocations.filter((allocation) => allocation.residents > 0)
          .map((allocation) => allocation.buildingId),
      ).size;

    // Tick 250: the eligible-building sync creates the forming firm inside
    // the tick, entrepreneurship evaluates it, it forms and opens an account,
    // and the production pass allocates labor and runs its first cycle.
    core.step(249);
    assert.equal(
      core.economyDomain.firms.list().length,
      0,
      "no firms exist before the first lifecycle tick",
    );
    const pools250 = poolsAt();
    const gateways250 = core.economyDomain.trade.listGateways().length;
    const started250 = performance.now();
    reset();
    core.step(1);
    const elapsed250 = performance.now() - started250;
    const tick250 = snapshotCounts();
    const firms250 = core.economyDomain.firms.list();
    const forming250 = firms250.filter(
      (firm) => firm.formationTick === 250,
    ).length;
    const active250 = firms250.filter(
      (firm) => firm.status === "operating" || firm.status === "distressed",
    ).length;
    assert.equal(core.clock.tick, 250);
    assert.ok(
      pools250 >= 1,
      "seed-77 fixture has at least one residence pool at tick 250",
    );
    assert.ok(
      gateways250 >= 1,
      "seed-77 fixture has at least one boundary gateway",
    );
    assert.ok(forming250 >= 1, "at least one firm forms at tick 250");
    assert.ok(
      tick250.idle <= forming250,
      "idle recomputations never exceed forming evaluations",
    );
    assert.ok(
      tick250.idle >= 1,
      "at least one idle recomputation for the forming firms",
    );
    assert.equal(
      tick250.allocate - tick250.idle,
      1,
      "exactly one production allocation per production tick",
    );
    assert.ok(
      tick250.allocate <= 1 + forming250,
      "allocations <= 1 production + 1 per forming firm",
    );
    assert.ok(
      tick250.allocateFirmArguments <= tick250.allocate * firms250.length,
      "firm arguments per allocation bounded by the firm count",
    );
    assert.ok(
      tick250.settle <= 0,
      "just-formed firms do not settle in their formation tick",
    );
    assert.ok(
      tick250.open <= forming250 + tick250.settle,
      "account opens bounded by formations plus settlements",
    );
    assert.ok(
      tick250.production <= active250,
      "production cycles bounded by active firms",
    );
    assert.ok(active250 >= 1, "at least one active firm after formation");
    assert.ok(
      tick250.routes <= forming250 * 4 * gateways250,
      "reachability routes bounded by forming x access nodes x gateways",
    );
    assert.ok(
      tick250.delivered <= 0,
      "no dispatch scoring on the formation tick",
    );
    assert.ok(
      tick250.record <= 0,
      "no supplier choice recorded on the formation tick",
    );
    assert.ok(tick250.dispatch <= 0, "no dispatch on the formation tick");

    // Tick 500: lifecycle settlement, production allocation + cycles, and a
    // replenishment tick with one dispatched order all land on the same tick.
    while (core.clock.tick < 499) core.step(1);
    const firmsBefore500 = core.economyDomain.firms.list();
    const settleEligible500 = firmsBefore500.filter(
      (firm) =>
        (firm.status === "operating" || firm.status === "distressed") &&
        firm.formationTick < 500,
    ).length;
    const exportFirms500 = firmsBefore500.filter(
      (firm) =>
        firm.status === "operating" &&
        (firm.archetype === "light_manufacturing" ||
          firm.archetype === "assembly_manufacturing"),
    ).length;
    const pools500 = poolsAt();
    const gateways500 = core.economyDomain.trade.listGateways().length;
    const started500 = performance.now();
    reset();
    core.step(1);
    const elapsed500 = performance.now() - started500;
    const tick500 = snapshotCounts();
    const firms500 = core.economyDomain.firms.list();
    const active500 = firms500.filter(
      (firm) => firm.status === "operating" || firm.status === "distressed",
    ).length;
    assert.equal(core.clock.tick, 500);
    const forming500 = firms500.filter(
      (firm) => firm.formationTick === 500,
    ).length;
    assert.ok(
      pools500 >= 1,
      "seed-77 fixture still has at least one residence pool at tick 500",
    );
    assert.ok(
      tick500.idle <= forming500,
      "idle recomputations bounded by forming evaluations this tick",
    );
    assert.equal(
      tick500.allocate - tick500.idle,
      1,
      "exactly one production allocation per production tick",
    );
    assert.ok(
      tick500.allocate <= 1 + tick500.idle,
      "allocations <= 1 production + idle recomputations",
    );
    assert.ok(
      tick500.allocateFirmArguments <= tick500.allocate * firms500.length,
      "firm arguments per allocation bounded by the firm count",
    );
    assert.ok(
      tick500.allocateFirmArguments * pools500 <=
        tick500.allocate * firms500.length * pools500,
      "labor firm x pool work bounded by allocations x firms x pools",
    );
    assert.ok(
      tick500.settle <= settleEligible500,
      "settlements bounded by pre-existing active firms",
    );
    assert.ok(
      settleEligible500 >= 1,
      "the fixture has a settle-eligible firm at tick 500",
    );
    assert.ok(
      tick500.open <= tick500.settle + forming500,
      "account opens bounded by settlements (each settle calls open) plus formations",
    );
    assert.ok(
      tick500.production <= active500,
      "production cycles bounded by active firms",
    );
    assert.ok(
      tick500.dispatch >= 1,
      "at least one replenishment order dispatched",
    );
    assert.ok(
      tick500.record >= 1 && tick500.record <= tick500.dispatch,
      "one supplier choice recorded per firm-bound dispatch",
    );
    assert.ok(
      tick500.delivered >= tick500.dispatch,
      "every dispatch scores at least one candidate",
    );
    assert.ok(
      tick500.delivered <=
        tick500.dispatch * (gateways500 + firmsBefore500.length),
      "candidates scored per dispatch bounded by gateways + firms",
    );
    // DRIFT ALARM (the one exact pin in this budget): at recording time tick
    // 500 routes 2 candidate-scoring routes + 1 winner re-route = 3 (one access
    // node each side). If dispatch routing work legitimately changes, update
    // this number consciously and record why in kernel-performance-evidence.md.
    assert.equal(
      tick500.routes,
      3,
      "drift alarm: tick-500 routes = candidate scorings + winner re-route (see kernel-performance-evidence.md)",
    );
    assert.ok(
      tick500.routes <=
        tick500.delivered * 16 +
          tick500.dispatch * 16 +
          exportFirms500 * gateways500 * 4,
      "routes bounded by candidate scoring (<=4x4 access pairs) + winner re-route + export scan",
    );
    console.log({
      budget: "6R economy/labor lifecycle ticks",
      pools250,
      gateways250,
      tick250,
      tick500,
      elapsed250Ms: Number(elapsed250.toFixed(2)),
      elapsed500Ms: Number(elapsed500.toFixed(2)),
    });
  });
}

// ---- Phase 8 performance budget (audit follow-up F6): deterministic counters
// only, observed through test-side wrappers on the public household-registry
// methods. No wall-clock assertion (elapsedMs is logged, informational only);
// see the Phase 8 section of tests/kernel-performance-evidence.md.
{
  test("Phase 8 household performance budget: reconcile identity skip, cohort ceiling and sort inputs over 1,000 ticks", () => {
    const core = buildBoundaryConnectedMixedUseCity();
    const counts = {
      reconcile: 0,
      identitySkip: 0,
      effective: 0,
      settleMonth: 0,
      lifeCycleMonth: 0,
      lifeCycleWithChanges: 0,
      people: 0,
      summary: 0,
    };
    // Largest sort input observed at each wrapped entry point: every one of
    // settleMonth, lifeCycleMonth, people, summary and an effective reconcile
    // sorts the cohort keys (reconcile also sorts the placement keys), so the
    // cohort count at entry is that pass's sort input size.
    const sortInputs = {
      reconcileCohorts: 0,
      reconcilePlacements: 0,
      settleMonth: 0,
      lifeCycleMonth: 0,
      people: 0,
      summary: 0,
    };
    const cohortsNow = () => core.households.snapshot().cohorts.length;
    const originalReconcile = core.households.reconcile.bind(core.households);
    let lastAllocations: unknown = null;
    core.households.reconcile = (allocations) => {
      counts.reconcile++;
      // The registry itself skips when handed the identical array it last
      // reconciled with (allocationsView replaces the array, never edits it),
      // so a repeat reference here is exactly a pass through that skip.
      if (allocations === lastAllocations) counts.identitySkip++;
      else counts.effective++;
      lastAllocations = allocations;
      sortInputs.reconcileCohorts = Math.max(
        sortInputs.reconcileCohorts,
        cohortsNow(),
      );
      sortInputs.reconcilePlacements = Math.max(
        sortInputs.reconcilePlacements,
        allocations.length,
      );
      return originalReconcile(allocations);
    };
    const originalSettleMonth = core.households.settleMonth.bind(
      core.households,
    );
    core.households.settleMonth = (input) => {
      counts.settleMonth++;
      sortInputs.settleMonth = Math.max(sortInputs.settleMonth, cohortsNow());
      return originalSettleMonth(input);
    };
    const originalLifeCycleMonth = core.households.lifeCycleMonth.bind(
      core.households,
    );
    core.households.lifeCycleMonth = (tick, room, opportunity) => {
      counts.lifeCycleMonth++;
      sortInputs.lifeCycleMonth = Math.max(
        sortInputs.lifeCycleMonth,
        cohortsNow(),
      );
      const changes = originalLifeCycleMonth(tick, room, opportunity);
      if (changes.length > 0) counts.lifeCycleWithChanges++;
      return changes;
    };
    const originalPeople = core.households.people.bind(core.households);
    core.households.people = () => {
      counts.people++;
      sortInputs.people = Math.max(sortInputs.people, cohortsNow());
      return originalPeople();
    };
    const originalSummary = core.households.summary.bind(core.households);
    core.households.summary = (employmentRate, carOwnership) => {
      counts.summary++;
      sortInputs.summary = Math.max(sortInputs.summary, cohortsNow());
      return originalSummary(employmentRate, carOwnership);
    };

    const started = performance.now();
    core.step(1000);
    const elapsedMs = performance.now() - started;
    const tickCounts = { ...counts };

    const allocations = core.housingRelocation.allocationsView();
    const placementKeys = new Set(
      allocations.map(
        (item) => `${item.buildingId}|${item.band}|${item.tenure}`,
      ),
    ).size;
    const buildings = new Set(allocations.map((item) => item.buildingId)).size;
    const cohorts = cohortsNow();

    // Exact deterministic counts for this seed and window: one registry
    // reconcile per tick, monthly settle/life-cycle passes every 50 ticks, and
    // no summary call from the tick loop itself. The households-match-housing
    // invariant counts no people() pass: it validates from a registry snapshot.
    assert.deepEqual(tickCounts, {
      reconcile: 1000,
      identitySkip: 979,
      effective: 21,
      settleMonth: 20,
      lifeCycleMonth: 20,
      lifeCycleWithChanges: 0,
      people: 0,
      summary: 0,
    });
    assert.equal(
      tickCounts.identitySkip + tickCounts.effective,
      tickCounts.reconcile,
    );
    assert.ok(
      tickCounts.effective <= 1000,
      "effective reconciles cannot exceed ticks plus life-cycle write-backs",
    );

    // Cohort ceiling: at most one cohort per household type per placement
    // key (7 types), i.e. at most 42 cohorts per placed building.
    assert.equal(placementKeys, 6);
    assert.equal(buildings, 1);
    assert.equal(cohorts, 42);
    assert.ok(
      cohorts <= 7 * placementKeys,
      `cohorts (${cohorts}) exceed 7 per placement key (${placementKeys})`,
    );
    assert.ok(
      cohorts <= 42 * buildings,
      `cohorts (${cohorts}) exceed 42 per building (${buildings})`,
    );

    // Sort inputs: no pass ever sorts more cohort keys than the cohort
    // ceiling, and no reconcile sorts more placement keys than were placed.
    for (const [name, size] of Object.entries(sortInputs)) {
      assert.ok(
        size <= 7 * placementKeys,
        `${name} sort input (${size}) exceeds the cohort ceiling`,
      );
    }
    assert.equal(sortInputs.reconcileCohorts, 42);
    assert.equal(sortInputs.settleMonth, 42);
    assert.equal(sortInputs.lifeCycleMonth, 42);
    assert.equal(
      sortInputs.people,
      0,
      "people() no longer runs in the tick loop; the invariant validates from a snapshot",
    );
    assert.ok(
      sortInputs.reconcilePlacements <= placementKeys,
      "reconcile placement sort input exceeds placed keys",
    );

    // Summary never runs inside the tick loop; one explicit call sorts the
    // cohorts live at that moment.
    core.peopleSummary();
    assert.equal(counts.summary, 1);
    assert.equal(sortInputs.summary, cohorts);

    console.log(
      "# PHASE8_HOUSEHOLD_BUDGET",
      JSON.stringify({
        seed: 77,
        ticks: 1000,
        placementKeys,
        buildings,
        cohorts,
        counts: tickCounts,
        sortInputs,
        elapsedMs: Number(elapsedMs.toFixed(2)),
      }),
    );
  });
}

// ---- Personhood P1 (spec 2026-12-15-personhood-design §3/§6.2, plan Task 1):
// characterization pins for today's derived people numbers on the seed-77
// fixture. Recharacterized after the lifecycle change prevents same-month
// cascades: fewer newly-of-age singles retire, shifting senior to adult weight
// without changing population or child/youth counts. P1 must preserve people == housed as exact
// integer equality and keep every byAge total within the §6.2 bound.
{
  test("Personhood P1 characterization: seed-77 derived people numbers at tick 1,000", () => {
    const core = buildBoundaryConnectedMixedUseCity();
    core.step(1000);
    assert.equal(core.clock.tick, 1000);
    assert.equal(core.population.population, 18);
    assert.equal(core.households.snapshot().cohorts.length, 42);
    const housed = core.housingRelocation
      .allocationsView()
      .reduce((sum, item) => sum + item.residents, 0);
    assert.ok(
      Math.abs(housed - 18) < 1e-6,
      "housed residents equal the population (nothing unplaced)",
    );
    const near = (actual: number, expected: number, label: string) =>
      assert.ok(
        Math.abs(actual - expected) < 1e-9,
        `${label}: ${actual} != ${expected}`,
      );
    const summary = core.peopleSummary();
    near(summary.people, 18, "people");
    near(summary.households, 8.643230889849425, "households");
    near(summary.byAge.child, 5.183007473557082, "byAge.child");
    near(summary.byAge.youth, 1.0748430810214193, "byAge.youth");
    near(summary.byAge.adult, 8.843852845797693, "byAge.adult");
    near(summary.byAge.senior, 2.898296599623806, "byAge.senior");
    near(summary.byStatus.student, 5.559202551914579, "byStatus.student");
    near(summary.byStatus.employed, 4.771250424230808, "byStatus.employed");
    near(summary.byStatus.unemployed, 4.771250424230808, "byStatus.unemployed");
    near(summary.byStatus.retired, 2.898296599623806, "byStatus.retired");
    near(summary.laborForce, 9.542500848461616, "laborForce");
    near(summary.byEducation.basic, 3.997600716579709, "byEducation.basic");
    near(
      summary.byEducation.secondary,
      5.542447003920852,
      "byEducation.secondary",
    );
    near(
      summary.byEducation.tertiary,
      3.2769448059423567,
      "byEducation.tertiary",
    );
    near(summary.vehicles, 9.363245972301133, "vehicles");
    assert.equal(
      core.employmentRate(),
      0.5,
      "fixture employment rate at tick 1,000",
    );
  });
}

import { PERSONHOOD_RULES } from "../src/data/economy.ts";
import {
  displayNameFor,
  personHashInt,
  personHashU01,
} from "../src/simulation/population/PopulationSystem.ts";
{
  test("Personhood P1 hash draws are deterministic, in range, decorrelated by salt, and name-stable", () => {
    const seed = 77;
    for (let seq = 1; seq <= 1000; seq++) {
      const u = personHashU01(seed, seq, PERSONHOOD_RULES.hashSalt.status);
      assert.ok(u >= 0 && u < 1, `u01 in range at seq ${seq}`);
      assert.equal(
        personHashU01(seed, seq, PERSONHOOD_RULES.hashSalt.status),
        u,
        "same inputs, same draw",
      );
      const whole = personHashInt(
        seed,
        seq,
        PERSONHOOD_RULES.hashSalt.birth,
        7,
      );
      assert.ok(
        Number.isInteger(whole) && whole >= 0 && whole < 7,
        `int in range at seq ${seq}`,
      );
    }
    const salts = Object.values(PERSONHOOD_RULES.hashSalt);
    for (let a = 0; a < salts.length; a++) {
      for (let b = a + 1; b < salts.length; b++) {
        let differs = false;
        for (let seq = 1; seq <= 100 && !differs; seq++) {
          differs =
            personHashU01(seed, seq, salts[a]!) !==
            personHashU01(seed, seq, salts[b]!);
        }
        assert.ok(differs, `salts ${a} and ${b} decorrelate over seqs 1..100`);
      }
    }
    assert.equal(PERSONHOOD_RULES.ticksPerYear, 600);
    assert.equal(PERSONHOOD_RULES.seniorAgeCapYears, 94);
    assert.equal(PERSONHOOD_RULES.namePools.first.length, 16);
    assert.equal(PERSONHOOD_RULES.namePools.last.length, 16);
    for (let seq = 1; seq <= 200; seq++) {
      const name = displayNameFor(seed, seq);
      assert.equal(
        displayNameFor(seed, seq),
        name,
        "same seq renders the same name",
      );
      const [first, last] = name.split(" ");
      assert.ok(
        (PERSONHOOD_RULES.namePools.first as readonly string[]).includes(
          first!,
        ),
        `first name ${first} from the pool`,
      );
      assert.ok(
        (PERSONHOOD_RULES.namePools.last as readonly string[]).includes(last!),
        `last name ${last} from the pool`,
      );
    }
    assert.throws(
      () => personHashU01(seed, 0, 1),
      /sequence/,
      "seq 0 is not a person",
    );
    assert.throws(
      () => personHashInt(seed, 1, 1, 0),
      /bound/,
      "zero bound throws rather than clamping",
    );
  });
}

import {
  HouseholdRegistry,
  ageGroupOf,
  ageYearsOf,
  apportionBuckets,
  householdSize,
  materialisePersons,
  planPersons,
  validatePersonReadModel,
  type PersonView,
} from "../src/simulation/population/PopulationSystem.ts";
import {
  AGE_GROUPS,
  HOUSEHOLD_RULES,
  HOUSEHOLD_TYPES,
  type AgeGroup,
  type HouseholdType,
} from "../src/data/economy.ts";
{
  const personAllocation = (
    buildingId: string,
    residents: number,
    band: "lower" | "middle" | "upper" = "middle",
    tenure: "renter" | "owner" = "renter",
  ) => ({ buildingId, band, tenure, residents });
  const byHousehold = (persons: readonly PersonView[]) => {
    const groups = new Map<string, PersonView[]>();
    for (const person of persons)
      groups.set(person.householdId, [
        ...(groups.get(person.householdId) ?? []),
        person,
      ]);
    return groups;
  };
  // Independent re-derivation of a derived household's actual type from its members'
  // age groups (spec §5.3 step 2), for test-side checking only.
  const actualTypeOf = (members: readonly PersonView[]): HouseholdType => {
    const count = (age: AgeGroup) =>
      members.filter((p) => p.ageGroup === age).length;
    const [child, youth, adult, senior] = [
      count("child"),
      count("youth"),
      count("adult"),
      count("senior"),
    ];
    if (youth === 1 && members.length === 1) return "young_single";
    if (senior === 2 && members.length === 2) return "senior_couple";
    if (senior === 1 && members.length === 1) return "senior_single";
    if (adult === 2 && child === 0) return "couple";
    if (adult === 2) return "family";
    if (adult === 1 && child > 0) return "single_parent";
    if (adult === 1 && members.length === 1) return "single";
    return "single_parent";
  };

  test("Personhood P1 apportionBuckets conserves exactly, stays within 1 per bucket, and breaks ties by key", () => {
    const tied = apportionBuckets(
      [
        { key: "b|lower|renter", residents: 2.5 },
        { key: "a|lower|renter", residents: 2.5 },
      ],
      5,
    );
    assert.equal(
      [...tied.values()].reduce((s, v) => s + v, 0),
      5,
      "sum exact",
    );
    assert.equal(
      tied.get("a|lower|renter"),
      3,
      "the .5/.5 tie goes to the ordinal-first key",
    );
    assert.equal(tied.get("b|lower|renter"), 2);
    const spread = apportionBuckets(
      [
        { key: "x", residents: 10.4 },
        { key: "y", residents: 0.4 },
        { key: "z", residents: 6.2 },
      ],
      17,
    );
    assert.equal(
      [...spread.values()].reduce((s, v) => s + v, 0),
      17,
    );
    for (const [key, residents] of [
      ["x", 10.4],
      ["y", 0.4],
      ["z", 6.2],
    ] as const) {
      assert.ok(
        Math.abs(spread.get(key)! - residents) <= 1,
        `${key} within 1 of its float`,
      );
    }
    assert.deepEqual(
      [
        ...apportionBuckets(
          [
            { key: "x", residents: 0 },
            { key: "y", residents: 0 },
          ],
          0,
        ).entries(),
      ],
      [
        ["x", 0],
        ["y", 0],
      ],
      "zero population apportions zero",
    );
    assert.equal(apportionBuckets([], 0).size, 0);
    assert.throws(
      () => apportionBuckets([{ key: "x", residents: -1 }], 0),
      /residents/,
    );
    assert.throws(
      () => apportionBuckets([{ key: "x", residents: 1 }], -1),
      /total/,
    );
  });

  const handBuilt = () => {
    const allocations = [
      personAllocation("b1", 10),
      personAllocation("b2", 4, "lower", "owner"),
    ];
    const registry = new HouseholdRegistry();
    registry.reconcile(allocations);
    const unplaced = [
      {
        band: "lower" as const,
        tenurePreference: "renter" as const,
        residents: 3,
        displaced: false,
      },
    ];
    return {
      cohorts: registry.snapshot().cohorts,
      allocations,
      unplaced,
      population: 17,
      rootSeed: 77,
      tick: 1000,
      employmentRate: 0.5,
    };
  };

  test("Personhood P1 materialisation conserves population exactly, forms unplaced persons, and is order-independent", () => {
    const input = handBuilt();
    const model = materialisePersons(input);
    assert.equal(
      model.persons.length,
      17,
      "citywide count equals population exactly",
    );
    assert.deepEqual(
      model.persons.map((p) => p.seq),
      Array.from({ length: 17 }, (_, i) => i + 1),
      "seqs dense in canonical order",
    );
    assert.ok(
      model.persons.every((p) => p.id === `person:${p.seq}`),
      "ids are person:<seq>",
    );
    const households = byHousehold(model.persons);
    const householdSeqs = [...households.keys()]
      .map((id) => Number(id.slice("household:".length)))
      .sort((a, b) => a - b);
    assert.deepEqual(
      householdSeqs,
      householdSeqs.map((_, i) => i + 1),
      "household ids dense household:<seq>",
    );
    const targets = apportionBuckets(
      [
        { key: "b1|middle|renter", residents: 10 },
        { key: "b2|lower|owner", residents: 4 },
        { key: "unplaced|lower|renter|0|", residents: 3 },
      ],
      17,
    );
    for (const [buildingId, key] of [
      ["b1", "b1|middle|renter"],
      ["b2", "b2|lower|owner"],
    ] as const) {
      assert.equal(
        model.persons.filter((p) => p.homeBuildingId === buildingId).length,
        targets.get(key),
        `${buildingId} count equals its apportioned target`,
      );
    }
    const unplacedPersons = model.persons.filter(
      (p) => p.homeBuildingId === null,
    );
    assert.equal(
      unplacedPersons.length,
      targets.get("unplaced|lower|renter|0|"),
      "unplaced residents get full persons with null home",
    );
    assert.equal(model.diagnostics.personsMaterialised, 17);
    // By-age totals within the §6.2 bound (one per cohort) of the float summary.
    const expectedByAge = Object.fromEntries(
      AGE_GROUPS.map((age) => [age, 0]),
    ) as Record<AgeGroup, number>;
    for (const cohort of input.cohorts)
      for (const age of AGE_GROUPS)
        expectedByAge[age] +=
          cohort.households * HOUSEHOLD_RULES.members[cohort.type][age];
    for (const age of AGE_GROUPS) {
      const derived = model.persons.filter((p) => p.ageGroup === age).length;
      assert.ok(
        Math.abs(derived - expectedByAge[age]) <=
          input.cohorts.length + unplacedPersons.length,
        `${age} derived ${derived} vs float ${expectedByAge[age]} within cohort bound`,
      );
    }
    // Household grouping invariants (§5.3 + review): children only with an adult,
    // seniors only in all-senior households, reported type is the actual composition.
    for (const [householdId, members] of households) {
      const ages = members.map((p) => p.ageGroup);
      if (ages.includes("child"))
        assert.ok(
          ages.includes("adult"),
          `${householdId} has a child with no adult`,
        );
      if (ages.includes("senior"))
        assert.ok(
          members.every((p) => p.ageGroup === "senior"),
          `${householdId} mixes seniors with others`,
        );
      assert.equal(
        members[0]!.householdType,
        actualTypeOf(members),
        `${householdId} reported type matches its composition`,
      );
      assert.ok(
        members.every((p) => p.householdType === members[0]!.householdType),
      );
    }
    const shuffled = materialisePersons({
      ...input,
      cohorts: [...input.cohorts].reverse(),
      allocations: [...input.allocations].reverse(),
      unplaced: [...input.unplaced].reverse(),
    });
    assert.deepEqual(
      shuffled.persons,
      model.persons,
      "input order does not change the materialisation",
    );
    assert.doesNotThrow(
      () =>
        validatePersonReadModel({
          persons: model.persons,
          cohorts: input.cohorts,
          allocations: input.allocations,
          unplaced: input.unplaced,
          population: input.population,
          tick: input.tick,
        }),
      "genuine read model validates",
    );
  });

  test("Personhood P1 household count per cohort stays within 1 of the fractional weight", () => {
    const input = handBuilt();
    const plan = planPersons(
      input.cohorts,
      input.allocations,
      input.unplaced,
      input.population,
    );
    for (const bucket of plan.buckets) {
      for (const cohort of bucket.cohorts) {
        assert.ok(
          Math.abs(cohort.households.length - cohort.weight) <= 1 + 1e-9,
          `${bucket.key} ${cohort.sourceType}: ${cohort.households.length} derived vs weight ${cohort.weight}`,
        );
      }
    }
  });

  test("Personhood P1 household assembly sweep: children always have an adult, seniors stay senior-only, counts conserve", () => {
    for (const type of HOUSEHOLD_TYPES) {
      for (const weight of [0.05, 0.1, 0.25, 0.5, 0.75, 1, 1.5, 2.3, 4]) {
        const residents = weight * householdSize(type);
        const population = Math.round(residents);
        const model = materialisePersons({
          cohorts: [
            {
              buildingId: "b1",
              band: "middle",
              tenure: "renter",
              type,
              households: weight,
              savings: 0,
              debt: 0,
            },
          ],
          allocations: [personAllocation("b1", residents)],
          unplaced: [],
          population,
          rootSeed: 9,
          tick: 600,
          employmentRate: 0.5,
        });
        assert.equal(
          model.persons.length,
          population,
          `${type} w=${weight} conserves`,
        );
        for (const [householdId, members] of byHousehold(model.persons)) {
          const ages = members.map((p) => p.ageGroup);
          if (ages.includes("child"))
            assert.ok(
              ages.includes("adult"),
              `${type} w=${weight} ${householdId} child without adult`,
            );
          if (ages.includes("senior"))
            assert.ok(
              members.every((p) => p.ageGroup === "senior"),
              `${type} w=${weight} ${householdId} senior mixed`,
            );
          assert.equal(
            members[0]!.householdType,
            actualTypeOf(members),
            `${type} w=${weight} ${householdId} type`,
          );
        }
      }
    }
  });

  test("Personhood P1 attributes: age group derives from birthTick, ranges hold, status follows the rate rule", () => {
    const input = handBuilt();
    const model = materialisePersons(input);
    for (const person of model.persons) {
      assert.equal(
        person.ageGroup,
        ageGroupOf(person.birthTick, input.tick),
        `${person.id} ageGroup consistent with birthTick`,
      );
      const years = ageYearsOf(person.birthTick, input.tick);
      assert.ok(Number.isInteger(person.birthTick));
      if (person.ageGroup === "child")
        assert.ok(
          years >= 0 && years <= 17,
          `${person.id} child years ${years}`,
        );
      if (person.ageGroup === "youth") assert.ok(years >= 18 && years <= 24);
      if (person.ageGroup === "adult") assert.ok(years >= 25 && years <= 64);
      if (person.ageGroup === "senior")
        assert.ok(
          years >= 65 && years <= 94,
          `${person.id} senior years ${years} within cap`,
        );
      assert.ok(person.displayName.length > 0);
    }
    const atFull = materialisePersons({ ...input, employmentRate: 1 });
    const atZero = materialisePersons({ ...input, employmentRate: 0 });
    for (const person of atFull.persons) {
      if (person.ageGroup === "child") assert.equal(person.status, "student");
      if (person.ageGroup === "senior") assert.equal(person.status, "retired");
      if (person.status === "employed" || person.status === "unemployed")
        assert.ok(person.ageGroup === "adult" || person.ageGroup === "youth");
    }
    assert.ok(
      atFull.persons.every((p) => p.status !== "unemployed"),
      "rate 1 employs the whole labour pool",
    );
    assert.ok(
      atZero.persons.every((p) => p.status !== "employed"),
      "rate 0 employs nobody",
    );
    assert.deepEqual(
      atFull.persons.map((p) => p.seq),
      model.persons.map((p) => p.seq),
      "rate changes never renumber people",
    );
    assert.ok(
      model.persons.every(
        (p, i) =>
          p.birthTick === atFull.persons[i]!.birthTick &&
          p.education === atFull.persons[i]!.education,
      ),
      "rate changes no identity or education",
    );
  });

  test("Personhood P1 validator rejects dropped, duplicated, mis-homed and household-broken persons", () => {
    const input = handBuilt();
    const genuine = materialisePersons(input).persons;
    const check = (persons: readonly PersonView[]) =>
      validatePersonReadModel({
        persons,
        cohorts: input.cohorts,
        allocations: input.allocations,
        unplaced: input.unplaced,
        population: input.population,
        tick: input.tick,
      });
    assert.throws(
      () => check(genuine.slice(1)),
      /sequence|population|count/,
      "dropping a person breaks density/conservation",
    );
    const duplicated = genuine.map((p, i) =>
      i === 1 ? { ...genuine[0]! } : p,
    );
    assert.throws(
      () => check(duplicated),
      /duplicate|sequence/,
      "a duplicated seq is rejected",
    );
    const misHomed = genuine.map((p, i) =>
      i === 0 ? { ...p, homeBuildingId: "building:missing" } : p,
    );
    assert.throws(
      () => check(misHomed),
      /home|building|bucket/,
      "an unknown home building is rejected",
    );
    const otherIndex = genuine.findIndex(
      (p) => p.householdId !== genuine[0]!.householdId,
    );
    assert.ok(otherIndex > 0, "fixture has at least two households to break");
    const broken = genuine.map((p, i) =>
      i === otherIndex ? { ...p, householdId: genuine[0]!.householdId } : p,
    );
    assert.throws(
      () => check(broken),
      /household/,
      "moving a member into another household is rejected",
    );
    const aged = genuine.map((p, i) =>
      i === 0
        ? {
            ...p,
            ageGroup:
              p.ageGroup === "adult" ? ("senior" as const) : ("adult" as const),
          }
        : p,
    );
    assert.throws(
      () => check(aged),
      /age/,
      "an age group inconsistent with birthTick is rejected",
    );
  });
}

import { materialisePersonBucket } from "../src/simulation/population/PopulationSystem.ts";
{
  // Plan Task 7 / spec §9(a): synthetic 100k-resident input (5,000 buildings × 20
  // residents, 4 cohorts per building = 20,000 cohorts) built directly, never played.
  // Work counts are plan diagnostics: one grouping pass over cohorts (never
  // buildings × cohorts) and sort comparisons, not wall-clock assertions.
  test("Personhood P1 budget: 100k synthetic residents plan in one cohort pass and materialise lazily per building", () => {
    const buildings = 5000;
    const allocations = Array.from({ length: buildings }, (_, i) => ({
      buildingId: `building:${i}`,
      band: (["lower", "middle", "upper"] as const)[i % 3]!,
      tenure: (i % 2 === 0 ? "renter" : "owner") as "renter" | "owner",
      residents: 20,
    }));
    const cohorts = allocations.flatMap((allocation) => [
      {
        buildingId: allocation.buildingId,
        band: allocation.band,
        tenure: allocation.tenure,
        type: "single" as const,
        households: 5,
        savings: 0,
        debt: 0,
      },
      {
        buildingId: allocation.buildingId,
        band: allocation.band,
        tenure: allocation.tenure,
        type: "couple" as const,
        households: 2.5,
        savings: 0,
        debt: 0,
      },
      {
        buildingId: allocation.buildingId,
        band: allocation.band,
        tenure: allocation.tenure,
        type: "family" as const,
        households: 1.25,
        savings: 0,
        debt: 0,
      },
      {
        buildingId: allocation.buildingId,
        band: allocation.band,
        tenure: allocation.tenure,
        type: "senior_single" as const,
        households: 5,
        savings: 0,
        debt: 0,
      },
    ]);
    const input = {
      cohorts,
      allocations,
      unplaced: [],
      population: 100_000,
      rootSeed: 77,
      tick: 1000,
      employmentRate: 0.5,
    };
    const started = performance.now();
    const plan = planPersons(cohorts, allocations, [], 100_000);
    const firstBucket = plan.buckets[0]!;
    const window = materialisePersonBucket(plan, firstBucket.key, {
      rootSeed: 77,
      tick: 1000,
      employmentRate: 0.5,
    });
    const elapsedMs = performance.now() - started;
    assert.equal(
      plan.diagnostics.cohortVisits,
      20_000,
      "cohorts grouped in one pass, never buildings × cohorts",
    );
    assert.ok(
      plan.diagnostics.sortComparisons < 1_000_000,
      `sort comparisons ${plan.diagnostics.sortComparisons} stay O(n log n)`,
    );
    assert.equal(plan.buckets.length, buildings);
    assert.equal(
      window.length,
      firstBucket.integerPeople,
      "lazy window visits exactly its bucket people",
    );
    assert.equal(
      window.length,
      20,
      "integer buckets apportion exactly 20 each",
    );
    assert.deepEqual(
      materialisePersonBucket(plan, firstBucket.key, {
        rootSeed: 77,
        tick: 1000,
        employmentRate: 0.5,
      }),
      window,
      "repeat bucket materialisation is identical",
    );
    const citywide = materialisePersons(input);
    assert.equal(
      citywide.persons.length,
      100_000,
      "citywide materialisation is exactly the population",
    );
    assert.equal(citywide.diagnostics.personsMaterialised, 100_000);
    assert.deepEqual(
      citywide.persons.filter(
        (person) => person.homeBuildingId === firstBucket.buildingId,
      ),
      window,
      "lazy window equals the citywide slice at 100k scale",
    );
    console.log(
      "# PERSONHOOD_P1_BUDGET",
      JSON.stringify({
        buildings,
        cohorts: cohorts.length,
        population: 100_000,
        cohortVisits: plan.diagnostics.cohortVisits,
        sortComparisons: plan.diagnostics.sortComparisons,
        bucketPeople: window.length,
        elapsedMs: Number(elapsedMs.toFixed(2)),
      }),
    );
  });
}

test("ECO-03 a delayed establishment starts with no charges for cycles it did not operate", () => {
  const core = new SimulationCore({
    terrain: flat(12, 8),
    seed: 77,
    startingFunds: 100_000,
  });
  core.buildRoad(
    Array.from({ length: 12 }, (_, x) => ({ x, y: 4 })),
    "collector",
  );
  core.transportationGraph.rebuildIfNeeded(core.roads);
  const scheduler = core.economyDomain;
  const building: Building = {
    id: "building:tenant",
    lotId: "tenant",
    x: 4,
    y: 3,
    zone: "industrial",
    definitionId: "industrial_workshop",
    status: "occupied",
    constructionStartedTick: 0,
    completionTick: 0,
  };
  const step = (tick: number, supportive: boolean) =>
    scheduler.tick({
      tick,
      buildings: [building],
      population: supportive ? 100 : 0,
      graph: core.transportationGraph,
      pathfinding: core.pathfinding,
      roadTravelTime: () => 1,
      width: 12,
      height: 8,
      taxRate: supportive ? 0.08 : 0.25,
      utilityRatio: supportive ? 1 : 0,
      personAccessibility: supportive ? 1 : 0,
      localDemand: supportive ? 1 : 0,
      serviceRatio: 1,
    });
  const cycle = ECONOMY_CADENCE.lifecycle;
  step(cycle, false);
  const applicant = scheduler.getFirmAtBuilding(building.id);
  assert.ok(applicant);
  assert.equal(applicant.status, "forming");
  assert.equal(core.firmAccounts.view(applicant), undefined);
  step(cycle * 2, true);
  const opened = scheduler.getFirmAtBuilding(building.id);
  assert.ok(opened);
  assert.equal(opened.id, applicant.id);
  assert.equal(opened.status, "operating");
  assert.equal(scheduler.snapshot(cycle * 2).businessFormations, 1);
  const openingAccount = core.firmAccounts.view(opened);
  assert.ok(openingAccount);
  assert.equal(
    openingAccount.cycles,
    0,
    "no business bill may post before the first operating cycle",
  );
  assert.equal(openingAccount.debt, 0);
  assert.equal(openingAccount.cash, 0);
  step(cycle * 3, true);
  assert.equal(
    core.firmAccounts.view(opened)?.cycles,
    1,
    "normal billing resumes on the first settlement after opening",
  );
  assert.equal(core.firmAccounts.ledgerTotalCents(), 0);
});

test("ECO-03 insolvent tenant releases jobs, keeps the premises eligible to re-let after a hold, and replays through save", () => {
  const core = buildBoundaryConnectedMixedUseCity();
  core.step(1200);
  const tenant = core.economyDomain.firms
    .list()
    .find(
      (f) =>
        (f.status === "operating" || f.status === "distressed") &&
        f.filledJobs > 0,
    );
  assert.ok(tenant, "fixture has an operating employer with real filled jobs");
  const building = core.buildings.getById(tenant.buildingId);
  assert.ok(building);
  const pre = core.economyDomain.snapshotState();
  const failure: FirmCycleFinancials = {
    revenue: 0,
    inputCost: 80_000,
    wageCost: 0,
    utilityCost: 0,
    taxCost: 0,
    logisticsCost: 0,
    shortagePenalty: 0,
    operatingMargin: -80_000,
  };
  core.economyDomain.restoreState({
    ...pre,
    financials: pre.financials.map((row) =>
      row.firmId === tenant.id ? { firmId: tenant.id, values: failure } : row,
    ),
  });
  core.step(50);
  const closeTick = core.clock.tick;
  const closed = core.economyDomain.firms.get(tenant.id);
  assert.ok(closed);
  assert.equal(closed.status, "closed");
  assert.equal(closed.closureTick, closeTick);
  assert.equal(
    closed.filledJobs,
    0,
    "terminal records cannot claim active staff",
  );
  assert.equal(
    closed.vacancies,
    0,
    "terminal records cannot offer active jobs",
  );
  assert.match(closed.distressReason ?? "", /^insolvent:/);
  assert.equal(core.firmAccounts.view(closed), undefined);
  assert.equal(core.firmAccounts.ledgerTotalCents(), 0);
  assert.ok(core.firmAccounts.ledger().writtenOff > 0);
  assert.equal(
    core.buildings.getById(building.id)?.status,
    "occupied",
    "physical building remains intact",
  );
  assert.equal(core.economyDomain.getFirmAtBuilding(building.id), undefined);
  const summary = core.economyDomain.snapshot(closeTick);
  assert.ok(summary.businessTurnover);
  assert.ok(summary.businessTurnover.heldPremises > 0);
  assert.equal(summary.businessTurnover.nextApplicationTick, closeTick + 500);
  const panel = new EconomyPanel().render(
    summary,
    core.firmAccounts,
    null,
    core.economyDomain.firms.list(),
  );
  assert.ok(panel.includes("Business entry holds"));
  assert.ok(panel.includes("earliest new application"));
  assert.ok(panel.includes("Credit limit exceeded"));
  assert.ok(panel.includes(String(closeTick + 500)));

  assert.ok(
    core.economyDomain.freightDemand
      .listOrders()
      .every(
        (order) =>
          (order.destinationId !== tenant.id &&
            order.originFirmId !== tenant.id) ||
          order.status === "cancelled" ||
          order.status === "delivered",
      ),
  );
  assert.ok(
    core.economyDomain.freightVehicles
      .listVehicles()
      .every(
        (vehicle) =>
          vehicle.shipment.originId !== tenant.id &&
          vehicle.shipment.destinationId !== tenant.id,
      ),
  );
  assert.ok(
    core.economyDomain.inventories
      .snapshotState()
      .records.every((row) => row.firmId !== tenant.id),
  );
  const state = serializeCore(core);
  const restored = hydrateCore(structuredClone(state));
  assert.deepEqual(serializeCore(restored), state);
  assert.deepEqual(
    restored.economyDomain.snapshot(closeTick).businessTurnover,
    summary.businessTurnover,
  );

  const demolished = hydrateCore(structuredClone(state));
  assert.ok(demolished.bulldozeAt(building.x, building.y).ok);
  assert.equal(
    demolished.economyDomain.snapshot(closeTick).businessTurnover?.heldPremises,
    summary.businessTurnover.heldPremises - 1,
  );
  assert.equal(
    demolished.economyDomain.snapshot(closeTick).businessClosures,
    summary.businessClosures,
  );
  for (const instance of [core, restored]) {
    instance.step(499);
    assert.equal(
      instance.economyDomain.getFirmAtBuilding(building.id),
      undefined,
    );
    assert.ok(
      instance.economyDomain.snapshot(instance.clock.tick).businessTurnover
        ?.heldPremises,
    );
    instance.step(1);
    const successor = instance.economyDomain.getFirmAtBuilding(building.id);
    assert.ok(
      successor,
      "a new application reaches the normal formation gate on the exact end boundary",
    );
    assert.notEqual(successor.id, tenant.id);
    assert.equal(successor.formationTick, closeTick + 500);
    assert.equal(instance.firmAccounts.ledgerTotalCents(), 0);
    assert.deepEqual(instance.economyDomain.firms.get(tenant.id), closed);
  }
  assert.deepEqual(serializeCore(restored), serializeCore(core));
});

test("ECO-03 economy invariant rejects jobs on a freshly closed establishment and preserves historical records", () => {
  const prior: Firm = {
    id: "firm:archived",
    buildingId: "building:archived",
    archetype: "light_manufacturing",
    zone: "industrial",
    status: "closed",
    jobCapacity: 14,
    filledJobs: 1,
    vacancies: 2,
    productivity: 1,
    cashHealth: 0,
    consecutiveLossCycles: 4,
    consecutiveRecoveryCycles: 0,
    formationTick: 250,
    closureTick: 1250,
    lastOperatingMargin: -100,
    distressReason: "sustained negative operating health",
  };
  const input = {
    tick: 1250,
    firms: [prior],
    accounts: new FirmAccountsSystem().snapshot(),
    labor: null,
  };
  assert.throws(
    () => validateEconomyAccounts(input),
    /newly closed firm .* retains jobs or vacancies/,
  );
  assert.doesNotThrow(() =>
    validateEconomyAccounts({
      ...input,
      firms: [{ ...prior, filledJobs: 0, vacancies: 0 }],
    }),
  );
  assert.doesNotThrow(() => validateEconomyAccounts({ ...input, tick: 1500 }));
});

test("ECO-03 economic exit returns in-flight stock to a surviving local supplier without posting a sale", () => {
  const core = new SimulationCore({
    terrain: flat(12, 8),
    seed: 77,
    startingFunds: 100_000,
  });
  core.buildRoad(
    Array.from({ length: 12 }, (_, x) => ({ x, y: 4 })),
    "collector",
  );
  const graph = core.transportationGraph;
  graph.rebuildIfNeeded(core.roads);
  const sourceNode = graph.findNodeAt(2, 4);
  const destinationNode = graph.findNodeAt(10, 4);
  assert.ok(sourceNode && destinationNode);
  const route = core.pathfinding.findRoute(
    graph,
    sourceNode.id,
    destinationNode.id,
    { costKey: "freight-test" },
  );
  assert.ok(route && route.edgeIds.length >= 2);
  const scheduler = core.economyDomain;
  const site: Building = {
    id: "building:source",
    lotId: "source",
    x: 2,
    y: 3,
    zone: "commercial",
    definitionId: "commercial_shop",
    status: "occupied",
    constructionStartedTick: 0,
    completionTick: 0,
  };
  const buyerSite: Building = {
    ...site,
    id: "building:buyer",
    lotId: "buyer",
    x: 10,
  };
  const seller: Firm = {
    id: "firm:1",
    buildingId: site.id,
    zone: "commercial",
    archetype: "wholesale_logistics",
    status: "operating",
    jobCapacity: 8,
    filledJobs: 2,
    vacancies: 6,
    productivity: 1,
    cashHealth: 0.6,
    consecutiveLossCycles: 0,
    consecutiveRecoveryCycles: 0,
    formationTick: 0,
    lastOperatingMargin: 0,
  };
  const buyer: Firm = {
    ...seller,
    id: "firm:2",
    buildingId: buyerSite.id,
    archetype: "retail_local",
  };
  scheduler.firms.restoreState({ firms: [seller, buyer], nextId: 3 });
  scheduler.inventories.syncFirm(seller);
  scheduler.inventories.syncFirm(buyer);
  scheduler.inventories.seed(seller.id, "consumer_goods", 21);
  const order = scheduler.freightDemand.createReplenishmentOrders(
    [buyer],
    scheduler.inventories,
    100,
  )[0];
  assert.ok(order);
  const shipmentId = "shipment:1";
  scheduler.inventories.dispatchCargo(
    seller.id,
    order.commodity,
    order.quantity,
    shipmentId,
  );
  scheduler.freightVehicles.dispatch(
    {
      id: shipmentId,
      orderId: order.id,
      commodity: order.commodity,
      quantity: order.quantity,
      vehicleWeight: 2,
      originKind: "firm",
      originId: seller.id,
      originNodeId: sourceNode.id,
      destinationKind: "firm",
      destinationId: buyer.id,
      destinationNodeId: destinationNode.id,
      createdTick: 100,
      generalizedCost: route.totalCost,
    },
    route,
    100,
  );
  scheduler.freightDemand.markDispatched(order.id, shipmentId);
  assert.equal(
    scheduler.inventories.get(seller.id, "consumer_goods").onHand,
    1,
  );
  core.firmAccounts.open(seller);
  core.firmAccounts.open(buyer);
  const state = scheduler.snapshotState();
  scheduler.restoreState({
    ...state,
    nextShipmentId: 2,
    financials: [
      {
        firmId: buyer.id,
        values: {
          revenue: 0,
          inputCost: 8_000,
          wageCost: 0,
          utilityCost: 0,
          taxCost: 0,
          logisticsCost: 0,
          shortagePenalty: 0,
          operatingMargin: -8_000,
        },
      },
    ],
  });
  scheduler.tick({
    tick: ECONOMY_CADENCE.lifecycle,
    buildings: [site, buyerSite],
    population: 100,
    graph,
    pathfinding: core.pathfinding,
    roadTravelTime: () => 4,
    width: 12,
    height: 8,
    taxRate: 0.08,
    utilityRatio: 1,
    personAccessibility: 1,
    localDemand: 1,
    serviceRatio: 1,
  });
  assert.equal(scheduler.firms.get(buyer.id)?.status, "closed");
  assert.equal(scheduler.firms.get(seller.id)?.status, "operating");
  assert.equal(scheduler.freightDemand.getOrder(order.id)?.status, "cancelled");
  assert.equal(scheduler.freightVehicles.activeCount(), 0);
  assert.equal(scheduler.inventories.getCargo(shipmentId), undefined);
  assert.equal(
    scheduler.inventories.get(seller.id, "consumer_goods").onHand,
    order.quantity + (1 - 0.005),
    "all dispatched cargo returns; only the one unit left on the wholesale shelf can spoil",
  );
  assert.equal(core.firmAccounts.view(seller)?.cumulativeRevenue, 0);
  assert.equal(scheduler.getFirmFinancials(seller.id).revenue, 0);
  assert.equal(core.firmAccounts.ledgerTotalCents(), 0);
});

function cityBeforeFirstRetailStockCheck() {
  const core = new SimulationCore({
    terrain: flat(12, 8),
    seed: 77,
    startingFunds: 1_000_000,
  });
  assert.equal(
    core.buildRoad(
      Array.from({ length: 12 }, (_, x) => ({ x, y: 4 })),
      "collector",
    ).ok,
    true,
  );
  core.paintZone([{ x: 4, y: 3 }], "commercial");
  core.step(ECONOMY_CADENCE.production - 1);
  const lot = core.lots.list().find(({ x, y }) => x === 4 && y === 3);
  assert.ok(lot);
  const building: Building = {
    id: `building:${lot.id}`,
    lotId: lot.id,
    x: 4,
    y: 3,
    zone: "commercial",
    definitionId: "commercial_shop",
    status: "occupied",
    constructionStartedTick: 0,
    completionTick: 0,
  };
  core.buildings.restore([...core.buildings.list(), building]);
  const retailer: Firm = {
    id: "firm:1",
    buildingId: building.id,
    zone: "commercial",
    archetype: "retail_local",
    status: "operating",
    jobCapacity: 8,
    filledJobs: 0,
    vacancies: 8,
    productivity: 1,
    cashHealth: 0.7,
    consecutiveLossCycles: 0,
    consecutiveRecoveryCycles: 0,
    formationTick: 0,
    lastOperatingMargin: 0,
  };
  core.economyDomain.firms.restoreState({ firms: [retailer], nextId: 2 });
  core.economyDomain.inventories.syncFirm(retailer);
  core.economyDomain.inventories.seed(retailer.id, "consumer_goods", 20);
  core.firmAccounts.open(retailer);
  return { core, retailer };
}

test("ECO-03 applies one shelf loss on the stock-check boundary and replays exactly through save", () => {
  const { core, retailer } = cityBeforeFirstRetailStockCheck();
  const before = serializeCore(core);
  const loaded = hydrateCore(structuredClone(before));
  assert.deepEqual(serializeCore(loaded), before);
  for (const city of [core, loaded]) {
    const accountLedger = city.firmAccounts.ledger();
    city.step(1);
    const inventory = city.economyDomain.inventories;
    assert.equal(inventory.get(retailer.id, "consumer_goods").onHand, 19.8);
    assert.equal(city.economyDomain.snapshot(city.clock.tick).retailSales, 0);
    assert.deepEqual(city.firmAccounts.ledger(), accountLedger);
    city.step(1);
    assert.equal(inventory.get(retailer.id, "consumer_goods").onHand, 19.8);
  }
  assert.deepEqual(serializeCore(loaded), serializeCore(core));
});

test("ECO-03 a failed tick restores shelf stock and then replays the same loss exactly once", () => {
  const { core, retailer } = cityBeforeFirstRetailStockCheck();
  const before = serializeCore(core);
  const control = hydrateCore(structuredClone(before));
  const fault = new Error("late stock check fixture");
  let observedStock: number | undefined;
  core.kernel.invariants.register({
    id: "zz-spoilage-rollback-fixture",
    cadence: { every: 1 },
    check: () => {
      observedStock = core.economyDomain.inventories.get(
        retailer.id,
        "consumer_goods",
      ).onHand;
      throw fault;
    },
  });
  assert.throws(
    () => core.step(1),
    (error) => error instanceof Error && error.cause === fault,
  );
  assert.equal(
    observedStock,
    19.8,
    "loss was applied before the late invariant failure",
  );
  assert.deepEqual(serializeCore(core), before);
  assert.throws(() => core.step(1), /kernel is faulted/);
  const recovered = hydrateCore(serializeCore(core));
  recovered.step(1);
  control.step(1);
  assert.deepEqual(serializeCore(recovered), serializeCore(control));
});

test("ECO-03 applies loss only to exposed stock of active businesses, excluding reserved shipments", () => {
  const { core, retailer } = cityBeforeFirstRetailStockCheck();
  const wholesaler: Firm = {
    ...retailer,
    id: "firm:2",
    buildingId: "warehouse",
    archetype: "wholesale_logistics",
    status: "distressed",
  };
  const forming: Firm = {
    ...retailer,
    id: "firm:3",
    buildingId: "new-shop",
    status: "forming",
  };
  const distributor = core.economyDomain;
  const firms = [retailer, wholesaler, forming];
  distributor.firms.restoreState({ firms, nextId: 4 });
  const inventories = distributor.inventories;
  for (const firm of firms) inventories.syncFirm(firm);
  inventories.seed(retailer.id, "consumer_goods", 40);
  inventories.seed(wholesaler.id, "consumer_goods", 70);
  inventories.seed(wholesaler.id, "manufactured_goods", 12);
  inventories.seed(forming.id, "consumer_goods", 8);
  const token = inventories.dispatchCargo(
    retailer.id,
    "consumer_goods",
    10,
    "spoilage-in-transit",
  );
  const snapshot = inventories.snapshotState();
  inventories.restoreState({
    ...snapshot,
    records: snapshot.records.map((row) =>
      row.firmId === retailer.id && row.commodity === "consumer_goods"
        ? { ...row, record: { ...row.record, reservedOutbound: 20 } }
        : row,
    ),
  });
  const interval = ECONOMY_CADENCE.production;
  const tick = (scheduler: EconomyScheduler, at: number) =>
    scheduler.tick({
      tick: at,
      graph: core.transportationGraph,
      pathfinding: core.pathfinding,
      roadTravelTime: ({ freeFlowTicks }) => freeFlowTicks,
      population: 0,
      utilityRatio: 0,
      serviceRatio: 0,
      personAccessibility: 0,
      localDemand: 0,
      width: 12,
      height: 8,
      taxRate: 0,
    });
  const legacy = new EconomyScheduler(77);
  legacy.firms.restoreState({ firms, nextId: 4 });
  legacy.inventories.restoreState(inventories.snapshotState());
  tick(legacy, interval);
  assert.equal(
    legacy.inventories.get(retailer.id, "consumer_goods").onHand,
    30,
  );
  tick(distributor, interval - 1);
  assert.equal(inventories.get(retailer.id, "consumer_goods").onHand, 30);
  tick(distributor, interval);
  const stock = inventories.get(retailer.id, "consumer_goods");
  assert.equal(stock.onHand, 29.9);
  assert.equal(stock.reservedOutbound, 20);
  assert.equal(inventories.get(wholesaler.id, "consumer_goods").onHand, 69.65);
  assert.equal(inventories.get(wholesaler.id, "manufactured_goods").onHand, 12);
  assert.equal(inventories.get(forming.id, "consumer_goods").onHand, 8);
  assert.deepEqual(inventories.getCargo(token.shipmentId), token);
  inventories.cancelCargo(token);
  assert.equal(inventories.get(retailer.id, "consumer_goods").onHand, 39.9);
});

test("ECO-03 Economy panel explains projected shelf loss without changing the inventory", () => {
  const { core, retailer } = cityBeforeFirstRetailStockCheck();
  const before = serializeCore(core);
  const html = new EconomyPanel().render(
    core.economyDomain.snapshot(core.clock.tick, {
      includeStockSpoilage: true,
    }),
  );
  assert.match(html, /Projected stock spoilage/);
  assert.match(html, /0\.20 units if stock is unchanged · every 50 ticks/);
  assert.deepEqual(serializeCore(core), before);
  for (const [stock, label] of [
    [0, "0.00 units"],
    [0.2, "less than 0.01 units"],
  ] as const) {
    core.economyDomain.inventories.seed(retailer.id, "consumer_goods", stock);
    assert.ok(
      new EconomyPanel()
        .render(
          core.economyDomain.snapshot(core.clock.tick, {
            includeStockSpoilage: true,
          }),
        )
        .includes(label),
    );
  }
});

test("ECO-03 new deliveries clear freight normally and are not exposed on the arrival tick", () => {
  const { core, retailer } = cityBeforeFirstRetailStockCheck();
  const scheduler = core.economyDomain;
  const wholesaler: Firm = {
    ...retailer,
    id: "firm:2",
    buildingId: "warehouse",
    archetype: "wholesale_logistics",
  };
  scheduler.firms.restoreState({ firms: [retailer, wholesaler], nextId: 3 });
  const stock = scheduler.inventories;
  stock.syncFirm(wholesaler);
  stock.seed(retailer.id, "consumer_goods", 10);
  stock.seed(wholesaler.id, "consumer_goods", 20);
  const order = scheduler.freightDemand.createReplenishmentOrders(
    [retailer],
    stock,
    core.clock.tick,
  )[0];
  assert.ok(order);
  assert.equal(order.quantity, 10);
  const graph = core.transportationGraph;
  graph.rebuildIfNeeded(core.roads);
  const origin = graph.findNodeAt(3, 4);
  const destination = graph.findNodeAt(4, 4);
  assert.ok(origin && destination);
  const route = core.pathfinding.findRoute(graph, origin.id, destination.id);
  assert.ok(route);
  assert.equal(route.edgeIds.length, 1);
  const edge = graph.getEdge(route.edgeIds[0] ?? "");
  assert.ok(edge);
  const shipmentId = "shipment:1";
  stock.dispatchCargo(
    wholesaler.id,
    order.commodity,
    order.quantity,
    shipmentId,
  );
  scheduler.freightDemand.markDispatched(order.id, shipmentId);
  const vehicle = scheduler.freightVehicles.dispatch(
    {
      id: shipmentId,
      orderId: order.id,
      commodity: order.commodity,
      quantity: order.quantity,
      vehicleWeight: 1,
      originKind: "firm",
      originId: wholesaler.id,
      destinationKind: "firm",
      destinationId: retailer.id,
      originNodeId: origin.id,
      destinationNodeId: destination.id,
      createdTick: core.clock.tick,
      generalizedCost: route.totalCost,
    },
    route,
    core.clock.tick,
  );
  scheduler.freightVehicles.restoreState({
    ...scheduler.freightVehicles.snapshotState(),
    vehicles: [
      { ...vehicle, edgeProgressTicks: Math.max(0, edge.freeFlowTicks - 1) },
    ],
  });
  scheduler.tick({
    tick: ECONOMY_CADENCE.production,
    graph,
    pathfinding: core.pathfinding,
    roadTravelTime: ({ freeFlowTicks }) => freeFlowTicks,
    population: 0,
    utilityRatio: 0,
    serviceRatio: 0,
    personAccessibility: 0,
    localDemand: 0,
    width: 12,
    height: 8,
    taxRate: 0,
  });
  assert.equal(stock.get(retailer.id, "consumer_goods").onHand, 19.9);
  assert.equal(stock.get(wholesaler.id, "consumer_goods").onHand, 9.95);
  assert.equal(stock.getCargo(shipmentId), undefined);
  assert.equal(scheduler.freightVehicles.activeCount(), 0);
  assert.equal(
    scheduler.freightDemand.listOrders().find(({ id }) => id === order.id)
      ?.status,
    "delivered",
  );
});

test("ECO-03 default snapshots omit and never compute the drawer-only stock projection", (t) => {
  const { core } = cityBeforeFirstRetailStockCheck();
  const scheduler = core.economyDomain;
  const calculation = t.mock.method(
    scheduler.inventories,
    "projectedConsumerGoodsSpoilage",
  );
  assert.equal(
    scheduler.snapshot(core.clock.tick).projectedStockSpoilage,
    undefined,
  );
  assert.equal(calculation.mock.callCount(), 0);
});

test("loading-only curb keeps a busy freight bay and delivery progression across Save V31", () => {
  const core = buildBoundaryConnectedMixedUseCity();
  for (let x = 22; x <= 34; x++)
    assert.equal(core.setCurbRegulationAt(x, 12, "loading").ok, true);
  core.step(850);
  const parkedFreight = () =>
    core.transportation3R.parking
      .snapshot()
      .reservations.find(({ vehicleId }) =>
        vehicleId.startsWith("freight-vehicle:"),
      );
  for (let i = 0; i < 1000 && !parkedFreight(); i++) core.step(1);
  const hold = parkedFreight();
  assert.ok(
    hold?.releaseTick && hold.releaseTick > core.clock.tick,
    "a live load occupies a managed bay",
  );
  assert.equal(
    core.economyDomain.freightVehicles.getVehicle(hold.vehicleId),
    undefined,
    "cargo was handed off exactly once",
  );
  const saved = serializeCore(core);
  const copy = hydrateCore(structuredClone(saved));
  assert.deepEqual(serializeCore(copy), saved);
  const advance = hold.releaseTick - core.clock.tick;
  core.step(advance);
  copy.step(advance);
  assert.ok(
    !core.transportation3R.parking
      .reservedVehicleIds()
      .includes(hold.vehicleId),
  );
  assert.deepEqual(serializeCore(copy), serializeCore(core));
});

test("ECO-02 real inspection reports expanded rated sales without writing the city", () => {
  const { core, retailer } = cityBeforeFirstRetailStockCheck();
  core.economyDomain.firms.update(retailer.id, {
    jobCapacity: 12,
    vacancies: 12,
  });
  const before = serializeCore(core);
  const report = inspectCell(core, 4, 3);
  assert.ok(
    report.lines.some((line) => line.includes("Rated sales: 3.00 units")),
  );
  assert.deepEqual(serializeCore(core), before);
  const loaded = hydrateCore(structuredClone(before));
  assert.deepEqual(inspectCell(loaded, 4, 3).lines, report.lines);
});

test("GOV-03 a city settles changed rates only on the actual fiscal cadence", () => {
  const city = buildBoundaryConnectedMixedUseCity();
  city.step(1000);
  const last = { ...city.taxRevenue };
  assert.ok(last.total > 0);
  const before = serializeCore(city);
  const proposal = { residential: 0, commercial: 0.25, industrial: 0.2 };
  const quote = city.taxes.previewScenario(city.buildings.occupied(), proposal);
  assert.ok(quote);
  assert.deepEqual(serializeCore(city), before);
  const money = city.treasury.balance;
  const taxPostings = () =>
    city.treasury.transactions.filter(
      (p) => p.reason === "Recurring tax revenue",
    );
  const n = taxPostings().length;
  assert.ok(city.taxes.applyScenario(proposal));
  assert.equal(city.treasury.balance, money);
  assert.deepEqual(city.taxRevenue, last);
  const loaded = hydrateCore(serializeCore(city));
  assert.deepEqual(loaded.taxes.getRates(), proposal);
  assert.deepEqual(loaded.taxRevenue, last);
  city.step(49);
  assert.equal(taxPostings().length, n);
  city.step(1);
  assert.equal(taxPostings().length, n + 1);
  assert.equal(taxPostings().at(-1)?.amount, city.taxRevenue.total);
  assert.equal(city.taxRevenue.residential, 0);
  assert.equal(city.economy.lastSettlement.taxRevenue, city.taxRevenue.total);
});
