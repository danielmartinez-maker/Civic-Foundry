import test from "node:test";
import assert from "node:assert/strict";
import { BUILDING_VARIANTS } from "../src/data/buildings.ts";
import { SimulationCore } from "../src/simulation/core/SimulationCore.ts";
import { hydrateCore, serializeCore } from "../src/save/save.ts";
import { DevelopmentFeasibilitySystem } from "../src/simulation/development/DevelopmentFeasibilitySystem.ts";
import type { DevelopmentCandidate } from "../src/simulation/buildings/BuildingTypes.ts";
import type { Parcel } from "../src/world/cadastre/CadastralTypes.ts";
import type { PhysicalDevelopmentContext } from "../src/simulation/development/DevelopmentTypes.ts";
import type { DevelopmentParcelContext } from "../src/simulation/development/DevelopmentTypes.ts";
import { TreasurySystem } from "../src/simulation/treasury/TreasurySystem.ts";
import type { Lot } from "../src/world/lots/LotSystem.ts";
import { RoadSystem } from "../src/world/roads/RoadSystem.ts";
import {
  TerrainGrid,
  type TerrainCell,
} from "../src/world/terrain/TerrainGrid.ts";

function flat(width = 8, height = 6): TerrainGrid {
  const cells: TerrainCell[] = Array.from({ length: width * height }, () => ({
    elevation: 0.5,
    water: false,
    buildable: true,
    biome: "grass",
  }));
  return new TerrainGrid(width, height, cells);
}

const context: DevelopmentParcelContext = {
  demand: 1,
  taxRate: 0.05,
  personAccessibility: 0.9,
  freightAccessibility: 0.8,
  serviceQuality: 0.9,
  neighborhoodQuality: 0.85,
  utilityRatio: 0.95,
  constructionCostIndex: 1,
  marketInterestRate: 0.06,
  zoningMaxIntensity: "high",
  marketPressure: 0.8,
  marketRentMultiplier: 1.1,
  marketVacancyRate: 0.08,
  landValueMultiplier: 1,
};

const residentialLow = BUILDING_VARIANTS.residential.find(
  (definition) => definition.intensity === "low",
)!;

function lotAt(x: number, y: number): Lot {
  return {
    id: `lot:${x},${y}`,
    x,
    y,
    zone: "residential",
    frontageRoadKey: `${x},${y + 1}`,
  };
}

test("RoadSystem sums terrain multipliers per new cell and rounds the total once", () => {
  const terrain = flat(3, 1);
  const treasury = new TreasurySystem(1_000);
  const multipliers = [1, 1.5, 2] as const;
  const roads = new RoadSystem(terrain, (x) => multipliers[x]!);
  const result = roads.placePath(
    [
      { x: 0, y: 0 },
      { x: 1, y: 0 },
      { x: 2, y: 0 },
    ],
    "local",
    treasury,
  );
  assert.deepEqual(result, { ok: true, cost: 180 });
  assert.equal(treasury.balance, 820);
});

test("direct terrain SimulationCore preserves exact legacy road cost", () => {
  const core = new SimulationCore({
    terrain: flat(),
    startingFunds: 1_000,
    seed: 7,
  });
  const result = core.buildRoad(
    [
      { x: 1, y: 2 },
      { x: 2, y: 2 },
      { x: 3, y: 2 },
    ],
    "local",
  );
  assert.equal(result.ok, true);
  assert.equal(result.cost, 120);
  assert.equal(core.treasury.balance, 880);
});

test("generated 1R preparation multiplier increases hard construction cost while legacy stays neutral", () => {
  const generated = new SimulationCore({
    width: 24,
    height: 16,
    seed: 42,
    worldConfig: { preset: "rolling_uplands" },
  });
  let candidate: { x: number; y: number; multiplier: number } | undefined;
  for (let y = 0; y < generated.terrain.height && !candidate; y++) {
    for (let x = 0; x < generated.terrain.width; x++) {
      if (!generated.terrain.isBuildable(x, y)) continue;
      const multiplier = generated.world.preparationMultiplierAt(x, y);
      if (multiplier > 1.05) {
        candidate = { x, y, multiplier };
        break;
      }
    }
  }
  assert.ok(
    candidate,
    "expected at least one buildable generated cell with non-neutral preparation cost",
  );

  const lot = lotAt(candidate.x, candidate.y);
  const raw = new DevelopmentFeasibilitySystem().evaluateLot(
    lot,
    [residentialLow],
    context,
  )[0]!;
  const terrainAware = generated.developmentFeasibility.evaluateLot(
    lot,
    [residentialLow],
    context,
  )[0]!;
  assert.ok(terrainAware.hardConstructionCost > raw.hardConstructionCost);

  const legacy = new SimulationCore({ terrain: flat(), seed: 42 });
  const legacyLot = lotAt(2, 2);
  const legacyRaw = new DevelopmentFeasibilitySystem().evaluateLot(
    legacyLot,
    [residentialLow],
    context,
  )[0]!;
  const legacyAware = legacy.developmentFeasibility.evaluateLot(
    legacyLot,
    [residentialLow],
    context,
  )[0]!;
  assert.equal(
    legacyAware.hardConstructionCost,
    legacyRaw.hardConstructionCost,
  );
});

test("invalid terrain road cost multiplier is rejected as configuration corruption", () => {
  const roads = new RoadSystem(flat(2, 1), () => Number.NaN);
  assert.throws(
    () => roads.placePath([{ x: 0, y: 0 }], "local", new TreasurySystem(1_000)),
    /invalid road terrain cost multiplier/,
  );
});

