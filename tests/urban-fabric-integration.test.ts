import assert from "node:assert/strict";
import test, { describe } from "node:test";
import {
  BUILDING_TYPOLOGIES,
  type BuildingTypology,
  getBuildingTypology,
} from "../src/data/buildingTypologies.ts";
import { mapCadastralOverlay } from "../src/rendering/CadastralOverlayLayer.ts";
import { IsometricCamera } from "../src/rendering/isometric/IsometricCamera.ts";
import { OverlayRenderPass } from "../src/rendering/passes/OverlayRenderPass.ts";
import { WorldRenderer } from "../src/rendering/WorldRenderer.ts";
import { mapZoningEnvelope } from "../src/rendering/ZoningEnvelopeLayer.ts";
import {
  type BuildingLifecycleInput,
  BuildingLifecycleSystem,
  conditionRentFactor,
  requiredMaintenanceCost,
} from "../src/simulation/buildings/BuildingLifecycleSystem.ts";
import { BuildingMassingSystem } from "../src/simulation/buildings/BuildingMassingSystem.ts";
import { calculateBuildingMetrics } from "../src/simulation/buildings/BuildingMetrics.ts";
import { BuildingSystem } from "../src/simulation/buildings/BuildingSystem.ts";
import {
  type BuildingLifecycleState,
  type BuildingV2,
  type DevelopmentCandidate,
  NEW_BUILDING_LIFECYCLE,
} from "../src/simulation/buildings/BuildingTypes.ts";
import {
  RENOVATION_SCOPES,
  type RenovationMarketContext,
  RenovationSystem,
} from "../src/simulation/buildings/RenovationSystem.ts";
import { SimulationCore } from "../src/simulation/core/SimulationCore.ts";
import { type ZoneType } from "../src/simulation/core/types.ts";
import { DeveloperMarketSystem } from "../src/simulation/development/DeveloperMarketSystem.ts";
import { DevelopmentFeasibilitySystem } from "../src/simulation/development/DevelopmentFeasibilitySystem.ts";
import {
  type DeveloperSeed,
  type PhysicalDevelopmentContext,
} from "../src/simulation/development/DevelopmentTypes.ts";
import {
  type HighestBestUseInput,
  HighestBestUseSystem,
} from "../src/simulation/development/HighestBestUseSystem.ts";
import {
  PropertyMarketSystem,
  type PropertyTransactionInput,
} from "../src/simulation/development/PropertyMarketSystem.ts";
import {
  type RedevelopmentExecutionActions,
  RedevelopmentExecutionSystem,
  type RedevelopmentProjectExecution,
} from "../src/simulation/development/RedevelopmentExecutionSystem.ts";
import {
  type PhysicalRedevelopmentPressureInput,
  RedevelopmentPressureSystem,
} from "../src/simulation/development/RedevelopmentPressureSystem.ts";
import {
  type SiteAssemblyEnvelopeResolver,
  SiteAssemblySystem,
} from "../src/simulation/development/SiteAssemblySystem.ts";
import { HousingRelocationSystem } from "../src/simulation/housing/HousingRelocationSystem.ts";
import { LegacyCadastreRebuildService } from "../src/simulation/land/LegacyCadastreRebuildService.ts";
import { BuildableEnvelopeSystem } from "../src/simulation/zoning/BuildableEnvelopeSystem.ts";
import { ZoningComplianceSystem } from "../src/simulation/zoning/ZoningComplianceSystem.ts";
import {
  districtForLegacyZone,
  getZoningDistrict,
  ZONING_DISTRICTS,
} from "../src/simulation/zoning/ZoningDistrictCatalog.ts";
import { ZoningSystem } from "../src/simulation/zoning/ZoningSystem.ts";
import {
  type ParcelDevelopmentEnvelope,
  type ZoningCandidate,
  type ZoningOverlay,
} from "../src/simulation/zoning/ZoningTypes.ts";
import { inspectParcelAt } from "../src/ui/Inspector.ts";
import { ParcelInspector } from "../src/ui/ParcelInspector.ts";
import { ToolController } from "../src/ui/ToolController.ts";
import { CadastralGraph } from "../src/world/cadastre/CadastralGraph.ts";
import { CadastralMutationSystem } from "../src/world/cadastre/CadastralMutationSystem.ts";
import {
  type CadastralSnapshot,
  type Parcel,
} from "../src/world/cadastre/CadastralTypes.ts";
import { validateCadastralGraph } from "../src/world/cadastre/CadastralValidator.ts";
import {
  LEGACY_CELL_SIZE_METERS,
  normalizePoint,
  offsetPolygon,
  pointInPolygon,
  polygonArea,
  polygonCentroid,
  polygonDifference,
  polygonIntersection,
  type PolygonRing,
  polygonUnion,
  type WorldPoint,
} from "../src/world/cadastre/Geometry.ts";
import { ParcelGenerationSystem } from "../src/world/cadastre/ParcelGenerationSystem.ts";
import { LotSystem } from "../src/world/lots/LotSystem.ts";
import { RoadSystem } from "../src/world/roads/RoadSystem.ts";
import {
  type TerrainCell,
  TerrainGrid,
} from "../src/world/terrain/TerrainGrid.ts";

function flatTerrain(width = 8, height = 6): TerrainGrid {
  const cells: TerrainCell[] = Array.from({ length: width * height }, () => ({
    elevation: 0.5,
    water: false,
    buildable: true,
    biome: "grass" as const,
  }));
  return new TerrainGrid(width, height, cells);
}

function lifecycleFixture(
  overrides: Partial<BuildingLifecycleState> = {},
): BuildingLifecycleState {
  return {
    ...NEW_BUILDING_LIFECYCLE,
    ...overrides,
  };
}

describe("cadastral-building-preservation", () => {
  function flatTerrain(width = 10, height = 8): TerrainGrid {
    const cells: TerrainCell[] = Array.from({ length: width * height }, () => ({
      elevation: 0.5,
      water: false,
      buildable: true,
      biome: "grass" as const,
    }));
    return new TerrainGrid(width, height, cells);
  }

  test("unrelated zoning rebuild preserves canonical building identity and lifecycle state", () => {
    const core = new SimulationCore({
      terrain: flatTerrain(),
      startingFunds: 300_000,
      seed: 117,
    });
    assert.equal(
      core.buildRoad(
        [
          { x: 1, y: 4 },
          { x: 2, y: 4 },
          { x: 3, y: 4 },
        ],
        "local",
      ).ok,
      true,
    );
    assert.equal(core.paintZone([{ x: 2, y: 3 }], "residential").painted, 1);
    const lot = core.lots.list().find((item) => item.zone === "residential");
    assert.ok(lot);
    core.buildings.restore([
      {
        id: `building:${lot.id}`,
        lotId: lot.id,
        x: lot.x,
        y: lot.y,
        zone: "residential",
        definitionId: "residential_cottage",
        status: "occupied",
        constructionStartedTick: 10,
        completionTick: 20,
      },
    ]);
    core.rebuildCadastreFromLegacyState();

    const canonical = core.buildings.listV2()[0];
    assert.ok(canonical);
    const preserved = {
      ...canonical,
      ownerId: "owner:preserved",
      lifecycle: {
        ...canonical.lifecycle,
        ageTicks: 4_500,
        condition: 42,
        structuralCondition: 55,
        systemsCondition: 44,
        exteriorCondition: 33,
        maintenanceBacklog: 1_234,
        deferredMaintenanceTicks: 77,
        effectiveAge: 18,
        vacancyDurationTicks: 12,
        distressScore: 61,
        lastMajorRenovationTick: 321,
      },
      project: {
        phase: "fit-out" as const,
        startedTick: 400,
        completionTick: 500,
        progress: 0.4,
        kind: "renovation" as const,
        renovationScope: "major" as const,
        targetCondition: 90,
      },
    };
    core.buildings.restoreV2([preserved]);

    assert.equal(core.paintZone([{ x: 8, y: 1 }], "commercial").painted, 1);

    const after = core.buildings.listV2()[0];
    assert.ok(after);
    assert.equal(after.id, preserved.id);
    assert.equal(after.typologyId, preserved.typologyId);
    assert.equal(after.ownerId, preserved.ownerId);
    assert.deepEqual(after.lifecycle, preserved.lifecycle);
    assert.deepEqual(after.project, preserved.project);
  });
});

describe("cadastral-legacy-rebuild", () => {
  function flatTerrain(width = 10, height = 8): TerrainGrid {
    const cells: TerrainCell[] = Array.from({ length: width * height }, () => ({
      elevation: 0.5,
      water: false,
      buildable: true,
      biome: "grass" as const,
    }));
    return new TerrainGrid(width, height, cells);
  }

  function splitLine(
    core: SimulationCore,
    parcelId: string,
  ): readonly WorldPoint[] {
    const polygon = core.cadastre.parcelPolygon(parcelId);
    const xs = polygon.map((point) => point.x);
    const ys = polygon.map((point) => point.y);
    const x = (Math.min(...xs) + Math.max(...xs)) / 2;
    return Object.freeze([
      Object.freeze({ x, y: Math.min(...ys) }),
      Object.freeze({ x, y: Math.max(...ys) }),
    ]);
  }

  function easementLine(
    core: SimulationCore,
    parcelId: string,
  ): readonly WorldPoint[] {
    const polygon = core.cadastre.parcelPolygon(parcelId);
    const xs = polygon.map((point) => point.x);
    const ys = polygon.map((point) => point.y);
    const minX = Math.min(...xs);
    const maxX = Math.max(...xs);
    const midY = (Math.min(...ys) + Math.max(...ys)) / 2;
    const inset = Math.min(1, (maxX - minX) / 4);
    return Object.freeze([
      Object.freeze({ x: minX + inset, y: midY }),
      Object.freeze({ x: maxX - inset, y: midY }),
    ]);
  }

  test("unrelated road edit preserves canonical easements and lineage", () => {
    const core = new SimulationCore({
      terrain: flatTerrain(),
      startingFunds: 300_000,
      seed: 101,
    });
    assert.equal(
      core.buildRoad(
        [
          { x: 0, y: 3 },
          { x: 1, y: 3 },
          { x: 2, y: 3 },
          { x: 3, y: 3 },
          { x: 4, y: 3 },
        ],
        "local",
      ).ok,
      true,
    );
    assert.equal(
      core.paintZone(
        [
          { x: 1, y: 2 },
          { x: 2, y: 2 },
          { x: 3, y: 2 },
        ],
        "residential",
      ).painted,
      3,
    );

    const source = core.cadastre.listParcels()[0];
    assert.ok(source);
    const split = core.cadastralMutations.splitParcel(
      source.id,
      splitLine(core, source.id),
    );
    assert.equal(split.committed, true, split.rejectionReasons.join(","));
    assert.equal(split.resultingParcelIds.length, 2);

    const easementParcelId = [...split.resultingParcelIds].sort()[0]!;
    const easement = core.cadastralMutations.createEasement(
      [easementParcelId],
      "access",
      easementLine(core, easementParcelId),
    );
    assert.equal(easement.committed, true, easement.rejectionReasons.join(","));

    const easementsBefore = core.cadastre.listEasements();
    const lineageBefore = core.cadastre.listLineage();
    assert.ok(easementsBefore.length > 0);
    assert.ok(lineageBefore.length > 0);

    const unrelated = core.buildRoad([{ x: 8, y: 6 }], "local");

    assert.equal(unrelated.ok, true);
    assert.deepEqual(core.cadastre.listEasements(), easementsBefore);
    assert.deepEqual(core.cadastre.listLineage(), lineageBefore);
  });
});

describe("cadastral-protected-rebuild", () => {
  function legacyZone(parcel: Parcel): ZoneType | undefined {
    const zone = parcel.zoningDistrictId;
    return zone === "residential" ||
      zone === "commercial" ||
      zone === "industrial"
      ? zone
      : undefined;
  }

  test("protected parcel topology change is rejected without partial cadastral or lot mutation", () => {
    const core = new SimulationCore({
      terrain: flatTerrain(),
      seed: 127,
      startingFunds: 500_000,
    });
    assert.equal(
      core.buildRoad(
        [
          { x: 2, y: 3 },
          { x: 3, y: 3 },
        ],
        "local",
      ).ok,
      true,
    );
    assert.equal(
      core.paintZone(
        [
          { x: 2, y: 2 },
          { x: 3, y: 2 },
        ],
        "residential",
      ).painted,
      2,
    );
    const parcel = core.cadastre.listParcels()[0];
    assert.ok(parcel);
    core.zoning.assignParcel(parcel.id, "R5");

    const beforeCadastre = core.cadastre.snapshot();
    const beforeLots = core.lots.list();
    const staged = new CadastralGraph(beforeCadastre);
    const polygon = staged.parcelPolygon(parcel.id);
    const xs = polygon.map((point) => point.x);
    const ys = polygon.map((point) => point.y);
    const splitX = (Math.min(...xs) + Math.max(...xs)) / 2;
    const split = new CadastralMutationSystem(staged).splitParcel(parcel.id, [
      { x: splitX, y: Math.min(...ys) },
      { x: splitX, y: Math.max(...ys) },
    ]);
    assert.equal(split.committed, true, split.rejectionReasons.join("; "));

    const service = new LegacyCadastreRebuildService({
      cadastre: core.cadastre,
      lots: core.lots,
      zoning: core.zoning,
      buildings: core.buildings,
      propertyMarket: core.propertyMarket,
      legacyZoneResolver: legacyZone,
    });
    const result = service.rebuild(staged.snapshot(), core.clock.tick);

    assert.equal(result.committed, false);
    assert.equal(result.rejectionReason, "protected-parcel-topology-change");
    assert.deepEqual(core.cadastre.snapshot(), beforeCadastre);
    assert.deepEqual(core.lots.list(), beforeLots);
    assert.equal(core.zoning.getParcelDistrictId(parcel.id), "R5");
  });
});

describe("urban-fabric-building-store", () => {
  function buildingFixture(
    id: string,
    parcelId: string,
    x0: number,
    y0: number,
  ): BuildingV2 {
    return {
      id,
      parcelIds: [parcelId],
      typologyId: "typology:detached-home",
      footprint: [
        { x: x0, y: y0 },
        { x: x0 + 12, y: y0 },
        { x: x0 + 12, y: y0 + 12 },
        { x: x0, y: y0 + 12 },
      ],
      grossFloorAreaM2: 144,
      usableFloorAreaM2: 120,
      heightMeters: 6.4,
      stories: 2,
      realizedFAR: 0.36,
      coverageRatio: 0.36,
      floors: [],
      status: "occupied",
      yearBuilt: 0,
      projectCost: 300_000,
      entitlement: {
        approvalTick: 0,
        zoningDistrictId: "R2",
        approvedFAR: 1.2,
        approvedHeightMeters: 12,
        approvedUses: ["residential"],
      },
      lifecycle: NEW_BUILDING_LIFECYCLE,
    };
  }

  test("BuildingSystem stores canonical BuildingV2 state independently of legacy buildings", () => {
    const system = new BuildingSystem();
    const first = buildingFixture("building:v2:b", "parcel:3,3", 64, 64);
    const second = buildingFixture("building:v2:a", "parcel:5,3", 104, 64);

    system.restoreV2([first, second]);

    assert.deepEqual(
      system.list(),
      [],
      "V2 state must not leak into the V7/V8 legacy building collection",
    );
    assert.deepEqual(
      system.listV2().map((building) => building.id),
      ["building:v2:a", "building:v2:b"],
    );
    assert.deepEqual(system.getV2ById(first.id), first);
  });

  test("BuildingSystem resolves canonical buildings through legacy cell spatial lookup without changing IDs", () => {
    const system = new BuildingSystem();
    const building = buildingFixture(
      "building:v2:parcel-3-3",
      "parcel:3,3",
      64,
      64,
    );
    system.restoreV2([building]);

    assert.equal(system.getV2At(3, 3)?.id, building.id);
    assert.equal(system.getV2At(2, 3), undefined);
    assert.equal(system.getV2At(4, 3), undefined);
    assert.equal(system.listV2()[0]?.parcelIds[0], "parcel:3,3");
  });

  test("BuildingSystem rejects duplicate canonical building IDs during V2 restore", () => {
    const system = new BuildingSystem();
    const building = buildingFixture(
      "building:v2:duplicate",
      "parcel:3,3",
      64,
      64,
    );
    assert.throws(
      () => system.restoreV2([building, building]),
      /duplicate.*building/i,
    );
  });
});

