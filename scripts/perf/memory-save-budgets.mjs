/**
 * PRF-02 read-only, reproducible save/memory/spatial budget evidence.
 * Deterministic hashes are separate from machine-dependent timing and heap data.
 */
import { createHash } from "node:crypto";
import { execFileSync } from "node:child_process";
import os from "node:os";
import { performance } from "node:perf_hooks";
import { fileURLToPath, pathToFileURL } from "node:url";
import { gzipSync } from "node:zlib";
import { SimulationCore } from "../../src/simulation/core/SimulationCore.ts";
import { serializeCore } from "../../src/save/save.ts";

const MIB = 1024 * 1024;
const QUERY_KINDS = Object.freeze(["block", "neighborhood", "district"]);
const PARAMETERS = Object.freeze({
  "--seed": ["seed", 0, 4294967295],
  "--width": ["width", 8, 256],
  "--height": ["height", 8, 256],
  "--ticks": ["ticks", 0, 10000],
  "--queries": ["queryCount", 1, 20000],
  "--max-save-mib": ["maxSaveMiB", 1, 4096],
  "--max-gzip-mib": ["maxGzipMiB", 1, 4096],
  "--max-index-ms": ["maxIndexMs", 1, 600000],
  "--max-heap-growth-mib": ["maxHeapGrowthMiB", 1, 4096],
});
const DEFAULTS = Object.freeze({
  seed: 81873,
  width: 32,
  height: 24,
  ticks: 20,
  queryCount: 512,
  maxSaveMiB: 16,
  maxGzipMiB: 4,
  maxIndexMs: 2500,
  maxHeapGrowthMiB: null,
});

function sha256(value) {
  return createHash("sha256").update(value).digest("hex");
}

export function parseBudgetArgs(argv) {
  const parsed = { ...DEFAULTS };
  const seen = new Set();
  for (let i = 0; i < argv.length; i += 2) {
    const flag = argv[i];
    const parameter = PARAMETERS[flag];
    if (!parameter) throw new Error(`unknown argument: ${flag}`);
    if (seen.has(flag)) throw new Error(`duplicate argument: ${flag}`);
    const value = argv[i + 1];
    if (value === undefined) throw new Error(`missing value for ${flag}`);
    const [key, min, max] = parameter;
    if (!/^(?:0|[1-9][0-9]*)$/.test(value))
      throw new Error(`invalid integer for ${flag}: ${value}`);
    const number = Number(value);
    if (!Number.isSafeInteger(number) || number < min || number > max) {
      throw new Error(`invalid range for ${flag}: expected ${min}..${max}`);
    }
    parsed[key] = number;
    seen.add(flag);
  }
  if (parsed.width * parsed.height > 16384) {
    throw new Error("invalid workload: world exceeds 16384 cells");
  }
  return Object.freeze({
    seed: parsed.seed,
    width: parsed.width,
    height: parsed.height,
    ticks: parsed.ticks,
    queryCount: parsed.queryCount,
    maxSaveBytes: parsed.maxSaveMiB * MIB,
    maxGzipBytes: parsed.maxGzipMiB * MIB,
    maxIndexMs: parsed.maxIndexMs,
    maxHeapGrowthBytes:
      parsed.maxHeapGrowthMiB === null ? null : parsed.maxHeapGrowthMiB * MIB,
  });
}

export function evaluateBudget(metrics, limits) {
  const violations = [];
  function over(code, actual, limit) {
    if (actual > limit) violations.push({ code, actual, limit });
  }
  over("save-raw", metrics.save.rawBytes, limits.maxSaveBytes);
  over("save-gzip", metrics.save.gzipBytes, limits.maxGzipBytes);
  over("index-time", metrics.spatial.indexedQueryMs, limits.maxIndexMs);
  if (metrics.spatial.mismatchCount !== 0) {
    violations.push({
      code: "spatial-mismatch",
      actual: metrics.spatial.mismatchCount,
      limit: 0,
    });
  }
  if (!metrics.readOnly.unchanged) {
    violations.push({ code: "read-only-mutation", actual: 1, limit: 0 });
  }
  if (limits.maxHeapGrowthBytes !== null) {
    if (
      !metrics.memory.gcAvailable ||
      metrics.memory.retainedHeapGrowthBytes === null
    ) {
      violations.push({
        code: "heap-gc-unavailable",
        actual: null,
        limit: limits.maxHeapGrowthBytes,
      });
    } else {
      over(
        "heap-growth",
        metrics.memory.retainedHeapGrowthBytes,
        limits.maxHeapGrowthBytes,
      );
    }
  }
  return violations;
}

