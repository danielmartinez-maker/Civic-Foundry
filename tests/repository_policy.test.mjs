import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { fileURLToPath } from "node:url";
import test from "node:test";

import {
  inspectDocumentPolicy,
  inspectSourcePolicy,
  inspectSaveAllocationPolicy,
  readSaveEnvelope,
} from "../scripts/repository-policy.mjs";

test("the repository passes its own policy", () => {
  const script = fileURLToPath(
    new URL("../scripts/repository-policy.mjs", import.meta.url),
  );
  const output = execFileSync(process.execPath, [script], {
    encoding: "utf8",
    stdio: ["ignore", "pipe", "pipe"],
  });
  assert.match(output, /Repository policy passed\./u);
});

test("the save format and version are read from the Rust game", () => {
  const source = `/// For support.
pub const SAVE_FORMAT: u32 = 3;
pub const GAME_VERSION: &str = "0.36.1";
`;
  assert.deepEqual(readSaveEnvelope(source), {
    saveFormat: 3,
    savedWith: "0.36.1",
  });
  assert.deepEqual(readSaveEnvelope("// moved"), {
    saveFormat: NaN,
    savedWith: undefined,
  });
});

const allocationEnvelope = {
  saveFormat: 1,
  savedWith: "0.35.0",
};
const allocationClaimRow =
  "| WLD-01 | IN_PROGRESS | 12345 | Test agent | 2026-12-18T00:00:00Z | feature/wld-01-12345-terrain | terrain edits | - |";
const allocationClaim = `## 3. Mandatory five-digit claim protocol\n### Register schema\n${allocationClaimRow}\n## 4. Detailed work packages`;
const allocation = {
  format: 2,
  taskId: "WLD-01",
  pin: "12345",
  branch: "feature/wld-01-12345-terrain",
  state: "reserved",
  rule: 2,
  reason: "Terrain edits",
};
const allocationRegistry = (allocations = []) => ({
  schemaVersion: 2,
  baselineFormat: 1,
  allocations,
  legacyAllocations: [31, 32, 33, 34].map((version) => ({
    version,
    state: "landed",
  })),
});

test("save allocation accepts the baseline and one exact next-version reservation", () => {
  assert.deepEqual(
    inspectSaveAllocationPolicy(
      allocationRegistry(),
      allocationEnvelope,
      allocationEnvelope.savedWith,
      "",
    ),
    [],
  );
  assert.deepEqual(
    inspectSaveAllocationPolicy(
      allocationRegistry([allocation]),
      allocationEnvelope,
      allocationEnvelope.savedWith,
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
    { schemaVersion: 2, baselineFormat: 1, allocations: [] },
    allocationRegistry([null]),
    allocationRegistry([{}]),
  ]) {
    assert.ok(
      inspectSaveAllocationPolicy(
        malformed,
        allocationEnvelope,
        allocationEnvelope.savedWith,
        allocationClaim,
      ).length > 0,
    );
  }
  for (const malformed of [null, {}, { saveFormat: 0, savedWith: "0.35.0" }]) {
    assert.ok(
      inspectSaveAllocationPolicy(
        allocationRegistry(),
        malformed,
        allocationEnvelope.savedWith,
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
      "0.34.0",
      "",
    ).length > 0,
  );
  // A release raises the game version without touching the save format.
  assert.deepEqual(
    inspectSaveAllocationPolicy(
      allocationRegistry(),
      { ...allocationEnvelope, savedWith: "1.2.0" },
      "1.2.0",
      "",
    ),
    [],
  );
  for (const baselineFormat of [0, -1, 1.5, 2, "1", null]) {
    assert.ok(
      inspectSaveAllocationPolicy(
        { ...allocationRegistry(), baselineFormat },
        allocationEnvelope,
        allocationEnvelope.savedWith,
        "",
      ).length > 0,
    );
  }
});

test("save allocation rejects duplicate or out-of-sequence live reservations", () => {
  for (const records of [
    [allocation, { ...allocation, taskId: "WLD-02" }],
    [{ ...allocation, format: 1 }],
    [{ ...allocation, format: 3 }],
    [{ ...allocation, format: 2.5 }],
    [allocation, { ...allocation, format: 3 }],
  ]) {
    assert.ok(
      inspectSaveAllocationPolicy(
        allocationRegistry(records),
        allocationEnvelope,
        allocationEnvelope.savedWith,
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
        allocationEnvelope.savedWith,
        roadmap,
      ).length > 0,
    );
  }
  for (const state of ["CLAIMED", "IN_PROGRESS", "REVIEW", "BLOCKED"]) {
    assert.deepEqual(
      inspectSaveAllocationPolicy(
        allocationRegistry([allocation]),
        allocationEnvelope,
        allocationEnvelope.savedWith,
        allocationClaim.replace("IN_PROGRESS", state),
      ),
      [],
    );
  }
});

test("save allocation cannot move its bootstrap baseline to hide an unallocated advance", () => {
  const nextEnvelope = { saveFormat: 2, savedWith: "0.36.0" };
  assert.ok(
    inspectSaveAllocationPolicy(
      { ...allocationRegistry(), baselineFormat: 2 },
      nextEnvelope,
      nextEnvelope.savedWith,
      allocationClaim,
    ).length > 0,
  );
});

test("save allocation rejects malformed allocation fields and unsupported lifecycle states", () => {
  for (const change of [
    { format: "2" },
    { format: Number.MAX_SAFE_INTEGER + 1 },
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
        allocationEnvelope.savedWith,
        allocationClaim,
      ).length > 0,
    );
  }
});