describe("urban-fabric-buildings", () => {
  const parcel: Parcel = {
    id: "parcel:test:1",
    blockId: "block:test",
    boundaryEdgeIds: ["e0", "e1", "e2", "e3"],
    areaM2: 1_000,
    centroid: { x: 20, y: 12.5 },
    frontageEdgeIds: ["e0"],
    accessEdgeIds: ["e0"],
    zoningDistrictId: "MU4",
    historicalParentIds: [],
  };

  const envelope: ParcelDevelopmentEnvelope = {
    parcelId: parcel.id,
    districtId: "MU4",
    buildableFootprint: [
      { x: 2, y: 2 },
      { x: 38, y: 2 },
      { x: 38, y: 23 },
      { x: 2, y: 23 },
    ],
    parcelAreaM2: parcel.areaM2,
    frontageMeters: 40,
    maxFootprintAreaM2: 650,
    maxGrossFloorAreaM2: 4_000,
    maxHeightMeters: 42,
    maxStories: 12,
    allowedFAR: 4,
    effectiveFAR: 4,
    effectiveCoverageRatio: 0.65,
    permittedUses: ["residential", "retail", "office"],
    limitingConstraints: [],
  };

  const mixedUseTypology: BuildingTypology = {
    id: "typology:mixed-main-street",
    name: "Main Street Mixed Use",
    primaryUse: "residential",
    allowedUses: ["residential", "retail"],
    defaultUseMix: { residential: 0.8, retail: 0.2 },
    preferredStories: 6,
    minStories: 2,
    maxStories: 12,
    floorToFloorHeightMeters: 3.2,
    efficiencyRatio: 0.82,
    costPerM2: 2_100,
    maintenanceCostPerM2: 34,
    constructionTicksPer1000M2: 22,
    averageResidentialUnitAreaM2: 80,
    jobsPer1000M2ByUse: { retail: 35 },
    powerDemandPer1000M2: 28,
    waterDemandPer1000M2: 24,
    garbagePer1000M2: 9,
    taxBasePerM2: 310,
    baseRentPerM2ByUse: { residential: 260, retail: 380 },
    operatingExpenseRatio: 0.32,
    baseVacancy: 0.08,
    baseCapRate: 0.06,
    minimumAccess: 0.4,
    minimumUtilityRatio: 0.6,
    minimumServiceQuality: 0.4,
    complexityFactor: 1.08,
    riskWeight: 0.35,
  };

  test("massing generator returns deterministic legal candidates across target FAR utilization", () => {
    const system = new BuildingMassingSystem();
    const candidatesA = system.generate(parcel, envelope, [mixedUseTypology]);
    const candidatesB = system.generate(parcel, envelope, [mixedUseTypology]);

    assert.deepEqual(candidatesA, candidatesB);
    assert.ok(candidatesA.length >= 3);
    assert.deepEqual(
      candidatesA.map((candidate) => candidate.targetUtilization),
      [0.55, 0.75, 0.9, 1],
    );
    assert.ok(candidatesA.every((candidate) => candidate.zoningLegal));
    assert.ok(
      candidatesA.every(
        (candidate) => candidate.realizedFAR <= envelope.effectiveFAR + 1e-9,
      ),
    );
    assert.ok(
      candidatesA.every(
        (candidate) =>
          candidate.coverageRatio <= envelope.effectiveCoverageRatio + 1e-9,
      ),
    );
    assert.ok(
      candidatesA.every(
        (candidate) =>
          candidate.heightMeters <= envelope.maxHeightMeters + 1e-9,
      ),
    );
    assert.ok(
      candidatesA.every(
        (candidate) => candidate.stories <= envelope.maxStories,
      ),
    );
    assert.ok(
      candidatesA.every(
        (candidate) =>
          polygonArea(candidate.footprint) <= envelope.maxFootprintAreaM2 + 0.1,
      ),
    );
  });

  test("mixed-use massing allocates usable floor area exactly across permitted uses", () => {
    const candidate = new BuildingMassingSystem()
      .generate(parcel, envelope, [mixedUseTypology])
      .at(-1)!;
    const floorUseArea = candidate.floors
      .flatMap((floor) => floor.uses)
      .reduce((sum, allocation) => sum + allocation.floorAreaM2, 0);

    assert.equal(
      Math.round(floorUseArea * 100),
      Math.round(candidate.usableFloorAreaM2 * 100),
    );
    assert.deepEqual(candidate.uses, ["residential", "retail"]);
    assert.ok(
      candidate.floors.some((floor) =>
        floor.uses.some((allocation) => allocation.use === "retail"),
      ),
    );
    assert.ok(
      candidate.floors.some((floor) =>
        floor.uses.some((allocation) => allocation.use === "residential"),
      ),
    );
  });

  test("mixed-use metrics derive residential units jobs utilities and tax base from floor area", () => {
    const building = buildingFixture();
    const metrics = calculateBuildingMetrics(building, mixedUseTypology);

    assert.equal(metrics.floorAreaByUse.residential, 1_600);
    assert.equal(metrics.floorAreaByUse.retail, 400);
    assert.equal(metrics.residentialUnits, 20);
    assert.equal(metrics.jobCapacity, 14);
    assert.equal(metrics.powerDemand, 56);
    assert.equal(metrics.waterDemand, 48);
    assert.equal(metrics.garbageGeneration, 18);
    assert.equal(metrics.taxBase, 620_000);
  });

  test("physical building lifecycle state is canonical and not duplicated on BuildingV2", () => {
    const building = buildingFixture();
    assert.equal(building.lifecycle.condition, 92);
    assert.equal(building.lifecycle.maintenanceBacklog, 0);
    assert.equal("condition" in building, false);
    assert.equal("maintenanceBacklog" in building, false);
  });

  function buildingFixture(): BuildingV2 {
    return {
      id: "building:v2:test",
      parcelIds: [parcel.id],
      typologyId: mixedUseTypology.id,
      footprint: [
        { x: 5, y: 5 },
        { x: 25, y: 5 },
        { x: 25, y: 20 },
        { x: 5, y: 20 },
      ],
      grossFloorAreaM2: 2_439.0243902439024,
      usableFloorAreaM2: 2_000,
      heightMeters: 19.2,
      stories: 6,
      realizedFAR: 2.4390243902439024,
      coverageRatio: 0.3,
      floors: [
        {
          level: 1,
          elevationMeters: 0,
          grossAreaM2: 406.5040650406504,
          uses: [{ use: "retail", floorAreaM2: 400, jobs: 14 }],
        },
        {
          level: 2,
          elevationMeters: 3.2,
          grossAreaM2: 406.5040650406504,
          uses: [{ use: "residential", floorAreaM2: 320, residentialUnits: 4 }],
        },
        {
          level: 3,
          elevationMeters: 6.4,
          grossAreaM2: 406.5040650406504,
          uses: [{ use: "residential", floorAreaM2: 320, residentialUnits: 4 }],
        },
        {
          level: 4,
          elevationMeters: 9.6,
          grossAreaM2: 406.5040650406504,
          uses: [{ use: "residential", floorAreaM2: 320, residentialUnits: 4 }],
        },
        {
          level: 5,
          elevationMeters: 12.8,
          grossAreaM2: 406.5040650406504,
          uses: [{ use: "residential", floorAreaM2: 320, residentialUnits: 4 }],
        },
        {
          level: 6,
          elevationMeters: 16,
          grossAreaM2: 406.5040650406504,
          uses: [{ use: "residential", floorAreaM2: 320, residentialUnits: 4 }],
        },
      ],
      status: "occupied",
      yearBuilt: 0,
      entitlement: {
        approvalTick: 0,
        zoningDistrictId: "MU4",
        approvedFAR: 2.5,
        approvedHeightMeters: 20,
        approvedUses: ["residential", "retail"],
      },
      lifecycle: {
        ageTicks: 0,
        condition: 92,
        structuralCondition: 95,
        systemsCondition: 90,
        exteriorCondition: 91,
        maintenanceBacklog: 0,
        deferredMaintenanceTicks: 0,
        effectiveAge: 0,
        vacancyDurationTicks: 0,
        distressScore: 0,
      },
      projectCost: 5_121_951,
    };
  }
});

describe("urban-fabric-cadastre", () => {
  const snapshot: CadastralSnapshot = {
    nodes: [
      { id: "n0", point: { x: 0, y: 0 } },
      { id: "n1", point: { x: 20, y: 0 } },
      { id: "n2", point: { x: 20, y: 20 } },
      { id: "n3", point: { x: 0, y: 20 } },
    ],
    edges: [
      {
        id: "e0",
        fromNodeId: "n0",
        toNodeId: "n1",
        leftParcelId: "p0",
        kind: "street-frontage",
        roadRef: "0,-1",
      },
      {
        id: "e1",
        fromNodeId: "n1",
        toNodeId: "n2",
        leftParcelId: "p0",
        kind: "property-boundary",
      },
      {
        id: "e2",
        fromNodeId: "n2",
        toNodeId: "n3",
        leftParcelId: "p0",
        kind: "property-boundary",
      },
      {
        id: "e3",
        fromNodeId: "n3",
        toNodeId: "n0",
        leftParcelId: "p0",
        kind: "property-boundary",
      },
    ],
    blocks: [
      {
        id: "b0",
        boundary: [
          { x: 0, y: 0 },
          { x: 20, y: 0 },
          { x: 20, y: 20 },
          { x: 0, y: 20 },
        ],
        parcelIds: ["p0"],
        roadEdgeIds: ["e0"],
      },
    ],
    parcels: [
      {
        id: "p0",
        blockId: "b0",
        boundaryEdgeIds: ["e0", "e1", "e2", "e3"],
        areaM2: 400,
        centroid: { x: 10, y: 10 },
        frontageEdgeIds: ["e0"],
        accessEdgeIds: ["e0"],
        zoningDistrictId: "R2",
        historicalParentIds: [],
      },
    ],
    easements: [],
    lineage: [],
  };

  test("cadastral graph round-trips a valid parcel", () => {
    const graph = new CadastralGraph(snapshot);
    assert.equal(graph.getParcel("p0")?.areaM2, 400);
    assert.deepEqual(graph.parcelPolygon("p0"), snapshot.blocks[0]!.boundary);
    assert.deepEqual(graph.adjacentParcelIds("p0"), []);
    assert.deepEqual(validateCadastralGraph(graph), {
      valid: true,
      errors: [],
    });
    assert.deepEqual(graph.snapshot(), snapshot);
  });

  test("replaceSnapshot rejects invalid area without mutating canonical state", () => {
    const graph = new CadastralGraph(snapshot);
    const before = graph.snapshot();
    const invalid: CadastralSnapshot = {
      ...snapshot,
      parcels: [{ ...snapshot.parcels[0]!, areaM2: 399 }],
    };
    assert.throws(() => graph.replaceSnapshot(invalid), /parcel-area-mismatch/);
    assert.deepEqual(graph.snapshot(), before);
  });

  test("constructor rejects missing nodes and orphaned topology", () => {
    const invalid: CadastralSnapshot = {
      ...snapshot,
      nodes: snapshot.nodes.slice(0, 3),
    };
    assert.throws(
      () => new CadastralGraph(invalid),
      /missing-node|orphan-node|parcel-boundary-invalid/,
    );
  });

  test("shared edge produces symmetric deterministic adjacency", () => {
    const shared: CadastralSnapshot = {
      nodes: [
        { id: "n0", point: { x: 0, y: 0 } },
        { id: "n1", point: { x: 20, y: 0 } },
        { id: "n2", point: { x: 40, y: 0 } },
        { id: "n3", point: { x: 40, y: 20 } },
        { id: "n4", point: { x: 20, y: 20 } },
        { id: "n5", point: { x: 0, y: 20 } },
      ],
      edges: [
        {
          id: "a0",
          fromNodeId: "n0",
          toNodeId: "n1",
          leftParcelId: "pa",
          kind: "street-frontage",
          roadRef: "south",
        },
        {
          id: "a1",
          fromNodeId: "n1",
          toNodeId: "n4",
          leftParcelId: "pa",
          rightParcelId: "pb",
          kind: "property-boundary",
        },
        {
          id: "a2",
          fromNodeId: "n4",
          toNodeId: "n5",
          leftParcelId: "pa",
          kind: "property-boundary",
        },
        {
          id: "a3",
          fromNodeId: "n5",
          toNodeId: "n0",
          leftParcelId: "pa",
          kind: "property-boundary",
        },
        {
          id: "b0",
          fromNodeId: "n1",
          toNodeId: "n2",
          leftParcelId: "pb",
          kind: "street-frontage",
          roadRef: "south",
        },
        {
          id: "b1",
          fromNodeId: "n2",
          toNodeId: "n3",
          leftParcelId: "pb",
          kind: "property-boundary",
        },
        {
          id: "b2",
          fromNodeId: "n3",
          toNodeId: "n4",
          leftParcelId: "pb",
          kind: "property-boundary",
        },
      ],
      blocks: [
        {
          id: "block",
          boundary: [
            { x: 0, y: 0 },
            { x: 40, y: 0 },
            { x: 40, y: 20 },
            { x: 0, y: 20 },
          ],
          parcelIds: ["pa", "pb"],
          roadEdgeIds: ["a0", "b0"],
        },
      ],
      parcels: [
        {
          id: "pa",
          blockId: "block",
          boundaryEdgeIds: ["a0", "a1", "a2", "a3"],
          areaM2: 400,
          centroid: { x: 10, y: 10 },
          frontageEdgeIds: ["a0"],
          accessEdgeIds: ["a0"],
          zoningDistrictId: "R2",
          historicalParentIds: [],
        },
        {
          id: "pb",
          blockId: "block",
          boundaryEdgeIds: ["b0", "b1", "b2", "a1"],
          areaM2: 400,
          centroid: { x: 30, y: 10 },
          frontageEdgeIds: ["b0"],
          accessEdgeIds: ["b0"],
          zoningDistrictId: "R2",
          historicalParentIds: [],
        },
      ],
      easements: [],
      lineage: [],
    };
    const graph = new CadastralGraph(shared);
    assert.deepEqual(graph.adjacentParcelIds("pa"), ["pb"]);
    assert.deepEqual(graph.adjacentParcelIds("pb"), ["pa"]);
  });
});

