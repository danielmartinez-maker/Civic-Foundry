/** Checks that Rust and TypeScript flooding agree on every bit. */
import assert from "node:assert/strict";

import { FloodModel } from "../../src/world/hydrology/FloodModel.ts";
import { HydrologyModel } from "../../src/world/hydrology/HydrologyModel.ts";
import {
  generatedWorld,
  mosaicWorld,
  sealedSurface,
  SOILS,
  WORLD_FORM_PRESETS,
} from "./flood-cases.mjs";
import { floodCells, loadFloodEngine } from "./flood-engine.mjs";

const model = new FloodModel();
const engine = await loadFloodEngine();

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
  comparisons: 0,
  values: 0,
  soils: new Set(),
  water: 0,
  overbank: 0,
  exported: 0,
};

function assertIdentical(label, expected, actual) {
  assert.deepEqual(Object.keys(actual), Object.keys(expected), label);
  for (const [field, value] of Object.entries(expected)) {
    const pairs = Array.isArray(value)
      ? value.map((item, index) => [item, actual[field][index]])
      : [[value, actual[field]]];
    assert.equal(
      Array.isArray(value) ? actual[field].length : 1,
      pairs.length,
      `${label} ${field} length`,
    );
    pairs.forEach(([left, right], index) => {
      if (!Object.is(left, right))
        assert.fail(
          `${label} ${field}[${index}]: TypeScript ${left}, Rust ${right}`,
        );
    });
    seen.values += pairs.length;
  }
}

function compareWorld(name, { terrain, hydrology }, storms = STORMS) {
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
      assertIdentical(label, expected, engine.run(storm, cells));
      assertIdentical(`${label}/again`, expected, engine.run(storm, cells));
      seen.comparisons += 1;
      seen.overbank += Number(expected.overbankFloodVolume > 0);
      seen.exported += Number(expected.exportedVolume > 0);
    }
  }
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
  // A rejected storm must not affect the next one.
  compareWorld("after rejection", world);
  return cases.length;
}

compareWorld("1x1", mosaicWorld(1, 1, 1, 0));
compareWorld("1x1 water", mosaicWorld(1, 1, 1, 1));
for (const seed of [2, 3, 4])
  compareWorld(`mosaic ${seed}`, mosaicWorld(seed, 47, 31));
for (const preset of WORLD_FORM_PRESETS)
  for (const seed of [7, 42, 90210])
    compareWorld(`${preset} ${seed}`, generatedWorld(preset, seed, 40, 24));
compareWorld("starter", generatedWorld("river_valley", 42, 120, 72));
compareWorld("large", mosaicWorld(6, 400, 400), STORMS.slice(1, 3));
const rejected = compareRejections();

// The cases above only prove something if they reach every branch.
assert.equal(seen.soils.size, SOILS.length, "every soil is covered");
assert.ok(seen.water > 0 && seen.overbank > 0 && seen.exported > 0);
console.log(
  `Flood parity passed: ${seen.comparisons} storms and ${seen.values} values identical, ${rejected} bad inputs rejected by both.`,
);
