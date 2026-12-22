/** Times Rust and TypeScript flooding on the same maps in one process. */
import { FloodModel } from "../../src/world/hydrology/FloodModel.ts";
import { generatedWorld, mosaicWorld } from "./flood-cases.mjs";
import { floodCells, loadFloodEngine } from "./flood-engine.mjs";

const WARMUP = 15;
const RUNS = 60;
const STORM = { id: "bench", rainfallMm: 80, durationHours: 2 };
const model = new FloodModel();
const engine = await loadFloodEngine();

function percentile(sorted, share) {
  return sorted[
    Math.min(sorted.length - 1, Math.ceil(sorted.length * share) - 1)
  ];
}

/** Alternates the variants so that machine noise reaches all of them. */
function measure(variants) {
  const times = variants.map(() => []);
  for (let run = 0; run < WARMUP + RUNS; run++)
    variants.forEach(([, action], index) => {
      const start = performance.now();
      action();
      if (run >= WARMUP) times[index].push(performance.now() - start);
    });
  return variants.map(([name], index) => {
    const sorted = times[index].sort((a, b) => a - b);
    return {
      name,
      median: percentile(sorted, 0.5),
      p95: percentile(sorted, 0.95),
    };
  });
}

console.log(
  `Node ${process.version}, ${RUNS} runs after ${WARMUP} warm-up runs`,
);
for (const [name, { terrain, hydrology }] of [
  ["starter 120x72", generatedWorld("river_valley", 42, 120, 72)],
  ["generated 400x400", generatedWorld("river_valley", 42, 400, 400)],
  ["mosaic 400x400", mosaicWorld(6, 400, 400)],
]) {
  const cells = floodCells(terrain, hydrology);
  const results = measure([
    ["TypeScript", () => model.run(STORM, terrain, hydrology)],
    [
      "Rust, from game objects",
      () => engine.run(STORM, floodCells(terrain, hydrology)),
    ],
    ["Rust, from ready arrays", () => engine.run(STORM, cells)],
  ]);
  const loaded = engine.load(cells);
  results.push(
    ...measure([
      ["Rust, calculation only", () => engine.calculate(loaded, STORM)],
    ]),
  );
  console.log(`\n${name}`);
  for (const { name: label, median, p95 } of results)
    console.log(
      `  ${label.padEnd(24)} median ${median.toFixed(2).padStart(6)} ms  p95 ${p95.toFixed(2).padStart(6)} ms  ${(results[0].median / median).toFixed(1)}x`,
    );
}
