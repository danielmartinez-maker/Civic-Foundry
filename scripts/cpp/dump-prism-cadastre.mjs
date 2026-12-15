import { writeFileSync } from "node:fs";
import { format } from "prettier";
import { SimulationCore } from "../../src/simulation/core/SimulationCore.ts";
import { TerrainGrid } from "../../src/world/terrain/TerrainGrid.ts";

function create(seed) {
  const terrain = new TerrainGrid(
    8,
    6,
    Array.from({ length: 48 }, () => ({
      elevation: 0.5,
      water: false,
      buildable: true,
      biome: "grass",
    })),
  );
  const core = new SimulationCore({ terrain, seed, startingFunds: 300000 });
  if (
    !core.buildRoad(
      Array.from({ length: 5 }, (_, x) => ({ x, y: 2 })),
      "local",
    ).ok
  )
    throw new Error("fixture road failed");
  core.paintZone(
    [
      { x: 1, y: 1 },
      { x: 2, y: 1 },
      { x: 3, y: 1 },
    ],
    "residential",
  );
  core.rebuildCadastreFromLegacyState();
  return core;
}
const mutated = create(37);
const baseline = create(38);
const parcel = mutated.cadastre.listParcels()[0];
if (!parcel) throw new Error("fixture parcel missing");
const ring = mutated.cadastre.parcelPolygon(parcel.id);
const xs = ring.map((point) => point.x),
  ys = ring.map((point) => point.y);
const x = (Math.min(...xs) + Math.max(...xs)) / 2;
if (
  !mutated.cadastralMutations.splitParcel(parcel.id, [
    { x, y: Math.min(...ys) },
    { x, y: Math.max(...ys) },
  ]).committed
)
  throw new Error("fixture split failed");
const inputs = Object.fromEntries(
  Object.entries({ mutated, baseline }).map(([name, core]) => {
    const snapshot = core.cadastre.snapshot();
    return [
      name,
      {
        ...snapshot,
        parcels: snapshot.parcels.map((p) => ({
          ...p,
          boundary: core.cadastre.parcelPolygon(p.id),
        })),
      },
    ];
  }),
);
writeFileSync(
  new URL("../../tests/fixtures/prism-cadastre/inputs.json", import.meta.url),
  await format(JSON.stringify(inputs), { parser: "json" }),
);
