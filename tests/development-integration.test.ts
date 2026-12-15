import assert from "node:assert/strict";
import test, { describe } from "node:test";
import * as buildingCatalog from "../src/data/buildings.ts";
import {
  BUILDING_DEFINITION_BY_ID,
  type BuildingDefinition,
  getBuildingDefinition,
} from "../src/data/buildings.ts";
import {
  type LandHousingOverlayMode,
  mapLandHousingOverlay,
} from "../src/rendering/LandHousingOverlayLayer.ts";
import { hydrateCore, serializeCore } from "../src/save/save.ts";
import { BuildingSystem } from "../src/simulation/buildings/BuildingSystem.ts";
import { SimulationCore } from "../src/simulation/core/SimulationCore.ts";
import { DemandSystem } from "../src/simulation/demand/DemandSystem.ts";
import { DevelopmentFeasibilitySystem } from "../src/simulation/development/DevelopmentFeasibilitySystem.ts";
import { DevelopmentPolicySystem } from "../src/simulation/development/DevelopmentPolicySystem.ts";
import {
  type DeveloperSeed,
  type DevelopmentAward,
  type DevelopmentFeasibilityResult,
} from "../src/simulation/development/DevelopmentTypes.ts";
import {
  type LandHousingMarketSnapshot,
  LandHousingMarketSystem,
} from "../src/simulation/development/LandHousingMarketSystem.ts";
import {
  type RedevelopmentExecutionInput,
  type RedevelopmentExecutionSnapshot,
  RedevelopmentExecutionSystem,
} from "../src/simulation/development/RedevelopmentExecutionSystem.ts";
import {
  type RedevelopmentPressureSnapshot,
  RedevelopmentPressureSystem,
  type ResidentialRedevelopmentPressure,
} from "../src/simulation/development/RedevelopmentPressureSystem.ts";
import { GarbageSystem } from "../src/simulation/garbage/GarbageSystem.ts";
import {
  type HousingChoiceSnapshot,
  HousingChoiceSystem,
  type HousingOption,
} from "../src/simulation/housing/HousingChoiceSystem.ts";
import {
  type HousingRelocationSnapshot,
  HousingRelocationSystem,
} from "../src/simulation/housing/HousingRelocationSystem.ts";
import {
  type HousingTenureBuildingInput,
  type HousingTenureOption,
  type HousingTenureSnapshot,
  HousingTenureSystem,
} from "../src/simulation/housing/HousingTenureSystem.ts";
import { WasteCollectionSystem } from "../src/simulation/services/WasteCollectionSystem.ts";
import { TaxSystem } from "../src/simulation/tax/TaxSystem.ts";
import { TreasurySystem } from "../src/simulation/treasury/TreasurySystem.ts";
import { UtilitySystem } from "../src/simulation/utilities/UtilitySystem.ts";
import { DevelopmentPolicyPanel } from "../src/ui/DevelopmentPolicyPanel.ts";
import { inspectCell } from "../src/ui/Inspector.ts";
import { LandHousingPanel } from "../src/ui/LandHousingPanel.ts";
import { type Lot } from "../src/world/lots/LotSystem.ts";
import { RoadSystem } from "../src/world/roads/RoadSystem.ts";
import {
  type TerrainCell,
  TerrainGrid,
} from "../src/world/terrain/TerrainGrid.ts";

function flatTerrain(width = 20, height = 12): TerrainGrid {
  const cells: TerrainCell[] = Array.from({ length: width * height }, () => ({
    elevation: 0.5,
    water: false,
    buildable: true,
    biome: "grass" as const,
  }));
  return new TerrainGrid(width, height, cells);
}

describe("developer-market", () => {
  function opportunity(
    overrides: Partial<DevelopmentFeasibilityResult> = {},
  ): DevelopmentFeasibilityResult {
    return {
      lotId: "lot:1,1",
      definitionId: "residential_cottage",
      zone: "residential",
      legal: true,
      feasible: true,
      landValue: 12_000,
      accessScore: 0.85,
      achievableRent: 800,
      rentableCapacity: 10,
      grossPotentialRent: 8_000,
      vacancyRate: 0.08,
      effectiveGrossIncome: 7_360,
      operatingExpenses: 2_000,
      propertyTaxes: 12,
      netOperatingIncome: 5_348,
      hardConstructionCost: 30_000,
      softCosts: 4_000,
      sitePreparationCost: 0,
      preFinanceDevelopmentCost: 50_000,
      marketFinancingCost: 1_000,
      totalDevelopmentCost: 51_000,
      capRate: 0.065,
      stabilizedValue: 90_000,
      yieldOnCost: 0.105,
      returnOnCost: 0.76,
      residualLandValue: 40_000,
      riskScore: 0.25,
      rejectionReasons: [],
      ...overrides,
    };
  }

  function developer(overrides: Partial<DeveloperSeed> = {}): DeveloperSeed {
    return {
      id: "solo",
      availableCapital: 100_000,
      hurdleRate: 0.05,
      maxLeverage: 0,
      financingSpread: 0,
      riskTolerance: 1,
      maxConcurrentProjects: 3,
      minimumProjectCost: 0,
      preferences: { residential: 0, commercial: 0, industrial: 0 },
      ...overrides,
    };
  }

  async function marketModule() {
    return import("../src/simulation/development/DeveloperMarketSystem.ts");
  }

  test("developer hurdles preferences and financing produce differentiated bid ranks", async () => {
    const { DeveloperMarketSystem } = await marketModule();
    const market = new DeveloperMarketSystem();
    market.allocate(
      [
        opportunity({
          lotId: "lot:r",
          definitionId: "residential_rowhouse",
          zone: "residential",
          preFinanceDevelopmentCost: 90_000,
          stabilizedValue: 150_000,
          residualLandValue: 55_000,
          riskScore: 0.3,
        }),
        opportunity({
          lotId: "lot:i",
          definitionId: "industrial_warehouse",
          zone: "industrial",
          preFinanceDevelopmentCost: 170_000,
          stabilizedValue: 290_000,
          residualLandValue: 95_000,
          riskScore: 0.35,
        }),
      ],
      { tick: 10, marketInterestRate: 0.05 },
    );

    const bids = market.lastBids();
    const localResidential = bids.find(
      (bid) => bid.lotId === "lot:r" && bid.developerId === "local_builder",
    );
    const industrialResidential = bids.find(
      (bid) =>
        bid.lotId === "lot:r" && bid.developerId === "industrial_specialist",
    );
    const localIndustrial = bids.find(
      (bid) => bid.lotId === "lot:i" && bid.developerId === "local_builder",
    );
    const specialistIndustrial = bids.find(
      (bid) =>
        bid.lotId === "lot:i" && bid.developerId === "industrial_specialist",
    );
    assert.ok(
      localResidential &&
        industrialResidential &&
        localIndustrial &&
        specialistIndustrial,
    );
    assert.ok(
      localResidential.preferenceBonus > industrialResidential.preferenceBonus,
    );
    assert.ok(
      specialistIndustrial.preferenceBonus > localIndustrial.preferenceBonus,
    );
    assert.notEqual(
      localResidential.rankScore,
      industrialResidential.rankScore,
    );
  });

  test("projects below a developer hurdle receive no bid", async () => {
    const { DeveloperMarketSystem } = await marketModule();
    const market = new DeveloperMarketSystem({
      developers: [developer({ hurdleRate: 0.2 })],
    });
    const awards = market.allocate(
      [
        opportunity({
          preFinanceDevelopmentCost: 50_000,
          stabilizedValue: 55_000,
          returnOnCost: 0.1,
        }),
      ],
      { tick: 10, marketInterestRate: 0.05 },
    );
    assert.equal(awards.length, 0);
    assert.equal(market.lastBids().length, 0);
  });

  test("insufficient capital and concurrent project limits prevent unlimited awards", async () => {
    const { DeveloperMarketSystem } = await marketModule();
    const market = new DeveloperMarketSystem({
      developers: [
        developer({ availableCapital: 50_000, maxConcurrentProjects: 1 }),
      ],
    });
    const awards = market.allocate(
      [
        opportunity({
          lotId: "lot:a",
          preFinanceDevelopmentCost: 30_000,
          stabilizedValue: 60_000,
        }),
        opportunity({
          lotId: "lot:b",
          preFinanceDevelopmentCost: 30_000,
          stabilizedValue: 59_000,
        }),
      ],
      { tick: 20, marketInterestRate: 0.03 },
    );
    assert.equal(awards.length, 1);
    assert.ok(market.listDevelopers()[0]!.availableCapital >= 0);
    assert.equal(market.listCommitments().length, 1);
  });

  test("same opportunity set yields one stable winner and identical state", async () => {
    const { DeveloperMarketSystem } = await marketModule();
    const first = new DeveloperMarketSystem();
    const second = new DeveloperMarketSystem();
    const input = [
      opportunity({ lotId: "lot:stable", stabilizedValue: 100_000 }),
    ];
    assert.deepEqual(
      first.allocate(input, { tick: 30, marketInterestRate: 0.05 }),
      second.allocate(input, { tick: 30, marketInterestRate: 0.05 }),
    );
    assert.deepEqual(first.snapshotState(), second.snapshotState());
    assert.equal(first.lastAwards().length, 1);
  });

  test("global allocation rechecks developer capital after every award", async () => {
    const { DeveloperMarketSystem } = await marketModule();
    const market = new DeveloperMarketSystem({
      developers: [
        developer({ availableCapital: 50_000, maxConcurrentProjects: 3 }),
      ],
    });
    const awards = market.allocate(
      [
        opportunity({
          lotId: "lot:a",
          preFinanceDevelopmentCost: 30_000,
          stabilizedValue: 70_000,
        }),
        opportunity({
          lotId: "lot:b",
          preFinanceDevelopmentCost: 30_000,
          stabilizedValue: 69_000,
        }),
      ],
      { tick: 40, marketInterestRate: 0.03 },
    );
    assert.equal(awards.length, 1);
    assert.equal(market.listDevelopers()[0]!.availableCapital, 20_000);
  });

  test("an active building commitment cannot be overwritten by a second award for the same lot", async () => {
    const { DeveloperMarketSystem } = await marketModule();
    const market = new DeveloperMarketSystem({
      developers: [developer({ availableCapital: 150_000 })],
    });
    const [firstAward] = market.allocate(
      [
        opportunity({
          lotId: "lot:locked",
          preFinanceDevelopmentCost: 40_000,
          stabilizedValue: 80_000,
        }),
      ],
      { tick: 45, marketInterestRate: 0.04 },
    );
    assert.ok(firstAward);
    const firstCommitment = market.listCommitments()[0]!;
    const capitalAfterFirst = market.listDevelopers()[0]!;

    const secondAwards = market.allocate(
      [
        opportunity({
          lotId: "lot:locked",
          definitionId: "residential_rowhouse",
          preFinanceDevelopmentCost: 50_000,
          stabilizedValue: 100_000,
        }),
      ],
      { tick: 55, marketInterestRate: 0.04 },
    );

    assert.equal(secondAwards.length, 0);
    assert.deepEqual(market.listCommitments(), [firstCommitment]);
    assert.deepEqual(market.listDevelopers()[0], capitalAfterFirst);
  });

  test("committed equity recycles after stabilization with bounded realized return", async () => {
    const { DeveloperMarketSystem } = await marketModule();
    const market = new DeveloperMarketSystem({ developers: [developer()] });
    const [award] = market.allocate(
      [
        opportunity({
          lotId: "lot:recycle",
          preFinanceDevelopmentCost: 40_000,
          stabilizedValue: 60_000,
        }),
      ],
      { tick: 50, marketInterestRate: 0.04 },
    );
    assert.ok(award);
    const afterAward = market.listDevelopers()[0]!;
    assert.equal(afterAward.availableCapital, 60_000);
    assert.equal(afterAward.committedCapital, 40_000);
    market.advance(award.releaseTick - 1);
    assert.equal(market.listCommitments().length, 1);
    market.advance(award.releaseTick);
    assert.equal(market.listCommitments().length, 0);
    assert.equal(market.listDevelopers()[0]!.committedCapital, 0);
    assert.ok(market.listDevelopers()[0]!.availableCapital > 100_000);
  });

  test("cancelling construction recovers a deterministic fraction of equity", async () => {
    const { DeveloperMarketSystem } = await marketModule();
    const market = new DeveloperMarketSystem({ developers: [developer()] });
    const [award] = market.allocate(
      [
        opportunity({
          lotId: "lot:cancel",
          preFinanceDevelopmentCost: 40_000,
          stabilizedValue: 60_000,
        }),
      ],
      { tick: 60, marketInterestRate: 0.04 },
    );
    assert.ok(award);
    assert.equal(market.cancelProject(award.buildingId, 0.5), true);
    assert.equal(market.listCommitments().length, 0);
    assert.equal(market.listDevelopers()[0]!.availableCapital, 80_000);
    assert.equal(market.listDevelopers()[0]!.committedCapital, 0);
  });

  test("developer state snapshot restores exactly and rejects inconsistent capital", async () => {
    const { DeveloperMarketSystem } = await marketModule();
    const original = new DeveloperMarketSystem({ developers: [developer()] });
    original.allocate(
      [
        opportunity({
          lotId: "lot:save",
          preFinanceDevelopmentCost: 35_000,
          stabilizedValue: 70_000,
        }),
      ],
      { tick: 70, marketInterestRate: 0.04 },
    );
    const snapshot = original.snapshotState();
    const restored = new DeveloperMarketSystem({ developers: [developer()] });
    restored.restoreState(snapshot);
    assert.deepEqual(restored.snapshotState(), snapshot);

    const invalid = structuredClone(snapshot) as unknown as {
      developers: Array<{ availableCapital: number }>;
    };
    invalid.developers[0]!.availableCapital = -1;
    assert.throws(
      () => restored.restoreState(invalid as never),
      /availableCapital/,
    );
  });
});

