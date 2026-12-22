/** Checks that Rust and TypeScript worlds and floods agree on every bit. */
import assert from "node:assert/strict";

import {
  hydrateCore,
  serializeCore,
  serializeLegacyCore,
} from "../../src/save/save.ts";
import { SeededRandom } from "../../src/simulation/core/SeededRandom.ts";
import { SimulationCore } from "../../src/simulation/core/SimulationCore.ts";
import { FloodModel } from "../../src/world/hydrology/FloodModel.ts";
import { HydrologyModel } from "../../src/world/hydrology/HydrologyModel.ts";
import { TerrainGrid } from "../../src/world/terrain/TerrainGrid.ts";
import {
  generatedWorld,
  mosaicWorld,
  sealedSurface,
  SOILS,
  WORLD_FORM_PRESETS,
} from "./cases.mjs";
import { floodCells, loadPrismEngine } from "./engine.mjs";

const model = new FloodModel();
const engine = await loadPrismEngine();

const STORMS = [
  { id: "none", rainfallMm: 0, durationHours: 2 },
  { id: "light", rainfallMm: 4.3, durationHours: 1.7 },
  { id: "heavy", rainfallMm: 137.9, durationHours: 2.3 },
  { id: "extreme", rainfallMm: 900, durationHours: 0.1 },
  { id: "instant", rainfallMm: 90, durationHours: 0 },
  { id: "dry", rainfallMm: 80, durationHours: 2, saturationFactor: 1 },
  { id: "damp", rainfallMm: 80, durationHours: 2, saturationFactor: 0.37 },
  { id: "soaked", rainfallMm: 80, durationHours: 2, saturationFactor: 0 },
];

const seen = {
  worlds: 0,
  comparisons: 0,
  values: 0,
  soils: new Set(),
  water: 0,
  overbank: 0,
  exported: 0,
};

/** Compares nested data, telling -0 from 0 and one NaN from a number. */
function assertSame(label, expected, actual) {
  if (typeof expected !== "object" || expected === null) {
    if (!Object.is(expected, actual))
      assert.fail(`${label}: TypeScript ${expected}, Rust ${actual}`);
    seen.values += 1;
    return;
  }
  assert.equal(typeof actual, "object", label);
  assert.deepEqual(
    Object.keys(actual ?? {}).sort(),
    Object.keys(expected).sort(),
    label,
  );
  for (const key of Object.keys(expected))
    assertSame(`${label}.${key}`, expected[key], actual[key]);
}

function compareAreas(name, geography, world) {
  const expected = geography.snapshot();
  assertSame(`${name} areas`, expected, engine.worldGeography(world));
  const { width, height } = world;
  // Vertices and edges are shared, so they test how ties are settled.
  const points = [
    { x: -1, y: 0 },
    { x: width / 2, y: height / 2 },
    ...expected.entities.flatMap(({ boundary }) => boundary.points),
  ];
  for (const point of points)
    for (const kind of [undefined, "district", "block"]) {
      const area = geography.entityAt(point, kind);
      assertSame(
        `${name} area at ${point.x},${point.y} ${kind}`,
        area?.id,
        expected.entities[engine.areaAt(world, point, kind)]?.id,
      );
    }
}

/** Many small maps, because district splits retry on awkward shapes. */
function compareDistricts(count) {
  const random = new SeededRandom(99);
  let rejected = 0;
  for (let index = 0; index < count; index++) {
    const seed = random.nextInt(2 ** 31);
    const [width, height] = [1 + random.nextInt(40), 1 + random.nextInt(40)];
    const name = `districts ${seed} ${width}x${height}`;
    let source;
    try {
      source = generatedWorld("plain", seed, width, height);
    } catch (error) {
      assert.throws(
        () =>
          engine.generateWorld(seed, {
            width,
            height,
            metersPerCell: 30,
            preset: "plain",
          }),
        /^Error: Prism world: geography/u,
        `${name}: TypeScript rejected it with ${error}`,
      );
      rejected += 1;
      continue;
    }
    const world = engine.generateWorld(seed, source.config);
    compareAreas(name, source.geography, world);
    engine.freeWorld(world);
  }
  return `${count} district maps (${rejected} rejected by both)`;
}

/** Compares the worlds, then returns the one that Rust holds. */
function holdWorld(name, source) {
  const { seed, config, registry, terrain, hydrology, geography } = source;
  const snapshot = terrain.snapshotAuthoritative();
  const world = config
    ? engine.generateWorld(seed, config)
    : engine.buildWorld(snapshot);
  assertSame(`${name} terrain`, snapshot, engine.worldTerrain(world));
  assertSame(
    `${name} drainage`,
    hydrology.snapshotAuthoritative(),
    engine.worldHydrology(world),
  );
  if (registry) {
    assertSame(
      `${name} streams`,
      registry.snapshot(),
      engine.worldStreams(world),
    );
    compareAreas(name, geography, world);
  }
  seen.worlds += 1;
  return world;
}

