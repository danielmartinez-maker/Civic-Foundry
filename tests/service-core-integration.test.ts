import { inspectCell } from "../src/ui/Inspector.ts";
import test from "node:test";
import assert from "node:assert/strict";
import { hydrateCore, serializeCore } from "../src/save/save.ts";
import {
  TerrainGrid,
  type TerrainCell,
} from "../src/world/terrain/TerrainGrid.ts";
import { SimulationCore } from "../src/simulation/core/SimulationCore.ts";
import { NeighborhoodQualitySystem } from "../src/simulation/services/NeighborhoodQualitySystem.ts";
import { EconomySystem } from "../src/simulation/economy/EconomySystem.ts";
import { SkilledLaborMarket } from "../src/simulation/economy/LaborMarketSystem.ts";
import type { Firm } from "../src/simulation/economy/FirmSystem.ts";
import { TreasurySystem } from "../src/simulation/treasury/TreasurySystem.ts";
import { DemandSystem } from "../src/simulation/demand/DemandSystem.ts";
import type { Building } from "../src/simulation/buildings/BuildingSystem.ts";
import { LegacySimulationCore } from "../src/simulation/core/LegacySimulationCore.ts";
import {
  LANDFILL_VOLUME,
  MAX_CLASS_SIZE,
  validateCivicInstitutions,
  type CivicInstitutionsConsistencyInput,
} from "../src/simulation/services/ServiceFacilitySystem.ts";
import {
  captureAuthoritativeTransactionCheckpoint,
  restoreAuthoritativeTransactionCheckpoint,
} from "../src/simulation/core/AuthoritativeTransactionCheckpoint.ts";

function flatTerrain(width = 32, height = 18): TerrainGrid {
  const cells: TerrainCell[] = Array.from({ length: width * height }, () => ({
    elevation: 0.5,
    water: false,
    buildable: true,
    biome: "grass" as const,
  }));
  return new TerrainGrid(width, height, cells);
}

function home(id: string, x: number, y: number): Building {
  return {
    id,
    lotId: `lot:${id}`,
    x,
    y,
    zone: "residential",
    definitionId: "residential_fixture",
    status: "occupied",
    constructionStartedTick: 0,
    completionTick: 0,
  };
}

test("neighborhood quality uses the documented weighted service formula and bounded modifiers", () => {
  const quality = new NeighborhoodQualitySystem();
  const snapshot = quality.evaluate([home("h", 3, 3)], {
    accessByBuilding: {
      h: {
        fire: 1,
        police: 0.8,
        healthcare: 0.6,
        education: 0.5,
        garbage: 0.4,
      },
    },
    incidentOutcome: { fire: 1, police: 0.5, healthcare: 0.75 },
    wasteByBuilding: { h: 6 },
  });
  const h = snapshot.perBuilding.h!;
  const expected =
    0.22 * h.fireSafety +
    0.22 * h.policeSafety +
    0.22 * h.healthcareAccess +
    0.2 * h.educationAccess +
    0.14 * h.garbageCleanliness;
  assert.ok(Math.abs(h.combinedServiceQuality - expected) < 1e-9);
  assert.equal(snapshot.citywideServiceQuality, h.combinedServiceQuality);
  assert.ok(quality.residentialDemandModifier(0) >= -0.25);
  assert.ok(quality.residentialDemandModifier(1) <= 0.15);
  assert.ok(
    quality.commercialDemandModifier(0, 0) <
      quality.commercialDemandModifier(1, 1),
  );
});

test("demand consumes service quality as a bounded explicit modifier", () => {
  const demand = new DemandSystem();
  const base = {
    population: 30,
    housingCapacity: 40,
    workforce: 15,
    employed: 12,
    totalJobs: 16,
    powerRatio: 1,
    waterRatio: 1,
    garbageRatio: 1,
    taxRates: { residential: 0.1, commercial: 0.1, industrial: 0.1 },
    trafficJobAccessibility: 1,
    trafficCommercialAccessibility: 1,
  } as const;
  const poor = demand.evaluate({
    ...base,
    serviceQuality: 0.2,
    commercialServiceQuality: 0.2,
  });
  const strong = demand.evaluate({
    ...base,
    serviceQuality: 0.95,
    commercialServiceQuality: 0.95,
  });
  assert.ok(strong.residential > poor.residential);
  assert.ok(strong.commercial > poor.commercial);
});

test("economy reports utility and public-service operating costs separately without negative cash", () => {
  const treasury = new TreasurySystem(100);
  const economy = new EconomySystem();
  const result = economy.settle(
    treasury,
    { total: 20, residential: 10, commercial: 5, industrial: 5 },
    60,
    80,
  );
  assert.equal(result.utilityOperatingCost, 60);
  assert.equal(result.serviceOperatingCost, 80);
  assert.equal(result.facilityOperatingCost, 140);
  assert.equal(result.paidOperatingCost, 120);
  assert.equal(result.unpaidOperatingCost, 20);
  assert.equal(treasury.balance, 0);
});

test("unpaid service obligations reduce facility operational effectiveness rather than disappearing", () => {
  const core = new SimulationCore({
    terrain: flatTerrain(),
    startingFunds: 500_000,
    seed: 4,
  });
  core.buildRoad(
    [
      { x: 2, y: 8 },
      { x: 3, y: 8 },
      { x: 4, y: 8 },
    ],
    "local",
  );
  assert.equal(core.placeServiceFacility("fire_station", 3, 7).ok, true);
  const station = core.services.listFacilities()[0]!;
  const funded = core.services.effectiveCapacity(station.id);
  // 4R institutions: a fiscal shortfall works through the operating budget, so
  // staff attrition and deferred maintenance cut output over the next shifts.
  core.services.setFiscalPaymentRatio(0.5);
  for (let shift = 0; shift < 12; shift++)
    core.civicInstitutions.advance(shift * 25, { unemployedResidents: 0 });
  assert.ok(core.services.effectiveCapacity(station.id) < funded);
  assert.ok(core.services.activeVehicleCount(station.id) <= 1);
  assert.ok(
    core.services.legacyFundingEffectiveness("fire") < 1,
    "legacy funding formula still reflects the shortfall",
  );
});

test("congestion raises service route cost while emergency priority still reduces the congestion penalty", () => {
  const core = new SimulationCore({
    terrain: flatTerrain(),
    startingFunds: 500_000,
    seed: 5,
  });
  core.buildRoad(
    Array.from({ length: 18 }, (_, i) => ({ x: i + 2, y: 8 })),
    "local",
  );
  core.transportationGraph.rebuildIfNeeded(core.roads);
  const edge = core.transportationGraph.edges[0]!;
  const free = edge.freeFlowTicks;
  core.traffic.restoreState({
    vehicles: Array.from({ length: 8 }, (_, i) => ({
      id: `v${i}`,
      tripId: `t${i}`,
      purpose: "commute" as const,
      travelerWeight: 8,
      originBuildingId: "a",
      destinationBuildingId: "b",
      edgeIds: [edge.id],
      currentEdgeIndex: 0,
      edgeProgressTicks: 0,
      departureTick: 0,
      accumulatedDelayTicks: 0,
      freeFlowTicks: free,
      status: "moving" as const,
    })),
    outcomes: [],
    nextVehicleId: 9,
    completedTrips: 0,
    failedTrips: 0,
    congestionEpoch: 0,
  });
  core.traffic.refreshMetrics(core.transportationGraph);
  const congested = core.traffic.getEdgeTravelTime(edge);
  assert.ok(congested > free);
  const emergencyCost = free + (congested - free) * 0.55;
  assert.ok(emergencyCost > free && emergencyCost < congested);
});

test("SimulationCore advances the full public-service loop and exposes real service snapshots", () => {
  const core = new SimulationCore({
    terrain: flatTerrain(),
    startingFunds: 800_000,
    seed: 11,
  });
  core.buildRoad(
    Array.from({ length: 22 }, (_, i) => ({ x: i + 2, y: 9 })),
    "collector",
  );
  core.buildings.restore([
    home("home", 18, 8),
    { ...home("shop", 17, 8), zone: "commercial" },
  ]);
  core.population.restore(20);
  core.transportationGraph.rebuildIfNeeded(core.roads);
  assert.equal(core.placeUtility("power", 13, 8).ok, true);
  assert.equal(core.placeUtility("water", 14, 8).ok, true);
  for (const [type, x] of [
    ["fire_station", 3],
    ["police_station", 5],
    ["clinic", 7],
    ["elementary_school", 9],
    ["landfill", 11],
  ] as const) {
    assert.equal(core.placeServiceFacility(type, x, 8).ok, true);
  }
  core.step(220);
  assert.equal(core.serviceVehicles.listVehicles().length > 0, true);
  // The raw building/population fixture does not place any households.
  assert.equal(core.serviceDemandSnapshot.eligibleStudents, 0);
  assert.equal(core.educationSnapshot.enrolledStudents, 0);
  assert.ok(core.neighborhoodSnapshot.citywideServiceQuality > 0);
  assert.ok(core.wasteCollection.totalBacklog() >= 0);
  assert.ok(Number.isFinite(core.demandSnapshot.residential));
  assert.ok(core.economySnapshot.serviceOperatingCost > 0);
});

test("CIV-01 residents cannot graduate without access to an enrolled school", () => {
  const core = new SimulationCore({
    terrain: flatTerrain(),
    startingFunds: 800_000,
    seed: 11,
  });
  core.households.reconcile([
    { buildingId: "home", band: "middle", tenure: "renter", residents: 100 },
  ]);
  core.educationSnapshot = {
    eligibleStudents: 18,
    reachableStudents: 0,
    enrolledStudents: 0,
    effectiveSeats: 0,
    overcrowdedStudents: 0,
    averageSchoolAccessTicks: 0,
    educationServiceRatio: 0,
  };
  core.advanceLifeCycle();
  assert.equal(core.households.lifeCycleTotals().graduations, 0);
});

test("CIV-01 graduation follows the measured quality of school access", () => {
  const graduates = (ratio: number) => {
    const core = new SimulationCore({
      terrain: flatTerrain(),
      startingFunds: 800_000,
      seed: 11,
    });
    core.households.reconcile([
      { buildingId: "home", band: "middle", tenure: "renter", residents: 100 },
    ]);
    core.educationSnapshot = {
      eligibleStudents: 18,
      reachableStudents: 18,
      enrolledStudents: 18,
      effectiveSeats: 18,
      overcrowdedStudents: 0,
      averageSchoolAccessTicks: 0,
      educationServiceRatio: ratio,
    };
    core.advanceLifeCycle();
    return core.households.lifeCycleTotals().graduations;
  };
  const full = graduates(1);
  assert.ok(full > 0);
  assert.equal(graduates(0.5), full / 2);
});

test("CIV-01 school access changes graduation in a running city and survives save/load", () => {
  const city = (school: boolean) => {
    const core = new SimulationCore({
      terrain: flatTerrain(),
      startingFunds: 800_000,
      seed: 11,
    });
    core.buildRoad(
      Array.from({ length: 22 }, (_, i) => ({ x: i + 2, y: 9 })),
      "collector",
    );
    for (let x = 12; x <= 20; x++) core.paintZone([{ x, y: 8 }], "residential");
    assert.equal(core.placeUtility("power", 4, 8).ok, true);
    assert.equal(core.placeUtility("water", 6, 8).ok, true);
    if (school)
      assert.equal(
        core.placeServiceFacility("elementary_school", 9, 8).ok,
        true,
      );
    core.step(1800);
    return core;
  };
  const educated = city(true);
  const unserved = city(false);
  assert.ok(educated.educationSnapshot.enrolledStudents > 0);
  assert.ok(educated.households.lifeCycleTotals().graduations > 0);
  assert.equal(unserved.households.lifeCycleTotals().graduations, 0);
  const restored = hydrateCore(structuredClone(serializeCore(educated)));
  assert.equal(
    restored.educationSnapshot.enrolledStudents,
    educated.educationSnapshot.enrolledStudents,
  );
  const pending = inspectCell(restored, 9, 8).lines;
  assert.ok(pending.includes("School enrollment: pending next education pass"));
  assert.ok(
    pending.some((line) => line.startsWith("Last city education pass:")),
  );
  assert.ok(!pending.some((line) => line.startsWith("Pupils:")));
  educated.step(100);
  restored.step(100);
  assert.ok(
    inspectCell(restored, 9, 8).lines.some((line) =>
      line.startsWith("Pupils:"),
    ),
  );

  assert.deepEqual(serializeCore(restored), serializeCore(educated));
});

test("routed garbage backlog does not hard-stop initial migration before the first collection route can complete", () => {
  const core = new SimulationCore({
    terrain: flatTerrain(40, 24),
    startingFunds: 1_500_000,
    seed: 2026,
  });
  core.buildRoad(
    Array.from({ length: 34 }, (_, i) => ({ x: i + 2, y: 12 })),
    "collector",
  );
  for (const x of [3, 5, 7, 9, 11, 13, 15, 17, 19, 21])
    core.paintZone([{ x, y: 11 }], "residential");
  for (const x of [24, 26, 28]) core.paintZone([{ x, y: 11 }], "commercial");
  for (const x of [29, 31, 33]) core.paintZone([{ x, y: 11 }], "industrial");
  for (const x of [22, 25])
    assert.equal(core.placeUtility("power", x, 13).ok, true);
  for (const x of [28, 31])
    assert.equal(core.placeUtility("water", x, 13).ok, true);
  for (const [type, x] of [
    ["fire_station", 4],
    ["police_station", 7],
    ["clinic", 10],
    ["elementary_school", 13],
    ["landfill", 16],
    ["recycling_center", 19],
  ] as const) {
    assert.equal(core.placeServiceFacility(type, x, 13).ok, true);
  }
  assert.equal(
    core.cadastre.listParcels().length,
    16,
    "garbage fixture must retain independent canonical development sites",
  );
  // 7R.8: every site is permitted before construction, which adds about 100 ticks here.
  core.step(350);
  assert.ok(core.buildings.occupied().length >= 10);
  assert.ok(
    core.garbageSnapshot.backlog > 0,
    "collection should have real in-flight backlog",
  );
  assert.ok(
    core.population.population > 0,
    "temporary routed waste backlog must not make a serviced city permanently uninhabitable",
  );
});

test("routed waste preserves the inherited 50-tick building generation cadence", () => {
  const core = new SimulationCore({
    terrain: flatTerrain(),
    startingFunds: 500_000,
    seed: 88,
  });
  core.buildRoad(
    [
      { x: 2, y: 9 },
      { x: 3, y: 9 },
      { x: 4, y: 9 },
    ],
    "local",
  );
  core.buildings.restore([home("cadence-home", 3, 8)]);
  core.step(49);
  assert.equal(
    core.wasteCollection.getBuildingWaste("cadence-home")
      ?.currentCollectibleWaste ?? 0,
    0,
  );
  core.step(1);
  assert.equal(
    core.wasteCollection.getBuildingWaste("cadence-home")
      ?.currentCollectibleWaste,
    2,
  );
});

