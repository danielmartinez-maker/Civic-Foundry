import { deepStrictEqual } from "node:assert";
import { readFileSync, writeFileSync } from "node:fs";
import { format } from "prettier";
import { hashEconomy } from "../../src/native/ShadowSimulationRunner.ts";
import { SimulationCore } from "../../src/simulation/core/SimulationCore.ts";
import { TerrainGrid } from "../../src/world/terrain/TerrainGrid.ts";

// Keep the seeded city in sync with economyCity in native-engine-bridge.test.ts.
const terrain = new TerrainGrid(
  40,
  24,
  Array.from({ length: 960 }, () => ({
    elevation: 0.5,
    water: false,
    buildable: true,
    biome: "grass",
  })),
);
const core = new SimulationCore({
  terrain,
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
])
  core.placeUtility("power", x, y);
for (const [x, y] of [
  [18, 13],
  [22, 13],
  [26, 13],
])
  core.placeUtility("water", x, y);
for (const [x, y] of [
  [30, 13],
  [33, 13],
  [36, 13],
])
  core.placeUtility("landfill", x, y);
const initial = core.firmAccounts.snapshot();
core.step(1200);
const after1200 = core.firmAccounts.snapshot();
core.step(300);
const after1500 = core.firmAccounts.snapshot();
const inputs = { initial, after1200, after1500 };
const hashes = JSON.parse(
  readFileSync(
    new URL("../../tests/fixtures/prism-economy/hashes.json", import.meta.url),
    "utf8",
  ),
);
for (const [name, snapshot] of Object.entries(inputs)) {
  const hash = hashEconomy({ firmAccounts: { snapshot: () => snapshot } });
  const actual = Object.fromEntries(
    Object.entries({ value: hash.value, ...hash.sections }).map(
      ([key, value]) => [key, value.toString()],
    ),
  );
  deepStrictEqual(actual, hashes[name], `fixture hash mismatch: ${name}`);
}
writeFileSync(
  new URL("../../tests/fixtures/prism-economy/inputs.json", import.meta.url),
  await format(JSON.stringify(inputs), {
    parser: "json",
  }),
);