function compareWorld(name, source, storms = STORMS) {
  const { terrain, hydrology } = source;
  const world = holdWorld(name, source);
  const surfaces = [
    ["open", undefined],
    ["sealed", { imperviousFractionAt: () => 1 }],
    ["mixed", sealedSurface(terrain.width * 31 + terrain.height, terrain)],
  ];
  for (const [surfaceName, surface] of surfaces) {
    const cells = floodCells(terrain, hydrology, surface);
    for (const code of cells.soil) seen.soils.add(SOILS[code]);
    seen.water += cells.water.reduce((sum, value) => sum + value, 0);
    for (const storm of storms) {
      const label = `${name}/${surfaceName}/${storm.id}`;
      const expected = model.run(storm, terrain, hydrology, surface);
      assertSame(label, expected, engine.run(storm, cells));
      assertSame(
        `${label}/held`,
        expected,
        engine.floodWorld(world, storm, cells.impervious),
      );
      seen.comparisons += 1;
      seen.overbank += Number(expected.overbankFloodVolume > 0);
      seen.exported += Number(expected.exportedVolume > 0);
    }
  }
  engine.freeWorld(world);
}

function compareRejections() {
  const world = mosaicWorld(5, 12, 9);
  const storm = { id: "storm", rainfallMm: 40, durationHours: 1 };
  const drainage = world.hydrology.snapshotAuthoritative();
  const inner = 12 * 4 + 5;
  const looped = HydrologyModel.restore({
    ...drainage,
    receiver: drainage.receiver.map((target, index) =>
      index === inner ? inner + 1 : index === inner + 1 ? inner : target,
    ),
  });
  const cases = [
    ...[-1, Number.NaN, Number.POSITIVE_INFINITY].flatMap((value) => [
      [`rainfall ${value}`, { ...storm, rainfallMm: value }],
      [`duration ${value}`, { ...storm, durationHours: value }],
    ]),
    ...[-0.1, 1.1, Number.NaN].map((value) => [
      `saturation ${value}`,
      { ...storm, saturationFactor: value },
    ]),
    [
      "sealing NaN",
      storm,
      world.hydrology,
      { imperviousFractionAt: (x) => (x === 7 ? Number.NaN : 0) },
    ],
    ["mismatched size", storm, mosaicWorld(5, 9, 12).hydrology],
    ["drainage loop", storm, looped],
  ];
  for (const [name, event, hydrology = world.hydrology, surface] of cases) {
    assert.throws(
      () => model.run(event, world.terrain, hydrology, surface),
      Error,
      `TypeScript accepted ${name}`,
    );
    assert.throws(
      () => engine.run(event, floodCells(world.terrain, hydrology, surface)),
      /^Error: Prism flood: /u,
      `Rust accepted ${name}`,
    );
  }
  const flat = { width: 4, height: 4, metersPerCell: 30, preset: "plain" };
  const ground = world.terrain.snapshotAuthoritative();
  const [first, ...rest] = ground.samples;
  const worldCases = [
    () => engine.generateWorld(1, { ...flat, width: 0 }),
    () => engine.generateWorld(1, { ...flat, metersPerCell: Number.NaN }),
    () => engine.generateWorld(1, { ...flat, preset: "crater" }),
    () => engine.buildWorld({ ...ground, height: 8 }),
    () =>
      engine.buildWorld({
        ...ground,
        samples: [{ ...first, elevationMeters: Number.NaN }, ...rest],
      }),
    () =>
      engine.buildWorld({
        ...ground,
        samples: [{ ...first, soilClass: "cheese" }, ...rest],
      }),
  ];
  for (const attempt of worldCases)
    assert.throws(attempt, /^Error: Prism world: /u);
  // A rejected storm must not affect the next one.
  compareWorld("after rejection", world);
  return cases.length;
}

compareWorld("1x1", mosaicWorld(1, 1, 1, 0));
compareWorld("1x1 water", mosaicWorld(1, 1, 1, 1));
for (const seed of [2, 3, 4])
  compareWorld(`mosaic ${seed}`, mosaicWorld(seed, 47, 31));
for (const preset of WORLD_FORM_PRESETS)
  for (const seed of [0, 7, 42, -3, 90210])
    compareWorld(`${preset} ${seed}`, generatedWorld(preset, seed, 40, 24));