test("save allocation accepts the branches of cloud agents, but only with their own claim", () => {
  const reserved = allocationRegistry([
    { ...allocation, branch: "claude/quiet-harbor" },
  ]);
  const check = (claim) =>
    inspectSaveAllocationPolicy(
      reserved,
      allocationEnvelope,
      allocationEnvelope.savedWith,
      claim,
    );
  assert.deepEqual(
    check(allocationClaim.replace(allocation.branch, "claude/quiet-harbor")),
    [],
  );
  assert.ok(check(allocationClaim).length > 0);
});

test("save allocation accepts sequential landed versions regardless of record order", () => {
  const later = { saveFormat: 3, savedWith: "0.37.0" };
  const records = [
    { ...allocation, format: 3, state: "landed" },
    { ...allocation, state: "landed" },
  ];
  assert.deepEqual(
    inspectSaveAllocationPolicy(
      allocationRegistry(records),
      later,
      later.savedWith,
      allocationClaim,
    ),
    [],
  );
  assert.ok(
    inspectSaveAllocationPolicy(
      allocationRegistry([records[1], records[1]]),
      later,
      later.savedWith,
      allocationClaim,
    ).length > 0,
  );
  assert.ok(
    inspectSaveAllocationPolicy(
      allocationRegistry(records),
      allocationEnvelope,
      allocationEnvelope.savedWith,
      allocationClaim,
    ).length > 0,
  );
});

test("save allocation requires an allocation for each serialized advance", () => {
  const nextEnvelope = { saveFormat: 2, savedWith: "0.36.0" };
  assert.ok(
    inspectSaveAllocationPolicy(
      allocationRegistry(),
      nextEnvelope,
      nextEnvelope.savedWith,
      allocationClaim,
    ).length > 0,
  );
  assert.ok(
    inspectSaveAllocationPolicy(
      allocationRegistry([allocation]),
      nextEnvelope,
      nextEnvelope.savedWith,
      allocationClaim,
    ).length > 0,
  );
  assert.deepEqual(
    inspectSaveAllocationPolicy(
      allocationRegistry([{ ...allocation, state: "landed" }]),
      nextEnvelope,
      nextEnvelope.savedWith,
      allocationClaim,
    ),
    [],
  );
  const later = { saveFormat: 3, savedWith: "0.37.0" };
  assert.ok(
    inspectSaveAllocationPolicy(
      allocationRegistry([{ ...allocation, format: 3, state: "landed" }]),
      later,
      later.savedWith,
      allocationClaim,
    ).length > 0,
  );
});

