import test from "node:test";
import assert from "node:assert/strict";
import { SeededRandom } from "../src/simulation/core/SeededRandom.ts";
import { SimulationClock } from "../src/simulation/core/SimulationClock.ts";
import { TerrainGrid } from "../src/world/terrain/TerrainGrid.ts";
import { TreasurySystem } from "../src/simulation/treasury/TreasurySystem.ts";
import * as cashStatements from "../src/simulation/treasury/TreasurySystem.ts";
import { SimulationCore } from "../src/simulation/core/SimulationCore.ts";
import { hydrateCore, serializeCore } from "../src/save/save.ts";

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

test("GOV-05 recent cash audit distinguishes no postings and does not count rejected debits", () => {
  const treasury = new TreasurySystem(100.25);
  assert.deepEqual(treasury.auditRecentCash(), {
    totalPostings: 0,
    openingBalance: null,
    openingSource: "no-postings",
    postedCredits: 0,
    postedDebits: 0,
    postedNet: 0,
    closingBalance: null,
    liveBalance: 100.25,
    liveBalanceMatches: null,
    postings: [],
  });
  treasury.credit(0, "zero");
  treasury.credit(2.5, "receipt");
  assert.equal(treasury.tryDebit(9.5, "work"), true);
  assert.equal(treasury.tryDebit(100, "rejected"), false);
  const before = structuredClone(treasury.transactions);
  const report = treasury.auditRecentCash();
  assert.equal(report.totalPostings, 3);
  assert.equal(report.openingSource, "inferred");
  assert.equal(report.openingBalance, 100.25);
  assert.equal(report.postedCredits, 2.5);
  assert.equal(report.postedDebits, 9.5);
  assert.equal(report.postedNet, -7);
  assert.equal(report.liveBalanceMatches, true);
  assert.deepEqual(
    report.postings.map(({ sequence, reason, reconciles }) => [
      sequence,
      reason,
      reconciles,
    ]),
    [
      [1, "zero", null],
      [2, "receipt", true],
      [3, "work", true],
    ],
  );
  assert.deepEqual(treasury.transactions, before);
});

test("GOV-05 recent cash audit reports a broken posting even when closing cash matches", () => {
  const treasury = new TreasurySystem(0);
  treasury.restore(65, [
    { amount: 50, reason: "first", balanceAfter: 50 },
    { amount: 10, reason: "mismatch", balanceAfter: 62 },
    { amount: 3, reason: "last", balanceAfter: 65 },
  ]);
  const report = treasury.auditRecentCash();
  assert.equal(report.liveBalanceMatches, true);
  assert.deepEqual(
    report.postings.map(({ expectedBalance, reconciles }) => [
      expectedBalance,
      reconciles,
    ]),
    [
      [null, null],
      [60, false],
      [65, true],
    ],
  );
  treasury.restore(66, treasury.transactions);
  assert.equal(treasury.auditRecentCash().liveBalanceMatches, false);
});

test("GOV-05 recent cash audit checks the first displayed posting against the prior row", () => {
  const treasury = new TreasurySystem(20);
  for (let index = 0; index < 129; index++) treasury.credit(1, "collection");
  const report = treasury.auditRecentCash();
  assert.equal(report.totalPostings, 129);
  assert.equal(report.postings.length, 128);
  assert.equal(report.openingSource, "previous-posting");
  assert.equal(report.openingBalance, 21);
  assert.equal(report.postedNet, 128);
  assert.deepEqual(report.postings[0], {
    sequence: 2,
    amount: 1,
    reason: "collection",
    balanceAfter: 22,
    expectedBalance: 22,
    reconciles: true,
  });
});

test("GOV-01 reconciles the real city journal without inventing funds", () => {
  const core = SimulationCore.createStarterCity();
  const grant = core.treasury.transactions.at(-1)!.amount;
  assert.ok(grant > 0);
  assert.ok(core.placeUtility("power", 55, 27).ok);
  core.economy.settle(
    core.treasury,
    { residential: 65, commercial: 35, industrial: 0, total: 100 },
    260,
    20,
    5,
    20,
  );
  assert.equal(core.treasury.tryDebit(7, "Build unknown building"), true);
  core.treasury.credit(2, "Operating costs");
  const save = serializeCore(core);
  const audit = core.treasury.auditRecentCash();
  const works = -audit.postings
    .filter(({ reason }) =>
      [
        "Build local road",
        "Build collector road",
        "Build arterial road",
        "Build power",
      ].includes(reason),
    )
    .reduce((total, row) => total + row.amount, 0);
  assert.ok(
    Math.abs(works - (grant + 18000)) < 1e-8,
    "the grant reimburses road construction",
  );
  const counts = cashStatements.summarizeMunicipalCash?.(audit);
  assert.ok(counts, "municipal cash statement is available");
  assert.deepEqual(counts.categories, [
    { id: "operations", credits: 120, debits: 285, net: -165, postings: 3 },
    {
      id: "capital-receipts",
      credits: grant,
      debits: 0,
      net: grant,
      postings: 1,
    },
    {
      id: "capital-works",
      credits: 0,
      debits: works,
      net: -works,
      postings: 7,
    },
    { id: "renewals", credits: 0, debits: 0, net: 0, postings: 0 },
    { id: "unclassified", credits: 2, debits: 7, net: -5, postings: 2 },
  ]);
  assert.equal(counts.verified, true);
  assert.equal(counts.firstSequence, 1);
  assert.deepEqual(serializeCore(core), save);
  assert.deepEqual(
    cashStatements.summarizeMunicipalCash(
      hydrateCore(save).treasury.auditRecentCash(),
    ),
    counts,
  );
});

test("GOV-01 uses only the last 128 postings and flags a false balance", () => {
  const treasury = new TreasurySystem(10);
  treasury.credit(100, "Regional starter roads grant");
  for (let i = 0; i < 128; i++)
    assert.ok(treasury.tryDebit(0, "road resurfacing"));
  treasury.balance += 1;
  const audit = treasury.auditRecentCash();
  const statement = cashStatements.summarizeMunicipalCash?.(audit);
  assert.ok(statement, "municipal cash statement is available");
  assert.equal(statement.firstSequence, 2);
  assert.equal(statement.lastSequence, 129);
  assert.equal(statement.verified, false);
  assert.equal(
    statement.categories.find((r) => r.id === "capital-receipts")?.credits,
    0,
  );
  assert.equal(
    statement.categories.find((r) => r.id === "renewals")?.postings,
    128,
  );
  const empty = cashStatements.summarizeMunicipalCash(
    new TreasurySystem(55).auditRecentCash(),
  );
  assert.equal(empty.verified, null);
  assert.equal(empty.firstSequence, null);
});

test("living city opens with real road and foot traffic and continues from a save", () => {
  const city = SimulationCore.createLivingCity();
  assert.ok(city.population.population > 0);
  assert.ok(city.traffic.activeVehicles.length > 0);
  const trips = city.mobility.streetJourneys();
  for (const mode of ["walk", "cycle"]) {
    assert.ok(trips.some((t) => t.mode === mode && t.path.length > 1));
  }
  const snapshot = serializeCore(city);
  assert.deepEqual(serializeCore(SimulationCore.createLivingCity()), snapshot);
  const loaded = hydrateCore(structuredClone(snapshot));
  assert.deepEqual(serializeCore(loaded), snapshot);
  const completed = city.traffic.completedTrips;
  city.step(100);
  loaded.step(100);
  assert.ok(city.traffic.completedTrips > completed);
  assert.deepEqual(serializeCore(loaded), serializeCore(city));
});
