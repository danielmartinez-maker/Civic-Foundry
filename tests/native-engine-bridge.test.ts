import test from "node:test";
import assert from "node:assert/strict";
import type { WorldFoundation } from "../src/world/foundation/WorldFoundation.ts";
import {
  NativeEngineBridge,
  isNativeShadowEnabled,
  nativeShadowEnabledFromGlobal,
} from "../src/native/NativeEngineBridge.ts";
import {
  ShadowSimulationRunner,
  createShadowSimulationSessionIfEnabled,
} from "../src/native/ShadowSimulationRunner.ts";
import type {
  NativeEngineAddon,
  NativeEngineHandle,
} from "../src/native/NativeEngineTypes.ts";

function fakeAddon(): NativeEngineAddon & { calls: string[] } {
  const calls: string[] = [];
  const handle = {};
  return {
    calls,
    createEngine: () => {
      calls.push("create");
      return handle;
    },
    destroyEngine: () => {
      calls.push("destroy");
    },
    submitCommands: (_handle, json) => {
      calls.push(`submit:${json}`);
    },
    step: (_handle, ticks) => {
      calls.push(`step:${ticks}`);
    },
    loadV9: () => {
      calls.push("load");
    },
    saveV9: () => '{"saveVersion":9}',
    getSnapshot: () =>
      '{"hashVersion":1,"pendingCommands":[],"randomStreams":{},"seed":1,"speed":1,"tick":0}',
    getEvents: () => "[]",
    getDomainHash: (_handle: NativeEngineHandle, domain: string) => ({
      ownership: domain === "kernel" ? 1 : 2,
      version: 1,
      value: 42n,
    }),
  };
}

test("native bridge owns lifecycle and normalizes command order before shadow submission", () => {
  const addon = fakeAddon();
  const bridge = new NativeEngineBridge(addon, { seed: 1 });
  const normalized = bridge.submit([
    { sequence: 2, tick: 3, type: "b", payload: { b: 2 } },
    { sequence: 1, tick: 3, type: "a", payload: { a: 1 } },
  ]);
  assert.deepEqual(
    normalized.map((item) => item.sequence),
    [1, 2],
  );
  const submitted = addon.calls.find((call) => call.startsWith("submit:"));
  assert.ok(submitted);
  assert.deepEqual(JSON.parse(submitted.slice("submit:".length)), [
    { version: 1, sequence: 1, tick: 3, type: "a", payload: { a: 1 } },
    { version: 1, sequence: 2, tick: 3, type: "b", payload: { b: 2 } },
  ]);
  assert.deepEqual(normalized, [
    { sequence: 1, tick: 3, type: "a", payload: { a: 1 } },
    { sequence: 2, tick: 3, type: "b", payload: { b: 2 } },
  ]);
  bridge.dispose();
  bridge.dispose();
  assert.equal(addon.calls.filter((call) => call === "destroy").length, 1);
  assert.throws(() => bridge.step(), /disposed/);
});

test("native bridge rejects lossy payloads and normalizes JSON numeric semantics", () => {
  const addon = fakeAddon();
  const bridge = new NativeEngineBridge(addon);
  const sparseArray: unknown[] = Array(3);
  sparseArray[0] = 1;
  sparseArray[2] = 3;
  const invalidPayloads: ReadonlyArray<readonly [unknown, RegExp]> = [
    [undefined, /JSON-compatible/],
    [Number.NaN, /JSON-compatible/],
    [Number.POSITIVE_INFINITY, /JSON-compatible/],
    [Number.NEGATIVE_INFINITY, /JSON-compatible/],
    [1n, /JSON-compatible/],
    [{ nested: undefined }, /JSON-compatible/],
    [new Date(0), /JSON-compatible/],
    [sparseArray, /sparse arrays/],
  ];
  for (const [index, [payload, expected]] of invalidPayloads.entries()) {
    assert.throws(
      () =>
        bridge.submit([
          { sequence: index + 1, tick: 0, type: "invalid", payload },
        ]),
      expected,
    );
  }
  assert.throws(
    () =>
      bridge.submit([
        {
          sequence: Number.MAX_SAFE_INTEGER + 1,
          tick: 0,
          type: "unsafe-sequence",
          payload: null,
        },
      ]),
    /safe integer/,
  );
  assert.throws(
    () =>
      bridge.loadV9({
        saveVersion: 9,
        compatibility: { nonFinite: Number.NaN },
      }),
    /Save V9.*JSON-compatible/,
  );
  const normalized = bridge.submit([
    {
      sequence: 100,
      tick: 0,
      type: "negative-zero",
      payload: { value: -0 },
    },
  ]);
  const normalizedCommand = normalized[0];
  assert.ok(normalizedCommand);
  const payload = normalizedCommand.payload as Readonly<{ value: number }>;
  assert.equal(payload.value, 0);
  assert.equal(Object.is(payload.value, -0), false);
  bridge.dispose();
});

