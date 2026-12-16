import test from 'node:test';
import assert from 'node:assert/strict';
import { type TerrainCell, TerrainGrid } from '../src/world/terrain/TerrainGrid.ts';
import { RoadSystem } from '../src/world/roads/RoadSystem.ts';
import { LegacyRoadNetworkAdapter } from '../src/simulation/transportation/LegacyRoadNetworkAdapter.ts';
import { buildTurnMovements, movementEffectivePermissions } from '../src/simulation/transportation/TurnMovementBuilder.ts';
import { type TransportNetworkAuthority, VEHICLE_PERMISSION } from '../src/simulation/transportation/TransportNetworkTypes.ts';
import { DEFAULT_SIGNAL_TIMING, IntersectionControlSystem, validateSignalTiming, type IntersectionControlSnapshot, type SignalTiming } from '../src/simulation/traffic/IntersectionSystem.ts';

function flatTerrain(width = 10, height = 10): TerrainGrid {
  const cells: TerrainCell[] = Array.from({ length: width * height }, () => ({
    elevation: 0.5,
    water: false,
    buildable: true,
    biome: 'grass' as const,
  }));
  return new TerrainGrid(width, height, cells);
}

function plusAuthority(): TransportNetworkAuthority {
  const roads = new RoadSystem(flatTerrain());
  roads.restore([
    { x: 4, y: 3, type: 'local' },
    { x: 3, y: 4, type: 'local' },
    { x: 4, y: 4, type: 'local' },
    { x: 5, y: 4, type: 'local' },
    { x: 4, y: 5, type: 'local' },
  ], 1);
  return new LegacyRoadNetworkAdapter().projectAuthorityIfNeeded(roads).authority;
}

function carriageway(authority: TransportNetworkAuthority, from: string, to: string): string {
  const match = authority.carriageways.find((item) => item.fromJunctionId === from && item.toJunctionId === to);
  assert.ok(match, `missing carriageway ${from} -> ${to}`);
  return match.id;
}

test('four-way legacy junction exposes twelve deterministic legal non-u-turn movements', () => {
  const authority = plusAuthority();
  const center = authority.movements.filter((movement) => movement.junctionId === 'j:legacy:4,4');
  assert.equal(center.length, 12);
  assert.equal(center.every((movement) => movement.allowed), true);
  assert.equal(center.some((movement) => movement.turnKind === 'u-turn'), false);
  assert.deepEqual(center.map((movement) => movement.id), [...center.map((movement) => movement.id)].sort());
});

test('turn classification respects the grid coordinate convention', () => {
  const authority = plusAuthority();
  const northToCenter = carriageway(authority, 'j:legacy:4,3', 'j:legacy:4,4');
  const eastOut = carriageway(authority, 'j:legacy:4,4', 'j:legacy:5,4');
  const southOut = carriageway(authority, 'j:legacy:4,4', 'j:legacy:4,5');
  const westOut = carriageway(authority, 'j:legacy:4,4', 'j:legacy:3,4');

  const find = (toCarriagewayId: string) => authority.movements.find((movement) =>
    movement.junctionId === 'j:legacy:4,4' &&
    movement.fromCarriagewayId === northToCenter &&
    movement.toCarriagewayId === toCarriagewayId);

  assert.equal(find(eastOut)?.turnKind, 'left');
  assert.equal(find(southOut)?.turnKind, 'through');
  assert.equal(find(westOut)?.turnKind, 'right');
});

test('default movement builder never fabricates reverse u-turn connectivity', () => {
  const authority = plusAuthority();
  const northToCenter = carriageway(authority, 'j:legacy:4,3', 'j:legacy:4,4');
  const northOut = carriageway(authority, 'j:legacy:4,4', 'j:legacy:4,3');
  assert.equal(authority.movements.some((movement) =>
    movement.fromCarriagewayId === northToCenter && movement.toCarriagewayId === northOut), false);
});

