// KRN-04: bounded replay and late-tick recovery audit for the live save format.
import { createHash } from "node:crypto";
import { SimulationCore } from "../src/simulation/core/SimulationCore.ts";
import { TerrainGrid } from "../src/world/terrain/TerrainGrid.ts";
import { hydrateCore, serializeCore } from "../src/save/save.ts";

const LIMIT_TICKS = 20_000;
const CADENCE_BOUNDARIES = [
  1, 9, 10, 49, 50, 99, 100, 249, 250, 499, 500, 999, 1000,
];
const REPLAY_BATCHES = [1, 7, 3, 23, 11, 31];
const HELP = [
  "Usage: node --experimental-strip-types scripts/audit-simulation-replay.mjs",
  "  [--seed 73] [--ticks 2000] [--fault-tick N]",
  "Runs a built-in synthetic mixed city twice, returns JSON evidence on stdout,",
  "and exits nonzero with the first divergent checkpoint and state path on stderr.",
  `Ticks are limited to ${LIMIT_TICKS}; the default probe faults just after halfway.`,
].join("\n");

function readInteger(raw, name, min, max) {
  if (typeof raw !== "string" || !/^(0|[1-9][0-9]*)$/.test(raw)) {
    throw new Error(
      `invalid ${name}: expected an integer from ${min} to ${max}`,
    );
  }
  const n = Number(raw);
  if (!Number.isSafeInteger(n) || n < min || n > max) {
    throw new Error(
      `invalid ${name}: expected an integer from ${min} to ${max}`,
    );
  }
  return n;
}

function optionsFrom(args) {
  const inputs = new Map();
  for (let i = 0; i < args.length; i += 2) {
    const key = args[i];
    if (!["--seed", "--ticks", "--fault-tick"].includes(key)) {
      throw new Error(`invalid option: ${key}\n${HELP}`);
    }
    if (inputs.has(key)) throw new Error(`duplicate option: ${key}`);
    inputs.set(key, args[i + 1]);
  }
  const seed = readInteger(
    inputs.has("--seed") ? inputs.get("--seed") : "73",
    "--seed",
    0,
    2_147_483_647,
  );
  const ticks = readInteger(
    inputs.has("--ticks") ? inputs.get("--ticks") : "2000",
    "--ticks",
    1,
    LIMIT_TICKS,
  );
  const faultTick = readInteger(
    inputs.has("--fault-tick")
      ? inputs.get("--fault-tick")
      : String(Math.floor(ticks / 2) + 1),
    "--fault-tick",
    1,
    ticks,
  );
  return { seed, ticks, faultTick };
}

function requireCondition(condition, detail) {
  if (!condition) throw new Error(detail);
}

function cells(x, count, y) {
  return Array.from({ length: count }, (_, i) => ({ x: x + i, y }));
}

function makeCity(seed) {
  const width = 24;
  const height = 16;
  const terrain = new TerrainGrid(
    width,
    height,
    Array.from({ length: width * height }, () => ({
      elevation: 0.5,
      water: false,
      buildable: true,
      biome: "grass",
    })),
  );
  const core = new SimulationCore({ terrain, seed, startingFunds: 2_000_000 });
  requireCondition(
    core.buildRoad(cells(2, 20, 8), "collector").ok,
    "fixture: collector road rejected",
  );
  for (const [x, count, zone] of [
    [3, 5, "residential"],
    [10, 4, "commercial"],
    [16, 4, "industrial"],
  ]) {
    requireCondition(
      core.paintZone(cells(x, count, 7), zone).painted === count,
      `fixture: ${zone} zoning incomplete`,
    );
  }
  requireCondition(
    core.placeUtility("power", 4, 9).ok,
    "fixture: power rejected",
  );
  requireCondition(
    core.placeUtility("water", 8, 9).ok,
    "fixture: water rejected",
  );
  requireCondition(
    core.placeServiceFacility("clinic", 12, 9).ok,
    "fixture: clinic rejected",
  );
  const a = core.transit.placeStop("surface_stop", 2, 9, core.treasury);
  const b = core.transit.placeStop("surface_stop", 20, 9, core.treasury);
  requireCondition(a.ok && a.id && b.ok && b.id, "fixture: bus stop rejected");
  const lineId = core.transit.createLine("bus", "Audit connector");
  requireCondition(
    core.setTransitLineStops(lineId, [a.id, b.id]).ok,
    "fixture: line stops rejected",
  );
  requireCondition(
    core.transit.setEnabled(lineId, true),
    "fixture: bus line rejected",
  );
  requireCondition(
    core.placeTransitDepot("bus_depot", 16, 9).ok,
    "fixture: bus depot rejected",
  );
  core.transit.setHeadway(lineId, 40);
  core.mobility.operations.setFleetLimit(lineId, 2);
  return { core, lineId };
}