test("save allocation retains landed history after a claim is archived", () => {
  const nextEnvelope = { saveFormat: 2, savedWith: "0.36.0" };
  const history =
    "## 8. Claim history (append-only)\n| WLD-01 | 12345 | Test agent | 2026-12-18T00:00:00Z | 2026-12-18T01:00:00Z | COMPLETED | Merged terrain edits |";
  assert.deepEqual(
    inspectSaveAllocationPolicy(
      allocationRegistry([{ ...allocation, state: "landed" }]),
      nextEnvelope,
      nextEnvelope.savedWith,
      history,
    ),
    [],
  );
  assert.ok(
    inspectSaveAllocationPolicy(
      allocationRegistry([{ ...allocation, state: "landed" }]),
      nextEnvelope,
      nextEnvelope.savedWith,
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
        allocationEnvelope.savedWith,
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
      allocationEnvelope.savedWith,
      allocationClaim,
    ),
    [],
  );
  assert.ok(
    inspectSaveAllocationPolicy(
      allocationRegistry([{ ...released, reason: "" }]),
      allocationEnvelope,
      allocationEnvelope.savedWith,
      allocationClaim,
    ).length > 0,
  );
});

test("save allocation must name the rule that justifies a new format", () => {
  const unjustified = { ...allocation };
  delete unjustified.rule;
  for (const record of [
    unjustified,
    { ...allocation, rule: 3 },
    { ...allocation, rule: "1" },
  ])
    assert.match(
      inspectSaveAllocationPolicy(
        allocationRegistry([record]),
        allocationEnvelope,
        allocationEnvelope.savedWith,
        allocationClaim,
      ).join("\n"),
      /must name rule 1 or 2/u,
    );
});

test("save allocation keeps the V31 to V34 history", () => {
  const registry = allocationRegistry();
  for (const legacyAllocations of [
    undefined,
    [],
    registry.legacyAllocations.slice(1),
    [...registry.legacyAllocations].reverse(),
    registry.legacyAllocations.map((entry) => ({
      ...entry,
      state: "released",
    })),
  ])
    assert.ok(
      inspectSaveAllocationPolicy(
        { ...registry, legacyAllocations },
        allocationEnvelope,
        allocationEnvelope.savedWith,
        "",
      ).length > 0,
    );
});

test("save allocation requires a plain game version", () => {
  assert.ok(
    inspectSaveAllocationPolicy(
      allocationRegistry(),
      { ...allocationEnvelope, savedWith: "0.35.0-terrain" },
      "0.35.0-terrain",
      "",
    ).length > 0,
  );
});

test("repository policy rejects eval", () => {
  const prohibitedSource = ["ev", "al", "(1)"].join("");
  const failures = inspectSourcePolicy("scripts/example.mjs", prohibitedSource);

  assert.ok(failures.some((failure) => failure.includes("eval is prohibited")));
});

test("repository policy rejects Function constructor", () => {
  const prohibitedSource = ["const fn = new", " Function", "(1)"].join("");
  const failures = inspectSourcePolicy("scripts/example.mjs", prohibitedSource);

  assert.ok(
    failures.some((failure) =>
      failure.includes("Function constructor is prohibited"),
    ),
  );
});

test("repository policy rejects generated and temporary repository paths", async () => {
  const policy = await import("../scripts/repository-policy.mjs");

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
  assert.deepEqual(inspect("scripts/cache.mjs"), []);
});

test("repository policy rejects oversized tracked binary files", async () => {
  const policy = await import("../scripts/repository-policy.mjs");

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
  const formatter = await import("../scripts/format-changed.mjs");

  const managed = formatter.isFormattingManagedPath;

  assert.equal(typeof managed, "function");
  if (typeof managed !== "function") return;

  for (const path of [
    "scripts/example.mjs",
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
  const formatter = await import("../scripts/format-changed.mjs");

  const normalize = formatter.normalizeMarkdown;

  assert.equal(typeof normalize, "function");
  if (typeof normalize !== "function") return;

  const source = "| A | B |  \r\n| --- | --- |\r\n| 1 | 2 |\r\n\r\n";
  assert.equal(normalize(source), "| A | B |  \n| --- | --- |\n| 1 | 2 |\n");
});

test("docs name no retired typescript systems", () => {
  const words = new Set(["Households", "TransitFleet"]);
  const paths = ["engine/prism/city/src/households.rs", "docs/TESTING.md"];
  const inspect = (text) =>
    inspectDocumentPolicy("docs/A.md", text, words, paths);

  assert.deepEqual(
    inspect(
      "`TransitFleet::ready` and `city/src/households.rs`, see `docs/TESTING.md`.",
    ),
    [],
  );
  assert.deepEqual(inspect("`PlaneSystem` in `src/simulation/Plane.ts`."), [
    "docs/A.md names PlaneSystem, which no source has",
    "docs/A.md names src/simulation/Plane.ts, which does not exist",
  ]);
});