test('movement permissions are bounded by eligible incoming and outgoing lane permissions', () => {
  const base = plusAuthority();
  const movement = base.movements.find((item) => item.junctionId === 'j:legacy:4,4');
  assert.ok(movement);
  const incomingLaneId = movement.fromLaneIds[0]!;
  const outgoingLaneId = movement.toLaneIds[0]!;
  const restricted: TransportNetworkAuthority = {
    ...base,
    lanes: base.lanes.map((lane) => {
      if (lane.id === incomingLaneId) return { ...lane, permissions: VEHICLE_PERMISSION.bus | VEHICLE_PERMISSION.emergency };
      if (lane.id === outgoingLaneId) return { ...lane, permissions: VEHICLE_PERMISSION.bus };
      return lane;
    }),
    movements: base.movements.map((item) => item.id === movement.id
      ? { ...item, permissions: VEHICLE_PERMISSION.bus | VEHICLE_PERMISSION.privateCar }
      : item),
  };
  assert.equal(movementEffectivePermissions(restricted, restricted.movements.find((item) => item.id === movement.id)!), VEHICLE_PERMISSION.bus);
});

test('movement generation is deterministic and independent of physical array order', () => {
  const authority = plusAuthority();
  const physical = {
    junctions: [...authority.junctions].reverse(),
    segments: [...authority.segments].reverse(),
    carriageways: [...authority.carriageways].reverse(),
    lanes: [...authority.lanes].reverse(),
  };
  assert.equal(JSON.stringify(buildTurnMovements(physical)), JSON.stringify(authority.movements));
});

