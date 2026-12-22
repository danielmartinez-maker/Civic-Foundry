import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";

import {
  hydrateCore,
  serializeCore,
  serializeLegacyCore,
} from "../src/save/save.ts";
import * as numberedSaves from "../src/save/saveV9.ts";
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

function playableCity(withSplit = true) {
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
  if (withSplit) splitCityParcel(core, splitCommand(core));
  return core;
}

function splitCommand(core) {
  const [parcel] = core.cadastre.listParcels();
  const polygon = core.cadastre.parcelPolygon(parcel.id);
  const xs = polygon.map(({ x }) => x);
  const ys = polygon.map(({ y }) => y);
  const middle = (Math.min(...xs) + Math.max(...xs)) / 2;
  return {
    kind: "split",
    parcelId: parcel.id,
    cutLine: [
      { x: middle, y: Math.min(...ys) },
      { x: middle, y: Math.max(...ys) },
    ],
  };
}

function splitCityParcel(core, command) {
  const split = core.cadastralMutations.splitParcel(
    command.parcelId,
    command.cutLine,
  );
  assert.equal(split.committed, true, split.rejectionReasons.join(", "));
}

const OLDEST_VERSION = 9;
const NEWEST_VERSION = 34;

function savesInEveryFormat(core) {
  const numbered = [];
  for (let version = OLDEST_VERSION; version < NEWEST_VERSION; version++) {
    const serialize = numberedSaves[`serializeCoreV${version}`];
    // V9 alone starts from the city instead of the previous envelope.
    numbered.push(serialize(core, numbered.at(-1)));
  }
  return [...numbered, serializeLegacyCore(core), serializeCore(core)];
}

test("native imports of every save format preserve spatial state and lineage", () => {
  const core = playableCity();
  const saves = savesInEveryFormat(core);
  const reports = saves.map((save) => {
    const report = inspectValid(save);
    assert.equal(report.saveVersion, save.saveVersion);
    assert.equal(report.saveFormat, save.saveFormat);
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
  assert.deepEqual(
    saves.slice(0, -1).map(({ saveVersion }) => saveVersion),
    Array.from(
      { length: NEWEST_VERSION - OLDEST_VERSION + 1 },
      (_, index) => OLDEST_VERSION + index,
    ),
  );
  assert.equal(saves.at(-1).saveFormat, 1);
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
  const core = playableCity();
  const save = serializeCore(core);
  const legacy = serializeLegacyCore(core);
  const noLand = { ...save, urbanFabric: undefined };
  for (const [candidate, category] of [
    [{ ...legacy, saveVersion: 35 }, "UnsupportedSourceVersion"],
    [{ ...legacy, saveVersion: 8 }, "UnsupportedSourceVersion"],
    [
      { ...legacy, gameVersion: "0.14.0-real-estate" },
      "UnsupportedSourceVersion",
    ],
    [{ ...save, saveFormat: 2 }, "UnsupportedSaveFormat"],
    [{ ...save, saveFormat: 0 }, "InvalidSaveMarkers"],
    [{ ...save, saveFormat: null }, "InvalidSaveMarkers"],
    [{ ...save, saveFormat: "1" }, "InvalidSaveMarkers"],
    [{ ...save, saveVersion: 34 }, "InvalidSaveMarkers"],
    [{ ...save, saveFormat: undefined }, "Decode"],
    [noLand, "Decode"],
    [{ ...save, clock: { ...save.clock, tick: -1 } }, "Decode"],
    [{ ...save, clock: { ...save.clock, tick: 2 ** 53 } }, "Decode"],
    [{ ...save, world: { ...save.world, seed: 2 ** 53 } }, "invalid-seed"],
    [
      {
        ...save,
        urbanFabric: {
          ...save.urbanFabric,
          lineage: [{ ...save.urbanFabric.lineage[0], tick: 2 ** 53 }],
        },
      },
      "invalid-lineage-tick",
    ],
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
    const load = () => hydrateCore(JSON.parse(JSON.stringify(candidate)));
    // Prism is stricter here: the game loads a lineage tick that no city can
    // reach. If this starts to throw, the two agree and this can go.
    if (category === "invalid-lineage-tick") assert.doesNotThrow(load);
    else assert.throws(load, `the game accepted ${category}`);
  }
});

test("the native replay CLI executes the same land edit as the live game", () => {
  const core = playableCity(false);
  const initial = serializeCore(core);
  const command = splitCommand(core);
  const run = (args, input) =>
    spawnSync(executable, args, {
      input: JSON.stringify(input),
      encoding: "utf8",
    });
  const successful = (result) => {
    assert.ifError(result.error);
    assert.equal(result.status, 0, result.stderr);
    return JSON.parse(result.stdout);
  };
  const history = successful(run(["--checkpoint", "-"], initial));
  assert.deepEqual(
    successful(run(["--replay", "-"], history)),
    inspectValid(initial),
  );

  const temp = mkdtempSync(join(tmpdir(), "prism-chrono-"));
  try {
    const file = join(temp, "checkpoint.json");
    writeFileSync(file, JSON.stringify(history));
    const edits = [
      { sequence: { tick: initial.clock.tick, phase: 0, ordinal: 0 }, command },
    ];
    const applied = successful(run(["--append", file, "-"], edits));
    assert.equal(applied.events.length, 1);
    splitCityParcel(core, command);
    assert.deepEqual(
      successful(run(["--replay", "-"], applied)),
      inspectValid(serializeCore(core)),
    );

    const corrupted = structuredClone(applied);
    corrupted.events[0].cadastreHash = "invalid";
    const rejected = run(["--replay", "-"], corrupted);
    assert.ifError(rejected.error);
    assert.equal(rejected.status, 1);
    assert.equal(rejected.stdout, "");
    assert.match(rejected.stderr, /EventHashMismatch/);
  } finally {
    rmSync(temp, { recursive: true, force: true });
  }
});