describe("urban-fabric-development", () => {
  const parcel: Parcel = {
    id: "parcel:underwriting:1",
    blockId: "block:underwriting",
    boundaryEdgeIds: ["e0", "e1", "e2", "e3"],
    areaM2: 1_000,
    centroid: { x: 20, y: 12.5 },
    frontageEdgeIds: ["e0"],
    accessEdgeIds: ["e0"],
    zoningDistrictId: "MU4",
    historicalParentIds: [],
  };

  const context: PhysicalDevelopmentContext = {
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
    marketRentPerM2ByUse: { residential: 320, retail: 450, office: 390 },
    demolitionCost: 0,
    relocationCost: 0,
    sitePreparationCost: 25_000,
    developerLeverage: 0.6,
    financingSpread: 0.02,
  };

  const physicalDeveloper: DeveloperSeed = {
    id: "physical-developer",
    availableCapital: 20_000_000,
    hurdleRate: 0.01,
    maxLeverage: 0.5,
    financingSpread: 0.01,
    riskTolerance: 1,
    maxConcurrentProjects: 2,
    minimumProjectCost: 0,
    preferences: { residential: 0.02, commercial: 0.02, industrial: 0 },
  };

  test("larger legal mixed-use massing changes revenue cost and return from actual floor area", () => {
    const system = new DevelopmentFeasibilitySystem();
    const small = system.evaluateCandidate(
      candidateFixture(2_000, 1_600),
      parcel,
      context,
    );
    const large = system.evaluateCandidate(
      candidateFixture(4_000, 3_200),
      parcel,
      context,
    );

    assert.ok(large.hardConstructionCost > small.hardConstructionCost);
    assert.ok(large.grossPotentialRent > small.grossPotentialRent);
    assert.ok(large.improvementValue > small.improvementValue);
    assert.notEqual(large.returnOnCost, small.returnOnCost);
    assert.equal(large.legal, true);
    assert.equal(large.siteId, parcel.id);
  });

  test("illegal zoning candidate is rejected before developer bidding", () => {
    const result = new DevelopmentFeasibilitySystem().evaluateCandidate(
      { ...candidateFixture(2_000, 1_600), zoningLegal: false },
      parcel,
      context,
    );

    assert.equal(result.legal, false);
    assert.equal(result.feasible, false);
    assert.ok(result.rejectionReasons.includes("zoning-compliance"));
  });

  test("physical mixed-use opportunity enters developer market with physical construction duration", () => {
    const feasibility = new DevelopmentFeasibilitySystem().evaluateCandidate(
      candidateFixture(4_000, 3_200),
      parcel,
      context,
    );
    const opportunity = profitable(feasibility);
    const market = new DeveloperMarketSystem({
      developers: [physicalDeveloper],
    });
    const tick = 100;
    const [award] = market.allocate([opportunity], {
      tick,
      marketInterestRate: 0.04,
    });

    assert.ok(award);
    assert.equal(award.lotId, parcel.id);
    assert.equal(award.definitionId, "main_street_mixed_use");
    assert.equal(award.completionTick, tick + feasibility.constructionTicks);
    assert.equal(market.listCommitments()[0]?.lotId, parcel.id);
  });

  test("physical massing variants retain distinct candidate identity through bids and the winning award", () => {
    const system = new DevelopmentFeasibilitySystem();
    const smallCandidate = candidateFixture(2_000, 1_600);
    const largeCandidate = candidateFixture(4_000, 3_200);
    const small = profitable(
      system.evaluateCandidate(smallCandidate, parcel, context),
    );
    const large = profitable(
      system.evaluateCandidate(largeCandidate, parcel, context),
    );
    const market = new DeveloperMarketSystem({
      developers: [physicalDeveloper],
    });

    const [award] = market.allocate([small, large], {
      tick: 100,
      marketInterestRate: 0.04,
    });
    const bids = market.lastBids();

    assert.equal(bids.length, 2);
    assert.equal(
      new Set(bids.map((bid) => bid.id)).size,
      2,
      "physical candidate variants need unique bid ids",
    );
    assert.deepEqual(
      new Set(bids.map((bid) => bid.physicalCandidateId)),
      new Set([smallCandidate.id, largeCandidate.id]),
    );
    assert.ok(award?.physicalCandidateId);
    assert.ok(
      [smallCandidate.id, largeCandidate.id].includes(
        award.physicalCandidateId,
      ),
    );
  });

  function profitable<
    T extends ReturnType<DevelopmentFeasibilitySystem["evaluateCandidate"]>,
  >(feasibility: T): T {
    return {
      ...feasibility,
      feasible: true,
      rejectionReasons: [],
      stabilizedValue: feasibility.preFinanceDevelopmentCost * 2.5,
      residualLandValue: feasibility.landValue * 2,
      riskScore: 0.1,
    } as T;
  }

  function candidateFixture(
    grossFloorAreaM2: number,
    usableFloorAreaM2: number,
  ): DevelopmentCandidate {
    const residentialArea = usableFloorAreaM2 * 0.75;
    const retailArea = usableFloorAreaM2 - residentialArea;
    return {
      id: `candidate:test:${grossFloorAreaM2}`,
      parcelIds: [parcel.id],
      typologyId: "main_street_mixed_use",
      targetUtilization: grossFloorAreaM2 / 4_000,
      footprint: [
        { x: 5, y: 5 },
        { x: 25, y: 5 },
        { x: 25, y: 20 },
        { x: 5, y: 20 },
      ],
      grossFloorAreaM2,
      usableFloorAreaM2,
      heightMeters: grossFloorAreaM2 <= 2_000 ? 12.8 : 25.6,
      stories: grossFloorAreaM2 <= 2_000 ? 4 : 8,
      realizedFAR: grossFloorAreaM2 / parcel.areaM2,
      coverageRatio: 0.3,
      floors: [
        {
          level: 1,
          elevationMeters: 0,
          grossAreaM2: grossFloorAreaM2,
          usableAreaM2: usableFloorAreaM2,
          uses: [
            { use: "residential", floorAreaM2: residentialArea },
            { use: "retail", floorAreaM2: retailArea },
          ],
        },
      ],
      uses: ["residential", "retail"],
      zoningLegal: true,
    };
  }
});

describe("urban-fabric-envelope", () => {
  function graph20x20Fixture(): CadastralGraph {
    const snapshot: CadastralSnapshot = {
      nodes: [
        { id: "n0", point: { x: 0, y: 0 } },
        { id: "n1", point: { x: 20, y: 0 } },
        { id: "n2", point: { x: 20, y: 20 } },
        { id: "n3", point: { x: 0, y: 20 } },
      ],
      edges: [
        {
          id: "e0",
          fromNodeId: "n0",
          toNodeId: "n1",
          leftParcelId: "p0",
          kind: "street-frontage",
          roadRef: "0,-1",
        },
        {
          id: "e1",
          fromNodeId: "n1",
          toNodeId: "n2",
          leftParcelId: "p0",
          kind: "property-boundary",
        },
        {
          id: "e2",
          fromNodeId: "n2",
          toNodeId: "n3",
          leftParcelId: "p0",
          kind: "property-boundary",
        },
        {
          id: "e3",
          fromNodeId: "n3",
          toNodeId: "n0",
          leftParcelId: "p0",
          kind: "property-boundary",
        },
      ],
      blocks: [
        {
          id: "b0",
          boundary: square(0, 0, 20, 20),
          parcelIds: ["p0"],
          roadEdgeIds: ["e0"],
        },
      ],
      parcels: [
        {
          id: "p0",
          blockId: "b0",
          boundaryEdgeIds: ["e0", "e1", "e2", "e3"],
          areaM2: 400,
          centroid: { x: 10, y: 10 },
          frontageEdgeIds: ["e0"],
          accessEdgeIds: ["e0"],
          zoningDistrictId: "MU4",
          historicalParentIds: [],
        },
      ],
      easements: [],
      lineage: [],
    };
    return new CadastralGraph(snapshot);
  }

  function skewedParcelFixture(): CadastralGraph {
    const boundary = [
      { x: 0, y: 0 },
      { x: 20, y: 0 },
      { x: 100, y: 1 },
      { x: 20, y: 20 },
      { x: 0, y: 20 },
    ] as const;
    return new CadastralGraph({
      nodes: boundary.map((point, index) => ({ id: `s${index}`, point })),
      edges: boundary.map((_, index) => ({
        id: `se${index}`,
        fromNodeId: `s${index}`,
        toNodeId: `s${(index + 1) % boundary.length}`,
        leftParcelId: "skew",
        kind:
          index === 0
            ? ("street-frontage" as const)
            : ("property-boundary" as const),
        ...(index === 0 ? { roadRef: "road:front" } : {}),
      })),
      blocks: [
        { id: "sb0", boundary, parcelIds: ["skew"], roadEdgeIds: ["se0"] },
      ],
      parcels: [
        {
          id: "skew",
          blockId: "sb0",
          boundaryEdgeIds: ["se0", "se1", "se2", "se3", "se4"],
          areaM2: 1200,
          centroid: { x: 34.44444444444444, y: 8 },
          frontageEdgeIds: ["se0"],
          accessEdgeIds: ["se0"],
          zoningDistrictId: "MU4",
          historicalParentIds: [],
        },
      ],
      easements: [],
      lineage: [],
    });
  }

  test("setbacks coverage height and FAR constrain a parcel envelope", () => {
    const system = new BuildableEnvelopeSystem();
    const envelope = system.evaluate(
      "p0",
      graph20x20Fixture(),
      {
        ...ZONING_DISTRICTS.MU4,
        maxFAR: 2,
        maxHeightMeters: 18,
        maxCoverageRatio: 0.5,
        frontSetbackMeters: 2,
        rearSetbackMeters: 2,
        sideSetbackMeters: 2,
      },
      [],
    );
    assert.equal(envelope.parcelAreaM2, 400);
    assert.equal(envelope.frontageMeters, 20);
    assert.equal(Math.round(envelope.maxFootprintAreaM2), 200);
    assert.equal(envelope.maxGrossFloorAreaM2, 800);
    assert.equal(envelope.maxHeightMeters, 18);
    assert.equal(envelope.maxStories, 5);
    assert.equal(envelope.effectiveFAR, 2);
  });

  test("rear setback uses perpendicular distance from the longest frontage", () => {
    const envelope = new BuildableEnvelopeSystem().evaluate(
      "skew",
      skewedParcelFixture(),
      {
        ...ZONING_DISTRICTS.MU4,
        maxFAR: 20,
        maxHeightMeters: 200,
        maxCoverageRatio: 1,
        frontSetbackMeters: 0,
        rearSetbackMeters: 5,
        sideSetbackMeters: 0,
        minParcelAreaM2: 0,
        minFrontageMeters: 0,
      },
      [],
    );
    assert.ok(envelope.buildableFootprint.length >= 3);
    assert.ok(
      Math.max(...envelope.buildableFootprint.map((point) => point.y)) <= 15.01,
    );
  });

  test("overlays compose height FAR setbacks and use rules deterministically", () => {
    const overlays: readonly ZoningOverlay[] = [
      {
        id: "airport:p0",
        kind: "airport-height",
        parcelIds: ["p0"],
        maxHeightMeters: 20,
        additionalFrontSetbackMeters: 1,
        prohibitedUses: ["hospitality"],
      },
      {
        id: "tod:p0",
        kind: "transit-oriented",
        parcelIds: ["p0"],
        maxFARMultiplier: 1.25,
        permittedUseAdditions: ["civic"],
      },
    ];
    const envelope = new BuildableEnvelopeSystem().evaluate(
      "p0",
      graph20x20Fixture(),
      ZONING_DISTRICTS.MU4,
      overlays,
    );
    assert.equal(envelope.maxHeightMeters, 20);
    assert.equal(envelope.allowedFAR, 5);
    assert.ok(envelope.permittedUses.includes("civic"));
    assert.equal(envelope.permittedUses.includes("hospitality"), false);
    assert.deepEqual(
      envelope.limitingConstraints
        .filter((value) => value.code === "overlay")
        .map((value) => value.sourceId),
      ["airport:p0", "tod:p0"],
    );
  });

  test("minimum parcel dimensions can eliminate new-build capacity without deleting the parcel", () => {
    const envelope = new BuildableEnvelopeSystem().evaluate(
      "p0",
      graph20x20Fixture(),
      {
        ...ZONING_DISTRICTS.MU4,
        minParcelAreaM2: 500,
      },
      [],
    );
    assert.equal(envelope.maxFootprintAreaM2, 0);
    assert.equal(envelope.maxGrossFloorAreaM2, 0);
    assert.ok(
      envelope.limitingConstraints.some(
        (constraint) => constraint.code === "minimum-area",
      ),
    );
  });

  test("compliance reports exact dimensional violations", () => {
    const result = new ZoningComplianceSystem().evaluate(
      candidateFixture({ realizedFAR: 4.2, heightMeters: 35 }),
      envelopeFixture({ effectiveFAR: 4, maxHeightMeters: 30 }),
    );
    assert.equal(result.legal, false);
    assert.deepEqual(
      result.violations.map((violation) => violation.code).sort(),
      ["far", "height"],
    );
  });

  test("compliance rejects footprint and use violations independently", () => {
    const result = new ZoningComplianceSystem().evaluate(
      candidateFixture({
        footprint: square(0, 0, 19, 19),
        uses: ["residential", "heavy-industrial"],
      }),
      envelopeFixture({
        buildableFootprint: square(2, 2, 18, 18),
        permittedUses: ["residential"],
      }),
    );
    assert.equal(result.legal, false);
    assert.deepEqual(
      result.violations.map((violation) => violation.code).sort(),
      ["footprint", "use"],
    );
  });

  function candidateFixture(
    overrides: Partial<ZoningCandidate> = {},
  ): ZoningCandidate {
    return {
      footprint: square(2, 2, 10, 10),
      realizedFAR: 2,
      coverageRatio: 0.2,
      heightMeters: 18,
      stories: 5,
      uses: ["residential"],
      ...overrides,
    };
  }

  function envelopeFixture(
    overrides: Partial<ParcelDevelopmentEnvelope> = {},
  ): ParcelDevelopmentEnvelope {
    return {
      parcelId: "p0",
      districtId: "MU4",
      buildableFootprint: square(0, 0, 20, 20),
      parcelAreaM2: 400,
      frontageMeters: 20,
      maxFootprintAreaM2: 300,
      maxGrossFloorAreaM2: 1600,
      maxHeightMeters: 30,
      maxStories: 8,
      allowedFAR: 4,
      effectiveFAR: 4,
      effectiveCoverageRatio: 0.75,
      permittedUses: ["residential", "retail", "office", "hospitality"],
      limitingConstraints: [],
      ...overrides,
    };
  }

  function square(minX: number, minY: number, maxX: number, maxY: number) {
    return [
      { x: minX, y: minY },
      { x: maxX, y: minY },
      { x: maxX, y: maxY },
      { x: minX, y: maxY },
    ] as const;
  }
});

describe("urban-fabric-envelope-disconnected", () => {
  const boundary = [
    { x: 0, y: 0 },
    { x: 10, y: 0 },
    { x: 10, y: 4 },
    { x: 20, y: 4 },
    { x: 20, y: 0 },
    { x: 30, y: 0 },
    { x: 30, y: 10 },
    { x: 20, y: 10 },
    { x: 20, y: 6 },
    { x: 10, y: 6 },
    { x: 10, y: 10 },
    { x: 0, y: 10 },
  ] as const;

  function dumbbellParcel(): CadastralGraph {
    return new CadastralGraph({
      nodes: boundary.map((point, index) => ({ id: `n${index}`, point })),
      edges: boundary.map((_, index) => ({
        id: `e${index}`,
        fromNodeId: `n${index}`,
        toNodeId: `n${(index + 1) % boundary.length}`,
        leftParcelId: "p0",
        kind:
          index === 0
            ? ("street-frontage" as const)
            : ("property-boundary" as const),
        ...(index === 0 ? { roadRef: "road:front" } : {}),
      })),
      blocks: [{ id: "b0", boundary, parcelIds: ["p0"], roadEdgeIds: ["e0"] }],
      parcels: [
        {
          id: "p0",
          blockId: "b0",
          boundaryEdgeIds: boundary.map((_, index) => `e${index}`),
          areaM2: 220,
          centroid: { x: 15, y: 5 },
          frontageEdgeIds: ["e0"],
          accessEdgeIds: ["e0"],
          zoningDistrictId: "MU4",
          historicalParentIds: [],
        },
      ],
      easements: [],
      lineage: [],
    });
  }

  test("setbacks that sever a narrow parcel neck keep the largest piece and explain the disconnection", () => {
    const envelope = new BuildableEnvelopeSystem().evaluate(
      "p0",
      dumbbellParcel(),
      {
        ...ZONING_DISTRICTS.MU4,
        maxFAR: 20,
        maxHeightMeters: 200,
        maxCoverageRatio: 1,
        frontSetbackMeters: 1.1,
        rearSetbackMeters: 1.1,
        sideSetbackMeters: 1.1,
        minParcelAreaM2: 0,
        minFrontageMeters: 0,
      },
      [],
    );

    assert.ok(envelope.buildableFootprint.length >= 3);
    assert.ok(envelope.maxFootprintAreaM2 > 0);
    assert.ok(
      envelope.limitingConstraints.some(
        (constraint) => constraint.code === "disconnected-envelope",
      ),
    );
  });
});