// ---- 4R Civic Institutions acceptance.
{
  function stationCity(): { core: SimulationCore; stationId: string } {
    const core = new SimulationCore({
      terrain: flatTerrain(),
      startingFunds: 2_000_000,
      seed: 21,
    });
    core.buildRoad(
      Array.from({ length: 20 }, (_, i) => ({ x: i + 2, y: 8 })),
      "local",
    );
    assert.equal(core.placeServiceFacility("fire_station", 3, 7).ok, true);
    return { core, stationId: core.services.listFacilities()[0]!.id };
  }

  function withStaff(
    core: SimulationCore,
    facilityId: string,
    staff: number,
    condition = 100,
    fleetCondition = 100,
  ): void {
    core.civicInstitutions.syncFacilities();
    const snapshot = core.civicInstitutions.snapshot();
    core.civicInstitutions.restore({
      lastShiftTick: snapshot.lastShiftTick,
      facilities: snapshot.facilities.map((record) =>
        record.facilityId === facilityId
          ? { facilityId, staff, condition, fleetCondition }
          : record,
      ),
    });
    core.serviceVehicles.syncFleet(core.services);
  }

  test("CIV-02 overhaul spends the quoted amount and restores only building capacity", () => {
    const { core, stationId } = stationCity();
    withStaff(core, stationId, 12, 60, 30);
    const funds = core.treasury.balance;
    const ledgerSize = core.treasury.transactions.length;
    const quote = core.facilityRenewalQuote(stationId, "building");
    assert.ok(quote?.eligible);
    assert.equal(quote.cost, 4_000);
    assert.equal(quote.condition, 60);
    assert.equal(quote.before.effectiveCapacity, 1.6);
    assert.equal(quote.after.effectiveCapacity, 2);
    assert.equal(quote.after.vehiclesInService, 1);
    assert.equal(core.treasury.balance, funds, "quoting cannot spend money");
    assert.deepEqual(core.renewServiceFacilityAsset(quote), {
      ok: true,
      cost: 4_000,
    });
    assert.deepEqual(core.civicInstitutions.record(stationId), {
      facilityId: stationId,
      staff: 12,
      condition: 100,
      fleetCondition: 30,
    });
    assert.equal(core.services.effectiveCapacity(stationId), 2);
    assert.deepEqual(core.treasury.transactions[ledgerSize], {
      amount: -4_000,
      reason: "Overhaul Fire Station building",
      balanceAfter: funds - 4_000,
    });
    assert.equal(core.treasury.transactions.length, ledgerSize + 1);
    assert.equal(
      core.renewServiceFacilityAsset(quote).ok,
      false,
      "double activation cannot buy the same improvement",
    );
    assert.equal(core.treasury.balance, funds - 4_000);
  });

  test("CIV-02 fleet replacement makes the second existing engine dispatchable without touching its partner on a call", () => {
    const { core, stationId } = stationCity();
    withStaff(core, stationId, 12, 60, 30);
    const targets = [home("target-a", 16, 9), home("target-b", 18, 9)];
    core.transportationGraph.rebuildIfNeeded(core.roads);
    core.serviceDispatch.createJob("fire_response", targets[0]!.id, 1, 0.8);
    core.serviceDispatch.createJob("fire_response", targets[1]!.id, 1, 0.6);
    const assign = () =>
      core.serviceDispatch.assignWaiting(
        targets,
        core.services,
        core.serviceVehicles,
        core.transportationGraph,
        core.pathfinding,
        (edge) => edge.freeFlowTicks,
        1,
      );
    assign();
    const first = core.serviceDispatch
      .listJobs()
      .find((job) => job.assignedVehicleId);
    assert.ok(first?.assignedVehicleId);
    assert.equal(core.serviceVehicles.availableVehicleIds(stationId).length, 0);
    const responder = core.serviceVehicles.getVehicle(first.assignedVehicleId);
    const ids = core.serviceVehicles
      .listVehicles()
      .map((vehicle) => vehicle.id);
    const quote = core.facilityRenewalQuote(stationId, "fleet");
    assert.ok(quote?.eligible);
    assert.equal(quote.cost, 10_000);
    assert.equal(quote.before.vehiclesInService, 1);
    assert.equal(quote.after.vehiclesInService, 2);
    assert.ok(quote.after.recoveryTicks < quote.before.recoveryTicks);
    const funds = core.treasury.balance;
    assert.deepEqual(core.renewServiceFacilityAsset(quote), {
      ok: true,
      cost: 10_000,
    });
    assert.equal(core.treasury.balance, funds - 10_000);
    assert.deepEqual(core.civicInstitutions.record(stationId), {
      facilityId: stationId,
      staff: 12,
      condition: 60,
      fleetCondition: 100,
    });
    assert.deepEqual(
      core.serviceVehicles.listVehicles().map((vehicle) => vehicle.id),
      ids,
    );
    assert.deepEqual(
      core.serviceVehicles.getVehicle(first.assignedVehicleId),
      responder,
    );
    assert.deepEqual(core.serviceDispatch.getJob(first.id), first);
    assert.equal(core.serviceVehicles.availableVehicleIds(stationId).length, 1);
    assign();
    assert.equal(
      new Set(
        core.serviceDispatch
          .listJobs()
          .map((job) => job.assignedVehicleId)
          .filter(Boolean),
      ).size,
      2,
    );
  });

  test("CIV-02 rejects stale condition, forged price, insufficient funds, unknown and fleetless facilities without mutation", () => {
    const { core, stationId } = stationCity();
    assert.equal(core.placeServiceFacility("elementary_school", 5, 7).ok, true);
    const schoolId = core.services.getAt(5, 7)!.id;
    assert.equal(core.facilityRenewalQuote(schoolId, "fleet"), null);
    assert.equal(
      core.facilityRenewalQuote("service:missing", "building"),
      null,
    );
    withStaff(core, stationId, 12, 80.001, 70.001);
    assert.equal(
      core.facilityRenewalQuote(stationId, "building")?.eligible,
      false,
    );
    assert.equal(
      core.facilityRenewalQuote(stationId, "fleet")?.eligible,
      false,
    );
    withStaff(core, stationId, 12, 80, 70);
    const original = core.facilityRenewalQuote(stationId, "fleet");
    assert.ok(original?.eligible);
    withStaff(core, stationId, 12, 80, 69);
    const current = core.facilityRenewalQuote(stationId, "fleet");
    assert.ok(current?.eligible);
    assert.equal(current.cost, original.cost);
    const before = serializeCore(core);
    assert.equal(
      core.renewServiceFacilityAsset(original).reason,
      "quote changed",
    );
    assert.equal(
      core.renewServiceFacilityAsset({ ...current, cost: 1 }).reason,
      "quote changed",
    );
    assert.equal(
      core.renewServiceFacilityAsset({ ...current, facilityId: schoolId })
        .reason,
      "asset unavailable",
    );
    assert.equal(
      core.renewServiceFacilityAsset({
        ...current,
        facilityId: "service:missing",
      }).reason,
      "asset unavailable",
    );
    assert.deepEqual(serializeCore(core), before);
    assert.ok(
      core.treasury.tryDebit(
        core.treasury.balance - current.cost + 1,
        "fixture: budget commitment",
      ),
    );
    const short = serializeCore(core);
    assert.equal(
      core.renewServiceFacilityAsset(current).reason,
      "insufficient funds",
    );
    assert.deepEqual(serializeCore(core), short);
    core.treasury.credit(1, "fixture: bring cash up to quote");
    assert.deepEqual(core.renewServiceFacilityAsset(current), {
      ok: true,
      cost: current.cost,
    });
    assert.equal(
      core.treasury.balance,
      0,
      "an exact-cash purchase is allowed without overdraft",
    );
  });

  test("CIV-02 renewal persists treasury and operations and continues like a twin city", () => {
    const renewal = () => {
      const { core, stationId } = stationCity();
      core.step(25);
      withStaff(core, stationId, 8, 30, 20);
      const building = core.facilityRenewalQuote(stationId, "building");
      const previousFleet = core.facilityRenewalQuote(stationId, "fleet");
      assert.ok(building?.eligible && previousFleet?.eligible);
      const shift = core.civicInstitutions.snapshot().lastShiftTick;
      assert.equal(core.renewServiceFacilityAsset(building).ok, true);
      assert.equal(
        core.renewServiceFacilityAsset(previousFleet).reason,
        "quote changed",
        "overhaul changes the expected restocking impact",
      );
      const fleet = core.facilityRenewalQuote(stationId, "fleet");
      assert.ok(fleet?.eligible);
      assert.equal(core.renewServiceFacilityAsset(fleet).ok, true);
      assert.equal(core.civicInstitutions.snapshot().lastShiftTick, shift);
      return core;
    };
    const original = renewal();
    const twin = renewal();
    const saved = serializeCore(original);
    const restored = hydrateCore(structuredClone(saved));
    assert.deepEqual(serializeCore(twin), saved);
    assert.deepEqual(serializeCore(restored), saved);
    for (const core of [original, twin, restored]) core.step(60);
    assert.deepEqual(serializeCore(restored), serializeCore(original));
    assert.deepEqual(serializeCore(twin), serializeCore(original));
  });

  test("CIV-02 capital purchase rolls back after a fleet integration failure", (t) => {
    const { core, stationId } = stationCity();
    core.step(25);
    withStaff(core, stationId, 12, 60, 30);
    const quote = core.facilityRenewalQuote(stationId, "fleet");
    assert.ok(quote?.eligible);
    const before = serializeCore(core);
    t.mock.method(core.serviceVehicles, "syncFacilityAvailability", () => {
      throw new Error("simulated failure notifying vehicle owner");
    });
    assert.throws(
      () => core.renewServiceFacilityAsset(quote),
      /simulated failure notifying vehicle owner/,
    );
    assert.deepEqual(serializeCore(core), before);
  });

  test("CIV-02 clinic replacement preserves a recovering ambulance and never creates extra slots", () => {
    const { core } = stationCity();
    assert.equal(core.placeServiceFacility("clinic", 5, 7).ok, true);
    const clinic = core.services.getAt(5, 7)!;
    withStaff(core, clinic.id, 14, 60, 39);
    const vehicles = core.serviceVehicles.listVehicles();
    const ambulance = vehicles.find(
      (vehicle) => vehicle.facilityId === clinic.id,
    )!;
    const recovering = {
      ...ambulance,
      state: "recovering" as const,
      serviceRemainingTicks: 8,
    };
    core.serviceVehicles.restore(
      vehicles.map((vehicle) =>
        vehicle.id === ambulance.id ? recovering : vehicle,
      ),
    );
    const quote = core.facilityRenewalQuote(clinic.id, "fleet");
    assert.ok(quote?.eligible);
    assert.equal(quote.cost, 5_500);
    assert.equal(quote.before.vehiclesInService, 1);
    assert.equal(
      quote.after.vehiclesInService,
      1,
      "this facility already has only one physical slot",
    );
    assert.ok(
      quote.after.recoveryTicks < quote.before.recoveryTicks,
      "future return cycles are quicker",
    );
    assert.equal(core.renewServiceFacilityAsset(quote).ok, true);
    assert.deepEqual(core.serviceVehicles.getVehicle(ambulance.id), recovering);
    assert.equal(
      core.serviceVehicles.availableVehicleIds(clinic.id).length,
      0,
      "the current restock must still finish",
    );
    assert.equal(core.serviceVehicles.listVehicles().length, vehicles.length);
  });

  test("the frozen V7 oracle keeps its legacy service-job lifecycle on demolition", () => {
    const core = new LegacySimulationCore({ terrain: flatTerrain(), seed: 21 });
    const target = home("legacy-service-target", 12, 6);
    core.buildings.restore([target]);
    const jobId = core.serviceDispatch.createJob(
      "garbage_collection",
      target.id,
      core.clock.tick,
      0.25,
    );
    core.serviceDispatch.cancelJob(jobId, core.clock.tick + 1);

    assert.equal(core.bulldozeAt(target.x, target.y).kind, "building");
    assert.equal(
      core.serviceDispatch.getJob(jobId)?.status,
      "failed",
      "the V7 oracle remains unchanged by live-core service cleanup",
    );
  });

  test("building removal clears terminal service jobs that can no longer be hydrated", () => {
    const { core } = stationCity();
    const target = home("orphaned-service-target", 12, 6);
    core.buildings.restore([target]);
    const jobId = core.serviceDispatch.createJob(
      "garbage_collection",
      target.id,
      core.clock.tick,
      0.25,
    );
    assert.equal(
      core.serviceDispatch.cancelJob(jobId, core.clock.tick + 1),
      true,
    );
    const incidentId = core.incidents.createIncident(
      "fire",
      target,
      0.4,
      core.clock.tick,
      core.serviceDispatch,
    );
    const incident = core.incidents.getIncident(incidentId);
    assert.ok(incident);
    const incidentJobId = incident.serviceJobId;
    const vehicles = core.serviceVehicles.listVehicles();
    assert.ok(vehicles.length > 0);
    const vehicleId = vehicles[0]!.id;
    core.serviceVehicles.restore(
      vehicles.map((vehicle) =>
        vehicle.id === vehicleId
          ? { ...vehicle, currentJobId: incidentJobId, state: "outbound" }
          : vehicle,
      ),
    );
    core.wasteCollection.restore(
      [
        {
          buildingId: target.id,
          currentCollectibleWaste: 4,
          wasteGenerationRate: 1,
          lastCollectionTick: 0,
          missedCollectionCount: 0,
        },
      ],
      0,
      0,
      [[jobId, 3]],
      [[target.id, jobId]],
    );

    assert.deepEqual(core.bulldozeAt(target.x, target.y), {
      ok: true,
      kind: "building",
    });
    assert.equal(
      core.serviceDispatch.getJob(jobId),
      undefined,
      "a terminal job for a demolished target is removed before the next save",
    );
    assert.equal(core.serviceDispatch.getJob(incidentJobId), undefined);
    assert.equal(core.incidents.getIncident(incidentId), undefined);
    assert.equal(
      core.serviceVehicles.getVehicle(vehicleId)?.currentJobId,
      null,
    );
    assert.equal(core.serviceVehicles.getVehicle(vehicleId)?.state, "idle");
    assert.equal(core.wasteCollection.getBuildingWaste(target.id), undefined);
    assert.deepEqual(core.wasteCollection.snapshot().jobCargo, []);
    assert.deepEqual(core.wasteCollection.snapshot().jobAssignments, []);
    assert.equal(
      core.wasteCollection.snapshot().processingQueue,
      3,
      "cargo from the demolished target returns to the processing queue",
    );
  });

  test("CIV-01 civic hiring distinguishes regional and resident employees", () => {
    const { core, stationId } = stationCity();
    core.civicInstitutions.syncFacilities();
    const view = () =>
      core.civicInstitutions.view(core.services.getFacility(stationId)!);
    assert.equal(view().residentStaff, 0);
    assert.equal(view().regionalStaff, 6);
    core.civicInstitutions.advance(0, { unemployedResidents: 4 });
    assert.equal(view().residentStaff, 3);
    assert.equal(view().regionalStaff, 6);
    core.civicInstitutions.advance(25, { unemployedResidents: 1 });
    assert.equal(view().residentStaff, 4);
    assert.equal(view().staff, view().residentStaff + view().regionalStaff);
  });

  test("CIV-01 resident civic staffing contracts when the workforce disappears", () => {
    const { core, stationId } = stationCity();
    core.civicInstitutions.advance(0, {
      unemployedResidents: 10,
      residents: 100,
    });
    assert.equal(
      core.civicInstitutions.view(core.services.getFacility(stationId)!)
        .residentStaff,
      3,
    );
    core.civicInstitutions.advance(1, { unemployedResidents: 0, residents: 0 });
    const view = core.civicInstitutions.view(
      core.services.getFacility(stationId)!,
    );
    assert.equal(view.residentStaff, 0);
    assert.equal(view.regionalStaff, 6);
    assert.equal(view.staff, 6);
  });

  test("CIV-01 removes departed facilities before reconciling remaining resident staff", () => {
    const { core, stationId } = stationCity();
    assert.equal(core.placeServiceFacility("police_station", 5, 7).ok, true);
    const other = core.services.getAt(5, 7)!;
    core.civicInstitutions.advance(0, {
      unemployedResidents: 6,
      residents: 100,
    });
    assert.equal(core.civicInstitutions.view(other).residentStaff, 3);
    core.services.restore(
      core.services.listFacilities().filter((f) => f.id !== stationId),
      core.services.fundingSnapshot(),
      core.services.getNextId(),
      core.services.getFiscalPaymentRatio(),
    );
    core.civicInstitutions.advance(1, { unemployedResidents: 0, residents: 6 });
    assert.equal(core.civicInstitutions.view(other).residentStaff, 3);
    assert.equal(core.civicInstitutions.residentStaffTotal(), 3);
  });

  test("CIV-01 cannot hire more residents than the current workforce", () => {
    const { core } = stationCity();
    core.civicInstitutions.advance(0, {
      unemployedResidents: 10,
      residents: 2,
    });
    assert.equal(core.civicInstitutions.residentStaffTotal(), 1);
  });

  test("CIV-01 restoration discards resident staff for removed facilities", () => {
    const { core, stationId } = stationCity();
    core.civicInstitutions.advance(0, {
      unemployedResidents: 6,
      residents: 100,
    });
    const snapshot = { ...core.civicInstitutions.snapshot(), facilities: [] };
    core.services.restore(
      [],
      core.services.fundingSnapshot(),
      core.services.getNextId(),
      core.services.getFiscalPaymentRatio(),
    );
    core.civicInstitutions.restore(snapshot);
    assert.equal(core.civicInstitutions.residentStaffTotal(), 0, stationId);
  });

  test("CIV-01 rollback restores resident and regional staffing attribution", () => {
    const { core, stationId } = stationCity();
    core.civicInstitutions.advance(0, {
      unemployedResidents: 10,
      residents: 100,
    });
    const before = core.civicInstitutions.residentStaffSnapshot();
    const checkpoint = captureAuthoritativeTransactionCheckpoint(core);
    core.civicInstitutions.advance(1, { unemployedResidents: 0, residents: 0 });
    restoreAuthoritativeTransactionCheckpoint(core, checkpoint);
    assert.deepEqual(core.civicInstitutions.residentStaffSnapshot(), before);
    assert.equal(
      core.civicInstitutions.view(core.services.getFacility(stationId)!)
        .residentStaff,
      3,
    );
  });

  test("CIV-01 employment updates on a civic shift between production cycles", () => {
    const { core, stationId } = stationCity();
    core.buildings.restore(
      Array.from({ length: 10 }, (_, i) => home(`civic-home:${i}`, i + 10, 7)),
    );
    core.population.restore(100);
    let observed = false;
    for (let i = 0; i < 175; i++) {
      const before = core.civicInstitutions.view(
        core.services.getFacility(stationId)!,
      ).residentStaff;
      core.step(1);
      const after = core.civicInstitutions.view(
        core.services.getFacility(stationId)!,
      ).residentStaff;
      if (after > before && core.clock.tick % 50 !== 0) {
        assert.equal(core.employmentSnapshot.employed, after);
        assert.equal(
          core.employmentSnapshot.employed + core.employmentSnapshot.unemployed,
          core.employmentSnapshot.workforce,
        );
        observed = true;
        break;
      }
    }
    assert.ok(observed, "a between-cycle resident hiring shift occurred");
  });

  test("CIV-01 save continuation preserves staffing and labor cadence", () => {
    const { core, stationId } = stationCity();
    core.buildings.restore(
      Array.from({ length: 10 }, (_, i) => home(`civic-home:${i}`, i + 10, 7)),
    );
    core.population.restore(100);
    core.step(76);
    assert.ok(
      core.civicInstitutions.view(core.services.getFacility(stationId)!)
        .residentStaff > 0,
    );
    const restored = hydrateCore(structuredClone(serializeCore(core)));
    for (let i = 0; i < 80; i++) {
      core.step(1);
      restored.step(1);
      assert.deepEqual(
        serializeCore(restored),
        serializeCore(core),
        `continuation tick ${core.clock.tick}`,
      );
    }
  });

  test("CIV-01 civic and private jobs share the same resident workforce", () => {
    const firm: Firm = {
      id: "firm:1",
      buildingId: "shop",
      zone: "commercial",
      archetype: "retail_local",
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
    };
    const market = new SkilledLaborMarket({
      pools: () => [{ id: "home", x: 0, y: 0, lower: 0, middle: 0, upper: 10 }],
      firmCell: () => ({ x: 0, y: 0 }),
      sectorOf: () => "retail",
      civicResidentStaff: () => 6,
    });
    const allocation = market.allocateDetailed([firm], 20, {
      accessibility: 1,
      utilityRatio: 1,
      tick: 50,
    });
    assert.equal(allocation.filledByFirm["firm:1"], 4);
    assert.equal(allocation.snapshot.workforce, 10);
    assert.equal(allocation.snapshot.employed, 10);
    assert.equal(allocation.snapshot.unemployed, 0);
    assert.equal(allocation.snapshot.totalJobs, 16);
    assert.equal(allocation.snapshot.vacancies, 6);
  });

  test("CIV-01 load baseline detects resident staffing layoffs after workforce contraction", () => {
    let residentStaff = 6;
    const market = new SkilledLaborMarket({
      pools: () => [],
      firmCell: () => undefined,
      sectorOf: () => "retail",
      civicResidentStaff: () => residentStaff,
    });
    market.allocateDetailed([], 20, {
      accessibility: 1,
      utilityRatio: 1,
      tick: 50,
    });
    market.adoptCivicBaseline();
    residentStaff = 0;

    assert.equal(
      market.requiresReallocation(0),
      true,
      "the next labor tick must account for layoffs reconciled after loading",
    );
  });

  test("CIV-01 resident civic employees count in the city workforce without private jobs", () => {
    const { core, stationId } = stationCity();
    core.buildings.restore(
      Array.from({ length: 10 }, (_, i) => home(`civic-home:${i}`, i + 10, 7)),
    );
    core.population.restore(100);
    core.step(150);
    const staff = core.civicInstitutions.view(
      core.services.getFacility(stationId)!,
    ).staff;
    assert.ok(
      staff > 6,
      "resident recruitment adds to the regional opening crew",
    );
    assert.equal(
      core.employmentSnapshot.totalJobs,
      staff - 6,
      JSON.stringify({
        population: core.population.population,
        employment: core.employmentSnapshot,
        civic: core.civicInstitutions.residentStaffSnapshot(),
      }),
    );
    assert.equal(core.employmentSnapshot.employed, staff - 6);
    assert.equal(
      core.employmentSnapshot.employed + core.employmentSnapshot.unemployed,
      core.employmentSnapshot.workforce,
    );
  });

  test("CIV-01 registers a civic employment consistency invariant", () => {
    const { core } = stationCity();
    core.step(50);
    const invariant = core.kernel.invariants
      .list()
      .find((item) => item.id === "civic-employment-consistent");
    assert.ok(invariant);
    assert.equal(invariant.cadence.every, 50);
    const context = {
      tick: core.clock.tick,
      commands: core.kernel.commands,
      events: core.kernel.events,
      random: core.kernel.random,
      snapshots: core.kernel.snapshots,
    };
    assert.doesNotThrow(() => invariant.check(context));
    const employmentBefore = core.employmentSnapshot;
    core.employmentSnapshot = {
      ...employmentBefore,
      employed: employmentBefore.employed + 1,
    };
    assert.throws(
      () => invariant.check(context),
      /civic employment inconsistent/,
    );
    core.employmentSnapshot = employmentBefore;
  });

  test("4R: facility capacity and vehicles cannot exist without staff, and scale with staffing", () => {
    const { core, stationId } = stationCity();
    const opening = core.civicInstitutions.view(
      core.services.getFacility(stationId)!,
    );
    assert.equal(
      opening.staff,
      6,
      "a new station opens with its regional opening crew",
    );
    withStaff(core, stationId, 0);
    assert.equal(core.services.effectiveCapacity(stationId), 0);
    assert.equal(core.services.activeVehicleCount(stationId), 0);
    assert.equal(core.serviceVehicles.availableVehicleIds(stationId).length, 0);
    withStaff(core, stationId, 4);
    const partial = core.services.effectiveCapacity(stationId);
    assert.equal(core.services.activeVehicleCount(stationId), 1);
    withStaff(core, stationId, 12);
    assert.ok(core.services.effectiveCapacity(stationId) > partial);
    assert.equal(core.services.activeVehicleCount(stationId), 2);
    assert.ok(core.services.fundingEffectiveness("fire") > 0.99);
  });

  test("4R: hiring is bounded by the labor pool and funding; maintenance budget drives condition", () => {
    const { core, stationId } = stationCity();
    const station = () =>
      core.civicInstitutions.view(core.services.getFacility(stationId)!);
    for (let shift = 0; shift < 10; shift++)
      core.civicInstitutions.advance(shift * 25, { unemployedResidents: 0 });
    assert.equal(
      station().staff,
      6,
      "without unemployed residents only the regional share can be recruited",
    );
    for (let shift = 10; shift < 20; shift++)
      core.civicInstitutions.advance(shift * 25, { unemployedResidents: 500 });
    assert.equal(
      station().staff,
      12,
      "a local labor pool fills the funded target",
    );
    core.setServiceFunding("fire", 150);
    for (let shift = 20; shift < 30; shift++)
      core.civicInstitutions.advance(shift * 25, { unemployedResidents: 500 });
    assert.equal(
      station().staff,
      15,
      "overfunding staffs up to 125% of the requirement",
    );

    core.setServiceFunding("fire", 50);
    for (let shift = 30; shift < 230; shift++)
      core.civicInstitutions.advance(shift * 25, { unemployedResidents: 500 });
    const neglected = station();
    assert.equal(neglected.staff, 6);
    assert.ok(
      neglected.condition < 90,
      `condition ${neglected.condition} should decay when underfunded`,
    );
    assert.ok(neglected.fleetCondition < 40);
    assert.ok(
      neglected.vehiclesInService < 2,
      "a worn-out fleet takes vehicles out of service",
    );
    assert.ok(
      ["staff", "condition", "fleet"].includes(neglected.limitingFactor),
    );
  });

  test("4R: staffing measurably changes dispatch outcomes and a unit is never double-booked", () => {
    const run = (staff: number) => {
      const { core, stationId } = stationCity();
      withStaff(core, stationId, staff);
      const targets: Building[] = [16, 18, 20].map((x, index) => ({
        id: `b${index}`,
        lotId: `l${index}`,
        x,
        y: 9,
        zone: "residential",
        definitionId: "residential_fixture",
        status: "occupied",
        constructionStartedTick: 0,
        completionTick: 0,
      }));
      for (const target of targets)
        core.serviceDispatch.createJob("fire_response", target.id, 1, 0.8);
      core.transportationGraph.rebuildIfNeeded(core.roads);
      core.serviceDispatch.assignWaiting(
        targets,
        core.services,
        core.serviceVehicles,
        core.transportationGraph,
        core.pathfinding,
        (edge) => edge.freeFlowTicks,
        1,
      );
      const assigned = core.serviceDispatch
        .listJobs()
        .filter((job) => job.assignedVehicleId);
      return {
        assigned,
        vehicles: core.services.activeVehicleCount(stationId),
        turnaround: core.services.fundingEffectiveness("fire"),
      };
    };
    const thin = run(4);
    const full = run(12);
    assert.equal(thin.assigned.length, 1, "one crewed engine answers one call");
    assert.equal(full.assigned.length, 2);
    for (const result of [thin, full]) {
      const units = result.assigned.map((job) => job.assignedVehicleId);
      assert.equal(
        new Set(units).size,
        units.length,
        "no unit is assigned to two incidents",
      );
      assert.ok(units.length <= result.vehicles);
    }
    assert.ok(
      full.turnaround > thin.turnaround,
      "better staffing shortens dispatch turnaround",
    );
  });

  test("4R: hospitals are healthcare institutions with beds, staff and an ambulance fleet", () => {
    const core = new SimulationCore({
      terrain: flatTerrain(),
      startingFunds: 2_000_000,
      seed: 22,
    });
    core.buildRoad(
      Array.from({ length: 10 }, (_, i) => ({ x: i + 2, y: 8 })),
      "local",
    );
    assert.equal(core.placeServiceFacility("hospital", 5, 7).ok, true);
    const hospital = core.services.listFacilities()[0]!;
    assert.equal(hospital.department, "healthcare");
    const view = core.civicInstitutions.view(hospital);
    assert.equal(view.physicalCapacity, 80);
    assert.equal(view.fleetSize, 3);
    assert.ok(view.vehiclesInService >= 1);
  });

  test("4R: from zero staff one shift hires exactly three commuters, and commuters alone stop at half the requirement", () => {
    const { core, stationId } = stationCity();
    withStaff(core, stationId, 0);
    const staff = () =>
      core.civicInstitutions.view(core.services.getFacility(stationId)!).staff;
    assert.equal(staff(), 0);
    assert.equal(
      core.civicInstitutions.advance(0, { unemployedResidents: 0 }),
      true,
    );
    assert.equal(
      staff(),
      3,
      "the regional commuter allowance alone hires the per-shift maximum of three",
    );
    assert.equal(
      core.civicInstitutions.advance(25, { unemployedResidents: 0 }),
      true,
    );
    assert.equal(staff(), 6);
    assert.equal(
      core.civicInstitutions.advance(50, { unemployedResidents: 0 }),
      true,
    );
    assert.equal(
      staff(),
      6,
      "commuters alone never exceed half the required staff (6 of 12)",
    );
  });

  test("4R: fleet condition 39 takes half (rounded down) out of service, 40 does not — exact counts for fleets of one, two and three", () => {
    const { core, stationId } = stationCity();
    const station = () =>
      core.civicInstitutions.view(core.services.getFacility(stationId)!);
    withStaff(core, stationId, 12, 100, 40);
    assert.equal(station().fleetSize, 2);
    assert.equal(
      station().vehiclesInService,
      2,
      "at 40% the whole crewed fleet is in service",
    );
    withStaff(core, stationId, 12, 100, 39);
    assert.equal(
      station().vehiclesInService,
      1,
      "below 40% floor(2/2) of a two-vehicle fleet is out of service",
    );

    const hospitalCity = new SimulationCore({
      terrain: flatTerrain(),
      startingFunds: 2_000_000,
      seed: 22,
    });
    hospitalCity.buildRoad(
      Array.from({ length: 10 }, (_, i) => ({ x: i + 2, y: 8 })),
      "local",
    );
    assert.equal(hospitalCity.placeServiceFacility("hospital", 5, 7).ok, true);
    const hospitalId = hospitalCity.services.listFacilities()[0]!.id;
    const hospital = () =>
      hospitalCity.civicInstitutions.view(
        hospitalCity.services.getFacility(hospitalId)!,
      );
    withStaff(hospitalCity, hospitalId, 40, 100, 40);
    assert.equal(hospital().fleetSize, 3);
    assert.equal(
      hospital().vehiclesInService,
      3,
      "at 40% all three ambulances are in service",
    );
    withStaff(hospitalCity, hospitalId, 40, 100, 39);
    assert.equal(
      hospital().vehiclesInService,
      2,
      "below 40% floor(3/2) of three ambulances is out of service, leaving two",
    );

    const clinicCity = new SimulationCore({
      terrain: flatTerrain(),
      startingFunds: 2_000_000,
      seed: 22,
    });
    clinicCity.buildRoad(
      Array.from({ length: 10 }, (_, i) => ({ x: i + 2, y: 8 })),
      "local",
    );
    assert.equal(clinicCity.placeServiceFacility("clinic", 5, 7).ok, true);
    const clinicId = clinicCity.services.listFacilities()[0]!.id;
    const clinic = () =>
      clinicCity.civicInstitutions.view(
        clinicCity.services.getFacility(clinicId)!,
      );
    withStaff(clinicCity, clinicId, 14, 100, 40);
    assert.equal(clinic().fleetSize, 1);
    assert.equal(
      clinic().vehiclesInService,
      1,
      "at 40% the single ambulance is in service",
    );
    withStaff(clinicCity, clinicId, 14, 100, 39);
    assert.equal(
      clinic().vehiclesInService,
      1,
      "below 40% floor(1/2) is zero, so a single-vehicle clinic keeps its ambulance",
    );
  });

  test("4R performance budget: views are cached between shifts and recomputed at most once per facility per shift", () => {
    const { core, stationId } = stationCity();
    assert.equal(core.placeServiceFacility("police_station", 5, 7).ok, true);
    assert.equal(core.placeServiceFacility("clinic", 7, 7).ok, true);
    core.civicInstitutions.syncFacilities();
    const institutions = core.civicInstitutions;
    const facilities = core.services.listFacilities();
    assert.equal(facilities.length, 3);
    assert.equal(facilities[0]!.id, stationId);

    // Recorded Phase 4R performance budget (tests/kernel-performance-evidence.md):
    // deterministic work counts through the public view() API, never wall-clock.
    // A counting wrapper on the public method observes every call, including
    // internal callers (effectiveCapacity, departmentEffectiveness), because
    // they dispatch through this.view. A new returned object is one view
    // computation; a repeated identical object is a cache hit.
    const started = performance.now();
    const originalView = institutions.view.bind(institutions);
    let viewCalls = 0;
    let computations = 0;
    const seenByFacility = new Map<string, Set<object>>();
    institutions.view = (facility) => {
      viewCalls++;
      const view = originalView(facility);
      let seen = seenByFacility.get(facility.id);
      if (!seen) {
        seen = new Set<object>();
        seenByFacility.set(facility.id, seen);
      }
      if (!seen.has(view)) {
        seen.add(view);
        computations++;
      }
      return view;
    };
    const viewOf = (facilityId: string) =>
      institutions.view(core.services.getFacility(facilityId)!);
    const repeatViews = (ids: readonly string[], rounds: number) => {
      const firstById = new Map<string, object>();
      for (let round = 0; round < rounds; round++) {
        for (const id of ids) {
          const view = viewOf(id);
          const first = firstById.get(id);
          if (first === undefined) firstById.set(id, view);
          else
            assert.strictEqual(
              view,
              first,
              `${id} view must be the cached object between shifts`,
            );
        }
      }
      return firstById;
    };

    // Epoch A (opening crews, before any shift): one computation per facility.
    const idsA = facilities.map((facility) => facility.id);
    const epochA = repeatViews(idsA, 10);
    assert.equal(
      computations,
      3,
      "one view computation per facility before the first shift",
    );
    assert.ok(
      computations <= idsA.length,
      "view computations exceed one per facility",
    );
    assert.equal(viewCalls, 30);
    // Internal readers share the same cache: no new computations.
    for (const id of idsA) {
      assert.equal(
        core.services.effectiveCapacity(id),
        viewOf(id).effectiveCapacity,
      );
    }
    assert.equal(
      core.services.fundingEffectiveness("fire"),
      institutions.departmentEffectiveness("fire"),
    );
    assert.equal(
      core.services.fundingEffectiveness("fire"),
      institutions.departmentEffectiveness("fire"),
    );
    assert.equal(
      computations,
      3,
      "internal capacity/department readers hit the cached views",
    );
    assert.equal(
      viewCalls,
      37,
      "internal readers plus the comparison views above: 30 + 3 + 3 + 1 department",
    );
    const callsBeforeShift = viewCalls;

    // A due shift invalidates every cached view; the shift itself computes none.
    assert.equal(institutions.advance(0, { unemployedResidents: 0 }), true);
    assert.equal(
      viewCalls,
      callsBeforeShift,
      "the shift advance computes no views",
    );
    const epochB = repeatViews(idsA, 10);
    for (const id of idsA)
      assert.notStrictEqual(
        epochB.get(id),
        epochA.get(id),
        `${id} view must be recomputed after a shift`,
      );
    assert.equal(
      computations,
      6,
      "exactly one recomputation per facility after the shift",
    );
    assert.ok(
      computations - 3 <= idsA.length,
      "view computations exceed one per facility per shift",
    );

    // A non-due advance is not a shift: cached objects survive it.
    assert.equal(institutions.advance(10, { unemployedResidents: 0 }), false);
    for (const id of idsA)
      assert.strictEqual(
        viewOf(id),
        epochB.get(id),
        `${id} view must survive a non-shift advance`,
      );
    assert.equal(computations, 6);

    // The next due shift recomputes exactly once per facility again.
    assert.equal(institutions.advance(25, { unemployedResidents: 0 }), true);
    const epochC = repeatViews(idsA, 10);
    for (const id of idsA)
      assert.notStrictEqual(epochC.get(id), epochB.get(id));
    assert.equal(computations, 9);
    assert.equal(viewCalls, 100);

    // A facility change (placement bumps the facility revision) invalidates
    // the cache even without a shift: the next view is a new object whose
    // values are unchanged, because no record changed.
    assert.equal(core.placeServiceFacility("elementary_school", 9, 7).ok, true);
    const schoolId = core.services
      .listFacilities()
      .map((facility) => facility.id)
      .find((id) => id !== stationId && !idsA.includes(id))!;
    const afterPlacement = viewOf(stationId);
    assert.notStrictEqual(
      afterPlacement,
      epochC.get(stationId),
      "placement must invalidate cached views",
    );
    assert.deepEqual(
      afterPlacement,
      epochC.get(stationId),
      "placement alone changes no institution record",
    );
    // Placement synchronises the service fleet, which reads each existing
    // facility once: three recomputations, then this view is a cache hit.
    assert.equal(
      computations,
      12,
      "placement recomputes each existing facility exactly once",
    );
    assert.equal(viewCalls, 104);
    // Documented exception: a facility placed since the last sync has no
    // record yet, so its opening-crew view is computed per call, not cached.
    assert.notStrictEqual(
      viewOf(schoolId),
      viewOf(schoolId),
      "an unsynced facility view is not cached",
    );
    assert.equal(computations, 14);
    assert.equal(viewCalls, 106);

    // Syncing the new facility creates its record and invalidates once more;
    // from then on the bound is again one computation per facility.
    institutions.syncFacilities();
    const idsD = core.services.listFacilities().map((facility) => facility.id);
    assert.equal(idsD.length, 4);
    const computationsBeforeD = computations;
    const epochD = repeatViews(idsD, 10);
    assert.notStrictEqual(
      epochD.get(stationId),
      afterPlacement,
      "sync after placement must invalidate",
    );
    assert.equal(
      computations - computationsBeforeD,
      4,
      "one computation per facility after the facility change",
    );
    assert.ok(
      computations - computationsBeforeD <= idsD.length,
      "view computations exceed one per facility",
    );
    assert.equal(computations, 18);
    assert.equal(viewCalls, 146);

    // Restoring records is the remaining invalidation path.
    const snapshot = institutions.snapshot();
    const staffBefore = epochD.get(stationId) as { staff: number };
    institutions.restore({
      ...snapshot,
      facilities: snapshot.facilities.map((record) =>
        record.facilityId === stationId
          ? { ...record, staff: record.staff - 1 }
          : record,
      ),
    });
    const afterRestore = viewOf(stationId);
    assert.notStrictEqual(
      afterRestore,
      epochD.get(stationId),
      "restore must invalidate cached views",
    );
    assert.equal(afterRestore.staff, staffBefore.staff - 1);
    assert.equal(computations, 19);
    assert.equal(viewCalls, 147);
    assert.strictEqual(
      viewOf(stationId),
      afterRestore,
      "the restored view is cached again",
    );

    console.log(
      "# CIVIC4R_VIEW_BUDGET",
      JSON.stringify({
        seed: 21,
        facilities: 4,
        viewCalls,
        viewComputations: computations,
        elapsedMs: Number((performance.now() - started).toFixed(2)),
      }),
    );
  });

  test("4R performance budget: checkpoint capture copies civic records without computing views", () => {
    const { core, stationId } = stationCity();
    assert.equal(core.placeServiceFacility("clinic", 5, 7).ok, true);
    core.civicInstitutions.syncFacilities();
    const facilities = core.services.listFacilities();
    assert.equal(facilities.length, 2);
    const institutions = core.civicInstitutions;
    const originalView = institutions.view.bind(institutions);
    let computations = 0;
    const seen = new Set<object>();
    institutions.view = (facility) => {
      const view = originalView(facility);
      if (!seen.has(view)) {
        seen.add(view);
        computations++;
      }
      return view;
    };
    // Prime the view cache so capture runs against warm views.
    for (const facility of facilities) institutions.view(facility);
    const computationsBefore = computations;
    // Recorded Phase 4R checkpoint budget (tests/kernel-performance-evidence.md):
    // capture copies the persisted civic records and computes no derived
    // views, so its civic cost is linear in the facility record count.
    const started = performance.now();
    const captures = 100;
    let checkpoint = captureAuthoritativeTransactionCheckpoint(core);
    for (let i = 1; i < captures; i++)
      checkpoint = captureAuthoritativeTransactionCheckpoint(core);
    const elapsedMs = performance.now() - started;
    assert.equal(
      computations,
      computationsBefore,
      "checkpoint capture computes no civic views",
    );
    assert.deepEqual(checkpoint.civicInstitutions, institutions.snapshot());
    assert.equal(
      checkpoint.civicInstitutions.facilities.length,
      facilities.length,
      "one civic record per facility in the checkpoint",
    );
    assert.deepEqual(
      checkpoint.civicInstitutions.facilities
        .map((record) => record.facilityId)
        .sort(),
      facilities.map((facility) => facility.id).sort(),
    );

    const before = institutions.snapshot();
    institutions.restore({
      ...before,
      facilities: before.facilities.map((record) =>
        record.facilityId === stationId
          ? { ...record, staff: record.staff - 1 }
          : record,
      ),
    });
    assert.notDeepEqual(institutions.snapshot(), before);
    restoreAuthoritativeTransactionCheckpoint(core, checkpoint);
    assert.deepEqual(
      institutions.snapshot(),
      before,
      "checkpoint restore returns the civic records exactly",
    );

    console.log(
      "# CIVIC4R_CHECKPOINT_BUDGET",
      JSON.stringify({
        seed: 21,
        facilities: facilities.length,
        captures,
        elapsedMs: Number(elapsedMs.toFixed(2)),
      }),
    );
  });
}

