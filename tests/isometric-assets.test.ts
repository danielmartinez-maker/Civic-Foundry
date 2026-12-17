import test from "node:test";
import assert from "node:assert/strict";
import {
  atlasFrameForEntry,
  normalizedSpriteAnchor,
  planManifestFrames,
  validateAssetManifest,
} from "../src/rendering/assets/AssetManifestValidation.ts";
import { AssetRegistry } from "../src/rendering/assets/AssetRegistry.ts";
import {
  artVariantKey,
  PASS_A_ASSET_MANIFEST,
  PASS_A_BUILDING_VARIANTS,
  PASS_A_STYLE_COUNT,
  PASS_A_VEHICLE_FAMILIES,
  TRANSPORT_MARKER_TYPES,
} from "../src/rendering/assets/PassAAssetManifest.ts";
import { SimulationCore } from "../src/simulation/core/SimulationCore.ts";
import {
  objectCommands,
  staticSceneSignature,
} from "../src/rendering/passes/ObjectRenderPass.ts";
import type { AssetManifest } from "../src/rendering/assets/AssetTypes.ts";

function validManifest(): AssetManifest {
  return {
    schemaVersion: 1,
    atlases: [{ atlasId: "a", url: "./a.png", width: 128, height: 64 }],
    entries: [
      {
        assetId: "terrain_grass_01",
        variantKey: "terrain_grass_01",
        atlasId: "a",
        sourceRect: { x: 0, y: 0, width: 128, height: 64 },
        footprint: { width: 1, height: 1 },
        anchor: { x: 64, y: 32 },
        category: "terrain",
        subcategory: "grass",
        orientation: 0,
        weight: 1,
        tags: ["symmetric"],
      },
    ],
  };
}

test("valid manifest has no validation errors", () =>
  assert.deepEqual(validateAssetManifest(validManifest()), []));

test("transient atlas-not-ready fallback does not pollute diagnostics", () => {
  const registry = new AssetRegistry(validManifest());
  assert.equal(registry.resolveAssetId("terrain_grass_01").kind, "fallback");
  assert.deepEqual(registry.diagnostics(), []);
});

test("manifest validation reports duplicate IDs and invalid geometry", () => {
  const base = validManifest();
  const entry = base.entries[0]!;
  const manifest: AssetManifest = {
    ...base,
    entries: [
      entry,
      {
        ...entry,
        sourceRect: { x: 120, y: 0, width: 128, height: 64 },
        weight: 0,
      },
    ],
  };
  const errors = validateAssetManifest(manifest).join("\n");
  assert.match(errors, /duplicate assetId/);
  assert.match(errors, /sourceRect exceeds atlas/);
  assert.match(errors, /weight must be positive/);
});

test("expanded atlas contains at least ten visual families per original family and unique slots", () => {
  const { entries } = PASS_A_ASSET_MANIFEST;
  assert.equal(entries.length, 2150);
  assert.equal(new Set(entries.map((entry) => entry.variantKey)).size, 1610);
  const slots = entries.map(
    ({ atlasId, sourceRect: { x, y } }) => `${atlasId}:${x}:${y}`,
  );
  assert.equal(new Set(slots).size, slots.length);
});

test("Pass A manifest validates and contains complete Tier 1 coverage", () => {
  assert.deepEqual(validateAssetManifest(PASS_A_ASSET_MANIFEST), []);
  const entries = PASS_A_ASSET_MANIFEST.entries;
  assert.equal(PASS_A_BUILDING_VARIANTS.length, 27);
  const baseCounts = {
    terrain: 8,
    road: 64,
    building: 27,
    construction: 12,
    civic: 9,
    utility: 3,
    transport: 4,
    vegetation: 9,
    "street-furniture": 3,
    vehicle: PASS_A_VEHICLE_FAMILIES.length * 4,
  };
  for (const [category, baseFrames] of Object.entries(baseCounts)) {
    assert.equal(
      entries.filter((entry) => entry.category === category).length,
      baseFrames * PASS_A_STYLE_COUNT,
      category,
    );
  }
});

