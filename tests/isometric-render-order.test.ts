import test from "node:test";
import assert from "node:assert/strict";
import {
  compareDepthKeys,
  makeDepthKey,
  type SpriteCommand,
} from "../src/rendering/passes/RenderOrder.ts";
import {
  roadCommands,
  terrainCommands,
} from "../src/rendering/passes/GroundRenderPass.ts";
import {
  lotCommands,
  ObjectCommandMemory,
  objectCommands,
  shadowCommands,
  recreationZoningSignature,
  staticSceneSignature,
} from "../src/rendering/passes/ObjectRenderPass.ts";
import { vehicleCommands } from "../src/rendering/VehicleRenderer.ts";
import { AssetRegistry } from "../src/rendering/assets/AssetRegistry.ts";
import { PASS_A_ASSET_MANIFEST } from "../src/rendering/assets/PassAAssetManifest.ts";
import { SimulationCore } from "../src/simulation/core/SimulationCore.ts";
import {
  TerrainGrid,
  type TerrainCell,
} from "../src/world/terrain/TerrainGrid.ts";
import { serializeCore } from "../src/save/save.ts";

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
  assert.match(end0.assetId, /^road_local_mask_02(?:_v\d{2})?$/);
  assert.equal(end1.assetId, end0.assetId.replace("_mask_02", "_mask_04"));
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

test("rendered homes face their street however the camera is turned", () => {
  // Which way each cell looks: south, west, north and east, as `_o0` to `_o3`.
  const homes = [
    { x: 4, y: 3, side: 0 },
    { x: 5, y: 4, side: 1 },
    { x: 4, y: 5, side: 2 },
    { x: 3, y: 4, side: 3 },
    { x: 8, y: 7, side: 0 },
  ];
  const core = new SimulationCore({
    terrain: new TerrainGrid(
      10,
      8,
      Array.from({ length: 80 }, () => ({
        elevation: 0.5,
        water: false,
        buildable: true,
        biome: "grass",
      })),
    ),
    startingFunds: 1_000_000,
  });
  assert.ok(core.buildRoad([{ x: 4, y: 4 }], "local").ok);
  core.buildings.restore(
    homes.map(({ x, y }) => ({
      id: `b:${x},${y}`,
      lotId: `lot:${x},${y}`,
      x,
      y,
      zone: "residential",
      definitionId: "residential_cottage",
      status: "occupied",
      constructionStartedTick: 0,
      completionTick: 0,
    })),
  );
  for (const turn of [0, 1, 2, 3] as const) {
    const objects = objectCommands(core, catalog, turn);
    const lots = lotCommands(objects, catalog);
    const shadows = shadowCommands(objects, catalog);
    for (const { x, y, side } of homes) {
      const key = `building:b:${x},${y}`;
      const home = objects.find((command) => command.key === key)!;
      assert.match(home.assetId, new RegExp(`_o${(side + turn) % 4}$`));
      const under = [lots, shadows].map(
        (commands) => commands.find((command) => command.key === key)?.assetId,
      );
      assert.deepEqual(under, [
        `lot_${home.assetId}`,
        `shadow_${home.assetId}`,
      ]);
    }
    assert.equal(lots.length, homes.length);
    for (const command of [...lots, ...shadows])
      assert.ok(manifestIds.has(command.assetId), command.assetId);
  }
});

test("static scene signature tracks content and rotation but not repeated reads", () => {
  const core = sceneCore();
  const first = staticSceneSignature(core, 0);
  assert.equal(staticSceneSignature(core, 0), first);
  assert.notEqual(staticSceneSignature(core, 1), first);
  core.buildRoad([{ x: 6, y: 1 }], "collector");
  assert.notEqual(staticSceneSignature(core, 0), first);
});

test("vehicle animation advances at a 60 Hz clock without changing simulation timing", async () => {
  const { vehicleMotionFrame } =
    await import("../src/rendering/assets/VehicleVisuals.ts");
  assert.equal(typeof vehicleMotionFrame, "function");
  assert.deepEqual(
    [0, 15, 17, 33, 34, 100].map((ms) => vehicleMotionFrame(ms, 100, false)),
    [0, 0, 1 / 6, 1 / 6, 2 / 6, 1],
  );
  assert.equal(vehicleMotionFrame(50, 50, false), 1);
  assert.equal(vehicleMotionFrame(8, 100, true), 1);
  assert.equal(vehicleMotionFrame(1, 0, false), 1);
});

