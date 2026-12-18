import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { fileURLToPath } from "node:url";
import test from "node:test";

import {
  inspectSourcePolicy,
  inspectSaveAllocationPolicy,
} from "../scripts/repository-policy.mjs";

test("repository policy works when Node does not strip TypeScript by default", () => {
  const script = fileURLToPath(
    new URL("../scripts/repository-policy.mjs", import.meta.url),
  );
  const output = execFileSync(
    process.execPath,
    ["--no-experimental-strip-types", script],
    { encoding: "utf8", stdio: ["ignore", "pipe", "pipe"] },
  );
  assert.match(output, /Repository policy passed\./u);
});

const allocationEnvelope = {
  saveVersion: 30,
  gameVersion: "0.30.0-crossing-priority",
};
const allocationClaimRow =
  "| WLD-01 | IN_PROGRESS | 12345 | Test agent | 2026-12-18T00:00:00Z | feature/wld-01-12345-terrain | terrain edits | - |";
const allocationClaim = `## 3. Mandatory five-digit claim protocol\n### Register schema\n${allocationClaimRow}\n## 4. Detailed work packages`;
const allocation = {
  version: 31,
  taskId: "WLD-01",
  pin: "12345",
  branch: "feature/wld-01-12345-terrain",
  state: "reserved",
  reason: "Terrain edits",
};
const allocationRegistry = (allocations: unknown[] = []) => ({
  schemaVersion: 1,
  baselineVersion: 30,
  allocations,
});

test("save allocation accepts the baseline and one exact next-version reservation", () => {
  assert.deepEqual(
    inspectSaveAllocationPolicy(
      allocationRegistry(),
      allocationEnvelope,
      allocationEnvelope.gameVersion,
      "",
    ),
    [],
  );
  assert.deepEqual(
    inspectSaveAllocationPolicy(
      allocationRegistry([allocation]),
      allocationEnvelope,
      allocationEnvelope.gameVersion,
      allocationClaim,
    ),
    [],
  );
});

test("save allocation rejects malformed input without throwing", () => {
  for (const malformed of [
    null,
    [],
    {},
    { schemaVersion: 2, baselineVersion: 30, allocations: [] },
    allocationRegistry([null]),
    allocationRegistry([{}]),
  ]) {
    assert.ok(
      inspectSaveAllocationPolicy(
        malformed,
        allocationEnvelope,
        allocationEnvelope.gameVersion,
        allocationClaim,
      ).length > 0,
    );
  }
  for (const malformed of [
    null,
    {},
    { saveVersion: 0, gameVersion: "0.0.0-invalid" },
  ]) {
    assert.ok(
      inspectSaveAllocationPolicy(
        allocationRegistry(),
        malformed,
        allocationEnvelope.gameVersion,
        allocationClaim,
      ).length > 0,
    );
  }
});

test("save allocation rejects mismatched release manifests and invalid baselines", () => {
  assert.ok(
    inspectSaveAllocationPolicy(
      allocationRegistry(),
      allocationEnvelope,
      "0.29.0-old",
      "",
    ).length > 0,
  );
  assert.ok(
    inspectSaveAllocationPolicy(
      allocationRegistry(),
      { ...allocationEnvelope, gameVersion: "0.29.0-old" },
      "0.29.0-old",
      "",
    ).length > 0,
  );
  for (const baselineVersion of [0, -1, 30.5, 31, "30", null]) {
    assert.ok(
      inspectSaveAllocationPolicy(
        { ...allocationRegistry(), baselineVersion },
        allocationEnvelope,
        allocationEnvelope.gameVersion,
        "",
      ).length > 0,
    );
  }
});

test("save allocation rejects duplicate or out-of-sequence live reservations", () => {
  for (const records of [
    [allocation, { ...allocation, taskId: "WLD-02" }],
    [{ ...allocation, version: 30 }],
    [{ ...allocation, version: 32 }],
    [{ ...allocation, version: 31.5 }],
    [allocation, { ...allocation, version: 32 }],
  ]) {
    assert.ok(
      inspectSaveAllocationPolicy(
        allocationRegistry(records),
        allocationEnvelope,
        allocationEnvelope.gameVersion,
        allocationClaim,
      ).length > 0,
    );
  }
});

test("save allocation binds a reservation to the full active claim identity", () => {
  for (const roadmap of [
    "",
    allocationClaim.replace("12345", "54321"),
    allocationClaim.replace("WLD-01", "WLD-02"),
    allocationClaim.replace(
      "feature/wld-01-12345-terrain",
      "feature/another-branch",
    ),
    allocationClaim.replace("IN_PROGRESS", "AVAILABLE"),
    allocationClaim.replace("IN_PROGRESS", "DONE"),
  ]) {
    assert.ok(
      inspectSaveAllocationPolicy(
        allocationRegistry([allocation]),
        allocationEnvelope,
        allocationEnvelope.gameVersion,
        roadmap,
      ).length > 0,
    );
  }
  for (const state of ["CLAIMED", "IN_PROGRESS", "REVIEW", "BLOCKED"]) {
    assert.deepEqual(
      inspectSaveAllocationPolicy(
        allocationRegistry([allocation]),
        allocationEnvelope,
        allocationEnvelope.gameVersion,
        allocationClaim.replace("IN_PROGRESS", state),
      ),
      [],
    );
  }
});