test("pocket recreation variants stay on the end of the vegetation atlas", () => {
  const entries = PASS_A_ASSET_MANIFEST.entries.filter(
    (e) => e.category === "recreation",
  );
  assert.equal(entries.length, 40);
  for (const [i, entry] of entries.entries()) {
    assert.equal(entry.atlasId, "vegetation");
    assert.deepEqual(entry.sourceRect, {
      x: (i % 10) * 96,
      y: (12 + Math.floor(i / 10)) * 160,
      width: 96,
      height: 160,
    });
    assert.deepEqual(entry.anchor, { x: 48, y: 144 });
  }
});

test("each zone and intensity has 30 building variant families", () => {
  for (const zone of ["residential", "commercial", "industrial"] as const) {
    for (const intensity of ["low", "medium", "high"] as const) {
      const keys = new Set(
        PASS_A_ASSET_MANIFEST.entries
          .filter(
            (e) =>
              e.category === "building" &&
              e.zone === zone &&
              e.intensity === intensity,
          )
          .map((e) => e.variantKey),
      );
      assert.equal(keys.size, 30, `${zone}/${intensity}`);
    }
  }
});

test("all 16 road masks are available in ten styles for every road class", () => {
  for (const roadType of ["local", "collector", "arterial", "highway"]) {
    const entries = PASS_A_ASSET_MANIFEST.entries.filter(
      (e) => e.category === "road" && e.subcategory === roadType,
    );
    for (let mask = 0; mask < 16; mask++) {
      assert.equal(
        entries.filter((entry) => entry.tags?.includes(`mask:${mask}`)).length,
        PASS_A_STYLE_COUNT,
      );
    }
  }
});

test("required civic, utility, and vehicle families resolve in the manifest", () => {
  for (const type of [
    "fire_station",
    "police_station",
    "clinic",
    "elementary_school",
    "landfill",
    "recycling_center",
    "hospital",
    "bus_depot",
    "rail_yard",
  ])
    assert.ok(
      PASS_A_ASSET_MANIFEST.entries.some(
        (e) => e.category === "civic" && e.subcategory === type,
      ),
    );
  for (const type of ["power", "water", "landfill"])
    assert.ok(
      PASS_A_ASSET_MANIFEST.entries.some(
        (e) => e.category === "utility" && e.subcategory === type,
      ),
    );
  for (const base of PASS_A_VEHICLE_FAMILIES) {
    for (let style = 0; style < PASS_A_STYLE_COUNT; style++) {
      const key = artVariantKey(base, style);
      const orientations = PASS_A_ASSET_MANIFEST.entries
        .filter((e) => e.variantKey === key)
        .map((e) => e.orientation)
        .sort();
      assert.deepEqual(orientations, [0, 1, 2, 3], key);
    }
  }
});

test("atlas frame planning maps every Pass A entry to an in-bounds sub-rectangle with its anchor", () => {
  const plan = planManifestFrames(PASS_A_ASSET_MANIFEST);
  assert.deepEqual(plan.errors, []);
  assert.equal(plan.frames.size, PASS_A_ASSET_MANIFEST.entries.length);
  const road = plan.frames.get("road_collector_mask_05");
  assert.deepEqual(road, {
    atlasId: "roads",
    frame: { x: 5 * 128, y: 64, width: 128, height: 64 },
    anchor: { x: 0.5, y: 0.5 },
  });
  const vehicle = plan.frames.get("vehicle_suv_01_o3");
  assert.deepEqual(vehicle?.frame, {
    x: (1 * 4 + 3) * 80,
    y: 0,
    width: 80,
    height: 64,
  });
  assert.deepEqual(vehicle?.anchor, { x: 40 / 80, y: 43 / 64 });
  const building = PASS_A_ASSET_MANIFEST.entries.find(
    (entry) => entry.category === "building",
  )!;
  assert.deepEqual(normalizedSpriteAnchor(building), {
    x: 64 / 128,
    y: 160 / 192,
  });
});

