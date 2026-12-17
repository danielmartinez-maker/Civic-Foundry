import test from "node:test";
import assert from "node:assert/strict";
import { constructionStageFor } from "../src/rendering/assets/ConstructionVisuals.ts";
import { PASS_A_ASSET_MANIFEST } from "../src/rendering/assets/PassAAssetManifest.ts";
import * as visuals from "../src/rendering/assets/ConstructionVisuals.ts";

const building = {
  id: "building:lot:1",
  lotId: "lot:1",
  x: 2,
  y: 3,
  zone: "residential" as const,
  definitionId: "residential_apartment",
  status: "construction" as const,
  constructionStartedTick: 100,
  completionTick: 200,
};

test("construction timing derives four presentation stages plus completion", () => {
  assert.equal(constructionStageFor(building, 100), "site");
  assert.equal(constructionStageFor(building, 120), "foundation");
  assert.equal(constructionStageFor(building, 150), "structure");
  assert.equal(constructionStageFor(building, 180), "facade");
  assert.equal(
    constructionStageFor({ ...building, status: "occupied" as const }, 220),
    "complete",
  );
});

test("only medium and high structural and facade frames carry a crane", () => {
  const sites = PASS_A_ASSET_MANIFEST.entries.filter(
    (e) => e.category === "construction",
  );
  assert.equal(
    sites.filter((e) => visuals.craneHeight(e) !== undefined).length,
    40,
  );
  for (const entry of PASS_A_ASSET_MANIFEST.entries) {
    const active =
      entry.category === "construction" &&
      ["structure", "facade"].includes(entry.constructionStage ?? "");
    assert.equal(
      visuals.craneHeight(entry),
      active && entry.intensity === "medium"
        ? 102
        : active && entry.intensity === "high"
          ? 140
          : undefined,
    );
  }
});

test("hoist lifts before traversing, lowers, and returns without leaving its frame", () => {
  const pose = (frame: number) => visuals.hoistPose(140, frame);
  assert.deepEqual(pose(0), pose(240));
  assert.ok(pose(60).drop < pose(0).drop);
  assert.equal(pose(60).x, pose(0).x);
  assert.ok(pose(120).x < pose(60).x);
  assert.ok(pose(150).drop > pose(120).drop);
  for (let i = 0; i < 240; i++) {
    const { x, y, drop } = pose(i);
    assert.ok(x >= -4 && x <= 42 && y >= -140 && y + drop + 12 < 0);
    assert.equal(y, -140 + (52 - x) / 2);
  }
});
