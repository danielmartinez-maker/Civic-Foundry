import test from "node:test";
import assert from "node:assert/strict";
import { SimulationCore } from "../src/simulation/core/SimulationCore.ts";
import {
  TerrainGrid,
  type TerrainCell,
} from "../src/world/terrain/TerrainGrid.ts";
import {
  LandHousingPanel,
  captureHousingComparison,
  renderHousingComparison,
  HouseholdsPeoplePanel,
  RealEstateFinancePanel,
  buildRealEstateFinanceView,
  collectHouseholdsPeople,
  collectRealEstateFinance,
} from "../src/ui/LandHousingPanel.ts";
import { householdSize } from "../src/simulation/population/PopulationSystem.ts";
import { hydrateCore, serializeCore } from "../src/save/save.ts";
import {
  DevelopmentFinanceBook,
  RealEstateRegistry,
  type DevelopmentFinanceInput,
} from "../src/simulation/development/PropertyMarketSystem.ts";
import type {
  DevelopmentAward,
  DevelopmentFeasibilityResult,
} from "../src/simulation/development/DevelopmentTypes.ts";
import { DEVELOPMENT_FINANCE_RULES } from "../src/data/economy.ts";
import { inspectCell } from "../src/ui/Inspector.ts";
import {
  mapLandHousingOverlay,
  type LandHousingOverlayMode,
} from "../src/rendering/LandHousingOverlayLayer.ts";
import type { LandHousingMarketSnapshot } from "../src/simulation/development/LandHousingMarketSystem.ts";
import type { HousingChoiceSnapshot } from "../src/simulation/housing/HousingChoiceSystem.ts";
import type { HousingTenureSnapshot } from "../src/simulation/housing/HousingTenureSystem.ts";
import type { HousingRelocationSnapshot } from "../src/simulation/housing/HousingRelocationSystem.ts";
import type { RedevelopmentPressureSnapshot } from "../src/simulation/development/RedevelopmentPressureSystem.ts";
import type { RedevelopmentExecutionSnapshot } from "../src/simulation/development/RedevelopmentExecutionSystem.ts";

function flatTerrain(width = 20, height = 12): TerrainGrid {
  const cells: TerrainCell[] = Array.from({ length: width * height }, () => ({
    elevation: 0.5,
    water: false,
    buildable: true,
    biome: "grass" as const,
  }));
  return new TerrainGrid(width, height, cells);
}

function housingCore(buildingCount = 2, population = 16): SimulationCore {
  const core = new SimulationCore({
    terrain: flatTerrain(),
    startingFunds: 300_000,
    seed: 81,
  });
  assert.equal(
    core.buildRoad(
      Array.from({ length: 14 }, (_, i) => ({ x: i + 2, y: 6 })),
      "local",
    ).ok,
    true,
  );
  const zoneCells = Array.from({ length: buildingCount }, (_, i) => ({
    x: i + 3,
    y: 5,
  }));
  assert.equal(core.paintZone(zoneCells, "residential").painted, buildingCount);
  assert.equal(core.placeUtility("power", 4, 7).ok, true);
  assert.equal(core.placeUtility("water", 8, 7).ok, true);
  const lots = core.lots
    .list()
    .filter((lot) => lot.zone === "residential")
    .sort((a, b) => a.id.localeCompare(b.id));
  core.buildings.restore(
    lots.map((lot) => ({
      id: `building:${lot.id}`,
      lotId: lot.id,
      x: lot.x,
      y: lot.y,
      zone: "residential" as const,
      definitionId: "residential_cottage",
      status: "occupied" as const,
      constructionStartedTick: 0,
      completionTick: 0,
    })),
  );
  core.population.restore(population);
  core.step(10);
  return core;
}

function sampleMarket(): LandHousingMarketSnapshot {
  return {
    zones: {
      residential: {
        zone: "residential",
        marketPressure: 0.92,
        rentIndex: 1.28,
        vacancyRate: 0.06,
        landValueIndex: 1.31,
      },
      commercial: {
        zone: "commercial",
        marketPressure: 0.64,
        rentIndex: 1.08,
        vacancyRate: 0.12,
        landValueIndex: 1.11,
      },
      industrial: {
        zone: "industrial",
        marketPressure: 0.71,
        rentIndex: 1.14,
        vacancyRate: 0.1,
        landValueIndex: 1.18,
      },
    },
    housingPressure: 0.92,
    housingRentIndex: 1.28,
    housingVacancyRate: 0.06,
  };
}