describe("urban-fabric-fuzz", () => {
  const FUZZ_SEEDS = [3, 7, 11, 19, 31, 47, 73, 101] as const;
  const AREA_TOLERANCE_M2 = 0.05;
  const EPSILON = 1e-7;

  test("deterministic cadastral mutation fuzz preserves topology and controlled land area", () => {
    for (const seed of FUZZ_SEEDS) {
      const graph = new CadastralGraph(rowParcelFixture());
      const mutation = new CadastralMutationSystem(graph);
      const random = seededRandom(seed);
      const originalControlledArea = privateLandArea(graph);
      let dedicatedRightOfWayArea = 0;
      let committedMutations = 0;

      for (let step = 0; step < 80; step += 1) {
        const operation = step < 5 ? step : random() % 5;
        const result = runMutation(operation, graph, mutation, random);
        if (result.committed) {
          committedMutations += 1;
          dedicatedRightOfWayArea += result.dedicatedRightOfWayArea;
        }

        const validation = validateCadastralGraph(graph);
        assert.equal(
          validation.valid,
          true,
          `seed ${seed} step ${step}: ${validation.errors.map((error) => `${error.code}:${error.message}`).join(",")}`,
        );
        assert.deepEqual(
          new CadastralGraph(graph.snapshot()).snapshot(),
          graph.snapshot(),
          `seed ${seed} step ${step} round-trip`,
        );
      }

      assert.ok(
        committedMutations >= 8,
        `seed ${seed} exercised only ${committedMutations} committed mutations`,
      );
      const finalControlledArea =
        privateLandArea(graph) + dedicatedRightOfWayArea;
      assert.ok(
        Math.abs(finalControlledArea - originalControlledArea) <=
          AREA_TOLERANCE_M2,
        `seed ${seed} area drift: original=${originalControlledArea}, final=${finalControlledArea}`,
      );
    }
  });

  type MutationAttempt = Readonly<{
    committed: boolean;
    dedicatedRightOfWayArea: number;
  }>;

  function runMutation(
    operation: number,
    graph: CadastralGraph,
    mutation: CadastralMutationSystem,
    random: () => number,
  ): MutationAttempt {
    const attempts = [
      operation,
      (operation + 1) % 5,
      (operation + 2) % 5,
      (operation + 3) % 5,
      (operation + 4) % 5,
    ];
    for (const candidate of attempts) {
      const result =
        candidate === 0
          ? trySplit(graph, mutation, random)
          : candidate === 1
            ? tryCreateEasement(graph, mutation, random)
            : candidate === 2
              ? tryRemoveEasement(graph, mutation, random)
              : candidate === 3
                ? tryAssembly(graph, mutation, random)
                : tryRightOfWay(graph, mutation, random);
      if (result !== null) return result;
    }
    return Object.freeze({ committed: false, dedicatedRightOfWayArea: 0 });
  }

  function trySplit(
    graph: CadastralGraph,
    mutation: CadastralMutationSystem,
    random: () => number,
  ): MutationAttempt | null {
    const easementParcelIds = new Set(
      graph.listEasements().flatMap((easement) => easement.parcelIds),
    );
    const candidates = graph
      .listParcels()
      .filter((parcel) => !easementParcelIds.has(parcel.id))
      .map((parcel) => ({
        parcel,
        rectangle: rectangleOf(graph.parcelPolygon(parcel.id)),
      }))
      .filter(
        (entry): entry is { parcel: Parcel; rectangle: Rectangle } =>
          entry.rectangle !== null,
      )
      .filter(({ rectangle }) => rectangle.width >= 4 || rectangle.height >= 4)
      .sort((left, right) => left.parcel.id.localeCompare(right.parcel.id));
    if (candidates.length === 0) return null;

    const selected = candidates[random() % candidates.length]!;
    const splitVertically =
      selected.rectangle.width >= 4 &&
      (selected.rectangle.height < 4 || random() % 2 === 0);
    const cut = splitVertically
      ? [
          {
            x: midpoint(selected.rectangle.minX, selected.rectangle.maxX),
            y: selected.rectangle.minY,
          },
          {
            x: midpoint(selected.rectangle.minX, selected.rectangle.maxX),
            y: selected.rectangle.maxY,
          },
        ]
      : [
          {
            x: selected.rectangle.minX,
            y: midpoint(selected.rectangle.minY, selected.rectangle.maxY),
          },
          {
            x: selected.rectangle.maxX,
            y: midpoint(selected.rectangle.minY, selected.rectangle.maxY),
          },
        ];
    const result = mutation.splitParcel(selected.parcel.id, cut);
    return Object.freeze({
      committed: result.committed,
      dedicatedRightOfWayArea: 0,
    });
  }

  function tryCreateEasement(
    graph: CadastralGraph,
    mutation: CadastralMutationSystem,
    random: () => number,
  ): MutationAttempt | null {
    const easementParcelIds = new Set(
      graph.listEasements().flatMap((easement) => easement.parcelIds),
    );
    const candidates = graph
      .listParcels()
      .filter((parcel) => !easementParcelIds.has(parcel.id))
      .map((parcel) => ({
        parcel,
        rectangle: rectangleOf(graph.parcelPolygon(parcel.id)),
      }))
      .filter(
        (entry): entry is { parcel: Parcel; rectangle: Rectangle } =>
          entry.rectangle !== null,
      )
      .filter(({ rectangle }) => rectangle.width >= 1 && rectangle.height >= 1)
      .sort((left, right) => left.parcel.id.localeCompare(right.parcel.id));
    if (candidates.length === 0) return null;

    const selected = candidates[random() % candidates.length]!;
    const { minX, maxX, minY, maxY } = selected.rectangle;
    const x = midpoint(minX, maxX);
    const result = mutation.createEasement([selected.parcel.id], "utility", [
      { x, y: minY + (maxY - minY) * 0.25 },
      { x, y: minY + (maxY - minY) * 0.75 },
    ]);
    return Object.freeze({
      committed: result.committed,
      dedicatedRightOfWayArea: 0,
    });
  }

  function tryRemoveEasement(
    graph: CadastralGraph,
    mutation: CadastralMutationSystem,
    random: () => number,
  ): MutationAttempt | null {
    const easements = [...graph.listEasements()].sort((left, right) =>
      left.id.localeCompare(right.id),
    );
    if (easements.length === 0) return null;
    const result = mutation.removeEasement(
      easements[random() % easements.length]!.id,
    );
    return Object.freeze({
      committed: result.committed,
      dedicatedRightOfWayArea: 0,
    });
  }

  function tryAssembly(
    graph: CadastralGraph,
    mutation: CadastralMutationSystem,
    random: () => number,
  ): MutationAttempt | null {
    const easementParcelIds = new Set(
      graph.listEasements().flatMap((easement) => easement.parcelIds),
    );
    const pairs: Array<readonly [string, string]> = [];
    for (const parcel of [...graph.listParcels()].sort((left, right) =>
      left.id.localeCompare(right.id),
    )) {
      if (easementParcelIds.has(parcel.id)) continue;
      for (const adjacentId of graph.adjacentParcelIds(parcel.id)) {
        if (parcel.id >= adjacentId || easementParcelIds.has(adjacentId))
          continue;
        const adjacent = graph.getParcel(adjacentId);
        if (
          !adjacent ||
          parcel.blockId !== adjacent.blockId ||
          parcel.zoningDistrictId !== adjacent.zoningDistrictId ||
          parcel.ownerId !== adjacent.ownerId
        )
          continue;
        if (
          !formsRectangle(
            graph.parcelPolygon(parcel.id),
            graph.parcelPolygon(adjacentId),
          )
        )
          continue;
        pairs.push(Object.freeze([parcel.id, adjacentId]));
      }
    }
    if (pairs.length === 0) return null;
    pairs.sort((left, right) =>
      `${left[0]}|${left[1]}`.localeCompare(`${right[0]}|${right[1]}`),
    );
    const pair = pairs[random() % pairs.length]!;
    const result = mutation.assembleParcels(pair);
    return Object.freeze({
      committed: result.committed,
      dedicatedRightOfWayArea: 0,
    });
  }

  function tryRightOfWay(
    graph: CadastralGraph,
    mutation: CadastralMutationSystem,
    random: () => number,
  ): MutationAttempt | null {
    const easementParcelIds = new Set(
      graph.listEasements().flatMap((easement) => easement.parcelIds),
    );
    const candidates = graph
      .listParcels()
      .filter((parcel) => !easementParcelIds.has(parcel.id))
      .map((parcel) => ({
        parcel,
        rectangle: rectangleOf(graph.parcelPolygon(parcel.id)),
      }))
      .filter(
        (entry): entry is { parcel: Parcel; rectangle: Rectangle } =>
          entry.rectangle !== null,
      )
      .filter(
        ({ rectangle }) =>
          rectangle.minY === 0 && rectangle.height >= 4 && rectangle.width >= 1,
      )
      .sort((left, right) => left.parcel.id.localeCompare(right.parcel.id));
    if (candidates.length === 0) return null;

    const selected = candidates[random() % candidates.length]!;
    const stripHeight = Math.min(1, selected.rectangle.height / 4);
    const dedication: PolygonRing = [
      { x: selected.rectangle.minX, y: selected.rectangle.minY },
      { x: selected.rectangle.maxX, y: selected.rectangle.minY },
      { x: selected.rectangle.maxX, y: selected.rectangle.minY + stripHeight },
      { x: selected.rectangle.minX, y: selected.rectangle.minY + stripHeight },
    ];
    const dedicatedArea = polygonArea(dedication);
    const result = mutation.dedicateRightOfWay(selected.parcel.id, dedication);
    return Object.freeze({
      committed: result.committed,
      dedicatedRightOfWayArea: result.committed ? dedicatedArea : 0,
    });
  }

  type Rectangle = Readonly<{
    minX: number;
    maxX: number;
    minY: number;
    maxY: number;
    width: number;
    height: number;
  }>;

  function rectangleOf(polygon: PolygonRing): Rectangle | null {
    const xs = polygon.map((point) => point.x);
    const ys = polygon.map((point) => point.y);
    const minX = Math.min(...xs);
    const maxX = Math.max(...xs);
    const minY = Math.min(...ys);
    const maxY = Math.max(...ys);
    const width = maxX - minX;
    const height = maxY - minY;
    if (width <= EPSILON || height <= EPSILON) return null;
    if (Math.abs(polygonArea(polygon) - width * height) > AREA_TOLERANCE_M2)
      return null;
    return Object.freeze({ minX, maxX, minY, maxY, width, height });
  }

  function formsRectangle(left: PolygonRing, right: PolygonRing): boolean {
    const points = [...left, ...right];
    const minX = Math.min(...points.map((point) => point.x));
    const maxX = Math.max(...points.map((point) => point.x));
    const minY = Math.min(...points.map((point) => point.y));
    const maxY = Math.max(...points.map((point) => point.y));
    const boundingArea = (maxX - minX) * (maxY - minY);
    return (
      Math.abs(polygonArea(left) + polygonArea(right) - boundingArea) <=
      AREA_TOLERANCE_M2
    );
  }

  function privateLandArea(graph: CadastralGraph): number {
    return graph.listParcels().reduce((sum, parcel) => sum + parcel.areaM2, 0);
  }

  function midpoint(left: number, right: number): number {
    return Math.round(((left + right) / 2) * 100) / 100;
  }

  function seededRandom(seed: number): () => number {
    let state = seed >>> 0;
    return () => {
      state ^= state << 13;
      state ^= state >>> 17;
      state ^= state << 5;
      return state >>> 0;
    };
  }

  function rowParcelFixture(): CadastralSnapshot {
    const parcelCount = 4;
    const cellWidth = 20;
    const height = 20;
    const nodes = [] as Array<{ id: string; point: { x: number; y: number } }>;
    for (let index = 0; index <= parcelCount; index += 1) {
      nodes.push({
        id: `south:${index}`,
        point: { x: index * cellWidth, y: 0 },
      });
      nodes.push({
        id: `north:${index}`,
        point: { x: index * cellWidth, y: height },
      });
    }

    const edges = [] as Array<{
      id: string;
      fromNodeId: string;
      toNodeId: string;
      leftParcelId?: string;
      rightParcelId?: string;
      kind: "street-frontage" | "property-boundary";
      roadRef?: string;
    }>;
    for (let index = 0; index < parcelCount; index += 1) {
      edges.push({
        id: `front:${index}`,
        fromNodeId: `south:${index}`,
        toNodeId: `south:${index + 1}`,
        leftParcelId: `p${index}`,
        kind: "street-frontage",
        roadRef: `south-road:${index}`,
      });
      edges.push({
        id: `top:${index}`,
        fromNodeId: `north:${index + 1}`,
        toNodeId: `north:${index}`,
        leftParcelId: `p${index}`,
        kind: "property-boundary",
      });
    }
    edges.push({
      id: "west",
      fromNodeId: "north:0",
      toNodeId: "south:0",
      leftParcelId: "p0",
      kind: "property-boundary",
    });
    edges.push({
      id: "east",
      fromNodeId: `south:${parcelCount}`,
      toNodeId: `north:${parcelCount}`,
      leftParcelId: `p${parcelCount - 1}`,
      kind: "property-boundary",
    });
    for (let index = 1; index < parcelCount; index += 1) {
      edges.push({
        id: `shared:${index}`,
        fromNodeId: `south:${index}`,
        toNodeId: `north:${index}`,
        leftParcelId: `p${index - 1}`,
        rightParcelId: `p${index}`,
        kind: "property-boundary",
      });
    }

    const parcels = Array.from({ length: parcelCount }, (_, index) => ({
      id: `p${index}`,
      blockId: "block",
      boundaryEdgeIds: [
        `front:${index}`,
        index === parcelCount - 1 ? "east" : `shared:${index + 1}`,
        `top:${index}`,
        index === 0 ? "west" : `shared:${index}`,
      ],
      areaM2: cellWidth * height,
      centroid: { x: index * cellWidth + cellWidth / 2, y: height / 2 },
      frontageEdgeIds: [`front:${index}`],
      accessEdgeIds: [`front:${index}`],
      zoningDistrictId: "R2",
      ownerId: "owner:fuzz",
      historicalParentIds: [],
    }));

    return {
      nodes,
      edges,
      blocks: [
        {
          id: "block",
          boundary: [
            { x: 0, y: 0 },
            { x: parcelCount * cellWidth, y: 0 },
            { x: parcelCount * cellWidth, y: height },
            { x: 0, y: height },
          ],
          parcelIds: parcels.map((parcel) => parcel.id),
          roadEdgeIds: parcels.map((_, index) => `front:${index}`),
        },
      ],
      parcels,
      easements: [],
      lineage: [],
    };
  }
});

describe("urban-fabric-geometry", () => {
  const square = [
    { x: 0, y: 0 },
    { x: 20, y: 0 },
    { x: 20, y: 20 },
    { x: 0, y: 20 },
  ] as const;

  test("geometry normalizes to centimeter precision", () => {
    assert.deepEqual(normalizePoint({ x: 1.2349, y: 8.7651 }), {
      x: 1.23,
      y: 8.77,
    });
    assert.equal(LEGACY_CELL_SIZE_METERS, 20);
  });

  test("square geometry has stable area centroid and inset", () => {
    assert.equal(polygonArea(square), 400);
    assert.deepEqual(polygonCentroid(square), { x: 10, y: 10 });
    const inset = offsetPolygon(square, -2);
    assert.equal(inset.length, 1);
    assert.equal(Math.round(polygonArea(inset[0]!) * 100) / 100, 256);
  });

  test("boolean operations conserve expected rectangular area", () => {
    const clip = [
      { x: 10, y: 0 },
      { x: 30, y: 0 },
      { x: 30, y: 20 },
      { x: 10, y: 20 },
    ] as const;
    const unionResult = polygonUnion(square, clip);
    const intersection = polygonIntersection(square, clip);
    const difference = polygonDifference(square, clip);
    assert.equal(
      unionResult.reduce((sum, ring) => sum + polygonArea(ring), 0),
      600,
    );
    assert.equal(
      intersection.reduce((sum, ring) => sum + polygonArea(ring), 0),
      200,
    );
    assert.equal(
      difference.reduce((sum, ring) => sum + polygonArea(ring), 0),
      200,
    );
  });

  test("boolean output is canonical across equivalent vertex orderings", () => {
    const shifted = [
      { x: 20, y: 20 },
      { x: 0, y: 20 },
      { x: 0, y: 0 },
      { x: 20, y: 0 },
    ] as const;
    assert.deepEqual(polygonUnion(square), polygonUnion(shifted));
  });

  test("point inclusion treats parcel boundaries as inside", () => {
    assert.equal(pointInPolygon({ x: 10, y: 10 }, square), true);
    assert.equal(pointInPolygon({ x: 0, y: 8 }, square), true);
    assert.equal(pointInPolygon({ x: 21, y: 10 }, square), false);
  });
});

