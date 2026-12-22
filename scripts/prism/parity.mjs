/** Checks that Rust and TypeScript worlds and floods agree on every bit. */
import assert from "node:assert/strict";

import { FloodModel } from "../../src/world/hydrology/FloodModel.ts";
import { HydrologyModel } from "../../src/world/hydrology/HydrologyModel.ts";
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

/** Compares the worlds, then returns the one that Rust holds. */
function holdWorld(name, { seed, config, registry, terrain, hydrology }) {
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
    const { "world.boundaries": _, ...streams } = registry.snapshot();
    assertSame(`${name} streams`, streams, engine.worldStreams(world));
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
const rejected = compareRejections();

// The cases above only prove something if they reach every branch.
assert.equal(seen.soils.size, SOILS.length, "every soil is covered");
assert.ok(seen.water > 0 && seen.overbank > 0 && seen.exported > 0);
console.log(
  `Parity passed: ${seen.worlds} worlds, ${seen.comparisons} storms and ${seen.values} values identical, ${rejected} bad inputs rejected by both.`,
);