function sampleHousing(): HousingChoiceSnapshot {
  const lower = {
    band: "lower" as const,
    targetResidents: 45,
    assignedResidents: 38,
    unplacedResidents: 7,
    averageRentBurden: 0.41,
    costBurdenedResidents: 24,
  };
  const middle = {
    band: "middle" as const,
    targetResidents: 40,
    assignedResidents: 40,
    unplacedResidents: 0,
    averageRentBurden: 0.31,
    costBurdenedResidents: 11,
  };
  const upper = {
    band: "upper" as const,
    targetResidents: 15,
    assignedResidents: 15,
    unplacedResidents: 0,
    averageRentBurden: 0.22,
    costBurdenedResidents: 0,
  };
  return {
    population: 100,
    physicalCapacity: 118,
    effectiveAffordableCapacity: 91,
    housedResidents: 93,
    unplacedResidents: 7,
    affordabilityIndex: 0.77,
    costBurdenedResidents: 35,
    costBurdenShare: 35 / 93,
    byBand: { lower, middle, upper },
    byBuilding: {},
  };
}

function sampleTenure(): HousingTenureSnapshot {
  return {
    marketInterestRate: 0.065,
    byBuilding: {
      home: {
        buildingId: "home",
        totalCapacity: 100,
        rentalCapacity: 60,
        ownershipCapacity: 40,
        askingRent: 1200,
        impliedPurchasePrice: 240000,
        monthlyOwnerCost: 1550,
      },
    },
    options: [
      {
        buildingId: "home",
        tenure: "renter",
        capacity: 60,
        monthlyCost: 1200,
        monthlyRent: 1200,
        personAccessibility: 0.8,
        serviceQuality: 0.8,
        neighborhoodQuality: 0.8,
        utilityRatio: 1,
      },
      {
        buildingId: "home",
        tenure: "owner",
        capacity: 40,
        monthlyCost: 1550,
        impliedPurchasePrice: 240000,
        personAccessibility: 0.8,
        serviceQuality: 0.8,
        neighborhoodQuality: 0.8,
        utilityRatio: 1,
      },
    ],
  };
}

function sampleRelocation(): HousingRelocationSnapshot {
  return {
    population: 100,
    housedResidents: 93,
    unplacedResidents: 7,
    renterResidents: 58,
    ownerResidents: 35,
    renterShare: 58 / 93,
    ownerShare: 35 / 93,
    rentalVacancyRate: 0.08,
    ownershipVacancyRate: 0.12,
    movedResidentsThisCycle: 4,
    displacedResidentsThisCycle: 3,
    rehousedDisplacedResidentsThisCycle: 2,
    failedSearchResidentsThisCycle: 1,
    costBurdenedResidents: 35,
    totals: {
      movedResidents: 17,
      displacedResidents: 8,
      rehousedDisplacedResidents: 6,
      failedSearchResidents: 4,
    },
    byBand: {
      lower: {
        band: "lower",
        housedResidents: 38,
        unplacedResidents: 7,
        renterResidents: 31,
        ownerResidents: 7,
        costBurdenedResidents: 24,
      },
      middle: {
        band: "middle",
        housedResidents: 40,
        unplacedResidents: 0,
        renterResidents: 22,
        ownerResidents: 18,
        costBurdenedResidents: 11,
      },
      upper: {
        band: "upper",
        housedResidents: 15,
        unplacedResidents: 0,
        renterResidents: 5,
        ownerResidents: 10,
        costBurdenedResidents: 0,
      },
    },
    byBuilding: {
      home: {
        buildingId: "home",
        assignedResidents: 93,
        renterResidents: 58,
        ownerResidents: 35,
        rentalOccupancyRate: 58 / 60,
        ownershipOccupancyRate: 35 / 40,
        costBurdenedResidents: 35,
        movedInResidentsThisCycle: 4,
        movedOutResidentsThisCycle: 3,
        displacedResidentsThisCycle: 2,
      },
    },
  };
}

