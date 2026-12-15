import assert from "node:assert/strict";
import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import test, { describe } from "node:test";
import {
  atlasFrameForEntry,
  normalizedSpriteAnchor,
  planManifestFrames,
  validateAssetManifest,
} from "../src/rendering/assets/AssetManifestValidation.ts";
import { AssetRegistry } from "../src/rendering/assets/AssetRegistry.ts";
import {
  type AssetManifest,
  type AssetManifestEntry,
} from "../src/rendering/assets/AssetTypes.ts";
import { constructionStageFor } from "../src/rendering/assets/ConstructionVisuals.ts";
import {
  PASS_A_ASSET_MANIFEST,
  PASS_A_BUILDING_VARIANTS,
  PASS_A_VEHICLE_FAMILIES,
  TRANSPORT_MARKER_TYPES,
} from "../src/rendering/assets/PassAAssetManifest.ts";
import {
  ROAD_EAST,
  ROAD_NORTH,
  ROAD_SOUTH,
  ROAD_WEST,
  roadConnectivityMask,
  rotateRoadMask,
} from "../src/rendering/assets/RoadAutotile.ts";
import {
  resolveVariantEntry,
  selectBuildingVariantEntry,
  selectWeightedVariantKey,
  stableHash32,
} from "../src/rendering/assets/VariantSelector.ts";
import { IsometricCamera } from "../src/rendering/isometric/IsometricCamera.ts";
import {
  DEFAULT_ISO_METRICS,
  inverseProjectPoint,
  inverseRotateWorldPoint,
  projectRotatedPoint,
  rotateWorldPoint,
} from "../src/rendering/isometric/IsometricProjection.ts";
import {
  roadCommands,
  terrainCommands,
} from "../src/rendering/passes/GroundRenderPass.ts";
import {
  objectCommands,
  staticSceneSignature,
} from "../src/rendering/passes/ObjectRenderPass.ts";
import {
  compareDepthKeys,
  makeDepthKey,
  type SpriteCommand,
} from "../src/rendering/passes/RenderOrder.ts";
import {
  mapTrafficOverlay,
  type TrafficOverlayMode,
} from "../src/rendering/TrafficOverlayLayer.ts";
import { vehicleCommands } from "../src/rendering/VehicleRenderer.ts";
import { serializeCore } from "../src/save/save.ts";
import { type Building } from "../src/simulation/buildings/BuildingSystem.ts";
import { SimulationCore } from "../src/simulation/core/SimulationCore.ts";
import { collectHudMetrics } from "../src/ui/Hud.ts";
import { inspectCell } from "../src/ui/Inspector.ts";
import { ToolController } from "../src/ui/ToolController.ts";
import {
  type TerrainCell,
  TerrainGrid,
} from "../src/world/terrain/TerrainGrid.ts";

