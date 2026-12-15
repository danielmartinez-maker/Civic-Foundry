import assert from "node:assert/strict";
import { BUILDING_DEFINITIONS } from "../../src/data/buildings.ts";
import type { RoadType } from "../../src/data/roads.ts";
import { SimulationCore } from "../../src/simulation/core/SimulationCore.ts";
import {
  TerrainGrid,
  type TerrainCell,
} from "../../src/world/terrain/TerrainGrid.ts";
import type { Building } from "../../src/simulation/buildings/BuildingSystem.ts";
import type { ZoneType } from "../../src/simulation/core/types.ts";

export type OccupiedParcelSite = Readonly<{
  x: number;
  y: number;
  zone: ZoneType;
}>;

export function fixtureBuildingId(x: number, y: number): string {
  return `building:lot:${x},${y}`;
}

export function seedOccupiedParcelSites(
  core: SimulationCore,
  sites: readonly OccupiedParcelSite[],
  population: number,
): void {
  if (!Number.isInteger(population) || population < 0)
    throw new Error("fixture population must be a non-negative integer");
  const lotIds = new Set(core.lots.list().map((lot) => lot.id));
  const buildings: Building[] = sites.map((site) => {
    const lotId = `lot:${site.x},${site.y}`;
    if (!lotIds.has(lotId))
      throw new Error(`fixture site is not a legacy frontage lot: ${lotId}`);
    return {
      id: fixtureBuildingId(site.x, site.y),
      lotId,
      x: site.x,
      y: site.y,
      zone: site.zone,
      definitionId: BUILDING_DEFINITIONS[site.zone].id,
      status: "occupied",
      constructionStartedTick: 0,
      completionTick: 0,
    };
  });

  core.buildings.restore(buildings);
  core.rebuildCadastreFromLegacyState();

  const canonicalBuildings = core.buildings.listV2();
  if (canonicalBuildings.length !== buildings.length) {
    throw new Error(
      `fixture expected ${buildings.length} canonical buildings, received ${canonicalBuildings.length}`,
    );
  }
  const claimedParcelIds = new Set(
    canonicalBuildings.flatMap((building) => building.parcelIds),
  );
  if (claimedParcelIds.size !== sites.length) {
    throw new Error(
      `fixture expected ${sites.length} independently claimed parcels, received ${claimedParcelIds.size}`,
    );
  }

  core.population.restore(population);
  core.restoreHousingState();
}

/** Eleven-parcel, road-type-parameterised city shared by the traffic, determinism and tick-budget tests. */
function flatTerrain(width = 40, height = 24): TerrainGrid {
  const cells: TerrainCell[] = Array.from({ length: width * height }, () => ({
    elevation: 0.5,
    water: false,
    buildable: true,
    biome: "grass" as const,
  }));
  return new TerrainGrid(width, height, cells);
}

export function buildComparisonCity(
  roadType: RoadType,
  seed = 123,
): SimulationCore {
  const core = new SimulationCore({
    terrain: flatTerrain(),
    startingFunds: 1_000_000,
    seed,
  });
  assert.equal(
    core.buildRoad(
      Array.from({ length: 40 }, (_, x) => ({ x, y: 12 })),
      roadType,
    ).ok,
    true,
  );
  for (const x of [3, 5, 7, 9, 11])
    core.paintZone([{ x, y: 11 }], "residential");
  for (const x of [24, 26, 28]) core.paintZone([{ x, y: 11 }], "commercial");
  for (const x of [29, 31, 33]) core.paintZone([{ x, y: 11 }], "industrial");
  for (const [x, y] of [
    [5, 13],
    [8, 13],
    [11, 13],
  ] as const)
    assert.equal(core.placeUtility("power", x, y).ok, true);
  for (const [x, y] of [
    [14, 13],
    [17, 13],
    [20, 13],
  ] as const)
    assert.equal(core.placeUtility("water", x, y).ok, true);
  for (const [x, y] of [
    [23, 13],
    [26, 13],
    [29, 13],
  ] as const)
    assert.equal(core.placeUtility("landfill", x, y).ok, true);
  core.taxes.setRate("residential", 0.12);
  core.taxes.setRate("commercial", 0.12);
  core.taxes.setRate("industrial", 0.12);
  assert.equal(
    core.cadastre.listParcels().length,
    11,
    "comparison fixture must represent eleven independent canonical development sites",
  );
  seedOccupiedParcelSites(
    core,
    [
      { x: 3, y: 11, zone: "residential" },
      { x: 5, y: 11, zone: "residential" },
      { x: 7, y: 11, zone: "residential" },
      { x: 9, y: 11, zone: "residential" },
      { x: 11, y: 11, zone: "residential" },
      { x: 24, y: 11, zone: "commercial" },
      { x: 26, y: 11, zone: "commercial" },
      { x: 28, y: 11, zone: "commercial" },
      { x: 29, y: 11, zone: "industrial" },
      { x: 31, y: 11, zone: "industrial" },
      { x: 33, y: 11, zone: "industrial" },
    ],
    40,
  );
  assert.equal(
    core.buildings.occupied().length,
    11,
    "transport comparison must start from identical occupied parcel-backed buildings",
  );
  return core;
}
