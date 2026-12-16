import assert from "node:assert/strict";
import test from "node:test";

import { CommandBus } from "../src/simulation/kernel/CommandBus.ts";
import { DomainEventJournal } from "../src/simulation/kernel/DomainEventJournal.ts";
import type { KernelStepContext } from "../src/simulation/kernel/KernelTypes.ts";
import { RandomStreamRegistry } from "../src/simulation/kernel/RandomStreamRegistry.ts";
import { SnapshotRegistry } from "../src/simulation/kernel/SnapshotRegistry.ts";

function context(
  bus: CommandBus,
  events = new DomainEventJournal(),
  tick = 1,
): KernelStepContext {
  return {
    tick,
    commands: bus,
    events,
    random: new RandomStreamRegistry(1),
    snapshots: new SnapshotRegistry(),
  };
}

test("command sequences are monotonic and FIFO across command types", () => {
  const bus = new CommandBus();
  const seen: number[] = [];
  bus.registerHandler("a", (command) => seen.push(command.sequence));
  bus.registerHandler("b", (command) => seen.push(command.sequence));
  assert.equal(bus.enqueue({ type: "b", payload: { value: 1 } }, 1), 1);
  assert.equal(bus.enqueue({ type: "a", payload: { value: 2 } }, 1), 2);
  assert.equal(bus.enqueue({ type: "b", payload: { value: 3 } }, 1), 3);
  const dispatched = bus.dispatchReady(1, context(bus));
  assert.deepEqual(seen, [1, 2, 3]);
  assert.deepEqual(
    dispatched.map((item) => item.sequence),
    [1, 2, 3],
  );
  assert.equal(bus.getNextSequence(), 4);
});

test("queued command payload is deeply isolated from later external mutation", () => {
  const bus = new CommandBus();
  const payload = { nested: { value: 1 }, rows: [{ count: 2 }] };
  bus.enqueue({ type: "x", payload }, 1);
  payload.nested.value = 7;
  payload.rows[0]!.count = 9;
  const queued = bus.pending()[0]!;
  assert.deepEqual(queued.command.payload, {
    nested: { value: 1 },
    rows: [{ count: 2 }],
  });
  assert.equal(Object.isFrozen(queued.command.payload), true);
});

test("future-tick commands remain pending until eligible", () => {
  const bus = new CommandBus();
  const seen: number[] = [];
  bus.registerHandler("future", (command) => seen.push(command.sequence));
  bus.enqueue({ type: "future", payload: {} }, 5);
  bus.enqueue({ type: "future", payload: {} }, 2);
  assert.deepEqual(bus.dispatchReady(1, context(bus, undefined, 1)), []);
  assert.deepEqual(
    bus.pending().map((item) => item.sequence),
    [1, 2],
  );
  bus.dispatchReady(2, context(bus, undefined, 2));
  assert.deepEqual(seen, [2]);
  assert.deepEqual(
    bus.pending().map((item) => item.sequence),
    [1],
  );
  bus.dispatchReady(5, context(bus, undefined, 5));
  assert.deepEqual(seen, [2, 1]);
  assert.deepEqual(bus.pending(), []);
});

test("commands enqueued during dispatch wait for the next drain", () => {
  const bus = new CommandBus();
  const seen: number[] = [];
  bus.registerHandler("root", (command) => {
    seen.push(command.sequence);
    bus.enqueue({ type: "child", payload: {} }, command.enqueuedTick);
  });
  bus.registerHandler("child", (command) => seen.push(command.sequence));
  bus.enqueue({ type: "root", payload: {} }, 1);
  bus.dispatchReady(1, context(bus));
  assert.deepEqual(seen, [1]);
  assert.deepEqual(
    bus.pending().map((item) => item.sequence),
    [2],
  );
  bus.dispatchReady(1, context(bus));
  assert.deepEqual(seen, [1, 2]);
});

test("duplicate command handlers are rejected", () => {
  const bus = new CommandBus();
  bus.registerHandler("BuildRoad", () => {});
  assert.throws(
    () => bus.registerHandler("BuildRoad", () => {}),
    /duplicate command handler: BuildRoad/,
  );
  assert.throws(
    () => bus.registerHandler("", () => {}),
    /command type must not be empty/,
  );
});