describe("isometric-assets", () => {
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

  test("Pass A manifest validates and contains complete Tier 1 coverage", () => {
    assert.deepEqual(validateAssetManifest(PASS_A_ASSET_MANIFEST), []);
    const entries = PASS_A_ASSET_MANIFEST.entries;
    assert.equal(entries.filter((e) => e.category === "terrain").length, 8);
    assert.equal(entries.filter((e) => e.category === "road").length, 48);
    assert.equal(
      new Set(
        entries
          .filter((e) => e.category === "building")
          .map((e) => e.variantKey),
      ).size,
      27,
    );
    assert.equal(PASS_A_BUILDING_VARIANTS.length, 27);
    assert.equal(
      entries.filter((e) => e.category === "construction").length,
      12,
    );
    assert.equal(entries.filter((e) => e.category === "civic").length, 9);
    assert.equal(entries.filter((e) => e.category === "utility").length, 3);
    assert.equal(entries.filter((e) => e.category === "vegetation").length, 9);
    assert.equal(
      entries.filter((e) => e.category === "vehicle").length,
      PASS_A_VEHICLE_FAMILIES.length * 4,
    );
  });

  test("each zone and intensity has at least three building variant families", () => {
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
        assert.ok(
          keys.size >= 3,
          `${zone}/${intensity} has ${keys.size} variants`,
        );
      }
    }
  });

  test("all 16 road masks exist exactly once for each current class", () => {
    for (const roadType of ["local", "collector", "arterial"]) {
      const entries = PASS_A_ASSET_MANIFEST.entries.filter(
        (e) => e.category === "road" && e.subcategory === roadType,
      );
      assert.equal(entries.length, 16);
      assert.deepEqual(
        entries
          .map((e) =>
            Number(
              e.tags?.find((tag) => tag.startsWith("mask:"))?.split(":")[1],
            ),
          )
          .sort((a, b) => a - b),
        Array.from({ length: 16 }, (_, i) => i),
      );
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
    for (const variantKey of PASS_A_VEHICLE_FAMILIES) {
      const orientations = PASS_A_ASSET_MANIFEST.entries
        .filter((e) => e.variantKey === variantKey)
        .map((e) => e.orientation)
        .sort();
      assert.deepEqual(orientations, [0, 1, 2, 3]);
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
      transport.map((e) => e.subcategory),
      [...TRANSPORT_MARKER_TYPES],
    );
    const utilityRects = PASS_A_ASSET_MANIFEST.entries
      .filter((e) => e.atlasId === "utilities")
      .map((e) => e.sourceRect.x);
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
    assert.equal(stop?.assetId, "transport_stop_01_o0");
    assert.deepEqual(core.setIntersectionControl(6, 6, "signal"), { ok: true });
    assert.equal(
      objectCommands(core, assets, 0).find(
        (command) => command.key === "junction:6,6",
      )?.assetId,
      "transport_signal_01_o0",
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
});

describe("isometric-construction-visuals", () => {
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
});

describe("isometric-projection", () => {
  const size = { width: 40, height: 24 } as const;

  test("uses the 64x32 2:1 contract", () => {
    assert.deepEqual(DEFAULT_ISO_METRICS, { tileWidth: 64, tileHeight: 32 });
    assert.deepEqual(projectRotatedPoint(1, 0), { x: 32, y: 16 });
    assert.deepEqual(projectRotatedPoint(0, 1), { x: -32, y: 16 });
  });

  test("projection round-trips fractional points", () => {
    const p = projectRotatedPoint(7.25, 11.75);
    const world = inverseProjectPoint(p.x, p.y);
    assert.ok(Math.abs(world.x - 7.25) < 1e-9);
    assert.ok(Math.abs(world.y - 11.75) < 1e-9);
  });

  test("all quarter turns round-trip authoritative coordinates", () => {
    for (const turn of [0, 1, 2, 3] as const) {
      const r = rotateWorldPoint(6, 9, size, turn);
      assert.deepEqual(inverseRotateWorldPoint(r.x, r.y, size, turn), {
        x: 6,
        y: 9,
      });
    }
  });

  test("camera projected centers pick the same authoritative cell across rotations", () => {
    const camera = new IsometricCamera();
    const cells = [
      { x: 0, y: 0 },
      { x: 39, y: 0 },
      { x: 0, y: 23 },
      { x: 39, y: 23 },
      { x: 6, y: 9 },
    ];
    for (let turn = 0; turn < 4; turn += 1) {
      for (const cell of cells) {
        const p = camera.tileCenter(cell.x, cell.y, size);
        assert.deepEqual(camera.canvasToCell(p.x, p.y, size), cell);
      }
      camera.rotate(1);
    }
  });

  test("viewport-focused rotation keeps the focus world point at the same canvas position", () => {
    const camera = new IsometricCamera();
    const focusWorld = { x: 10, y: 15 };
    const focusCanvas = camera.worldToCanvas(focusWorld.x, focusWorld.y, size);
    camera.rotateAroundCanvasPoint(1, size, focusCanvas);
    const after = camera.worldToCanvas(focusWorld.x, focusWorld.y, size);
    assert.ok(Math.abs(after.x - focusCanvas.x) < 1e-9);
    assert.ok(Math.abs(after.y - focusCanvas.y) < 1e-9);
    assert.deepEqual(camera.canvasToCell(after.x, after.y, size), focusWorld);
  });

  test("camera rejects points outside the projected map", () => {
    const camera = new IsometricCamera();
    assert.equal(camera.canvasToCell(-1000, -1000, size), null);
  });

  test("zoom remains clamped and cursor anchored", () => {
    const camera = new IsometricCamera();
    const anchor = camera.tileCenter(6, 9, size);
    camera.zoomBy(1.12, anchor.x, anchor.y);
    const after = camera.tileCenter(6, 9, size);
    assert.ok(Math.abs(after.x - anchor.x) < 1e-9);
    assert.ok(Math.abs(after.y - anchor.y) < 1e-9);
    camera.zoomBy(100, anchor.x, anchor.y);
    assert.equal(camera.zoom, 2.5);
    camera.zoomBy(0.0001, anchor.x, anchor.y);
    assert.equal(camera.zoom, 0.45);
  });
});

describe("isometric-render-order", () => {
  test("objects sort by isometric depth then elevation then stable id", () => {
    const keys = [
      makeDepthKey("objects", 4, 2, 0, "b"),
      makeDepthKey("objects", 4, 2, 0, "a"),
      makeDepthKey("objects", 2, 1, 0, "z"),
    ].sort(compareDepthKeys);
    assert.deepEqual(
      keys.map((key) => key.stableId),
      ["z", "a", "b"],
    );
  });

  test("world compositor keeps analytical overlays above moving vehicles and selection above overlays", () => {
    const keys = [
      makeDepthKey("selection", 0, 0, 0, "selection"),
      makeDepthKey("overlays", 0, 0, 0, "overlay"),
      makeDepthKey("vehicles", 0, 0, 0, "vehicle"),
      makeDepthKey("terrain", 20, 20, 0, "terrain"),
      makeDepthKey("roads", 10, 10, 0, "road"),
    ].sort(compareDepthKeys);
    assert.deepEqual(
      keys.map((key) => key.stableId),
      ["terrain", "road", "vehicle", "overlay", "selection"],
    );
  });

  function sceneCore(): SimulationCore {
    const width = 10;
    const height = 8;
    const cells: TerrainCell[] = Array.from(
      { length: width * height },
      (_, index) => ({
        elevation: 0.5,
        water: false,
        buildable: true,
        biome: index % 7 === 3 ? "forest" : "grass",
      }),
    );
    const core = new SimulationCore({
      terrain: new TerrainGrid(width, height, cells),
      seed: 77,
      startingFunds: 1_000_000,
    });
    core.clock.setSpeed(0);
    assert.equal(
      core.buildRoad(
        [
          { x: 1, y: 4 },
          { x: 2, y: 4 },
          { x: 3, y: 4 },
          { x: 4, y: 4 },
        ],
        "local",
      ).ok,
      true,
    );
    core.paintZone(
      [
        { x: 2, y: 3 },
        { x: 3, y: 3 },
      ],
      "residential",
    );
    core.buildings.restore([
      {
        id: "b:occupied",
        lotId: "lot:a",
        x: 2,
        y: 3,
        zone: "residential",
        definitionId: "residential_apartment",
        status: "occupied",
        constructionStartedTick: 0,
        completionTick: 0,
      },
      {
        id: "b:construction",
        lotId: "lot:b",
        x: 3,
        y: 3,
        zone: "residential",
        definitionId: "residential_apartment",
        status: "construction",
        constructionStartedTick: 0,
        completionTick: 100,
      },
    ]);
    assert.equal(core.placeServiceFacility("fire_station", 4, 5).ok, true);
    assert.equal(core.placeUtility("power", 1, 5).ok, true);
    return core;
  }

  const catalog = new AssetRegistry(PASS_A_ASSET_MANIFEST);
  const manifestIds = new Set(
    PASS_A_ASSET_MANIFEST.entries.map((entry) => entry.assetId),
  );

  function assertDepthSorted(commands: readonly SpriteCommand[]): void {
    for (let i = 1; i < commands.length; i += 1)
      assert.ok(
        compareDepthKeys(commands[i - 1]!.depth, commands[i]!.depth) <= 0,
        `out of order at ${i}`,
      );
  }

  test("GPU/Canvas sprite command builders resolve manifest art in deterministic depth order", () => {
    const core = sceneCore();
    const before = JSON.stringify(serializeCore(core));
    for (const turn of [0, 1, 2, 3] as const) {
      const terrain = terrainCommands(core, catalog, turn);
      const roads = roadCommands(core, turn);
      const objects = objectCommands(core, catalog, turn);
      assert.equal(terrain.length, 80);
      assert.equal(roads.length, 4);
      for (const list of [terrain, roads, objects]) {
        assertDepthSorted(list);
        assert.deepEqual(
          list.filter((command) => !manifestIds.has(command.assetId)),
          [],
        );
        assert.equal(
          new Set(list.map((command) => command.key)).size,
          list.length,
        );
      }
      assert.deepEqual(
        objectCommands(core, catalog, turn),
        objects,
        "rebuilding is deterministic",
      );
      const construction = objects.find(
        (command) => command.key === "building:b:construction",
      );
      assert.match(construction?.assetId ?? "", /^construction_/);
      assert.equal(
        construction?.depth.layerRank,
        5,
        "construction draws above objects",
      );
      assert.ok(objects.some((command) => command.key.startsWith("civic:")));
      assert.ok(objects.some((command) => command.key.startsWith("utility:")));
      const occupiedCells = new Set(
        [...core.roads.list(), ...core.buildings.list()].map(
          (item) => `${item.x},${item.y}`,
        ),
      );
      for (const tree of objects.filter((command) =>
        command.key.startsWith("tree:"),
      ))
        assert.ok(!occupiedCells.has(`${tree.x},${tree.y}`));
      assert.deepEqual(vehicleCommands(core, catalog, turn), []);
    }
    assert.equal(
      JSON.stringify(serializeCore(core)),
      before,
      "command building never mutates simulation state",
    );
  });

  test("camera rotation changes road masks and draw order but never the building variant family", () => {
    const core = sceneCore();
    const end0 = roadCommands(core, 0).find(
      (command) => command.key === "road:1,4",
    )!;
    const end1 = roadCommands(core, 1).find(
      (command) => command.key === "road:1,4",
    )!;
    assert.equal(end0.assetId, "road_local_mask_02");
    assert.equal(end1.assetId, "road_local_mask_04");
    const family = (turn: 0 | 1 | 2 | 3) =>
      objectCommands(core, catalog, turn)
        .find((command) => command.key === "building:b:occupied")!
        .assetId.replace(/_o\d$/, "");
    assert.equal(family(0), family(1));
    assert.equal(family(0), family(3));
    const order = (turn: 0 | 1 | 2 | 3) =>
      objectCommands(core, catalog, turn)
        .map((command) => command.key)
        .join();
    assert.notEqual(order(0), order(2));
  });

  test("static scene signature tracks content and rotation but not repeated reads", () => {
    const core = sceneCore();
    const first = staticSceneSignature(core, 0);
    assert.equal(staticSceneSignature(core, 0), first);
    assert.notEqual(staticSceneSignature(core, 1), first);
    core.buildRoad([{ x: 6, y: 1 }], "collector");
    assert.notEqual(staticSceneSignature(core, 0), first);
  });
});

describe("isometric-road-autotile", () => {
  const roads = new Set(["2,2", "2,1", "3,2", "2,3"]);
  const lookup = (x: number, y: number) =>
    roads.has(`${x},${y}`) ? ("local" as const) : undefined;

  test("derives topology mask", () => {
    assert.equal(
      roadConnectivityMask(2, 2, lookup),
      ROAD_NORTH | ROAD_EAST | ROAD_SOUTH,
    );
  });

  test("camera rotation rotates mask bits", () => {
    assert.equal(rotateRoadMask(ROAD_NORTH, 1), ROAD_EAST);
    assert.equal(
      rotateRoadMask(ROAD_NORTH | ROAD_EAST, 2),
      ROAD_SOUTH | ROAD_WEST,
    );
  });

  test("all masks survive four quarter-turns", () => {
    for (let mask = 0; mask < 16; mask += 1) {
      let rotated = mask;
      for (let i = 0; i < 4; i += 1) rotated = rotateRoadMask(rotated, 1);
      assert.equal(rotated, mask);
    }
  });
});

describe("isometric-strip-types-compat", () => {
  function TypeScriptFiles(root: string): string[] {
    const files: string[] = [];
    for (const entry of readdirSync(root, { withFileTypes: true })) {
      const path = join(root, entry.name);
      if (entry.isDirectory()) files.push(...TypeScriptFiles(path));
      else if (entry.isFile() && entry.name.endsWith(".ts")) files.push(path);
    }
    return files.sort();
  }

  test("rendering sources remain compatible with Node strip-types execution", () => {
    const offenders = TypeScriptFiles("src/rendering").filter((path) => {
      const source = readFileSync(path, "utf8");
      return /constructor\s*\([^)]*\b(?:private|protected|public)\b[^)]*\)/s.test(
        source,
      );
    });

    assert.deepEqual(
      offenders,
      [],
      "Node --experimental-strip-types cannot execute TypeScript constructor parameter properties",
    );
  });
});

