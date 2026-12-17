import test from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { createRequire } from "node:module";
import type { WorldFoundation } from "../src/world/foundation/WorldFoundation.ts";
import type { CadastralSnapshot } from "../src/world/cadastre/CadastralTypes.ts";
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
  NativeDomainHash,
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
    loadProjectionInput: () => {},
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

test("a partially stepped shadow pair cannot advance or compare until reconstructed", () => {
  const createPair = (faultingSide?: "native" | "reference") => {
    let nativeTick = 0;
    let referenceTick = 0;
    const addon = fakeAddon();
    addon.step = (_handle, ticks) => {
      nativeTick += ticks;
      if (faultingSide === "native")
        throw new Error("test-only native failure");
    };
    addon.getDomainHash = () => ({
      ownership: 1,
      version: 1,
      value: BigInt(nativeTick),
    });
    const bridge = new NativeEngineBridge(addon);
    const runner = new ShadowSimulationRunner(
      {
        submit: () => {},
        step: (ticks) => {
          if (faultingSide === "reference")
            throw new Error("test-only reference failure");
          referenceTick += ticks;
        },
        domainHash: () => BigInt(referenceTick),
      },
      bridge,
    );
    return { runner, bridge, ticks: () => [nativeTick, referenceTick] };
  };
  for (const side of ["native", "reference"] as const) {
    const failed = createPair(side);
    try {
      assert.throws(
        () => failed.runner.step(),
        new RegExp(`test-only ${side} failure`),
      );
      assert.deepEqual(failed.ticks(), [1, 0]);
      const diagnostic = /faulted.*rebuild/i;
      assert.throws(() => failed.runner.step(), diagnostic);
      assert.throws(() => failed.runner.compareDomains(["kernel"]), diagnostic);
      assert.throws(() => failed.runner.submit([]), diagnostic);
      assert.deepEqual(failed.ticks(), [1, 0]);
    } finally {
      failed.bridge.dispose();
    }
    const healthy = createPair();
    try {
      healthy.runner.step();
      assert.deepEqual(healthy.ticks(), [1, 1]);
      assert.equal(healthy.runner.compareDomains(["kernel"])[0]?.matches, true);
    } finally {
      healthy.bridge.dispose();
    }
  }
});

type HashSignature = Pick<NativeDomainHash, "version" | "ownership"> & {
  domain: string;
};
type HashVariant = {
  properties: {
    domain: { enum: string[] };
    ownership: { enum: string[] };
    version: { const: number };
  };
};

function domainHashContractAccepts(hash: HashSignature): boolean {
  const schema = JSON.parse(
    readFileSync(
      new URL("../schemas/snapshots/domain-hash.schema.json", import.meta.url),
      "utf8",
    ),
  ) as { oneOf?: HashVariant[]; properties: HashVariant["properties"] };
  const variants = schema.oneOf ?? [{ properties: schema.properties }];
  return (
    variants.filter(
      ({ properties }) =>
        properties.domain.enum.includes(hash.domain) &&
        properties.ownership.enum.includes(hash.ownership) &&
        properties.version.const === hash.version,
    ).length === 1
  );
}

test("native domain hash contract distinguishes the exact version and ownership tuples", () => {
  const projectionDomains = [
    "cadastre",
    "buildings",
    "transportation",
    "population",
    "households",
    "economy",
    "realestate",
    "propertymarkets",
    "services",
    "utilities",
  ];
  assert.equal(
    domainHashContractAccepts({
      domain: "kernel",
      ownership: "owned",
      version: 1,
    }),
    true,
  );
  assert.equal(
    domainHashContractAccepts({
      domain: "world",
      ownership: "unowned",
      version: 1,
    }),
    true,
  );
  assert.equal(
    domainHashContractAccepts({
      domain: "world",
      ownership: "owned",
      version: 2,
    }),
    true,
  );
  for (const domain of projectionDomains) {
    for (const ownership of ["owned", "unowned"] as const) {
      assert.equal(
        domainHashContractAccepts({ domain, ownership, version: 1 }),
        true,
        domain,
      );
      assert.equal(
        domainHashContractAccepts({ domain, ownership, version: 2 }),
        false,
        domain,
      );
    }
  }
  for (const item of [
    { domain: "world", ownership: "owned", version: 1 },
    { domain: "world", ownership: "unowned", version: 2 },
    { domain: "world", ownership: "owned", version: 3 },
    { domain: "kernel", ownership: "unowned", version: 1 },
    { domain: "kernel", ownership: "owned", version: 2 },
    { domain: "unsupported", ownership: "owned", version: 1 },
  ] as const)
    assert.equal(domainHashContractAccepts(item), false, JSON.stringify(item));
});