// ---- 4R.2 healthcare intake and 4R.3 school classrooms.
{
  function institutionCity(
    type: "clinic" | "elementary_school",
    staff: number,
  ): { core: SimulationCore; facilityId: string } {
    const core = new SimulationCore({
      terrain: flatTerrain(),
      startingFunds: 2_000_000,
      seed: 23,
    });
    core.buildRoad(
      Array.from({ length: 12 }, (_, i) => ({ x: i + 2, y: 8 })),
      "local",
    );
    assert.equal(core.placeServiceFacility(type, 5, 7).ok, true);
    const facilityId = core.services.listFacilities()[0]!.id;
    core.civicInstitutions.restore({
      lastShiftTick: -1,
      facilities: [{ facilityId, staff, condition: 100, fleetCondition: 100 }],
    });
    return { core, facilityId };
  }

  test("4R.3: school seats need teachers, and crowded classes lower teaching quality", () => {
    const seats = (staff: number) => {
      const { core, facilityId } = institutionCity("elementary_school", staff);
      const school = core.services.getFacility(facilityId)!;
      return {
        view: core.civicInstitutions.view(school),
        quality: (enrolled: number) =>
          core.civicInstitutions.schoolQuality(school, enrolled),
      };
    };
    assert.equal(seats(0).view.effectiveCapacity, 0, "no teachers, no seats");
    const half = seats(6);
    assert.deepEqual(
      [half.view.classrooms, half.view.teachers, half.view.effectiveCapacity],
      [5, 2, 64],
    );
    const full = seats(12);
    assert.deepEqual(
      [full.view.teachers, full.view.effectiveCapacity],
      [5, 160],
    );
    assert.equal(full.quality(120), 1, "design class size of 24");
    assert.equal(full.quality(160), 0.75, "every class at the maximum of 32");
    assert.ok(
      half.quality(64) < full.quality(64),
      "fewer teachers means bigger classes for the same pupils",
    );
  });

  test("4R.2: patients wait for staffed beds, long waits cut the healthcare outcome, and the queue is bounded", () => {
    const { core, facilityId } = institutionCity("clinic", 14);
    const clinic = core.services.getFacility(facilityId)!;
    assert.equal(core.civicInstitutions.intakeView(clinic).beds, 20);
    for (let i = 0; i < 25; i++)
      assert.equal(
        core.civicInstitutions.admitAmbulancePatient(facilityId, 0, 0),
        true,
      );
    core.civicInstitutions.advanceIntake(0);
    assert.deepEqual(core.civicInstitutions.intakeView(clinic), {
      beds: 20,
      occupiedBeds: 20,
      waitingPatients: 5,
    });
    assert.equal(core.civicInstitutions.healthcareOutcomeFactor(), 1);
    core.civicInstitutions.advanceIntake(100);
    assert.deepEqual(
      core.civicInstitutions.intakeView(clinic),
      { beds: 20, occupiedBeds: 5, waitingPatients: 0 },
      "discharges free beds for the queue",
    );
    assert.ok(core.civicInstitutions.healthcareTotals().recentWaitTicks > 0);
    assert.ok(core.civicInstitutions.healthcareOutcomeFactor() < 1);

    const unstaffed = institutionCity("clinic", 0);
    const empty = unstaffed.core.services.getFacility(unstaffed.facilityId)!;
    unstaffed.core.civicInstitutions.admitAmbulancePatient(
      unstaffed.facilityId,
      0,
      1,
    );
    unstaffed.core.civicInstitutions.advanceIntake(0);
    assert.deepEqual(unstaffed.core.civicInstitutions.intakeView(empty), {
      beds: 0,
      occupiedBeds: 0,
      waitingPatients: 1,
    });
    unstaffed.core.civicInstitutions.advanceIntake(240);
    assert.equal(
      unstaffed.core.civicInstitutions.healthcareTotals().turnedAway,
      1,
      "patients give up after the maximum wait",
    );
    assert.equal(
      unstaffed.core.civicInstitutions.healthcareTotals().waitingPatients,
      0,
    );
    assert.equal(
      unstaffed.core.civicInstitutions.admitAmbulancePatient(
        "service:missing",
        0,
        1,
      ),
      false,
    );
  });

  test("4R.2: walk-in patients arrive each shift in proportion to residents", () => {
    const { core, facilityId } = institutionCity("clinic", 14);
    core.civicInstitutions.advance(0, {
      unemployedResidents: 0,
      residents: 2000,
    });
    const clinic = core.services.getFacility(facilityId)!;
    assert.equal(core.civicInstitutions.intakeView(clinic).waitingPatients, 6);
    core.civicInstitutions.advanceIntake(0);
    assert.equal(core.civicInstitutions.intakeView(clinic).occupiedBeds, 6);
  });

  test("4R.2: the healthcare outcome factor is exactly one half at a smoothed wait of 120 ticks", () => {
    const { core } = institutionCity("clinic", 14);
    const factorAt = (recentWaitTicks: number): number => {
      const snapshot = core.civicInstitutions.snapshot();
      core.civicInstitutions.restore({
        ...snapshot,
        healthcare: {
          stays: [],
          waiting: [],
          admitted: 0,
          turnedAway: 0,
          recentWaitTicks,
        },
      });
      return core.civicInstitutions.healthcareOutcomeFactor();
    };
    assert.equal(factorAt(0), 1);
    assert.equal(factorAt(60), 0.75);
    assert.equal(factorAt(119), 0.504);
    assert.equal(
      factorAt(120),
      0.5,
      "long waits cut the healthcare outcome score by up to half",
    );
    assert.equal(
      factorAt(240),
      0.5,
      "the cut is clamped at half however long the smoothed wait grows",
    );
  });

  test("4R.2: intake is first come first served across waiting groups competing for one staffed bed", () => {
    const { core, facilityId } = institutionCity("clinic", 1);
    const clinic = core.services.getFacility(facilityId)!;
    assert.equal(
      core.civicInstitutions.intakeView(clinic).beds,
      1,
      "one staff member staffs a single clinic bed here",
    );
    assert.equal(
      core.civicInstitutions.admitAmbulancePatient(facilityId, 0, 0),
      true,
      "the earlier group arrives at tick 0",
    );
    assert.equal(
      core.civicInstitutions.admitAmbulancePatient(facilityId, 10, 1),
      true,
      "the later group arrives at tick 10",
    );
    core.civicInstitutions.advanceIntake(10);
    assert.deepEqual(core.civicInstitutions.intakeView(clinic), {
      beds: 1,
      occupiedBeds: 1,
      waitingPatients: 1,
    });
    const healthcare = core.civicInstitutions.snapshot().healthcare!;
    assert.equal(healthcare.admitted, 1);
    assert.equal(
      healthcare.stays[0]!.releaseTick,
      110,
      "the earlier group took the bed (severity 0 stay of 100 ticks from tick 10)",
    );
    assert.equal(
      healthcare.waiting[0]!.arrivedTick,
      10,
      "the later group is still waiting",
    );
    assert.equal(healthcare.waiting[0]!.stayTicks, 300);
  });

  test("4R.2: intake serves by arrivedTick even when a later-arriving group was admitted first", () => {
    const { core, facilityId } = institutionCity("clinic", 1);
    const clinic = core.services.getFacility(facilityId)!;
    assert.equal(
      core.civicInstitutions.intakeView(clinic).beds,
      1,
      "one free bed for the two groups",
    );
    assert.equal(
      core.civicInstitutions.admitAmbulancePatient(facilityId, 10, 1),
      true,
      "the later-arriving group is admitted first",
    );
    assert.equal(
      core.civicInstitutions.admitAmbulancePatient(facilityId, 0, 0),
      true,
      "the earlier-arriving group is admitted second",
    );
    core.civicInstitutions.advanceIntake(10);
    assert.deepEqual(core.civicInstitutions.intakeView(clinic), {
      beds: 1,
      occupiedBeds: 1,
      waitingPatients: 1,
    });
    const healthcare = core.civicInstitutions.snapshot().healthcare!;
    assert.equal(healthcare.admitted, 1);
    assert.equal(
      healthcare.stays[0]!.releaseTick,
      110,
      "the earlier arrival took the bed (severity 0 stay of 100 ticks from tick 10)",
    );
    assert.equal(
      healthcare.waiting[0]!.arrivedTick,
      10,
      "the later arrival is still waiting",
    );
    assert.equal(healthcare.waiting[0]!.stayTicks, 300);

    const tie = institutionCity("clinic", 1);
    const tieClinic = tie.core.services.getFacility(tie.facilityId)!;
    assert.equal(
      tie.core.civicInstitutions.admitAmbulancePatient(tie.facilityId, 5, 0),
      true,
      "first of two same-tick arrivals",
    );
    assert.equal(
      tie.core.civicInstitutions.admitAmbulancePatient(tie.facilityId, 5, 1),
      true,
      "second of two same-tick arrivals",
    );
    tie.core.civicInstitutions.advanceIntake(5);
    assert.deepEqual(tie.core.civicInstitutions.intakeView(tieClinic), {
      beds: 1,
      occupiedBeds: 1,
      waitingPatients: 1,
    });
    const tieHealthcare = tie.core.civicInstitutions.snapshot().healthcare!;
    assert.equal(
      tieHealthcare.stays[0]!.releaseTick,
      105,
      "equal arrival ticks keep insertion order: the first admitted took the bed",
    );
    assert.equal(
      tieHealthcare.waiting[0]!.stayTicks,
      300,
      "the second same-tick arrival is still waiting",
    );
  });

  test("4R.2: a patient with no staffed bed leaves untreated at exactly 240 ticks of waiting, not at 239", () => {
    const { core, facilityId } = institutionCity("clinic", 0);
    const clinic = core.services.getFacility(facilityId)!;
    assert.equal(
      core.civicInstitutions.admitAmbulancePatient(facilityId, 10, 0),
      true,
    );
    core.civicInstitutions.advanceIntake(249); // 239 ticks waited
    assert.equal(
      core.civicInstitutions.intakeView(clinic).waitingPatients,
      1,
      "after 239 ticks the patient is still waiting",
    );
    assert.equal(core.civicInstitutions.healthcareTotals().turnedAway, 0);
    core.civicInstitutions.advanceIntake(250); // 240 ticks waited
    assert.equal(
      core.civicInstitutions.intakeView(clinic).waitingPatients,
      0,
      "at 240 ticks the patient leaves untreated",
    );
    assert.equal(core.civicInstitutions.healthcareTotals().turnedAway, 1);
    assert.equal(core.civicInstitutions.healthcareTotals().admitted, 0);
  });

  test("4R.3: classrooms are one per 24 design seats, and crowding quality is clamped between 24 and 32 pupils per teacher", () => {
    const seats = (staff: number) => {
      const { core, facilityId } = institutionCity("elementary_school", staff);
      const school = core.services.getFacility(facilityId)!;
      return {
        view: core.civicInstitutions.view(school),
        quality: (enrolled: number) =>
          core.civicInstitutions.schoolQuality(school, enrolled),
      };
    };
    const full = seats(12);
    assert.equal(
      full.view.classrooms,
      5,
      "120 design seats / 24 per classroom",
    );
    assert.equal(full.view.teachers, 5);
    assert.equal(
      full.view.effectiveCapacity,
      160,
      "seats are teachers crowded to the 32 maximum (5 x 32), above the 120 design seats",
    );
    const eleven = seats(11);
    assert.equal(
      eleven.view.teachers,
      4,
      "one staff short of full strength loses a classroom teacher",
    );
    assert.equal(
      eleven.view.effectiveCapacity,
      128,
      "4 teachers x 32 maximum seats",
    );
    assert.equal(
      full.quality(119),
      1,
      "below design class size there is no penalty or bonus",
    );
    assert.equal(
      full.quality(120),
      1,
      "24 pupils per teacher is the design class size",
    );
    assert.equal(
      full.quality(140),
      0.875,
      "28 per teacher is halfway from 24 to the 32 maximum",
    );
    assert.equal(
      full.quality(160),
      0.75,
      "32 per teacher is the crowded maximum",
    );
    assert.equal(
      full.quality(200),
      0.75,
      "beyond 32 per teacher the quality cut stays clamped at a quarter",
    );
  });
}