test("freight and surface transit art may derive a stable look from the originating firm or line", async () => {
  const {
    freightVehicleVariantKey,
    transitVehicleVariantKey,
    traveledVehicleProgress,
  } = await import("../src/rendering/assets/VehicleVisuals.ts");
  const identicalFreight = Array.from({ length: 20 }, (_, i) =>
    freightVehicleVariantKey(`freight:${i}`, 4, "firm:glass"),
  );
  assert.equal(new Set(identicalFreight).size, 1);
  const identicalTransit = Array.from({ length: 20 }, (_, i) =>
    transitVehicleVariantKey("brt", `unit:${i}`, "line:green"),
  );
  assert.equal(new Set(identicalTransit).size, 1);
  assert.equal(transitVehicleVariantKey("metro", "unit:1", "line:metro"), null);
  assert.ok(traveledVehicleProgress(0.5, "pullAway") < 0.5);
  assert.ok(traveledVehicleProgress(0.5, "brake") > 0.5);
  assert.equal(traveledVehicleProgress(0, "brake"), 0);
  assert.equal(traveledVehicleProgress(1, "pullAway"), 1);
});

test("Blender street furniture appears only on unoccupied roadside grass and is stable across rotation", () => {
  const width = 40;
  const height = 24;
  const cells: TerrainCell[] = Array.from({ length: width * height }, () => ({
    elevation: 0.5,
    water: false,
    buildable: true,
    biome: "grass",
  }));
  const core = new SimulationCore({
    terrain: new TerrainGrid(width, height, cells),
    startingFunds: 1_000_000,
  });
  assert.equal(
    core.buildRoad(
      Array.from({ length: 30 }, (_, i) => ({ x: i + 3, y: 12 })),
      "local",
    ).ok,
    true,
  );
  const registry = new AssetRegistry(PASS_A_ASSET_MANIFEST);
  const before = JSON.stringify(serializeCore(core));
  const furniture = (turn: 0 | 1 | 2 | 3) =>
    objectCommands(core, registry, turn)
      .filter((c) => c.key.startsWith("furniture:"))
      .map(({ key, assetId, x, y }) => ({ key, assetId, x, y }))
      .sort((a, b) => a.key.localeCompare(b.key));
  const first = furniture(0);
  assert.ok(first.length >= 3);
  for (const c of first) {
    assert.match(
      c.assetId,
      /^street_(planter|recycling|bollard)_01(?:_v\d{2})?_o0$/,
    );
    assert.equal(Math.abs(c.y - 12) + Math.max(3 - c.x, c.x - 32, 0), 1);
    assert.ok(
      registry
        .query({ category: "street-furniture" })
        .some((entry) => entry.assetId === c.assetId),
    );
  }
  for (const turn of [1, 2, 3] as const)
    assert.deepEqual(furniture(turn), first);
  assert.equal(JSON.stringify(serializeCore(core)), before);
});

test("pocket recreation is stable, does not mutate saves, and makes room for zoning and roads", () => {
  const width = 72;
  const height = 25;
  const cells: TerrainCell[] = Array.from({ length: width * height }, () => ({
    elevation: 0.5,
    water: false,
    buildable: true,
    biome: "grass",
  }));
  const core = new SimulationCore({
    terrain: new TerrainGrid(width, height, cells),
    startingFunds: 1_000_000,
  });
  for (const y of [4, 8, 12, 16, 20]) {
    assert.ok(
      core.buildRoad(
        Array.from({ length: 66 }, (_, i) => ({ x: i + 3, y })),
        y === 20 ? "arterial" : "local",
      ).ok,
    );
  }
  const registry = new AssetRegistry(PASS_A_ASSET_MANIFEST);
  const scenery = (turn: 0 | 1 | 2 | 3) =>
    objectCommands(core, registry, turn)
      .filter((c) => c.key.startsWith("recreation:"))
      .map(({ key, assetId, x, y, label }) => ({ key, assetId, x, y, label }))
      .sort((a, b) => a.key.localeCompare(b.key));
  const saved = JSON.stringify(serializeCore(core));
  const first = scenery(0);
  const families = new Set(
    first.map(
      (c) =>
        registry
          .query({ category: "recreation" })
          .find((entry) => entry.assetId === c.assetId)?.subcategory,
    ),
  );
  assert.deepEqual([...families].sort(), [
    "bike-parking",
    "court",
    "dog-run",
    "fitness",
    "picnic",
    "playground",
    "pocket-park",
    "trailhead",
  ]);
  for (const c of first) {
    assert.ok(
      [4, 8, 12, 16].some(
        (y) => Math.abs(c.y - y) + Math.max(3 - c.x, c.x - 68, 0) === 1,
      ),
    );
  }
  for (const turn of [1, 2, 3] as const) assert.deepEqual(scenery(turn), first);
  assert.equal(JSON.stringify(serializeCore(core)), saved);

  const unchanged = recreationZoningSignature(core);
  assert.equal(core.paintZone([{ x: 1, y: 1 }], "residential").painted, 1);
  assert.equal(recreationZoningSignature(core), unchanged);
  const [zone, road] = first;
  assert.ok(zone && road);
  const sig = staticSceneSignature(core, 0);
  assert.equal(
    core.paintZone([{ x: zone.x, y: zone.y }], "residential").painted,
    1,
  );
  assert.notEqual(staticSceneSignature(core, 0), sig);
  assert.notEqual(recreationZoningSignature(core), unchanged);
  assert.ok(!scenery(0).some((c) => c.key === zone.key));
  core.zoning.clear(zone.x, zone.y);
  assert.equal(recreationZoningSignature(core), unchanged);
  assert.ok(scenery(0).some((c) => c.key === zone.key));
  assert.ok(core.buildRoad([{ x: road.x, y: road.y }], "local").ok);
  assert.ok(!scenery(0).some((c) => c.key === road.key));
});