// Folded from transport3r-intersection-control.test.ts: block-scoped so its helpers stay local.
{
  const NETWORK: TransportNetworkAuthority = {
    junctions: [
      { id: "j:center", x: 0, y: 0 },
      { id: "j:west", x: -1, y: 0 },
      { id: "j:east", x: 1, y: 0 },
      { id: "j:north", x: 0, y: -1 },
      { id: "j:south", x: 0, y: 1 },
    ],
    segments: [],
    carriageways: [
      {
        id: "c:west-in",
        segmentId: "s:west",
        direction: "forward",
        fromJunctionId: "j:west",
        toJunctionId: "j:center",
        operatingClass: "local",
        laneIds: ["l:west-in"],
      },
      {
        id: "c:east-out",
        segmentId: "s:east",
        direction: "forward",
        fromJunctionId: "j:center",
        toJunctionId: "j:east",
        operatingClass: "local",
        laneIds: ["l:east-out"],
      },
      {
        id: "c:north-in",
        segmentId: "s:north",
        direction: "forward",
        fromJunctionId: "j:north",
        toJunctionId: "j:center",
        operatingClass: "local",
        laneIds: ["l:north-in"],
      },
      {
        id: "c:south-out",
        segmentId: "s:south",
        direction: "forward",
        fromJunctionId: "j:center",
        toJunctionId: "j:south",
        operatingClass: "local",
        laneIds: ["l:south-out"],
      },
      {
        id: "c:north-out",
        segmentId: "s:north",
        direction: "forward",
        fromJunctionId: "j:center",
        toJunctionId: "j:north",
        operatingClass: "local",
        laneIds: ["l:north-out"],
      },
    ],
    lanes: [
      {
        id: "l:west-in",
        carriagewayId: "c:west-in",
        ordinal: 0,
        kind: "through",
        permissions: 127,
        operatingState: "open",
        baseCapacityPerMinute: 600,
        freeFlowSpeedKph: 30,
      },
      {
        id: "l:east-out",
        carriagewayId: "c:east-out",
        ordinal: 0,
        kind: "through",
        permissions: 127,
        operatingState: "open",
        baseCapacityPerMinute: 600,
        freeFlowSpeedKph: 30,
      },
      {
        id: "l:north-in",
        carriagewayId: "c:north-in",
        ordinal: 0,
        kind: "through",
        permissions: 127,
        operatingState: "open",
        baseCapacityPerMinute: 600,
        freeFlowSpeedKph: 30,
      },
      {
        id: "l:south-out",
        carriagewayId: "c:south-out",
        ordinal: 0,
        kind: "through",
        permissions: 127,
        operatingState: "open",
        baseCapacityPerMinute: 600,
        freeFlowSpeedKph: 30,
      },
      {
        id: "l:north-out",
        carriagewayId: "c:north-out",
        ordinal: 0,
        kind: "through",
        permissions: 127,
        operatingState: "open",
        baseCapacityPerMinute: 600,
        freeFlowSpeedKph: 30,
      },
    ],
    movements: [
      {
        id: "m:west-through",
        junctionId: "j:center",
        fromCarriagewayId: "c:west-in",
        toCarriagewayId: "c:east-out",
        fromLaneIds: ["l:west-in"],
        toLaneIds: ["l:east-out"],
        turnKind: "through",
        permissions: 127,
        allowed: true,
        basePenaltyTicks: 0,
      },
      {
        id: "m:north-right",
        junctionId: "j:center",
        fromCarriagewayId: "c:north-in",
        toCarriagewayId: "c:east-out",
        fromLaneIds: ["l:north-in"],
        toLaneIds: ["l:east-out"],
        turnKind: "right",
        permissions: 127,
        allowed: true,
        basePenaltyTicks: 0,
      },
      {
        id: "m:north-through",
        junctionId: "j:center",
        fromCarriagewayId: "c:north-in",
        toCarriagewayId: "c:south-out",
        fromLaneIds: ["l:north-in"],
        toLaneIds: ["l:south-out"],
        turnKind: "through",
        permissions: 127,
        allowed: true,
        basePenaltyTicks: 0,
      },
      {
        id: "m:west-left",
        junctionId: "j:center",
        fromCarriagewayId: "c:west-in",
        toCarriagewayId: "c:north-out",
        fromLaneIds: ["l:west-in"],
        toLaneIds: ["l:north-out"],
        turnKind: "left",
        permissions: 127,
        allowed: true,
        basePenaltyTicks: 0,
      },
      {
        id: "m:north-left",
        junctionId: "j:center",
        fromCarriagewayId: "c:north-in",
        toCarriagewayId: "c:east-out",
        fromLaneIds: ["l:north-in"],
        toLaneIds: ["l:east-out"],
        turnKind: "left",
        permissions: 127,
        allowed: true,
        basePenaltyTicks: 0,
      },
      {
        id: "m:west-right",
        junctionId: "j:center",
        fromCarriagewayId: "c:west-in",
        toCarriagewayId: "c:south-out",
        fromLaneIds: ["l:west-in"],
        toLaneIds: ["l:south-out"],
        turnKind: "right",
        permissions: 127,
        allowed: true,
        basePenaltyTicks: 0,
      },
    ],
  };

  test("stop control owns deterministic per-movement queues and discharges one eligible movement at a time", () => {
    const control = new IntersectionControlSystem();
    control.configure(NETWORK);
    control.setControlType("j:center", "stop");
    control.enqueue("m:west-through", {
      vehicleId: "vehicle:b",
      travelerWeight: 1,
      queuedTick: 1,
      priority: "normal",
    });
    control.enqueue("m:north-through", {
      vehicleId: "vehicle:a",
      travelerWeight: 1,
      queuedTick: 1,
      priority: "normal",
    });

    assert.equal(control.queueDemand("m:west-through"), 1);
    assert.equal(control.queueDemand("m:north-through"), 1);
    // All-way stops discharge slowly (shared single-lane headway), so step until
    // the next release; the order and one-movement-at-a-time rule are what matter.
    let tick = 1;
    const nextRelease = (): string[] => {
      for (let guard = 0; guard < 200; guard++) {
        const released = control.stepJunction("j:center", ++tick);
        if (released.length > 0) return released;
      }
      return [];
    };
    assert.deepEqual(nextRelease(), ["vehicle:a"]);
    control.removeVehicle("vehicle:a");
    assert.deepEqual(nextRelease(), ["vehicle:b"]);
  });

  test("signal control exposes protected and permissive movement permissions and deterministic phase service", () => {
    const control = new IntersectionControlSystem();
    control.configure(NETWORK);
    control.setControlType("j:center", "signal");

    assert.equal(control.movementPermission("m:west-through", 5), "protected");
    assert.equal(control.movementPermission("m:north-through", 5), "prohibited");
    assert.equal(control.movementPermission("m:north-right", 5), "permissive");

    control.enqueue("m:west-through", {
      vehicleId: "vehicle:h",
      travelerWeight: 1,
      queuedTick: 1,
      priority: "normal",
    });
    control.enqueue("m:north-through", {
      vehicleId: "vehicle:v",
      travelerWeight: 1,
      queuedTick: 1,
      priority: "normal",
    });
    assert.deepEqual(control.stepJunction("j:center", 5), ["vehicle:h"]);
    control.removeVehicle("vehicle:h");
    assert.deepEqual(control.stepJunction("j:center", 45), ["vehicle:v"]);
  });

  test("3R acceptance: heavy two-approach demand clears faster under signals than all-way stop", () => {
    const served = (controlType: "stop" | "signal"): number => {
      const control = new IntersectionControlSystem();
      control.configure(NETWORK);
      control.setControlType("j:center", controlType);
      for (let i = 0; i < 40; i++) {
        for (const movement of ["m:west-through", "m:north-through"]) {
          control.enqueue(movement, {
            vehicleId: `${movement}:${i}`,
            travelerWeight: 1,
            queuedTick: 0,
            priority: "normal",
          });
        }
      }
      let released = 0;
      for (let tick = 1; tick <= 120; tick++) {
        for (const vehicleId of control.stepJunction("j:center", tick)) {
          control.removeVehicle(vehicleId);
          released++;
        }
      }
      return released;
    };
    const stop = served("stop");
    const signal = served("signal");
    console.log(`3R intersection throughput stop=${stop} signal=${signal}`);
    assert.ok(signal > stop, `signal ${signal} should out-serve stop ${stop}`);
  });

  test("intersection state round-trips deterministically with pending releases intact", () => {
    const control = new IntersectionControlSystem();
    control.configure(NETWORK);
    control.setControlType("j:center", "signal");
    control.enqueue("m:west-through", {
      vehicleId: "vehicle:1",
      travelerWeight: 1,
      queuedTick: 1,
      priority: "emergency",
    });
    assert.deepEqual(control.stepJunction("j:center", 5), ["vehicle:1"]);
    const snapshot = control.snapshot();

    const restored = new IntersectionControlSystem();
    restored.configure(NETWORK);
    restored.restore(snapshot);
    assert.deepEqual(restored.snapshot(), snapshot);
    assert.deepEqual(restored.stepJunction("j:center", 6), ["vehicle:1"]);
    restored.removeVehicle("vehicle:1");
    assert.equal(restored.queueLength(), 0);
  });

  const CUSTOM_40: SignalTiming = {
    cycleTicks: 40,
    horizontalThroughTicks: 15,
    horizontalLeftTicks: 5,
    verticalThroughTicks: 15,
    verticalLeftTicks: 5,
    phaseOffsetTicks: 0,
  };

  test("default signal timing is today's 80-tick cycle and pins every phase of ticks 0-79", () => {
    assert.deepEqual(DEFAULT_SIGNAL_TIMING, {
      cycleTicks: 80,
      horizontalThroughTicks: 30,
      horizontalLeftTicks: 10,
      verticalThroughTicks: 30,
      verticalLeftTicks: 10,
      phaseOffsetTicks: 0,
    });
    assert.equal(Object.isFrozen(DEFAULT_SIGNAL_TIMING), true);
    const control = new IntersectionControlSystem();
    control.configure(NETWORK);
    control.setControlType("j:center", "signal");
    for (let tick = 0; tick < 80; tick++) {
      assert.equal(
        control.movementPermission("m:west-through", tick),
        tick < 30 ? "protected" : "prohibited",
        `west-through at tick ${tick}`,
      );
      assert.equal(
        control.movementPermission("m:north-through", tick),
        tick >= 40 && tick < 70 ? "protected" : "prohibited",
        `north-through at tick ${tick}`,
      );
      assert.equal(
        control.movementPermission("m:north-right", tick),
        tick >= 40 && tick < 70 ? "protected" : "permissive",
        `north-right at tick ${tick}`,
      );
      assert.equal(
        control.movementPermission("m:west-left", tick),
        tick >= 30 && tick < 40 ? "protected" : "prohibited",
        `west-left at tick ${tick}`,
      );
      assert.equal(
        control.movementPermission("m:north-left", tick),
        tick >= 70 ? "protected" : "prohibited",
        `north-left at tick ${tick}`,
      );
      assert.equal(
        control.movementPermission("m:west-right", tick),
        tick < 30 ? "protected" : "permissive",
        `west-right at tick ${tick}`,
      );
    }
  });

  test("signal timing validation rejects non-integers and inconsistent splits", () => {
    const fields = [
      "cycleTicks",
      "horizontalThroughTicks",
      "horizontalLeftTicks",
      "verticalThroughTicks",
      "verticalLeftTicks",
      "phaseOffsetTicks",
    ] as const;
    for (const field of fields) {
      assert.throws(
        () => validateSignalTiming({ ...CUSTOM_40, [field]: 1.5 }, "signal timing"),
        /safe integer/,
        `${field} fractional`,
      );
    }
    assert.throws(() => validateSignalTiming({ ...CUSTOM_40, cycleTicks: Number.NaN }, "signal timing"), /safe integer/);
    assert.throws(() => validateSignalTiming({ ...CUSTOM_40, cycleTicks: Number.MAX_SAFE_INTEGER + 1 }, "signal timing"), /safe integer/);
    assert.throws(() => validateSignalTiming({ ...CUSTOM_40, horizontalLeftTicks: 0 }, "signal timing"), /at least 1/);
    assert.throws(() => validateSignalTiming({ ...CUSTOM_40, cycleTicks: 3 }, "signal timing"), /at least 4/);
    assert.throws(() => validateSignalTiming({ ...CUSTOM_40, verticalLeftTicks: 4 }, "signal timing"), /sum/);
    assert.throws(() => validateSignalTiming({ ...CUSTOM_40, phaseOffsetTicks: -1 }, "signal timing"), /phaseOffsetTicks/);
    assert.throws(() => validateSignalTiming({ ...CUSTOM_40, phaseOffsetTicks: 40 }, "signal timing"), /phaseOffsetTicks/);
    assert.throws(() => validateSignalTiming(null, "signal timing"), /must be an object/);
    assert.throws(() => validateSignalTiming([1, 2], "signal timing"), /must be an object/);
    const missing = { ...CUSTOM_40 } as Record<string, unknown>;
    delete missing["verticalLeftTicks"];
    assert.throws(() => validateSignalTiming(missing, "signal timing"), /safe integer/);
    const valid = validateSignalTiming(CUSTOM_40, "signal timing");
    assert.deepEqual(valid, CUSTOM_40);
    assert.notEqual(valid, CUSTOM_40);
    assert.equal(Object.isFrozen(valid), true);
  });

  test("a custom cycle shifts phase permissions and clearing restores the default", () => {
    const control = new IntersectionControlSystem();
    control.configure(NETWORK);
    control.setControlType("j:center", "signal");
    control.setSignalTiming("j:center", CUSTOM_40);
    assert.deepEqual(control.signalTiming("j:center"), CUSTOM_40);
    assert.equal(control.movementPermission("m:west-through", 5), "protected");
    assert.equal(control.movementPermission("m:west-through", 15), "prohibited");
    assert.equal(control.movementPermission("m:north-through", 20), "protected");
    assert.equal(control.movementPermission("m:north-through", 19), "prohibited");
    assert.equal(control.movementPermission("m:north-right", 20), "protected");
    assert.equal(control.movementPermission("m:north-right", 5), "permissive");
    // Lefts are protected only in their own (custom) left windows, and a
    // horizontal right is protected only in the horizontal-through window.
    assert.equal(control.movementPermission("m:west-left", 15), "protected");
    assert.equal(control.movementPermission("m:west-left", 14), "prohibited");
    assert.equal(control.movementPermission("m:west-left", 20), "prohibited");
    assert.equal(control.movementPermission("m:north-left", 35), "protected");
    assert.equal(control.movementPermission("m:north-left", 34), "prohibited");
    assert.equal(control.movementPermission("m:west-right", 5), "protected");
    assert.equal(control.movementPermission("m:west-right", 15), "permissive");
    // A junction without an override still uses the default timing.
    assert.deepEqual(control.signalTiming("j:west"), DEFAULT_SIGNAL_TIMING);

    control.setSignalTiming("j:center", null);
    assert.deepEqual(control.signalTiming("j:center"), DEFAULT_SIGNAL_TIMING);
    assert.equal(control.movementPermission("m:north-through", 20), "prohibited");
    assert.equal(control.movementPermission("m:west-through", 20), "protected");
    assert.equal(control.movementPermission("m:west-left", 35), "protected");
    assert.equal(control.movementPermission("m:north-left", 75), "protected");
    assert.equal(control.movementPermission("m:west-right", 35), "permissive");
    assert.equal("signalTimings" in control.snapshot(), false);
  });

  test("a phase offset shifts the derived phase without storing one", () => {
    const control = new IntersectionControlSystem();
    control.configure(NETWORK);
    control.setControlType("j:center", "signal");
    control.setSignalTiming("j:center", { ...DEFAULT_SIGNAL_TIMING, phaseOffsetTicks: 10 });
    // tick 5 -> phase 75 (vertical-left): no through movement is protected.
    assert.equal(control.movementPermission("m:west-through", 5), "prohibited");
    assert.equal(control.movementPermission("m:north-through", 5), "prohibited");
    assert.equal(control.movementPermission("m:north-right", 5), "permissive");
    // tick 15 -> phase 5 (horizontal-through); tick 50 -> phase 40 (vertical-through).
    assert.equal(control.movementPermission("m:west-through", 15), "protected");
    assert.equal(control.movementPermission("m:north-through", 50), "protected");
    // Lefts follow the shifted windows too: tick 45 -> phase 35 (horizontal-left),
    // tick 5 -> phase 75 (vertical-left), tick 85 -> phase 75 again.
    assert.equal(control.movementPermission("m:west-left", 45), "protected");
    assert.equal(control.movementPermission("m:north-left", 5), "protected");
    assert.equal(control.movementPermission("m:north-left", 85), "protected");
    assert.equal(control.movementPermission("m:west-left", 15), "prohibited");
  });

  test("setSignalTiming validates before committing and copies the timing", () => {
    const control = new IntersectionControlSystem();
    control.configure(NETWORK);
    control.setControlType("j:center", "signal");
    const mutable = { ...CUSTOM_40 };
    control.setSignalTiming("j:center", mutable);
    mutable.cycleTicks = 999;
    mutable.horizontalThroughTicks = 999;
    assert.deepEqual(control.signalTiming("j:center"), CUSTOM_40);
    assert.equal(Object.isFrozen(control.signalTiming("j:center")), true);

    const before = control.snapshot();
    assert.throws(
      () => control.setSignalTiming("j:center", { ...CUSTOM_40, verticalLeftTicks: 4 }),
      /sum/,
    );
    assert.deepEqual(control.snapshot(), before, "a rejected timing leaves the previous override intact");
    assert.throws(() => control.setSignalTiming("j:missing", CUSTOM_40), /unknown junction/);
    assert.throws(() => control.signalTiming("j:missing"), /unknown junction/);
  });

  test("signal timings round-trip through snapshots and restore rejects forged ones atomically", () => {
    const control = new IntersectionControlSystem();
    control.configure(NETWORK);
    control.setControlType("j:center", "signal");
    assert.equal("signalTimings" in control.snapshot(), false, "no override means no field");
    control.setSignalTiming("j:center", CUSTOM_40);
    control.enqueue("m:west-through", {
      vehicleId: "vehicle:timing",
      travelerWeight: 1,
      queuedTick: 1,
      priority: "normal",
    });
    const snapshot = control.snapshot();
    assert.deepEqual(snapshot.signalTimings, [{ junctionId: "j:center", timing: CUSTOM_40 }]);

    const restored = new IntersectionControlSystem();
    restored.configure(NETWORK);
    restored.restore(snapshot);
    assert.deepEqual(restored.snapshot(), snapshot);
    assert.equal(restored.movementPermission("m:north-through", 20), "protected");

    const forged: ReadonlyArray<readonly [string, unknown]> = [
      ["duplicate junction", [{ junctionId: "j:center", timing: CUSTOM_40 }, { junctionId: "j:center", timing: CUSTOM_40 }]],
      ["unknown junction", [{ junctionId: "j:missing", timing: CUSTOM_40 }]],
      ["durations not summing to cycle", [{ junctionId: "j:center", timing: { ...CUSTOM_40, verticalLeftTicks: 4 } }]],
      ["fractional field", [{ junctionId: "j:center", timing: { ...CUSTOM_40, cycleTicks: 40.5 } }]],
      ["offset out of range", [{ junctionId: "j:center", timing: { ...CUSTOM_40, phaseOffsetTicks: 40 } }]],
      ["not an array", { junctionId: "j:center", timing: CUSTOM_40 }],
      ["null signalTimings", null],
      ["string signalTimings", "soon"],
      ["entry not an object", [null]],
      ["timing not an object", [{ junctionId: "j:center", timing: 42 }]],
    ];
    for (const [label, signalTimings] of forged) {
      const payload = { ...snapshot, signalTimings } as unknown as IntersectionControlSnapshot;
      assert.throws(() => control.restore(payload), Error, label);
      assert.deepEqual(control.snapshot(), snapshot, `${label}: failed restore leaves state untouched`);
    }

    // A snapshot without the field restores to no overrides.
    const bare = new IntersectionControlSystem();
    bare.configure(NETWORK);
    control.restore(bare.snapshot());
    assert.deepEqual(control.signalTiming("j:center"), DEFAULT_SIGNAL_TIMING);
    assert.equal("signalTimings" in control.snapshot(), false);
  });
}
