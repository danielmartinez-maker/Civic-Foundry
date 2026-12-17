import test from 'node:test';
import assert from 'node:assert/strict';
import { hydrateCore, serializeCore } from '../src/save/save.ts';
import { SimulationCore } from '../src/simulation/core/SimulationCore.ts';
import { TerrainGrid, type TerrainCell } from '../src/world/terrain/TerrainGrid.ts';
import { pointInPolygon, type WorldPoint } from '../src/world/cadastre/Geometry.ts';

function flatTerrain(width = 10, height = 8): TerrainGrid {
  const cells: TerrainCell[] = Array.from({ length: width * height }, () => ({
    elevation: 0.5,
    water: false,
    buildable: true,
    biome: 'grass' as const,
  }));
  return new TerrainGrid(width, height, cells);
}

function splitLine(core: SimulationCore, parcelId: string): readonly WorldPoint[] {
  const polygon = core.cadastre.parcelPolygon(parcelId);
  const xs = polygon.map((point) => point.x);
  const ys = polygon.map((point) => point.y);
  const x = (Math.min(...xs) + Math.max(...xs)) / 2;
  return Object.freeze([
    Object.freeze({ x, y: Math.min(...ys) }),
    Object.freeze({ x, y: Math.max(...ys) }),
  ]);
}

function easementLine(core: SimulationCore, parcelId: string): readonly WorldPoint[] {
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

test('unrelated road edit preserves canonical easements and lineage', () => {
  const core = new SimulationCore({ terrain: flatTerrain(), startingFunds: 300_000, seed: 101 });
  assert.equal(core.buildRoad([
    { x: 0, y: 3 },
    { x: 1, y: 3 },
    { x: 2, y: 3 },
    { x: 3, y: 3 },
    { x: 4, y: 3 },
  ], 'local').ok, true);
  assert.equal(core.paintZone([
    { x: 1, y: 2 },
    { x: 2, y: 2 },
    { x: 3, y: 2 },
  ], 'residential').painted, 3);

  const source = core.cadastre.listParcels()[0];
  assert.ok(source);
  const split = core.cadastralMutations.splitParcel(source.id, splitLine(core, source.id));
  assert.equal(split.committed, true, split.rejectionReasons.join(','));
  assert.equal(split.resultingParcelIds.length, 2);

  const easementParcelId = [...split.resultingParcelIds].sort()[0]!;
  const easement = core.cadastralMutations.createEasement(
    [easementParcelId],
    'access',
    easementLine(core, easementParcelId),
  );
  assert.equal(easement.committed, true, easement.rejectionReasons.join(','));

  const easementsBefore = core.cadastre.listEasements();
  const lineageBefore = core.cadastre.listLineage();
  assert.ok(easementsBefore.length > 0);
  assert.ok(lineageBefore.length > 0);

  const unrelated = core.buildRoad([{ x: 8, y: 6 }], 'local');

  assert.equal(unrelated.ok, true);
  assert.deepEqual(core.cadastre.listEasements(), easementsBefore);
  assert.deepEqual(core.cadastre.listLineage(), lineageBefore);
});
test("zoning brush keeps eligible cells around road and water holes", () => {
  const locations = Array.from({ length: 9 }, (_, index) => ({
    x: 3 + (index % 3),
    y: 3 + Math.floor(index / 3),
  }));
  for (const excluded of ["road", "water", null] as const) {
    const width = 9;
    const cells: TerrainCell[] = Array.from(
      { length: width * width },
      (_, index) =>
        excluded === "water" && index === 4 * width + 4
          ? { elevation: 0, water: true, buildable: false, biome: "water" }
          : { elevation: 0.5, water: false, buildable: true, biome: "grass" },
    );
    const core = new SimulationCore({
      terrain: new TerrainGrid(width, width, cells),
      startingFunds: 100_000,
    });
    if (excluded === "road")
      assert.equal(core.buildRoad([{ x: 4, y: 4 }], "local").ok, true);
    const eligible = excluded ? 8 : 9;
    assert.equal(core.paintZone(locations, "residential").painted, eligible);
    assert.equal(core.zoning.list().length, eligible);
    assert.equal(
      core.cadastre
        .listParcels()
        .reduce((sum, parcel) => sum + parcel.areaM2, 0),
      eligible * 400,
    );
    assert.equal(
      core.cadastre
        .listParcels()
        .some((parcel) =>
          pointInPolygon(
            { x: 90, y: 90 },
            core.cadastre.parcelPolygon(parcel.id),
          ),
        ),
      excluded === null,
    );
    assert.equal(core.roads.has(4, 4), excluded === "road");
    assert.equal(core.terrain.get(4, 4).water, excluded === "water");
    const saved = structuredClone(serializeCore(core));
    const restored = hydrateCore(saved);
    assert.deepEqual(restored.cadastre.snapshot(), core.cadastre.snapshot());
    assert.deepEqual(restored.zoning.list(), core.zoning.list());
    assert.deepEqual(restored.roads.list(), core.roads.list());
  }
});

test("edits can create a hole in an unprotected parcel and conserve its remaining area", () => {
  for (const edit of ["bulldoze", "road", "rezone"] as const) {
    const core = new SimulationCore({
      terrain: flatTerrain(),
      startingFunds: 100_000,
    });
    const cells = Array.from({ length: 9 }, (_, index) => ({
      x: 3 + (index % 3),
      y: 3 + Math.floor(index / 3),
    }));
    assert.equal(core.paintZone(cells, "residential").painted, 9);
    if (edit === "bulldoze") assert.equal(core.bulldozeAt(4, 4).ok, true);
    else if (edit === "road")
      assert.equal(core.buildRoad([{ x: 4, y: 4 }], "local").ok, true);
    else
      assert.equal(core.paintZone([{ x: 4, y: 4 }], "industrial").painted, 1);
    const residential = core.cadastre
      .listParcels()
      .filter((parcel) => parcel.zoningDistrictId === "residential");
    assert.equal(
      residential.reduce((total, parcel) => total + parcel.areaM2, 0),
      3_200,
    );
    assert.equal(
      residential.some((parcel) =>
        pointInPolygon(
          { x: 90, y: 90 },
          core.cadastre.parcelPolygon(parcel.id),
        ),
      ),
      false,
    );
    assert.equal(
      core.cadastre.listLineage().at(-1)?.kind,
      "boundary-adjustment",
    );
  }
});
