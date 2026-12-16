import { writeFileSync } from "node:fs";
import { format } from "prettier";
import { hashHouseholds } from "../../src/native/ShadowSimulationRunner.ts";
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
const core = create(37);
core.population.restore(10);
core.households.reconcile([
  {
    buildingId: "building:lot:1,1",
    band: "middle",
    tenure: "renter",
    residents: 10,
  },
]);
function snapshot() {
  return structuredClone({
    people: core.households.people(),
    households: core.households.snapshot(),
    lifeCycle: core.households.lifeCycleSnapshot(),
  });
}
function hash() {
  const result = hashHouseholds(core);
  return Object.fromEntries(
    Object.entries({ value: result.value, ...result.sections }).map(
      ([key, value]) => [key, value.toString()],
    ),
  );
}
const initial = snapshot();
const initialHash = hash();
core.households.lifeCycleMonth(50);
const afterLifeCycle = snapshot();
const afterLifeCycleHash = hash();
writeFileSync(
  new URL("../../tests/fixtures/prism-households/inputs.json", import.meta.url),
  await format(JSON.stringify({ initial, afterLifeCycle }), { parser: "json" }),
);

writeFileSync(
  new URL("../../tests/fixtures/prism-households/hashes.json", import.meta.url),
  await format(
    JSON.stringify({
      initial: initialHash,
      afterLifeCycle: afterLifeCycleHash,
    }),
    { parser: "json" },
  ),
);