describe("urban-fabric-hbu", () => {
  const hbu = new HighestBestUseSystem();

  test("profitable existing NOI can make hold the highest-and-best-use", () => {
    const result = hbu.evaluate(
      hbuInput({
        holdValue: 5_000_000,
        redevelopmentNetValue: 4_700_000,
      }),
    );

    assert.equal(result.bestStrategy, "hold");
    assert.ok(result.redevelopmentPremium < 0);
    assert.equal(result.bestValue, 5_000_000);
  });

  test("upzoning and deterioration can make redevelopment win", () => {
    const result = hbu.evaluate(
      hbuInput({
        holdValue: 2_000_000,
        redevelopmentNetValue: 5_500_000,
        redevelopmentExpectedReturn: 0.24,
        buildingCondition: 35,
      }),
    );

    assert.equal(result.bestStrategy, "redevelop");
    assert.ok(result.redevelopmentPremium > 0);
    assert.equal(result.bestValue, 5_500_000);
  });

  test("higher-value strategy stays blocked when risk-adjusted return misses developer hurdle", () => {
    const result = hbu.evaluate(
      hbuInput({
        holdValue: 2_500_000,
        redevelopmentNetValue: 6_000_000,
        redevelopmentExpectedReturn: 0.13,
        redevelopmentRiskScore: 0.45,
        developerHurdleRate: 0.12,
      }),
    );

    assert.equal(result.bestStrategy, "hold");
    assert.ok(
      result.alternatives.some(
        (alternative) =>
          alternative.strategy === "redevelop" &&
          alternative.eligible === false,
      ),
    );
  });

  test("renovation and adaptive conversion compete with hold and redevelopment on net value", () => {
    const result = hbu.evaluate(
      hbuInput({
        holdValue: 2_000_000,
        renovationNetValue: 3_400_000,
        renovationExpectedReturn: 0.18,
        conversionNetValue: 4_100_000,
        conversionExpectedReturn: 0.2,
        redevelopmentNetValue: 3_900_000,
        redevelopmentExpectedReturn: 0.19,
      }),
    );

    assert.equal(result.bestStrategy, "convert");
    assert.equal(result.bestValue, 4_100_000);
  });

  test("property transaction changes owner and records land and improvement value", () => {
    const market = new PropertyMarketSystem([
      { parcelId: "p1", ownerId: "owner:a", reservationValue: 1_400_000 },
    ]);
    const tx = market.transact(
      transactionInput({
        parcelIds: ["p1"],
        buyerId: "developer:b",
        sellerId: "owner:a",
        price: 1_600_000,
        landValue: 900_000,
        improvementValue: 700_000,
      }),
    );

    assert.equal(market.ownerOf("p1"), "developer:b");
    assert.equal(tx.purpose, "redevelopment");
    assert.equal(tx.landValue, 900_000);
    assert.equal(tx.improvementValue, 700_000);
    assert.equal(tx.price, 1_600_000);
  });

  test("multi-parcel property transfer is atomic when seller ownership is inconsistent", () => {
    const market = new PropertyMarketSystem([
      { parcelId: "p1", ownerId: "owner:a", reservationValue: 1_000_000 },
      { parcelId: "p2", ownerId: "owner:c", reservationValue: 800_000 },
    ]);

    assert.throws(
      () =>
        market.transact(
          transactionInput({
            parcelIds: ["p1", "p2"],
            buyerId: "developer:b",
            sellerId: "owner:a",
            price: 2_000_000,
            landValue: 1_500_000,
            improvementValue: 500_000,
          }),
        ),
      /owner|seller/i,
    );
    assert.equal(market.ownerOf("p1"), "owner:a");
    assert.equal(market.ownerOf("p2"), "owner:c");
  });

  function hbuInput(
    overrides: Partial<HighestBestUseInput> = {},
  ): HighestBestUseInput {
    return {
      parcelIds: ["p1"],
      holdValue: 3_000_000,
      buildingCondition: 70,
      developerHurdleRate: 0.12,
      renovationNetValue: 0,
      renovationExpectedReturn: 0,
      renovationRiskScore: 0.1,
      conversionNetValue: 0,
      conversionExpectedReturn: 0,
      conversionRiskScore: 0.15,
      redevelopmentNetValue: 4_000_000,
      redevelopmentExpectedReturn: 0.18,
      redevelopmentRiskScore: 0.2,
      ...overrides,
    };
  }

  function transactionInput(
    overrides: Partial<PropertyTransactionInput> = {},
  ): PropertyTransactionInput {
    return {
      tick: 100,
      parcelIds: ["p1"],
      buyerId: "developer:b",
      sellerId: "owner:a",
      purpose: "redevelopment",
      price: 1_600_000,
      landValue: 900_000,
      improvementValue: 700_000,
      ...overrides,
    };
  }

  test("property holdings can be registered, revalued, and released only without transaction history", () => {
    const market = new PropertyMarketSystem([
      { parcelId: "parcel:a", ownerId: "owner:a", reservationValue: 100 },
    ]);
    market.registerHolding({
      parcelId: "parcel:b",
      ownerId: "owner:b",
      reservationValue: 50,
    });
    assert.throws(
      () =>
        market.registerHolding({
          parcelId: "parcel:b",
          ownerId: "owner:x",
          reservationValue: 1,
        }),
      /duplicate/,
    );
    assert.throws(() => market.revalue("parcel:b", -1), /reservationValue/);
    market.revalue("parcel:b", 75);
    assert.equal(market.reservationValue("parcel:b"), 75);

    market.transact({
      tick: 3,
      parcelIds: ["parcel:a"],
      buyerId: "owner:b",
      sellerId: "owner:a",
      purpose: "sale",
      price: 100,
      landValue: 40,
      improvementValue: 60,
    });
    assert.equal(market.hasTransactionHistory("parcel:a"), true);
    assert.throws(
      () => market.releaseHolding("parcel:a"),
      /transaction history/,
    );

    market.releaseHolding("parcel:b");
    assert.equal(market.ownerOf("parcel:b"), undefined);
    assert.throws(() => market.releaseHolding("parcel:b"), /no owner record/);
    assert.deepEqual(
      market.snapshot().holdings.map((holding) => holding.parcelId),
      ["parcel:a"],
    );
  });
});

describe("urban-fabric-integration", () => {
  function flatTerrain(width = 12, height = 8): TerrainGrid {
    const cells: TerrainCell[] = Array.from({ length: width * height }, () => ({
      elevation: 0.5,
      water: false,
      buildable: true,
      biome: "grass" as const,
    }));
    return new TerrainGrid(width, height, cells);
  }

  test("simulation owns cadastral parcels while legacy lot view preserves cell identity", () => {
    const core = new SimulationCore({
      terrain: flatTerrain(),
      startingFunds: 150_000,
      seed: 7,
    });
    core.buildRoad(
      Array.from({ length: 8 }, (_, index) => ({ x: index + 2, y: 4 })),
      "local",
    );
    core.paintZone(
      [
        { x: 3, y: 3 },
        { x: 4, y: 3 },
        { x: 5, y: 3 },
      ],
      "residential",
    );
    core.step(1);

    const cadastre = (
      core as SimulationCore & { readonly cadastre?: CadastralGraph }
    ).cadastre;
    assert.ok(
      cadastre,
      "SimulationCore must expose the canonical cadastral graph",
    );

    const frontageParcels = cadastre
      .listParcels()
      .filter((parcel) => parcel.frontageEdgeIds.length > 0);
    assert.equal(
      frontageParcels.length,
      1,
      "three contiguous compatible frontage cells should form one canonical parcel",
    );
    const legacyLots = core.lots.list();
    assert.deepEqual(
      legacyLots.map((lot) => lot.id),
      ["lot:3,3", "lot:4,3", "lot:5,3"],
      "legacy lot facade must preserve V7/V8 cell IDs while deriving from cadastral frontage",
    );
    assert.equal(
      legacyLots.some((lot) =>
        Object.prototype.hasOwnProperty.call(lot, "parcelId"),
      ),
      false,
      "legacy lot facade must not gain a Task 13-only identity field",
    );
    const canonicalPolygon = cadastre.parcelPolygon(frontageParcels[0]!.id);
    for (const lot of legacyLots) {
      assert.equal(
        pointInPolygon(
          {
            x: (lot.x + 0.5) * LEGACY_CELL_SIZE_METERS,
            y: (lot.y + 0.5) * LEGACY_CELL_SIZE_METERS,
          },
          canonicalPolygon,
        ),
        true,
        `${lot.id} should resolve geometrically inside ${frontageParcels[0]!.id}`,
      );
    }
  });

  test("SimulationCore exposes the parcel envelope and massing runtime pipeline", () => {
    const core = new SimulationCore({
      terrain: flatTerrain(),
      startingFunds: 150_000,
      seed: 11,
    });
    assert.equal(core.buildRoad([{ x: 3, y: 4 }], "local").ok, true);
    assert.equal(core.paintZone([{ x: 3, y: 3 }], "residential").painted, 1);

    const parcel = core.cadastre.listParcels()[0];
    assert.ok(parcel);
    const district = districtForLegacyZone("residential");
    const envelope = core.buildableEnvelopes.evaluate(
      parcel.id,
      core.cadastre,
      district,
    );
    assert.equal(envelope.parcelId, parcel.id);
    assert.ok(envelope.maxGrossFloorAreaM2 > 0);

    const candidates = core.buildingMassing.generate(
      parcel,
      envelope,
      BUILDING_TYPOLOGIES,
    );
    assert.ok(candidates.length > 0);
    const candidate = candidates[0]!;
    assert.equal(
      core.zoningCompliance.evaluate(candidate, envelope).legal,
      true,
    );

    assert.ok(core.buildingLifecycle);
    assert.ok(core.renovation);
    assert.ok(core.highestBestUse);
    assert.ok(core.propertyMarket);
    assert.ok(core.siteAssembly);
  });
});

describe("urban-fabric-lifecycle", () => {
  const typology = getBuildingTypology("main_street_mixed_use");

  test("adequate maintenance slows deterioration and backlog growth", () => {
    const lifecycle = new BuildingLifecycleSystem();
    const building = buildingFixture({
      lifecycle: lifecycleFixture({
        ageTicks: 2_500,
        effectiveAge: 10,
        condition: 78,
        maintenanceBacklog: 12_000,
      }),
    });
    const required = requiredMaintenanceCost(building, typology);
    const neglected = lifecycle.tick(
      building,
      typology,
      lifecycleInput({ maintenanceSpend: 0 }),
    );
    const maintained = lifecycle.tick(
      building,
      typology,
      lifecycleInput({ maintenanceSpend: required }),
    );

    assert.ok(maintained.condition > neglected.condition);
    assert.ok(maintained.maintenanceBacklog < neglected.maintenanceBacklog);
    assert.ok(
      maintained.deferredMaintenanceTicks < neglected.deferredMaintenanceTicks,
    );
  });

  test("chronic vacancy raises distress deterministically relative to occupied stock", () => {
    const lifecycle = new BuildingLifecycleSystem();
    let vacant = lifecycleFixture({
      ageTicks: 1_000,
      effectiveAge: 4,
      condition: 82,
    });
    let occupied = vacant;

    for (let cycle = 0; cycle < 12; cycle += 1) {
      const vacantBuilding = buildingFixture({ lifecycle: vacant });
      const occupiedBuilding = buildingFixture({ lifecycle: occupied });
      vacant = lifecycle.tick(
        vacantBuilding,
        typology,
        lifecycleInput({
          maintenanceSpend: requiredMaintenanceCost(vacantBuilding, typology),
          occupancyRatio: 0.05,
        }),
      );
      occupied = lifecycle.tick(
        occupiedBuilding,
        typology,
        lifecycleInput({
          maintenanceSpend: requiredMaintenanceCost(occupiedBuilding, typology),
          occupancyRatio: 0.95,
        }),
      );
    }

    assert.ok(vacant.vacancyDurationTicks > occupied.vacancyDurationTicks);
    assert.ok(vacant.distressScore > occupied.distressScore);
    assert.ok(vacant.condition < occupied.condition);
  });

  test("required maintenance rises with effective age and building complexity", () => {
    const young = buildingFixture({
      lifecycle: lifecycleFixture({ effectiveAge: 2 }),
    });
    const old = buildingFixture({
      lifecycle: lifecycleFixture({ effectiveAge: 45 }),
    });
    const simpleTypology = { ...typology, complexityFactor: 0.8 };
    const complexTypology = { ...typology, complexityFactor: 1.4 };

    assert.ok(
      requiredMaintenanceCost(old, typology) >
        requiredMaintenanceCost(young, typology),
    );
    assert.ok(
      requiredMaintenanceCost(young, complexTypology) >
        requiredMaintenanceCost(young, simpleTypology),
    );
  });

  test("condition rent factor is bounded and materially penalizes distressed buildings", () => {
    assert.equal(conditionRentFactor(100), 1);
    assert.ok(conditionRentFactor(34) < conditionRentFactor(60));
    assert.ok(conditionRentFactor(19) < conditionRentFactor(34));
    assert.ok(conditionRentFactor(0) >= 0);
    assert.ok(conditionRentFactor(100) <= 1);
  });

  function lifecycleInput(
    overrides: Partial<BuildingLifecycleInput> = {},
  ): BuildingLifecycleInput {
    return {
      maintenanceSpend: 0,
      occupancyRatio: 0.9,
      utilizationRatio: 0.75,
      environmentalStress: 0.1,
      serviceStress: 0.1,
      cadenceTicks: 25,
      ...overrides,
    };
  }

  function buildingFixture(overrides: Partial<BuildingV2> = {}): BuildingV2 {
    return {
      id: "building:lifecycle:1",
      parcelIds: ["parcel:lifecycle:1"],
      typologyId: typology.id,
      footprint: [
        { x: 0, y: 0 },
        { x: 20, y: 0 },
        { x: 20, y: 20 },
        { x: 0, y: 20 },
      ],
      grossFloorAreaM2: 4_000,
      usableFloorAreaM2: 3_200,
      heightMeters: 16,
      stories: 5,
      realizedFAR: 4,
      coverageRatio: 0.4,
      floors: [],
      status: "occupied",
      yearBuilt: 0,
      projectCost: 2_500_000,
      entitlement: {
        approvalTick: 0,
        zoningDistrictId: "MU4",
        approvedFAR: 4,
        approvedHeightMeters: 20,
        approvedUses: ["residential", "retail"],
      },
      lifecycle: lifecycleFixture(),
      ...overrides,
    };
  }
});