describe("development-feasibility", () => {
  type DevelopmentVariant = Readonly<{
    id: string;
    zone: string;
    baseConstructionCost: number;
    baseRent: number;
    softCostRatio: number;
    operatingExpenseRatio: number;
    baseVacancy: number;
  }>;

  const catalog = buildingCatalog as unknown as {
    BUILDING_DEFINITIONS: Record<string, { id: string; zone: string }>;
    BUILDING_VARIANTS?: Record<string, ReadonlyArray<DevelopmentVariant>>;
    getBuildingDefinition?: (id: string) => unknown;
  };

  test("building catalog exposes multiple deterministic development variants per zone", () => {
    const buildingVariants = catalog.BUILDING_VARIANTS;
    assert.ok(buildingVariants, "expected BUILDING_VARIANTS export");
    assert.equal(
      typeof catalog.getBuildingDefinition,
      "function",
      "expected getBuildingDefinition export",
    );
    assert.deepEqual(Object.keys(buildingVariants), [
      "residential",
      "commercial",
      "industrial",
    ]);

    for (const zone of ["residential", "commercial", "industrial"] as const) {
      const variants: readonly DevelopmentVariant[] =
        buildingVariants[zone] ?? [];
      assert.ok(
        variants.length >= 3,
        `${zone} should expose at least three project variants`,
      );
      assert.equal(catalog.BUILDING_DEFINITIONS[zone]!.zone, zone);
      for (const variant of variants) {
        assert.equal(catalog.getBuildingDefinition!(variant.id), variant);
        assert.ok(variant.baseConstructionCost > 0);
        assert.ok(variant.baseRent > 0);
        assert.ok(variant.softCostRatio >= 0 && variant.softCostRatio < 1);
        assert.ok(
          variant.operatingExpenseRatio >= 0 &&
            variant.operatingExpenseRatio < 1,
        );
        assert.ok(variant.baseVacancy >= 0 && variant.baseVacancy < 1);
      }
    }
  });

  const lot: Lot = {
    id: "lot:4,4",
    x: 4,
    y: 4,
    zone: "residential",
    frontageRoadKey: "4,5",
  };
  const baseContext = {
    demand: 0.8,
    taxRate: 0.1,
    personAccessibility: 0.9,
    freightAccessibility: 0.7,
    serviceQuality: 0.9,
    neighborhoodQuality: 0.9,
    utilityRatio: 1,
    constructionCostIndex: 1,
    marketInterestRate: 0.05,
    zoningMaxIntensity: "high" as const,
    marketPressure: 0.8,
    marketRentMultiplier: 1,
    marketVacancyRate: 0.1,
    landValueMultiplier: 1,
  };

  async function feasibilitySystem() {
    const module =
      await import("../src/simulation/development/DevelopmentFeasibilitySystem.ts");
    return new module.DevelopmentFeasibilitySystem();
  }

  function definition(id: string): BuildingDefinition {
    assert.equal(typeof catalog.getBuildingDefinition, "function");
    return catalog.getBuildingDefinition!(id) as BuildingDefinition;
  }

  test("higher market rent multiplier improves parcel underwriting", async () => {
    const system = await feasibilitySystem();
    const project = definition("residential_rowhouse");
    const weak = system.evaluateLot(lot, [project], {
      ...baseContext,
      marketRentMultiplier: 0.75,
    })[0]!;
    const strong = system.evaluateLot(lot, [project], {
      ...baseContext,
      marketRentMultiplier: 1.35,
    })[0]!;
    assert.ok(strong.achievableRent > weak.achievableRent);
    assert.ok(strong.netOperatingIncome > weak.netOperatingIncome);
    assert.ok(strong.returnOnCost > weak.returnOnCost);
  });

  test("higher explicit market vacancy suppresses project income and return", async () => {
    const system = await feasibilitySystem();
    const project = definition("commercial_block");
    const commercialLot: Lot = { ...lot, zone: "commercial" };
    const healthy = system.evaluateLot(commercialLot, [project], {
      ...baseContext,
      marketVacancyRate: 0.05,
    })[0]!;
    const stressed = system.evaluateLot(commercialLot, [project], {
      ...baseContext,
      marketVacancyRate: 0.28,
    })[0]!;
    assert.ok(stressed.vacancyRate > healthy.vacancyRate);
    assert.ok(stressed.effectiveGrossIncome < healthy.effectiveGrossIncome);
    assert.ok(stressed.netOperatingIncome < healthy.netOperatingIncome);
    assert.ok(stressed.returnOnCost < healthy.returnOnCost);
  });

  test("taxes financing and construction costs still suppress project return", async () => {
    const system = await feasibilitySystem();
    const project = definition("commercial_block");
    const commercialLot: Lot = { ...lot, zone: "commercial" };
    const healthy = system.evaluateLot(commercialLot, [project], {
      ...baseContext,
      taxRate: 0.08,
    })[0]!;
    const stressed = system.evaluateLot(commercialLot, [project], {
      ...baseContext,
      taxRate: 0.25,
      constructionCostIndex: 1.6,
      marketInterestRate: 0.12,
    })[0]!;
    assert.ok(stressed.propertyTaxes > healthy.propertyTaxes);
    assert.ok(
      stressed.preFinanceDevelopmentCost > healthy.preFinanceDevelopmentCost,
    );
    assert.ok(stressed.marketFinancingCost > healthy.marketFinancingCost);
    assert.ok(stressed.returnOnCost < healthy.returnOnCost);
  });

  test("higher land value multiplier raises land cost and suppresses return", async () => {
    const system = await feasibilitySystem();
    const project = definition("residential_rowhouse");
    const cheapLand = system.evaluateLot(lot, [project], {
      ...baseContext,
      landValueMultiplier: 0.65,
    })[0]!;
    const expensiveLand = system.evaluateLot(lot, [project], {
      ...baseContext,
      landValueMultiplier: 1.55,
    })[0]!;
    assert.ok(expensiveLand.landValue > cheapLand.landValue);
    assert.ok(
      expensiveLand.preFinanceDevelopmentCost >
        cheapLand.preFinanceDevelopmentCost,
    );
    assert.ok(expensiveLand.returnOnCost < cheapLand.returnOnCost);
  });

  test("minimum services utilities access and zoning intensity reject candidates explicitly", async () => {
    const system = await feasibilitySystem();
    const apartment = definition("residential_apartment");
    const result = system.evaluateLot(lot, [apartment], {
      ...baseContext,
      personAccessibility: 0.1,
      utilityRatio: 0.2,
      serviceQuality: 0.2,
      zoningMaxIntensity: "medium" as const,
    })[0]!;
    assert.equal(result.legal, false);
    assert.equal(result.feasible, false);
    assert.ok(result.rejectionReasons.includes("zoning-intensity"));
    assert.ok(result.rejectionReasons.includes("access"));
    assert.ok(result.rejectionReasons.includes("utilities"));
    assert.ok(result.rejectionReasons.includes("services"));
  });

  test("industrial underwriting weights freight access more heavily than person access for physical feasibility", async () => {
    const system = await feasibilitySystem();
    const project = definition("industrial_workshop");
    const industrialLot: Lot = { ...lot, zone: "industrial" };
    const freightRich = system.evaluateLot(industrialLot, [project], {
      ...baseContext,
      personAccessibility: 0.3,
      freightAccessibility: 1,
    })[0]!;
    const personRich = system.evaluateLot(industrialLot, [project], {
      ...baseContext,
      personAccessibility: 1,
      freightAccessibility: 0.3,
    })[0]!;
    assert.ok(freightRich.accessScore > personRich.accessScore);
    assert.ok(freightRich.riskScore < personRich.riskScore);
  });

  test("underwriting rejects invalid market and financial inputs", async () => {
    const system = await feasibilitySystem();
    const project = definition("residential_cottage");
    assert.throws(
      () =>
        system.evaluateLot(lot, [project], {
          ...baseContext,
          constructionCostIndex: Number.NaN,
        }),
      /constructionCostIndex/,
    );
    assert.throws(
      () =>
        system.evaluateLot(lot, [project], {
          ...baseContext,
          marketInterestRate: -0.01,
        }),
      /marketInterestRate/,
    );
    assert.throws(
      () =>
        system.evaluateLot(lot, [project], {
          ...baseContext,
          marketRentMultiplier: 0,
        }),
      /marketRentMultiplier/,
    );
    assert.throws(
      () =>
        system.evaluateLot(lot, [project], {
          ...baseContext,
          marketVacancyRate: 1,
        }),
      /marketVacancyRate/,
    );
    assert.throws(
      () =>
        system.evaluateLot(lot, [project], {
          ...baseContext,
          landValueMultiplier: Number.NaN,
        }),
      /landValueMultiplier/,
    );
  });
});