const COMMAND_LOG = [
  {
    tick: 50,
    label: "halve parking meter rate",
    apply: (core) => core.setParkingMeterRate(0.5),
  },
  {
    tick: 225,
    label: "build local road spur",
    apply: (core) => {
      requireCondition(
        core.buildRoad(
          [
            { x: 21, y: 9 },
            { x: 21, y: 10 },
            { x: 21, y: 11 },
          ],
          "local",
        ).ok,
        "command: road spur rejected",
      );
    },
  },
  {
    tick: 400,
    label: "set bus fare to $1.50",
    apply: (core, lineId) => {
      requireCondition(
        core.transit.setFare(lineId, 1.5) === 1.5,
        "command: bus fare rejected",
      );
    },
  },
  {
    tick: 500,
    label: "remove final road spur cell",
    apply: (core) => {
      const result = core.bulldozeAt(21, 11);
      requireCondition(
        result.ok && result.kind === "road",
        "command: road spur removal rejected",
      );
    },
  },
];

function diskSave(core) {
  // Exercise the same JSON round-trip as a save file. Never write user data.
  return JSON.parse(JSON.stringify(serializeCore(core)));
}

function canonical(value) {
  if (Array.isArray(value)) return value.map(canonical);
  if (value === null || typeof value !== "object") return value;
  return Object.fromEntries(
    Object.keys(value)
      .sort()
      .map((key) => [key, canonical(value[key])]),
  );
}

function pointerPart(key) {
  return String(key).replaceAll("~", "~0").replaceAll("/", "~1");
}

function firstDifference(a, b, path = "") {
  if (Object.is(a, b)) return null;
  if (
    !a ||
    !b ||
    typeof a !== "object" ||
    typeof b !== "object" ||
    Array.isArray(a) !== Array.isArray(b)
  )
    return path || "/";
  if (Array.isArray(a)) {
    for (let i = 0; i < Math.max(a.length, b.length); i++) {
      if (i >= a.length || i >= b.length) return `${path}/${i}`;
      const difference = firstDifference(a[i], b[i], `${path}/${i}`);
      if (difference !== null) return difference;
    }
    return null;
  }
  for (const key of [
    ...new Set([...Object.keys(a), ...Object.keys(b)]),
  ].sort()) {
    const next = `${path}/${pointerPart(key)}`;
    if (!Object.hasOwn(a, key) || !Object.hasOwn(b, key)) return next;
    const difference = firstDifference(a[key], b[key], next);
    if (difference !== null) return difference;
  }
  return null;
}

function equalState(label, control, replay) {
  const canonicalControl = JSON.stringify(canonical(control));
  if (canonicalControl !== JSON.stringify(canonical(replay))) {
    throw new Error(
      `${label} diverged at ${firstDifference(control, replay) ?? "/"}`,
    );
  }
  return createHash("sha256").update(canonicalControl).digest("hex");
}

function stepInBatches(core, target) {
  let i = 0;
  while (core.clock.tick < target) {
    core.step(
      Math.min(
        REPLAY_BATCHES[i % REPLAY_BATCHES.length],
        target - core.clock.tick,
      ),
    );
    i++;
  }
}

function runtimeSnapshot(core) {
  return {
    commands: core.kernel.commands.snapshot(),
    events: core.kernel.events.snapshot(),
    random: core.kernel.random.snapshot(),
  };
}

