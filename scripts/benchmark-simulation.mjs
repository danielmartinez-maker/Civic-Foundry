#!/usr/bin/env node
// PRF-01: reproducible CPU simulation profiling. Timing is observation, never an invariant.
import { createHash } from "node:crypto";
import { execFileSync } from "node:child_process";
import { writeFileSync } from "node:fs";
import { cpus, totalmem } from "node:os";
import { performance } from "node:perf_hooks";
import { SimulationCore } from "../src/simulation/core/SimulationCore.ts";
import { TerrainGrid } from "../src/world/terrain/TerrainGrid.ts";
import { serializeCore } from "../src/save/save.ts";

const FIXTURES = Object.freeze({
  baseline: Object.freeze({ width: 24, height: 16, roadRows: [] }),
  roads: Object.freeze({ width: 48, height: 32, roadRows: [5, 12, 19, 26] }),
});
const LIMITS = Object.freeze({ runs: 30, ticks: 100_000, warmup: 100_000 });

function usage() {
  return [
    "Usage: node --experimental-strip-types scripts/benchmark-simulation.mjs",
    "  [--fixture baseline|roads] [--seed N] [--runs N] [--warmup N] [--ticks N] [--output path]",
    "Reports independently seeded cold-start fixtures, CPU tick timing, heap usage and authoritative save hashes.",
    "Timings are diagnostic and must only be compared on the same machine/build/runtime.",
  ].join("\n");
}

function parseInteger(raw, name, minimum, maximum) {
  if (typeof raw !== "string" || !/^(0|[1-9][0-9]*)$/.test(raw)) {
    throw new Error(
      `invalid ${name}: expected an integer from ${minimum} to ${maximum}`,
    );
  }
  const value = Number(raw);
  if (!Number.isSafeInteger(value) || value < minimum || value > maximum) {
    throw new Error(
      `invalid ${name}: expected an integer from ${minimum} to ${maximum}`,
    );
  }
  return value;
}

function parseArgs(argv) {
  const options = {
    fixture: "baseline",
    seed: 42,
    runs: 3,
    warmup: 50,
    ticks: 500,
    output: null,
  };
  const keys = new Map([
    ["--fixture", "fixture"],
    ["--seed", "seed"],
    ["--runs", "runs"],
    ["--warmup", "warmup"],
    ["--ticks", "ticks"],
    ["--output", "output"],
  ]);
  for (let i = 0; i < argv.length; i++) {
    const key = keys.get(argv[i]);
    if (!key || i + 1 >= argv.length || argv[i + 1].startsWith("--")) {
      throw new Error(`unknown or incomplete option: ${argv[i]}\n${usage()}`);
    }
    options[key] = argv[++i];
  }
  if (!Object.hasOwn(FIXTURES, options.fixture)) {
    throw new Error(
      `unknown fixture: ${options.fixture}; choose baseline or roads`,
    );
  }
  options.seed = parseInteger(String(options.seed), "seed", 0, 2_147_483_647);
  options.runs = parseInteger(String(options.runs), "runs", 1, LIMITS.runs);
  options.ticks = parseInteger(String(options.ticks), "ticks", 1, LIMITS.ticks);
  options.warmup = parseInteger(
    String(options.warmup),
    "warmup",
    0,
    LIMITS.warmup,
  );
  if (
    options.output !== null &&
    (typeof options.output !== "string" || !options.output.trim())
  ) {
    throw new Error("invalid output path");
  }
  return options;
}

function percentile(samples, fraction) {
  const sorted = [...samples].sort((a, b) => a - b);
  return sorted[Math.max(0, Math.ceil(sorted.length * fraction) - 1)];
}

function median(samples) {
  const sorted = [...samples].sort((a, b) => a - b);
  const middle = Math.floor(sorted.length / 2);
  return sorted.length % 2
    ? sorted[middle]
    : (sorted[middle - 1] + sorted[middle]) / 2;
}