describe("development-integration", () => {
  const lot: Lot = {
    id: "lot:2,2",
    x: 2,
    y: 2,
    zone: "residential",
    frontageRoadKey: "2,3",
  };

  function award(overrides: Partial<DevelopmentAward> = {}): DevelopmentAward {
    return {
      id: "bid:100:lot:2,2:residential_rowhouse:local_builder",
      awardId: "development:100:lot:2,2:residential_rowhouse:local_builder",
      buildingId: "building:lot:2,2",
      lotId: lot.id,
      definitionId: "residential_rowhouse",
      zone: "residential",
      developerId: "local_builder",
      expectedReturn: 0.2,
      expectedReturnMargin: 0.1,
      requiredEquity: 30_000,
      financingCost: 2_000,
      totalDevelopmentCost: 82_000,
      preferenceBonus: 0.05,
      capitalEfficiencyBonus: 0.01,
      residualValueBonus: 0.01,
      riskPenalty: 0,
      rankScore: 0.17,
      residualLandValue: 40_000,
      awardTick: 100,
      completionTick: 170,
      releaseTick: 270,
      ...overrides,
    };
  }

  function flatTerrain(width = 8, height = 8): TerrainGrid {
    const cells: TerrainCell[] = Array.from({ length: width * height }, () => ({
      elevation: 0.5,
      water: false,
      buildable: true,
      biome: "grass" as const,
    }));
    return new TerrainGrid(width, height, cells);
  }

  function buildDevelopmentCore(withUtilities = true): SimulationCore {
    const core = new SimulationCore({
      terrain: flatTerrain(20, 12),
      startingFunds: 300_000,
      seed: 41,
    });
    assert.equal(
      core.buildRoad(
        Array.from({ length: 14 }, (_, i) => ({ x: i + 2, y: 6 })),
        "local",
      ).ok,
      true,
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
    }
    return core;
  }

  function buildOccupiedResidentialCore(withUtilities = true): SimulationCore {
    const core = buildDevelopmentCore(withUtilities);
    const residentialLot = core.lots
      .list()
      .find((item) => item.zone === "residential");
    assert.ok(residentialLot);
    core.buildings.restore([
      {
        id: `building:${residentialLot.id}`,
        lotId: residentialLot.id,
        x: residentialLot.x,
        y: residentialLot.y,
        zone: "residential",
        definitionId: "residential_cottage",
        status: "occupied",
        constructionStartedTick: 0,
        completionTick: 0,
      },
    ]);
    core.population.restore(8);
    return core;
  }

  test("BuildingSystem starts only an awarded project and preserves developer finance metadata", () => {
    const buildings = new BuildingSystem();
    const started = buildings.startDevelopment(100, lot, award());
    assert.equal(started.id, "building:lot:2,2");
    assert.equal(started.developerId, "local_builder");
    assert.equal(started.definitionId, "residential_rowhouse");
    assert.equal(started.projectCost, 82_000);
    assert.equal(started.requiredEquity, 30_000);
    assert.equal(started.awardScore, 0.17);
    assert.equal(started.status, "construction");
    assert.equal(started.completionTick, 170);
    assert.throws(
      () => buildings.startDevelopment(101, lot, award()),
      /already developed|occupied/i,
    );
  });

  test("BuildingSystem rejects an award for the wrong parcel zone or building definition", () => {
    const buildings = new BuildingSystem();
    assert.throws(
      () => buildings.startDevelopment(100, lot, award({ zone: "commercial" })),
      /zone/i,
    );
    assert.throws(
      () => buildings.startDevelopment(100, lot, award({ lotId: "lot:wrong" })),
      /lot/i,
    );
  });

  test("variant definition drives occupied capacity utilities taxes and garbage", () => {
    const terrain = flatTerrain();
    const treasury = new TreasurySystem(100_000);
    const roads = new RoadSystem(terrain);
    assert.equal(
      roads.placePath(
        [
          { x: 1, y: 3 },
          { x: 2, y: 3 },
          { x: 3, y: 3 },
        ],
        "local",
        treasury,
      ).ok,
      true,
    );
    const utilities = new UtilitySystem(terrain, roads);
    const garbage = new GarbageSystem();
    const taxes = new TaxSystem();
    const buildings = new BuildingSystem();
    buildings.startDevelopment(100, lot, award());
    buildings.tick(170);

    assert.equal(buildings.residentialCapacity(), 28);
    assert.equal(buildings.jobCapacity(), 0);
    const occupied = buildings.occupied();
    assert.equal(utilities.evaluate(occupied).power.demand, 16);
    assert.equal(utilities.evaluate(occupied).water.demand, 14);
    assert.equal(taxes.calculateRevenue(occupied).residential, 25);
    assert.equal(garbage.evaluate(occupied, roads, []).generated, 5);
  });

  test("routed waste collection also uses the awarded project variant", () => {
    const buildings = new BuildingSystem();
    buildings.startDevelopment(100, lot, award());
    buildings.tick(170);
    const waste = new WasteCollectionSystem();
    assert.equal(waste.generate(buildings.occupied(), 200), 5);
    assert.equal(
      waste.getBuildingWaste("building:lot:2,2")?.wasteGenerationRate,
      5,
    );
  });

  test("legacy fixture definition IDs retain zone-default compatibility", () => {
    const buildings = new BuildingSystem();
    buildings.restore([
      {
        id: "legacy:r",
        lotId: "lot:legacy",
        x: 2,
        y: 2,
        zone: "residential",
        definitionId: "residential_fixture",
        status: "occupied",
        constructionStartedTick: 0,
        completionTick: 0,
      },
    ]);
    assert.equal(buildings.residentialCapacity(), 10);
  });

  test("SimulationCore exposes deterministic derived land and housing market metrics", () => {
    const first = buildDevelopmentCore(true);
    const second = buildDevelopmentCore(true);
    first.step(100);
    second.step(100);

    assert.ok(first.landHousingMarketSnapshot.housingPressure >= 0);
    assert.ok(first.landHousingMarketSnapshot.housingRentIndex > 0);
    assert.ok(first.landHousingMarketSnapshot.housingVacancyRate >= 0.03);
    assert.ok(first.landHousingMarketSnapshot.housingVacancyRate <= 0.35);
    assert.deepEqual(
      first.landHousingMarketSnapshot,
      second.landHousingMarketSnapshot,
    );
  });

  test("effective affordable capacity makes unaffordable physical stock create more residential demand", () => {
    const cheap = new HousingChoiceSystem().evaluate(30, [
      {
        buildingId: "building:a",
        capacity: 20,
        monthlyRent: 400,
        personAccessibility: 0.8,
        serviceQuality: 0.8,
        neighborhoodQuality: 0.8,
        utilityRatio: 1,
      },
      {
        buildingId: "building:b",
        capacity: 20,
        monthlyRent: 450,
        personAccessibility: 0.8,
        serviceQuality: 0.8,
        neighborhoodQuality: 0.8,
        utilityRatio: 1,
      },
    ]);
    const expensive = new HousingChoiceSystem().evaluate(30, [
      {
        buildingId: "building:a",
        capacity: 20,
        monthlyRent: 1_050,
        personAccessibility: 0.8,
        serviceQuality: 0.8,
        neighborhoodQuality: 0.8,
        utilityRatio: 1,
      },
      {
        buildingId: "building:b",
        capacity: 20,
        monthlyRent: 1_150,
        personAccessibility: 0.8,
        serviceQuality: 0.8,
        neighborhoodQuality: 0.8,
        utilityRatio: 1,
      },
    ]);
    assert.equal(cheap.physicalCapacity, expensive.physicalCapacity);
    assert.ok(
      expensive.effectiveAffordableCapacity < cheap.effectiveAffordableCapacity,
    );

    const demand = new DemandSystem();
    const common = {
      population: 30,
      workforce: 20,
      employed: 18,
      totalJobs: 24,
      powerRatio: 1,
      waterRatio: 1,
      garbageRatio: 1,
      taxRates: new TaxSystem().getRates(),
      trafficJobAccessibility: 0.8,
      trafficCommercialAccessibility: 0.8,
      personAccessibility: 0.8,
      serviceQuality: 0.8,
      commercialServiceQuality: 0.8,
    } as const;
    const cheapDemand = demand.evaluate({
      ...common,
      housingCapacity: cheap.effectiveAffordableCapacity,
    });
    const expensiveDemand = demand.evaluate({
      ...common,
      housingCapacity: expensive.effectiveAffordableCapacity,
    });
    assert.ok(expensiveDemand.residential > cheapDemand.residential);
  });

  test("SimulationCore exposes deterministic aggregate housing allocation without replacing the physical cap", () => {
    const first = buildOccupiedResidentialCore();
    const second = buildOccupiedResidentialCore();
    first.step(50);
    second.step(50);

    const housing = first.housingChoiceSnapshot;
    assert.equal(
      housing.physicalCapacity,
      first.buildings.residentialCapacity(),
    );
    assert.ok(housing.physicalCapacity > 0);
    assert.ok(housing.effectiveAffordableCapacity >= 0);
    assert.ok(housing.effectiveAffordableCapacity <= housing.physicalCapacity);
    assert.ok(
      housing.affordabilityIndex >= 0 && housing.affordabilityIndex <= 1,
    );
    assert.ok(housing.housedResidents <= first.population.population);
    assert.ok(
      first.population.population <= first.buildings.residentialCapacity(),
    );
    assert.deepEqual(first.housingChoiceSnapshot, second.housingChoiceSnapshot);
  });

  test("SimulationCore exposes deterministic residential redevelopment pressure without mutating the occupied building", () => {
    const first = buildOccupiedResidentialCore(true);
    const second = buildOccupiedResidentialCore(true);
    const targetId = first.buildings.occupied()[0]!.id;
    const targetDefinition = first.buildings.occupied()[0]!.definitionId;

    first.step(50);
    second.step(50);

    const snapshot = first.redevelopmentPressureSnapshot;
    const target = snapshot.parcels.find(
      (parcel) => parcel.buildingId === targetId,
    );
    assert.ok(target);
    assert.ok(target.pressure >= 0 && target.pressure <= 1.25);
    assert.ok(Number.isFinite(snapshot.averagePressure));
    assert.deepEqual(
      first.redevelopmentPressureSnapshot,
      second.redevelopmentPressureSnapshot,
    );
    const stillOccupied = first.buildings
      .occupied()
      .find((building) => building.id === targetId);
    assert.ok(stillOccupied);
    assert.equal(stillOccupied.definitionId, targetDefinition);
  });

  test("residential redevelopment pressure is zero when utilities make higher intensity replacement infeasible", () => {
    const core = buildOccupiedResidentialCore(false);
    const targetId = core.buildings.occupied()[0]!.id;
    core.step(50);
    const target = core.redevelopmentPressureSnapshot.parcels.find(
      (parcel) => parcel.buildingId === targetId,
    );
    assert.ok(target);
    assert.equal(target.pressure, 0);
  });

  test("SimulationCore routes feasible parcels through deterministic developer awards", () => {
    const first = buildDevelopmentCore(true);
    const second = buildDevelopmentCore(true);
    first.step(600);
    second.step(600);

    assert.ok(first.buildings.list().length > 0);
    assert.ok(first.buildings.list().some((building) => building.developerId));
    assert.deepEqual(first.buildings.list(), second.buildings.list());
    assert.deepEqual(
      first.developerMarket.snapshotState(),
      second.developerMarket.snapshotState(),
    );
  });

  test("city development is blocked when infrastructure eligibility fails", () => {
    const core = buildDevelopmentCore(false);
    core.step(300);
    assert.equal(core.buildings.list().length, 0);
    assert.equal(core.developerMarket.lastAwards().length, 0);
  });

  test("city development is blocked when every developer hurdle is above expected returns", () => {
    const core = buildDevelopmentCore(true);
    const state = core.developerMarket.snapshotState();
    core.developerMarket.restoreState({
      developers: state.developers.map((developer) => ({
        ...developer,
        hurdleRate: 5,
      })),
      commitments: state.commitments,
    });
    core.step(300);
    assert.equal(core.buildings.list().length, 0);
    assert.equal(core.developerMarket.lastAwards().length, 0);
  });
});

