import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import test from "node:test";

import { SeededRandom } from "../src/simulation/core/SeededRandom.ts";
import {
  polygonDifference,
  polygonIntersection,
  polygonUnion,
} from "../src/world/cadastre/Geometry.ts";

const executable =
  process.argv[2] ?? "engine/prism/target/debug/prism-city-inspect";
const CASES = Number(process.env.PRISM_POLYGON_CASES ?? 10_000);
const CASES_PER_RUN = 5_000;

const inGame = {
  union: polygonUnion,
  intersection: polygonIntersection,
  difference: polygonDifference,
};

/** Each kind stresses something else: rounding, shared sides, tangles, size. */
const KINDS = {
  // Corners a few centimeters apart, where every crossing has to be rounded.
  tiny: (random) => scatter(random, 3 + random.nextInt(8), 0.12, 0.01),
  // Corners on a coarse grid, so sides and corners often coincide.
  grid: (random) => scatter(random, 3 + random.nextInt(10), 60, 10),
  // Long slanted sides that cross each other many times.
  tangled: (random) => scatter(random, 3 + random.nextInt(30), 100, 0.01),
  // Nearly flat, where crossings can round to outside the lines.
  flat: (random) =>
    scatter(random, 3 + random.nextInt(8), 300, 0.01).map(({ x, y }) => ({
      x,
      y: Math.round(y / 10) / 100,
    })),
  // Far from the origin and on both sides of it.
  wide: (random) => scatter(random, 3 + random.nextInt(12), 40_000, 0.01),
  // Parcel-like boxes that share parts of their sides.
  boxes: (random) => {
    const at = () => 5 * (random.nextInt(9) - 4);
    const [x, y] = [at(), at()];
    const [width, height] = [1, 1].map(() => 5 * (1 + random.nextInt(5)));
    const box = [
      { x, y },
      { x: x + width, y },
      { x: x + width, y: y + height },
      { x, y: y + height },
    ];
    return random.next() < 0.5 ? box : box.reverse();
  },
};

function scatter(random, count, size, step) {
  const at = () => Math.round(((random.next() - 0.5) * size) / step) * step;
  return Array.from({ length: count }, () => ({ x: at(), y: at() }));
}

function randomCase(random) {
  const pick = (items) => items[random.nextInt(items.length)];
  const kind = pick(Object.keys(KINDS));
  const rings = (most) =>
    Array.from({ length: 1 + random.nextInt(most) }, () => KINDS[kind](random));
  const most = kind === "boxes" ? 12 : 3;
  return {
    kind,
    operation: pick(Object.keys(inGame)),
    subject: rings(most),
    clip: rings(most),
  };
}

function combineInGame({ operation, subject, clip }) {
  try {
    return inGame[operation](subject, clip);
  } catch {
    return "ring-too-small";
  }
}

test("random polygons combine as they do in the game", () => {
  const random = new SeededRandom(1);
  const seen = new Set();
  let endless = 0;
  for (let done = 0; done < CASES; done += CASES_PER_RUN) {
    const count = Math.min(CASES_PER_RUN, CASES - done);
    const cases = Array.from({ length: count }, () => randomCase(random));
    const output = spawnSync(executable, ["--polygon-batch", "-"], {
      input: JSON.stringify(cases),
      encoding: "utf8",
      maxBuffer: 2 ** 30,
    });
    assert.ifError(output.error);
    assert.equal(output.status, 0, output.stderr);
    const actual = JSON.parse(output.stdout);
    assert.equal(actual.length, count);
    for (const [index, polygons] of cases.entries()) {
      // The game never finishes these, so there is nothing to compare.
      if (actual[index] === "polygons-too-tangled") {
        endless++;
        continue;
      }
      const expected = JSON.parse(JSON.stringify(combineInGame(polygons)));
      if (Array.isArray(expected) && expected.length > 1) {
        seen.add(`${polygons.kind} ${polygons.operation}`);
      }
      assert.deepEqual(
        actual[index],
        expected,
        `case ${done + index}: ${JSON.stringify(polygons)}`,
      );
    }
  }
  assert.ok(endless <= CASES / 1_000, `${endless} cases were refused`);
  const combinations = Object.keys(KINDS).length * Object.keys(inGame).length;
  assert.equal(seen.size, combinations, "every kind gives several rings");
});
