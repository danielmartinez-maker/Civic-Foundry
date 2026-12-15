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
  core.buildings.restore([
    {
      id: "building:lot:1,1",
      lotId: "lot:1,1",
      x: 1,
      y: 1,
      zone: "residential",
      definitionId: "residential_cottage",
      status: "occupied",
      constructionStartedTick: 0,
      completionTick: 0,
    },
  ]);
  core.rebuildCadastreFromLegacyState();
  if (!core.buildings.listV2().length)
    throw new Error("fixture building missing");
  return core;
}
const aged = create(37);
const initial = create(38);
aged.step(50);
const inputs = Object.fromEntries(
  Object.entries({ aged, initial }).map(([name, core]) => [
    name,
    core.buildings.listV2(),
  ]),
);
writeFileSync(
  new URL("../../tests/fixtures/prism-buildings/inputs.json", import.meta.url),
  await format(JSON.stringify(inputs), { parser: "json" }),
);