// ---- 4R.4 dispatch chain: triage, scene service, transport, resource recovery.
{
  function oneEngineCity(staff: number): {
    core: SimulationCore;
    stationId: string;
  } {
    const core = new SimulationCore({
      terrain: flatTerrain(),
      startingFunds: 2_000_000,
      seed: 41,
    });
    core.buildRoad(
      Array.from({ length: 20 }, (_, i) => ({ x: i + 2, y: 8 })),
      "local",
    );
    assert.equal(core.placeServiceFacility("fire_station", 3, 7).ok, true);
    const stationId = core.services.listFacilities()[0]!.id;
    core.civicInstitutions.restore({
      lastShiftTick: -1,
      facilities: [
        { facilityId: stationId, staff, condition: 100, fleetCondition: 100 },
      ],
    });
    core.serviceVehicles.syncFleet(core.services);
    core.transportationGraph.rebuildIfNeeded(core.roads);
    return { core, stationId };
  }
  const targets = [home("mild", 12, 9), home("severe", 18, 9)];
  const dispatch = (core: SimulationCore, tick: number) =>
    core.serviceDispatch.assignWaiting(
      targets,
      core.services,
      core.serviceVehicles,
      core.transportationGraph,
      core.pathfinding,
      (edge) => edge.freeFlowTicks,
      tick,
    );
  const runUntil = (
    core: SimulationCore,
    from: number,
    done: () => boolean,
    limit = 400,
  ): number => {
    for (let tick = from; tick < from + limit; tick++) {
      const events = core.serviceVehicles.step(
        core.transportationGraph,
        core.intersections,
        core.pathfinding,
        (edge) => edge.freeFlowTicks,
        tick,
      );
      core.serviceDispatch.applyVehicleEvents(events, tick);
      if (done()) return tick;
    }
    throw new Error("chain did not finish");
  };

  test("4R.4: with one free engine the most severe call is dispatched first", () => {
    const { core } = oneEngineCity(4);
    core.serviceDispatch.createJob("fire_response", "mild", 0, 0.2);
    core.serviceDispatch.createJob("fire_response", "severe", 0, 0.9);
    dispatch(core, 0);
    const assigned = core.serviceDispatch
      .listJobs()
      .filter((job) => job.assignedVehicleId);
    assert.equal(assigned.length, 1);
    assert.equal(assigned[0]!.targetBuildingId, "severe");
  });

  test("4R.4: scene time scales with severity and crew strength; units recover at base before the next call", () => {
    const { core, stationId } = oneEngineCity(12);
    const station = core.services.getFacility(stationId)!;
    const scene = (severity: number) =>
      core.civicInstitutions.sceneServiceTicks(
        station,
        "fire_response",
        severity,
      );
    assert.ok(scene(0.9) > scene(0.2));
    const thin = oneEngineCity(6);
    assert.ok(
      thin.core.civicInstitutions.sceneServiceTicks(
        thin.core.services.getFacility(thin.stationId)!,
        "fire_response",
        0.9,
      ) > scene(0.9),
      "a thin crew works a scene longer",
    );
    assert.ok(
      thin.core.civicInstitutions.recoveryTicks(
        thin.core.services.getFacility(thin.stationId)!,
      ) > core.civicInstitutions.recoveryTicks(station),
    );

    const jobId = core.serviceDispatch.createJob(
      "fire_response",
      "severe",
      0,
      0.9,
    );
    dispatch(core, 0);
    const unit = core.serviceDispatch.getJob(jobId)!.assignedVehicleId!;
    let servicingTicks = 0;
    const completedAt = runUntil(core, 1, () => {
      if (core.serviceVehicles.getVehicle(unit)!.state === "servicing")
        servicingTicks++;
      return core.serviceDispatch.getJob(jobId)!.status === "completed";
    });
    assert.equal(servicingTicks, scene(0.9));
    assert.equal(core.serviceVehicles.getVehicle(unit)!.state, "recovering");
    assert.equal(
      core.serviceVehicles.availableVehicleIds(stationId).includes(unit),
      false,
      "a recovering unit cannot be booked",
    );
    core.serviceVehicles.syncFleet(core.services);
    assert.equal(
      core.serviceVehicles.getVehicle(unit)!.state,
      "recovering",
      "fleet sync does not cut recovery short",
    );

    const restored = hydrateCore(structuredClone(serializeCore(core)));
    assert.equal(
      restored.serviceVehicles.getVehicle(unit)!.state,
      "recovering",
      "recovery persists through a save",
    );
    const readyAt = runUntil(
      core,
      completedAt + 1,
      () => core.serviceVehicles.getVehicle(unit)!.state === "idle",
    );
    assert.equal(
      readyAt - completedAt,
      core.civicInstitutions.recoveryTicks(station),
    );
  });

  test("4R.4: garbage units are exempt from base recovery; emergency units are not", () => {
    // Decision recorded in the 4R audit follow-up (F8): waste trucks keep the
    // legacy loading model and return to service at once after unloading,
    // while emergency fleets restock at base. Pin both halves.
    const { core, stationId } = oneEngineCity(12);
    assert.ok(
      core.civicInstitutions.recoveryTicks(
        core.services.getFacility(stationId)!,
      ) > 0,
      "a fire station restocks its engines at base",
    );
    assert.equal(core.placeServiceFacility("landfill", 9, 7).ok, true);
    const depot = core.services
      .listFacilities()
      .find((facility) => facility.type === "landfill")!;
    assert.equal(depot.department, "garbage");
    assert.equal(
      core.civicInstitutions.recoveryTicks(depot),
      0,
      "a waste truck needs no recovery time",
    );
  });

  test("4R.4: a completed medical response hands its patient to clinic intake through the live tick", () => {
    const core = new SimulationCore({
      terrain: flatTerrain(),
      startingFunds: 2_000_000,
      seed: 41,
    });
    core.buildRoad(
      Array.from({ length: 20 }, (_, i) => ({ x: i + 2, y: 8 })),
      "local",
    );
    assert.equal(core.placeServiceFacility("clinic", 3, 7).ok, true);
    const clinicId = core.services.listFacilities()[0]!.id;
    const clinic = core.services.getFacility(clinicId)!;
    core.civicInstitutions.restore({
      lastShiftTick: -1,
      facilities: [
        {
          facilityId: clinicId,
          staff: 14,
          condition: 100,
          fleetCondition: 100,
        },
      ],
    });
    core.serviceVehicles.syncFleet(core.services);
    core.transportationGraph.rebuildIfNeeded(core.roads);
    // No residents: walk-ins (SimulationCoreBase.advanceCivicInstitutions at
    // LegacySimulationCoreBase tick line 666, before vehicle events) can never
    // add a waiting patient, so any increase is the ambulance hand-off in
    // afterServiceVehicleEvents (SimulationCoreBase.ts:718-726).
    assert.equal(core.population.population, 0);
    assert.equal(core.civicInstitutions.intakeView(clinic).waitingPatients, 0);

    const jobId = core.serviceDispatch.createJob(
      "medical_response",
      "patient",
      0,
      0.9,
    );
    core.serviceDispatch.assignWaiting(
      [home("patient", 18, 9)],
      core.services,
      core.serviceVehicles,
      core.transportationGraph,
      core.pathfinding,
      (edge) => edge.freeFlowTicks,
      0,
    );
    const assigned = core.serviceDispatch.getJob(jobId)!;
    assert.equal(assigned.status, "responding");
    assert.equal(assigned.assignedFacilityId, clinicId);

    let completed = false;
    for (let tick = 0; tick < 400 && !completed; tick++) {
      core.step(1);
      completed = core.serviceDispatch.getJob(jobId)!.status === "completed";
    }
    assert.equal(
      completed,
      true,
      "medical job completes through the live tick",
    );
    // Stopped on the completion tick: advanceIntake (next tick) has not yet
    // moved the hand-off patient into a staffed bed.
    assert.equal(
      core.civicInstitutions.intakeView(clinic).waitingPatients,
      1,
      "returning ambulance hands exactly one patient to intake",
    );
    assert.equal(core.civicInstitutions.healthcareTotals().waitingPatients, 1);
  });

  test("4R.4: crowded twin school lowers the live education ratio at equal enrollment", () => {
    const twin = (staff: number, condition: number) => {
      const core = new SimulationCore({
        terrain: flatTerrain(),
        startingFunds: 2_000_000,
        seed: 23,
      });
      core.buildRoad(
        Array.from({ length: 20 }, (_, i) => ({ x: i + 2, y: 9 })),
        "collector",
      );
      const homes = ["east", "west"].map((id, index) => ({
        ...home(id, 17 + index, 8),
        definitionId: "residential_apartment",
      }));
      core.buildings.restore(homes);
      const placements = homes.map(
        ({ id }) =>
          ({
            buildingId: id,
            band: "middle",
            tenure: "renter",
            residents: 64,
          }) as const,
      );
      core.population.restore(128);
      core.housingRelocation.restoreState({
        ...core.housingRelocation.snapshotState(),
        allocations: placements,
      });
      core.households.restore({
        ...core.households.snapshot(),
        cohorts: placements.map(({ buildingId, band, tenure }) => ({
          buildingId,
          band,
          tenure,
          type: "family",
          households: 16,
          savings: 0,
          debt: 0,
        })),
      });
      assert.equal(
        core.placeServiceFacility("elementary_school", 6, 8).ok,
        true,
      );
      const schoolId = core.services.listFacilities()[0]!.id;
      const school = core.services.getFacility(schoolId)!;
      // lastShiftTick 0 freezes staffing/condition until tick 25; the service
      // loop (demand and education) runs on ticks divisible by 10.
      core.civicInstitutions.restore({
        lastShiftTick: 0,
        facilities: [
          { facilityId: schoolId, staff, condition, fleetCondition: 100 },
        ],
      });
      core.step(10);
      return { core, school, snapshot: core.educationSnapshot };
    };
    // Same department effectiveness (0.5) in both twins, so only the
    // EducationSystem school-quality wiring (SimulationCoreBase.schoolQualityModel
    // at LegacySimulationCoreBase.ts:891-899) can separate the ratios.
    const full = twin(12, 0);
    const crowded = twin(6, 100);
    assert.equal(full.snapshot.eligibleStudents, 64);
    assert.equal(crowded.snapshot.eligibleStudents, 64);
    assert.equal(full.snapshot.enrolledStudents, 64);
    assert.equal(
      crowded.snapshot.enrolledStudents,
      64,
      "equal enrollment in both twins",
    );
    assert.equal(full.core.civicInstitutions.view(full.school).teachers, 5);
    assert.equal(
      crowded.core.civicInstitutions.view(crowded.school).teachers,
      2,
      "same pupils, fewer teachers",
    );
    assert.ok(
      crowded.snapshot.educationServiceRatio <
        full.snapshot.educationServiceRatio,
      "crowding lowers the live educationServiceRatio",
    );
    assert.ok(
      Math.abs(
        crowded.snapshot.educationServiceRatio -
          full.snapshot.educationServiceRatio * 0.75,
      ) < 1e-9,
      "only teaching quality differs: 32-pupil classes score 0.75 against the design class size",
    );
  });
}