function samplePressure(): RedevelopmentPressureSnapshot {
  return {
    parcels: [
      {
        buildingId: "building:lot:1",
        lotId: "lot:1",
        existingDefinitionId: "residential_cottage",
        bestReplacementDefinitionId: "residential_apartments",
        currentUseValue: 50_000,
        demolitionCost: 4_000,
        displacementCost: 2_000,
        netRedevelopmentValue: 18_000,
        pressure: 0.36,
      },
    ],
    highPressureCount: 1,
    averagePressure: 0.36,
  };
}

function sampleExecution(): RedevelopmentExecutionSnapshot {
  return {
    opportunities: [],
    decisions: [
      {
        lotId: "lot:1",
        buildingId: "building:lot:1",
        definitionId: "residential_apartments",
        pressure: 0.36,
        reason: "active-commitment",
      },
    ],
    remainingPhysicalCapacity: 118,
    remainingEffectiveAffordableCapacity: 91,
  };
}

test("land and housing panel exposes market, affordability, tenure, relocation, and redevelopment diagnostics", () => {
  const html = new LandHousingPanel().render(
    sampleMarket(),
    sampleHousing(),
    sampleTenure(),
    sampleRelocation(),
    samplePressure(),
    sampleExecution(),
  );
  for (const label of [
    "Residential market",
    "Commercial market",
    "Industrial market",
    "Rent index",
    "Vacancy",
    "Land value",
    "Physical capacity",
    "Effective affordable capacity",
    "Affordability",
    "Cost burden",
    "Unplaced residents",
    "Lower income",
    "Middle income",
    "Upper income",
    "High-pressure parcels",
    "Active commitment",
    "Renter share",
    "Owner share",
    "Rental vacancy",
    "Ownership vacancy",
    "Average asking rent",
    "Average owner cost",
    "Moved this cycle",
    "Displaced this cycle",
    "Rehoused displaced",
    "Failed searches",
    "Lower-income affordable slack",
  ])
    assert.match(html, new RegExp(label, "i"));
});

test("affordability, occupancy, tenure, and relocation overlays map authoritative housing state deterministically", () => {
  const core = housingCore();
  const modes: LandHousingOverlayMode[] = [
    "affordability",
    "occupancy",
    "tenure",
    "relocation-pressure",
  ];
  for (const mode of modes) {
    const mapped = mapLandHousingOverlay(core, mode);
    assert.equal(mapped.mode, mode);
    assert.ok(mapped.legend.length > 0);
    assert.equal(mapped.cells.length, 2);
    assert.deepEqual(
      mapped.cells.map((cell) => cell.buildingId),
      [...mapped.cells.map((cell) => cell.buildingId)].sort(),
    );
    for (const cell of mapped.cells) {
      const allocation = core.housingChoiceSnapshot.byBuilding[cell.buildingId];
      const relocation =
        core.housingRelocationSnapshot.byBuilding[cell.buildingId];
      assert.ok(allocation);
      assert.ok(relocation);
      if (mode === "affordability")
        assert.equal(cell.value, allocation.affordabilityScore);
      if (mode === "occupancy")
        assert.equal(cell.value, allocation.occupancyRate);
      if (mode === "tenure") {
        const expected =
          relocation.assignedResidents > 0
            ? relocation.ownerResidents / relocation.assignedResidents
            : 0;
        assert.equal(cell.value, expected);
      }
      if (mode === "relocation-pressure") {
        const expected = Math.max(
          0,
          Math.min(
            1,
            (relocation.movedOutResidentsThisCycle +
              relocation.displacedResidentsThisCycle +
              relocation.costBurdenedResidents) /
              Math.max(
                1,
                relocation.assignedResidents +
                  relocation.movedOutResidentsThisCycle,
              ),
          ),
        );
        assert.equal(cell.value, expected);
      }
      assert.match(cell.label, /%/);
    }
  }
});