test("shadow comparison labels reference-fed hashes and distinguishes unavailable comparisons", () => {
  const addon = fakeAddon();
  let loaded = false;
  addon.loadProjectionInput = () => {
    loaded = true;
  };
  addon.step = () => {
    loaded = false;
  };
  addon.getDomainHash = (_handle, domain) => ({
    ownership: domain === "kernel" || (domain === "world" && loaded) ? 1 : 2,
    version: 1,
    value: 42n,
  });
  const bridge = new NativeEngineBridge(addon);
  const runner = new ShadowSimulationRunner(
    {
      submit: () => {},
      step: () => {},
      domainHash: (domain) => (domain === "world" ? 43n : 42n),
    },
    bridge,
  );
  const [kernel, unavailable] = runner.compareDomains(["kernel", "world"]);
  assert.equal(kernel?.evidence, "unclassified-hash");
  assert.equal(kernel?.matches, true);
  assert.equal(unavailable?.evidence, "unavailable");
  assert.equal(unavailable?.matches, undefined);

  // The goal is to prove the label tracks input source, regardless of match.
  const core = { world: { snapshotAuthoritative: () => ({}) } };
  runner.loadReferenceProjections(
    core as unknown as Parameters<
      ShadowSimulationRunner["loadReferenceProjections"]
    >[0],
    ["world"],
  );
  const [projection] = runner.compareDomains(["world"]);
  assert.equal(projection?.native.ownership, "owned");
  assert.equal(projection?.evidence, "reference-snapshot");
  assert.equal(projection?.matches, false);
  runner.step();
  assert.equal(runner.compareDomains(["world"])[0]?.evidence, "unavailable");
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

test("shadow runner sends raw stepped world state to the projection loader", async () => {
  const { SimulationCore } =
    await import("../src/simulation/core/SimulationCore.ts");
  const core = new SimulationCore({ width: 4, height: 4, seed: 17 });
  const inputs: unknown[] = [];
  const addon = {
    ...fakeAddon(),
    loadProjectionInput: (
      _handle: NativeEngineHandle,
      _domain: string,
      json: string,
    ) => {
      inputs.push(JSON.parse(json));
    },
  };
  const bridge = new NativeEngineBridge(addon);
  const runner = new ShadowSimulationRunner(
    { submit: () => {}, step: (ticks) => core.step(ticks) },
    bridge,
  );
  runner.step(1);
  runner.loadReferenceProjections(core, ["world"]);
  assert.deepEqual(inputs[0], core.world.snapshotAuthoritative());
  bridge.dispose();
});

test("shadow runner loads the stepped household snapshots and people total", async () => {
  const core = await buildingCity(37);
  core.households.reconcile([
    {
      buildingId: "building:lot:1,1",
      band: "middle",
      tenure: "renter",
      residents: 10,
    },
  ]);
  let input: unknown;
  const addon = {
    ...fakeAddon(),
    loadProjectionInput: (
      _handle: NativeEngineHandle,
      _domain: string,
      json: string,
    ) => {
      input = JSON.parse(json);
    },
  };
  const bridge = new NativeEngineBridge(addon);
  const runner = new ShadowSimulationRunner(
    { submit: () => {}, step: (ticks) => core.step(ticks) },
    bridge,
  );
  try {
    runner.step(1);
    runner.loadReferenceProjections(core, ["households"]);
    assert.deepEqual(input, {
      households: core.households.snapshot(),
      people: core.households.people(),
      lifeCycle: core.households.lifeCycleSnapshot(),
    });
  } finally {
    bridge.dispose();
  }
});

test("shadow runner loads the stepped real estate registry snapshot", async () => {
  const core = await buildingCity(37);
  core.realEstate.registerOwner("owner:test", "landlord");
  let input: unknown;
  const addon = {
    ...fakeAddon(),
    loadProjectionInput: (
      _handle: NativeEngineHandle,
      _domain: string,
      json: string,
    ) => {
      input = JSON.parse(json);
    },
  };
  const bridge = new NativeEngineBridge(addon);
  const runner = new ShadowSimulationRunner(
    { submit: () => {}, step: (ticks) => core.step(ticks) },
    bridge,
  );
  try {
    runner.step(1);
    runner.loadReferenceProjections(core, ["realestate"]);
    assert.deepEqual(input, core.realEstate.snapshot());
  } finally {
    bridge.dispose();
  }
});

test("shadow runner loads water supply and wastewater snapshots", async () => {
  const core = await buildingCity(37);
  let input: unknown;
  const addon = {
    ...fakeAddon(),
    loadProjectionInput: (
      _handle: NativeEngineHandle,
      _domain: string,
      json: string,
    ) => {
      input = JSON.parse(json);
    },
  };
  const bridge = new NativeEngineBridge(addon);
  try {
    const runner = new ShadowSimulationRunner(
      { submit: () => {}, step: () => {} },
      bridge,
    );
    runner.loadReferenceProjections(core, ["utilities"]);
    assert.deepEqual(input, {
      waterSupply: core.waterSupply.snapshot(),
      wastewater: core.wastewater.snapshot(),
    });
  } finally {
    bridge.dispose();
  }
});

test("utilities reference hash matches the never-run fixture", async () => {
  const { hashUtilities } =
    await import("../src/native/ShadowSimulationRunner.ts");
  const { readFileSync } = await import("node:fs");
  const expected = JSON.parse(
    readFileSync(
      new URL("./fixtures/prism-utilities/hashes.json", import.meta.url),
      "utf8",
    ),
  ) as { neverRun: { value: string; waterSupply: string; wastewater: string } };
  const { SimulationCore } =
    await import("../src/simulation/core/SimulationCore.ts");
  const core = new SimulationCore({ width: 4, height: 4, seed: 37 });
  const hash = hashUtilities(core);
  assert.equal(hash.value.toString(), expected.neverRun.value);
  assert.equal(
    hash.sections.waterSupply.toString(),
    expected.neverRun.waterSupply,
  );
  assert.equal(
    hash.sections.wastewater.toString(),
    expected.neverRun.wastewater,
  );
});

test("shadow runner loads stepped property holdings and listings", async () => {
  const core = await buildingCity(37);
  let input: unknown;
  const addon = {
    ...fakeAddon(),
    loadProjectionInput: (
      _handle: NativeEngineHandle,
      _domain: string,
      json: string,
    ) => {
      input = JSON.parse(json);
    },
  };
  const bridge = new NativeEngineBridge(addon);
  const runner = new ShadowSimulationRunner(
    { submit: () => {}, step: (ticks) => core.step(ticks) },
    bridge,
  );
  try {
    runner.step(1);
    runner.loadReferenceProjections(core, ["propertymarkets"]);
    assert.deepEqual(input, {
      property: core.propertyMarket.snapshot(),
      markets: core.propertyMarkets.snapshot(),
    });
  } finally {
    bridge.dispose();
  }
});

test(
  "native addon compares all stepped core projection hashes",
  { skip: !process.env.CIVIC_NATIVE_ADDON_PATH },
  async () => {
    const addonPath = process.env.CIVIC_NATIVE_ADDON_PATH;
    assert.ok(addonPath);
    const addon = createRequire(import.meta.url)(
      addonPath,
    ) as NativeEngineAddon;
    const hashes = await import("../src/native/ShadowSimulationRunner.ts");
    const core = await buildingCity(37);
    const bridge = new NativeEngineBridge(addon, { seed: 37 });
    const domains = [
      "world",
      "cadastre",
      "buildings",
      "transportation",
      "households",
      "population",
      "economy",
      "realestate",
      "propertymarkets",
      "utilities",
      "services",
    ] as const;
    const referenceHashes = () => ({
      world: hashes.hashWorldFoundation(core.world).value,
      cadastre: hashes.hashCadastre(core.cadastre).value,
      buildings: hashes.hashBuildings(core.buildings).value,
      transportation: hashes.hashTransportation(core.transportation3R).value,
      households: hashes.hashHouseholds(core).value,
      population: hashes.hashPopulation(core).value,
      economy: hashes.hashEconomy(core).value,
      realestate: hashes.hashRealEstate(core).value,
      propertymarkets: hashes.hashPropertyMarkets(core).value,
      utilities: hashes.hashUtilities(core).value,
      services: hashes.hashServices(core).value,
    });
    const runner = new ShadowSimulationRunner(
      {
        submit: () => {},
        step: (ticks) => core.step(ticks),
        domainHash: (domain) => {
          const value = referenceHashes()[domain as (typeof domains)[number]];
          assert.notEqual(value, undefined);
          return value;
        },
      },
      bridge,
    );
    try {
      runner.step(3);
      const parcelId = core.buildings.listV2()[0]?.parcelIds[0];
      assert.ok(parcelId);
      if (!core.propertyMarket.ownerOf(parcelId))
        core.propertyMarket.registerHolding({
          parcelId,
          ownerId: "owner:market",
          reservationValue: 1250.5,
        });
      core.propertyMarkets.clear(
        [
          {
            stock: {
              buildingId: "building:lot:1,1",
              unitType: "standard",
              quality: "standard",
              units: 4,
              states: {
                owner_occupied: 0,
                rented: 0,
                listed_for_rent: 0,
                listed_for_sale: 4,
                vacant: 0,
                unavailable: 0,
              },
            },
            postedRent: 1000,
            impliedPricePerUnit: 100000,
            ownerId: "owner:market",
          },
        ],
        3,
        core.realEstate,
      );
      assert.ok(core.propertyMarket.snapshot().holdings.length > 0);
      assert.ok(core.propertyMarkets.snapshot().listings.length > 0);
      core.realEstate.postTransactions(
        [
          {
            id: `property:tx:${core.realEstate.snapshot().lastPostedTransaction + 1}`,
            tick: 1,
            parcelIds: ["parcel:1"],
            buyerId: "owner:buyer",
            sellerId: "owner:seller",
            purpose: "sale",
            price: 1000,
            landValue: 1000,
            improvementValue: 0,
          },
        ],
        () => "household",
      );
      assert.ok(core.realEstate.snapshot().transferVolume > 0);
      core.households.reconcile([
        {
          buildingId: "building:lot:1,1",
          band: "middle",
          tenure: "renter",
          residents: 10,
        },
      ]);
      core.households.lifeCycleMonth(50);
      assert.ok(core.households.snapshot().cohorts.length > 0);
      assert.equal(bridge.domainHash("world").ownership, "unowned");
      assert.ok(
        domainHashContractAccepts({
          domain: "kernel",
          ...bridge.domainHash("kernel"),
        }),
      );
      for (const domain of domains) {
        const unowned = bridge.domainHash(domain);
        assert.equal(unowned.ownership, "unowned", domain);
        assert.ok(domainHashContractAccepts({ domain, ...unowned }), domain);
      }
      runner.loadReferenceProjections(core, ["world"]);
      assert.equal(bridge.domainHash("economy").ownership, "unowned");
      runner.loadReferenceProjections(core, domains);
      for (const comparison of runner.compareDomains(domains)) {
        assert.equal(comparison.native.ownership, "owned", comparison.domain);
        assert.ok(
          domainHashContractAccepts({
            domain: comparison.domain,
            ...comparison.native,
          }),
          comparison.domain,
        );
        assert.equal(
          comparison.native.version,
          comparison.domain === "world" ? 2 : 1,
          comparison.domain,
        );
        assert.equal(comparison.matches, true, comparison.domain);
        assert.equal(
          comparison.evidence,
          "reference-snapshot",
          comparison.domain,
        );
      }
      runner.step(1);
      assert.equal(bridge.domainHash("world").ownership, "unowned");
    } finally {
      bridge.dispose();
    }
  },
);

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
  const fixtureInputs: unknown = JSON.parse(
    readFileSync(
      new URL("./fixtures/prism-world/inputs.json", import.meta.url),
      "utf8",
    ),
  );
  assert.deepEqual(
    fixtureInputs,
    Object.fromEntries(
      Object.entries({ minimal, generated, flood, saved }).map(
        ([name, core]) => [name, core.world.snapshotAuthoritative()],
      ),
    ),
  );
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

test("cadastre projection canonicalizes boundary traversal and ordering", async () => {
  const { CadastralGraph } =
    await import("../src/world/cadastre/CadastralGraph.ts");
  const native = await import("../src/native/ShadowSimulationRunner.ts");
  const hash = Reflect.get(native, "hashCadastre");
  assert.equal(typeof hash, "function");
  const snapshot = cadastreFixture();
  const graph = new CadastralGraph(snapshot);
  const parcel = snapshot.parcels[0];
  const block = snapshot.blocks[0];
  assert.ok(parcel && block);
  const reordered = new CadastralGraph({
    ...snapshot,
    nodes: [...snapshot.nodes].reverse(),
    edges: [...snapshot.edges].reverse(),
    parcels: [
      { ...parcel, boundaryEdgeIds: [...parcel.boundaryEdgeIds].reverse() },
    ],
    blocks: [{ ...block, boundary: [...block.boundary].reverse() }],
  });
  assert.deepEqual(hash(graph), hash(reordered));
  const rotated = new CadastralGraph({
    ...snapshot,
    parcels: [
      {
        ...parcel,
        boundaryEdgeIds: [
          ...parcel.boundaryEdgeIds.slice(1),
          parcel.boundaryEdgeIds[0] as string,
        ],
      },
    ],
    blocks: [
      {
        ...block,
        boundary: [
          ...block.boundary.slice(1),
          block.boundary[0] as { x: number; y: number },
        ],
      },
    ],
  });
  assert.deepEqual(hash(graph), hash(rotated));
});

function cadastreFixture(): CadastralSnapshot {
  return {
    nodes: [
      { id: "n0", point: { x: 0, y: 0 } },
      { id: "n1", point: { x: 40, y: 0 } },
      { id: "n2", point: { x: 40, y: 20 } },
      { id: "n3", point: { x: 0, y: 20 } },
    ],
    edges: [
      {
        id: "e0",
        fromNodeId: "n0",
        toNodeId: "n1",
        leftParcelId: "p0",
        kind: "street-frontage",
        roadRef: "south",
      },
      {
        id: "e1",
        fromNodeId: "n1",
        toNodeId: "n2",
        leftParcelId: "p0",
        kind: "property-boundary",
      },
      {
        id: "e2",
        fromNodeId: "n2",
        toNodeId: "n3",
        leftParcelId: "p0",
        kind: "property-boundary",
      },
      {
        id: "e3",
        fromNodeId: "n3",
        toNodeId: "n0",
        leftParcelId: "p0",
        kind: "property-boundary",
      },
    ],
    blocks: [
      {
        id: "block",
        boundary: [
          { x: 0, y: 0 },
          { x: 40, y: 0 },
          { x: 40, y: 20 },
          { x: 0, y: 20 },
        ],
        parcelIds: ["p0"],
        roadEdgeIds: ["e0"],
      },
    ],
    parcels: [
      {
        id: "p0",
        blockId: "block",
        boundaryEdgeIds: ["e0", "e1", "e2", "e3"],
        areaM2: 800,
        centroid: { x: 20, y: 10 },
        frontageEdgeIds: ["e0"],
        accessEdgeIds: ["e0"],
        zoningDistrictId: "R2",
        ownerId: "owner:a",
        historicalParentIds: [],
      },
    ],
    easements: [],
    lineage: [],
  };
}

test("cadastre projection rejects non-finite and degenerate geometry", async () => {
  const { projectCadastre } =
    await import("../src/native/ShadowSimulationRunner.ts");
  const { CadastralGraph } =
    await import("../src/world/cadastre/CadastralGraph.ts");
  const graph = new CadastralGraph(cadastreFixture());
  const make = (ring: readonly { x: number; y: number }[]) =>
    ({
      snapshot: () => graph.snapshot(),
      parcelPolygon: () => ring,
    }) as unknown as InstanceType<typeof CadastralGraph>;
  assert.throws(
    () =>
      projectCadastre(
        make([
          { x: NaN, y: 0 },
          { x: 1, y: 0 },
          { x: 0, y: 1 },
        ]),
      ),
    /finite/,
  );
  assert.throws(
    () =>
      projectCadastre(
        make([
          { x: 0, y: 0 },
          { x: 1, y: 0 },
          { x: 2, y: 0 },
        ]),
      ),
    /zero area/,
  );
  assert.throws(
    () =>
      projectCadastre(
        make([
          { x: 0, y: 0 },
          { x: 0, y: 0 },
          { x: 1, y: 0 },
        ]),
      ),
    /three distinct/,
  );
});

test("cadastre hash retains split and assembly lineage and agrees for twin mutations", async () => {
  const { CadastralGraph } =
    await import("../src/world/cadastre/CadastralGraph.ts");
  const { CadastralMutationSystem } =
    await import("../src/world/cadastre/CadastralMutationSystem.ts");
  const { hashCadastre } =
    await import("../src/native/ShadowSimulationRunner.ts");
  const graphs = [
    new CadastralGraph(cadastreFixture()),
    new CadastralGraph(cadastreFixture()),
  ];
  const initial = hashCadastre(
    graphs[0] as InstanceType<typeof CadastralGraph>,
  );
  for (const graph of graphs) {
    const mutation = new CadastralMutationSystem(graph);
    const split = mutation.splitParcel("p0", [
      { x: 20, y: 0 },
      { x: 20, y: 20 },
    ]);
    assert.equal(split.committed, true);
    const assembly = mutation.assembleParcels(split.resultingParcelIds);
    assert.equal(assembly.committed, true);
    assert.deepEqual(
      graph.snapshot().lineage.map((event) => event.kind),
      ["split", "assembly"],
    );
  }
  const a = graphs[0];
  const b = graphs[1];
  assert.ok(a && b);
  assert.deepEqual(hashCadastre(a), hashCadastre(b));
  assert.notEqual(hashCadastre(a).value, initial.value);
  assert.notEqual(hashCadastre(a).sections.lineage, initial.sections.lineage);
});

test("cadastre reference hash survives Save V9 hydration", async () => {
  const { SimulationCore } =
    await import("../src/simulation/core/SimulationCore.ts");
  const { serializeCoreV9, hydrateCoreV9 } =
    await import("../src/save/save.ts");
  const { hashCadastre } =
    await import("../src/native/ShadowSimulationRunner.ts");
  const core = new SimulationCore({ width: 12, height: 8, seed: 45 });
  const restored = hydrateCoreV9(structuredClone(serializeCoreV9(core)));
  assert.deepEqual(
    hashCadastre(core.cadastre),
    hashCadastre(restored.cadastre),
  );
});

test("seeded cadastre fixtures match reference hashes after twin core mutations", async () => {
  const { readFileSync } = await import("node:fs");
  const { SimulationCore } =
    await import("../src/simulation/core/SimulationCore.ts");
  const { TerrainGrid } = await import("../src/world/terrain/TerrainGrid.ts");
  const { hashCadastre } =
    await import("../src/native/ShadowSimulationRunner.ts");
  const create = (seed: number) => {
    const terrain = new TerrainGrid(
      8,
      6,
      Array.from({ length: 48 }, () => ({
        elevation: 0.5,
        water: false,
        buildable: true,
        biome: "grass" as const,
      })),
    );
    const core = new SimulationCore({ terrain, seed, startingFunds: 300000 });
    assert.equal(
      core.buildRoad(
        [
          { x: 0, y: 2 },
          { x: 1, y: 2 },
          { x: 2, y: 2 },
          { x: 3, y: 2 },
          { x: 4, y: 2 },
        ],
        "local",
      ).ok,
      true,
    );
    core.paintZone(
      [
        { x: 1, y: 1 },
        { x: 2, y: 1 },
        { x: 3, y: 1 },
      ],
      "residential",
    );
    core.rebuildCadastreFromLegacyState();
    return core;
  };
  const a = create(37),
    b = create(37),
    c = create(38);
  assert.ok(a.cadastre.listParcels().length > 0);
  assert.deepEqual(hashCadastre(a.cadastre), hashCadastre(b.cadastre));
  for (const core of [a, b]) {
    const parcel = core.cadastre.listParcels()[0];
    assert.ok(parcel);
    const ring = core.cadastre.parcelPolygon(parcel.id);
    const xs = ring.map((p) => p.x),
      ys = ring.map((p) => p.y);
    const x = (Math.min(...xs) + Math.max(...xs)) / 2;
    const result = core.cadastralMutations.splitParcel(parcel.id, [
      { x, y: Math.min(...ys) },
      { x, y: Math.max(...ys) },
    ]);
    assert.equal(result.committed, true);
  }
  assert.deepEqual(hashCadastre(a.cadastre), hashCadastre(b.cadastre));
  const { serializeCoreV9, hydrateCoreV9 } =
    await import("../src/save/save.ts");
  const restored = hydrateCoreV9(structuredClone(serializeCoreV9(a)));
  assert.deepEqual(hashCadastre(restored.cadastre), hashCadastre(a.cadastre));
  const actual = Object.fromEntries(
    Object.entries({ mutated: a, baseline: c }).map(([name, core]) => {
      const hash = hashCadastre(core.cadastre);
      return [
        name,
        Object.fromEntries(
          Object.entries({ value: hash.value, ...hash.sections }).map(
            ([key, value]) => [key, value.toString()],
          ),
        ),
      ];
    }),
  );
  const expected: unknown = JSON.parse(
    readFileSync(
      new URL("./fixtures/prism-cadastre/hashes.json", import.meta.url),
      "utf8",
    ),
  );
  assert.deepEqual(actual, expected);
  const fixtureInputs: unknown = JSON.parse(
    readFileSync(
      new URL("./fixtures/prism-cadastre/inputs.json", import.meta.url),
      "utf8",
    ),
  );
  assert.deepEqual(
    fixtureInputs,
    Object.fromEntries(
      Object.entries({ mutated: a, baseline: c }).map(([name, core]) => {
        const snapshot = core.cadastre.snapshot();
        return [
          name,
          {
            ...snapshot,
            parcels: snapshot.parcels.map((parcel) => ({
              ...parcel,
              boundary: core.cadastre.parcelPolygon(parcel.id),
            })),
          },
        ];
      }),
    ),
  );

  for (const core of [a, b]) {
    const split = core.cadastre
      .listLineage()
      .find((event) => event.kind === "split");
    assert.ok(split);
    assert.equal(
      core.cadastralMutations.assembleParcels(split.resultingParcelIds)
        .committed,
      true,
    );
  }
  assert.deepEqual(hashCadastre(a.cadastre), hashCadastre(b.cadastre));
});

test("cadastre projection rejects non-finite lineage ticks", async () => {
  const { CadastralGraph } =
    await import("../src/world/cadastre/CadastralGraph.ts");
  const { projectCadastre } =
    await import("../src/native/ShadowSimulationRunner.ts");
  const graph = new CadastralGraph(cadastreFixture());
  const invalid = {
    ...graph.snapshot(),
    lineage: [
      {
        id: "bad",
        tick: NaN,
        kind: "split" as const,
        sourceParcelIds: [],
        resultingParcelIds: [],
      },
    ],
  };
  const source = {
    snapshot: () => invalid,
    parcelPolygon: (id: string) => graph.parcelPolygon(id),
  } as unknown as InstanceType<typeof CadastralGraph>;
  assert.throws(() => projectCadastre(source), /finite/);
});

test("right-of-way and easement mutations change their authoritative sections", async () => {
  const { CadastralGraph } =
    await import("../src/world/cadastre/CadastralGraph.ts");
  const { CadastralMutationSystem } =
    await import("../src/world/cadastre/CadastralMutationSystem.ts");
  const { hashCadastre } =
    await import("../src/native/ShadowSimulationRunner.ts");
  const graph = new CadastralGraph(cadastreFixture());
  const mutation = new CadastralMutationSystem(graph);
  const before = hashCadastre(graph);
  assert.equal(
    mutation.createEasement(["p0"], "utility", [
      { x: 8, y: 0 },
      { x: 8, y: 20 },
    ]).committed,
    true,
  );
  const easement = hashCadastre(graph);
  assert.notEqual(easement.sections.easements, before.sections.easements);
  const id = graph.listEasements()[0]?.id;
  assert.ok(id);
  assert.equal(mutation.removeEasement(id).committed, true);
  assert.equal(
    mutation.dedicateRightOfWay("p0", [
      { x: 0, y: 0 },
      { x: 40, y: 0 },
      { x: 40, y: 4 },
      { x: 0, y: 4 },
    ]).committed,
    true,
  );
  const rightOfWay = hashCadastre(graph);
  assert.notEqual(rightOfWay.sections.edges, before.sections.edges);
  assert.notEqual(rightOfWay.sections.lineage, before.sections.lineage);
});

test("buildings projection isolates lifecycle and parcel reference changes", async () => {
  const { BuildingSystem } =
    await import("../src/simulation/buildings/BuildingSystem.ts");
  const native = await import("../src/native/ShadowSimulationRunner.ts");
  const hash = Reflect.get(native, "hashBuildings");
  assert.equal(typeof hash, "function");
  const buildings = new BuildingSystem();
  buildings.restoreV2([
    {
      id: "building:a",
      parcelIds: ["p2", "p1"],
      typologyId: "house",
      footprint: [
        { x: 0, y: 0 },
        { x: 10, y: 0 },
        { x: 0, y: 10 },
      ],
      grossFloorAreaM2: 50,
      usableFloorAreaM2: 45,
      heightMeters: 3,
      stories: 1,
      realizedFAR: 0.5,
      coverageRatio: 0.5,
      floors: [],
      status: "occupied",
      yearBuilt: 2000,
      projectCost: 100,
      entitlement: {
        approvalTick: 0,
        zoningDistrictId: "R2",
        approvedFAR: 1,
        approvedHeightMeters: 3,
        approvedUses: ["residential"],
      },
      lifecycle: {
        ageTicks: 0,
        condition: 100,
        structuralCondition: 100,
        systemsCondition: 100,
        exteriorCondition: 100,
        maintenanceBacklog: 0,
        deferredMaintenanceTicks: 0,
        effectiveAge: 0,
        vacancyDurationTicks: 0,
        distressScore: 0,
      },
    },
  ]);
  const initial = hash(buildings);
  const building = buildings.listV2()[0];
  assert.ok(building);
  buildings.restoreV2([
    { ...building, lifecycle: { ...building.lifecycle, ageTicks: 1 } },
  ]);
  const aged = hash(buildings);
  assert.notEqual(aged.sections.lifecycle, initial.sections.lifecycle);
  assert.equal(aged.sections.identity, initial.sections.identity);
  assert.equal(aged.sections.massing, initial.sections.massing);
  buildings.restoreV2([{ ...building, parcelIds: ["p3"] }]);
  const changed = hash(buildings);
  assert.notEqual(changed.sections.identity, initial.sections.identity);
  assert.equal(changed.sections.massing, initial.sections.massing);
  assert.equal(changed.sections.lifecycle, initial.sections.lifecycle);
});

async function buildingCity(seed: number) {
  const { SimulationCore } =
    await import("../src/simulation/core/SimulationCore.ts");
  const { TerrainGrid } = await import("../src/world/terrain/TerrainGrid.ts");
  const terrain = new TerrainGrid(
    8,
    6,
    Array.from({ length: 48 }, () => ({
      elevation: 0.5,
      water: false,
      buildable: true,
      biome: "grass" as const,
    })),
  );
  const core = new SimulationCore({ terrain, seed, startingFunds: 300000 });
  assert.equal(
    core.buildRoad(
      [
        { x: 0, y: 2 },
        { x: 1, y: 2 },
        { x: 2, y: 2 },
        { x: 3, y: 2 },
        { x: 4, y: 2 },
      ],
      "local",
    ).ok,
    true,
  );
  core.paintZone(
    [
      { x: 1, y: 1 },
      { x: 2, y: 1 },
      { x: 3, y: 1 },
    ],
    "residential",
  );
  core.buildings.restore([
    {
      id: "building:lot:1,1",
      lotId: "lot:1,1",
      x: 1,
      y: 1,
      zone: "residential",
      definitionId: "residential_cottage",
      status: "occupied",
      constructionStartedTick: 0,
      completionTick: 0,
    },
  ]);
  core.rebuildCadastreFromLegacyState();
  assert.ok(core.buildings.listV2().length);
  return core;
}

test("building projection preserves identity across actual parcel split and assembly", async () => {
  const { hashBuildings } =
    await import("../src/native/ShadowSimulationRunner.ts");
  const core = await buildingCity(37);
  const building = core.buildings.listV2()[0];
  assert.ok(building);
  const id = building.parcelIds[0];
  assert.ok(id);
  const ring = core.cadastre.parcelPolygon(id);
  const maxX = Math.max(...ring.map((p) => p.x));
  const buildingMaxX = Math.max(...building.footprint.map((p) => p.x));
  const x = (maxX + buildingMaxX) / 2;
  const before = hashBuildings(core.buildings);
  const split = core.cadastralMutations.splitParcel(id, [
    { x, y: Math.min(...ring.map((p) => p.y)) },
    { x, y: Math.max(...ring.map((p) => p.y)) },
  ]);
  assert.equal(split.committed, true);
  assert.equal(core.buildings.listV2()[0]?.id, building.id);
  const after = hashBuildings(core.buildings);
  assert.notEqual(after.sections.identity, before.sections.identity);
  assert.equal(after.sections.massing, before.sections.massing);
  assert.equal(after.sections.lifecycle, before.sections.lifecycle);
  assert.equal(
    core.cadastralMutations.assembleParcels(split.resultingParcelIds).committed,
    true,
  );
  assert.equal(core.buildings.listV2()[0]?.id, building.id);
  assert.notEqual(
    hashBuildings(core.buildings).sections.identity,
    after.sections.identity,
  );
});

test("building projection sorts buildings and references and rejects invalid data", async () => {
  const { hashBuildings, projectBuildings } =
    await import("../src/native/ShadowSimulationRunner.ts");
  const { BuildingSystem } =
    await import("../src/simulation/buildings/BuildingSystem.ts");
  const core = await buildingCity(37);
  const original = core.buildings.listV2()[0];
  assert.ok(original);
  const second = {
    ...original,
    id: "building:second",
    parcelIds: ["p2", "p1"],
  };
  const a = new BuildingSystem(),
    b = new BuildingSystem();
  a.restoreV2([original, second]);
  b.restoreV2([{ ...second, parcelIds: ["p1", "p2"] }, original]);
  assert.deepEqual(hashBuildings(a), hashBuildings(b));
  b.restoreV2([{ ...original, heightMeters: NaN }]);
  assert.throws(() => projectBuildings(b), /finite/);
  b.restoreV2([
    {
      ...original,
      entitlement: { ...original.entitlement, approvalTick: 1.5 },
    },
  ]);
  assert.throws(() => projectBuildings(b), /integer/);
  b.restoreV2([{ ...original, parcelIds: [] }]);
  assert.throws(() => projectBuildings(b), /parcel/);
});

test("seeded buildings hashes survive V9 hydration and twin continuation", async () => {
  const { readFileSync } = await import("node:fs");
  const { hashBuildings } =
    await import("../src/native/ShadowSimulationRunner.ts");
  const { serializeCoreV9, hydrateCoreV9 } =
    await import("../src/save/save.ts");
  const a = await buildingCity(37),
    twin = await buildingCity(37),
    other = await buildingCity(38);
  assert.deepEqual(
    hashBuildings(a.buildings),
    hashBuildings(hydrateCoreV9(structuredClone(serializeCoreV9(a))).buildings),
  );
  const before = hashBuildings(a.buildings);
  a.step(50);
  twin.step(50);
  const after = hashBuildings(a.buildings);
  assert.equal(after.sections.identity, before.sections.identity);
  assert.equal(after.sections.massing, before.sections.massing);
  assert.notEqual(after.sections.lifecycle, before.sections.lifecycle);
  assert.deepEqual(hashBuildings(a.buildings), hashBuildings(twin.buildings));
  const actual = Object.fromEntries(
    Object.entries({ aged: a, initial: other }).map(([name, core]) => {
      const hash = hashBuildings(core.buildings);
      return [
        name,
        Object.fromEntries(
          Object.entries({ value: hash.value, ...hash.sections }).map(
            ([key, value]) => [key, value.toString()],
          ),
        ),
      ];
    }),
  );
  const expected: unknown = JSON.parse(
    readFileSync(
      new URL("./fixtures/prism-buildings/hashes.json", import.meta.url),
      "utf8",
    ),
  );
  assert.deepEqual(actual, expected);
  const fixtureInputs: unknown = JSON.parse(
    readFileSync(
      new URL("./fixtures/prism-buildings/inputs.json", import.meta.url),
      "utf8",
    ),
  );
  assert.deepEqual(
    fixtureInputs,
    Object.fromEntries(
      Object.entries({ aged: a, initial: other }).map(([name, core]) => [
        name,
        core.buildings.listV2(),
      ]),
    ),
  );
});

test("building projection quantizes fractional tick durations", async () => {
  const { projectBuildings } =
    await import("../src/native/ShadowSimulationRunner.ts");
  const core = await buildingCity(37);
  const building = core.buildings.listV2()[0];
  assert.ok(building);
  core.buildings.restoreV2([
    {
      ...building,
      lifecycle: {
        ...building.lifecycle,
        ageTicks: 1.25,
        deferredMaintenanceTicks: 2.5,
        vacancyDurationTicks: 12.5000004,
      },
    },
  ]);
  const projected = projectBuildings(core.buildings);
  assert.equal(projected.lifecycle[0]?.lifecycle.ageTicks, 1250000);
  assert.equal(
    projected.lifecycle[0]?.lifecycle.deferredMaintenanceTicks,
    2500000,
  );
  assert.equal(
    projected.lifecycle[0]?.lifecycle.vacancyDurationTicks,
    12500000,
  );
});

test("transport projection separates control, parking, and incident changes", async () => {
  const { hashTransportation } =
    await import("../src/native/ShadowSimulationRunner.ts");
  const core = await buildingCity(37);
  const runtime = core.transportation3R;
  runtime.refreshNetwork(core.roads, core.transportationGraph);
  const junction = runtime.networkSnapshot().junctions[0];
  const segment = runtime.networkSnapshot().segments[0];
  assert.ok(junction);
  assert.ok(segment);
  runtime.parking.upsert({
    id: "p",
    destinationId: "d",
    capacity: 3,
    occupied: 0,
    legal: true,
    pricePerTrip: 2,
    baseSearchTicks: 1.25,
    curbRegulation: "metered",
  });
  const initial = hashTransportation(runtime);
  runtime.intersections.setControlType(junction.id, "signal");
  const control = hashTransportation(runtime);
  assert.notEqual(control.sections.control, initial.sections.control);
  for (const key of ["network", "routing", "parking", "incidents"] as const)
    assert.equal(control.sections[key], initial.sections[key]);
  assert.equal(runtime.parking.reserve("d", "vehicle"), "p");
  const parking = hashTransportation(runtime);
  assert.notEqual(parking.sections.parking, control.sections.parking);
  for (const key of ["network", "control", "routing", "incidents"] as const)
    assert.equal(parking.sections[key], control.sections[key]);
  runtime.incidents.upsert({
    id: "crash",
    kind: "crash",
    segmentId: segment.id,
    laneIds: [],
    startTick: 0,
    endTick: 10,
    capacityMultiplier: 0.5,
    traversalPenaltyTicks: 1,
    requiredResponse: "police",
  });
  const incident = hashTransportation(runtime);
  assert.notEqual(incident.sections.incidents, parking.sections.incidents);
  for (const key of ["network", "control", "routing", "parking"] as const)
    assert.equal(incident.sections[key], parking.sections[key]);
});

test("transport hashes survive insertion order, save hydration, and cache rebuild", async () => {
  const { hashTransportation } =
    await import("../src/native/ShadowSimulationRunner.ts");
  const { serializeCore, hydrateCore } = await import("../src/save/save.ts");
  const a = await buildingCity(37),
    b = await buildingCity(37);
  const facility = {
    destinationId: "building:lot:1,1",
    capacity: 4,
    occupied: 0,
    legal: true,
    pricePerTrip: 1,
    baseSearchTicks: 2,
    curbRegulation: "metered" as const,
  };
  a.transportation3R.parking.upsert({ ...facility, id: "a" });
  a.transportation3R.parking.upsert({ ...facility, id: "b" });
  b.transportation3R.parking.upsert({ ...facility, id: "b" });
  b.transportation3R.parking.upsert({ ...facility, id: "a" });
  assert.deepEqual(
    hashTransportation(a.transportation3R),
    hashTransportation(b.transportation3R),
  );
  const before = hashTransportation(a.transportation3R);
  const restored = hydrateCore(structuredClone(serializeCore(a)));
  assert.deepEqual(hashTransportation(restored.transportation3R), before);
  restored.transportation3R.dynamicRouting.restore(
    restored.transportation3R.dynamicRouting.snapshot(),
  );
  restored.transportation3R.refreshNetwork(
    restored.roads,
    restored.transportationGraph,
  );
  assert.deepEqual(hashTransportation(restored.transportation3R), before);
});

test("transport projection rejects non-finite network values", async () => {
  const { projectTransportation } =
    await import("../src/native/ShadowSimulationRunner.ts");
  const core = await buildingCity(37);
  const junction = core.transportation3R.networkSnapshot().junctions[0];
  assert.ok(junction);
  const mutable = junction as { x: number };
  const x = mutable.x;
  mutable.x = NaN;
  assert.throws(() => projectTransportation(core.transportation3R), /finite/);
  mutable.x = x;
});

test("transport projection carries signal timing integers and rejects fractional ones", async () => {
  const { projectTransportation, hashTransportation } =
    await import("../src/native/ShadowSimulationRunner.ts");
  const { serializeCore, hydrateCore } = await import("../src/save/save.ts");
  const core = await buildingCity(37);
  const runtime = core.transportation3R;
  runtime.refreshNetwork(core.roads, core.transportationGraph);
  const junction = runtime.networkSnapshot().junctions[0];
  assert.ok(junction);
  const custom = {
    cycleTicks: 40,
    horizontalThroughTicks: 15,
    horizontalLeftTicks: 5,
    verticalThroughTicks: 15,
    verticalLeftTicks: 5,
    phaseOffsetTicks: 3,
  };
  const before = hashTransportation(runtime);
  runtime.intersections.setSignalTiming(junction.id, custom);
  const projected = projectTransportation(runtime) as unknown as {
    control: {
      signalTimings?: readonly Readonly<{
        junctionId: string;
        timing: Record<string, unknown>;
      }>[];
    };
  };
  assert.deepEqual(projected.control.signalTimings, [
    { junctionId: junction.id, timing: custom },
  ]);
  const after = hashTransportation(runtime);
  assert.notEqual(after.sections.control, before.sections.control);
  for (const key of ["network", "routing", "parking", "incidents"] as const)
    assert.equal(after.sections[key], before.sections[key]);

  const restored = hydrateCore(structuredClone(serializeCore(core)));
  assert.deepEqual(hashTransportation(restored.transportation3R), after);

  // Forge a fractional timing past restore() validation (the setter, restore
  // and hydration all reject one) to prove the projection itself enforces
  // integer timing fields instead of quantizing them to six decimals.
  const overrides = (
    runtime.intersections as unknown as {
      signalTimingOverrides: Map<string, Record<string, number>>;
    }
  ).signalTimingOverrides;
  assert.ok(overrides.get(junction.id));
  overrides.set(junction.id, { ...custom, cycleTicks: 40.5 });
  assert.throws(() => projectTransportation(runtime), /safe integer/);
});

test("transport hashes match between seeded cores after traffic ticks", async () => {
  const { hashTransportation } =
    await import("../src/native/ShadowSimulationRunner.ts");
  const a = await buildingCity(37),
    b = await buildingCity(37);
  a.step(50);
  b.step(50);
  assert.deepEqual(
    hashTransportation(a.transportation3R),
    hashTransportation(b.transportation3R),
  );
});

test("transport fixture records deterministic reference hashes with traffic", async () => {
  const { readFileSync } = await import("node:fs");
  const { hashTransportation } =
    await import("../src/native/ShadowSimulationRunner.ts");
  const a = await buildingCity(37),
    b = await buildingCity(37);
  for (const core of [a, b]) {
    const edge = core.transportationGraph.edges[0];
    assert.ok(edge);
    core.traffic.restoreState({
      vehicles: [
        {
          id: "v1",
          tripId: "t1",
          purpose: "commute",
          travelerWeight: 8,
          originBuildingId: "a",
          destinationBuildingId: "b",
          edgeIds: [edge.id],
          currentEdgeIndex: 0,
          edgeProgressTicks: 0,
          departureTick: 0,
          accumulatedDelayTicks: 0,
          freeFlowTicks: edge.freeFlowTicks,
          status: "moving",
        },
      ],
      outcomes: [],
      nextVehicleId: 2,
      completedTrips: 0,
      failedTrips: 0,
      congestionEpoch: 0,
    });
  }
  const flatten = (core: typeof a) => {
    const hash = hashTransportation(core.transportation3R);
    return Object.fromEntries(
      Object.entries({ value: hash.value, ...hash.sections }).map(
        ([key, value]) => [key, value.toString()],
      ),
    );
  };
  const initial = flatten(a);
  a.step(25);
  b.step(25);
  assert.deepEqual(flatten(a), flatten(b));
  const actual = { initial, afterTraffic: flatten(a) };
  const expected: unknown = JSON.parse(
    readFileSync(
      new URL("./fixtures/prism-transportation/hashes.json", import.meta.url),
      "utf8",
    ),
  );
  assert.deepEqual(actual, expected);
});

test("population projects fractional household weights deterministically and detaches snapshots", async () => {
  const { hashPopulation, projectPopulation } =
    await import("../src/native/ShadowSimulationRunner.ts");
  const a = await buildingCity(37),
    b = await buildingCity(37);
  const homes = [
    {
      buildingId: "building:lot:1,1",
      band: "middle" as const,
      tenure: "renter" as const,
      residents: 10,
    },
    {
      buildingId: "building:lot:1,1",
      band: "lower" as const,
      tenure: "owner" as const,
      residents: 3,
    },
  ];
  a.population.restore(13);
  b.population.restore(13);
  a.households.reconcile(homes);
  b.households.reconcile([...homes].reverse());
  a.households.lifeCycleMonth(50);
  b.households.lifeCycleMonth(50);
  assert.ok(
    a.households
      .snapshot()
      .cohorts.some((c) => !Number.isInteger(c.households)),
  );
  assert.deepEqual(hashPopulation(a), hashPopulation(b));
  const projection = projectPopulation(a);
  assert.equal(
    projection.households.cohorts[0]?.households,
    Math.round(a.households.snapshot().cohorts[0]!.households * 1e6),
  );
  const before = hashPopulation(a);
  const snapshot = a.households.snapshot();
  a.households.restore({
    ...snapshot,
    cohorts: snapshot.cohorts.map((cohort, index) =>
      index === 0 ? { ...cohort, savings: cohort.savings + 1 } : cohort,
    ),
  });
  const changed = hashPopulation(a);
  assert.notEqual(changed.sections.households, before.sections.households);
  assert.equal(changed.sections.aggregate, before.sections.aggregate);
  assert.equal(changed.sections.lifeCycle, before.sections.lifeCycle);
  assert.notDeepEqual(projection, projectPopulation(a));
});

test("population projection survives current save hydration and rejects fractional timestamps", async () => {
  const { hashPopulation, projectPopulation } =
    await import("../src/native/ShadowSimulationRunner.ts");
  const { serializeCore, hydrateCore } = await import("../src/save/save.ts");
  const core = await buildingCity(37);
  // Place the residents through the tick systems so housing placements, the
  // population and the household cohorts agree: save hydration now legitimately
  // rejects a hand-built state where they disagree.
  core.population.restore(10);
  core.step(50);
  core.households.lifeCycleMonth(50);
  assert.deepEqual(
    hashPopulation(hydrateCore(structuredClone(serializeCore(core)))),
    hashPopulation(core),
  );
  core.households.lifeCycleMonth(50.5);
  assert.throws(() => projectPopulation(core), /lastMonthTick.*safe integer/);
});

test("population fixture records weighted reference hashes", async () => {
  const { readFileSync } = await import("node:fs");
  const { hashPopulation } =
    await import("../src/native/ShadowSimulationRunner.ts");
  const core = await buildingCity(37);
  core.population.restore(10);
  core.households.reconcile([
    {
      buildingId: "building:lot:1,1",
      band: "middle",
      tenure: "renter",
      residents: 10,
    },
  ]);
  const flatten = () => {
    const hash = hashPopulation(core);
    return Object.fromEntries(
      Object.entries({ value: hash.value, ...hash.sections }).map(
        ([key, value]) => [key, value.toString()],
      ),
    );
  };
  const initial = flatten();
  core.households.lifeCycleMonth(50);
  const actual = { initial, afterLifeCycle: flatten() };
  const expected: unknown = JSON.parse(
    readFileSync(
      new URL("./fixtures/prism-population/hashes.json", import.meta.url),
      "utf8",
    ),
  );
  assert.deepEqual(actual, expected);
});

test("economy projects persisted firm accounts and conserves the ledger", async () => {
  const { projectEconomy } =
    await import("../src/native/ShadowSimulationRunner.ts");
  const core = await buildingCity(37);
  const projection = projectEconomy(core);
  assert.deepEqual(projection.accounts, { accounts: [] });
  assert.equal(
    Object.values(projection.ledger.balances).reduce(
      (sum, balance) => sum + balance,
      0,
    ),
    0,
  );
});

async function economyCity() {
  const { SimulationCore } =
    await import("../src/simulation/core/SimulationCore.ts");
  const { TerrainGrid } = await import("../src/world/terrain/TerrainGrid.ts");
  const terrain = new TerrainGrid(
    40,
    24,
    Array.from({ length: 960 }, () => ({
      elevation: 0.5,
      water: false,
      buildable: true,
      biome: "grass" as const,
    })),
  );
  const core = new SimulationCore({
    terrain,
    startingFunds: 1_000_000,
    seed: 77,
  });
  core.buildRoad(
    Array.from({ length: 40 }, (_, x) => ({ x, y: 12 })),
    "collector",
  );
  for (let x = 4; x <= 12; x++) core.paintZone([{ x, y: 11 }], "residential");
  for (let x = 22; x <= 27; x++) core.paintZone([{ x, y: 11 }], "commercial");
  for (let x = 28; x <= 34; x++) core.paintZone([{ x, y: 11 }], "industrial");
  for (const [x, y] of [
    [6, 13],
    [10, 13],
    [14, 13],
  ] as const)
    core.placeUtility("power", x, y);
  for (const [x, y] of [
    [18, 13],
    [22, 13],
    [26, 13],
  ] as const)
    core.placeUtility("water", x, y);
  for (const [x, y] of [
    [30, 13],
    [33, 13],
    [36, 13],
  ] as const)
    core.placeUtility("landfill", x, y);
  return core;
}

test("economy projection is deterministic on a live seeded ledger and survives hydration", async () => {
  const { hashEconomy, projectEconomy } =
    await import("../src/native/ShadowSimulationRunner.ts");
  const { serializeCore, hydrateCore } = await import("../src/save/save.ts");
  const a = await economyCity(),
    b = await economyCity();
  a.step(1200);
  b.step(1200);
  const snapshot = a.firmAccounts.snapshot();
  assert.ok(snapshot.accounts.length > 0);
  assert.ok(snapshot.flows.inputs > 0);
  assert.deepEqual(hashEconomy(a), hashEconomy(b));
  assert.deepEqual(
    hashEconomy(hydrateCore(structuredClone(serializeCore(a)))),
    hashEconomy(a),
  );
  const projected = projectEconomy(a);
  assert.equal(
    Object.values(projected.ledger.balances).reduce(
      (sum, value) => sum + value,
      0,
    ) +
      projected.accounts.accounts.reduce(
        (sum, account) => sum + account.cash,
        0,
      ),
    0,
  );
  assert.deepEqual(
    projected.accounts.accounts,
    snapshot.accounts
      .map((account) => ({
        ...account,
        last: Object.fromEntries(
          Object.entries(account.last).sort(([a], [b]) =>
            a < b ? -1 : a > b ? 1 : 0,
          ),
        ),
      }))
      .map((account) =>
        Object.fromEntries(
          Object.entries(account).sort(([a], [b]) =>
            a < b ? -1 : a > b ? 1 : 0,
          ),
        ),
      ),
  );
  a.step(300);
  assert.notDeepEqual(projected, projectEconomy(a));
});

test("economy sorts firm IDs and isolates account and ledger hashes", async () => {
  const { hashEconomy, projectEconomy } =
    await import("../src/native/ShadowSimulationRunner.ts");
  const core = await economyCity();
  core.step(1200);
  const original = core.firmAccounts.snapshot();
  const first = original.accounts[0];
  assert.ok(first);
  const two = {
    ...original,
    accounts: [first, { ...first, firmId: "firm:999", cash: 0 }],
  };
  core.firmAccounts.restore(two);
  const before = hashEconomy(core);
  const projected = projectEconomy(core);
  const snapshot = core.firmAccounts.snapshot.bind(core.firmAccounts);
  Object.defineProperty(core.firmAccounts, "snapshot", {
    configurable: true,
    value: () => {
      const state = snapshot();
      return {
        ...state,
        accounts: [...state.accounts].reverse(),
        balances: Object.fromEntries(Object.entries(state.balances).reverse()),
      };
    },
  });
  assert.deepEqual(hashEconomy(core), before);
  assert.deepEqual(projectEconomy(core), projected);
  delete (core.firmAccounts as unknown as { snapshot?: unknown }).snapshot;
  core.firmAccounts.restore({
    ...two,
    accounts: two.accounts.map((account, i) =>
      i === 0 ? { ...account, cycles: account.cycles + 1 } : account,
    ),
  });
  const accountsChanged = hashEconomy(core);
  assert.notEqual(accountsChanged.sections.accounts, before.sections.accounts);
  assert.equal(accountsChanged.sections.ledger, before.sections.ledger);
  core.firmAccounts.restore({
    ...two,
    flows: { ...two.flows, revenue: two.flows.revenue + 1 },
  });
  const ledgerChanged = hashEconomy(core);
  assert.equal(ledgerChanged.sections.accounts, before.sections.accounts);
  assert.notEqual(ledgerChanged.sections.ledger, before.sections.ledger);
});

test("economy rejects fractional and unsafe persisted money and counts", async () => {
  const { projectEconomy } =
    await import("../src/native/ShadowSimulationRunner.ts");
  const core = await economyCity();
  core.step(1200);
  const original = core.firmAccounts.snapshot();
  const account = original.accounts[0];
  assert.ok(account);
  for (const [field, value] of [
    ["cash", 0.5],
    ["cycles", 1.5],
    ["debt", Number.MAX_SAFE_INTEGER + 1],
  ] as const) {
    Object.defineProperty(core.firmAccounts, "snapshot", {
      configurable: true,
      value: () => ({
        ...original,
        accounts: [{ ...account, [field]: value }],
      }),
    });
    assert.throws(
      () => projectEconomy(core),
      new RegExp(`${field}.*safe integer`),
    );
  }
  Object.defineProperty(core.firmAccounts, "snapshot", {
    configurable: true,
    value: () => ({
      ...original,
      flows: { ...original.flows, inputs: 1.5 },
    }),
  });
  assert.throws(() => projectEconomy(core), /inputs.*safe integer/);
});

test("economy fixture records live seeded reference hashes", async () => {
  const { readFileSync } = await import("node:fs");
  const { hashEconomy } =
    await import("../src/native/ShadowSimulationRunner.ts");
  const core = await economyCity();
  const flatten = () => {
    const hash = hashEconomy(core);
    return Object.fromEntries(
      Object.entries({ value: hash.value, ...hash.sections }).map(
        ([key, value]) => [key, value.toString()],
      ),
    );
  };
  const initial = flatten();
  core.step(1200);
  const after1200 = flatten();
  core.step(300);
  const actual = { initial, after1200, after1500: flatten() };
  const expected: unknown = JSON.parse(
    readFileSync(
      new URL("./fixtures/prism-economy/hashes.json", import.meta.url),
      "utf8",
    ),
  );
  assert.deepEqual(actual, expected);
});

test("services projection exposes detached persisted authorities", async () => {
  const { projectServices } =
    await import("../src/native/ShadowSimulationRunner.ts");
  const core = await economyCity();
  const projection = projectServices(core);
  assert.deepEqual(Object.keys(projection), [
    "dispatch",
    "facilities",
    "institutions",
    "vehicles",
  ]);
  assert.deepEqual(projection.facilities.facilities, []);
  core.serviceDispatch.createJob("fire_response", "building:1", 1, 0.5);
  assert.equal(projection.dispatch.jobs.length, 0);
});

async function servicesCity() {
  const core = await economyCity();
  for (const [type, x] of [
    ["fire_station", 1],
    ["police_station", 2],
    ["clinic", 3],
    ["elementary_school", 5],
    ["landfill", 7],
  ] as const) {
    assert.equal(core.placeServiceFacility(type, x, 13).ok, true);
  }
  return core;
}

test("services live projection is deterministic, survives hydration, and preserves next tick", async () => {
  const { projectServices, hashServices } =
    await import("../src/native/ShadowSimulationRunner.ts");
  const { serializeCore, hydrateCore } = await import("../src/save/save.ts");
  const a = await servicesCity(),
    b = await servicesCity();
  // The first projection synchronizes opening records; compare against an untouched twin.
  projectServices(a);
  a.step(1);
  b.step(1);
  assert.deepEqual(serializeCore(a), serializeCore(b));
  a.step(299);
  b.step(299);
  assert.deepEqual(hashServices(a), hashServices(b));
  assert.equal(a.services.listFacilities().length, 5);
  assert.ok(
    a.civicInstitutions.snapshot().facilities.every((item) => item.staff > 0),
  );
  assert.deepEqual(
    hashServices(hydrateCore(structuredClone(serializeCore(a)))),
    hashServices(a),
  );
});

test("services sorts unordered records, preserves waiting order, and isolates sections", async () => {
  const { projectServices, hashServices } =
    await import("../src/native/ShadowSimulationRunner.ts");
  const core = await servicesCity();
  core.step(50);
  const before = hashServices(core);
  const facilities = core.services.listFacilities.bind(core.services);
  Object.defineProperty(core.services, "listFacilities", {
    configurable: true,
    value: () => facilities().reverse(),
  });
  assert.deepEqual(hashServices(core), before);
  delete (core.services as unknown as { listFacilities?: unknown })
    .listFacilities;
  core.serviceDispatch.createJob("fire_response", "building:1", 50, 0.4);
  const changed = hashServices(core);
  assert.notEqual(changed.sections.dispatch, before.sections.dispatch);
  assert.equal(changed.sections.facilities, before.sections.facilities);
  assert.equal(changed.sections.institutions, before.sections.institutions);
  assert.equal(changed.sections.vehicles, before.sections.vehicles);
  const original = core.civicInstitutions.snapshot();
  assert.ok(original.healthcare);
  const waiting = [
    { facilityId: "service:3", patients: 1, arrivedTick: 50, stayTicks: 5 },
    { facilityId: "service:3", patients: 2, arrivedTick: 50, stayTicks: 8 },
  ];
  core.civicInstitutions.restore({
    ...original,
    healthcare: { ...original.healthcare, waiting },
  });
  assert.deepEqual(
    projectServices(core).institutions.healthcare?.waiting,
    waiting,
  );
  const ordered = hashServices(core);
  core.civicInstitutions.restore({
    ...original,
    healthcare: { ...original.healthcare, waiting: [...waiting].reverse() },
  });
  assert.notEqual(
    hashServices(core).sections.institutions,
    ordered.sections.institutions,
  );
});

test("services reject fractional discrete values and quantize real values", async () => {
  const { projectServices } =
    await import("../src/native/ShadowSimulationRunner.ts");
  const core = await servicesCity();
  const snapshot = core.civicInstitutions.snapshot();
  const record = snapshot.facilities[0];
  assert.ok(record);
  Object.defineProperty(core.civicInstitutions, "snapshot", {
    configurable: true,
    value: () => ({ ...snapshot, facilities: [{ ...record, staff: 1.5 }] }),
  });
  assert.throws(() => projectServices(core), /staff.*safe integer/);
  Object.defineProperty(core.civicInstitutions, "snapshot", {
    configurable: true,
    value: () => ({
      ...snapshot,
      facilities: [{ ...record, condition: 1.2345678 }],
    }),
  });
  assert.equal(
    projectServices(core).institutions.facilities[0]?.condition,
    1234568,
  );
});

test("services fixture records seeded reference hashes", async () => {
  const { readFileSync } = await import("node:fs");
  const { hashServices } =
    await import("../src/native/ShadowSimulationRunner.ts");
  const core = await servicesCity();
  const flatten = () => {
    const hash = hashServices(core);
    return Object.fromEntries(
      Object.entries({ value: hash.value, ...hash.sections }).map(
        ([key, value]) => [key, value.toString()],
      ),
    );
  };
  const initial = flatten();
  core.step(300);
  const actual = { initial, after300: flatten() };
  const expected: unknown = JSON.parse(
    readFileSync(
      new URL("./fixtures/prism-services/hashes.json", import.meta.url),
      "utf8",
    ),
  );
  assert.deepEqual(actual, expected);
});

test("households projection preserves weighted people and sorted detached cohorts", async () => {
  const { projectHouseholds } =
    await import("../src/native/ShadowSimulationRunner.ts");
  const core = await buildingCity(37);
  core.households.reconcile([
    {
      buildingId: "building:lot:1,1",
      band: "middle",
      tenure: "renter",
      residents: 10,
    },
  ]);
  const projection = projectHouseholds(core);
  assert.equal(projection.people, 10_000_000);
  assert.equal(projection.households.cohorts[0]?.type, "couple");
  assert.equal(projection.lifeCycle.lastMonthTick, -1);
  core.households.lifeCycleMonth(50);
  assert.equal(projection.lifeCycle.lastMonthTick, -1);
  assert.equal(projectHouseholds(core).lifeCycle.lastMonthTick, 50);
});

test("households fixture records snapshots and reference hashes", async () => {
  const { readFileSync } = await import("node:fs");
  const { hashHouseholds } =
    await import("../src/native/ShadowSimulationRunner.ts");
  const core = await buildingCity(37);
  core.households.reconcile([
    {
      buildingId: "building:lot:1,1",
      band: "middle",
      tenure: "renter",
      residents: 10,
    },
  ]);
  const snapshot = () => ({
    people: core.households.people(),
    households: core.households.snapshot(),
    lifeCycle: core.households.lifeCycleSnapshot(),
  });
  const hash = () => {
    const result = hashHouseholds(core);
    return Object.fromEntries(
      Object.entries({ value: result.value, ...result.sections }).map(
        ([key, value]) => [key, value.toString()],
      ),
    );
  };
  const initial = snapshot();
  const initialHash = hash();
  core.households.lifeCycleMonth(50);
  const inputs: unknown = JSON.parse(
    readFileSync(
      new URL("./fixtures/prism-households/inputs.json", import.meta.url),
      "utf8",
    ),
  );
  const hashes: unknown = JSON.parse(
    readFileSync(
      new URL("./fixtures/prism-households/hashes.json", import.meta.url),
      "utf8",
    ),
  );
  assert.deepEqual({ initial, afterLifeCycle: snapshot() }, inputs);
  assert.deepEqual({ initial: initialHash, afterLifeCycle: hash() }, hashes);
});

test("real estate projection sorts owners and preserves ledger cents", async () => {
  const { RealEstateRegistry } =
    await import("../src/simulation/development/PropertyMarketSystem.ts");
  const { projectRealEstate } =
    await import("../src/native/ShadowSimulationRunner.ts");
  const realEstate = new RealEstateRegistry();
  realEstate.registerOwner("owner:z", "landlord");
  realEstate.registerOwner("owner:a", "household");
  realEstate.postTransactions(
    [
      {
        id: "property:tx:1",
        tick: 1,
        parcelIds: ["parcel:1"],
        buyerId: "owner:a",
        sellerId: "owner:z",
        purpose: "sale",
        price: 1000,
        landValue: 1000,
        improvementValue: 0,
      },
    ],
    () => "household",
  );
  const projection = projectRealEstate({ realEstate });
  assert.deepEqual(
    projection.owners.map((owner) => owner.ownerId),
    ["owner:a", "owner:z"],
  );
  assert.equal(projection.ledger.transferVolume, 100000);
  assert.equal(projection.ledger.lastPostedTransaction, 1);
  assert.equal(
    Object.values(projection.ledger.balances).reduce((a, b) => a + b, 0) +
      projection.owners.reduce((a, owner) => a + owner.cash, 0),
    0,
  );
});

test("real estate fixture records owner registry hashes before and after a sale", async () => {
  const { readFileSync } = await import("node:fs");
  const { RealEstateRegistry } =
    await import("../src/simulation/development/PropertyMarketSystem.ts");
  const { hashRealEstate } =
    await import("../src/native/ShadowSimulationRunner.ts");
  const realEstate = new RealEstateRegistry();
  realEstate.registerOwner("owner:z", "landlord");
  realEstate.registerOwner("owner:a", "household");
  const hash = () => {
    const result = hashRealEstate({ realEstate });
    return Object.fromEntries(
      Object.entries({ value: result.value, ...result.sections }).map(
        ([key, value]) => [key, value.toString()],
      ),
    );
  };
  const initial = realEstate.snapshot();
  const initialHash = hash();
  realEstate.postTransactions(
    [
      {
        id: "property:tx:1",
        tick: 1,
        parcelIds: ["parcel:1"],
        buyerId: "owner:a",
        sellerId: "owner:z",
        purpose: "sale",
        price: 1000,
        landValue: 1000,
        improvementValue: 0,
      },
    ],
    () => "household",
  );
  const inputs: unknown = JSON.parse(
    readFileSync(
      new URL("./fixtures/prism-realestate/inputs.json", import.meta.url),
      "utf8",
    ),
  );
  const hashes: unknown = JSON.parse(
    readFileSync(
      new URL("./fixtures/prism-realestate/hashes.json", import.meta.url),
      "utf8",
    ),
  );
  assert.deepEqual({ initial, afterSale: realEstate.snapshot() }, inputs);
  assert.deepEqual({ initial: initialHash, afterSale: hash() }, hashes);
});

test("real estate projection rejects fractional and unsafe ledger cents", async () => {
  const { RealEstateRegistry } =
    await import("../src/simulation/development/PropertyMarketSystem.ts");
  const { projectRealEstate } =
    await import("../src/native/ShadowSimulationRunner.ts");
  const realEstate = new RealEstateRegistry();
  const snapshot = realEstate.snapshot();
  for (const transferVolume of [1.5, Number.MAX_SAFE_INTEGER + 1]) {
    realEstate.snapshot = () => ({ ...snapshot, transferVolume });
    assert.throws(() => projectRealEstate({ realEstate }), /safe integer/);
  }
});

test("property market projection sorts holdings and converts dollar values to cents", async () => {
  const { PropertyMarketSystem, PropertyMarkets } =
    await import("../src/simulation/development/PropertyMarketSystem.ts");
  const { projectPropertyMarkets } =
    await import("../src/native/ShadowSimulationRunner.ts");
  const propertyMarket = new PropertyMarketSystem([
    { parcelId: "z", ownerId: "seller", reservationValue: 12.345 },
    { parcelId: "a", ownerId: "seller", reservationValue: 7.5 },
  ]);
  const propertyMarkets = new PropertyMarkets();
  propertyMarket.transact({
    tick: 1,
    parcelIds: ["z", "a"],
    buyerId: "buyer",
    sellerId: "seller",
    purpose: "sale",
    price: 21.25,
    landValue: 20.25,
    improvementValue: 1,
  });
  const projection = projectPropertyMarkets({
    propertyMarket,
    propertyMarkets,
  });
  assert.deepEqual(
    projection.property.holdings.map((holding) => holding.parcelId),
    ["a", "z"],
  );
  assert.equal(projection.property.holdings[1]?.reservationValue, 1235);
  assert.equal(projection.property.transactions[0]?.price, 2125);
  assert.equal(projection.markets.priceIndex, 10000);
});

test("property market fixture reproduces reference hashes before and after a sale", async () => {
  const { readFileSync } = await import("node:fs");
  const { PropertyMarketSystem, PropertyMarkets } =
    await import("../src/simulation/development/PropertyMarketSystem.ts");
  const { hashPropertyMarkets, projectPropertyMarkets } =
    await import("../src/native/ShadowSimulationRunner.ts");
  const propertyMarket = new PropertyMarketSystem();
  const propertyMarkets = new PropertyMarkets();
  const inputs = JSON.parse(
    readFileSync(
      new URL("./fixtures/prism-propertymarkets/inputs.json", import.meta.url),
      "utf8",
    ),
  ) as Record<
    string,
    {
      property: ReturnType<typeof propertyMarket.snapshot>;
      markets: ReturnType<typeof propertyMarkets.snapshot>;
    }
  >;
  const hashes = JSON.parse(
    readFileSync(
      new URL("./fixtures/prism-propertymarkets/hashes.json", import.meta.url),
      "utf8",
    ),
  ) as Record<string, unknown>;
  for (const name of ["initial", "afterSale"]) {
    const input = inputs[name];
    assert.ok(input);
    propertyMarket.restore(input.property);
    propertyMarkets.restore(input.markets);
    const hash = hashPropertyMarkets({ propertyMarket, propertyMarkets });
    assert.deepEqual(
      Object.fromEntries(
        Object.entries({ value: hash.value, ...hash.sections }).map(
          ([key, value]) => [key, value.toString()],
        ),
      ),
      hashes[name],
    );
  }
  assert.equal(
    projectPropertyMarkets({ propertyMarket, propertyMarkets }).markets
      .comparables.length,
    1,
  );
  const snapshot = propertyMarkets.snapshot();
  propertyMarkets.snapshot = () => ({ ...snapshot, saleVolume: 1.5 });
  assert.throws(
    () => projectPropertyMarkets({ propertyMarket, propertyMarkets }),
    /safe integer/,
  );
});

test("property market projection rejects cents outside the safe integer range", async () => {
  const { PropertyMarketSystem, PropertyMarkets } =
    await import("../src/simulation/development/PropertyMarketSystem.ts");
  const { projectPropertyMarkets } =
    await import("../src/native/ShadowSimulationRunner.ts");
  const propertyMarket = new PropertyMarketSystem([
    { parcelId: "p", ownerId: "seller", reservationValue: 90071992547409.92 },
  ]);
  assert.throws(
    () =>
      projectPropertyMarkets({
        propertyMarket,
        propertyMarkets: new PropertyMarkets(),
      }),
    /safe integer/,
  );
});