test("atlas frame planning reports out-of-bounds, degenerate and orphaned frames", () => {
  const base = validManifest();
  const entry = base.entries[0]!;
  assert.match(
    String(
      atlasFrameForEntry(
        { ...entry, sourceRect: { x: 64, y: 0, width: 128, height: 64 } },
        base.atlases[0]!,
      ),
    ),
    /exceeds atlas a/,
  );
  assert.match(
    String(
      atlasFrameForEntry(
        { ...entry, sourceRect: { x: 0, y: 0, width: 0, height: 64 } },
        base.atlases[0]!,
      ),
    ),
    /invalid source rect/,
  );
  const plan = planManifestFrames({
    ...base,
    entries: [entry, { ...entry, assetId: "orphan", atlasId: "missing" }],
  });
  assert.deepEqual(plan.errors, ["orphan: unknown atlas missing"]);
  assert.equal(plan.frames.size, 1);
});

test("3R transport props live in free utilities-atlas slots and mark junctions and crashes", () => {
  const utilities = PASS_A_ASSET_MANIFEST.atlases.find(
    (atlas) => atlas.atlasId === "utilities",
  )!;
  const transport = PASS_A_ASSET_MANIFEST.entries.filter(
    (e) => e.category === "transport",
  );
  assert.deepEqual(
    [...new Set(transport.map((e) => e.subcategory))],
    [...TRANSPORT_MARKER_TYPES],
  );
  const utilityRects = PASS_A_ASSET_MANIFEST.entries
    .filter((e) => e.atlasId === "utilities")
    .map(({ sourceRect: { x, y } }) => `${x}:${y}`);
  assert.equal(
    new Set(utilityRects).size,
    utilityRects.length,
    "utilities atlas slots must not overlap",
  );
  for (const entry of transport)
    assert.ok(entry.sourceRect.x + entry.sourceRect.width <= utilities.width);

  const core = new SimulationCore({
    width: 12,
    height: 12,
    seed: 3,
    startingFunds: 1_000_000,
  });
  core.buildRoad(
    Array.from({ length: 12 }, (_, x) => ({ x, y: 6 })),
    "collector",
  );
  core.buildRoad(
    Array.from({ length: 12 }, (_, y) => ({ x: 6, y })),
    "collector",
  );
  const assets = new AssetRegistry(PASS_A_ASSET_MANIFEST);
  const before = staticSceneSignature(core, 0);
  const stop = objectCommands(core, assets, 0).find(
    (command) => command.key === "junction:6,6",
  );
  assert.match(stop?.assetId ?? "", /^transport_stop_01(?:_v\d{2})?_o0$/);
  assert.deepEqual(core.setIntersectionControl(6, 6, "signal"), { ok: true });
  assert.match(
    objectCommands(core, assets, 0).find(
      (command) => command.key === "junction:6,6",
    )?.assetId ?? "",
    /^transport_signal_01(?:_v\d{2})?_o0$/,
  );
  assert.notEqual(
    staticSceneSignature(core, 0),
    before,
    "control changes must rebuild the retained object layer",
  );
  assert.equal(
    core.setIntersectionControl(2, 6, "signal").ok,
    false,
    "mid-block cells are not intersections",
  );
});

test("atlas descriptors require finite integral dimensions and local PNG URLs", () => {
  const base = validManifest();
  const atlas = base.atlases[0]!;
  const errors = validateAssetManifest({
    ...base,
    atlases: [
      {
        ...atlas,
        width: Number.POSITIVE_INFINITY,
        url: "https://example.org/unsafe.png",
      },
    ],
  }).join("\n");
  assert.match(errors, /atlas a dimensions must be finite positive integers/);
  assert.match(errors, /atlas a URL must be a local PNG path/);

  const traversal = validateAssetManifest({
    ...base,
    atlases: [{ ...atlas, url: "../private/other.png" }],
  }).join("\n");
  assert.match(traversal, /atlas a URL must be a local PNG path/);
});

