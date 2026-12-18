import test from 'node:test';
import assert from 'node:assert/strict';
import { FirmSystem } from '../src/simulation/economy/FirmSystem.ts';
import { LaborMarketSystem } from '../src/simulation/economy/LaborMarketSystem.ts';
import type { Building } from '../src/simulation/buildings/BuildingSystem.ts';

const commercial: Building = { id: 'building:a', lotId: 'a', x: 1, y: 1, zone: 'commercial', definitionId: 'commercial_shop', status: 'occupied', constructionStartedTick: 0, completionTick: 0 };
const industrial: Building = { id: 'building:b', lotId: 'b', x: 2, y: 1, zone: 'industrial', definitionId: 'industrial_workshop', status: 'occupied', constructionStartedTick: 0, completionTick: 0 };
const residential: Building = { id: 'building:r', lotId: 'r', x: 3, y: 1, zone: 'residential', definitionId: 'residential_cottage', status: 'occupied', constructionStartedTick: 0, completionTick: 0 };

test('firm assignment is independent of input iteration order', () => {
  const a = new FirmSystem(42); a.syncEligibleBuildings([commercial, industrial], 100);
  const b = new FirmSystem(42); b.syncEligibleBuildings([industrial, commercial], 100);
  assert.deepEqual(a.list(), b.list());
});

test('new firms begin forming and residential buildings never host firms', () => {
  const firms = new FirmSystem(7); firms.syncEligibleBuildings([commercial, industrial, residential], 100);
  assert.equal(firms.list().length, 2);
  assert.ok(firms.list().every((firm) => firm.status === 'forming'));
});

test('forming firms do not create authoritative jobs', () => {
  const firms = new FirmSystem(7); firms.syncEligibleBuildings([industrial], 100);
  const snapshot = new LaborMarketSystem().allocate(firms.list(), 20, { accessibility: 1, utilityRatio: 1 });
  assert.equal(snapshot.workforce, 10);
  assert.equal(snapshot.totalJobs, 0);
  assert.equal(snapshot.employed, 0);
});

test("ECO-03 repeated business applications wait for the longest applicable economic exit hold, but removal never blocks a new eligible premise", () => {
  const firms = new FirmSystem(7);
  firms.syncEligibleBuildings([commercial, industrial], 250, true);
  const priorCommercial = firms.getByBuildingId(commercial.id);
  const priorIndustrial = firms.getByBuildingId(industrial.id);
  assert.ok(priorCommercial);
  assert.ok(priorIndustrial);
  firms.update(priorCommercial.id, {
    status: "closed",
    closureTick: 500,
    distressReason: "insolvent: debt above credit limit",
  });
  firms.update(priorIndustrial.id, {
    status: "closed",
    closureTick: 500,
    distressReason: "building removed",
  });
  firms.syncEligibleBuildings([industrial, commercial], 750, true);
  assert.equal(firms.getByBuildingId(commercial.id), undefined);
  assert.notEqual(firms.getByBuildingId(industrial.id)?.id, priorIndustrial.id);
  firms.syncEligibleBuildings([commercial, industrial], 999, true);
  assert.equal(firms.getByBuildingId(commercial.id), undefined);
  firms.syncEligibleBuildings([commercial, industrial], 1000, true);
  assert.equal(firms.getByBuildingId(commercial.id)?.formationTick, 1000);
  const live = firms
    .list()
    .filter((f) => f.buildingId === commercial.id && f.status !== "closed");
  assert.equal(live.length, 1);

  const legacy = new FirmSystem(7);
  legacy.restoreState({
    firms: [
      {
        ...priorCommercial,
        status: "closed",
        closureTick: 500,
        distressReason: "sustained negative operating health",
      },
    ],
    nextId: 3,
  });
  legacy.syncEligibleBuildings([commercial], 750);
  assert.equal(
    legacy.getByBuildingId(commercial.id)?.formationTick,
    750,
    "frozen callers do not honor the live re-letting rule",
  );
});

test("ECO-03 construction starts a new premises even when it reuses a cleared lot's building ID", () => {
  const firms = new FirmSystem(7);
  firms.syncEligibleBuildings([commercial], 250, true);
  const tenant = firms.getByBuildingId(commercial.id);
  assert.ok(tenant);
  firms.update(tenant.id, {
    status: "closed", closureTick: 500,
    distressReason: "insolvent: debt above credit limit",
  });
  const rebuild = { ...commercial, constructionStartedTick: 500, completionTick: 670 };
  firms.syncEligibleBuildings([rebuild], 750, true);
  const applicant = firms.getByBuildingId(rebuild.id);
  assert.ok(applicant, "the closed tenant was attached to the former building, not the rebuild");
  assert.equal(applicant.formationTick, 750);
  assert.notEqual(applicant.id, tenant.id);
  assert.equal(applicant.filledJobs, 0);
});

test("ECO-05 aggregate durations conserve net workers and cap age bands", async () => {
  const { UnemploymentDuration } =
    await import("../src/simulation/economy/LaborMarketSystem.ts");
  const duration = new UnemploymentDuration();
  assert.equal(duration.snapshot().lastTick, null);
  duration.observe(50, 5);
  duration.observe(100, 8);
  assert.deepEqual(duration.snapshot().cohorts, [
    [50, 5],
    [0, 3],
  ]);
  duration.observe(150, 2);
  assert.deepEqual(duration.snapshot().cohorts, [[50, 2]]);
  duration.observe(3000, 2);
  assert.deepEqual(duration.snapshot().cohorts, [[1200, 2]]);
  duration.observe(3050, 0);
  assert.deepEqual(duration.snapshot().cohorts, []);
});

test("ECO-05 live cadence and Save V33 restore without reconstructing duration for V32", async () => {
  const { SimulationCore } =
    await import("../src/simulation/core/SimulationCore.ts");
  const { hydrateCore, serializeCore, serializeCoreV32 } =
    await import("../src/save/save.ts");
  const city = new SimulationCore({});
  city.step(50);
  assert.equal(city.unemploymentDuration.snapshot().lastTick, 50);
  city.step(13);
  assert.equal(city.unemploymentDuration.snapshot().lastTick, 50);
  const save = serializeCore(city);
  assert.equal(save.saveVersion, 33);
  const loaded = hydrateCore(structuredClone(save));
  assert.deepEqual(serializeCore(loaded), save);
  const migrated = hydrateCore(serializeCoreV32(city));
  assert.equal(migrated.unemploymentDuration.snapshot().lastTick, null);
  assert.throws(
    () =>
      hydrateCore({
        ...save,
        unemploymentDuration: { lastTick: 1000, cohorts: [] },
      }),
    /observation tick/,
  );
  const {
    captureAuthoritativeTransactionCheckpoint,
    restoreAuthoritativeTransactionCheckpoint,
  } =
    await import("../src/simulation/core/AuthoritativeTransactionCheckpoint.ts");
  const checkpoint = captureAuthoritativeTransactionCheckpoint(city);
  city.unemploymentDuration.observe(100, 9);
  restoreAuthoritativeTransactionCheckpoint(city, checkpoint);
  assert.deepEqual(
    city.unemploymentDuration.snapshot(),
    save.unemploymentDuration,
  );
  city.step(38);
  loaded.step(38);
  assert.deepEqual(serializeCore(loaded), serializeCore(city));
});