test("redevelopment pressure overlay exposes deterministic planner reasons", () => {
  const core = housingCore();
  const mapped = mapLandHousingOverlay(core, "redevelopment-pressure");
  assert.equal(mapped.mode, "redevelopment-pressure");
  assert.ok(mapped.legend.length > 0);
  assert.ok(mapped.cells.length > 0);
  assert.deepEqual(
    mapped.cells.map((cell) => cell.buildingId),
    [...mapped.cells.map((cell) => cell.buildingId)].sort(),
  );
  for (const cell of mapped.cells) {
    const pressure = core.redevelopmentPressureSnapshot.parcels.find(
      (item) => item.buildingId === cell.buildingId,
    );
    assert.ok(pressure);
    assert.equal(cell.rawValue, pressure.pressure);
    const decision = core.redevelopmentExecutionSnapshot.decisions.find(
      (item) => item.buildingId === cell.buildingId,
    );
    if (decision)
      assert.match(
        cell.detail,
        new RegExp(decision.reason.replaceAll("-", " "), "i"),
      );
  }
});

test("residential building inspection explains housing allocation, tenure, relocation, and redevelopment status", () => {
  const core = housingCore();
  const building = core.buildings
    .occupied()
    .sort((a, b) => a.id.localeCompare(b.id))[0]!;
  const inspection = inspectCell(core, building.x, building.y);
  assert.equal(inspection.kind, "building");
  const text = inspection.lines.join("\n");
  for (const label of [
    "Housing occupancy",
    "Affordability",
    "Average rent burden",
    "Cost-burdened residents",
    "Tenure mix",
    "Rental occupancy",
    "Ownership occupancy",
    "Asking rent",
    "Owner monthly cost",
    "Moved in this cycle",
    "Moved out this cycle",
    "Displaced this cycle",
    "Redevelopment pressure",
    "Redevelopment status",
  ]) {
    assert.match(text, new RegExp(label, "i"));
  }
});

// ---- City dashboards: Households & People and Real-estate & construction finance.
// Pure view-model builders over existing read-only core snapshots; renderers only format.

// The helpers below go through the same collect entry points the housing dock calls,
// so these tests exercise the production read path rather than a test-side copy of it.
function peopleViewOf(core: SimulationCore) {
  return collectHouseholdsPeople(core);
}

function financeViewOf(core: SimulationCore) {
  return collectRealEstateFinance(core);
}

function freshCore(): SimulationCore {
  return new SimulationCore({
    terrain: flatTerrain(),
    startingFunds: 300_000,
    seed: 81,
  });
}

