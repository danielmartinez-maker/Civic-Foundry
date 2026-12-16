import assert from "node:assert/strict";
import test from "node:test";
import {
  parseBudgetArgs,
  evaluateBudget,
  runBudgetSample,
} from "../scripts/perf/memory-save-budgets.mjs";

test("PRF-02 CLI accepts bounded seeded workloads and rejects invalid inputs", () => {
  const input = parseBudgetArgs([
    "--seed",
    "42",
    "--width",
    "24",
    "--height",
    "16",
    "--ticks",
    "3",
    "--queries",
    "48",
  ]);
  assert.equal(input.seed, 42);
  assert.equal(input.width, 24);
  assert.equal(input.height, 16);
  assert.equal(input.ticks, 3);
  assert.equal(input.queryCount, 48);
  for (const args of [
    ["--queries", "0"],
    ["--queries", "2.5"],
    ["--width", "999999"],
    ["--width", "256", "--height", "256"],
    ["--seed", "abc"],
    ["--ticks", "-1"],
    ["--unknown", "1"],
    ["--width"],
    ["--seed", "42", "--seed", "43"],
  ])
    assert.throws(
      () => parseBudgetArgs(args),
      /invalid|unknown|duplicate|missing|expected/i,
      args.join(" "),
    );
});

test("PRF-02 budgets fail closed on overruns, mismatches, and unavailable GC", () => {
  const metrics = {
    save: { rawBytes: 101, gzipBytes: 41 },
    spatial: { indexedQueryMs: 15, mismatchCount: 0 },
    memory: { gcAvailable: true, retainedHeapGrowthBytes: 20 },
    readOnly: { unchanged: true },
  };
  const limits = {
    maxSaveBytes: 100,
    maxGzipBytes: 40,
    maxIndexMs: 14,
    maxHeapGrowthBytes: 19,
  };
  const violations = evaluateBudget(metrics, limits);
  assert.deepEqual(
    violations.map((entry) => entry.code),
    ["save-raw", "save-gzip", "index-time", "heap-growth"],
  );
  assert.deepEqual(
    evaluateBudget(
      {
        ...metrics,
        spatial: { ...metrics.spatial, mismatchCount: 1 },
        readOnly: { unchanged: false },
        memory: { gcAvailable: false, retainedHeapGrowthBytes: null },
      },
      { ...limits, maxSaveBytes: 102, maxGzipBytes: 42, maxIndexMs: 16 },
    ),
    [
      { code: "spatial-mismatch", actual: 1, limit: 0 },
      { code: "read-only-mutation", actual: 1, limit: 0 },
      { code: "heap-gc-unavailable", actual: null, limit: 19 },
    ],
  );
});

test("PRF-02 seeded memory, save, and spatial workloads preserve deterministic outcomes", () => {
  const options = parseBudgetArgs([
    "--seed",
    "9123",
    "--width",
    "24",
    "--height",
    "16",
    "--ticks",
    "4",
    "--queries",
    "64",
  ]);
  const first = runBudgetSample(options);
  const second = runBudgetSample(options);
  assert.equal(first.schemaVersion, 1);
  assert.equal(first.save.version, 27);
  assert.ok(first.save.rawBytes > first.save.gzipBytes);
  assert.equal(first.save.sha256, second.save.sha256);
  assert.equal(first.spatial.digest, second.spatial.digest);
  assert.equal(first.spatial.queryCount, 64);
  assert.equal(first.spatial.checkedQueries, 64 * 3);
  assert.equal(first.spatial.mismatchCount, 0);
  assert.equal(first.readOnly.unchanged, true);
  assert.equal(first.budget.passed, true);
  assert.deepEqual(first.budget.violations, []);
  assert.ok(Number.isFinite(first.spatial.indexedQueryMs));
  assert.ok(first.memory.heapUsedAfterBytes >= 0);
});
