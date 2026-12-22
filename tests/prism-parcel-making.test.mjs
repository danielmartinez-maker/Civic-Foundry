import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import test from "node:test";

import { SeededRandom } from "../src/simulation/core/SeededRandom.ts";
import { ParcelGenerationSystem } from "../src/world/cadastre/ParcelGenerationSystem.ts";

const executable =
  process.argv[2] ?? "engine/prism/target/debug/prism-city-inspect";
const PLANS = Number(process.env.PRISM_TOWN_PLANS ?? 400);
const ZONES = ["residential", "commercial", "industrial"];

const key = (x, y) => `${x},${y}`;

/** Zones, roads and water, from tidy street grids to scattered single cells. */
function randomPlan(random) {
  const width = 1 + random.nextInt(24);
  const height = 1 + random.nextInt(24);
  const columns = 2 + random.nextInt(9);
  const rows = 2 + random.nextInt(9);
  const hasStreets = random.next() < 0.7;
  const strayRoads = random.next() < 0.5 ? 0 : random.next() * 0.2;
  const water = random.next() < 0.5 ? 0 : random.next() * 0.2;
  const zoned = random.next() < 0.5 ? 1 : random.next();
  const zoneSize = 1 + random.nextInt(12);
  const zoneOfPatch = Array.from({ length: 24 * 24 }, () => random.nextInt(3));
  const plan = { zones: [], roads: [], unbuildable: [] };
  for (let y = 0; y < height; y++) {
    for (let x = 0; x < width; x++) {
      const onStreet = hasStreets && (x % columns === 0 || y % rows === 0);
      if (onStreet || random.next() < strayRoads) plan.roads.push([x, y]);
      if (random.next() < water) plan.unbuildable.push([x, y]);
      if (random.next() < zoned) {
        const patch = Math.floor(y / zoneSize) * 24 + Math.floor(x / zoneSize);
        plan.zones.push({ x, y, zone: ZONES[zoneOfPatch[patch]] });
      }
    }
  }
  return plan;
}

function makeInGame({ zones, roads, unbuildable }) {
  const roadKeys = new Set(roads.map(([x, y]) => key(x, y)));
  const blocked = new Set(unbuildable.map(([x, y]) => key(x, y)));
  return new ParcelGenerationSystem().rebuild(
    { isBuildable: (x, y) => !blocked.has(key(x, y)) },
    { has: (x, y) => roadKeys.has(key(x, y)) },
    { list: () => zones },
  );
}

const withoutNulls = (value) =>
  JSON.parse(JSON.stringify(value), (_, item) =>
    item === null ? undefined : item,
  );

test("roads and zones make the same parcels as in the game", () => {
  const random = new SeededRandom(1);
  const plans = Array.from({ length: PLANS }, () => randomPlan(random));
  const output = spawnSync(executable, ["--parcel-batch", "-"], {
    input: JSON.stringify(plans),
    encoding: "utf8",
    maxBuffer: 2 ** 30,
  });
  assert.ifError(output.error);
  assert.equal(output.status, 0, output.stderr);
  const actual = withoutNulls(JSON.parse(output.stdout));
  assert.equal(actual.length, PLANS);
  let parcels = 0;
  for (const [index, plan] of plans.entries()) {
    const expected = JSON.parse(JSON.stringify(makeInGame(plan)));
    parcels += expected.parcels.length;
    assert.deepEqual(
      actual[index],
      expected,
      `plan ${index}: ${JSON.stringify(plan)}`,
    );
  }
  assert.ok(parcels > PLANS * 5, `only ${parcels} parcels were made`);
});