describe("development-policy-controls", () => {
  const lot: Lot = {
    id: "lot:4,4",
    x: 4,
    y: 4,
    zone: "residential",
    frontageRoadKey: "4,5",
  };
  const baseContext = {
    demand: 0.8,
    taxRate: 0.1,
    personAccessibility: 0.9,
    freightAccessibility: 0.7,
    serviceQuality: 0.9,
    neighborhoodQuality: 0.9,
    utilityRatio: 1,
    constructionCostIndex: 1,
    marketInterestRate: 0.05,
    zoningMaxIntensity: "high" as const,
    marketPressure: 0.8,
    marketRentMultiplier: 1,
    marketVacancyRate: 0.1,
    landValueMultiplier: 1,
  };

  function flat(width = 20, height = 12): TerrainGrid {
    const cells: TerrainCell[] = Array.from({ length: width * height }, () => ({
      elevation: 0.5,
      water: false,
      buildable: true,
      biome: "grass" as const,
    }));
    return new TerrainGrid(width, height, cells);
  }

  function housingCore(): SimulationCore {
    const core = new SimulationCore({
      terrain: flat(),
      startingFunds: 500_000,
      seed: 812,
    });
    assert.equal(
      core.buildRoad(
        Array.from({ length: 14 }, (_, i) => ({ x: i + 2, y: 6 })),
        "collector",
      ).ok,
      true,
    );
    core.paintZone(
      [
        { x: 4, y: 5 },
        { x: 5, y: 5 },
        { x: 6, y: 5 },
      ],
      "residential",
    );
    assert.equal(core.placeUtility("power", 4, 7).ok, true);
    assert.equal(core.placeUtility("water", 8, 7).ok, true);
    const lots = core.lots
      .list()
      .filter((item) => item.zone === "residential")
      .sort((a, b) => a.id.localeCompare(b.id));
    core.buildings.restore(
      lots.map((item) => ({
        id: `building:${item.id}`,
        lotId: item.id,
        x: item.x,
        y: item.y,
        zone: "residential" as const,
        definitionId: "residential_cottage",
        status: "occupied" as const,
        constructionStartedTick: 0,
        completionTick: 0,
      })),
    );
    core.population.restore(12);
    core.step(10);
    return core;
  }

  test("development policy state is bounded, deterministic, and density bonus raises residential intensity by one tier", () => {
    const policy = new DevelopmentPolicySystem();
    assert.deepEqual(policy.snapshot(), {
      densityBonus: 0,
      affordableHousingShare: 0,
      developmentFeeRate: 0,
      permittingCostReduction: 0,
      redevelopmentAffordableFloor: 0.85,
      lowerIncomeRelocationProtection: 0.9,
    });
    const state = policy.update({
      densityBonus: 1,
      affordableHousingShare: 0.2,
      developmentFeeRate: 0.06,
      permittingCostReduction: 0.25,
      redevelopmentAffordableFloor: 0.95,
      lowerIncomeRelocationProtection: 0.97,
    } as any);
    assert.equal(policy.adjustMaxIntensity("residential", "medium"), "high");
    assert.equal(policy.adjustMaxIntensity("commercial", "medium"), "medium");
    assert.equal(
      (policy.snapshot() as any).lowerIncomeRelocationProtection,
      0.97,
    );
    assert.deepEqual(policy.snapshot(), state);
    assert.throws(
      () => policy.update({ affordableHousingShare: 0.31 }),
      /affordableHousingShare/i,
    );
    assert.throws(
      () => policy.update({ redevelopmentAffordableFloor: 0.7 }),
      /redevelopmentAffordableFloor/i,
    );
    assert.throws(
      () => policy.update({ lowerIncomeRelocationProtection: 0.49 } as any),
      /lowerIncomeRelocationProtection/i,
    );
    assert.throws(
      () => policy.update({ lowerIncomeRelocationProtection: 1.01 } as any),
      /lowerIncomeRelocationProtection/i,
    );
  });

  test("affordable requirement and development fee weaken residential underwriting while permitting incentive offsets cost", () => {
    const system = new DevelopmentFeasibilitySystem();
    const definition = getBuildingDefinition("residential_rowhouse");
    assert.ok(definition);
    const baseline = system.evaluateLot(lot, [definition], baseContext)[0]!;
    const regulated = system.evaluateLot(lot, [definition], {
      ...baseContext,
      policyAffordableHousingShare: 0.2,
      policyDevelopmentFeeRate: 0.08,
    })[0]!;
    const incentivized = system.evaluateLot(lot, [definition], {
      ...baseContext,
      policyAffordableHousingShare: 0.2,
      policyDevelopmentFeeRate: 0.08,
      policyPermittingCostReduction: 0.5,
    })[0]!;
    assert.ok(regulated.achievableRent < baseline.achievableRent);
    assert.ok(regulated.totalDevelopmentCost > baseline.totalDevelopmentCost);
    assert.ok(regulated.returnOnCost < baseline.returnOnCost);
    assert.ok(
      incentivized.totalDevelopmentCost < regulated.totalDevelopmentCost,
    );
  });

  test("redevelopment affordable-capacity floor is policy-controlled instead of hard-coded", () => {
    const system = new RedevelopmentExecutionSystem();
    const replacement = new DevelopmentFeasibilitySystem().evaluateLot(
      lot,
      [getBuildingDefinition("residential_rowhouse")!],
      baseContext,
    )[0]!;
    const input = {
      pressure: {
        buildingId: "building:lot:4,4",
        lotId: lot.id,
        existingDefinitionId: "residential_cottage",
        bestReplacementDefinitionId: replacement.definitionId,
        currentUseValue: 20_000,
        demolitionCost: 1_000,
        displacementCost: 1_000,
        netRedevelopmentValue: 30_000,
        pressure: 0.5,
      },
      residentCapacity: 10,
      affordabilityScore: 1,
      replacementEvaluation: replacement,
    } as const;
    const permissive = system.evaluate(
      {
        population: 80,
        physicalCapacity: 100,
        effectiveAffordableCapacity: 85,
        unplacedResidents: 0,
        minimumAffordableShare: 0.9,
      },
      [input],
    );
    const protective = system.evaluate(
      {
        population: 80,
        physicalCapacity: 100,
        effectiveAffordableCapacity: 85,
        unplacedResidents: 0,
        minimumAffordableShare: 0.95,
      },
      [input],
    );
    assert.equal(permissive.decisions[0]?.reason, "admitted");
    assert.equal(protective.decisions[0]?.reason, "affordable-capacity");
  });

  test("lower-income relocation protection blocks redevelopment when affordable slack cannot rehouse protected occupants", () => {
    const system = new RedevelopmentExecutionSystem();
    const replacement = new DevelopmentFeasibilitySystem().evaluateLot(
      lot,
      [getBuildingDefinition("residential_rowhouse")!],
      baseContext,
    )[0]!;
    const input = {
      pressure: {
        buildingId: "building:lot:4,4",
        lotId: lot.id,
        existingDefinitionId: "residential_cottage",
        bestReplacementDefinitionId: replacement.definitionId,
        currentUseValue: 20_000,
        demolitionCost: 1_000,
        displacementCost: 1_000,
        netRedevelopmentValue: 30_000,
        pressure: 0.5,
      },
      residentCapacity: 10,
      affordabilityScore: 1,
      displacedLowerIncomeResidents: 8,
      lowerIncomeAffordableSlack: 6,
      replacementEvaluation: replacement,
    } as any;
    const result = system.evaluate(
      {
        population: 50,
        physicalCapacity: 100,
        effectiveAffordableCapacity: 90,
        unplacedResidents: 0,
        minimumAffordableShare: 0.85,
        lowerIncomeRelocationProtection: 0.9,
      } as any,
      [input],
    );
    assert.equal(result.decisions[0]?.reason, "lower-income-relocation");
  });

  test("SimulationCore policy controls change aggregate affordability and persist in Save V7", () => {
    const core = housingCore();
    const baselineAffordability = core.housingChoiceSnapshot.affordabilityIndex;
    const policy = core.setDevelopmentPolicy({
      densityBonus: 1,
      affordableHousingShare: 0.25,
      developmentFeeRate: 0.04,
      permittingCostReduction: 0.2,
      redevelopmentAffordableFloor: 0.95,
      lowerIncomeRelocationProtection: 0.96,
    } as any);
    assert.deepEqual(core.developmentPolicySnapshot, policy);
    assert.ok(
      core.housingChoiceSnapshot.affordabilityIndex >= baselineAffordability,
    );
    const save = serializeCore(core);
    assert.deepEqual(save.developmentPolicy, policy);
    const loaded = hydrateCore(structuredClone(save));
    assert.deepEqual(loaded.developmentPolicySnapshot, policy);
    assert.deepEqual(serializeCore(loaded), save);
  });
});

describe("development-policy-presentation", () => {
  const state = {
    densityBonus: 1 as const,
    affordableHousingShare: 0.2,
    developmentFeeRate: 0.05,
    permittingCostReduction: 0.25,
    redevelopmentAffordableFloor: 0.95,
    lowerIncomeRelocationProtection: 0.9,
  };

  test("development policy panel exposes all approved player controls and current values", () => {
    const html = new DevelopmentPolicyPanel().render(state);
    for (const label of [
      "Density bonus",
      "Affordable housing",
      "Development fee",
      "Permitting incentive",
      "Redevelopment affordability floor",
      "Lower-income relocation protection",
    ]) {
      assert.match(html, new RegExp(label, "i"));
    }
    assert.match(html, /data-policy="densityBonus"/);
    assert.match(html, /data-policy="affordableHousingShare"/);
    assert.match(html, /data-policy="developmentFeeRate"/);
    assert.match(html, /data-policy="permittingCostReduction"/);
    assert.match(html, /data-policy="redevelopmentAffordableFloor"/);
    assert.match(html, /data-policy="lowerIncomeRelocationProtection"/);
    assert.match(html, /data-testid="policy-lower-income-relocation"/);
    assert.match(html, /value="20"/);
    assert.match(html, /value="5"/);
    assert.match(html, /value="25"/);
    assert.match(html, /value="95"/);
    assert.match(html, /value="90"/);
    assert.match(html, /Apply policy/i);
  });
});

describe("housing-choice", () => {
  const baseOption: HousingOption = {
    buildingId: "building:base",
    capacity: 20,
    monthlyRent: 500,
    personAccessibility: 0.75,
    serviceQuality: 0.75,
    neighborhoodQuality: 0.75,
    utilityRatio: 1,
  };

  function option(overrides: Partial<HousingOption>): HousingOption {
    return { ...baseOption, ...overrides };
  }

  test("cheaper otherwise-equivalent housing attracts more residents", () => {
    const cheap = option({ buildingId: "building:cheap", monthlyRent: 420 });
    const expensive = option({
      buildingId: "building:expensive",
      monthlyRent: 900,
    });

    const result = new HousingChoiceSystem().evaluate(30, [expensive, cheap]);

    assert.ok(
      result.byBuilding["building:cheap"]!.assignedResidents >
        result.byBuilding["building:expensive"]!.assignedResidents,
    );
    assert.ok(result.effectiveAffordableCapacity < result.physicalCapacity);
    assert.equal(result.housedResidents, 30);
    assert.equal(result.unplacedResidents, 0);
  });

  test("materially better quality can outweigh a modest rent premium", () => {
    const lowerQuality = option({
      buildingId: "building:lower-quality",
      monthlyRent: 500,
      personAccessibility: 0.25,
      serviceQuality: 0.25,
      neighborhoodQuality: 0.25,
      utilityRatio: 0.4,
    });
    const higherQuality = option({
      buildingId: "building:higher-quality",
      monthlyRent: 550,
      personAccessibility: 1,
      serviceQuality: 1,
      neighborhoodQuality: 1,
      utilityRatio: 1,
    });

    const result = new HousingChoiceSystem().evaluate(20, [
      lowerQuality,
      higherQuality,
    ]);

    assert.ok(
      result.byBuilding["building:higher-quality"]!.assignedResidents >
        result.byBuilding["building:lower-quality"]!.assignedResidents,
    );
  });

  test("higher rents reduce affordable capacity and affordability while increasing cost burden", () => {
    const affordableSystem = new HousingChoiceSystem();
    const expensiveSystem = new HousingChoiceSystem();
    const affordable = affordableSystem.evaluate(30, [
      option({ buildingId: "building:a", monthlyRent: 400 }),
      option({ buildingId: "building:b", monthlyRent: 450 }),
    ]);
    const expensive = expensiveSystem.evaluate(30, [
      option({ buildingId: "building:a", monthlyRent: 1_050 }),
      option({ buildingId: "building:b", monthlyRent: 1_150 }),
    ]);

    assert.ok(
      expensive.effectiveAffordableCapacity <
        affordable.effectiveAffordableCapacity,
    );
    assert.ok(expensive.affordabilityIndex < affordable.affordabilityIndex);
    assert.ok(expensive.costBurdenShare > affordable.costBurdenShare);
    assert.ok(
      expensive.costBurdenedResidents > affordable.costBurdenedResidents,
    );
  });

  test("housing allocation respects physical capacity and total population", () => {
    const result = new HousingChoiceSystem().evaluate(100, [
      option({ buildingId: "building:a", capacity: 12, monthlyRent: 420 }),
      option({ buildingId: "building:b", capacity: 18, monthlyRent: 520 }),
    ]);

    assert.equal(result.physicalCapacity, 30);
    assert.equal(result.housedResidents, 30);
    assert.equal(result.unplacedResidents, 70);
    assert.ok(result.byBuilding["building:a"]!.assignedResidents <= 12);
    assert.ok(result.byBuilding["building:b"]!.assignedResidents <= 18);
    assert.ok(result.effectiveAffordableCapacity >= 0);
    assert.ok(result.effectiveAffordableCapacity <= result.physicalCapacity);
  });

  test("housing choice is deterministic and independent of option input order", () => {
    const first = new HousingChoiceSystem();
    const second = new HousingChoiceSystem();
    const options = [
      option({ buildingId: "building:c", capacity: 12, monthlyRent: 650 }),
      option({ buildingId: "building:a", capacity: 14, monthlyRent: 450 }),
      option({ buildingId: "building:b", capacity: 16, monthlyRent: 520 }),
    ];

    const a = first.evaluate(35, options);
    const b = second.evaluate(35, [...options].reverse());

    assert.deepEqual(a, b);
    assert.deepEqual(first.snapshot(), second.snapshot());
  });

  test("empty housing stock yields finite zero allocation and neutral affordability", () => {
    const result = new HousingChoiceSystem().evaluate(25, []);

    assert.equal(result.population, 25);
    assert.equal(result.physicalCapacity, 0);
    assert.equal(result.effectiveAffordableCapacity, 0);
    assert.equal(result.housedResidents, 0);
    assert.equal(result.unplacedResidents, 25);
    assert.equal(result.affordabilityIndex, 1);
    assert.equal(result.costBurdenedResidents, 0);
    assert.equal(result.costBurdenShare, 0);
    assert.deepEqual(result.byBuilding, {});
  });

  test("housing choice rejects invalid population and option inputs", () => {
    const system = new HousingChoiceSystem();
    assert.throws(() => system.evaluate(-1, []), /population/);
    assert.throws(() => system.evaluate(Number.NaN, []), /population/);
    assert.throws(
      () => system.evaluate(10, [option({ capacity: -1 })]),
      /capacity/,
    );
    assert.throws(
      () =>
        system.evaluate(10, [
          option({ monthlyRent: Number.POSITIVE_INFINITY }),
        ]),
      /monthlyRent/,
    );
    assert.throws(
      () => system.evaluate(10, [option({ personAccessibility: Number.NaN })]),
      /personAccessibility/,
    );
  });
});