test("shadow runner feeds identical normalized commands to both runtimes and ignores unowned domains", () => {
  const addon = fakeAddon();
  const bridge = new NativeEngineBridge(addon);
  const received: number[][] = [];
  const steps: number[] = [];
  const runner = new ShadowSimulationRunner(
    {
      submit: (commands) =>
        received.push(commands.map((item) => item.sequence)),
      step: (ticks) => steps.push(ticks),
      domainHash: () => 42n,
    },
    bridge,
  );
  runner.submit([
    { sequence: 2, tick: 1, type: "b", payload: null },
    { sequence: 1, tick: 1, type: "a", payload: null },
  ]);
  runner.step(4);
  assert.deepEqual(received, [[1, 2]]);
  assert.deepEqual(steps, [4]);
  assert.deepEqual(
    runner.compareDomains(["kernel", "world"]).map((item) => ({
      domain: item.domain,
      ownership: item.native.ownership,
      matches: item.matches,
    })),
    [
      { domain: "kernel", ownership: "owned", matches: true },
      { domain: "world", ownership: "unowned", matches: undefined },
    ],
  );
  bridge.dispose();
});

test("native shadow mode is opt-in and disabled by default-like values", () => {
  assert.equal(isNativeShadowEnabled(undefined), false);
  assert.equal(isNativeShadowEnabled(false), false);
  assert.equal(isNativeShadowEnabled("0"), false);
  assert.equal(isNativeShadowEnabled("true"), true);
  assert.equal(isNativeShadowEnabled(true), true);
  assert.equal(nativeShadowEnabledFromGlobal({}), false);
  assert.equal(
    nativeShadowEnabledFromGlobal({ __CIVIC_NATIVE_SHADOW__: "1" }),
    true,
  );
});

test("shadow feature flag constructs a dev/test session only when explicitly enabled", () => {
  const reference = {
    submit: () => undefined,
    step: () => undefined,
    domainHash: () => 42n,
  };

  const disabledAddon = fakeAddon();
  const disabled = createShadowSimulationSessionIfEnabled(
    reference,
    disabledAddon,
    { seed: 3 },
    {},
  );
  assert.equal(disabled, null);
  assert.deepEqual(disabledAddon.calls, []);

  const enabledAddon = fakeAddon();
  const enabled = createShadowSimulationSessionIfEnabled(
    reference,
    enabledAddon,
    { seed: 3 },
    { __CIVIC_NATIVE_SHADOW__: "1" },
  );
  assert.ok(enabled);
  assert.deepEqual(enabledAddon.calls, ["create"]);
  enabled.runner.step(1);
  enabled.dispose();
  enabled.dispose();
  assert.equal(
    enabledAddon.calls.filter((call) => call === "destroy").length,
    1,
  );
});

test("world reference projection is deterministic and seed-sensitive", async () => {
  const native = await import("../src/native/ShadowSimulationRunner.ts");
  assert.equal(
    typeof Reflect.get(native, "projectWorldFoundation"),
    "function",
  );
  const project = Reflect.get(native, "projectWorldFoundation");
  const hash = Reflect.get(native, "hashWorldFoundation");
  const { SimulationCore } =
    await import("../src/simulation/core/SimulationCore.ts");
  const a = new SimulationCore({ width: 12, height: 8, seed: 41 }).world;
  const b = new SimulationCore({ width: 12, height: 8, seed: 41 }).world;
  const c = new SimulationCore({ width: 12, height: 8, seed: 42 }).world;
  assert.deepEqual(project(a), project(b));
  assert.equal(hash(a).value, hash(b).value);
  assert.notEqual(hash(a).value, hash(c).value);
});