describe("isometric-variant-selection", () => {
  const variants = [
    { variantKey: "house-a", weight: 1 },
    { variantKey: "house-b", weight: 1 },
    { variantKey: "house-c", weight: 1 },
  ] as const;

  test("stable hash and weighted choice are deterministic and distributed", () => {
    assert.equal(
      stableHash32("building:lot-8"),
      stableHash32("building:lot-8"),
    );
    const chosen = selectWeightedVariantKey("building:lot-8", variants);
    assert.equal(chosen, selectWeightedVariantKey("building:lot-8", variants));
    const selected = new Set(
      Array.from({ length: 100 }, (_, i) =>
        selectWeightedVariantKey(`building:${i}`, variants),
      ),
    );
    assert.deepEqual([...selected].sort(), ["house-a", "house-b", "house-c"]);
  });

  test("orientation resolution preserves a selected family and symmetric fallback", () => {
    const entries: AssetManifestEntry[] = [0, 1, 2, 3].map((orientation) => ({
      assetId: `house-a-o${orientation}`,
      variantKey: "house-a",
      atlasId: "buildings",
      sourceRect: { x: 0, y: 0, width: 128, height: 128 },
      footprint: { width: 1, height: 1 },
      anchor: { x: 64, y: 96 },
      category: "building",
      orientation: orientation as 0 | 1 | 2 | 3,
    }));
    for (const orientation of [0, 1, 2, 3] as const)
      assert.equal(
        resolveVariantEntry(entries, "house-a", orientation)?.variantKey,
        "house-a",
      );
    const symmetric: AssetManifestEntry = {
      ...entries[0]!,
      assetId: "tree-a-o0",
      variantKey: "tree-a",
      tags: ["symmetric"],
    };
    assert.equal(
      resolveVariantEntry([symmetric], "tree-a", 3)?.assetId,
      "tree-a-o0",
    );
  });

  test("building visual identity is stable across camera rotation", () => {
    const entries = PASS_A_ASSET_MANIFEST.entries.filter(
      (e) => e.category === "building",
    );
    const building: Building = {
      id: "building:lot:8",
      lotId: "lot:8",
      x: 8,
      y: 4,
      zone: "residential",
      definitionId: "residential_rowhouse",
      status: "occupied",
      constructionStartedTick: 0,
      completionTick: 70,
    };
    const keys = ([0, 1, 2, 3] as const).map(
      (orientation) =>
        selectBuildingVariantEntry(building, orientation, entries)?.variantKey,
    );
    assert.ok(keys[0]);
    assert.deepEqual(keys, [keys[0], keys[0], keys[0], keys[0]]);
  });

  test("dense residential selection uses all three variants and remains repeatable", () => {
    const entries = PASS_A_ASSET_MANIFEST.entries.filter(
      (e) => e.category === "building",
    );
    const run = () =>
      Array.from({ length: 144 }, (_, i) => {
        const building: Building = {
          id: `building:lot:${i}`,
          lotId: `lot:${i}`,
          x: i % 12,
          y: Math.floor(i / 12),
          zone: "residential",
          definitionId: "residential_cottage",
          status: "occupied",
          constructionStartedTick: 0,
          completionTick: 50,
        };
        return selectBuildingVariantEntry(building, 0, entries)?.variantKey;
      });
    const first = run();
    const second = run();
    assert.deepEqual(first, second);
    assert.equal(new Set(first).size, 3);
  });
});