for (const [width, height] of [
  [1, 1],
  [1, 9],
  [9, 1],
  [2, 2],
  [23, 57],
])
  for (const preset of WORLD_FORM_PRESETS)
    compareWorld(
      `${preset} ${width}x${height}`,
      generatedWorld(preset, 11, width, height),
      STORMS.slice(2, 3),
    );
compareWorld("starter", generatedWorld("river_valley", 42, 120, 72));
compareWorld(
  "large generated",
  generatedWorld("coastal_lowland", 5, 400, 400),
  STORMS.slice(2, 3),
);
compareWorld("large", mosaicWorld(6, 400, 400), STORMS.slice(1, 3));
/** Loads a save on both sides, then compares the land and every storm on it. */
function compareSavedCity(name, save) {
  const text = JSON.stringify(save);
  const { world, clock } = hydrateCore(JSON.parse(text));
  const city = engine.loadCity(text);
  assertSame(`${name} tick`, clock.tick, city.tick);
  assertSame(
    `${name} terrain`,
    world.terrain.snapshotAuthoritative(),
    engine.worldTerrain(city.world),
  );
  assertSame(
    `${name} drainage`,
    world.hydrology.snapshotAuthoritative(),
    engine.worldHydrology(city.world),
  );
  const surface = sealedSurface(clock.tick + 1, world.terrain);
  for (const sealed of [undefined, surface]) {
    const { impervious } = floodCells(world.terrain, world.hydrology, sealed);
    for (const storm of STORMS) {
      assertSame(
        `${name}/${storm.id}`,
        world.runDesignStorm(storm, sealed),
        engine.floodWorld(city.world, storm, impervious),
      );
      seen.comparisons += 1;
    }
  }
  engine.freeCity(city);
}

/** The game's own saves, with ground reshaped so that drainage has to follow. */
function compareSavedCities() {
  const names = [];
  const compare = (name, save) => {
    compareSavedCity(`saved ${name}`, save);
    names.push(name);
  };
  for (const [index, preset] of WORLD_FORM_PRESETS.entries()) {
    const core = new SimulationCore({
      seed: 90 + index,
      startingFunds: 1e9,
      worldConfig: { width: 33, height: 21, preset },
    });
    core.step(index * 5);
    compare(preset, serializeCore(core));
    let edits = 0;
    for (let y = 2; y < 21; y += 4)
      for (let x = 2; x < 33; x += 4) {
        const operation = (x + y) % 8 ? "raise" : "lower";
        const request = { x, y, radius: 1, operation, amountMeters: 1 };
        edits += core.sculptTerrain(request, core.quoteTerrainSculpt(request))
          .ok
          ? 1
          : 0;
      }
    assert.ok(edits > 0, `${preset} was never reshaped`);
    const reshaped = serializeCore(core);
    compare(`${preset} reshaped`, reshaped);
    compare(`${preset} V34`, serializeLegacyCore(core));

    // Unlike what the ground gives, so working drainage out again would show.
    const altered = structuredClone(reshaped);
    assert.ok(altered.world.hydrology.channels.length > 0, preset);
    for (const channel of altered.world.hydrology.channels)
      channel.capacityVolumeM3 /= 3;
    compare(`${preset} altered drainage`, altered);
  }
  return `${names.length} saved cities`;
}

function compareBrokenSaves() {
  const save = serializeCore(new SimulationCore({ width: 12, height: 9 }));
  const breaks = {
    format: (city) => (city.saveFormat = 2),
    size: (city) => city.world.terrain.samples.pop(),
    soil: (city) => (city.world.terrain.samples[0].soilClass = "cheese"),
    receiver: (city) => (city.world.hydrology.receiver[0] = 5000),
    earthworks: (city) => delete city.terrainSculpting,
    revision: (city) => (city.terrainSculpting.revision = -1),
    permission: (city) =>
      (city.terrainSculpting.buildablePermissions[0] = false),
  };
  for (const [name, damage] of Object.entries(breaks)) {
    const city = structuredClone(save);
    damage(city);
    const text = JSON.stringify(city);
    assert.throws(() => hydrateCore(JSON.parse(text)), Error, name);
    assert.throws(() => engine.loadCity(text), /^Error: Prism city: /u, name);
  }
  for (const text of ["", "{", "null", '"\u00e9"'])
    assert.throws(() => engine.loadCity(text), /^Error: Prism city: save/u);
  return Object.keys(breaks).length;
}

const LANDS = 40;
const JOBS = 40;