function recoverAfterFault(core, faultTick) {
  requireCondition(
    core.clock.tick === faultTick - 1,
    "audit missed the pre-fault boundary",
  );
  const before = diskSave(core);
  const runtimeBefore = runtimeSnapshot(core);
  const injected = new Error("intentional replay audit fault");
  core.kernel.invariants.register({
    id: "zz-krn-04-replay-probe",
    cadence: { every: 1 },
    check: ({ tick, commands, events, random }) => {
      requireCondition(
        tick === faultTick,
        "fault probe fired on the wrong tick",
      );
      commands.enqueue({ type: "Krn04AuditSentinel", payload: null }, tick + 1);
      events.append(tick, {
        type: "Krn04AuditSentinel",
        source: "replay-audit",
        payload: null,
      });
      random.stream("krn-04-replay-audit").next();
      throw injected;
    },
  });
  let thrown;
  try {
    core.step(1);
  } catch (error) {
    thrown = error;
  }
  requireCondition(
    thrown instanceof Error && thrown.cause === injected,
    `expected injected failure at tick ${faultTick}; received ${thrown instanceof Error ? thrown.message : "no failure"}`,
  );
  requireCondition(
    core.kernel.diagnosticSnapshot().faulted,
    "failed kernel did not mark itself faulted",
  );
  const after = diskSave(core);
  equalState(`rollback of tick ${faultTick} save`, before, after);
  equalState(
    `rollback of tick ${faultTick} runtime`,
    runtimeBefore,
    runtimeSnapshot(core),
  );
  const restoredTick = core.clock.tick;
  requireCondition(
    restoredTick === faultTick - 1,
    "clock did not return to the pre-fault tick",
  );
  const recovered = hydrateCore(after);
  equalState(`recovery of tick ${faultTick} save`, after, diskSave(recovered));
  return {
    recovered,
    result: { attemptedTick: faultTick, restoredTick, runtimeRestored: true },
  };
}

function audit({ seed, ticks, faultTick }) {
  const { core: control, lineId: controlLine } = makeCity(seed);
  const { core: initialReplay, lineId: replayLine } = makeCity(seed);
  let replay = initialReplay;
  let recovery;
  const checkpoints = [];
  const roundTrips = [
    ...new Set([Math.floor(ticks / 3), Math.floor((2 * ticks) / 3)]),
  ].filter((tick) => tick > 0 && tick !== faultTick - 1);
  const commandLog = COMMAND_LOG.filter((command) => command.tick <= ticks);
  const commandsByTick = new Map(
    commandLog.map((command) => [command.tick, command]),
  );
  const boundaries = [
    ...new Set([
      ...CADENCE_BOUNDARIES,
      ...roundTrips,
      ...commandLog.map((command) => command.tick),
      faultTick - 1,
      faultTick,
      ticks,
    ]),
  ]
    .filter((tick) => tick > 0 && tick <= ticks)
    .sort((a, b) => a - b);
  const record = (tick, phase) => {
    const hash = equalState(
      `tick ${tick} (${phase})`,
      diskSave(control),
      diskSave(replay),
    );
    checkpoints.push({ tick, phase, hash });
  };
  record(0, "setup");
  for (const tick of boundaries) {
    control.step(tick - control.clock.tick);
    if (tick === faultTick) {
      const result = recoverAfterFault(replay, faultTick);
      replay = result.recovered;
      recovery = result.result;
    }
    stepInBatches(replay, tick);
    record(tick, tick === faultTick ? "recovered" : "advance");
    const command = commandsByTick.get(tick);
    if (command) {
      command.apply(control, controlLine);
      command.apply(replay, replayLine);
      record(tick, "commands");
    }
    if (roundTrips.includes(tick)) {
      replay = hydrateCore(diskSave(replay));
      record(tick, "round-trip");
    }
  }
  requireCondition(recovery, "audit did not execute recovery probe");
  return {
    schemaVersion: 1,
    fixture: "mixed-neighborhood-v1",
    seed,
    saveVersion: serializeCore(control).saveVersion,
    commands: commandLog.map(({ tick, label }) => ({ tick, label })),
    checkpoints,
    roundTrips,
    recovery,
    final: {
      tick: control.clock.tick,
      occupiedBuildings: control.buildings.occupied().length,
      population: control.population.population,
      activeTransitVehicles: control.mobility.vehicles.listVehicles().length,
    },
  };
}

try {
  const args = process.argv.slice(2);
  if (args.length === 1 && args[0] === "--help") console.log(HELP);
  else console.log(JSON.stringify(audit(optionsFrom(args)), null, 2));
} catch (error) {
  console.error(error instanceof Error ? error.message : String(error));
  process.exitCode = 1;
}