describe("housing-core-integration", () => {
  test("SimulationCore owns tenure and relocation systems and exposes conserved housing snapshots", () => {
    const core = new SimulationCore({ width: 16, height: 10, seed: 1701 });
    const integrated = core as unknown as {
      housingTenure?: { snapshot(): unknown };
      housingRelocation?: {
        snapshotState(): {
          allocations: readonly unknown[];
          unplaced: readonly unknown[];
        };
      };
      housingTenureSnapshot?: { options: readonly unknown[] };
      housingRelocationSnapshot?: {
        population: number;
        housedResidents: number;
        unplacedResidents: number;
      };
    };

    assert.equal(typeof integrated.housingTenure?.snapshot, "function");
    assert.equal(
      typeof integrated.housingRelocation?.snapshotState,
      "function",
    );
    assert.ok(integrated.housingTenureSnapshot);
    assert.ok(integrated.housingRelocationSnapshot);
    const snapshot = integrated.housingRelocationSnapshot!;
    assert.equal(
      snapshot.housedResidents + snapshot.unplacedResidents,
      snapshot.population,
    );
    assert.equal(snapshot.population, core.population.population);
  });

  test("housing core reconciliation remains conserved across a regular city cycle", () => {
    const core = new SimulationCore({ width: 16, height: 10, seed: 1702 });
    core.step(50);
    const snapshot = (core as any).housingRelocationSnapshot;
    assert.ok(snapshot);
    assert.equal(
      snapshot.housedResidents + snapshot.unplacedResidents,
      core.population.population,
    );
  });
});

describe("housing-tenure-relocation", () => {
  async function loadRelocationModule(): Promise<Record<string, any>> {
    try {
      return await import("../src/simulation/housing/HousingRelocationSystem.ts");
    } catch {
      return {};
    }
  }

  const baseInput: HousingTenureBuildingInput = Object.freeze({
    buildingId: "home",
    intensity: "low",
    capacity: 100,
    askingRent: 1_000,
    personAccessibility: 0.8,
    serviceQuality: 0.8,
    neighborhoodQuality: 0.8,
    utilityRatio: 0.9,
  });

  function tenureOptions(
    inputs: readonly HousingTenureBuildingInput[],
  ): readonly HousingTenureOption[] {
    return new HousingTenureSystem().evaluate(0.045, inputs).options;
  }

  test("housing tenure splits physical capacity by residential intensity", () => {
    const system = new HousingTenureSystem();

    const low = system.evaluate(0.045, [baseInput]);
    const lowHome = low.byBuilding.home;
    assert.ok(lowHome);
    assert.equal(lowHome.totalCapacity, 100);
    assert.equal(lowHome.ownershipCapacity, 60);
    assert.equal(lowHome.rentalCapacity, 40);

    const medium = system.evaluate(0.045, [
      { ...baseInput, intensity: "medium" },
    ]);
    const mediumHome = medium.byBuilding.home;
    assert.ok(mediumHome);
    assert.equal(mediumHome.ownershipCapacity, 40);
    assert.equal(mediumHome.rentalCapacity, 60);

    const high = system.evaluate(0.045, [{ ...baseInput, intensity: "high" }]);
    const highHome = high.byBuilding.home;
    assert.ok(highHome);
    assert.equal(highHome.ownershipCapacity, 25);
    assert.equal(highHome.rentalCapacity, 75);
  });

  test("housing tenure passes through asking rent and derives finite owner economics", () => {
    const system = new HousingTenureSystem();

    const snapshot = system.evaluate(0.045, [baseInput]);
    const economics = snapshot.byBuilding.home!;
    assert.equal(economics.askingRent, 1_000);
    assert.ok(Number.isFinite(economics.impliedPurchasePrice));
    assert.ok(economics.impliedPurchasePrice > 0);
    assert.ok(Number.isFinite(economics.monthlyOwnerCost));
    assert.ok(economics.monthlyOwnerCost > 0);

    const renter = snapshot.options.find(
      (option) => option.tenure === "renter",
    );
    const owner = snapshot.options.find((option) => option.tenure === "owner");
    assert.equal(renter?.monthlyCost, 1_000);
    assert.equal(renter?.capacity, 40);
    assert.equal(owner?.capacity, 60);
    assert.equal(owner?.impliedPurchasePrice, economics.impliedPurchasePrice);
  });

  test("higher financing rates increase monthly owner burden under identical rent conditions", () => {
    const system = new HousingTenureSystem();

    const lowRate = system.evaluate(0.045, [baseInput]).byBuilding.home!;
    const highRate = system.evaluate(0.1, [baseInput]).byBuilding.home!;

    assert.ok(highRate.monthlyOwnerCost > lowRate.monthlyOwnerCost);
  });

  test("persistent housing initialization conserves population, respects capacity, and is input-order deterministic", async () => {
    const module = await loadRelocationModule();
    assert.equal(typeof module.HousingRelocationSystem, "function");
    const options = tenureOptions([
      {
        ...baseInput,
        buildingId: "building:a",
        capacity: 60,
        askingRent: 500,
      },
      {
        ...baseInput,
        buildingId: "building:b",
        intensity: "medium",
        capacity: 60,
        askingRent: 550,
      },
    ]);

    const first = new module.HousingRelocationSystem();
    const second = new module.HousingRelocationSystem();
    const a = first.initialize(80, options);
    const b = second.initialize(80, [...options].reverse());

    assert.equal(a.housedResidents + a.unplacedResidents, 80);
    assert.deepEqual(first.snapshotState(), second.snapshotState());
    assert.deepEqual(a, b);

    for (const option of options) {
      const assigned = first
        .snapshotState()
        .allocations.filter(
          (allocation: any) =>
            allocation.buildingId === option.buildingId &&
            allocation.tenure === option.tenure,
        )
        .reduce(
          (sum: number, allocation: any) => sum + allocation.residents,
          0,
        );
      assert.ok(assigned <= option.capacity + 1e-9);
    }
  });

  test("displacing a building moves its actual cohorts into the displaced search queue and rehousing preserves resident mass", async () => {
    const module = await loadRelocationModule();
    assert.equal(typeof module.HousingRelocationSystem, "function");
    const system = new module.HousingRelocationSystem();
    const initialOptions = tenureOptions([
      {
        ...baseInput,
        buildingId: "building:a",
        capacity: 60,
        askingRent: 450,
      },
      {
        ...baseInput,
        buildingId: "building:b",
        capacity: 20,
        askingRent: 900,
      },
    ]);
    system.initialize(50, initialOptions);

    const before = system.snapshotState();
    const occupantsOfA = before.allocations
      .filter((allocation: any) => allocation.buildingId === "building:a")
      .reduce((sum: number, allocation: any) => sum + allocation.residents, 0);
    assert.ok(occupantsOfA > 0);

    const displaced = system.displaceBuilding("building:a");
    assert.equal(displaced, occupantsOfA);
    assert.equal(
      system
        .snapshotState()
        .unplaced.filter((cohort: any) => cohort.displaced)
        .reduce((sum: number, cohort: any) => sum + cohort.residents, 0),
      occupantsOfA,
    );

    const replacementOptions = tenureOptions([
      {
        ...baseInput,
        buildingId: "building:b",
        intensity: "medium",
        capacity: 100,
        askingRent: 500,
      },
    ]);
    const after = system.reconcile({
      population: 50,
      options: replacementOptions,
      allowVoluntaryMoves: false,
    });
    assert.equal(after.housedResidents + after.unplacedResidents, 50);
    assert.ok(after.rehousedDisplacedResidentsThisCycle > 0);
    assert.equal(
      system
        .snapshotState()
        .allocations.some(
          (allocation: any) => allocation.buildingId === "building:a",
        ),
      false,
    );
  });

  test("failed displaced search remains explicit unplaced state rather than disappearing", async () => {
    const module = await loadRelocationModule();
    assert.equal(typeof module.HousingRelocationSystem, "function");
    const system = new module.HousingRelocationSystem();
    const options = tenureOptions([
      {
        ...baseInput,
        buildingId: "building:a",
        capacity: 100,
        askingRent: 450,
      },
    ]);
    system.initialize(40, options);
    const displaced = system.displaceBuilding("building:a");
    assert.ok(displaced > 0);

    const snapshot = system.reconcile({
      population: 40,
      options: [],
      allowVoluntaryMoves: false,
    });
    const state = system.snapshotState();
    assert.equal(snapshot.housedResidents, 0);
    assert.equal(snapshot.unplacedResidents, 40);
    assert.equal(snapshot.failedSearchResidentsThisCycle, 40);
    assert.equal(
      state.unplaced.reduce(
        (sum: number, cohort: any) => sum + cohort.residents,
        0,
      ),
      40,
    );
    assert.ok(state.unplaced.every((cohort: any) => cohort.displaced));
  });

  test("severely burdened residents stay housed when no better alternative exists", async () => {
    const module = await loadRelocationModule();
    assert.equal(typeof module.HousingRelocationSystem, "function");
    const system = new module.HousingRelocationSystem();
    const expensive = tenureOptions([
      {
        ...baseInput,
        buildingId: "building:a",
        capacity: 100,
        askingRent: 2_500,
      },
    ]);
    const initialized = system.initialize(30, expensive);
    assert.equal(initialized.unplacedResidents, 0);

    const after = system.reconcile({
      population: 30,
      options: expensive,
      allowVoluntaryMoves: true,
    });
    assert.equal(after.housedResidents, 30);
    assert.equal(after.unplacedResidents, 0);
    assert.ok(after.costBurdenedResidents > 0);
  });
});

