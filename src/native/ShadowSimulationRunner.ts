import {
  NativeEngineBridge,
  nativeShadowEnabledFromGlobal,
} from "./NativeEngineBridge.ts";
import type {
  NativeCommand,
  NativeDomainHash,
  NativeEngineAddon,
} from "./NativeEngineTypes.ts";

export type ShadowReferenceRuntime = Readonly<{
  submit: (commands: readonly NativeCommand[]) => void;
  step: (ticks: number) => void;
  domainHash?: (domain: string) => bigint;
}>;

export type ShadowDomainComparison = Readonly<{
  domain: string;
  native: NativeDomainHash;
  reference?: bigint;
  matches?: boolean;
}>;

export type ShadowSimulationSession = Readonly<{
  runner: ShadowSimulationRunner;
  dispose: () => void;
}>;

export class ShadowSimulationRunner {
  private readonly reference: ShadowReferenceRuntime;
  private readonly native: NativeEngineBridge;

  constructor(reference: ShadowReferenceRuntime, native: NativeEngineBridge) {
    this.reference = reference;
    this.native = native;
  }

  submit(commands: readonly NativeCommand[]): void {
    const normalized = this.native.submit(commands);
    this.reference.submit(normalized);
  }

  step(ticks = 1): void {
    this.native.step(ticks);
    this.reference.step(ticks);
  }

  compareDomains(
    domains: readonly string[],
  ): readonly ShadowDomainComparison[] {
    return Object.freeze(
      domains.map((domain) => {
        const native = this.native.domainHash(domain);
        if (native.ownership === "unowned" || !this.reference.domainHash)
          return Object.freeze({ domain, native });
        const reference = this.reference.domainHash(domain);
        return Object.freeze({
          domain,
          native,
          reference,
          matches: reference === native.value,
        });
      }),
    );
  }
}

export function createShadowSimulationSessionIfEnabled(
  reference: ShadowReferenceRuntime,
  addon: NativeEngineAddon,
  config: Readonly<{
    seed?: number;
    startTick?: number;
    speed?: 0 | 1 | 2 | 4;
  }> = {},
  scope: unknown = globalThis,
): ShadowSimulationSession | null {
  if (!nativeShadowEnabledFromGlobal(scope)) return null;

  const bridge = new NativeEngineBridge(addon, config);
  const runner = new ShadowSimulationRunner(reference, bridge);
  return Object.freeze({
    runner,
    dispose: () => bridge.dispose(),
  });
}

// Version 2 uses the same sorted JSON / UTF-8 FNV-1a contract as the native
// domain hashes. Quantization is a proposed reference policy, not parity proof.
import type { WorldFoundation } from "../world/foundation/WorldFoundation.ts";
import type { WorldFoundationSnapshot } from "../world/foundation/WorldFoundationTypes.ts";

function worldPrecision(key: string): number {
  if (["slope", "aspectRadians", "x", "y"].includes(key)) return 8;
  if (
    [
      "soilDepthMeters",
      "bearingCapacityKpa",
      "bedrockDepthMeters",
      "groundwaterDepthMeters",
      "elevation",
    ].includes(key)
  )
    return 5;
  return 6;
}

function normalizeWorldValue(value: unknown, key = ""): unknown {
  if (typeof value === "number") {
    if (!Number.isFinite(value)) throw new Error(`world ${key} must be finite`);
    const integerKeys = [
      "width",
      "height",
      "seed",
      "outletIndex",
      "memberCount",
      "upstreamAreaCells",
      "fromIndex",
      "toIndex",
      "receiver",
      "flowAccumulation",
      "accumulation",
    ];
    if (integerKeys.includes(key) && !Number.isInteger(value))
      throw new Error("world " + key + " must be an integer");
    const scaled = integerKeys.includes(key)
      ? value
      : value * 10 ** worldPrecision(key);
    if (!Number.isFinite(scaled) || Math.abs(scaled) > 2 ** 53)
      throw new Error("world " + key + " exceeds the safe magnitude range");
    const magnitude = Math.abs(scaled);
    const whole = Math.floor(magnitude);
    const rounded = whole + (magnitude - whole >= 0.5 ? 1 : 0);
    return rounded === 0 ? 0 : scaled < 0 ? -rounded : rounded;
  }
  if (Array.isArray(value))
    return value.map((item) => normalizeWorldValue(item, key));
  if (value !== null && typeof value === "object") {
    const input = value as Record<string, unknown>;
    const result: Record<string, unknown> = {};
    for (const name of Object.keys(input).sort())
      result[name] = normalizeWorldValue(input[name], name);
    return result;
  }
  return value;
}

/** A detached canonical JSON projection; the source world remains authoritative. */
export function projectWorldFoundation(
  world: WorldFoundation,
): WorldFoundationSnapshot {
  const snapshot = world.snapshotAuthoritative();
  const compareId = (a: { id: string }, b: { id: string }): number =>
    a.id < b.id ? -1 : a.id > b.id ? 1 : 0;
  return normalizeWorldValue({
    ...snapshot,
    geography: { entities: [...snapshot.geography.entities].sort(compareId) },
    hydrology: {
      ...snapshot.hydrology,
      watersheds: [...snapshot.hydrology.watersheds].sort(compareId),
      channels: [...snapshot.hydrology.channels].sort(compareId),
    },
  }) as WorldFoundationSnapshot;
}

/** Reference hash, independent of the native domain's ownership status. */
export function hashWorldFoundation(world: WorldFoundation): Readonly<{
  version: 2;
  value: bigint;
  sections: Readonly<Record<keyof WorldFoundationSnapshot, bigint>>;
}> {
  const projection = projectWorldFoundation(world);
  const hashJson = (value: unknown): bigint => {
    const bytes = new TextEncoder().encode(JSON.stringify(value));
    let hash = 14_695_981_039_346_656_037n;
    for (const byte of bytes)
      hash = BigInt.asUintN(64, (hash ^ BigInt(byte)) * 1_099_511_628_211n);
    return hash;
  };
  const sections = Object.fromEntries(
    (Object.keys(projection) as (keyof WorldFoundationSnapshot)[]).map(
      (key) => [key, hashJson(projection[key])],
    ),
  ) as Record<keyof WorldFoundationSnapshot, bigint>;
  return { version: 2, value: hashJson(projection), sections };
}