describe("presentation-contract", () => {
  function flatTerrain(width = 24, height = 14): TerrainGrid {
    const cells: TerrainCell[] = Array.from({ length: width * height }, () => ({
      elevation: 0.5,
      water: false,
      buildable: true,
      biome: "grass" as const,
    }));
    return new TerrainGrid(width, height, cells);
  }

  function managedCore(): SimulationCore {
    const core = new SimulationCore({
      terrain: flatTerrain(),
      startingFunds: 300_000,
      seed: 73,
    });
    core.buildRoad(
      Array.from({ length: 18 }, (_, i) => ({ x: i + 2, y: 7 })),
      "collector",
    );
    core.paintZone(
      [
        { x: 3, y: 6 },
        { x: 4, y: 6 },
        { x: 5, y: 6 },
      ],
      "residential",
    );
    core.paintZone(
      [
        { x: 10, y: 6 },
        { x: 11, y: 6 },
      ],
      "commercial",
    );
    core.paintZone(
      [
        { x: 15, y: 6 },
        { x: 16, y: 6 },
      ],
      "industrial",
    );
    assert.equal(core.placeUtility("power", 4, 8).ok, true);
    assert.equal(core.placeUtility("water", 9, 8).ok, true);
    assert.equal(core.placeUtility("landfill", 14, 8).ok, true);
    core.step(500);
    return core;
  }

  test("HUD metrics mirror authoritative simulation snapshots", () => {
    const core = managedCore();
    const metrics = collectHudMetrics(core);
    assert.equal(metrics.treasury, core.treasury.balance);
    assert.equal(metrics.population, core.population.population);
    assert.equal(metrics.employed, core.employmentSnapshot.employed);
    assert.equal(metrics.jobs, core.employmentSnapshot.totalJobs);
    assert.equal(metrics.powerRatio, core.utilitySnapshot.power.serviceRatio);
    assert.equal(metrics.waterRatio, core.utilitySnapshot.water.serviceRatio);
    assert.equal(metrics.garbageRatio, core.garbageSnapshot.serviceRatio);
    assert.equal(
      metrics.activeVehicles,
      core.trafficSnapshot.activeVehicleCount,
    );
    assert.equal(metrics.congestionIndex, core.trafficSnapshot.congestionIndex);
    assert.equal(
      metrics.jobAccessibility,
      core.trafficSnapshot.jobAccessibility,
    );
    assert.deepEqual(metrics.taxRates, core.taxes.getRates());
  });

  test("cell inspector explains road and building state from authoritative systems", () => {
    const core = managedCore();
    const road = inspectCell(core, 8, 7);
    assert.equal(road.kind, "road");
    assert.match(road.title, /collector/i);
    assert.ok(road.lines.some((line) => /capacity/i.test(line)));
    assert.ok(road.lines.some((line) => /congestion/i.test(line)));

    const building = core.buildings
      .occupied()
      .find((item) => item.zone === "residential");
    assert.ok(building);
    const inspected = inspectCell(core, building.x, building.y);
    assert.equal(inspected.kind, "building");
    assert.ok(inspected.lines.some((line) => /power/i.test(line)));
    assert.ok(inspected.lines.some((line) => /water/i.test(line)));
  });

  test("traffic overlay mapping is deterministic and mode-specific", () => {
    const core = managedCore();
    const modes: TrafficOverlayMode[] = [
      "congestion",
      "speed",
      "volume",
      "bottlenecks",
    ];
    for (const mode of modes) {
      const snapshot = mapTrafficOverlay(
        core.transportationGraph,
        core.traffic.edgeMetrics,
        core.trafficSnapshot,
        mode,
      );
      assert.equal(snapshot.mode, mode);
      assert.equal(
        snapshot.edges.length,
        core.transportationGraph.edges.length,
      );
      assert.ok(snapshot.legend.length > 0);
      assert.ok(
        snapshot.edges.every(
          (edge) => Number.isFinite(edge.value) && edge.value >= 0,
        ),
      );
    }
  });

  test("tool controller routes player mutations through SimulationCore and bulldoze refreshes city geometry", () => {
    const core = new SimulationCore({
      terrain: flatTerrain(12, 10),
      startingFunds: 100_000,
      seed: 9,
    });
    const tools = new ToolController();
    tools.setTool("road-collector");
    const built = tools.applyPath(core, [
      { x: 2, y: 5 },
      { x: 3, y: 5 },
      { x: 4, y: 5 },
    ]);
    assert.equal(built.ok, true);
    assert.equal(core.roads.list().length, 3);
    tools.setTool("zone-residential");
    assert.equal(tools.applyCell(core, 3, 4).ok, true);
    assert.equal(core.zoning.get(3, 4), "residential");
    tools.setTool("bulldoze");
    assert.equal(tools.applyCell(core, 3, 5).ok, true);
    assert.equal(core.roads.has(3, 5), false);
  });
});

describe("world-presentation-contract", () => {
  const worldRenderer = readFileSync(
    new URL("../src/rendering/WorldRenderer.ts", import.meta.url),
    "utf8",
  );
  const groundPass = readFileSync(
    new URL("../src/rendering/passes/GroundRenderPass.ts", import.meta.url),
    "utf8",
  );

  test("presentation remains read-only and terrain-facade driven for world sizing and ground art", () => {
    assert.match(worldRenderer, /worldSize\(core\)/);
    assert.match(groundPass, /core\.terrain\.width/);
    assert.match(groundPass, /core\.terrain\.height/);
    assert.match(groundPass, /core\.terrain\.get\(x, y\)/);
    const source = `${worldRenderer}\n${groundPass}`;
    for (const forbidden of [
      "runDesignStorm(",
      "serializeCore(",
      "hydrateCore(",
      "world.runDesignStorm(",
      "world.snapshotAuthoritative(",
    ]) {
      assert.equal(
        source.includes(forbidden),
        false,
        `renderer must not call mutation/save API: ${forbidden}`,
      );
    }
  });
});