// ---- 4R.5 linked waste logistics.
{
  function wasteCity(
    types: ReadonlyArray<"landfill" | "recycling_center">,
    staff = 12,
  ): { core: SimulationCore; ids: string[] } {
    const core = new SimulationCore({
      terrain: flatTerrain(),
      startingFunds: 2_000_000,
      seed: 43,
    });
    core.buildRoad(
      Array.from({ length: 24 }, (_, i) => ({ x: i + 2, y: 8 })),
      "local",
    );
    types.forEach((type, index) =>
      assert.equal(core.placeServiceFacility(type, 4 + index * 4, 7).ok, true),
    );
    const ids = core.services.listFacilities().map((facility) => facility.id);
    core.civicInstitutions.restore({
      lastShiftTick: -1,
      facilities: ids.map((facilityId) => ({
        facilityId,
        staff,
        condition: 100,
        fleetCondition: 100,
      })),
    });
    return { core, ids };
  }

  test("4R.5: each facility processes only its own intake, at its staffed rate", () => {
    const { core, ids } = wasteCity(["landfill", "landfill"]);
    core.civicInstitutions.restore({
      lastShiftTick: -1,
      facilities: [
        { facilityId: ids[0]!, staff: 0, condition: 100, fleetCondition: 100 },
        { facilityId: ids[1]!, staff: 8, condition: 100, fleetCondition: 100 },
      ],
    });
    assert.equal(core.civicInstitutions.deliverWaste(ids[0]!, 30), true);
    assert.equal(core.civicInstitutions.deliverWaste(ids[1]!, 30), true);
    assert.equal(
      core.civicInstitutions.processWaste(),
      30,
      "the unstaffed depot processes nothing",
    );
    const unstaffed = core.civicInstitutions.wasteView(
      core.services.getFacility(ids[0]!)!,
    );
    assert.equal(unstaffed.intake, 30);
    assert.equal(
      core.civicInstitutions.wasteView(core.services.getFacility(ids[1]!)!)
        .landfillUsed,
      30,
    );
    assert.equal(
      core.wasteCollection.totalBacklog() >= 30,
      true,
      "unprocessed intake counts as backlog",
    );
  });

  test("4R.5: recycling diverts 60% and its residue is hauled to a landfill with room", () => {
    const { core, ids } = wasteCity(["recycling_center", "landfill"]);
    const [recycler, depot] = ids.map((id) => core.services.getFacility(id)!);
    core.civicInstitutions.deliverWaste(recycler!.id, 50);
    core.civicInstitutions.processWaste();
    assert.ok(
      Math.abs(core.civicInstitutions.wasteTotals().recycled - 30) < 1e-9,
    );
    assert.ok(
      Math.abs(core.civicInstitutions.wasteView(recycler!).residue - 14) < 1e-9,
      "20 residue, 6 hauled this tick",
    );
    for (let tick = 0; tick < 10; tick++) core.civicInstitutions.processWaste();
    assert.ok(core.civicInstitutions.wasteView(recycler!).residue < 1e-9);
    assert.ok(
      Math.abs(core.civicInstitutions.wasteView(depot!).landfillUsed - 20) <
        1e-9,
    );
    assert.ok(core.civicInstitutions.queuedWaste() < 1e-9);

    const alone = wasteCity(["recycling_center"]);
    alone.core.civicInstitutions.deliverWaste(alone.ids[0]!, 50);
    for (let tick = 0; tick < 10; tick++)
      alone.core.civicInstitutions.processWaste();
    assert.ok(
      Math.abs(alone.core.civicInstitutions.queuedWaste() - 20) < 1e-9,
      "without a landfill the residue piles up",
    );
  });

  test("4R.5: a full landfill stops accepting and transfers its intake to a depot with room", () => {
    const { core, ids } = wasteCity(["landfill", "landfill"]);
    const snapshot = core.civicInstitutions.snapshot();
    core.civicInstitutions.restore({
      ...snapshot,
      waste: {
        facilities: [
          { facilityId: ids[0]!, intake: 0, residue: 0, landfillUsed: 150_000 },
        ],
        recycled: 0,
        landfilled: 150_000,
      },
    });
    core.civicInstitutions.deliverWaste(ids[0]!, 12);
    core.civicInstitutions.processWaste();
    core.civicInstitutions.processWaste();
    const [full, open] = ids.map((id) =>
      core.civicInstitutions.wasteView(core.services.getFacility(id)!),
    );
    assert.equal(full!.landfillUsed, 150_000);
    assert.equal(full!.intake, 0);
    assert.equal(
      open!.landfillUsed,
      6,
      "hauled 6 per tick and landfilled on arrival",
    );
    assert.equal(open!.intake, 6);
    assert.throws(
      () =>
        core.civicInstitutions.restore({
          ...snapshot,
          waste: {
            facilities: [
              {
                facilityId: ids[0]!,
                intake: 0,
                residue: 0,
                landfillUsed: 150_001,
              },
            ],
            recycled: 0,
            landfilled: 0,
          },
        }),
      /landfillUsed/,
    );
  });
}