test("save allocation cannot move its bootstrap baseline to hide an unallocated advance", () => {
  const nextEnvelope = { saveVersion: 31, gameVersion: "0.31.0-terrain" };
  assert.ok(
    inspectSaveAllocationPolicy(
      { ...allocationRegistry(), baselineVersion: 31 },
      nextEnvelope,
      nextEnvelope.gameVersion,
      allocationClaim,
    ).length > 0,
  );
});

test("save allocation rejects malformed allocation fields and unsupported lifecycle states", () => {
  for (const change of [
    { version: "31" },
    { version: Number.MAX_SAFE_INTEGER + 1 },
    { taskId: "" },
    { pin: 12345 },
    { pin: "01234" },
    { pin: "123456" },
    { branch: "main" },
    { state: "available" },
    { reason: "  " },
  ]) {
    assert.ok(
      inspectSaveAllocationPolicy(
        allocationRegistry([{ ...allocation, ...change }]),
        allocationEnvelope,
        allocationEnvelope.gameVersion,
        allocationClaim,
      ).length > 0,
    );
  }
});

test("save allocation accepts sequential landed versions regardless of record order", () => {
  const later = { saveVersion: 32, gameVersion: "0.32.0-world" };
  const records = [
    { ...allocation, version: 32, state: "landed" },
    { ...allocation, state: "landed" },
  ];
  assert.deepEqual(
    inspectSaveAllocationPolicy(
      allocationRegistry(records),
      later,
      later.gameVersion,
      allocationClaim,
    ),
    [],
  );
  assert.ok(
    inspectSaveAllocationPolicy(
      allocationRegistry([records[1], records[1]]),
      later,
      later.gameVersion,
      allocationClaim,
    ).length > 0,
  );
  assert.ok(
    inspectSaveAllocationPolicy(
      allocationRegistry(records),
      allocationEnvelope,
      allocationEnvelope.gameVersion,
      allocationClaim,
    ).length > 0,
  );
});

test("save allocation requires an allocation for each serialized advance", () => {
  const nextEnvelope = { saveVersion: 31, gameVersion: "0.31.0-terrain" };
  assert.ok(
    inspectSaveAllocationPolicy(
      allocationRegistry(),
      nextEnvelope,
      nextEnvelope.gameVersion,
      allocationClaim,
    ).length > 0,
  );
  assert.ok(
    inspectSaveAllocationPolicy(
      allocationRegistry([allocation]),
      nextEnvelope,
      nextEnvelope.gameVersion,
      allocationClaim,
    ).length > 0,
  );
  assert.deepEqual(
    inspectSaveAllocationPolicy(
      allocationRegistry([{ ...allocation, state: "landed" }]),
      nextEnvelope,
      nextEnvelope.gameVersion,
      allocationClaim,
    ),
    [],
  );
  const later = { saveVersion: 32, gameVersion: "0.32.0-world" };
  assert.ok(
    inspectSaveAllocationPolicy(
      allocationRegistry([{ ...allocation, version: 32, state: "landed" }]),
      later,
      later.gameVersion,
      allocationClaim,
    ).length > 0,
  );
});

test("save allocation retains landed history after a claim is archived", () => {
  const nextEnvelope = { saveVersion: 31, gameVersion: "0.31.0-terrain" };
  const history =
    "## 8. Claim history (append-only)\n| WLD-01 | 12345 | Test agent | 2026-12-18T00:00:00Z | 2026-12-18T01:00:00Z | COMPLETED | Merged terrain edits |";
  assert.deepEqual(
    inspectSaveAllocationPolicy(
      allocationRegistry([{ ...allocation, state: "landed" }]),
      nextEnvelope,
      nextEnvelope.gameVersion,
      history,
    ),
    [],
  );
  assert.ok(
    inspectSaveAllocationPolicy(
      allocationRegistry([{ ...allocation, state: "landed" }]),
      nextEnvelope,
      nextEnvelope.gameVersion,
      history.replace("12345", "54321"),
    ).length > 0,
  );
});

test("save allocation ignores fenced examples and rows outside the canonical claim tables", () => {
  const available = allocationClaim.replace(
    allocationClaimRow,
    "| WLD-01 | AVAILABLE | - | - | - | - | terrain | - |",
  );
  for (const roadmap of [
    `${available}\n${allocationClaimRow}`,
    `${available}\n\u0060\u0060\u0060markdown\n${allocationClaimRow}\n\u0060\u0060\u0060`,
    `${available}\n## 8. Claim history (append-only)\n${allocationClaimRow}`,
    `${available}\n### Register schema\n${allocationClaimRow}`,
    allocationClaim.replace(
      allocationClaimRow,
      `~~~\n${allocationClaimRow}\n~~~`,
    ),
  ]) {
    assert.ok(
      inspectSaveAllocationPolicy(
        allocationRegistry([allocation]),
        allocationEnvelope,
        allocationEnvelope.gameVersion,
        roadmap,
      ).length > 0,
    );
  }
});