function fixtureFor(name, seed) {
  const config = FIXTURES[name];
  const cells = Array.from({ length: config.width * config.height }, () => ({
    elevation: 0.5,
    water: false,
    buildable: true,
    biome: "grass",
  }));
  const core = new SimulationCore({
    terrain: new TerrainGrid(config.width, config.height, cells),
    seed,
    startingFunds: 100_000_000,
  });
  let roadsPlaced = 0;
  for (const y of config.roadRows) {
    const path = Array.from({ length: config.width - 4 }, (_, index) => ({
      x: index + 2,
      y,
    }));
    const result = core.buildRoad(path, "local");
    if (!result.ok)
      throw new Error(`benchmark fixture road placement failed at row ${y}`);
    roadsPlaced += path.length;
  }
  return { core, roadsPlaced, config };
}

function sourceHead() {
  try {
    return execFileSync("git", ["rev-parse", "HEAD"], {
      encoding: "utf8",
    }).trim();
  } catch {
    return null;
  }
}

function benchmark(options) {
  const samples = [];
  let roadCells = null;
  for (let index = 0; index < options.runs; index++) {
    const { core, roadsPlaced } = fixtureFor(options.fixture, options.seed);
    if (roadCells !== null && roadCells !== roadsPlaced) {
      throw new Error("benchmark fixture setup differs between runs");
    }
    roadCells = roadsPlaced;
    core.step(options.warmup);
    const heapBeforeBytes = process.memoryUsage().heapUsed;
    const start = performance.now();
    core.step(options.ticks);
    const elapsedMs = performance.now() - start;
    const heapAfterBytes = process.memoryUsage().heapUsed;
    const save = serializeCore(core);
    const saveHash = createHash("sha256")
      .update(JSON.stringify(save))
      .digest("hex");
    samples.push({
      run: index + 1,
      elapsedMs: Number(elapsedMs.toFixed(3)),
      heapBeforeBytes,
      heapAfterBytes,
      heapDeltaBytes: heapAfterBytes - heapBeforeBytes,
      finalTick: core.clock.tick,
      saveHash,
      saveVersion: save.saveVersion,
    });
  }
  const hashes = samples.map((sample) => sample.saveHash);
  const samplesAgree = hashes.every((hash) => hash === hashes[0]);
  if (!samplesAgree)
    throw new Error(
      "seeded benchmark runs diverged: authoritative save hashes differ",
    );
  const times = samples.map((sample) => sample.elapsedMs);
  const config = FIXTURES[options.fixture];
  const hardware = cpus();
  return {
    schemaVersion: 1,
    benchmark: "simulation-ticks",
    fixture: options.fixture,
    seed: options.seed,
    dimensions: { width: config.width, height: config.height },
    roadsPlaced: roadCells,
    warmupTicks: options.warmup,
    measuredTicks: options.ticks,
    sampleCount: options.runs,
    samplesAgree,
    sourceHead: sourceHead(),
    environment: {
      platform: process.platform,
      architecture: process.arch,
      node: process.version,
      cpuModel: hardware[0]?.model ?? null,
      logicalCores: hardware.length,
      totalMemoryBytes: totalmem(),
    },
    measurement:
      "CPU elapsed wall time for SimulationCore.step only; save serialization/hash excluded",
    samples,
    summary: {
      medianMs: Number(median(times).toFixed(3)),
      p95Ms: Number(percentile(times, 0.95).toFixed(3)),
      minMs: Math.min(...times),
      maxMs: Math.max(...times),
    },
  };
}

try {
  if (process.argv.slice(2).includes("--help")) {
    console.log(usage());
  } else {
    const options = parseArgs(process.argv.slice(2));
    const report = JSON.stringify(benchmark(options), null, 2) + "\n";
    if (options.output) writeFileSync(options.output, report, "utf8");
    else process.stdout.write(report);
  }
} catch (error) {
  console.error(error instanceof Error ? error.message : String(error));
  process.exitCode = 1;
}