describe("land-housing-market", () => {
  const baseInputs = {
    demand: { residential: 0.7, commercial: 0.3, industrial: 0.25 },
    population: 80,
    residentialCapacity: 100,
    employmentUtilization: 0.75,
    personAccessibility: 0.8,
    freightAccessibility: 0.7,
    serviceQuality: 0.8,
    utilityRatio: 0.95,
  } as const;

  const goodParcel = {
    personAccessibility: 0.85,
    freightAccessibility: 0.75,
    serviceQuality: 0.85,
    neighborhoodQuality: 0.85,
    utilityRatio: 1,
    frontageAccessBonus: 0.07,
  } as const;

  test("tight residential capacity increases housing pressure and rent while reducing vacancy", () => {
    const scarceSystem = new LandHousingMarketSystem();
    const abundantSystem = new LandHousingMarketSystem();

    const scarce = scarceSystem.evaluate({
      ...baseInputs,
      population: 95,
      residentialCapacity: 100,
    });
    const abundant = abundantSystem.evaluate({
      ...baseInputs,
      population: 30,
      residentialCapacity: 100,
    });

    assert.ok(scarce.housingPressure > abundant.housingPressure);
    assert.ok(scarce.housingRentIndex > abundant.housingRentIndex);
    assert.ok(scarce.housingVacancyRate < abundant.housingVacancyRate);
  });

  test("stronger commercial demand raises commercial rent and land indexes", () => {
    const weak = new LandHousingMarketSystem().evaluate({
      ...baseInputs,
      demand: { ...baseInputs.demand, commercial: -0.4 },
    });
    const strong = new LandHousingMarketSystem().evaluate({
      ...baseInputs,
      demand: { ...baseInputs.demand, commercial: 0.95 },
    });

    assert.ok(
      strong.zones.commercial.marketPressure >
        weak.zones.commercial.marketPressure,
    );
    assert.ok(
      strong.zones.commercial.rentIndex > weak.zones.commercial.rentIndex,
    );
    assert.ok(
      strong.zones.commercial.landValueIndex >
        weak.zones.commercial.landValueIndex,
    );
    assert.ok(
      strong.zones.commercial.vacancyRate < weak.zones.commercial.vacancyRate,
    );
  });

  test("industrial parcel signals weight freight access more heavily than person access", () => {
    const system = new LandHousingMarketSystem();
    system.evaluate(baseInputs);

    const freightRich = system.parcelSignal("industrial", {
      ...goodParcel,
      personAccessibility: 0.3,
      freightAccessibility: 1,
    });
    const personRich = system.parcelSignal("industrial", {
      ...goodParcel,
      personAccessibility: 1,
      freightAccessibility: 0.3,
    });

    assert.ok(
      freightRich.marketRentMultiplier > personRich.marketRentMultiplier,
    );
    assert.ok(freightRich.landValueMultiplier > personRich.landValueMultiplier);
    assert.ok(freightRich.marketVacancyRate < personRich.marketVacancyRate);
  });

  test("local service and utility deficiencies weaken parcel economics", () => {
    const system = new LandHousingMarketSystem();
    system.evaluate(baseInputs);

    const healthy = system.parcelSignal("residential", goodParcel);
    const deficient = system.parcelSignal("residential", {
      ...goodParcel,
      serviceQuality: 0.2,
      neighborhoodQuality: 0.25,
      utilityRatio: 0.2,
    });

    assert.ok(healthy.marketRentMultiplier > deficient.marketRentMultiplier);
    assert.ok(healthy.landValueMultiplier > deficient.landValueMultiplier);
    assert.ok(healthy.marketVacancyRate < deficient.marketVacancyRate);
  });

  test("identical market inputs and parcel context are deterministic", () => {
    const first = new LandHousingMarketSystem();
    const second = new LandHousingMarketSystem();

    assert.deepEqual(first.evaluate(baseInputs), second.evaluate(baseInputs));
    assert.deepEqual(
      first.parcelSignal("commercial", goodParcel),
      second.parcelSignal("commercial", goodParcel),
    );
    assert.deepEqual(first.snapshot(), second.snapshot());
  });

  test("market rejects invalid non-finite and negative count inputs", () => {
    const system = new LandHousingMarketSystem();
    assert.throws(
      () => system.evaluate({ ...baseInputs, population: -1 }),
      /population/,
    );
    assert.throws(
      () => system.evaluate({ ...baseInputs, residentialCapacity: -1 }),
      /residentialCapacity/,
    );
    assert.throws(
      () => system.evaluate({ ...baseInputs, personAccessibility: Number.NaN }),
      /personAccessibility/,
    );
    system.evaluate(baseInputs);
    assert.throws(
      () =>
        system.parcelSignal("residential", {
          ...goodParcel,
          utilityRatio: Number.POSITIVE_INFINITY,
        }),
      /utilityRatio/,
    );
  });
});

describe("land-housing-presentation", () => {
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
    assert.equal(
      core.paintZone(zoneCells, "residential").painted,
      buildingCount,
    );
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
        const allocation =
          core.housingChoiceSnapshot.byBuilding[cell.buildingId];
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
});

describe("phase7-tenure-relocation-invariants", () => {
  function flatTerrain(width = 30, height = 18): TerrainGrid {
    const cells: TerrainCell[] = Array.from({ length: width * height }, () => ({
      elevation: 0.5,
      water: false,
      buildable: true,
      biome: "grass" as const,
    }));
    return new TerrainGrid(width, height, cells);
  }

  function buildHousingCity(): SimulationCore {
    const core = new SimulationCore({
      terrain: flatTerrain(),
      startingFunds: 1_000_000,
      seed: 7441,
    });
    assert.equal(
      core.buildRoad(
        Array.from({ length: 22 }, (_, index) => ({ x: index + 3, y: 10 })),
        "collector",
      ).ok,
      true,
    );
    const residentialCells = Array.from({ length: 6 }, (_, index) => ({
      x: index + 5,
      y: 9,
    }));
    assert.equal(
      core.paintZone(residentialCells, "residential").painted,
      residentialCells.length,
    );
    assert.equal(core.placeUtility("power", 6, 11).ok, true);
    assert.equal(core.placeUtility("water", 10, 11).ok, true);

    const lots = core.lots
      .list()
      .filter((lot) => lot.zone === "residential")
      .sort((a, b) => a.id.localeCompare(b.id));
    assert.equal(lots.length, 6);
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
    core.population.restore(45);
    core.setDevelopmentPolicy({
      affordableHousingShare: 0.15,
      redevelopmentAffordableFloor: 0.9,
      lowerIncomeRelocationProtection: 0.95,
    });
    core.step(10);
    return core;
  }

  function assertHousingInvariants(core: SimulationCore): void {
    const state = core.housingRelocation.snapshotState();
    const snapshot = core.housingRelocationSnapshot;
    const represented =
      state.allocations.reduce((sum, item) => sum + item.residents, 0) +
      state.unplaced.reduce((sum, item) => sum + item.residents, 0);
    assert.ok(
      Math.abs(represented - core.population.population) < 1e-6,
      "authoritative relocation state must conserve population",
    );
    assert.ok(
      Math.abs(
        snapshot.housedResidents +
          snapshot.unplacedResidents -
          snapshot.population,
      ) < 1e-6,
      "housing snapshot must conserve population",
    );
    assert.ok(
      Math.abs(
        snapshot.renterResidents +
          snapshot.ownerResidents -
          snapshot.housedResidents,
      ) < 1e-6,
      "tenure totals must equal housed residents",
    );

    for (const value of [
      snapshot.renterShare,
      snapshot.ownerShare,
      snapshot.rentalVacancyRate,
      snapshot.ownershipVacancyRate,
    ]) {
      assert.ok(Number.isFinite(value));
      assert.ok(value >= 0 && value <= 1);
    }

    const capacityByOption = new Map<string, number>(
      core.housingTenureSnapshot.options.map((option) => [
        `${option.buildingId}|${option.tenure}`,
        option.capacity,
      ]),
    );
    const assignedByOption = new Map<string, number>();
    for (const allocation of state.allocations) {
      assert.ok(
        Number.isFinite(allocation.residents) && allocation.residents >= 0,
      );
      const key = `${allocation.buildingId}|${allocation.tenure}`;
      assert.ok(
        capacityByOption.has(key),
        `allocation must reference a current tenure option: ${key}`,
      );
      assignedByOption.set(
        key,
        (assignedByOption.get(key) ?? 0) + allocation.residents,
      );
    }
    for (const [key, residents] of assignedByOption) {
      assert.ok(
        residents <= (capacityByOption.get(key) ?? 0) + 1e-6,
        `allocation must not exceed tenure capacity: ${key}`,
      );
    }
    for (const unplaced of state.unplaced) {
      assert.ok(Number.isFinite(unplaced.residents) && unplaced.residents >= 0);
    }

    for (const building of Object.values(snapshot.byBuilding)) {
      assert.ok(
        Math.abs(
          building.renterResidents +
            building.ownerResidents -
            building.assignedResidents,
        ) < 1e-6,
      );
      assert.ok(
        Number.isFinite(building.rentalOccupancyRate) &&
          building.rentalOccupancyRate >= 0 &&
          building.rentalOccupancyRate <= 1,
      );
      assert.ok(
        Number.isFinite(building.ownershipOccupancyRate) &&
          building.ownershipOccupancyRate >= 0 &&
          building.ownershipOccupancyRate <= 1,
      );
    }

    for (const total of Object.values(snapshot.totals)) {
      assert.ok(Number.isFinite(total) && total >= 0);
    }
  }

  test("Phase 7 tenure and relocation remain conserved and bounded through long-run city cycles, displacement, policy changes, and current Save V9", () => {
    const core = buildHousingCity();
    assertHousingInvariants(core);

    let displaced = false;
    for (let cycle = 0; cycle < 30; cycle++) {
      if (cycle === 5) {
        const target = Object.values(core.housingRelocationSnapshot.byBuilding)
          .filter((item) => item.assignedResidents > 0)
          .sort((a, b) => a.buildingId.localeCompare(b.buildingId))[0];
        assert.ok(
          target,
          "expected an occupied residential cohort before forced displacement",
        );
        const building = core.buildings.getById(target.buildingId);
        assert.ok(building);
        const result = core.bulldozeAt(building.x, building.y);
        assert.deepEqual(result, { ok: true, kind: "building" });
        assert.ok(
          core.housingRelocationSnapshot.displacedResidentsThisCycle > 0,
        );
        displaced = true;
        assertHousingInvariants(core);
      }

      if (cycle === 15) {
        core.setDevelopmentPolicy({
          affordableHousingShare: 0.25,
          lowerIncomeRelocationProtection: 1,
        });
        assertHousingInvariants(core);
      }

      core.step(50);
      assertHousingInvariants(core);
    }
    assert.equal(displaced, true);

    const save = serializeCore(core);
    assert.equal(save.saveVersion, 12);
    assert.deepEqual(save.housingState, core.housingRelocation.snapshotState());
    const loaded = hydrateCore(structuredClone(save));
    assertHousingInvariants(loaded);
    assert.deepEqual(serializeCore(loaded), save);
  });
});

describe("phase7-tenure-relocation-review-regressions", () => {
  const quality = Object.freeze({
    personAccessibility: 0.8,
    serviceQuality: 0.8,
    neighborhoodQuality: 0.8,
    utilityRatio: 1,
  });

  function renterOption(
    buildingId: string,
    monthlyCost: number,
  ): HousingTenureOption {
    return Object.freeze({
      buildingId,
      tenure: "renter",
      capacity: 10,
      monthlyCost,
      monthlyRent: monthlyCost,
      ...quality,
    });
  }

  function feasibleReplacement(lotId: string): DevelopmentFeasibilityResult {
    return Object.freeze({
      lotId,
      definitionId: "residential_rowhouse",
      zone: "residential",
      legal: true,
      feasible: true,
      landValue: 10,
      accessScore: 1,
      achievableRent: 1_000,
      rentableCapacity: 10,
      grossPotentialRent: 120_000,
      vacancyRate: 0.05,
      effectiveGrossIncome: 114_000,
      operatingExpenses: 20_000,
      propertyTaxes: 5_000,
      netOperatingIncome: 20,
      hardConstructionCost: 60,
      softCosts: 10,
      sitePreparationCost: 10,
      preFinanceDevelopmentCost: 100,
      marketFinancingCost: 10,
      totalDevelopmentCost: 110,
      capRate: 0.06,
      stabilizedValue: 150,
      yieldOnCost: 20 / 110,
      returnOnCost: 40 / 110,
      residualLandValue: 50,
      riskScore: 0.2,
      rejectionReasons: Object.freeze([]),
    });
  }

  function redevelopmentInput(lotId: string): RedevelopmentExecutionInput {
    return Object.freeze({
      pressure: Object.freeze({
        buildingId: `building:${lotId}`,
        lotId,
        existingDefinitionId: "residential_cottage",
        bestReplacementDefinitionId: "residential_rowhouse",
        currentUseValue: 10,
        demolitionCost: 0,
        displacementCost: 0,
        netRedevelopmentValue: 20,
        pressure: 0.5,
      }),
      residentCapacity: 10,
      affordabilityScore: 1,
      displacedLowerIncomeResidents: 10,
      lowerIncomeAffordableSlack: 18,
      replacementEvaluation: feasibleReplacement(lotId),
    });
  }

  test("derived housing refresh preserves the latest relocation-cycle diagnostics until the next reconcile", () => {
    const system = new HousingRelocationSystem();
    system.initialize(10, [
      renterOption("building:a", 500),
      renterOption("building:b", 2_000),
    ]);

    const moved = system.reconcile({
      population: 10,
      options: [
        renterOption("building:a", 2_000),
        renterOption("building:b", 500),
      ],
      allowVoluntaryMoves: true,
    });
    assert.ok(moved.movedResidentsThisCycle > 0);
    assert.ok(moved.byBuilding["building:b"]!.movedInResidentsThisCycle > 0);

    const refreshed = system.refreshSnapshot(10, [
      renterOption("building:a", 2_000),
      renterOption("building:b", 500),
    ]);
    assert.equal(
      refreshed.movedResidentsThisCycle,
      moved.movedResidentsThisCycle,
    );
    assert.equal(
      refreshed.byBuilding["building:b"]!.movedInResidentsThisCycle,
      moved.byBuilding["building:b"]!.movedInResidentsThisCycle,
    );
  });

  test("cumulative lower-income relocation reservation consumes only the policy-protected share", () => {
    const system = new RedevelopmentExecutionSystem();
    const snapshot = system.evaluate(
      {
        population: 0,
        physicalCapacity: 100,
        effectiveAffordableCapacity: 100,
        unplacedResidents: 0,
        minimumAffordableShare: 0,
        lowerIncomeRelocationProtection: 0.9,
      },
      [redevelopmentInput("lot:a"), redevelopmentInput("lot:b")],
    );

    assert.deepEqual(
      snapshot.decisions.map((decision) => decision.reason),
      ["admitted", "admitted"],
    );
  });
});