test("street life follows occupied frontages, respects gaps and never mutates the city", async () => {
  const visuals = await import("../src/rendering/assets/VehicleVisuals.ts");
  const core = sceneCore();
  const before = JSON.stringify(serializeCore(core));
  const roads = core.roads.list();
  const buildings = core.buildings.list();
  const routes = visuals.streetRoutes(roads, buildings);
  assert.deepEqual(visuals.streetRoutes(roads, buildings, roads), []);
  assert.deepEqual(
    routes.map((r) => r.mode),
    ["walk", "cycle"],
  );
  assert.deepEqual(
    routes,
    visuals.streetRoutes([...roads].reverse(), [...buildings].reverse()),
  );
  assert.deepEqual(
    visuals.streetRoutes(
      roads,
      buildings.filter((b) => b.status === "construction"),
    ),
    [],
  );
  assert.deepEqual(
    visuals.streetRoutes(
      roads.filter((r) => r.x !== 2),
      buildings,
    ),
    [],
  );
  assert.deepEqual(
    visuals.streetRoutes(
      roads.map((r) => ({ ...r, type: "arterial" as const })),
      buildings,
    ),
    [],
  );
  for (const route of routes) {
    const start = visuals.streetPose(route, 0, 0);
    assert.ok(Math.abs(start.y - 4) < 0.5);
    for (const turn of [0, 1, 2, 3] as const) {
      const pose = visuals.streetPose(route, 0, turn);
      assert.equal(start.x, pose.x);
      assert.ok(manifestIds.has(pose.assetId));
      assert.notEqual(
        visuals.streetPose(route, 150, turn).assetId,
        pose.assetId,
      );
      assert.notEqual(visuals.streetPose(route, 150, turn).x, pose.x);
      for (let t = 0; t < 20000; t += 137) {
        const sample = visuals.streetPose(route, t, turn);
        assert.ok(sample.x >= 1 && sample.x <= 4 && sample.y === start.y);
        assert.ok(sample.alpha >= 0 && sample.alpha <= 1);
      }
    }
  }
  assert.equal(JSON.stringify(serializeCore(core)), before);
});

test("vertical frontages keep distinct outfits and stop before intersections", async () => {
  const { streetRoutes, streetPose } =
    await import("../src/rendering/assets/VehicleVisuals.ts");
  const roads = Array.from({ length: 12 }, (_, y) => ({
    x: 4,
    y,
    type: "collector" as const,
  }));
  roads.push({ x: 5, y: 5, type: "collector" });
  const buildings = roads.map(({ y }) => ({
    x: 3,
    y,
    status: "occupied" as const,
  }));
  const routes = streetRoutes(roads, buildings);
  assert.equal(routes.length, 4);
  for (const r of routes) {
    assert.ok(r.dx === 0 && Math.abs(r.dy) === 1);
    const end = r.y + r.dy * r.distance;
    assert.ok(Math.max(r.y, end) < 5 || Math.min(r.y, end) > 5);
    const outfits = [0, 1, 2].map(
      (seed) => streetPose({ ...r, seed }, 0, 0).assetId,
    );
    assert.equal(new Set(outfits).size, 3);
  }
});

