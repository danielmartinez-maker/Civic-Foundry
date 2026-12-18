import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { gunzipSync } from "node:zlib";
import { performance } from "node:perf_hooks";
import { hydrateCore } from "../src/save/save.ts";
import { ParcelGenerationSystem } from "../src/world/cadastre/ParcelGenerationSystem.ts";

const [file] = process.argv.slice(2);
if (!file)
  throw new Error(
    "Usage: node --experimental-strip-types scripts/benchmark-cadastral-footprint.mjs <supported-save.json[.gz]>",
  );
const bytes = readFileSync(file);
const core = hydrateCore(
  JSON.parse(file.endsWith(".gz") ? gunzipSync(bytes) : bytes),
);
const { terrain, zoning, roads } = core;
const input = zoning.list();
const roadList = roads.list();
const nearby = new Set(
  input.flatMap(({ x, y }) =>
    [
      [x, y],
      [x - 1, y],
      [x + 1, y],
      [x, y - 1],
      [x, y + 1],
    ].map((p) => p.join(",")),
  ),
);
let choice;
for (let y = 0; y < terrain.height && !choice; y++)
  for (let x = 0; x < terrain.width && !choice; x++) {
    if (
      terrain.isBuildable(x, y) &&
      !roads.has(x, y) &&
      !nearby.has(x + "," + y)
    )
      choice = { x, y, type: "local" };
  }
assert.ok(choice);
const gen = new ParcelGenerationSystem();
const initial = gen.rebuild(terrain, roads, zoning);
const hit = [],
  cold = [];
for (let i = 0; i < 15; i++) {
  roads.restore(i % 2 ? roadList : [...roadList, choice], i + 1);
  const a = performance.now();
  const reused = gen.rebuild(terrain, roads, zoning);
  const b = performance.now();
  const fresh = new ParcelGenerationSystem().rebuild(terrain, roads, zoning);
  const c = performance.now();
  assert.equal(reused, initial);
  assert.deepEqual(reused, fresh);
  if (i >= 3) {
    hit.push(b - a);
    cold.push(c - b);
  }
}
const median = (xs) => xs.sort((a, b) => a - b)[Math.floor(xs.length / 2)];
console.log(
  JSON.stringify({
    population: core.population.population,
    zonedCells: input.length,
    parcels: initial.parcels.length,
    samples: hit.length,
    hitMedianMs: median(hit),
    forcedFreshMedianMs: median(cold),
    exactGeometryMatches: true,
  }),
);