test("handler exceptions abort the drain and restore undispatched ready commands", () => {
  const bus = new CommandBus();
  const seen: number[] = [];
  bus.registerHandler("ok", (command) => seen.push(command.sequence));
  bus.registerHandler("explode", (command) => {
    seen.push(command.sequence);
    throw new Error("boom");
  });
  bus.enqueue({ type: "ok", payload: {} }, 1);
  bus.enqueue({ type: "explode", payload: {} }, 1);
  bus.enqueue({ type: "ok", payload: {} }, 1);
  assert.throws(() => bus.dispatchReady(1, context(bus)), /boom/);
  assert.deepEqual(seen, [1, 2]);
  assert.deepEqual(
    bus.pending().map((item) => item.sequence),
    [3],
  );
});

test("missing handler fails without silently dropping later ready commands", () => {
  const bus = new CommandBus();
  const seen: number[] = [];
  bus.registerHandler("ok", (command) => seen.push(command.sequence));
  bus.enqueue({ type: "missing", payload: {} }, 1);
  bus.enqueue({ type: "ok", payload: {} }, 1);
  assert.throws(
    () => bus.dispatchReady(1, context(bus)),
    /no command handler: missing/,
  );
  assert.deepEqual(seen, []);
  assert.deepEqual(
    bus.pending().map((item) => item.sequence),
    [2],
  );
});

test("command enqueue and dispatch reject invalid ticks and empty types", () => {
  const bus = new CommandBus();
  assert.throws(
    () => bus.enqueue({ type: "", payload: {} }, 0),
    /command type must not be empty/,
  );
  assert.throws(
    () => bus.enqueue({ type: "x", payload: {} }, -1),
    /command tick must be a non-negative integer/,
  );
  assert.throws(
    () => bus.enqueue({ type: "x", payload: {} }, 1.5),
    /command tick must be a non-negative integer/,
  );
  assert.throws(
    () => bus.dispatchReady(-1, context(bus)),
    /command tick must be a non-negative integer/,
  );
});

test("domain events preserve monotonic sequence and stable append order", () => {
  const journal = new DomainEventJournal();
  const first = journal.append(3, {
    type: "FirmOpened",
    source: "economy",
    payload: { id: "a" },
  });
  const second = journal.append(3, {
    type: "FirmClosed",
    source: "economy",
    payload: { id: "b" },
  });
  assert.equal(first.sequence, 1);
  assert.equal(second.sequence, 2);
  assert.deepEqual(
    journal.list().map((event) => event.type),
    ["FirmOpened", "FirmClosed"],
  );
  assert.equal(journal.getNextSequence(), 3);
});

test("event since filtering and diagnostic clear do not rewind sequence", () => {
  const journal = new DomainEventJournal();
  journal.append(1, { type: "a", source: "test", payload: {} });
  journal.append(2, { type: "b", source: "test", payload: {} });
  journal.append(3, { type: "c", source: "test", payload: {} });
  assert.deepEqual(
    journal.since(1).map((event) => event.sequence),
    [2, 3],
  );
  journal.clearDiagnosticHistory();
  assert.deepEqual(journal.list(), []);
  assert.equal(journal.getNextSequence(), 4);
  assert.equal(
    journal.append(4, { type: "d", source: "test", payload: {} }).sequence,
    4,
  );
});

test("event payload is deeply isolated from later external mutation", () => {
  const journal = new DomainEventJournal();
  const payload = { nested: { value: 1 }, rows: [{ count: 2 }] };
  const event = journal.append(5, { type: "x", source: "test", payload });
  payload.nested.value = 2;
  payload.rows[0]!.count = 9;
  assert.deepEqual(event.payload, {
    nested: { value: 1 },
    rows: [{ count: 2 }],
  });
  assert.equal(Object.isFrozen(event.payload), true);
});