test("journeys hold at the curb, respect signal offsets and clear on arrival or a broken route", async () => {
  const { journeyPose } =
    await import("../src/rendering/assets/VehicleVisuals.ts");
  const { DEFAULT_SIGNAL_TIMING } =
    await import("../src/simulation/traffic/IntersectionSystem.ts");
  const trace = {
    id: "person-1",
    mode: "walk" as const,
    originBuildingId: "home",
    destinationBuildingId: "work",
    purpose: "commute" as const,
    travelerWeight: 2,
    departureTick: 30,
    path: [
      { x: 0, y: 1 },
      { x: 1, y: 1 },
      { x: 2, y: 1 },
    ],
  };
  const sample = (tick: number, turn: 0 | 1 = 0) =>
    journeyPose(
      trace,
      tick,
      turn,
      () => true,
      () => DEFAULT_SIGNAL_TIMING,
    );
  const admissions = new Map<number, number | null>();
  const crossing = (tick: number, occupied: boolean) =>
    journeyPose(
      trace,
      tick,
      0,
      () => true,
      () => DEFAULT_SIGNAL_TIMING,
      admissions,
      () => occupied,
    );
  assert.equal(crossing(80, true)?.status, "waiting for traffic");
  assert.equal(crossing(80, true)?.x, 0.5);
  assert.equal(crossing(83, true)?.x, 0.5);
  assert.equal(crossing(84, false)?.x, 0.5);
  assert.equal(crossing(93, true)?.x, 1);
  assert.equal(crossing(111, false), null);
  admissions.clear();
  assert.equal(crossing(80, true)?.x, 0.5);
  assert.equal(crossing(110, false)?.status, "waiting");
  assert.equal(crossing(160, false)?.status, "crossing");
  const { crossingTraffic } =
    await import("../src/rendering/assets/VehicleVisuals.ts");
  const priority = new Set(["n:1,1"]);
  const car = {
    x: 0,
    y: 1,
    key: "traffic:1",
    approach: { node: "n:1,1", ticks: 2 },
  };
  assert.equal(crossingTraffic([car], priority)(1, 1, 18), false);
  assert.equal(
    crossingTraffic([{ ...car, key: "service:1" }], priority)(1, 1, 18),
    true,
  );
  const traffic = crossingTraffic([
    { x: 0, y: 1, approach: { node: "n:1,1", ticks: 18 } },
    { x: 2, y: 1, approach: { node: "n:1,1", ticks: 22 } },
    { x: 4, y: 1 },
  ]);
  assert.equal(traffic(1, 1, 17), false);
  assert.equal(traffic(1, 1, 18), true);
  assert.equal(traffic(4, 1, 1), true);
  assert.equal(traffic(1, 2, 18), false);
  assert.equal(
    journeyPose(
      trace,
      80,
      0,
      () => true,
      () => DEFAULT_SIGNAL_TIMING,
      new Map(),
      traffic,
    )?.status,
    "waiting for traffic",
  );
  assert.equal(sample(29), null);
  assert.equal(sample(39)?.status, "waiting");
  assert.equal(sample(79)?.x, 0.5);
  assert.equal(sample(80)?.status, "crossing");
  assert.equal(sample(89)?.x, 1);
  assert.equal(sample(89, 1)?.y, sample(89)?.y);
  assert.notEqual(sample(89, 1)?.assetId, sample(89)?.assetId);
  assert.equal(sample(107), null);
  assert.equal(
    journeyPose(
      trace,
      45,
      0,
      (x) => x !== 2,
      () => null,
    ),
    null,
  );
  assert.equal(
    journeyPose(
      trace,
      39,
      0,
      () => true,
      () => ({ ...DEFAULT_SIGNAL_TIMING, phaseOffsetTicks: 39 }),
    )?.status,
    "crossing",
  );
  assert.equal(
    journeyPose(
      trace,
      39,
      0,
      () => true,
      () => "stop",
    )?.status,
    "waiting",
  );
  assert.equal(
    journeyPose(
      trace,
      42,
      0,
      () => true,
      () => "stop",
    )?.status,
    "crossing",
  );
});