test("world projection ignores list order and spatial-index rebuilds", async () => {
  const { SimulationCore } =
    await import("../src/simulation/core/SimulationCore.ts");
  const { WorldFoundation } =
    await import("../src/world/foundation/WorldFoundation.ts");
  const { projectWorldFoundation, hashWorldFoundation } =
    await import("../src/native/ShadowSimulationRunner.ts");
  const world = new SimulationCore({ width: 12, height: 8, seed: 43 }).world;
  const snapshot = world.snapshotAuthoritative();
  const reordered = WorldFoundation.restore({
    ...snapshot,
    geography: { entities: [...snapshot.geography.entities].reverse() },
    hydrology: {
      ...snapshot.hydrology,
      watersheds: [...snapshot.hydrology.watersheds].reverse(),
      channels: [...snapshot.hydrology.channels].reverse(),
    },
  });
  world.spatialIndex.rebuild([], []);
  assert.deepEqual(
    projectWorldFoundation(world),
    projectWorldFoundation(reordered),
  );
  assert.equal(
    hashWorldFoundation(world).value,
    hashWorldFoundation(reordered).value,
  );
});

test("world projection quantizes boundaries and rejects non-finite state", async () => {
  const { SimulationCore } =
    await import("../src/simulation/core/SimulationCore.ts");
  const { WorldFoundation } =
    await import("../src/world/foundation/WorldFoundation.ts");
  const { projectWorldFoundation } =
    await import("../src/native/ShadowSimulationRunner.ts");
  const snapshot = new SimulationCore({
    width: 12,
    height: 8,
    seed: 44,
  }).world.snapshotAuthoritative();
  const sample = snapshot.terrain.samples[0];
  assert.ok(sample);
  function at(elevationMeters: number) {
    assert.ok(sample);
    return WorldFoundation.restore({
      ...snapshot,
      terrain: {
        ...snapshot.terrain,
        samples: [
          { ...sample, elevationMeters },
          ...snapshot.terrain.samples.slice(1),
        ],
      },
    });
  }
  assert.equal(
    projectWorldFoundation(at(1.2345674)).terrain.samples[0]?.elevationMeters,
    1234567,
  );
  assert.equal(
    projectWorldFoundation(at(1.2345676)).terrain.samples[0]?.elevationMeters,
    1234568,
  );
  const channel = snapshot.hydrology.channels[0];
  assert.ok(channel);
  const invalid = WorldFoundation.restore({
    ...snapshot,
    hydrology: {
      ...snapshot.hydrology,
      channels: [
        { ...channel, capacityVolumeM3: Number.NaN },
        ...snapshot.hydrology.channels.slice(1),
      ],
    },
  });
  assert.throws(() => projectWorldFoundation(invalid), /finite/);
});

test("flood projection survives V9 hydration and leaves physical world unchanged through ticks", async () => {
  const { SimulationCore } =
    await import("../src/simulation/core/SimulationCore.ts");
  const { serializeCoreV9, hydrateCoreV9 } =
    await import("../src/save/save.ts");
  const { projectWorldFoundation, hashWorldFoundation } =
    await import("../src/native/ShadowSimulationRunner.ts");
  const core = new SimulationCore({ width: 12, height: 8, seed: 45 });
  const before = projectWorldFoundation(core.world);
  core.runDesignStorm({ id: "storm:80", rainfallMm: 80, durationHours: 2 });
  core.step(5);
  const after = projectWorldFoundation(core.world);
  assert.deepEqual(after.terrain, before.terrain);
  assert.deepEqual(after.geography, before.geography);
  assert.deepEqual(after.hydrology, before.hydrology);
  assert.notDeepEqual(after.lastFloodResult, before.lastFloodResult);
  const loaded = hydrateCoreV9(structuredClone(serializeCoreV9(core)));
  assert.deepEqual(projectWorldFoundation(loaded.world), after);
  assert.deepEqual(
    hashWorldFoundation(loaded.world).sections,
    hashWorldFoundation(core.world).sections,
  );
  assert.equal(
    hashWorldFoundation(loaded.world).value,
    hashWorldFoundation(core.world).value,
  );
});