/** Pollutes the ground, and lets some digs end exactly on a limit. */
function varyGround(random, save) {
  for (const sample of save.world.terrain.samples) {
    sample.contaminationIndex = random.nextInt(5) / 4;
    sample.soilDepthMeters = 1 + random.nextInt(2);
    sample.groundwaterDepthMeters = 1 + random.nextInt(4) / 2;
  }
  return save;
}

/** Random jobs, most of them possible and some not, for one stretch of land. */
function randomJob(random, { width, height }) {
  const pick = (items) => items[random.nextInt(items.length)];
  const operation = pick(["raise", "raise", "lower", "lower", "level"]);
  const request = {
    x: random.nextInt(width),
    y: random.nextInt(height),
    radius: random.nextInt(4),
    operation,
  };
  if (operation !== "level")
    request.amountMeters = pick([
      0.001,
      0.5,
      1,
      1,
      2,
      10,
      random.nextInt(3_000) / 1_000,
      random.nextInt(10_000) / 1_000,
    ]);
  const spoil = random.nextInt(60);
  if (spoil === 0) request.x = pick([-1, width, 0.5, Number.NaN]);
  if (spoil === 1) request.radius = pick([-1, 4, 0.5]);
  if (spoil === 2) request.operation = "flatten";
  if (spoil === 3)
    request.amountMeters = pick([0, -1, 10.5, 0.0005, Number.NaN]);
  return request;
}

/** Reshapes land on both sides, comparing each quote and the land after it. */
function compareEarthworks() {
  const random = new SeededRandom(2024);
  const outcomes = new Map();
  let done = 0;
  for (let land = 0; land < LANDS; land++) {
    const size = {
      width: 4 + random.nextInt(36),
      height: 4 + random.nextInt(24),
    };
    // Every fourth land is an old map, where the ground has no extra cost.
    const fresh = new SimulationCore({
      ...(land % 4 === 3
        ? { terrain: TerrainGrid.generate(size.width, size.height, land) }
        : {
            worldConfig: {
              ...size,
              preset: WORLD_FORM_PRESETS[land % WORLD_FORM_PRESETS.length],
            },
          }),
      seed: 500 + land,
    });
    // Land made here must allow building wherever the game does, too.
    const generated = land % 2 === 0;
    const save = serializeCore(fresh);
    const text = JSON.stringify(
      generated ? save : varyGround(random, structuredClone(save)),
    );
    const core = hydrateCore(JSON.parse(text));
    const { world } = core;
    const city = engine.loadCity(text);
    const held = generated
      ? engine.generateWorld(world.seed, world.config)
      : city.world;
    for (let job = 0; job < JOBS; job++) {
      const request = randomJob(random, size);
      const name = `land ${land}, job ${job}`;
      const expected = world.quoteTerrainSculpt(request);
      assertSame(
        `${name} quote`,
        expected,
        engine.quoteEarthworks(held, request),
      );
      world.sculptTerrain(request);
      assertSame(`${name} result`, expected, engine.sculptWorld(held, request));
      assertSame(
        `${name} edits`,
        world.terrainSculptingSnapshot(),
        engine.worldEarthworks(held),
      );
      outcomes.set(expected.reason, (outcomes.get(expected.reason) ?? 0) + 1);
      if (!expected.ok) continue;
      done += 1;
      assertSame(
        `${name} ground`,
        world.terrain.snapshotAuthoritative(),
        engine.worldTerrain(held),
      );
      assertSame(
        `${name} drainage`,
        world.hydrology.snapshotAuthoritative(),
        engine.worldHydrology(held),
      );
    }
    // Saving and loading must not lose what later edits need.
    const reloaded = engine.loadCity(JSON.stringify(serializeCore(core)));
    assertSame(
      `land ${land} reloaded`,
      world.terrainSculptingSnapshot(),
      engine.worldEarthworks(reloaded.world),
    );
    engine.freeCity(reloaded);
    if (generated) engine.freeWorld(held);
    engine.freeCity(city);
  }
  assert.ok(outcomes.size >= 7, "most reasons to refuse are covered");
  return `${done} earthworks (${LANDS * JOBS - done} refused by both)`;
}

const cities = compareSavedCities();
const earthworks = compareEarthworks();
const brokenSaves = compareBrokenSaves();
const districts = compareDistricts(1500);
const rejected = compareRejections();

// The cases above only prove something if they reach every branch.
assert.equal(seen.soils.size, SOILS.length, "every soil is covered");
assert.ok(seen.water > 0 && seen.overbank > 0 && seen.exported > 0);
console.log(
  `Parity passed: ${seen.worlds} worlds, ${cities}, ${earthworks}, ${districts}, ${seen.comparisons} storms and ${seen.values} values identical, ${rejected + brokenSaves} bad inputs rejected by both.`,
);