describe("urban-fabric-mutations", () => {
  test("split conserves area and retires the source parcel with lineage", () => {
    const graph = new CadastralGraph(graph40x20Fixture());
    const result = new CadastralMutationSystem(graph).splitParcel("p0", [
      { x: 20, y: 0 },
      { x: 20, y: 20 },
    ]);

    assert.equal(result.committed, true);
    assert.equal(result.resultingParcelIds.length, 2);
    const children = result.resultingParcelIds.map((id) =>
      graph.getParcel(id)!,
    );
    assert.equal(
      children.reduce((sum, parcel) => sum + parcel.areaM2, 0),
      800,
    );
    assert.equal(graph.getParcel("p0"), undefined);
    assert.deepEqual(result.retiredParcelIds, ["p0"]);
    assert.ok(
      children.every((parcel) => parcel.historicalParentIds.includes("p0")),
    );
    assert.ok(
      graph
        .snapshot()
        .lineage.some(
          (event) =>
            event.kind === "split" && event.sourceParcelIds.includes("p0"),
        ),
    );
  });

  test("invalid split is atomic and leaves the entire cadastral snapshot byte-for-byte equivalent", () => {
    const graph = new CadastralGraph(graph40x20Fixture());
    const before = graph.snapshot();
    const result = new CadastralMutationSystem(graph).splitParcel("p0", [
      { x: 0, y: 0 },
      { x: 0.01, y: 0.01 },
    ]);

    assert.equal(result.committed, false);
    assert.equal(result.resultingParcelIds.length, 0);
    assert.deepEqual(graph.snapshot(), before);
  });

  test("assembly removes the internal boundary and preserves external area and lineage", () => {
    const graph = new CadastralGraph(twoAdjacentParcelFixture());
    const result = new CadastralMutationSystem(graph).assembleParcels([
      "p1",
      "p0",
    ]);

    assert.equal(result.committed, true);
    assert.equal(result.resultingParcelIds.length, 1);
    const assembledId = result.resultingParcelIds[0]!;
    const assembled = graph.getParcel(assembledId)!;
    assert.equal(assembled.areaM2, 800);
    assert.deepEqual(result.retiredParcelIds, ["p0", "p1"]);
    assert.equal(graph.getParcel("p0"), undefined);
    assert.equal(graph.getParcel("p1"), undefined);
    assert.deepEqual(assembled.historicalParentIds, ["p0", "p1"]);
    assert.deepEqual(graph.adjacentParcelIds(assembledId), []);
    assert.ok(
      graph
        .snapshot()
        .lineage.some(
          (event) =>
            event.kind === "assembly" &&
            event.resultingParcelIds.includes(assembledId),
        ),
    );
  });

  test("assembly rejects non-adjacent parcels atomically", () => {
    const snapshot = twoAdjacentParcelFixture();
    const isolated: CadastralSnapshot = {
      ...snapshot,
      nodes: [
        ...snapshot.nodes,
        { id: "n6", point: { x: 60, y: 0 } },
        { id: "n7", point: { x: 80, y: 0 } },
        { id: "n8", point: { x: 80, y: 20 } },
        { id: "n9", point: { x: 60, y: 20 } },
      ],
      edges: [
        ...snapshot.edges,
        {
          id: "c0",
          fromNodeId: "n6",
          toNodeId: "n7",
          leftParcelId: "p2",
          kind: "street-frontage",
          roadRef: "south-2",
        },
        {
          id: "c1",
          fromNodeId: "n7",
          toNodeId: "n8",
          leftParcelId: "p2",
          kind: "property-boundary",
        },
        {
          id: "c2",
          fromNodeId: "n8",
          toNodeId: "n9",
          leftParcelId: "p2",
          kind: "property-boundary",
        },
        {
          id: "c3",
          fromNodeId: "n9",
          toNodeId: "n6",
          leftParcelId: "p2",
          kind: "property-boundary",
        },
      ],
      blocks: [
        snapshot.blocks[0]!,
        {
          id: "block-2",
          boundary: [
            { x: 60, y: 0 },
            { x: 80, y: 0 },
            { x: 80, y: 20 },
            { x: 60, y: 20 },
          ],
          parcelIds: ["p2"],
          roadEdgeIds: ["c0"],
        },
      ],
      parcels: [
        ...snapshot.parcels,
        {
          id: "p2",
          blockId: "block-2",
          boundaryEdgeIds: ["c0", "c1", "c2", "c3"],
          areaM2: 400,
          centroid: { x: 70, y: 10 },
          frontageEdgeIds: ["c0"],
          accessEdgeIds: ["c0"],
          zoningDistrictId: "R2",
          historicalParentIds: [],
        },
      ],
    };
    const graph = new CadastralGraph(isolated);
    const before = graph.snapshot();
    const result = new CadastralMutationSystem(graph).assembleParcels([
      "p0",
      "p2",
    ]);

    assert.equal(result.committed, false);
    assert.deepEqual(graph.snapshot(), before);
  });

  test("easement creation persists legal geometry without retiring the parcel", () => {
    const graph = new CadastralGraph(graph40x20Fixture());
    const mutation = new CadastralMutationSystem(graph);
    const result = mutation.createEasement(["p0"], "utility", [
      { x: 8, y: 0 },
      { x: 8, y: 20 },
    ]);

    assert.equal(result.committed, true);
    assert.deepEqual(result.retiredParcelIds, []);
    assert.equal(graph.getParcel("p0")?.areaM2, 800);
    const easement = graph.listEasements()[0]!;
    assert.equal(easement.kind, "utility");
    assert.deepEqual(easement.parcelIds, ["p0"]);
    assert.deepEqual(easement.geometry, [
      { x: 8, y: 0 },
      { x: 8, y: 20 },
    ]);
  });

  test("easement removal is deterministic and invalid easement geometry is atomic", () => {
    const graph = new CadastralGraph(graph40x20Fixture());
    const mutation = new CadastralMutationSystem(graph);
    assert.equal(
      mutation.createEasement(["p0"], "access", [
        { x: 2, y: 0 },
        { x: 2, y: 20 },
      ]).committed,
      true,
    );
    const easementId = graph.listEasements()[0]!.id;
    assert.equal(mutation.removeEasement(easementId).committed, true);
    assert.deepEqual(graph.listEasements(), []);

    const before = graph.snapshot();
    const invalid = mutation.createEasement(["p0"], "utility", [
      { x: 50, y: 0 },
      { x: 50, y: 20 },
    ]);
    assert.equal(invalid.committed, false);
    assert.deepEqual(graph.snapshot(), before);
  });

  test("right-of-way dedication retires the source, conserves residual area, and creates an access boundary", () => {
    const graph = new CadastralGraph(graph40x20Fixture());
    const result = new CadastralMutationSystem(graph).dedicateRightOfWay("p0", [
      { x: 0, y: 0 },
      { x: 40, y: 0 },
      { x: 40, y: 4 },
      { x: 0, y: 4 },
    ]);

    assert.equal(result.committed, true);
    assert.deepEqual(result.retiredParcelIds, ["p0"]);
    assert.equal(graph.getParcel("p0"), undefined);
    const residualId = result.resultingParcelIds[0]!;
    const residual = graph.getParcel(residualId)!;
    assert.equal(residual.areaM2, 640);
    assert.deepEqual(residual.historicalParentIds, ["p0"]);
    const rightOfWayEdges = residual.boundaryEdgeIds
      .map((edgeId) => graph.getEdge(edgeId)!)
      .filter((edge) => edge.kind === "right-of-way");
    assert.equal(rightOfWayEdges.length, 1);
    assert.ok(residual.accessEdgeIds.includes(rightOfWayEdges[0]!.id));
    assert.ok(
      graph
        .listLineage()
        .some(
          (event) =>
            event.kind === "right-of-way" &&
            event.sourceParcelIds.includes("p0") &&
            event.resultingParcelIds.includes(residualId),
        ),
    );
  });

  test("right-of-way dedication outside the parcel fails atomically", () => {
    const graph = new CadastralGraph(graph40x20Fixture());
    const before = graph.snapshot();
    const result = new CadastralMutationSystem(graph).dedicateRightOfWay("p0", [
      { x: 50, y: 0 },
      { x: 60, y: 0 },
      { x: 60, y: 4 },
      { x: 50, y: 4 },
    ]);

    assert.equal(result.committed, false);
    assert.deepEqual(graph.snapshot(), before);
  });

  function graph40x20Fixture(): CadastralSnapshot {
    return {
      nodes: [
        { id: "n0", point: { x: 0, y: 0 } },
        { id: "n1", point: { x: 40, y: 0 } },
        { id: "n2", point: { x: 40, y: 20 } },
        { id: "n3", point: { x: 0, y: 20 } },
      ],
      edges: [
        {
          id: "e0",
          fromNodeId: "n0",
          toNodeId: "n1",
          leftParcelId: "p0",
          kind: "street-frontage",
          roadRef: "south",
        },
        {
          id: "e1",
          fromNodeId: "n1",
          toNodeId: "n2",
          leftParcelId: "p0",
          kind: "property-boundary",
        },
        {
          id: "e2",
          fromNodeId: "n2",
          toNodeId: "n3",
          leftParcelId: "p0",
          kind: "property-boundary",
        },
        {
          id: "e3",
          fromNodeId: "n3",
          toNodeId: "n0",
          leftParcelId: "p0",
          kind: "property-boundary",
        },
      ],
      blocks: [
        {
          id: "block",
          boundary: [
            { x: 0, y: 0 },
            { x: 40, y: 0 },
            { x: 40, y: 20 },
            { x: 0, y: 20 },
          ],
          parcelIds: ["p0"],
          roadEdgeIds: ["e0"],
        },
      ],
      parcels: [
        {
          id: "p0",
          blockId: "block",
          boundaryEdgeIds: ["e0", "e1", "e2", "e3"],
          areaM2: 800,
          centroid: { x: 20, y: 10 },
          frontageEdgeIds: ["e0"],
          accessEdgeIds: ["e0"],
          zoningDistrictId: "R2",
          ownerId: "owner:a",
          historicalParentIds: [],
        },
      ],
      easements: [],
      lineage: [],
    };
  }

  function twoAdjacentParcelFixture(): CadastralSnapshot {
    return {
      nodes: [
        { id: "n0", point: { x: 0, y: 0 } },
        { id: "n1", point: { x: 20, y: 0 } },
        { id: "n2", point: { x: 40, y: 0 } },
        { id: "n3", point: { x: 40, y: 20 } },
        { id: "n4", point: { x: 20, y: 20 } },
        { id: "n5", point: { x: 0, y: 20 } },
      ],
      edges: [
        {
          id: "a0",
          fromNodeId: "n0",
          toNodeId: "n1",
          leftParcelId: "p0",
          kind: "street-frontage",
          roadRef: "south",
        },
        {
          id: "shared",
          fromNodeId: "n1",
          toNodeId: "n4",
          leftParcelId: "p0",
          rightParcelId: "p1",
          kind: "property-boundary",
        },
        {
          id: "a2",
          fromNodeId: "n4",
          toNodeId: "n5",
          leftParcelId: "p0",
          kind: "property-boundary",
        },
        {
          id: "a3",
          fromNodeId: "n5",
          toNodeId: "n0",
          leftParcelId: "p0",
          kind: "property-boundary",
        },
        {
          id: "b0",
          fromNodeId: "n1",
          toNodeId: "n2",
          leftParcelId: "p1",
          kind: "street-frontage",
          roadRef: "south",
        },
        {
          id: "b1",
          fromNodeId: "n2",
          toNodeId: "n3",
          leftParcelId: "p1",
          kind: "property-boundary",
        },
        {
          id: "b2",
          fromNodeId: "n3",
          toNodeId: "n4",
          leftParcelId: "p1",
          kind: "property-boundary",
        },
      ],
      blocks: [
        {
          id: "block",
          boundary: [
            { x: 0, y: 0 },
            { x: 40, y: 0 },
            { x: 40, y: 20 },
            { x: 0, y: 20 },
          ],
          parcelIds: ["p0", "p1"],
          roadEdgeIds: ["a0", "b0"],
        },
      ],
      parcels: [
        {
          id: "p0",
          blockId: "block",
          boundaryEdgeIds: ["a0", "shared", "a2", "a3"],
          areaM2: 400,
          centroid: { x: 10, y: 10 },
          frontageEdgeIds: ["a0"],
          accessEdgeIds: ["a0"],
          zoningDistrictId: "R2",
          ownerId: "owner:a",
          historicalParentIds: [],
        },
        {
          id: "p1",
          blockId: "block",
          boundaryEdgeIds: ["b0", "b1", "b2", "shared"],
          areaM2: 400,
          centroid: { x: 30, y: 10 },
          frontageEdgeIds: ["b0"],
          accessEdgeIds: ["b0"],
          zoningDistrictId: "R2",
          ownerId: "owner:a",
          historicalParentIds: [],
        },
      ],
      easements: [],
      lineage: [],
    };
  }
});

describe("urban-fabric-parcel-generation", () => {
  test("parcel generator converts road-fronting zoned land into cadastral parcels", () => {
    const terrain = flatTerrain();
    const roads = new RoadSystem(terrain);
    roads.restore(
      [
        { x: 0, y: 2, type: "local" },
        { x: 1, y: 2, type: "local" },
        { x: 2, y: 2, type: "local" },
        { x: 3, y: 2, type: "local" },
      ],
      1,
    );
    const zoning = new ZoningSystem(terrain, roads);
    zoning.paint(
      [
        { x: 1, y: 1 },
        { x: 2, y: 1 },
      ],
      "residential",
    );

    const snapshot = new ParcelGenerationSystem().rebuild(
      terrain,
      roads,
      zoning,
    );
    assert.equal(snapshot.blocks.length, 1);
    assert.equal(
      snapshot.parcels.length,
      1,
      "adjacent compatible frontage cells should form one parcel",
    );
    assert.equal(snapshot.parcels[0]!.areaM2, 800);
    assert.ok(snapshot.parcels[0]!.frontageEdgeIds.length > 0);
    assert.doesNotThrow(() => new CadastralGraph(snapshot));
  });

  test("parcel generation shares topology across adjacent parcel boundaries", () => {
    const terrain = flatTerrain();
    const roads = new RoadSystem(terrain);
    roads.restore(
      [
        { x: 1, y: 2, type: "local" },
        { x: 2, y: 2, type: "local" },
      ],
      1,
    );
    const zoning = new ZoningSystem(terrain, roads);
    zoning.paint([{ x: 1, y: 1 }], "residential");
    zoning.paint([{ x: 2, y: 1 }], "commercial");

    const graph = new CadastralGraph(
      new ParcelGenerationSystem().rebuild(terrain, roads, zoning),
    );
    assert.equal(graph.listParcels().length, 2);
    const [left, right] = graph.listParcels();
    assert.deepEqual(graph.adjacentParcelIds(left!.id), [right!.id]);
    assert.deepEqual(graph.adjacentParcelIds(right!.id), [left!.id]);
  });

  test("LotSystem compatibility lots preserve legacy identity while deriving from parcel state", () => {
    const terrain = flatTerrain();
    const roads = new RoadSystem(terrain);
    roads.restore([{ x: 1, y: 2, type: "local" }], 1);
    const zoning = new ZoningSystem(terrain, roads);
    zoning.paint([{ x: 1, y: 1 }], "residential");

    const graph = new CadastralGraph(
      new ParcelGenerationSystem().rebuild(terrain, roads, zoning),
    );
    const parcel = graph.listParcels()[0]!;
    assert.equal(
      parcel.id,
      "parcel:1,1",
      "cadastre keeps canonical parcel identity",
    );

    const lots = new LotSystem();
    lots.rebuildFromCadastre(graph, () => "residential");

    assert.deepEqual(lots.list(), [
      {
        id: "lot:1,1",
        x: 1,
        y: 1,
        zone: "residential",
        frontageRoadKey: "1,2",
      },
    ]);
  });

  test("unfrontaged parcels remain cadastral but do not leak into legacy lots", () => {
    const terrain = flatTerrain();
    const roads = new RoadSystem(terrain);
    const zoning = new ZoningSystem(terrain, roads);
    zoning.paint([{ x: 5, y: 1 }], "industrial");

    const graph = new CadastralGraph(
      new ParcelGenerationSystem().rebuild(terrain, roads, zoning),
    );
    assert.equal(graph.listParcels().length, 1);
    assert.equal(graph.listParcels()[0]!.frontageEdgeIds.length, 0);

    const lots = new LotSystem();
    lots.rebuildFromCadastre(graph, () => "industrial");
    assert.deepEqual(lots.list(), []);
  });
});