function financeCore(): SimulationCore {
  const core = new SimulationCore({
    terrain: flatTerrain(40, 24),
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

test("households dashboard view model is safe for an empty city", () => {
  const core = freshCore();
  const view = peopleViewOf(core);
  assert.equal(view.population, 0);
  assert.equal(view.households, 0);
  assert.equal(view.averageHouseholdSize, 0);
  assert.equal(view.unplacedResidents, 0);
  assert.equal(view.types.length, 7);
  for (const type of view.types) {
    assert.equal(type.households, 0, `${type.type} has no households`);
    assert.equal(type.share, 0);
    assert.equal(type.averageSize, householdSize(type.type));
    assert.deepEqual({ ...type.bandShares }, { lower: 0, middle: 0, upper: 0 });
  }
  assert.equal(view.savings.total, 0);
  assert.equal(view.savings.totalDebt, 0);
  assert.deepEqual(
    { ...view.lifeCycle },
    {
      births: 0,
      deaths: 0,
      graduations: 0,
      cameOfAge: 0,
      retirements: 0,
      leftHome: 0,
    },
  );
  const html = new HouseholdsPeoplePanel().render(view);
  assert.match(html, /Households &amp; People/);
  assert.match(html, /No households yet\./);
  assert.match(html, /Unplaced residents/);
});

test("households dashboard view model mirrors a grown city from authoritative snapshots", () => {
  const core = housingCore(4, 64);
  core.step(600);
  const people = core.peopleSummary();
  assert.ok(people.households > 0, "grown city has households");
  const view = peopleViewOf(core);

  assert.equal(view.population, people.people);
  assert.equal(view.households, people.households);
  assert.equal(view.averageHouseholdSize, people.averageHouseholdSize);
  assert.equal(
    view.unplacedResidents,
    core.housingChoiceSnapshot.unplacedResidents,
  );
  assert.deepEqual(
    { ...view.lifeCycle },
    { ...core.households.lifeCycleTotals() },
  );

  const byTypeSum = view.types.reduce((sum, type) => sum + type.households, 0);
  assert.ok(
    Math.abs(byTypeSum - people.households) < 1e-6,
    `type counts sum to households: ${byTypeSum} vs ${people.households}`,
  );
  for (const type of view.types) {
    assert.equal(
      type.households,
      people.byType[type.type],
      `${type.type} count mirrors the people summary`,
    );
    assert.equal(
      type.averageSize,
      householdSize(type.type),
      `${type.type} average size`,
    );
    if (type.households > 0) {
      const bandSum =
        type.bandShares.lower + type.bandShares.middle + type.bandShares.upper;
      assert.ok(
        Math.abs(bandSum - 1) < 1e-9,
        `${type.type} band mix sums to 1: ${bandSum}`,
      );
    }
  }

  const cohorts = [...core.households.snapshot().cohorts].sort(
    (a, b) =>
      a.type.localeCompare(b.type) ||
      a.band.localeCompare(b.band) ||
      a.buildingId.localeCompare(b.buildingId) ||
      a.tenure.localeCompare(b.tenure),
  );
  const expectedSavings =
    cohorts.reduce(
      (sum, cohort) => sum + cohort.households * cohort.savings,
      0,
    ) / 100;
  assert.ok(
    Math.abs(view.savings.total - expectedSavings) < 1e-6,
    `total savings mirrors cohorts: ${view.savings.total} vs ${expectedSavings}`,
  );
  assert.equal(view.savings.average, people.averageSavings);
  assert.equal(view.savings.householdsInDebt, people.householdsInDebt);
  assert.equal(view.savings.totalDebt, people.totalDebt);

  const panel = new HouseholdsPeoplePanel();
  const html = panel.render(view);
  assert.equal(panel.render(view), html, "rendering is deterministic");
  assert.match(html, /Households &amp; People/);
  assert.match(html, /Unplaced residents/);
  assert.match(html, /Life events/);
  const present = view.types.find((type) => type.households > 0);
  assert.ok(present, "at least one household type is present");
  assert.ok(html.includes(present.label), `panel names ${present.label}`);
});

function boomBook(): Readonly<{
  book: DevelopmentFinanceBook;
  registry: RealEstateRegistry;
}> {
  const opportunity = (
    hard: number,
    noi: number,
  ): DevelopmentFeasibilityResult =>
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
  let serial = 2000;
  const input = (): DevelopmentFinanceInput => {
    serial += 1;
    const award = {
      awardId: `development:${serial}`,
      buildingId: `building:${serial}`,
      developerId: "local_builder",
      awardTick: 0,
      completionTick: 200,
      requiredEquity: 300_000,
    } as unknown as DevelopmentAward;
    return {
      award,
      opportunity: opportunity(300_000, 80_000),
      constructionTicks: 200,
      marketRate: 0.045,
      developerLeverage: 0.65,
      developerCapital: 1_000_000,
    };
  };
  const book = new DevelopmentFinanceBook();
  const registry = new RealEstateRegistry();
  for (let i = 0; i < 8; i++) book.underwrite(input());
  book.advance(
    100,
    registry,
    new Set(book.snapshot().projects.map((project) => project.awardId)),
  );
  return { book, registry };
}

test("real-estate finance dashboard view model is safe for an empty city", () => {
  const view = financeViewOf(freshCore());
  assert.equal(view.development.activeProjects, 0);
  assert.equal(
    view.development.byStage.reduce((sum, stage) => sum + stage.count, 0),
    0,
  );
  assert.equal(view.development.crewsInUse, 0);
  assert.equal(view.development.crewShare, 0);
  assert.equal(view.development.inBoom, false);
  assert.equal(view.development.delayTicks, 0);
  assert.equal(view.development.constructionDebt, 0);
  assert.equal(view.lenders.length, DEVELOPMENT_FINANCE_RULES.lenders.length);
  for (const lender of view.lenders) {
    assert.equal(lender.exposure, 0);
    assert.equal(lender.share, 0);
    assert.equal(
      lender.limit,
      DEVELOPMENT_FINANCE_RULES.lenders.find((item) => item.id === lender.id)
        ?.maxExposure,
    );
  }
  assert.equal(
    view.contractors.reduce((sum, contractor) => sum + contractor.capacity, 0),
    18,
  );
  assert.deepEqual(
    { ...view.developers },
    { count: 0, cash: 0, debt: 0, constructionDebt: 0 },
  );
  assert.equal(view.planning.applications, 0);
  assert.equal(view.planning.lapsed, 0);
  assert.equal(view.mortgages.activeLoans, 0);
  assert.equal(view.mortgages.outstanding, 0);
  assert.equal(view.markets.comparables, 0);
  const html = new RealEstateFinancePanel().render(view);
  assert.match(html, /Real estate &amp; construction finance/);
  assert.match(html, /No real-estate finance data yet\./);
  assert.match(html, /None registered/);
});

test("real-estate finance dashboard view model reports a construction boom with projects under way", () => {
  const { book, registry } = boomBook();
  const fresh = freshCore();
  const tick = 100;
  const view = buildRealEstateFinanceView({
    tick,
    development: book.summary(tick),
    projects: book.snapshot().projects,
    lenderExposure: book.lenderExposure(),
    crewsInUseByContractor: book.crewsInUse(tick),
    constructionDebt: book.outstandingCents() / 100,
    mortgages: fresh.mortgages.summary(),
    markets: fresh.propertyMarkets.summary(),
    planning: fresh.planning.summary(tick),
    developers: registry
      .snapshot()
      .owners.filter((owner) => owner.kind === "developer")
      .map((owner) => ({
        cashCents: owner.cash,
        debtCents: owner.debt,
        constructionDebtCents: owner.constructionDebtCents,
      })),
  });

  assert.equal(
    view.development.activeProjects,
    5,
    "five three-crew projects fit the contractor fleet",
  );
  assert.equal(view.development.crewsInUse, 15);
  assert.equal(view.development.crewCapacity, 18);
  assert.equal(view.development.crewShare, 15 / 18);
  assert.equal(
    view.development.boomThreshold,
    DEVELOPMENT_FINANCE_RULES.boomThreshold,
  );
  assert.equal(
    view.development.inBoom,
    true,
    "crew use above the boom threshold is a boom",
  );
  assert.ok(
    view.development.escalation > 0,
    "boom escalates construction costs",
  );
  const snapshot = book.snapshot();
  assert.equal(
    view.development.delayTicks,
    snapshot.projects.reduce(
      (sum, project) => sum + project.proForma.delayTicks,
      0,
    ),
    "delay ticks sum the active pro formas",
  );
  assert.ok(view.development.delayTicks > 0, "late boom projects are delayed");
  assert.equal(
    view.development.byStage.reduce((sum, stage) => sum + stage.count, 0),
    view.development.activeProjects,
  );
  assert.ok(
    view.development.constructionDebt > 0,
    "draws were posted by tick 100",
  );
  assert.equal(
    view.development.constructionDebt,
    book.outstandingCents() / 100,
  );
  assert.equal(
    view.developers.constructionDebt,
    view.development.constructionDebt,
    "ledger construction debt equals the finance book",
  );
  assert.ok(
    view.developers.count >= 1,
    "the developer is registered on the ledger",
  );

  const exposureSum = view.lenders.reduce(
    (sum, lender) => sum + lender.exposure,
    0,
  );
  assert.ok(
    Math.abs(exposureSum - view.development.constructionLoans) < 1e-6,
    `lender exposure sums to committed loans: ${exposureSum}`,
  );
  for (const lender of view.lenders)
    assert.ok(
      lender.share >= 0 && lender.share <= 1 + 1e-9,
      `${lender.label} within its limit`,
    );
  assert.equal(
    view.contractors.reduce(
      (sum, contractor) => sum + contractor.crewsInUse,
      0,
    ),
    15,
  );

  const panel = new RealEstateFinancePanel();
  const html = panel.render(view);
  assert.equal(panel.render(view), html, "rendering is deterministic");
  assert.match(html, /Real estate &amp; construction finance/);
  assert.match(html, /construction boom/i);
  assert.match(html, /delay ticks/i);
});

test("real-estate finance dashboard view model mirrors the live core books", () => {
  const core = financeCore();
  core.step(200);
  const summary = core.developmentFinance.summary(core.clock.tick);
  assert.ok(summary.activeProjects > 0, "live projects are under way");
  const view = financeViewOf(core);

  assert.equal(view.development.activeProjects, summary.activeProjects);
  assert.equal(view.development.constructionLoans, summary.constructionLoans);
  assert.equal(view.development.crewsInUse, summary.crewsInUse);
  assert.equal(view.development.crewCapacity, summary.crewCapacity);
  assert.equal(
    view.development.byStage.reduce((sum, stage) => sum + stage.count, 0),
    summary.activeProjects,
  );
  const exposureSum = view.lenders.reduce(
    (sum, lender) => sum + lender.exposure,
    0,
  );
  assert.ok(
    Math.abs(exposureSum - summary.constructionLoans) < 1e-6,
    "lender exposure sums to committed construction loans",
  );
  assert.equal(
    view.development.constructionDebt,
    core.developmentFinance.outstandingCents() / 100,
  );
  assert.equal(
    view.developers.constructionDebt,
    view.development.constructionDebt,
    "ledger construction debt equals the finance book",
  );
  assert.deepEqual({ ...view.mortgages }, { ...core.mortgages.summary() });
  assert.deepEqual({ ...view.markets }, { ...core.propertyMarkets.summary() });
  assert.equal(
    view.planning.applications,
    core.planning.summary(core.clock.tick).applications,
  );

  const html = new RealEstateFinancePanel().render(view);
  assert.match(html, /Development projects/);
  assert.ok(
    view.lenders.some(
      (lender) => lender.exposure > 0 && html.includes(lender.label),
    ),
    "panel names an exposed lender",
  );
});

test("dashboard view models survive save and load unchanged", () => {
  const grown = housingCore(4, 64);
  grown.step(600);
  const peopleBefore = peopleViewOf(grown);
  const peopleRestored = hydrateCore(structuredClone(serializeCore(grown)));
  assert.deepEqual(
    peopleViewOf(peopleRestored),
    peopleBefore,
    "households view is identical after save/load",
  );

  const financed = financeCore();
  financed.step(200);
  const financeBefore = financeViewOf(financed);
  const financeRestored = hydrateCore(structuredClone(serializeCore(financed)));
  assert.deepEqual(
    financeViewOf(financeRestored),
    financeBefore,
    "real-estate finance view is identical after save/load",
  );
});

test("housing comparison reports actual placements and percentage-point deltas", () => {
  const earlier = sampleRelocation();
  const baseline = captureHousingComparison(10, earlier);
  const current = captureHousingComparison(20, {
    ...earlier,
    housedResidents: 100,
    unplacedResidents: 0,
    costBurdenedResidents: 40,
    byBand: {
      ...earlier.byBand,
      lower: {
        ...earlier.byBand.lower,
        housedResidents: 45,
        unplacedResidents: 0,
      },
    },
  });
  const html = renderHousingComparison(baseline, current);
  assert.match(html, /Baseline tick 10/);
  assert.match(html, /Current tick 20/);
  assert.match(html, /Housing Relocation/);
  assert.match(html, /Housed residents[\s\S]*93\.0[\s\S]*100\.0[\s\S]*\+7\.0/);
  assert.match(
    html,
    /Cost burden share[\s\S]*37\.6%[\s\S]*40\.0%[\s\S]*\+2\.4 pp/,
  );
  assert.match(html, /Lower income housed[\s\S]*45\.0/);
  assert.match(html, /Lower income unplaced/);
  assert.equal(baseline.housedResidents, 93);
});

test("empty housing baseline shows unavailable share, never a made-up zero percent", () => {
  const baseline = captureHousingComparison(0, {
    ...sampleRelocation(),
    housedResidents: 0,
    costBurdenedResidents: 0,
  });
  assert.equal(baseline.costBurdenShare, null);
  const html = renderHousingComparison(
    baseline,
    captureHousingComparison(10, sampleRelocation()),
  );
  assert.match(
    html,
    /Cost burden share[\s\S]*Unavailable[\s\S]*37\.6%[\s\S]*Unavailable/,
  );
  assert.doesNotMatch(html, /NaN|Infinity/);
});

test("capturing and comparing a seeded city is deterministic and does not change its save", () => {
  const city = housingCore();
  const saved = serializeCore(city);
  const capture = () =>
    captureHousingComparison(city.clock.tick, city.housingRelocationSnapshot);
  const baseline = capture();
  assert.deepEqual(capture(), baseline);
  assert.equal(
    baseline.housedResidents,
    city.housingRelocationSnapshot.housedResidents,
  );
  assert.match(
    renderHousingComparison(baseline, capture()),
    /0\.0 pp|Unavailable/,
  );
  assert.deepEqual(serializeCore(city), saved);
});

test("REA-05 counts market vacancies by monthly budget without folding empty unavailable stock into supply", async () => {
  const { assessHousingListings } =
    await import("../src/simulation/housing/HousingEconomics.ts");
  const states = {
    owner_occupied: 3,
    rented: 2,
    listed_for_rent: 2,
    listed_for_sale: 1,
    vacant: 4,
    unavailable: 5,
  };
  const stock = [
    {
      buildingId: "a",
      units: 17,
      states,
      quality: "standard",
      unitType: "family",
    },
    {
      buildingId: "b",
      units: 17,
      states,
      quality: "standard",
      unitType: "family",
    },
    {
      buildingId: "c",
      units: 17,
      states,
      quality: "standard",
      unitType: "family",
    },
  ] as const;
  const quotes = {
    a: { askingRent: 525, monthlyOwnerCost: 833 },
    b: { askingRent: 525.01, monthlyOwnerCost: 832 },
  };
  const view = assessHousingListings(stock, quotes);
  assert.deepEqual(view, {
    units: 51,
    states: {
      owner_occupied: 9,
      rented: 6,
      listed_for_rent: 6,
      listed_for_sale: 3,
      vacant: 12,
      unavailable: 15,
    },
    unknownRentalCost: 2,
    unknownOwnerCost: 1,
    affordableRentals: { lower: 2, middle: 4, upper: 4 },
    affordablePurchases: { lower: 0, middle: 1, upper: 2 },
  });
  assert.deepEqual(assessHousingListings([...stock].reverse(), quotes), view);
  assert.equal(assessHousingListings([], quotes).units, 0);
});

test("REA-04 derives current ownership coverage, concentration and stable district rankings", async () => {
  const { assessInstitutionalHoldings } =
    await import("../src/ui/LandHousingPanel.ts");
  const parcel = (id: string, zoningDistrictId: string, areaM2: number) => ({
    id,
    zoningDistrictId,
    areaM2,
  });
  const titles = new Map([
    ["a", "fund-a"],
    ["b", "fund-b"],
    ["c", "fund-a"],
    ["d", "home"],
    ["e", "new-owner"],
    ["historical", "fund-b"],
  ]);
  const kind = (id: string) =>
    id === "home"
      ? ("household" as const)
      : id.startsWith("fund-")
        ? ("institutional" as const)
        : undefined;
  const live = [
    parcel("a", "east", 80),
    parcel("b", "west", 160),
    parcel("c", "east", 80),
    parcel("d", "west", 100),
    parcel("e", "west", 30),
    parcel("f", "east", 50),
  ];
  const build = (rows: typeof live) =>
    assessInstitutionalHoldings(rows, (id) => titles.get(id), kind);
  const view = build(live);
  assert.equal(view.liveParcels, 6);
  assert.equal(view.liveArea, 500);
  assert.equal(view.titledParcels, 5);
  assert.equal(view.classifiedParcels, 4);
  assert.equal(view.institutionalParcels, 3);
  assert.equal(view.institutionalArea, 320);
  assert.deepEqual(
    view.holders.map((row) => [row.id, row.parcels, row.area]),
    [
      ["fund-a", 2, 160],
      ["fund-b", 1, 160],
    ],
  );
  assert.deepEqual(
    view.districts.map((row) => [row.id, row.parcels, row.area]),
    [
      ["east", 2, 160],
      ["west", 1, 160],
    ],
  );
  assert.deepEqual(build([...live].reverse()), view);
  assert.equal(build([]).liveParcels, 0);
});