test("domain event journal validates event identity and tick", () => {
  const journal = new DomainEventJournal();
  assert.throws(
    () => journal.append(-1, { type: "x", source: "test", payload: {} }),
    /event tick must be a non-negative integer/,
  );
  assert.throws(
    () => journal.append(1.5, { type: "x", source: "test", payload: {} }),
    /event tick must be a non-negative integer/,
  );
  assert.throws(
    () => journal.append(1, { type: "", source: "test", payload: {} }),
    /event type must not be empty/,
  );
  assert.throws(
    () => journal.append(1, { type: "x", source: "", payload: {} }),
    /event source must not be empty/,
  );
});

test("event journal retains only the latest events in chronological order", () => {
  const journal = new DomainEventJournal(3);
  for (let tick = 1; tick <= 5; tick++) {
    journal.append(tick, { type: "Tick", source: "test", payload: { tick } });
  }
  assert.deepEqual(
    journal.list().map((entry) => entry.sequence),
    [3, 4, 5],
  );
  assert.deepEqual(
    journal.since(0).map((entry) => entry.sequence),
    [3, 4, 5],
  );
  assert.deepEqual(
    journal.since(3).map((entry) => entry.sequence),
    [4, 5],
  );
  assert.deepEqual(
    journal.snapshot().events.map((entry) => entry.sequence),
    [3, 4, 5],
  );
  assert.equal(journal.getNextSequence(), 6);
  journal.clearDiagnosticHistory();
  assert.deepEqual(journal.list(), []);
  assert.equal(
    journal.append(6, { type: "Later", source: "test", payload: {} }).sequence,
    6,
  );
  assert.deepEqual(
    journal.list().map((entry) => entry.sequence),
    [6],
  );
});

test("event journal capacity is bounded and restore rejects oversized snapshots atomically", () => {
  assert.throws(() => new DomainEventJournal(0), /event journal capacity/);
  assert.throws(() => new DomainEventJournal(4_097), /event journal capacity/);
  assert.throws(() => new DomainEventJournal(1.5), /event journal capacity/);
  const journal = new DomainEventJournal(2);
  journal.append(1, { type: "First", source: "test", payload: {} });
  const before = journal.snapshot();
  const other = new DomainEventJournal(3);
  for (let tick = 1; tick <= 3; tick++) {
    other.append(tick, { type: "Other", source: "test", payload: {} });
  }
  assert.throws(
    () => journal.restore(other.snapshot()),
    /event journal capacity/,
  );
  assert.deepEqual(journal.snapshot(), before);
  const valid = new DomainEventJournal(2);
  valid.append(2, { type: "Old", source: "test", payload: {} });
  valid.append(3, { type: "New", source: "test", payload: {} });
  const snapshot = valid.snapshot();
  journal.restore({
    events: [...snapshot.events].reverse(),
    nextSequence: snapshot.nextSequence,
  });
  assert.deepEqual(
    journal.list().map((entry) => entry.sequence),
    [1, 2],
  );
});

test("event payloads preserve own prototype-like JSON keys without prototype mutation", () => {
  const journal = new DomainEventJournal();
  const payload = JSON.parse(
    '{"__proto__":{"safe":true},"constructor":{"value":7}}',
  ) as Record<string, unknown>;
  const event = journal.append(1, { type: "Data", source: "test", payload });
  const copied = event.payload as Record<string, unknown>;
  assert.equal(Object.hasOwn(copied, "__proto__"), true);
  assert.equal(Object.hasOwn(copied, "constructor"), true);
  assert.equal(Object.getPrototypeOf(copied), Object.prototype);
  assert.deepEqual(copied, payload);
});

test("RNG snapshots preserve special stream names and exact continuation", () => {
  const registry = new RandomStreamRegistry(91);
  for (const name of ["__proto__", "constructor", "toString"])
    registry.stream(name).next();
  const snapshot = registry.snapshot();
  assert.deepEqual(Object.keys(snapshot), [
    "__proto__",
    "constructor",
    "toString",
  ]);
  assert.equal(Object.getPrototypeOf(snapshot), Object.prototype);
  const restored = new RandomStreamRegistry(91);
  restored.restore(snapshot);
  for (const name of ["__proto__", "constructor", "toString"]) {
    assert.equal(restored.stream(name).next(), registry.stream(name).next());
  }
});
