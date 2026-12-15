import { writeFileSync } from "node:fs";
import { format } from "prettier";
import { SimulationCore } from "../../src/simulation/core/SimulationCore.ts";
import { TerrainGrid } from "../../src/world/terrain/TerrainGrid.ts";
import { serializeCoreV9, hydrateCoreV9 } from "../../src/save/save.ts";

const minimal = new SimulationCore({
  terrain: new TerrainGrid(
    2,
    2,
    Array.from({ length: 4 }, () => ({
      elevation: 0.5,
      water: false,
      buildable: true,
      biome: "grass",
    })),
  ),
  seed: 1,
});
const generated = new SimulationCore({ seed: 42 });
const flood = new SimulationCore({ width: 12, height: 8, seed: 45 });
flood.runDesignStorm({ id: "storm:80", rainfallMm: 80, durationHours: 2 });
flood.step(5);
const saved = hydrateCoreV9(structuredClone(serializeCoreV9(flood)));
const snapshots = Object.fromEntries(
  Object.entries({ minimal, generated, flood, saved }).map(([name, core]) => [
    name,
    core.world.snapshotAuthoritative(),
  ]),
);
writeFileSync(
  new URL("../../tests/fixtures/prism-world/inputs.json", import.meta.url),
  await format(JSON.stringify(snapshots), { parser: "json" }),
);