test("seeded world fixtures match the version 2 semantic hashes", async () => {
  const { readFileSync } = await import("node:fs");
  const { SimulationCore } =
    await import("../src/simulation/core/SimulationCore.ts");
  const { TerrainGrid } = await import("../src/world/terrain/TerrainGrid.ts");
  const { serializeCoreV9, hydrateCoreV9 } =
    await import("../src/save/save.ts");
  const { hashWorldFoundation } =
    await import("../src/native/ShadowSimulationRunner.ts");
  const minimal = new SimulationCore({
    terrain: new TerrainGrid(
      2,
      2,
      Array.from({ length: 4 }, () => ({
        elevation: 0.5,
        water: false,
        buildable: true,
        biome: "grass" as const,
      })),
    ),
    seed: 1,
  });
  const generated = new SimulationCore({ seed: 42 });
  const flood = new SimulationCore({ width: 12, height: 8, seed: 45 });
  flood.runDesignStorm({ id: "storm:80", rainfallMm: 80, durationHours: 2 });
  flood.step(5);
  const saved = hydrateCoreV9(structuredClone(serializeCoreV9(flood)));
  const expected: unknown = JSON.parse(
    readFileSync(
      new URL("./fixtures/prism-world/hashes.json", import.meta.url),
      "utf8",
    ),
  );
  const actual = Object.fromEntries(
    Object.entries({ minimal, generated, flood, saved }).map(([name, core]) => [
      name,
      Object.fromEntries(
        Object.entries({
          value: hashWorldFoundation(core.world).value,
          ...hashWorldFoundation(core.world).sections,
        }).map(([key, value]) => [key, value.toString()]),
      ),
    ]),
  );
  assert.deepEqual(actual, expected);
  assert.equal(hashWorldFoundation(generated.world).version, 2);
});

test("world projection rounds signed ties away from zero and rejects unsafe magnitudes", async () => {
  const { SimulationCore } =
    await import("../src/simulation/core/SimulationCore.ts");
  const { projectWorldFoundation } =
    await import("../src/native/ShadowSimulationRunner.ts");
  const snapshot = new SimulationCore({
    width: 12,
    height: 8,
    seed: 44,
  }).world.snapshotAuthoritative();
  const sample = snapshot.terrain.samples[0];
  assert.ok(sample);
  const project = (value: number) =>
    projectWorldFoundation({
      snapshotAuthoritative: () => ({
        ...snapshot,
        terrain: {
          ...snapshot.terrain,
          samples: [
            {
              ...sample,
              slope: value / 1e8,
              soilDepthMeters: value / 1e5,
              elevationMeters: value / 1e6,
            },
            ...snapshot.terrain.samples.slice(1),
          ],
        },
      }),
    } as unknown as WorldFoundation).terrain.samples[0];
  for (const [input, expected] of [
    [2.5, 3],
    [-2.5, -3],
    [0, 0],
    [-0, 0],
  ] as const) {
    const result = project(input);
    assert.ok(result);
    assert.equal(result.slope, expected);
    assert.equal(result.soilDepthMeters, expected);
    assert.equal(result.elevationMeters, expected);
    assert.equal(Object.is(result.slope, -0), false);
  }
  assert.throws(
    () => project(Number.MAX_SAFE_INTEGER * 2),
    /range|safe|magnitude/i,
  );
});

test("world section hashes isolate hydrology changes", async () => {
  const { SimulationCore } =
    await import("../src/simulation/core/SimulationCore.ts");
  const { WorldFoundation } =
    await import("../src/world/foundation/WorldFoundation.ts");
  const { hashWorldFoundation } =
    await import("../src/native/ShadowSimulationRunner.ts");
  const world = new SimulationCore({ width: 12, height: 8, seed: 43 }).world;
  const snapshot = world.snapshotAuthoritative();
  const channel = snapshot.hydrology.channels[0];
  assert.ok(channel);
  const changed = WorldFoundation.restore({
    ...snapshot,
    hydrology: {
      ...snapshot.hydrology,
      channels: [
        { ...channel, capacityVolumeM3: channel.capacityVolumeM3 + 1 },
        ...snapshot.hydrology.channels.slice(1),
      ],
    },
  });
  const before = hashWorldFoundation(world);
  const after = hashWorldFoundation(changed);
  assert.notEqual(before.value, after.value);
  assert.notEqual(before.sections.hydrology, after.sections.hydrology);
  for (const key of Object.keys(
    before.sections,
  ) as (keyof typeof before.sections)[]) {
    if (key !== "hydrology")
      assert.equal(before.sections[key], after.sections[key]);
  }
  assert.deepEqual(hashWorldFoundation(world), before);
});