// ---- 4R kernel invariant: civic-institutions-consistent.
{
  type DeepMutable<T> = T extends readonly unknown[]
    ? DeepMutable<T[number]>[]
    : T extends object
      ? { -readonly [K in keyof T]: DeepMutable<T[K]> }
      : T;

  function operatingCity(): SimulationCore {
    const core = new SimulationCore({
      terrain: flatTerrain(),
      startingFunds: 2_000_000,
      seed: 24,
    });
    core.buildRoad(
      Array.from({ length: 22 }, (_, i) => ({ x: i + 2, y: 9 })),
      "collector",
    );
    core.buildings.restore([
      home("home-a", 18, 8),
      home("home-b", 20, 8),
      { ...home("shop", 16, 8), zone: "commercial" },
    ]);
    core.population.restore(120);
    core.transportationGraph.rebuildIfNeeded(core.roads);
    assert.equal(core.placeUtility("power", 21, 8).ok, true);
    assert.equal(core.placeUtility("water", 22, 8).ok, true);
    for (const [type, x] of [
      ["fire_station", 3],
      ["police_station", 5],
      ["clinic", 7],
      ["hospital", 9],
      ["elementary_school", 11],
      ["landfill", 13],
      ["recycling_center", 15],
    ] as const) {
      assert.equal(
        core.placeServiceFacility(type, x, 8).ok,
        true,
        `${type} placed`,
      );
    }
    core.step(300);
    return core;
  }

  function consistencyInput(
    core: SimulationCore,
  ): CivicInstitutionsConsistencyInput {
    const facilities = core.services.listFacilities();
    // Snapshot first: it syncs one record per placed facility, which the views then read.
    const institutions = core.civicInstitutions.snapshot();
    return {
      facilities,
      institutions,
      views: facilities.map((facility) =>
        core.civicInstitutions.view(facility),
      ),
      vehicles: core.serviceVehicles.listVehicles(),
      jobs: core.serviceDispatch.listJobs(),
      schoolEnrollment: facilities
        .filter((facility) => facility.department === "education")
        .map((facility) => ({
          facilityId: facility.id,
          enrolled: core.education.enrolledAt(facility.id),
        })),
    };
  }

  let live:
    | { core: SimulationCore; input: CivicInstitutionsConsistencyInput }
    | undefined;
  function operating(): {
    core: SimulationCore;
    input: CivicInstitutionsConsistencyInput;
  } {
    live ??= (() => {
      const core = operatingCity();
      return { core, input: consistencyInput(core) };
    })();
    return live;
  }

  function corruptedInput(): DeepMutable<CivicInstitutionsConsistencyInput> {
    return structuredClone(
      operating().input,
    ) as DeepMutable<CivicInstitutionsConsistencyInput>;
  }

  function ensureTwoJobs(
    input: DeepMutable<CivicInstitutionsConsistencyInput>,
  ): void {
    const jobs = input.jobs as Array<{
      id: string;
      status: string;
      assignedVehicleId?: string;
      assignedFacilityId?: string;
    }>;
    assert.ok(
      jobs.length > 0,
      "operating city must have service jobs to clone",
    );
    while (jobs.length < 2)
      jobs.push({ ...jobs[0]!, id: `${jobs[0]!.id}-clone-${jobs.length}` });
  }

  function ensureWaitingGroup(
    input: DeepMutable<CivicInstitutionsConsistencyInput>,
  ): void {
    const healthcare = input.institutions.healthcare!;
    if (healthcare.waiting.length === 0 && healthcare.stays.length === 0) {
      const clinic = input.facilities.find(
        (facility) => facility.department === "healthcare",
      )!;
      healthcare.waiting.push({
        facilityId: clinic.id,
        patients: 1,
        arrivedTick: 0,
        stayTicks: 50,
      });
    }
  }

  function ensureWasteRecord(
    input: DeepMutable<CivicInstitutionsConsistencyInput>,
  ): void {
    const waste = input.institutions.waste!;
    if (waste.facilities.length === 0) {
      const depot = input.facilities.find(
        (facility) => facility.type === "landfill",
      )!;
      waste.facilities.push({
        facilityId: depot.id,
        intake: 0,
        residue: 0,
        landfillUsed: 0,
      });
    }
  }

  test("4R invariant: civic-institutions-consistent is registered on the live core only and passes while services operate", () => {
    const { core, input } = operating();
    const invariant = core.kernel.invariants
      .list()
      .find((item) => item.id === "civic-institutions-consistent");
    assert.ok(
      invariant,
      "live core registers the civic-institutions invariant",
    );
    assert.equal(
      invariant.cadence.every,
      25,
      "invariant cadence matches the 25-tick civic shift",
    );
    const legacy = new LegacySimulationCore({
      terrain: flatTerrain(),
      seed: 24,
    });
    assert.equal(
      legacy.kernel.invariants
        .list()
        .some((item) => item.id === "civic-institutions-consistent"),
      false,
      "the frozen V7 oracle keeps funding-only services without the 4R invariant",
    );

    // The 300-tick operating city above already ran the invariant at every due tick;
    // assert the snapshot it checked really exercised hospitals, ambulances, waste and schools.
    const types = new Set(input.facilities.map((facility) => facility.type));
    for (const type of [
      "fire_station",
      "clinic",
      "hospital",
      "elementary_school",
      "landfill",
      "recycling_center",
    ]) {
      assert.ok(
        types.has(
          type as CivicInstitutionsConsistencyInput["facilities"][number]["type"],
        ),
        `${type} is operating`,
      );
    }
    assert.ok(input.vehicles.length > 0, "service vehicles exist");
    assert.ok(input.jobs.length > 0, "service jobs exist");
    assert.ok(
      input.institutions.waste &&
        input.institutions.waste.facilities.length > 0,
      "waste logistics records exist",
    );
    assert.ok(
      input.schoolEnrollment.length > 0,
      "school enrollment is reported",
    );
    assert.doesNotThrow(() => validateCivicInstitutions(input));
  });

  test("4R invariant validator: a record referencing an unknown facility is rejected", () => {
    const input = corruptedInput();
    input.institutions.facilities[0]!.facilityId = "service:missing";
    assert.throws(
      () => validateCivicInstitutions(input),
      /civic institution references unknown facility: service:missing/,
    );
  });

  test("4R invariant validator: a facility without a record is rejected", () => {
    const input = corruptedInput();
    const missingId = input.facilities[0]!.id;
    input.institutions.facilities = input.institutions.facilities.filter(
      (record) => record.facilityId !== missingId,
    );
    assert.throws(
      () => validateCivicInstitutions(input),
      new RegExp(
        `service facility ${missingId} has no civic institution record`,
      ),
    );
  });

  test("4R invariant validator: a duplicate record for one facility is rejected", () => {
    const input = corruptedInput();
    input.institutions.facilities.push({
      ...input.institutions.facilities[0]!,
    });
    assert.throws(
      () => validateCivicInstitutions(input),
      /duplicate civic institution record/,
    );
  });

  test("4R invariant validator: negative staff is rejected", () => {
    const input = corruptedInput();
    input.institutions.facilities[0]!.staff = -1;
    assert.throws(
      () => validateCivicInstitutions(input),
      /staff must be a non-negative integer/,
    );
  });

  test("4R invariant validator: condition outside 0..100 is rejected", () => {
    const input = corruptedInput();
    input.institutions.facilities[0]!.condition = 101;
    assert.throws(
      () => validateCivicInstitutions(input),
      /condition must be within 0\.\.100/,
    );
  });

  test("4R invariant validator: more vehicles in service than the staff can crew is rejected", () => {
    const input = corruptedInput();
    const fireView = input.views.find(
      (view) =>
        input.facilities.find((facility) => facility.id === view.facilityId)
          ?.type === "fire_station",
    )!;
    fireView.vehiclesInService = fireView.fleetSize;
    const fireRecord = input.institutions.facilities.find(
      (record) => record.facilityId === fireView.facilityId,
    )!;
    fireRecord.staff = 0;
    assert.throws(
      () => validateCivicInstitutions(input),
      /vehicles in service .* crews only 0/,
    );
  });

  test("4R invariant validator: one vehicle booked on two active jobs is rejected", () => {
    const input = corruptedInput();
    ensureTwoJobs(input);
    const vehicle = input.vehicles[0]!;
    const [first, second] = input.jobs as Array<{
      id: string;
      status: string;
      assignedVehicleId?: string;
      assignedFacilityId?: string;
    }>;
    for (const job of [first!, second!]) {
      job.status = "responding";
      job.assignedVehicleId = vehicle.id;
      job.assignedFacilityId = vehicle.facilityId;
    }
    vehicle.currentJobId = first!.id;
    assert.throws(
      () => validateCivicInstitutions(input),
      new RegExp(
        `service vehicle ${vehicle.id} is assigned to multiple active jobs`,
      ),
    );
  });

  test("4R invariant validator: a vehicle referencing an unknown job is rejected", () => {
    const input = corruptedInput();
    input.vehicles[0]!.currentJobId = "service-job:missing";
    assert.throws(
      () => validateCivicInstitutions(input),
      /references unknown job: service-job:missing/,
    );
  });

  test("4R invariant validator: an active job referencing an unknown vehicle is rejected", () => {
    const input = corruptedInput();
    ensureTwoJobs(input);
    const job = input.jobs[0] as {
      id: string;
      status: string;
      assignedVehicleId?: string;
      assignedFacilityId?: string;
    };
    job.status = "responding";
    job.assignedVehicleId = "service-vehicle:missing";
    assert.throws(
      () => validateCivicInstitutions(input),
      /references unknown vehicle: service-vehicle:missing/,
    );
  });

  test("4R invariant validator: a job referencing an unknown facility is rejected", () => {
    const input = corruptedInput();
    ensureTwoJobs(input);
    (input.jobs[0] as { assignedFacilityId?: string }).assignedFacilityId =
      "service:missing";
    assert.throws(
      () => validateCivicInstitutions(input),
      /service job .* references unknown facility: service:missing/,
    );
  });

  test("4R invariant validator: a healthcare queue group at a non-healthcare facility is rejected", () => {
    const input = corruptedInput();
    ensureWaitingGroup(input);
    input.institutions.healthcare!.waiting[0]!.facilityId = "service:missing";
    assert.throws(
      () => validateCivicInstitutions(input),
      /healthcare intake references a non-healthcare facility: service:missing/,
    );
  });

  test("4R invariant validator: a waste record at a non-waste facility is rejected", () => {
    const input = corruptedInput();
    ensureWasteRecord(input);
    input.institutions.waste!.facilities[0]!.facilityId = "service:missing";
    assert.throws(
      () => validateCivicInstitutions(input),
      /waste logistics references a non-waste facility: service:missing/,
    );
  });

  test("4R invariant validator: landfill used above capacity is rejected", () => {
    const input = corruptedInput();
    ensureWasteRecord(input);
    input.institutions.waste!.facilities[0]!.landfillUsed = LANDFILL_VOLUME + 1;
    assert.throws(
      () => validateCivicInstitutions(input),
      /landfillUsed .* exceeds landfill capacity 150000/,
    );
  });

  test("4R invariant validator: enrollment from an earlier evaluation may exceed the current classrooms", () => {
    // Enrollment is derived at the last education evaluation; a later shift can
    // remove a classroom before the next one, so this is not a violation.
    const input = corruptedInput();
    const enrollment = input.schoolEnrollment[0]!;
    const schoolView = input.views.find(
      (view) => view.facilityId === enrollment.facilityId,
    )!;
    enrollment.enrolled = schoolView.classrooms * MAX_CLASS_SIZE + 1;
    assert.doesNotThrow(() => validateCivicInstitutions(input));
  });
}