test("terrain suitability is a derived, seeded and save-stable world read", () => {
  const generated = new SimulationCore({
    width: 20,
    height: 14,
    seed: 117,
    worldConfig: { preset: "rolling_uplands" },
  });
  const before = generated.world.snapshotAuthoritative();
  const left = [];
  for (let y = 0; y < 14; y++) {
    for (let x = 0; x < 20; x++) left.push(generated.world.suitabilityAt(x, y));
  }
  const repeat = new SimulationCore({
    width: 20,
    height: 14,
    seed: 117,
    worldConfig: { preset: "rolling_uplands" },
  });
  const right = [];
  for (let y = 0; y < 14; y++) {
    for (let x = 0; x < 20; x++) right.push(repeat.world.suitabilityAt(x, y));
  }
  assert.deepEqual(left, right);
  const loaded = hydrateCore(structuredClone(serializeCore(generated)));
  const restoredAdvice = [];
  for (let y = 0; y < 14; y++) {
    for (let x = 0; x < 20; x++)
      restoredAdvice.push(loaded.world.suitabilityAt(x, y));
  }
  assert.deepEqual(restoredAdvice, left);
  assert.deepEqual(generated.world.snapshotAuthoritative(), before);
  assert.ok(
    left.some(
      (site) => site.status === "suitable" || site.status === "conditional",
    ),
  );
  assert.throws(() => generated.world.suitabilityAt(-1, 0), /out of bounds/);
});

test("underwriting rejects water-covered terrain without losing zoning or charging for rejected work", () => {
  const cells: TerrainCell[] = Array.from({ length: 24 }, () => ({
    elevation: 0.5,
    water: false,
    buildable: true,
    biome: "grass",
  }));
  cells[2 * 6 + 2] = {
    elevation: 0.5,
    water: true,
    buildable: false,
    biome: "water",
  };
  const core = new SimulationCore({
    terrain: new TerrainGrid(6, 4, cells),
    seed: 3,
    startingFunds: 200_000,
  });
  const initialFunds = core.treasury.balance;
  const safe = core.developmentFeasibility.evaluateLot(
    lotAt(1, 1),
    [residentialLow],
    context,
  )[0]!;
  const excluded = core.developmentFeasibility.evaluateLot(
    lotAt(2, 2),
    [residentialLow],
    context,
  )[0]!;
  assert.equal(safe.rejectionReasons.includes("terrain-surface-water"), false);
  assert.equal(excluded.legal, true);
  assert.equal(excluded.feasible, false);
  assert.ok(excluded.rejectionReasons.includes("terrain-surface-water"));
  assert.equal(core.treasury.balance, initialFunds);
  assert.equal(core.world.suitabilityAt(2, 2).status, "excluded");
  assert.equal(core.world.suitabilityAt(1, 1).preparationMultiplier, 1);
});

test("canonical physical underwriting respects excluded terrain without redefining zoning legality", () => {
  const parcel: Parcel = {
    id: "parcel:suitability",
    blockId: "block:1",
    boundaryEdgeIds: [],
    areaM2: 1000,
    centroid: { x: 2, y: 2 },
    frontageEdgeIds: [],
    accessEdgeIds: [],
    zoningDistrictId: "MU4",
    historicalParentIds: [],
  };
  const candidate: DevelopmentCandidate = {
    id: "candidate:suitability",
    parcelIds: [parcel.id],
    typologyId: "main_street_mixed_use",
    targetUtilization: 0.5,
    footprint: [
      { x: 0, y: 0 },
      { x: 10, y: 0 },
      { x: 10, y: 10 },
      { x: 0, y: 10 },
    ],
    grossFloorAreaM2: 2000,
    usableFloorAreaM2: 1600,
    heightMeters: 12.8,
    stories: 4,
    realizedFAR: 2,
    coverageRatio: 0.3,
    floors: [
      {
        level: 1,
        elevationMeters: 0,
        grossAreaM2: 2000,
        usableAreaM2: 1600,
        uses: [
          { use: "residential", floorAreaM2: 1200 },
          { use: "retail", floorAreaM2: 400 },
        ],
      },
    ],
    uses: ["residential", "retail"],
    requiredParkingSpaces: 10,
    parkingSpaces: 12,
    zoningLegal: true,
  };
  const physicalContext: PhysicalDevelopmentContext = {
    taxRate: 0.015,
    personAccessibility: 0.9,
    freightAccessibility: 0.7,
    serviceQuality: 0.9,
    neighborhoodQuality: 0.9,
    utilityRatio: 1,
    constructionCostIndex: 1,
    marketInterestRate: 0.05,
    marketVacancyRate: 0.08,
    landValuePerM2: 500,
    marketRentPerM2ByUse: { residential: 320, retail: 450 },
    demolitionCost: 0,
    relocationCost: 0,
    sitePreparationCost: 25000,
    developerLeverage: 0.6,
    financingSpread: 0.02,
  };
  const underwriter = new DevelopmentFeasibilitySystem();
  const normal = underwriter.evaluateCandidate(
    candidate,
    parcel,
    physicalContext,
  );
  const excluded = underwriter.evaluateCandidate(
    candidate,
    parcel,
    physicalContext,
    {
      status: "excluded",
      constraints: [],
      rejectionReasons: ["terrain-surface-water"],
    },
  );
  assert.equal(
    normal.rejectionReasons.includes("terrain-surface-water"),
    false,
  );
  assert.equal(excluded.legal, true);
  assert.equal(excluded.feasible, false);
  assert.ok(excluded.rejectionReasons.includes("terrain-surface-water"));
  assert.equal(excluded.totalDevelopmentCost, normal.totalDevelopmentCost);
});
