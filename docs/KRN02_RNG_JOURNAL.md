# KRN-02 — Deterministic diagnostic event retention and RNG audit

Work package: **KRN-02**, coordination PIN **86548**. The kernel remains the sole owner of command sequencing, domain event diagnostics and named RNG streams. No saved simulation data, native engine authority, or public gameplay command changed.

## Audited baseline

- `DomainEventJournal.append` previously retained every event indefinitely. `SimulationKernel` captures its snapshot on every tick to support transaction rollback, so retained event growth increased both memory use and checkpoint work.
- `RandomStreamRegistry` already snapshots, validates and restores each named stream deterministically, but ordinary object assignment silently dropped the legal stream name `__proto__`. The event payload cloning helper had the same issue for user-provided JSON object keys.
- Live Save V27 deliberately excludes kernel diagnostic events and named RNG streams. The world generator creates its own seeded registry; the live kernel streams do not supply authoritative gameplay randomness. This change does **not** claim persisted kernel RNG streams or introduce a new save version.

## Behavioral contract

- Journal capacity defaults to **4,096 retained events**, with an integer test/diagnostic override of **1–4,096**. This is a fixed bounded history, not an authoritative replay log.
- Appending at capacity replaces the oldest event in constant time without renumbering. `list()`, `since()` and `snapshot()` present retained events in ascending sequence order. `since()` cannot recover events dropped before its cursor, and callers must treat sequence gaps as diagnostic truncation.
- `clearDiagnosticHistory()` releases retained entries, preserves the global next sequence, and resets ring position. Snapshot restoration validates entries, sequence numbers and capacity before mutating current history; a bad snapshot leaves the original state unchanged.
- Event payload cloning and named RNG snapshots preserve special JSON keys, including `__proto__`, without modifying an object's prototype.
- Kernel rollback continues to restore the event window, sequence counter and random-stream states. Diagnostic retention does not affect saved city state or continued simulation determinism.
- No use of wall-clock time or unseeded randomness occurs in simulation code.

## Acceptance evidence

Focused command:

```sh
node --experimental-strip-types --test tests/kernel-command-event.test.ts tests/kernel-core-integration.test.ts
```

Tests cover retention/eviction order, cursor semantics, clear behavior, capacity validation, atomic restoration, prototype-like payload keys, special RNG stream names, live Save V27 exclusion/continuation and failed-tick rollback. The standard repository gate is `npm run verify:fast`. Its observed results must be recorded in the implementation pull request; this document is a contract, not a substitute for executing the gate.

## Trade-offs

The bounded window intentionally discards old **diagnostics**. A future durable replay or auditing feature must use a separate versioned authoritative event stream and migration, not treat this in-memory journal as persistent history. The 4,096-entry ceiling bounds retained memory and checkpoint costs without changing event delivery to callers of `append()`; the returned new event is always available even when older history has been evicted.