test("atlas frame geometry requires integral pixels and anchors inside sprite bounds", () => {
  const base = validManifest();
  const entry = base.entries[0]!;
  const broken = {
    ...entry,
    sourceRect: { x: 0.5, y: 0, width: 128, height: 64 },
    anchor: { x: 129, y: 32 },
    footprint: { width: 1.5, height: 1 },
  };
  const errors = validateAssetManifest({ ...base, entries: [broken] }).join(
    "\n",
  );
  assert.match(
    errors,
    /asset terrain_grass_01 sourceRect must use non-negative integer pixels/,
  );
  assert.match(
    errors,
    /asset terrain_grass_01 footprint must use positive integer cells/,
  );
  assert.match(
    errors,
    /asset terrain_grass_01 anchor must lie inside the sourceRect/,
  );
  assert.match(
    String(atlasFrameForEntry(broken, base.atlases[0]!)),
    /invalid source rect/,
  );
});

test("overlapping atlas frames are rejected rather than silently drawn over each other", () => {
  const base = validManifest();
  const entry = base.entries[0]!;
  const second = {
    ...entry,
    assetId: "terrain_grass_02",
    variantKey: "terrain_grass_02",
    sourceRect: { x: 32, y: 0, width: 64, height: 64 },
  };
  const errors = validateAssetManifest({ ...base, entries: [entry, second] });
  assert.ok(
    errors.some((error) =>
      /terrain_grass_02.*overlaps.*terrain_grass_01/.test(error),
    ),
    errors.join("\n"),
  );
  const registry = new AssetRegistry({ ...base, entries: [entry, second] });
  assert.equal(registry.resolveAssetId(entry.assetId).kind, "fallback");
  assert.equal(registry.resolveAssetId(second.assetId).kind, "fallback");
});

test("Blender transport projection keeps every runtime heading and all current stock style slots", async () => {
  const { readFileSync } = await import("node:fs");
  const catalog = JSON.parse(
    readFileSync(
      new URL("../tools/blender_transport_paths.json", import.meta.url),
      "utf8",
    ),
  ) as {
    frame_anchor: number[];
    slots: Record<string, string[]>;
    designs: Record<string, { input_sha256: string }[]>;
  };
  assert.deepEqual(catalog.frame_anchor, [40, 43]);
  assert.deepEqual(
    Object.keys(catalog.slots).sort(),
    [
      "brt",
      "bus",
      "box_truck",
      "delivery_van",
      "freight_truck",
      "sedan",
      "suv",
      "tram",
    ].sort(),
  );
  for (const [family, designs] of Object.entries(catalog.slots)) {
    assert.equal(designs.length, PASS_A_STYLE_COUNT, family);
    assert.ok(new Set(designs).size >= 4, family);
    for (const [style, name] of designs.entries()) {
      assert.equal(catalog.designs[name]?.length, 4);
      assert.ok(
        catalog.designs[name]?.every((v) =>
          /^[0-9a-f]{64}$/.test(v.input_sha256),
        ),
      );
      const key = artVariantKey(`vehicle_${family}_01`, style);
      const cells = PASS_A_ASSET_MANIFEST.entries.filter(
        (e) => e.variantKey === key,
      );
      assert.deepEqual(
        cells.map((e) => e.orientation).sort(),
        [0, 1, 2, 3],
        key,
      );
    }
  }
});

test("street animation covers ten distinct poses per mode and direction after the original fleet", () => {
  const actors = PASS_A_ASSET_MANIFEST.entries.filter(
    (e) => e.category === "street-actor",
  );
  assert.equal(actors.length, 240);
  for (const outfit of [0, 1, 2])
    for (const mode of ["walk", "cycle"])
      for (let turn = 0; turn < 4; turn++) {
        for (let frame = 0; frame < 10; frame++) {
          const entry = actors.find(
            (e) => e.assetId === `street_${mode}_${outfit}_${frame}_o${turn}`,
          );
          assert.ok(
            entry && entry.orientation === turn && entry.sourceRect.y >= 640,
          );
        }
      }
});