describe("urban-fabric-presentation", () => {
  function flatTerrain(width = 8, height = 8): TerrainGrid {
    const cells: TerrainCell[] = Array.from({ length: width * height }, () => ({
      elevation: 0.5,
      water: false,
      buildable: true,
      biome: "grass" as const,
    }));
    return new TerrainGrid(width, height, cells);
  }

  function coreFixture(): SimulationCore {
    const core = new SimulationCore({
      terrain: flatTerrain(),
      startingFunds: 150_000,
      seed: 17,
    });
    assert.equal(core.buildRoad([{ x: 3, y: 4 }], "local").ok, true);
    assert.equal(core.paintZone([{ x: 3, y: 3 }], "residential").painted, 1);
    const parcel = core.cadastre.listParcels()[0];
    assert.ok(parcel);
    core.zoning.assignParcel(parcel.id, "R2");
    return core;
  }

  function canvasStub(): HTMLCanvasElement {
    return {
      getContext: () => ({}) as CanvasRenderingContext2D,
      getBoundingClientRect: () => ({
        x: 0,
        y: 0,
        left: 0,
        top: 0,
        right: 800,
        bottom: 600,
        width: 800,
        height: 600,
        toJSON: () => ({}),
      }),
    } as unknown as HTMLCanvasElement;
  }

  function recordingContext(): Readonly<{
    ctx: CanvasRenderingContext2D;
    strokes: () => number;
    fills: () => number;
    labels: () => readonly string[];
  }> {
    let strokeCount = 0;
    let fillCount = 0;
    const text: string[] = [];
    const ctx = {
      save: () => undefined,
      restore: () => undefined,
      beginPath: () => undefined,
      closePath: () => undefined,
      moveTo: () => undefined,
      lineTo: () => undefined,
      arc: () => undefined,
      stroke: () => {
        strokeCount += 1;
      },
      fill: () => {
        fillCount += 1;
      },
      fillRect: () => {
        fillCount += 1;
      },
      strokeRect: () => {
        strokeCount += 1;
      },
      fillText: (value: string) => {
        text.push(value);
      },
      setLineDash: () => undefined,
      globalAlpha: 1,
      fillStyle: "",
      strokeStyle: "",
      lineWidth: 1,
      font: "",
      textAlign: "center",
      textBaseline: "middle",
    } as unknown as CanvasRenderingContext2D;
    return {
      ctx,
      strokes: () => strokeCount,
      fills: () => fillCount,
      labels: () => text,
    };
  }

  test("meter coordinates project consistently with legacy cell coordinates", () => {
    const core = coreFixture();
    const renderer = new WorldRenderer(canvasStub());
    const meters = renderer.worldMetersToCanvas({ x: 20, y: 40 }, core);
    const cells = renderer.worldToCanvas(1, 2, core);
    assert.deepEqual(meters, cells);
  });

  test("parcel inspector exposes zoning capacity condition and redevelopment drivers", () => {
    const core = coreFixture();
    const parcel = core.cadastre.listParcels()[0]!;
    const html = new ParcelInspector().render(parcel.id, core);

    for (const label of [
      "Area",
      "Frontage",
      "District",
      "Allowed FAR",
      "Effective FAR",
      "Height",
      "Coverage",
      "Condition",
      "Redevelopment pressure",
      "Lineage",
    ]) {
      assert.match(html, new RegExp(label, "i"));
    }
    assert.match(html, /R2/);
  });

  test("parcel inspector escapes dynamic ownership text", () => {
    const core = coreFixture();
    const parcel = core.cadastre.listParcels()[0]!;
    core.propertyMarket.restore({
      holdings: [
        {
          parcelId: parcel.id,
          ownerId: "<script>alert(1)</script>",
          reservationValue: 125_000,
        },
      ],
      transactions: [],
      nextTransactionId: 1,
    });

    const html = new ParcelInspector().render(parcel.id, core);
    assert.doesNotMatch(html, /<script>alert\(1\)<\/script>/);
    assert.match(html, /&lt;script&gt;alert\(1\)&lt;\/script&gt;/);
  });

  test("inspect tool resolves the canonical parcel beneath a legacy cell", () => {
    const core = coreFixture();
    const parcel = core.cadastre.listParcels()[0]!;
    const tools = new ToolController();

    assert.equal(tools.parcelIdAt(core, 3, 3), parcel.id);
    assert.equal(tools.parcelIdAt(core, 0, 0), null);
  });

  test("inspector routes a clicked parcel to canonical parcel details", () => {
    const core = coreFixture();
    const parcel = core.cadastre.listParcels()[0]!;

    const html = inspectParcelAt(core, 3, 3);
    assert.ok(html);
    assert.match(
      html,
      new RegExp(parcel.id.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")),
    );
    assert.match(html, /R2/);
    assert.equal(inspectParcelAt(core, 0, 0), null);
  });

  test("cadastral overlay exposes deterministic parcel boundaries and frontage", () => {
    const core = coreFixture();
    const parcel = core.cadastre.listParcels()[0]!;
    const snapshot = mapCadastralOverlay(core);
    const presented = snapshot.parcels.find(
      (item) => item.parcelId === parcel.id,
    );

    assert.ok(presented);
    assert.deepEqual(
      presented.boundary,
      core.cadastre.parcelPolygon(parcel.id),
    );
    assert.equal(presented.frontage.length, parcel.frontageEdgeIds.length);
    assert.equal(snapshot.parcels[0]?.parcelId, parcel.id);
  });

  test("zoning envelope overlay exposes legal footprint and dimensional capacity", () => {
    const core = coreFixture();
    const parcel = core.cadastre.listParcels()[0]!;
    const snapshot = mapZoningEnvelope(core, parcel.id);

    assert.equal(snapshot.parcelId, parcel.id);
    assert.equal(snapshot.districtId, "R2");
    assert.deepEqual(
      snapshot.parcelBoundary,
      core.cadastre.parcelPolygon(parcel.id),
    );
    assert.ok(snapshot.buildableFootprint.length > 0);
    assert.ok(snapshot.maxHeightMeters > 0);
    assert.ok(snapshot.effectiveFAR > 0);
  });

  test("urban fabric overlay pass draws canonical cadastre and selected zoning envelope", () => {
    const core = coreFixture();
    const parcel = core.cadastre.listParcels()[0]!;
    const pass = new OverlayRenderPass();
    const camera = new IsometricCamera();

    const cadastre = recordingContext();
    pass.draw(
      cadastre.ctx,
      core,
      camera,
      "none",
      "none",
      "none",
      "none",
      "cadastre",
      parcel.id,
    );
    assert.ok(
      cadastre.strokes() > 0,
      "cadastre mode should stroke canonical parcel/frontage geometry",
    );

    const zoning = recordingContext();
    pass.draw(
      zoning.ctx,
      core,
      camera,
      "none",
      "none",
      "none",
      "none",
      "zoning-envelope",
      parcel.id,
    );
    assert.ok(
      zoning.strokes() > 0,
      "zoning envelope should stroke parcel and legal footprint",
    );
    assert.ok(
      zoning.fills() > 0,
      "zoning envelope should fill setback/buildable areas",
    );
    assert.ok(
      zoning.labels().some((label) => /m$/.test(label)),
      "zoning envelope should label legal height",
    );
  });
});

describe("urban-fabric-redevelopment", () => {
  test("assembly is offered only when geometry uplift beats acquisition friction", () => {
    const graph = new CadastralGraph(threeParcelFixture());
    const market = new PropertyMarketSystem([
      { parcelId: "p0", ownerId: "owner:a", reservationValue: 100 },
      { parcelId: "p1", ownerId: "owner:b", reservationValue: 105 },
      { parcelId: "p2", ownerId: "owner:c", reservationValue: 180 },
    ]);
    const resolver: SiteAssemblyEnvelopeResolver = (parcelIds) => {
      const key = [...parcelIds].sort().join("+");
      const values: Record<string, number> = {
        p0: 100,
        p1: 100,
        p2: 100,
        "p0+p1": 270,
        "p0+p1+p2": 390,
      };
      return {
        bestFeasibleHbuValue: values[key] ?? 0,
        expectedReturn: key === "p0+p1" ? 0.18 : 0.11,
        developerHurdleRate: 0.12,
        incrementalDemolitionCost: key === "p0+p1" ? 10 : 20,
      };
    };

    const candidates = new SiteAssemblySystem().candidates(
      "p0",
      graph,
      market,
      resolver,
    );

    assert.equal(candidates.length, 1);
    assert.deepEqual(candidates[0]!.parcelIds, ["p0", "p1"]);
    assert.ok(
      candidates.every(
        (candidate) =>
          candidate.incrementalDevelopmentValue >
          candidate.incrementalAssemblyCost,
      ),
    );
    assert.ok(
      candidates.every(
        (candidate) =>
          candidate.expectedReturn >= candidate.developerHurdleRate,
      ),
    );
  });

  test("site assembly candidate enumeration is deterministic and never exceeds four parcels", () => {
    const graph = new CadastralGraph(threeParcelFixture());
    const market = new PropertyMarketSystem([
      { parcelId: "p0", ownerId: "owner:a", reservationValue: 100 },
      { parcelId: "p1", ownerId: "owner:b", reservationValue: 100 },
      { parcelId: "p2", ownerId: "owner:c", reservationValue: 100 },
    ]);
    const resolver: SiteAssemblyEnvelopeResolver = (parcelIds) => ({
      bestFeasibleHbuValue:
        parcelIds.length === 1 ? 100 : parcelIds.length * 100 + 100,
      expectedReturn: 0.2,
      developerHurdleRate: 0.1,
      incrementalDemolitionCost: 0,
    });

    const system = new SiteAssemblySystem();
    const first = system.candidates("p0", graph, market, resolver);
    const second = system.candidates("p0", graph, market, resolver);
    assert.deepEqual(first, second);
    assert.ok(
      first.every(
        (candidate) =>
          candidate.parcelIds.length >= 2 && candidate.parcelIds.length <= 4,
      ),
    );
    assert.ok(first.every((candidate) => candidate.parcelIds[0] === "p0"));
  });

  test("redevelopment cannot enter demolition while households remain unresolved", () => {
    const execution = redevelopmentFixture({
      state: "relocating",
      displacedHouseholdIds: ["hh1", "hh2"],
    });
    const system = new RedevelopmentExecutionSystem();

    const next = system.tick(execution, { relocatedHouseholdIds: ["hh1"] });

    assert.equal(next.state, "relocating");
    assert.deepEqual(execution.displacedHouseholdIds, ["hh1", "hh2"]);
  });

  test("redevelopment advances to demolition after displacement clears", () => {
    const execution = redevelopmentFixture({
      state: "relocating",
      displacedHouseholdIds: ["hh1"],
    });
    const system = new RedevelopmentExecutionSystem();

    const next = system.tick(execution, { relocatedHouseholdIds: ["hh1"] });

    assert.equal(next.state, "demolition");
  });

  test("redevelopment progresses through explicit acquisition demolition construction and lease-up gates", () => {
    const system = new RedevelopmentExecutionSystem();
    const underContract = redevelopmentFixture({
      state: "under-contract",
      displacedHouseholdIds: [],
    });
    const acquired = system.tick(underContract, {
      relocatedHouseholdIds: [],
      acquisitionCompleted: true,
    });
    assert.equal(acquired.state, "acquired");
    const demolition = system.tick(acquired, { relocatedHouseholdIds: [] });
    assert.equal(demolition.state, "demolition");
    const construction = system.tick(demolition, {
      relocatedHouseholdIds: [],
      demolitionCompleted: true,
    });
    assert.equal(construction.state, "construction");
    const leaseUp = system.tick(construction, {
      relocatedHouseholdIds: [],
      constructionCompleted: true,
    });
    assert.equal(leaseUp.state, "lease-up");
    const stabilized = system.tick(leaseUp, {
      relocatedHouseholdIds: [],
      leaseUpCompleted: true,
    });
    assert.equal(stabilized.state, "stabilized");
  });

  test("integrated redevelopment actions cannot demolish before canonical displacement clears", () => {
    const calls: string[] = [];
    let unresolved = ["displacement:building:p0:lower:renter"];
    const actions: RedevelopmentExecutionActions = {
      hasDeveloperCommitment: (buildingId) => {
        calls.push(`commitment:${buildingId}`);
        return true;
      },
      acquireParcels: (parcelIds) => {
        calls.push(`acquire:${parcelIds.join("+")}`);
        return true;
      },
      displaceBuildings: (buildingIds) => {
        calls.push(`displace:${buildingIds.join("+")}`);
        return [...unresolved];
      },
      unresolvedDisplacementIds: () => [...unresolved],
      demolishBuildings: (buildingIds) => {
        calls.push(`demolish:${buildingIds.join("+")}`);
        return true;
      },
      assembleParcels: (parcelIds) => {
        calls.push(`assemble:${parcelIds.join("+")}`);
        return ["parcel:assembled"];
      },
      advanceConstruction: (parcelIds) => {
        calls.push(`construction:${parcelIds.join("+")}`);
        return true;
      },
      advanceLeaseUp: (parcelIds) => {
        calls.push(`lease-up:${parcelIds.join("+")}`);
        return true;
      },
      releaseDeveloperCommitments: (buildingIds) => {
        calls.push(`release:${buildingIds.join("+")}`);
      },
    };

    const system = new RedevelopmentExecutionSystem();
    let execution = redevelopmentFixture({ parcelIds: ["p0", "p1"] });
    execution = system.advance(execution, actions);
    assert.equal(execution.state, "acquired");
    execution = system.advance(execution, actions);
    assert.equal(execution.state, "relocating");
    execution = system.advance(execution, actions);
    assert.equal(execution.state, "relocating");
    assert.equal(
      calls.some((call) => call.startsWith("demolish:")),
      false,
    );

    unresolved = [];
    execution = system.advance(execution, actions);
    assert.equal(execution.state, "demolition");
    execution = system.advance(execution, actions);
    assert.equal(execution.state, "construction");
    assert.deepEqual(execution.parcelIds, ["parcel:assembled"]);
    execution = system.advance(execution, actions);
    assert.equal(execution.state, "lease-up");
    execution = system.advance(execution, actions);
    assert.equal(execution.state, "stabilized");
    assert.deepEqual(calls, [
      "commitment:building:p0",
      "acquire:p0+p1",
      "displace:building:p0",
      "demolish:building:p0",
      "assemble:p0+p1",
      "construction:parcel:assembled",
      "lease-up:parcel:assembled",
      "release:building:p0",
    ]);
  });

  test("developer market exposes active commitment as an isolated read model", () => {
    const developerSeed = {
      id: "dev",
      availableCapital: 90,
      hurdleRate: 0.1,
      maxLeverage: 0.5,
      financingSpread: 0.02,
      riskTolerance: 0.8,
      maxConcurrentProjects: 2,
      minimumProjectCost: 0,
      preferences: { residential: 0, commercial: 0, industrial: 0 },
    } as const;
    const market = new DeveloperMarketSystem({ developers: [developerSeed] });
    market.restoreState({
      developers: [
        { ...developerSeed, availableCapital: 90, committedCapital: 10 },
      ],
      commitments: [
        {
          awardId: "award:p0",
          buildingId: "building:p0",
          lotId: "p0",
          definitionId: "residential_cottage",
          developerId: "dev",
          equity: 10,
          awardTick: 0,
          completionTick: 10,
          releaseTick: 20,
          expectedReturn: 0.12,
        },
      ],
    });

    const commitment = market.commitmentForBuilding("building:p0");
    assert.equal(commitment?.awardId, "award:p0");
    assert.notEqual(commitment, market.listCommitments()[0]);
    assert.equal(market.commitmentForBuilding("building:missing"), undefined);
  });

  test("housing relocation derives unresolved displacement ids from canonical cohort state", () => {
    const housing = new HousingRelocationSystem();
    housing.restoreState({
      allocations: [],
      unplaced: [
        {
          band: "lower",
          tenurePreference: "renter",
          residents: 3,
          displaced: true,
          displacedFromBuildingId: "building:p0",
        },
      ],
      totals: {
        movedResidents: 0,
        displacedResidents: 3,
        rehousedDisplacedResidents: 0,
        failedSearchResidents: 0,
      },
    });

    assert.deepEqual(housing.unresolvedDisplacementIds("building:p0"), [
      "displacement:building:p0:lower:renter",
    ]);
    assert.deepEqual(housing.unresolvedDisplacementIds("building:other"), []);
  });

  function redevelopmentFixture(
    overrides: Partial<RedevelopmentProjectExecution> = {},
  ): RedevelopmentProjectExecution {
    return {
      id: "redevelopment:p0",
      parcelIds: ["p0"],
      buildingIds: ["building:p0"],
      state: "under-contract",
      displacedHouseholdIds: [],
      ...overrides,
    };
  }

  function threeParcelFixture(): CadastralSnapshot {
    return {
      nodes: [
        { id: "n0", point: { x: 0, y: 0 } },
        { id: "n1", point: { x: 20, y: 0 } },
        { id: "n2", point: { x: 40, y: 0 } },
        { id: "n3", point: { x: 60, y: 0 } },
        { id: "n4", point: { x: 60, y: 20 } },
        { id: "n5", point: { x: 40, y: 20 } },
        { id: "n6", point: { x: 20, y: 20 } },
        { id: "n7", point: { x: 0, y: 20 } },
      ],
      edges: [
        {
          id: "a0",
          fromNodeId: "n0",
          toNodeId: "n1",
          leftParcelId: "p0",
          kind: "street-frontage",
          roadRef: "south",
        },
        {
          id: "s01",
          fromNodeId: "n1",
          toNodeId: "n6",
          leftParcelId: "p0",
          rightParcelId: "p1",
          kind: "property-boundary",
        },
        {
          id: "a2",
          fromNodeId: "n6",
          toNodeId: "n7",
          leftParcelId: "p0",
          kind: "property-boundary",
        },
        {
          id: "a3",
          fromNodeId: "n7",
          toNodeId: "n0",
          leftParcelId: "p0",
          kind: "property-boundary",
        },
        {
          id: "b0",
          fromNodeId: "n1",
          toNodeId: "n2",
          leftParcelId: "p1",
          kind: "street-frontage",
          roadRef: "south",
        },
        {
          id: "s12",
          fromNodeId: "n2",
          toNodeId: "n5",
          leftParcelId: "p1",
          rightParcelId: "p2",
          kind: "property-boundary",
        },
        {
          id: "b2",
          fromNodeId: "n5",
          toNodeId: "n6",
          leftParcelId: "p1",
          kind: "property-boundary",
        },
        {
          id: "c0",
          fromNodeId: "n2",
          toNodeId: "n3",
          leftParcelId: "p2",
          kind: "street-frontage",
          roadRef: "south",
        },
        {
          id: "c1",
          fromNodeId: "n3",
          toNodeId: "n4",
          leftParcelId: "p2",
          kind: "property-boundary",
        },
        {
          id: "c2",
          fromNodeId: "n4",
          toNodeId: "n5",
          leftParcelId: "p2",
          kind: "property-boundary",
        },
      ],
      blocks: [
        {
          id: "block",
          boundary: [
            { x: 0, y: 0 },
            { x: 60, y: 0 },
            { x: 60, y: 20 },
            { x: 0, y: 20 },
          ],
          parcelIds: ["p0", "p1", "p2"],
          roadEdgeIds: ["a0", "b0", "c0"],
        },
      ],
      parcels: [
        {
          id: "p0",
          blockId: "block",
          boundaryEdgeIds: ["a0", "s01", "a2", "a3"],
          areaM2: 400,
          centroid: { x: 10, y: 10 },
          frontageEdgeIds: ["a0"],
          accessEdgeIds: ["a0"],
          zoningDistrictId: "R2",
          ownerId: "owner:a",
          historicalParentIds: [],
        },
        {
          id: "p1",
          blockId: "block",
          boundaryEdgeIds: ["b0", "s12", "b2", "s01"],
          areaM2: 400,
          centroid: { x: 30, y: 10 },
          frontageEdgeIds: ["b0"],
          accessEdgeIds: ["b0"],
          zoningDistrictId: "R2",
          ownerId: "owner:b",
          historicalParentIds: [],
        },
        {
          id: "p2",
          blockId: "block",
          boundaryEdgeIds: ["c0", "c1", "c2", "s12"],
          areaM2: 400,
          centroid: { x: 50, y: 10 },
          frontageEdgeIds: ["c0"],
          accessEdgeIds: ["c0"],
          zoningDistrictId: "R2",
          ownerId: "owner:c",
          historicalParentIds: [],
        },
      ],
      easements: [],
      lineage: [],
    };
  }
});

describe("urban-fabric-redevelopment-pressure-v2", () => {
  test("unused FAR deterioration demand and profitability create explainable physical redevelopment pressure", () => {
    const system = new RedevelopmentPressureSystem();
    const low = system.evaluatePhysical(
      physicalInput({
        unusedEffectiveFARRatio: 0.05,
        landImprovementRatio: 0.25,
        buildingCondition: 92,
        demandScore: 0.2,
        accessibilityChange: 0,
        rezoned: false,
        assemblyOpportunity: 0,
        profitabilityScore: 0.15,
      }),
    );
    const high = system.evaluatePhysical(
      physicalInput({
        unusedEffectiveFARRatio: 0.85,
        landImprovementRatio: 2.5,
        buildingCondition: 28,
        demandScore: 0.9,
        accessibilityChange: 0.35,
        rezoned: true,
        assemblyOpportunity: 0.7,
        profitabilityScore: 0.95,
      }),
    );

    assert.ok(high.pressure > low.pressure);
    assert.ok(high.pressure >= 0 && high.pressure <= 1);
    assert.ok(high.positivePressure > high.penaltyPressure);
    assert.ok(high.reasons.includes("unused-far"));
    assert.ok(high.reasons.includes("deterioration"));
    assert.ok(high.reasons.includes("redevelopment-profitability"));
  });

  test("relocation demolition and preservation friction reduce otherwise identical pressure", () => {
    const system = new RedevelopmentPressureSystem();
    const base = system.evaluatePhysical(physicalInput());
    const constrained = system.evaluatePhysical(
      physicalInput({
        relocationCostRatio: 0.75,
        demolitionCostRatio: 0.65,
        preservationRestriction: 0.9,
      }),
    );

    assert.ok(constrained.pressure < base.pressure);
    assert.ok(constrained.penaltyPressure > base.penaltyPressure);
    assert.ok(constrained.reasons.includes("relocation-friction"));
    assert.ok(constrained.reasons.includes("preservation-restriction"));
  });

  test("physical pressure diagnostics are deterministic and do not mutate legacy snapshot state", () => {
    const system = new RedevelopmentPressureSystem();
    const before = system.snapshot();
    const first = system.evaluatePhysical(physicalInput());
    const second = system.evaluatePhysical(physicalInput());

    assert.deepEqual(second, first);
    assert.deepEqual(system.snapshot(), before);
    assert.equal(
      first.pressure,
      Math.max(0, Math.min(1, first.positivePressure - first.penaltyPressure)),
    );
  });

  function physicalInput(
    overrides: Partial<PhysicalRedevelopmentPressureInput> = {},
  ): PhysicalRedevelopmentPressureInput {
    return {
      parcelId: "parcel:p1",
      unusedEffectiveFARRatio: 0.65,
      landImprovementRatio: 1.8,
      buildingCondition: 45,
      demandScore: 0.75,
      accessibilityChange: 0.2,
      rezoned: true,
      assemblyOpportunity: 0.45,
      profitabilityScore: 0.8,
      relocationCostRatio: 0.1,
      demolitionCostRatio: 0.12,
      preservationRestriction: 0,
      ...overrides,
    };
  }
});

describe("urban-fabric-renovation", () => {
  const renovation = new RenovationSystem();
  const typology = getBuildingTypology("main_street_mixed_use");

  test("major renovation improves condition and lowers effective age when return clears hurdle", () => {
    const building = buildingFixture({
      lifecycle: lifecycleFixture({
        condition: 42,
        structuralCondition: 55,
        systemsCondition: 38,
        exteriorCondition: 35,
        effectiveAge: 35,
      }),
    });
    const proposal = renovation.propose(
      building,
      typology,
      marketFixture(),
      "major",
    );

    assert.equal(proposal.scope, "major");
    assert.equal(proposal.feasible, true);
    assert.ok(proposal.projectedCondition >= 75);
    assert.ok(proposal.projectedEffectiveAge < 35);
    assert.ok(proposal.cost > 0);
    assert.ok(proposal.expectedReturn >= marketFixture().hurdleRate);
    assert.equal(proposal.requiresVacancy, true);
  });

  test("adaptive reuse rejects a destination use prohibited by zoning", () => {
    const result = renovation.evaluateAdaptiveReuse(
      buildingFixture(),
      "residential",
      envelopeFixture({ permittedUses: ["office"] }),
      marketFixture(),
    );

    assert.equal(result.feasible, false);
    assert.ok(result.rejectionReasons.includes("destination-use-prohibited"));
  });

  test("major renovation requires relocation completion and finishes deterministically", () => {
    const building = buildingFixture({
      lifecycle: lifecycleFixture({
        condition: 48,
        effectiveAge: 30,
        maintenanceBacklog: 50_000,
      }),
    });
    const proposal = renovation.propose(
      building,
      typology,
      marketFixture(),
      "major",
    );

    assert.throws(
      () => renovation.start(building, proposal, 100, false),
      /relocation/i,
    );

    const started = renovation.start(building, proposal, 100, true);
    assert.equal(started.status, "renovation");
    assert.equal(started.project?.phase, "fit-out");
    assert.equal(started.project?.completionTick, 155);
    assert.equal(started.lifecycle.condition, building.lifecycle.condition);

    const completed = renovation.tick(started, 155);
    assert.equal(completed.status, "occupied");
    assert.equal(completed.project?.phase, "none");
    assert.ok(completed.lifecycle.condition >= proposal.projectedCondition);
    assert.ok(
      completed.lifecycle.effectiveAge <= proposal.projectedEffectiveAge,
    );
    assert.equal(completed.lifecycle.maintenanceBacklog, 0);
    assert.equal(completed.lifecycle.lastMajorRenovationTick, 155);
  });

  function marketFixture(
    overrides: Partial<RenovationMarketContext> = {},
  ): RenovationMarketContext {
    return {
      currentPropertyValue: 2_000_000,
      projectedPropertyValue: 5_500_000,
      hurdleRate: 0.12,
      financingRate: 0.06,
      ...overrides,
    };
  }

  function envelopeFixture(
    overrides: Partial<ParcelDevelopmentEnvelope> = {},
  ): ParcelDevelopmentEnvelope {
    return {
      parcelId: "parcel:renovation:1",
      districtId: "MU4",
      buildableFootprint: [
        { x: 0, y: 0 },
        { x: 20, y: 0 },
        { x: 20, y: 20 },
        { x: 0, y: 20 },
      ],
      parcelAreaM2: 1_000,
      frontageMeters: 20,
      maxFootprintAreaM2: 600,
      maxGrossFloorAreaM2: 4_000,
      maxHeightMeters: 30,
      maxStories: 8,
      allowedFAR: 4,
      effectiveFAR: 4,
      effectiveCoverageRatio: 0.6,
      permittedUses: ["residential", "retail", "office"],
      limitingConstraints: [],
      ...overrides,
    };
  }

  function buildingFixture(overrides: Partial<BuildingV2> = {}): BuildingV2 {
    return {
      id: "building:renovation:1",
      parcelIds: ["parcel:renovation:1"],
      typologyId: typology.id,
      footprint: [
        { x: 0, y: 0 },
        { x: 20, y: 0 },
        { x: 20, y: 20 },
        { x: 0, y: 20 },
      ],
      grossFloorAreaM2: 4_000,
      usableFloorAreaM2: 3_200,
      heightMeters: 16,
      stories: 5,
      realizedFAR: 4,
      coverageRatio: 0.4,
      floors: [],
      status: "occupied",
      yearBuilt: 0,
      projectCost: 2_500_000,
      entitlement: {
        approvalTick: 0,
        zoningDistrictId: "MU4",
        approvedFAR: 4,
        approvedHeightMeters: 20,
        approvedUses: ["residential", "retail"],
      },
      lifecycle: lifecycleFixture(),
      ...overrides,
    };
  }
  test("renovation cost uses the typology replacement-cost basis shared with the development pro forma", () => {
    const building = buildingFixture({
      lifecycle: lifecycleFixture({ condition: 40, effectiveAge: 30 }),
    });
    for (const scope of ["light", "major", "gut"] as const) {
      const proposal = renovation.propose(
        building,
        typology,
        marketFixture(),
        scope,
      );
      const expected =
        building.grossFloorAreaM2 *
        typology.costPerM2 *
        RENOVATION_SCOPES[scope].replacementCostShare;
      assert.ok(
        Math.abs(proposal.cost - expected) < 1e-6,
        `${scope} cost must follow the replacement-cost share`,
      );
    }
    assert.ok(
      RENOVATION_SCOPES.light.replacementCostShare <
        RENOVATION_SCOPES.major.replacementCostShare,
    );
    assert.ok(
      RENOVATION_SCOPES.major.replacementCostShare <
        RENOVATION_SCOPES.gut.replacementCostShare,
    );
  });
});

describe("urban-fabric-zoning", () => {
  function terrainFixture(): TerrainGrid {
    const cells: TerrainCell[] = Array.from({ length: 16 }, () => ({
      elevation: 0.5,
      water: false,
      buildable: true,
      biome: "grass" as const,
    }));
    return new TerrainGrid(4, 4, cells);
  }

  test("base catalog contains deterministic dimensional districts", () => {
    assert.equal(ZONING_DISTRICTS.MU8.maxFAR, 8);
    assert.equal(ZONING_DISTRICTS.MU8.maxHeightMeters, 90);
    assert.ok(ZONING_DISTRICTS.MU8.permittedUses.includes("residential"));
    assert.ok(ZONING_DISTRICTS.MU8.permittedUses.includes("retail"));
    assert.equal(districtForLegacyZone("residential").id, "R2");
    assert.equal(districtForLegacyZone("commercial").id, "C6");
    assert.equal(districtForLegacyZone("industrial").id, "IND");
  });

  test("district catalog exposes exact initial dimensional controls", () => {
    assert.deepEqual(Object.keys(ZONING_DISTRICTS), [
      "R2",
      "R5",
      "MU4",
      "MU8",
      "C6",
      "IND",
    ]);
    assert.deepEqual(
      {
        far: ZONING_DISTRICTS.R2.maxFAR,
        height: ZONING_DISTRICTS.R2.maxHeightMeters,
        stories: ZONING_DISTRICTS.R2.maxStories,
        coverage: ZONING_DISTRICTS.R2.maxCoverageRatio,
        front: ZONING_DISTRICTS.R2.frontSetbackMeters,
        rear: ZONING_DISTRICTS.R2.rearSetbackMeters,
        side: ZONING_DISTRICTS.R2.sideSetbackMeters,
        area: ZONING_DISTRICTS.R2.minParcelAreaM2,
        frontage: ZONING_DISTRICTS.R2.minFrontageMeters,
      },
      {
        far: 1.5,
        height: 12,
        stories: 2,
        coverage: 0.55,
        front: 4,
        rear: 5,
        side: 2,
        area: 250,
        frontage: 8,
      },
    );
    assert.equal(getZoningDistrict("missing"), undefined);
  });

  test("parcel zoning assignment is independent of legacy cell paint", () => {
    const terrain = terrainFixture();
    const roads = new RoadSystem(terrain);
    const zoning = new ZoningSystem(terrain, roads);
    zoning.paint([{ x: 1, y: 1 }], "residential");
    zoning.assignParcel("parcel:1", "MU4");

    assert.equal(zoning.get(1, 1), "residential");
    assert.equal(zoning.getParcelDistrictId("parcel:1"), "MU4");
    assert.deepEqual(zoning.listParcelAssignments(), [
      { parcelId: "parcel:1", districtId: "MU4", overlayIds: [] },
    ]);
  });

  test("parcel zoning assignment validates districts and normalizes overlays", () => {
    const terrain = terrainFixture();
    const zoning = new ZoningSystem(terrain, new RoadSystem(terrain));
    assert.throws(
      () => zoning.assignParcel("parcel:1", "NOPE"),
      /unknown zoning district/,
    );
    zoning.assignParcel("parcel:1", "R5", [
      "historic:b",
      "historic:a",
      "historic:b",
    ]);
    assert.deepEqual(zoning.getParcelAssignment("parcel:1"), {
      parcelId: "parcel:1",
      districtId: "R5",
      overlayIds: ["historic:a", "historic:b"],
    });
  });
});