describe("redevelopment-core-integration", () => {
  function redevelopmentCore(
    buildingCount: number,
    population: number,
  ): SimulationCore {
    const core = new SimulationCore({
      terrain: flatTerrain(),
      startingFunds: 300_000,
      seed: 73,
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
    assert.equal(
      core.paintZone(zoneCells, "residential").painted,
      buildingCount,
    );
    assert.equal(core.placeUtility("power", 4, 7).ok, true);
    assert.equal(core.placeUtility("water", 8, 7).ok, true);

    const lots = core.lots
      .list()
      .filter((lot) => lot.zone === "residential")
      .sort((a, b) => a.id.localeCompare(b.id));
    assert.equal(lots.length, buildingCount);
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
    return core;
  }

  test("SimulationCore does not redevelop an occupied home when demolition would strand population", () => {
    const core = redevelopmentCore(1, 8);
    const before = core.buildings.list()[0]!;

    core.step(20);

    const after = core.buildings.getById(before.id);
    assert.ok(after);
    assert.equal(after.definitionId, "residential_cottage");
    assert.equal(after.status, "occupied");
    assert.equal(core.population.population, 8);
  });

  test("SimulationCore sends safeguarded occupied residential redevelopment through the existing developer market", () => {
    const core = redevelopmentCore(3, 6);
    const originalIds = new Set(
      core.buildings.list().map((building) => building.id),
    );

    core.step(20);

    const replacements = core.buildings
      .list()
      .filter((building) => building.status === "construction");
    assert.ok(
      replacements.length >= 1,
      "expected at least one safeguarded redevelopment award",
    );
    for (const replacement of replacements) {
      assert.ok(
        originalIds.has(replacement.id),
        "redevelopment must preserve deterministic building identity",
      );
      assert.notEqual(replacement.definitionId, "residential_cottage");
      assert.ok(replacement.developerId);
      assert.ok((replacement.projectCost ?? 0) > 0);
      assert.ok((replacement.requiredEquity ?? 0) > 0);
      assert.ok(
        BUILDING_DEFINITION_BY_ID[replacement.definitionId]?.intensity ===
          "medium" ||
          BUILDING_DEFINITION_BY_ID[replacement.definitionId]?.intensity ===
            "high",
      );
    }
    assert.equal(
      core.population.population,
      6,
      "demolition must not directly mutate aggregate population",
    );
    assert.ok(
      core.buildings.residentialCapacity() >= core.population.population,
      "remaining occupied stock must absorb current population",
    );
    const committedBuildingIds = new Set(
      core.developerMarket
        .listCommitments()
        .map((commitment) => commitment.buildingId),
    );
    assert.ok(
      replacements.every((replacement) =>
        committedBuildingIds.has(replacement.id),
      ),
      "active redevelopment must retain its authoritative developer commitment",
    );
  });

  test("SimulationCore redevelopment diagnostics block a building while its prior developer commitment is active", () => {
    const core = redevelopmentCore(3, 6);
    const target = core.buildings
      .list()
      .sort((a, b) => a.id.localeCompare(b.id))[0]!;
    const snapshot = core.developerMarket.snapshotState();
    const developer = snapshot.developers[0]!;
    const equity = 1_000;

    core.developerMarket.restoreState({
      developers: snapshot.developers.map((item) =>
        item.id === developer.id
          ? {
              ...item,
              availableCapital: item.availableCapital - equity,
              committedCapital: equity,
            }
          : item,
      ),
      commitments: [
        {
          awardId: `development:0:${target.lotId}:residential_cottage:${developer.id}`,
          buildingId: target.id,
          lotId: target.lotId,
          definitionId: "residential_cottage",
          developerId: developer.id,
          equity,
          awardTick: 0,
          completionTick: 0,
          releaseTick: 100,
          expectedReturn: 0.1,
        },
      ],
    });

    core.step(10);

    const decision = core.redevelopmentExecutionSnapshot.decisions.find(
      (item) => item.buildingId === target.id,
    );
    assert.ok(
      decision,
      "expected redevelopment diagnostics for committed occupied building",
    );
    assert.equal(decision.reason, "active-commitment");
    assert.equal(
      core.developerMarket
        .listCommitments()
        .filter((item) => item.buildingId === target.id).length,
      1,
    );
  });
});

describe("redevelopment-execution", () => {
  const lot: Lot = {
    id: "lot:2,2",
    x: 2,
    y: 2,
    zone: "residential",
    frontageRoadKey: "2,3",
  };

  function award(overrides: Partial<DevelopmentAward> = {}): DevelopmentAward {
    return {
      id: "bid:100:lot:2,2:residential_rowhouse:local_builder",
      awardId: "development:100:lot:2,2:residential_rowhouse:local_builder",
      buildingId: "building:lot:2,2",
      lotId: lot.id,
      definitionId: "residential_rowhouse",
      zone: "residential",
      developerId: "local_builder",
      expectedReturn: 0.2,
      expectedReturnMargin: 0.1,
      requiredEquity: 30_000,
      financingCost: 2_000,
      totalDevelopmentCost: 82_000,
      preferenceBonus: 0.05,
      capitalEfficiencyBonus: 0.01,
      residualValueBonus: 0.01,
      riskPenalty: 0,
      rankScore: 0.17,
      residualLandValue: 40_000,
      awardTick: 100,
      completionTick: 170,
      releaseTick: 270,
      ...overrides,
    };
  }

  function occupiedCottage(): ReturnType<BuildingSystem["list"]>[number] {
    return {
      id: "building:lot:2,2",
      lotId: lot.id,
      x: lot.x,
      y: lot.y,
      zone: "residential",
      definitionId: "residential_cottage",
      status: "occupied",
      constructionStartedTick: 0,
      completionTick: 0,
    };
  }

  test("BuildingSystem replaces an occupied residential building with a higher-intensity awarded project", () => {
    const buildings = new BuildingSystem();
    buildings.restore([occupiedCottage()]);

    const result = buildings.replaceDevelopment(100, lot, award());

    assert.equal(result.removed.definitionId, "residential_cottage");
    assert.equal(result.replacement.id, result.removed.id);
    assert.equal(result.replacement.definitionId, "residential_rowhouse");
    assert.equal(result.replacement.status, "construction");
    assert.equal(result.replacement.completionTick, 170);
    assert.equal(result.replacement.developerId, "local_builder");
    assert.equal(buildings.occupied().length, 0);
    assert.deepEqual(
      buildings.getById(result.replacement.id),
      result.replacement,
    );
  });

  test("BuildingSystem redevelopment rejects vacant, constructing, non-residential, and non-intensifying parcels", () => {
    const vacant = new BuildingSystem();
    assert.throws(
      () => vacant.replaceDevelopment(100, lot, award()),
      /existing|occupied|developed/i,
    );

    const constructing = new BuildingSystem();
    constructing.restore([
      { ...occupiedCottage(), status: "construction", completionTick: 120 },
    ]);
    assert.throws(
      () => constructing.replaceDevelopment(100, lot, award()),
      /occupied/i,
    );

    const nonResidentialLot: Lot = { ...lot, zone: "commercial" };
    const nonResidential = new BuildingSystem();
    nonResidential.restore([
      {
        ...occupiedCottage(),
        zone: "commercial",
        definitionId: "commercial_shop",
      },
    ]);
    assert.throws(
      () =>
        nonResidential.replaceDevelopment(
          100,
          nonResidentialLot,
          award({ zone: "commercial", definitionId: "commercial_block" }),
        ),
      /residential/i,
    );

    const sameIntensity = new BuildingSystem();
    sameIntensity.restore([occupiedCottage()]);
    assert.throws(
      () =>
        sameIntensity.replaceDevelopment(
          100,
          lot,
          award({ definitionId: "residential_cottage", completionTick: 150 }),
        ),
      /higher|intensity/i,
    );
  });

  test("BuildingSystem redevelopment rejects award identity and parcel mismatches", () => {
    const buildings = new BuildingSystem();
    buildings.restore([occupiedCottage()]);
    assert.throws(
      () =>
        buildings.replaceDevelopment(100, lot, award({ lotId: "lot:wrong" })),
      /lot/i,
    );
    assert.throws(
      () =>
        buildings.replaceDevelopment(
          100,
          lot,
          award({ buildingId: "building:wrong" }),
        ),
      /building/i,
    );
    assert.throws(
      () =>
        buildings.replaceDevelopment(100, lot, award({ zone: "commercial" })),
      /zone/i,
    );
  });
});

describe("redevelopment-execution-planner", () => {
  function evaluation(
    overrides: Partial<DevelopmentFeasibilityResult> = {},
  ): DevelopmentFeasibilityResult {
    return {
      lotId: "lot:a",
      definitionId: "residential_rowhouse",
      zone: "residential",
      legal: true,
      feasible: true,
      landValue: 12_000,
      accessScore: 0.8,
      achievableRent: 600,
      rentableCapacity: 28,
      grossPotentialRent: 16_800,
      vacancyRate: 0.08,
      effectiveGrossIncome: 15_456,
      operatingExpenses: 4_636.8,
      propertyTaxes: 25,
      netOperatingIncome: 10_794.2,
      hardConstructionCost: 80_000,
      softCosts: 11_200,
      sitePreparationCost: 0,
      preFinanceDevelopmentCost: 103_200,
      marketFinancingCost: 2_000,
      totalDevelopmentCost: 105_200,
      capRate: 0.06,
      stabilizedValue: 180_000,
      yieldOnCost: 10_794.2 / 105_200,
      returnOnCost: (180_000 - 105_200) / 105_200,
      residualLandValue: 76_000,
      riskScore: 0.3,
      rejectionReasons: [],
      ...overrides,
    };
  }

  function pressure(
    overrides: Partial<ResidentialRedevelopmentPressure> = {},
  ): ResidentialRedevelopmentPressure {
    return {
      buildingId: "building:lot:a",
      lotId: "lot:a",
      existingDefinitionId: "residential_cottage",
      bestReplacementDefinitionId: "residential_rowhouse",
      currentUseValue: 70_000,
      demolitionCost: 2_800,
      displacementCost: 1_500,
      netRedevelopmentValue: 30_000,
      pressure: 0.45,
      ...overrides,
    };
  }

  const housing = {
    population: 20,
    physicalCapacity: 40,
    effectiveAffordableCapacity: 32,
    unplacedResidents: 0,
  } as const;

  test("redevelopment execution blocks demolition that would violate the physical relocation floor", () => {
    const result = new RedevelopmentExecutionSystem().evaluate(
      { ...housing, population: 35 },
      [
        {
          pressure: pressure(),
          residentCapacity: 10,
          affordabilityScore: 0.8,
          replacementEvaluation: evaluation(),
        },
      ],
    );
    assert.equal(result.opportunities.length, 0);
    assert.equal(result.decisions[0]?.reason, "physical-capacity");
  });

  test("redevelopment execution blocks all demolition while residents are already unplaced", () => {
    const result = new RedevelopmentExecutionSystem().evaluate(
      { ...housing, unplacedResidents: 1 },
      [
        {
          pressure: pressure(),
          residentCapacity: 10,
          affordabilityScore: 0.8,
          replacementEvaluation: evaluation(),
        },
      ],
    );
    assert.equal(result.opportunities.length, 0);
    assert.equal(result.decisions[0]?.reason, "unplaced-residents");
  });

  test("redevelopment execution blocks a building while its prior developer commitment is still active", () => {
    const result = new RedevelopmentExecutionSystem().evaluate(housing, [
      {
        pressure: pressure(),
        residentCapacity: 10,
        affordabilityScore: 0.8,
        activeCommitment: true,
        replacementEvaluation: evaluation(),
      },
    ]);
    assert.equal(result.opportunities.length, 0);
    assert.equal(result.decisions[0]?.reason, "active-commitment");
  });

  test("redevelopment execution reserves relocation slack cumulatively in deterministic pressure order", () => {
    const first = {
      pressure: pressure({
        lotId: "lot:a",
        buildingId: "building:lot:a",
        pressure: 0.6,
      }),
      residentCapacity: 10,
      affordabilityScore: 0.8,
      replacementEvaluation: evaluation({ lotId: "lot:a" }),
    };
    const second = {
      pressure: pressure({
        lotId: "lot:b",
        buildingId: "building:lot:b",
        pressure: 0.5,
      }),
      residentCapacity: 10,
      affordabilityScore: 0.8,
      replacementEvaluation: evaluation({ lotId: "lot:b" }),
    };
    const result = new RedevelopmentExecutionSystem().evaluate(
      {
        population: 20,
        physicalCapacity: 35,
        effectiveAffordableCapacity: 30,
        unplacedResidents: 0,
      },
      [second, first],
    );
    assert.deepEqual(
      result.opportunities.map((item) => item.lotId),
      ["lot:a"],
    );
    assert.equal(
      result.decisions.find((item) => item.lotId === "lot:b")?.reason,
      "physical-capacity",
    );
    assert.equal(result.remainingPhysicalCapacity, 25);
  });

  test("redevelopment execution adds demolition and displacement friction to developer underwriting", () => {
    const base = evaluation();
    const signal = pressure({ demolitionCost: 2_800, displacementCost: 1_500 });
    const result = new RedevelopmentExecutionSystem().evaluate(housing, [
      {
        pressure: signal,
        residentCapacity: 10,
        affordabilityScore: 0.8,
        replacementEvaluation: base,
      },
    ]);
    assert.equal(result.opportunities.length, 1);
    const adjusted = result.opportunities[0]!;
    const friction = signal.demolitionCost + signal.displacementCost;
    assert.equal(
      adjusted.preFinanceDevelopmentCost,
      base.preFinanceDevelopmentCost + friction,
    );
    assert.ok(adjusted.marketFinancingCost > base.marketFinancingCost);
    assert.equal(
      adjusted.totalDevelopmentCost,
      adjusted.preFinanceDevelopmentCost + adjusted.marketFinancingCost,
    );
    assert.ok(adjusted.returnOnCost < base.returnOnCost);
    assert.ok(adjusted.yieldOnCost < base.yieldOnCost);
    assert.ok(adjusted.residualLandValue < base.residualLandValue);
  });

  test("redevelopment execution rejects low pressure and mismatched best-replacement diagnostics", () => {
    const system = new RedevelopmentExecutionSystem();
    const result = system.evaluate(housing, [
      {
        pressure: pressure({
          lotId: "lot:low",
          buildingId: "building:lot:low",
          pressure: 0.2,
        }),
        residentCapacity: 10,
        affordabilityScore: 0.8,
        replacementEvaluation: evaluation({ lotId: "lot:low" }),
      },
      {
        pressure: pressure({
          lotId: "lot:mismatch",
          buildingId: "building:lot:mismatch",
          bestReplacementDefinitionId: "residential_apartment",
        }),
        residentCapacity: 10,
        affordabilityScore: 0.8,
        replacementEvaluation: evaluation({ lotId: "lot:mismatch" }),
      },
    ]);
    assert.equal(result.opportunities.length, 0);
    assert.deepEqual(result.decisions.map((item) => item.reason).sort(), [
      "low-pressure",
      "replacement-mismatch",
    ]);
  });
});

describe("redevelopment-pressure", () => {
  function evaluation(
    overrides: Partial<DevelopmentFeasibilityResult> = {},
  ): DevelopmentFeasibilityResult {
    return {
      lotId: "lot:1",
      definitionId: "residential_cottage",
      zone: "residential",
      legal: true,
      feasible: true,
      landValue: 30_000,
      accessScore: 0.8,
      achievableRent: 600,
      rentableCapacity: 10,
      grossPotentialRent: 6_000,
      vacancyRate: 0.08,
      effectiveGrossIncome: 5_520,
      operatingExpenses: 1_000,
      propertyTaxes: 300,
      netOperatingIncome: 4_220,
      hardConstructionCost: 35_000,
      softCosts: 5_000,
      sitePreparationCost: 0,
      preFinanceDevelopmentCost: 70_000,
      marketFinancingCost: 3_000,
      totalDevelopmentCost: 73_000,
      capRate: 0.06,
      stabilizedValue: 100_000,
      yieldOnCost: 0.06,
      returnOnCost: 0.37,
      residualLandValue: 40_000,
      riskScore: 0.1,
      rejectionReasons: [],
      ...overrides,
    };
  }

  test("no feasible replacement yields zero redevelopment pressure", () => {
    const existing = evaluation();
    const infeasible = evaluation({
      definitionId: "residential_rowhouse",
      feasible: false,
      stabilizedValue: 220_000,
      rejectionReasons: ["utility"],
    });
    const result = new RedevelopmentPressureSystem().evaluate([
      {
        buildingId: "building:1",
        lotId: "lot:1",
        existingDefinitionId: "residential_cottage",
        existingBaseConstructionCost: 35_000,
        assignedResidents: 5,
        existingEvaluation: existing,
        replacementEvaluations: [infeasible],
      },
    ]);

    assert.equal(result.parcels.length, 1);
    assert.equal(result.parcels[0]!.pressure, 0);
    assert.equal(result.parcels[0]!.bestReplacementDefinitionId, undefined);
    assert.equal(result.highPressureCount, 0);
  });

  test("materially profitable replacement creates positive redevelopment pressure", () => {
    const existing = evaluation({ stabilizedValue: 100_000 });
    const replacement = evaluation({
      definitionId: "residential_apartment",
      landValue: 40_000,
      totalDevelopmentCost: 140_000,
      stabilizedValue: 320_000,
    });
    const result = new RedevelopmentPressureSystem().evaluate([
      {
        buildingId: "building:1",
        lotId: "lot:1",
        existingDefinitionId: "residential_cottage",
        existingBaseConstructionCost: 35_000,
        assignedResidents: 5,
        existingEvaluation: existing,
        replacementEvaluations: [replacement],
      },
    ]);

    const parcel = result.parcels[0]!;
    assert.equal(parcel.bestReplacementDefinitionId, "residential_apartment");
    assert.ok(parcel.netRedevelopmentValue > 0);
    assert.ok(parcel.pressure > 0);
    assert.ok(parcel.pressure <= 1.25);
  });

  test("higher displacement burden lowers redevelopment pressure", () => {
    const existing = evaluation({ stabilizedValue: 100_000 });
    const replacement = evaluation({
      definitionId: "residential_apartment",
      landValue: 40_000,
      totalDevelopmentCost: 140_000,
      stabilizedValue: 320_000,
    });
    const system = new RedevelopmentPressureSystem();
    const low = system.evaluate([
      {
        buildingId: "building:1",
        lotId: "lot:1",
        existingDefinitionId: "residential_cottage",
        existingBaseConstructionCost: 35_000,
        assignedResidents: 5,
        existingEvaluation: existing,
        replacementEvaluations: [replacement],
      },
    ]).parcels[0]!;
    const high = system.evaluate([
      {
        buildingId: "building:1",
        lotId: "lot:1",
        existingDefinitionId: "residential_cottage",
        existingBaseConstructionCost: 35_000,
        assignedResidents: 250,
        existingEvaluation: existing,
        replacementEvaluations: [replacement],
      },
    ]).parcels[0]!;

    assert.ok(high.displacementCost > low.displacementCost);
    assert.ok(high.pressure < low.pressure);
  });

  test("redevelopment parcels rank by pressure then stable lot id", () => {
    const existing = evaluation({ stabilizedValue: 100_000 });
    const strongReplacement = evaluation({
      definitionId: "residential_apartment",
      landValue: 40_000,
      totalDevelopmentCost: 130_000,
      stabilizedValue: 340_000,
    });
    const moderateReplacement = evaluation({
      definitionId: "residential_rowhouse",
      landValue: 35_000,
      totalDevelopmentCost: 140_000,
      stabilizedValue: 260_000,
    });
    const system = new RedevelopmentPressureSystem();
    const result = system.evaluate([
      {
        buildingId: "building:b",
        lotId: "lot:b",
        existingDefinitionId: "residential_cottage",
        existingBaseConstructionCost: 35_000,
        assignedResidents: 5,
        existingEvaluation: { ...existing, lotId: "lot:b" },
        replacementEvaluations: [{ ...moderateReplacement, lotId: "lot:b" }],
      },
      {
        buildingId: "building:a",
        lotId: "lot:a",
        existingDefinitionId: "residential_cottage",
        existingBaseConstructionCost: 35_000,
        assignedResidents: 5,
        existingEvaluation: { ...existing, lotId: "lot:a" },
        replacementEvaluations: [{ ...strongReplacement, lotId: "lot:a" }],
      },
    ]);

    assert.equal(result.parcels[0]!.lotId, "lot:a");
    assert.ok(result.parcels[0]!.pressure >= result.parcels[1]!.pressure);
  });

  test("redevelopment pressure is deterministic and independent of input order", () => {
    const existing = evaluation({ stabilizedValue: 100_000 });
    const replacement = evaluation({
      definitionId: "residential_apartment",
      landValue: 40_000,
      totalDevelopmentCost: 140_000,
      stabilizedValue: 320_000,
    });
    const inputs = [
      {
        buildingId: "building:b",
        lotId: "lot:b",
        existingDefinitionId: "residential_cottage",
        existingBaseConstructionCost: 35_000,
        assignedResidents: 6,
        existingEvaluation: { ...existing, lotId: "lot:b" },
        replacementEvaluations: [{ ...replacement, lotId: "lot:b" }],
      },
      {
        buildingId: "building:a",
        lotId: "lot:a",
        existingDefinitionId: "residential_cottage",
        existingBaseConstructionCost: 35_000,
        assignedResidents: 4,
        existingEvaluation: { ...existing, lotId: "lot:a" },
        replacementEvaluations: [{ ...replacement, lotId: "lot:a" }],
      },
    ] as const;
    const first = new RedevelopmentPressureSystem();
    const second = new RedevelopmentPressureSystem();

    assert.deepEqual(
      first.evaluate(inputs),
      second.evaluate([...inputs].reverse()),
    );
    assert.deepEqual(first.snapshot(), second.snapshot());
  });

  test("redevelopment pressure rejects invalid construction and displacement inputs", () => {
    const existing = evaluation();
    const replacement = evaluation({ definitionId: "residential_rowhouse" });
    const system = new RedevelopmentPressureSystem();
    const base = {
      buildingId: "building:1",
      lotId: "lot:1",
      existingDefinitionId: "residential_cottage",
      existingBaseConstructionCost: 35_000,
      assignedResidents: 5,
      existingEvaluation: existing,
      replacementEvaluations: [replacement],
    } as const;

    assert.throws(
      () => system.evaluate([{ ...base, existingBaseConstructionCost: -1 }]),
      /existingBaseConstructionCost/,
    );
    assert.throws(
      () => system.evaluate([{ ...base, assignedResidents: -1 }]),
      /assignedResidents/,
    );
    assert.throws(
      () => system.evaluate([{ ...base, assignedResidents: Number.NaN }]),
      /assignedResidents/,
    );
    assert.throws(
      () =>
        system.evaluate([
          { ...base, existingBaseConstructionCost: Number.POSITIVE_INFINITY },
        ]),
      /existingBaseConstructionCost/,
    );
  });
});