test("CIV-03 live core generates more fires than the V7 oracle in an old unserved industrial district", () => {
  const plants: Building[] = Array.from({ length: 200 }, (_, i) => ({
    id: `plant:${i}`,
    lotId: `lot:${i}`,
    x: 2 + (i % 40),
    y: 2 + Math.floor(i / 40) * 3,
    zone: "industrial",
    definitionId: "industrial_plant",
    status: "occupied",
    constructionStartedTick: 0,
    completionTick: 0,
  }));
  const run = (core: SimulationCore | LegacySimulationCore): number => {
    core.buildRoad(
      Array.from({ length: 22 }, (_, i) => ({ x: i + 2, y: 9 })),
      "collector",
    );
    core.buildings.restore(plants.map((building) => ({ ...building })));
    // 40-year-old buildings: age contribution saturated, no fire station.
    core.clock.restore(24_000, 1);
    core.step(1_000);
    return core.incidents
      .listIncidents()
      .filter((incident) => incident.kind === "fire").length;
  };
  const live = new SimulationCore({
    terrain: flatTerrain(64, 40),
    seed: 42,
    startingFunds: 5_000_000,
  });
  const legacy = new LegacySimulationCore({
    terrain: flatTerrain(64, 40),
    seed: 42,
    startingFunds: 5_000_000,
  });
  const liveFires = run(live);
  const legacyFires = run(legacy);
  assert.equal(live.fireRiskAt("plant:0")?.band, "high");
  assert.ok(
    liveFires > legacyFires,
    `live ${liveFires} > legacy ${legacyFires}`,
  );
  assert.equal(live.fireInspectionPriorities().length, 200);
});

// BUG-02: shared road frontage is a legitimate zero-edge response.
test("BUG-02 dispatches and completes the same-frontage fire response without entering a lane", () => {
  const core = new SimulationCore({
    terrain: flatTerrain(),
    seed: 4,
    startingFunds: 500_000,
  });
  assert.ok(
    core.buildRoad(
      Array.from({ length: 10 }, (_, i) => ({ x: i + 2, y: 8 })),
      "collector",
    ).ok,
  );
  assert.ok(core.placeServiceFacility("fire_station", 3, 7).ok);
  core.serviceVehicles.syncFleet(core.services);
  const fleetSize = core.serviceVehicles.listVehicles().length;
  assert.ok(fleetSize > 0);
  assert.equal(core.paintZone([{ x: 3, y: 9 }], "residential").painted, 1);
  const lot = core.lots.list()[0]!;
  const front = {
    ...home(`building:${lot.id}`, lot.x, lot.y),
    lotId: lot.id,
    definitionId: "residential_cottage",
  };
  core.buildings.restore([front]);
  const jobId = core.serviceDispatch.createJob("fire_response", front.id, 0, 1);
  core.step(10);
  const job = core.serviceDispatch.getJob(jobId)!;
  assert.equal(job.status, "responding");
  const vehicle = core.serviceVehicles.getVehicle(job.assignedVehicleId!);
  assert.deepEqual(vehicle?.edgeIds, []);
  assert.deepEqual(vehicle?.returnEdgeIds, []);
  assert.equal(vehicle?.homeNodeId, vehicle?.destinationNodeId);
  const loaded = hydrateCore(structuredClone(serializeCore(core)));
  core.step(1);
  loaded.step(1);
  assert.deepEqual(serializeCore(loaded), serializeCore(core));
  assert.equal(core.serviceDispatch.getJob(jobId)?.status, "servicing");
  assert.equal(
    core.serviceVehicles.getVehicle(vehicle!.id)?.edgeProgressTicks,
    0,
  );
  for (
    let i = 0;
    i < 60 && core.serviceDispatch.getJob(jobId)?.status !== "completed";
    i++
  )
    core.step(1);
  assert.equal(core.serviceDispatch.getJob(jobId)?.status, "completed");
  assert.equal(core.serviceVehicles.listVehicles().length, fleetSize);
});

// Regression pins the two expiry paths and prevents old waiting fire jobs from taking a new truck.
test("BUG-02 expires waiting or outbound fire jobs exactly once and honors a fresh call", () => {
  for (const responding of [false, true]) {
    const core = new SimulationCore({
      terrain: flatTerrain(),
      seed: 4,
      startingFunds: 500_000,
    });
    assert.ok(
      core.buildRoad(
        Array.from({ length: 24 }, (_, i) => ({ x: i + 2, y: 8 })),
        "local",
      ).ok,
    );
    if (responding)
      assert.ok(core.placeServiceFacility("fire_station", 3, 7).ok);
    const target = home("far", 22, 9);
    core.buildings.restore([target]);
    const id = core.incidents.createIncident(
      "fire",
      target,
      1,
      0,
      core.serviceDispatch,
    );
    core.step(responding ? 25 : 10);
    const incident = core.incidents.getIncident(id)!;
    const link = incident.serviceJobId;
    const job = core.serviceDispatch.getJob(link)!;
    assert.equal(job.status, responding ? "responding" : "waiting");
    if (responding) {
      const outbound = core.serviceVehicles.getVehicle(job.assignedVehicleId!)!;
      assert.notEqual(outbound.currentNodeId, outbound.homeNodeId);
    }
    core.incidents.restore(
      [{ ...incident, damage: 0.9999 }],
      [],
      core.incidents.getRandomState(),
      core.incidents.getNextIncidentId(),
    );
    core.step(1);
    assert.equal(core.serviceDispatch.getJob(link)?.status, "failed");
    if (responding)
      assert.equal(
        core.serviceVehicles.getVehicle(job.assignedVehicleId!)?.state,
        "returning",
      );
    assert.equal(core.incidents.getIncident(id)?.status, "resolved");
    assert.deepEqual(
      core.incidents.snapshotOutcomes().map((outcome) => outcome.success),
      [false],
    );
    assert.ok(
      core.placeServiceFacility("fire_station", responding ? 21 : 3, 7).ok,
    );
    const fresh = core.serviceDispatch.createJob(
      "fire_response",
      target.id,
      core.clock.tick,
      1,
    );
    core.step(10 - (core.clock.tick % 10));
    assert.equal(core.serviceDispatch.getJob(link)?.status, "failed");
    assert.equal(core.serviceDispatch.getJob(fresh)?.status, "responding");
  }
});

test("BUG-02 active civic updates do not enumerate terminal history after restore", () => {
  for (const count of [128, 2048]) {
    const city = new SimulationCore({
      terrain: flatTerrain(),
      seed: 17,
      startingFunds: 500_000,
    });
    const target = home("calls", 3, 9);
    city.buildings.restore([target]);
    for (let i = 0; i < count; i++) {
      const incident = city.incidents.createIncident(
        "police",
        target,
        1,
        0,
        city.serviceDispatch,
      );
      assert.ok(
        city.serviceDispatch.cancelJob(
          city.incidents.getIncident(incident)!.serviceJobId,
          0,
        ),
      );
    }
    city.incidents.advance(
      0,
      city.serviceDispatch.listJobs(),
      [target],
      city.serviceDispatch,
    );
    const jobHistory = city.serviceDispatch.listJobs();
    const incidentHistory = city.incidents.listIncidents();
    city.serviceDispatch.restore(
      jobHistory,
      city.serviceDispatch.getNextJobId(),
    );
    city.incidents.restore(
      incidentHistory,
      city.incidents.snapshotOutcomes(),
      city.incidents.getRandomState(),
      city.incidents.getNextIncidentId(),
    );
    const listJobs = city.serviceDispatch.listJobs.bind(city.serviceDispatch);
    const listIncidents = city.incidents.listIncidents.bind(city.incidents);
    city.serviceDispatch.listJobs = () => {
      throw new Error("scanned terminal jobs");
    };
    city.incidents.listIncidents = () => {
      throw new Error("scanned terminal incidents");
    };
    city.step(1);
    assert.deepEqual(listJobs(), jobHistory);
    assert.deepEqual(listIncidents(), incidentHistory);
    assert.equal(city.incidents.snapshotOutcomes().length, 128);
  }
});

test("BUG-02 late rollback restores active and terminal service ownership without mutating the saved history", () => {
  const city = new SimulationCore({
    terrain: flatTerrain(),
    seed: 7,
    startingFunds: 500_000,
  });
  assert.ok(
    city.buildRoad(
      Array.from({ length: 10 }, (_, i) => ({ x: i + 2, y: 8 })),
      "local",
    ).ok,
  );
  assert.ok(city.placeServiceFacility("fire_station", 3, 7).ok);
  assert.equal(city.paintZone([{ x: 3, y: 9 }], "residential").painted, 1);
  const lot = city.lots.list()[0]!;
  const target = {
    ...home(`building:${lot.id}`, lot.x, lot.y),
    lotId: lot.id,
    definitionId: "residential_cottage",
  };
  city.buildings.restore([target]);
  const historic = city.incidents.createIncident(
    "police",
    target,
    1,
    0,
    city.serviceDispatch,
  );
  assert.ok(
    city.serviceDispatch.cancelJob(
      city.incidents.getIncident(historic)!.serviceJobId,
      0,
    ),
  );
  city.incidents.advance(
    0,
    (id) => city.serviceDispatch.getJob(id),
    [target],
    city.serviceDispatch,
  );
  const waiting = city.serviceDispatch.createJob(
    "fire_response",
    target.id,
    0,
    1,
  );
  const snapshot = captureAuthoritativeTransactionCheckpoint(city);
  const saved = serializeCore(city);
  const history = snapshot.services.jobs.terminal;
  assert.ok(history);
  assert.ok(Object.isFrozen(history) && Object.isFrozen(history.row));
  assert.equal(city.serviceDispatch.checkpointJobs().terminal, history);
  city.step(11);
  assert.equal(city.serviceDispatch.getJob(waiting)?.status, "servicing");
  // Mutate both historical sets after a vehicle is assigned and a real
  // arrival occurred. The older immutable checkpoint must remain intact.
  const late = city.incidents.createIncident(
    "police",
    target,
    1,
    city.clock.tick,
    city.serviceDispatch,
  );
  assert.ok(
    city.serviceDispatch.cancelJob(
      city.incidents.getIncident(late)!.serviceJobId,
      city.clock.tick,
    ),
  );
  city.incidents.advance(
    city.clock.tick,
    (id) => city.serviceDispatch.getJob(id),
    [target],
    city.serviceDispatch,
  );
  assert.notEqual(city.serviceDispatch.checkpointJobs().terminal, history);
  restoreAuthoritativeTransactionCheckpoint(city, snapshot);
  // The kernel owns the clock separately from the city checkpoint.
  city.clock.restore(saved.clock.tick, saved.clock.speed);
  assert.equal(city.serviceDispatch.checkpointJobs().terminal, history);
  assert.equal(city.serviceDispatch.getJob(waiting)?.status, "waiting");
  assert.equal(city.incidents.getIncident(late), undefined);
  assert.deepEqual(serializeCore(city), saved);
});