function currentRevision() {
  try {
    return execFileSync("git", ["rev-parse", "HEAD"], {
      cwd: fileURLToPath(new URL("../..", import.meta.url)),
      encoding: "utf8",
      stdio: ["ignore", "pipe", "ignore"],
    }).trim();
  } catch {
    return null;
  }
}

export function runBudgetSample(config = parseBudgetArgs([])) {
  const gcAvailable = typeof globalThis.gc === "function";
  if (gcAvailable) globalThis.gc();
  const heapUsedBeforeBytes = process.memoryUsage().heapUsed;
  const core = new SimulationCore({
    width: config.width,
    height: config.height,
    seed: config.seed,
    worldConfig: { preset: "rolling_uplands" },
  });
  core.step(config.ticks);

  const before = JSON.stringify(serializeCore(core));
  const initialDigest = sha256(before);
  const rawBytes = Buffer.byteLength(before, "utf8");
  const gzipBytes = gzipSync(Buffer.from(before, "utf8"), {
    level: 6,
  }).byteLength;
  const results = [];
  const start = performance.now();
  for (let i = 0; i < config.queryCount; i++) {
    const point = {
      x: ((i * 37 + (config.seed % config.width)) % config.width) + 0.5,
      y: ((i * 53 + (config.seed % config.height)) % config.height) + 0.5,
    };
    for (const kind of QUERY_KINDS) {
      const ids = core.world.spatialIndex
        .entitiesAt(point, kind)
        .map((entity) => entity.id);
      results.push({ point, kind, ids });
    }
  }
  const indexedQueryMs = performance.now() - start;
  let mismatchCount = 0;
  const indexHash = createHash("sha256");
  for (const result of results) {
    const direct = core.world.geography.entityAt(result.point, result.kind);
    const expectedIds = direct === null ? [] : [direct.id];
    if (JSON.stringify(result.ids) !== JSON.stringify(expectedIds))
      mismatchCount += 1;
    indexHash.update(
      JSON.stringify([result.point.x, result.point.y, result.kind, result.ids]),
    );
    indexHash.update("\n");
  }
  const afterDigest = sha256(JSON.stringify(serializeCore(core)));
  if (gcAvailable) globalThis.gc();
  const heapUsedAfterBytes = process.memoryUsage().heapUsed;
  const metrics = {
    schemaVersion: 1,
    workload: {
      seed: config.seed,
      width: config.width,
      height: config.height,
      ticks: config.ticks,
      queryCount: config.queryCount,
    },
    environment: {
      revision: currentRevision(),
      node: process.version,
      platform: process.platform,
      arch: process.arch,
      cpu: os.cpus()[0]?.model ?? null,
      physicalMemoryBytes: os.totalmem(),
    },
    save: {
      version: JSON.parse(before).saveVersion,
      rawBytes,
      gzipBytes,
      sha256: initialDigest,
    },
    spatial: {
      queryCount: config.queryCount,
      checkedQueries: results.length,
      mismatchCount,
      indexedQueryMs,
      digest: indexHash.digest("hex"),
    },
    memory: {
      gcAvailable,
      heapUsedBeforeBytes,
      heapUsedAfterBytes,
      retainedHeapGrowthBytes: gcAvailable
        ? Math.max(0, heapUsedAfterBytes - heapUsedBeforeBytes)
        : null,
      rssAfterBytes: process.memoryUsage().rss,
    },
    readOnly: {
      unchanged: initialDigest === afterDigest,
      saveDigestBefore: initialDigest,
      saveDigestAfter: afterDigest,
    },
  };
  const limits = {
    maxSaveBytes: config.maxSaveBytes,
    maxGzipBytes: config.maxGzipBytes,
    maxIndexMs: config.maxIndexMs,
    maxHeapGrowthBytes: config.maxHeapGrowthBytes,
  };
  const violations = evaluateBudget(metrics, limits);
  return {
    ...metrics,
    budget: { limits, passed: violations.length === 0, violations },
  };
}

if (
  process.argv[1] &&
  import.meta.url === pathToFileURL(process.argv[1]).href
) {
  try {
    const report = runBudgetSample(parseBudgetArgs(process.argv.slice(2)));
    process.stdout.write(`${JSON.stringify(report, null, 2)}\n`);
    if (!report.budget.passed) process.exitCode = 1;
  } catch (error) {
    process.stderr.write(
      `PRF-02 budget error: ${error instanceof Error ? error.message : String(error)}\n`,
    );
    process.exitCode = 2;
  }
}