test("save allocation preserves released history without consuming a version", () => {
  const released = {
    ...allocation,
    state: "released",
    reason: "Explicitly released by owner",
  };
  assert.deepEqual(
    inspectSaveAllocationPolicy(
      allocationRegistry([released, allocation]),
      allocationEnvelope,
      allocationEnvelope.gameVersion,
      allocationClaim,
    ),
    [],
  );
  assert.ok(
    inspectSaveAllocationPolicy(
      allocationRegistry([{ ...released, reason: "" }]),
      allocationEnvelope,
      allocationEnvelope.gameVersion,
      allocationClaim,
    ).length > 0,
  );
});

test("repository policy rejects eval", () => {
  const prohibitedSource = ["ev", "al", "(1)"].join("");
  const failures = inspectSourcePolicy("src/example.ts", prohibitedSource);

  assert.ok(
    failures.some((failure: string) => failure.includes("eval is prohibited")),
  );
});

test("repository policy rejects Function constructor", () => {
  const prohibitedSource = ["const fn = new", " Function", "(1)"].join("");
  const failures = inspectSourcePolicy("src/example.ts", prohibitedSource);

  assert.ok(
    failures.some((failure: string) =>
      failure.includes("Function constructor is prohibited"),
    ),
  );
});

test("repository policy preserves GameApp interpolation guard", () => {
  const failures = inspectSourcePolicy(
    "src/app/GameApp.ts",
    "const html = `<h1>${line.name}</h1>`;",
  );

  assert.ok(
    failures.some((failure: string) =>
      failure.includes("user-controlled text must be escaped"),
    ),
  );
});

test("repository policy rejects generated and temporary repository paths", async () => {
  const policy = (await import("../scripts/repository-policy.mjs")) as Record<
    string,
    unknown
  >;
  const inspect = policy.inspectRepositoryPathPolicy;

  assert.equal(typeof inspect, "function");
  if (typeof inspect !== "function") return;

  assert.deepEqual(inspect("dist/app.js"), [
    "dist/app.js: generated/build output must not be tracked",
  ]);
  assert.deepEqual(inspect("target/debug/prism"), [
    "target/debug/prism: generated/build output must not be tracked",
  ]);
  assert.deepEqual(inspect("test-artifacts/cpp-parity/.gitkeep"), []);
  assert.deepEqual(inspect("test-artifacts/cpp-parity/K001/example.json"), [
    "test-artifacts/cpp-parity/K001/example.json: generated/build output must not be tracked",
  ]);
  assert.deepEqual(inspect("src/cache.ts"), []);
});

test("repository policy rejects oversized tracked binary files", async () => {
  const policy = (await import("../scripts/repository-policy.mjs")) as Record<
    string,
    unknown
  >;
  const inspect = policy.inspectRepositoryFilePolicy;

  assert.equal(typeof inspect, "function");
  if (typeof inspect !== "function") return;

  assert.deepEqual(inspect("tmp/capture.png", 6 * 1024 * 1024), [
    "tmp/capture.png: binary file exceeds 5 MiB repository limit",
  ]);
  assert.deepEqual(inspect("assets/source/house.glb", 6 * 1024 * 1024), [
    "assets/source/house.glb: binary file exceeds 5 MiB repository limit",
  ]);
  assert.deepEqual(inspect("docs/diagram.png", 256 * 1024), []);
});

test("formatting contract covers supported repository text types", async () => {
  const formatter = (await import("../scripts/format-changed.mjs")) as Record<
    string,
    unknown
  >;
  const managed = formatter.isFormattingManagedPath;

  assert.equal(typeof managed, "function");
  if (typeof managed !== "function") return;

  for (const path of [
    "src/example.ts",
    "scripts/tool.mjs",
    "package.json",
    "docs/guide.md",
    ".github/workflows/ci.yml",
    ".github/workflows/ci.yaml",
  ]) {
    assert.equal(managed(path), true, path);
  }

  for (const path of [
    "tools/check.py",
    "assets/source/sheet.svg",
    ".gitignore",
  ]) {
    assert.equal(managed(path), false, path);
  }
});

test("markdown formatting normalizes line endings without table reflow", async () => {
  const formatter = (await import("../scripts/format-changed.mjs")) as Record<
    string,
    unknown
  >;
  const normalize = formatter.normalizeMarkdown;

  assert.equal(typeof normalize, "function");
  if (typeof normalize !== "function") return;

  const source = "| A | B |  \r\n| --- | --- |\r\n| 1 | 2 |\r\n\r\n";
  assert.equal(normalize(source), "| A | B |  \n| --- | --- |\n| 1 | 2 |\n");
});