test("BUG-02 an older save cannot dispatch an already-expired fire call", () => {
  const city = new SimulationCore({
    terrain: flatTerrain(),
    seed: 7,
    startingFunds: 500_000,
  });
  assert.ok(
    city.buildRoad(
      Array.from({ length: 10 }, (_, i) => ({ x: i + 2, y: 8 })),
      "local",
    ).ok,
  );
  assert.ok(city.placeServiceFacility("fire_station", 3, 7).ok);
  assert.equal(city.paintZone([{ x: 3, y: 9 }], "residential").painted, 1);
  const lot = city.lots.list()[0]!;
  const target = {
    ...home(`building:${lot.id}`, lot.x, lot.y),
    lotId: lot.id,
    definitionId: "residential_cottage",
  };
  city.buildings.restore([target]);
  const id = city.incidents.createIncident(
    "fire",
    target,
    1,
    0,
    city.serviceDispatch,
  );
  const expired = {
    ...city.incidents.getIncident(id)!,
    damage: 1.1,
    intensity: 1.5,
    status: "resolved" as const,
  };
  city.incidents.restore(
    [expired],
    [{ kind: "fire", success: false, responseTicks: 1 }],
    city.incidents.getRandomState(),
    city.incidents.getNextIncidentId(),
  );
  const loaded = hydrateCore(structuredClone(serializeCore(city)));
  assert.equal(
    loaded.serviceDispatch.getJob(expired.serviceJobId)?.status,
    "waiting",
  );
  loaded.step(10);
  assert.equal(
    loaded.serviceDispatch.getJob(expired.serviceJobId)?.status,
    "failed",
  );
  assert.deepEqual(
    loaded.incidents.snapshotOutcomes(),
    city.incidents.snapshotOutcomes(),
  );
});

test("CIV-02 district planning reconciles measured access and real cross-district fire calls", () => {
  const core = new SimulationCore({
    seed: 123,
    width: 32,
    height: 20,
    worldConfig: { preset: "rolling_uplands" },
    startingFunds: 500_000,
  });
  assert.ok(
    core.buildRoad(
      Array.from({ length: 7 }, (_, x) => ({ x: x + 2, y: 2 })),
      "local",
    ).ok,
  );
  assert.ok(core.placeServiceFacility("fire_station", 2, 1).ok);
  const station = core.services.getAt(2, 1);
  assert.ok(station);
  core.civicInstitutions.syncFacilities();
  const states = core.civicInstitutions.snapshot();
  core.civicInstitutions.restore({
    ...states,
    facilities: [
      {
        facilityId: station.id,
        staff: 12,
        condition: 100,
        fleetCondition: 100,
      },
    ],
  });
  core.serviceVehicles.syncFleet(core.services);
  const reached = home("district-reached", 8, 1);
  const isolated = home("district-isolated", 8, 4);
  core.buildings.restore([reached, isolated]);
  core.incidents.createIncident(
    "fire",
    reached,
    0.8,
    core.clock.tick,
    core.serviceDispatch,
  );
  core.incidents.createIncident(
    "fire",
    isolated,
    0.6,
    core.clock.tick,
    core.serviceDispatch,
  );
  core.step(10);
  const sourceId = core.serviceDistrictIdAt(2, 1);
  const targetId = core.serviceDistrictIdAt(8, 1);
  assert.ok(sourceId && targetId && sourceId !== targetId);
  assert.equal(core.serviceDistrictIdAt(8, 4), targetId);
  assert.equal(core.serviceDistrictIdAt(-1, 1), null);
  const before = serializeCore(core);
  const reports = core.serviceDistrictReports();
  const source = reports.find((row) => row.districtId === sourceId);
  const target = reports.find((row) => row.districtId === targetId);
  assert.ok(source && target);
  assert.equal(reports.length, core.world.geography.list("district").length);
  assert.equal(source.departments.fire.facilities, 1);
  assert.equal(source.departments.fire.staff, 12);
  assert.equal(source.departments.fire.effectiveCapacity, 2);
  assert.equal(
    source.departments.fire.coverage,
    null,
    "no measured call load is not a zero rating",
  );
  assert.equal(source.departments.fire.servingOtherDistricts, 1);
  assert.equal(target.occupiedBuildings, 2);
  assert.equal(target.departments.fire.facilities, 0);
  assert.equal(target.departments.fire.servedFromOtherDistricts, 1);
  assert.ok(
    inspectCell(core, 8, 1).lines.includes(
      "Fire response: cross-district mutual aid",
    ),
  );
  assert.equal(target.departments.fire.waitingCalls, 1);
  const servedLoad =
    core.serviceDemandSnapshot.perBuilding[reached.id]?.fire ?? 0;
  const isolatedLoad =
    core.serviceDemandSnapshot.perBuilding[isolated.id]?.fire ?? 0;
  const access = core.serviceAccessByBuilding[reached.id]?.fire ?? 0;
  assert.ok(access > 0 && isolatedLoad > 0);
  assert.equal(
    target.departments.fire.coverage,
    (servedLoad * access) / (servedLoad + isolatedLoad),
  );
  assert.deepEqual(serializeCore(core), before);
  assert.deepEqual(hydrateCore(before).serviceDistrictReports(), reports);
  assert.ok(core.bulldozeAt(5, 2).ok);
  core.step(10);
  const cutOff = core
    .serviceDistrictReports()
    .find((row) => row.districtId === targetId);
  assert.ok(cutOff);
  assert.equal(cutOff.departments.fire.coverage, 0);
  assert.equal(cutOff.departments.fire.servedFromOtherDistricts, 0);
  assert.equal(cutOff.departments.fire.waitingCalls, 2);
});

test("CIV-02 legacy district distinguishes empty, unassessed and unrouted buildings", () => {
  const core = new SimulationCore({ seed: 110, terrain: flatTerrain() });
  const [initial] = core.serviceDistrictReports();
  assert.ok(initial);
  assert.equal(initial.occupiedBuildings, 0);
  assert.equal(initial.departments.fire.coverage, null);
  core.buildings.restore([home("new-district-home", 5, 4)]);
  const [unmeasured] = core.serviceDistrictReports();
  assert.ok(unmeasured);
  assert.equal(unmeasured.occupiedBuildings, 1);
  assert.equal(unmeasured.unassessedBuildings, 1);
  assert.equal(unmeasured.departments.fire.coverage, null);
  core.step(10);
  const [measured] = core.serviceDistrictReports();
  assert.ok(measured);
  assert.equal(measured.unassessedBuildings, 0);
  assert.equal(measured.departments.fire.coverage, 0);
});

test("CIV-01 school enrollment follows housed child cohorts rather than residential capacity", () => {
  const core = new SimulationCore({
    terrain: flatTerrain(),
    startingFunds: 1000000,
  });
  core.buildRoad(
    Array.from({ length: 12 }, (_, i) => ({ x: i + 2, y: 9 })),
    "collector",
  );
  assert.ok(core.placeServiceFacility("elementary_school", 6, 8).ok);
  const homes = [home("near", 8, 8), home("isolated", 24, 3)];
  const pupils = new Map([
    ["near", 2.5],
    ["isolated", 7.25],
  ]);
  const result = core.education.evaluate(
    homes,
    10,
    core.services,
    core.transportationGraph,
    core.pathfinding,
    () => 1,
    undefined,
    true,
    pupils,
  );
  assert.equal(result.eligibleStudents, 9.75);
  assert.equal(result.reachableStudents, 2.5);
  assert.ok(result.enrolledStudents <= result.reachableStudents);
});

test("CIV-05 safely decommissions only an empty landfill with reachable replacement", () => {
  const core = new SimulationCore({
    terrain: flatTerrain(),
    startingFunds: 1_000_000,
  });
  assert.ok(
    core.buildRoad(
      Array.from({ length: 12 }, (_, i) => ({ x: i + 2, y: 9 })),
      "collector",
    ).ok,
  );
  assert.ok(core.placeServiceFacility("landfill", 3, 8).ok);
  const site = core.services.getAt(3, 8)!;
  assert.equal(core.decommissionEmptyLandfill(site.id).ok, false);
  assert.ok(core.placeServiceFacility("landfill", 9, 8).ok);
  const alternative = core.services.getAt(9, 8)!;
  core.civicInstitutions.restore({
    lastShiftTick: 0,
    facilities: [
      { facilityId: site.id, staff: 5, condition: 100, fleetCondition: 100 },
      {
        facilityId: alternative.id,
        staff: 5,
        condition: 100,
        fleetCondition: 100,
      },
    ],
  });
  core.serviceVehicles.syncFleet(core.services);
  const before = serializeCore(core);
  assert.ok(core.civicInstitutions.deliverWaste(site.id, 10));
  const loaded = serializeCore(core);
  assert.equal(core.decommissionEmptyLandfill(site.id).ok, false);
  assert.deepEqual(serializeCore(core), loaded);
  core.civicInstitutions.processWaste();
  assert.ok(core.civicInstitutions.wasteView(site).landfillUsed > 0);
  assert.match(core.decommissionEmptyLandfill(site.id).reason ?? "", /buried/);
  const underfunded = hydrateCore(structuredClone(before));
  underfunded.civicInstitutions.restore({
    lastShiftTick: 0,
    facilities: [
      { facilityId: site.id, staff: 5, condition: 100, fleetCondition: 100 },
      {
        facilityId: alternative.id,
        staff: 0,
        condition: 100,
        fleetCondition: 100,
      },
    ],
  });
  assert.match(
    underfunded.decommissionEmptyLandfill(site.id).reason ?? "",
    /throughput/,
  );
  const disconnected = hydrateCore(structuredClone(before));
  assert.ok(disconnected.bulldozeAt(6, 9).ok);
  assert.match(
    disconnected.decommissionEmptyLandfill(site.id).reason ?? "",
    /reachable/i,
  );
  const oneWay = hydrateCore(structuredClone(before));
  const graph = oneWay.transportationGraph;
  graph.loadProjection({
    nodes: graph.nodes,
    edges: graph.edges.filter(
      ({ from, to }) => from !== "n:7,9" || to !== "n:6,9",
    ),
    sourceRoadRevision: graph.sourceRoadRevision,
  });
  assert.ok(oneWay.pathfinding.findRoute(graph, "n:3,9", "n:9,9"));
  assert.equal(oneWay.pathfinding.findRoute(graph, "n:9,9", "n:3,9"), null);
  assert.match(
    oneWay.decommissionEmptyLandfill(site.id).reason ?? "",
    /reachable/i,
  );
  const retained = hydrateCore(structuredClone(before));
  retained.buildings.restore([home("history", 12, 8)]);
  retained.serviceDispatch.restore(
    [
      {
        id: "service-job:1",
        type: "garbage_collection",
        department: "garbage",
        targetBuildingId: "history",
        createdTick: 0,
        severity: 0.5,
        status: "completed",
        assignedFacilityId: site.id,
        accumulatedDelayTicks: 0,
      },
    ],
    2,
  );
  const retainedSave = serializeCore(retained);
  assert.match(
    retained.decommissionEmptyLandfill(site.id).reason ?? "",
    /retained/,
  );
  assert.equal(retained.serviceDispatch.listJobs().length, 1);
  assert.deepEqual(serializeCore(retained), retainedSave);
  const empty = hydrateCore(structuredClone(before));
  assert.equal(empty.decommissionEmptyLandfill(site.id).ok, true);
  const closed = serializeCore(empty);
  assert.deepEqual(closed.terrain, before.terrain);
  assert.deepEqual(closed.roads, before.roads);
  assert.deepEqual(closed.treasury, before.treasury);
  assert.equal(empty.services.getNextId(), before.services.nextFacilityId);
  assert.equal(empty.services.getFacility(site.id), undefined);
  assert.equal(empty.services.getFacility(alternative.id)?.id, alternative.id);
  assert.equal(
    empty.serviceVehicles.listVehicles().some((v) => v.facilityId === site.id),
    false,
  );
  assert.deepEqual(
    serializeCore(hydrateCore(serializeCore(empty))),
    serializeCore(empty),
  );
});

test("CIV-02 procurement ranks worn assets without allocating money or changing save state", () => {
  const core = new SimulationCore({
    terrain: flatTerrain(),
    startingFunds: 500_000,
    seed: 34522,
  });
  assert.ok(
    core.buildRoad(
      Array.from({ length: 10 }, (_, x) => ({ x: x + 2, y: 3 })),
      "local",
    ).ok,
  );
  assert.ok(core.placeServiceFacility("fire_station", 2, 2).ok);
  assert.ok(core.placeServiceFacility("elementary_school", 5, 2).ok);
  const station = core.services.getAt(2, 2);
  const school = core.services.getAt(5, 2);
  const districtId = core.serviceDistrictIdAt(2, 2);
  assert.ok(station && school && districtId);
  core.civicInstitutions.syncFacilities();
  const snapshot = core.civicInstitutions.snapshot();
  core.civicInstitutions.restore({
    ...snapshot,
    facilities: [
      { facilityId: station.id, staff: 0, condition: 65, fleetCondition: 65 },
      { facilityId: school.id, staff: 3, condition: 60, fleetCondition: 100 },
    ],
  });
  assert.ok(
    core.treasury.tryDebit(
      core.treasury.balance,
      "Fixture consumes capital budget",
    ),
  );
  const before = serializeCore(core);
  const result = core.serviceProcurementQueue(districtId);
  assert.equal(result.total, 3);
  assert.deepEqual(
    result.items.map(({ quote }) => [quote.facilityId, quote.asset]),
    [
      [school.id, "building"],
      [station.id, "building"],
      [station.id, "fleet"],
    ],
  );
  assert.ok(
    result.items.every(
      ({ quote }) => quote.eligible && !quote.affordable && quote.cost > 0,
    ),
  );
  assert.ok(
    result.items
      .filter(({ quote }) => quote.facilityId === station.id)
      .every(({ operationalBenefit }) => !operationalBenefit),
  );
  assert.deepEqual(core.serviceProcurementQueue(), result);
  assert.deepEqual(core.serviceProcurementQueue("missing"), {
    total: 0,
    items: [],
  });
  assert.deepEqual(hydrateCore(before).serviceProcurementQueue(), result);
  assert.deepEqual(serializeCore(core), before);
  const top = result.items[0];
  assert.ok(top);
  core.treasury.credit(top.quote.cost, "Fixture capital appropriation");
  const repriced = core.serviceProcurementQueue(districtId);
  assert.equal(repriced.items[0]?.quote.affordable, true);
  assert.ok(core.renewServiceFacilityAsset(top.quote).ok);
  assert.equal(core.serviceProcurementQueue(districtId).total, 2);
});
