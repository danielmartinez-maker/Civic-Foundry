import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";

import { hydrateCore, serializeCore } from "../src/save/save.ts";
import {
  serializeCoreV9,
  serializeCoreV10,
  serializeCoreV11,
  serializeCoreV12,
  serializeCoreV13,
  serializeCoreV14,
} from "../src/save/saveV9.ts";
import { SimulationCore } from "../src/simulation/core/SimulationCore.ts";
import { TerrainGrid } from "../src/world/terrain/TerrainGrid.ts";

const executable =
  process.argv[2] ?? "engine/prism/target/debug/prism-city-inspect";
const inspect = (save) =>
  spawnSync(executable, ["-"], {
    input: JSON.stringify(save),
    encoding: "utf8",
  });

function inspectValid(save) {
  const result = inspect(save);
  assert.ifError(result.error);
  assert.equal(result.status, 0, result.stderr);
  return JSON.parse(result.stdout);
}

function playableCity() {
  const terrain = new TerrainGrid(
    8,
    6,
    Array.from({ length: 48 }, () => ({
      elevation: 0.5,
      water: false,
      buildable: true,
      biome: "grass",
    })),
  );
  const core = new SimulationCore({
    terrain,
    seed: 93,
    startingFunds: 500_000,
  });
  assert.equal(
    core.buildRoad(
      [
        { x: 2, y: 3 },
        { x: 3, y: 3 },
      ],
      "local",
    ).ok,
    true,
  );
  assert.equal(
    core.paintZone(
      [
        { x: 2, y: 2 },
        { x: 3, y: 2 },
      ],
      "residential",
    ).painted,
    2,
  );
  core.rebuildCadastreFromLegacyState();
  core.step(12);
  const [parcel] = core.cadastre.listParcels();
  const polygon = core.cadastre.parcelPolygon(parcel.id);
  const xs = polygon.map(({ x }) => x);
  const ys = polygon.map(({ y }) => y);
  const middle = (Math.min(...xs) + Math.max(...xs)) / 2;
  const split = core.cadastralMutations.splitParcel(parcel.id, [
    { x: middle, y: Math.min(...ys) },
    { x: middle, y: Math.max(...ys) },
  ]);
  assert.equal(split.committed, true, split.rejectionReasons.join(", "));
  return core;
}

test("native imports of actual V9–V15 city saves preserve spatial state and lineage", () => {
  const core = playableCity();
  const serializers = [
    serializeCoreV9,
    serializeCoreV10,
    serializeCoreV11,
    serializeCoreV12,
    serializeCoreV13,
    serializeCoreV14,
    serializeCore,
  ];
  const reports = serializers.map((serialize, index) => {
    const save = serialize(core);
    const report = inspectValid(save);
    assert.equal(report.saveVersion, 9 + index);
    assert.equal(report.tick, core.clock.tick);
    assert.equal(report.width, save.world.terrain.width);
    assert.equal(report.height, save.world.terrain.height);
    assert.equal(
      report.geographyEntities,
      save.world.geography.entities.length,
    );
    assert.deepEqual(
      report.parcelIds,
      save.urbanFabric.parcels.map(({ id }) => id).sort(),
    );
    assert.equal(report.lineageEvents, save.urbanFabric.lineage.length);
    assert.ok(report.lineageEvents > 0);
    return report;
  });
  assert.equal(
    new Set(reports.map(({ canonicalHash }) => canonicalHash)).size,
    1,
  );
  const reloaded = inspectValid(
    serializeCore(hydrateCore(serializeCore(core))),
  );
  assert.deepEqual(reloaded, reports.at(-1));
});

test("the native CLI reads a save from a filesystem path", () => {
  const temp = mkdtempSync(join(tmpdir(), "prism-city-"));
  try {
    const save = serializeCore(
      new SimulationCore({ width: 18, height: 12, seed: 42 }),
    );
    const file = join(temp, "city λ.json");
    writeFileSync(file, JSON.stringify(save));
    const result = spawnSync(executable, [file], { encoding: "utf8" });
    assert.ifError(result.error);
    assert.equal(result.status, 0, result.stderr);
    assert.deepEqual(JSON.parse(result.stdout), inspectValid(save));
  } finally {
    rmSync(temp, { recursive: true, force: true });
  }
});

test("the native CLI rejects version mismatches and incomplete projections", () => {
  const save = serializeCore(playableCity());
  const noLand = { ...save, urbanFabric: undefined };
  for (const [candidate, category] of [
    [{ ...save, saveVersion: 16 }, "UnsupportedSourceVersion"],
    [
      { ...save, gameVersion: "0.14.0-real-estate" },
      "UnsupportedSourceVersion",
    ],
    [noLand, "Decode"],
    [{ ...save, clock: { ...save.clock, tick: -1 } }, "Decode"],
    [
      {
        ...save,
        world: {
          ...save.world,
          terrain: { ...save.world.terrain, samples: [] },
        },
      },
      "WorldValidation",
    ],
  ]) {
    const result = inspect(candidate);
    assert.ifError(result.error);
    assert.equal(result.status, 1, result.stderr);
    assert.equal(result.stdout, "");
    assert.match(result.stderr, new RegExp(category));
  }
});