test("a cycling journey can turn, wait for vertical green and finish on the new street", async () => {
  const { journeyPose } =
    await import("../src/rendering/assets/VehicleVisuals.ts");
  const { DEFAULT_SIGNAL_TIMING } =
    await import("../src/simulation/traffic/IntersectionSystem.ts");
  const trace = {
    id: "turn",
    mode: "cycle" as const,
    originBuildingId: "a",
    destinationBuildingId: "b",
    purpose: "shopping" as const,
    travelerWeight: 1,
    departureTick: 0,
    path: [
      { x: 1, y: 0 },
      { x: 1, y: 1 },
      { x: 2, y: 1 },
    ],
  };
  const pose = (tick: number) =>
    journeyPose(
      trace,
      tick,
      0,
      () => true,
      () => DEFAULT_SIGNAL_TIMING,
    );
  assert.equal(pose(5)?.status, "waiting");
  assert.equal(pose(39)?.y, 0.5);
  assert.equal(pose(40)?.status, "crossing");
  assert.ok(pose(40)?.assetId.endsWith("_o1"));
  assert.ok(pose(47)?.assetId.endsWith("_o0"));
  assert.equal(pose(54), null);
});

test("signal masts follow offset through windows, protected turns and camera rotation", async () => {
  const { signalLights } =
    await import("../src/rendering/assets/VehicleVisuals.ts");
  const timing = {
    cycleTicks: 30,
    phaseOffsetTicks: 4,
    horizontalThroughTicks: 10,
    horizontalLeftTicks: 3,
    verticalThroughTicks: 12,
    verticalLeftTicks: 5,
  };
  const core = sceneCore();
  assert.ok(
    core.buildRoad(
      [
        { x: 3, y: 5 },
        { x: 3, y: 6 },
      ],
      "local",
    ).ok,
  );
  assert.ok(core.setIntersectionControl(3, 4, "signal").ok);
  const marker = () =>
    core.transportation3R
      .transportMarkers()
      .junctions.find((j) => j.x === 3 && j.y === 4);
  assert.deepEqual(marker()?.timing, core.signalTimingAt(3, 4));
  assert.ok(core.setIntersectionSignalTiming(3, 4, timing).ok);
  assert.deepEqual(marker()?.timing, timing);
  assert.ok(core.setIntersectionControl(3, 4, "stop").ok);
  assert.equal(marker()?.timing, null);
  assert.equal(signalLights(timing, 3, 0), "red");
  assert.equal(signalLights(timing, 4, 0), "horizontal");
  assert.equal(signalLights(timing, 14, 0), "red");
  assert.equal(signalLights(timing, 17, 0), "vertical");
  assert.equal(signalLights(timing, 17, 1), "horizontal");
  assert.equal(signalLights(timing, 29, 2), "red");
  assert.equal(signalLights(timing, 34, 3), "vertical");
});

test("remembered objects match a fresh list after every kind of change", () => {
  const core = sceneCore();
  const assets = new AssetRegistry(PASS_A_ASSET_MANIFEST);
  const memory = new ObjectCommandMemory();
  const check = (turn: 0 | 1 | 2 | 3) => {
    const commands = objectCommands(core, assets, turn, memory);
    assert.deepEqual(commands, objectCommands(core, assets, turn));
    return commands;
  };
  const first = check(0);
  const again = check(0);
  // Facilities and signs are few, so only buildings and plants are remembered.
  const isMany = ({ key }: SpriteCommand) => /^(building|tree):/.test(key);
  assert.ok(first.some(isMany));
  first.forEach((command, i) => {
    if (isMany(command)) assert.equal(again[i], command);
  });

  // One building changes: only its own command does.
  const buildings = core.buildings.list();
  core.buildings.restore(
    buildings.map((it) =>
      it.id === "b:occupied"
        ? { ...it, definitionId: "residential_cottage" }
        : it,
    ),
  );
  const changed = check(0).filter(
    (command) => isMany(command) && !first.includes(command),
  );
  assert.deepEqual(
    changed.map(({ key }) => key),
    ["building:b:occupied"],
  );

  // A demolished building leaves its cell to plants, and can come back.
  core.buildings.restore([]);
  check(0);
  core.buildings.restore(buildings);
  check(0);
  for (const turn of [1, 2, 3, 0] as const) check(turn);

  // Fronts and verges follow the streets, and places to play the zones.
  assert.ok(core.buildRoad([{ x: 1, y: 3 }], "local").ok);
  check(0);
  core.zoning.clear(2, 3);
  check(0);
  core.buildings.restore([{ ...buildings[0]!, x: 6, y: 6 }]);
  check(0);
});
