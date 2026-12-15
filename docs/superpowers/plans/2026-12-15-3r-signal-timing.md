# 3R Follow-up F8 — Configurable Traffic-Signal Timing Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Replace the hard-coded 80-tick signal cycle with per-junction signal timing (cycle length, four phase durations, phase offset) owned by `IntersectionControlSystem`, persisted in a new save version, exposed read-only in the Inspector first and editable through a typed core command later — with the default timing reproducing today's behaviour tick-for-tick so existing saves continue identically.

**Architecture:** `IntersectionControlSystem` (folded into `src/simulation/traffic/IntersectionSystem.ts`, no new file) gains a `signalTimingOverrides` map keyed by junction, beside the existing `controlOverrides`. `movementPermission` derives the phase from the effective timing instead of module constants. Timing rides inside the existing `IntersectionControlSnapshot` (already persisted since Save V10 and already captured by the transaction checkpoint), so the save change is a new envelope version whose migration is "no timing field ⇒ defaults". No phase index is ever stored: phase stays a pure function of `(tick, timing)`.

**Tech Stack:** Strict TypeScript (ES modules), Node built-in test runner (`node --experimental-strip-types --test`), existing `snapshot()`/`restore()` validate-before-commit pattern, Prism reference projection in `src/native/ShadowSimulationRunner.ts`.

**Spec:** `docs/superpowers/specs/2026-12-15-3r-acceptance-audit.md`, follow-up F8 (lines 99–104). Player-facing gap acknowledged at `docs/wiki/Current-Status-and-Roadmap.md:32`.

## Global Constraints

- **Save version:** this plan targets **V24 (or the next free version at implementation time)**. At planning time `serializeCore` ends at Save V22 (`src/save/save.ts:58`, `src/save/saveV9.ts:1028-1044`); a parallel worker is adding Save V23 (crash responders). Rebase onto that first and read the then-current version from `serializeCore`; call it `N`, ship `N+1`. Do not hard-code 24 if it has moved.
- **Default equals today, exactly:** cycle 80 ticks, splits 30/10/30/10, offset 0. A save written before this slice must hydrate and continue byte-identically (see Task 4 migration test).
- **Integer ticks only.** Every timing field is a safe integer; fractional, non-finite, or unsafe values are rejected in the setter, in `restore()`, and at save hydration. No wall-clock, no `Math.random` (AGENTS.md rule 1).
- **One owner.** `IntersectionControlSystem` owns timing overrides. No second store; UI and rendering only read through core APIs (AGENTS.md rules 2–3).
- **No new TypeScript files** (AGENTS.md rule 11, `cpp:ts-count:guard`). All code and tests go into the existing files named in each task.
- **Validate before commit.** `restore()` and hydration build/validate the complete replacement state first; a rejected timing leaves existing state untouched (pattern at `IntersectionSystem.ts:692-696`, `saveV9.ts:1057-1065`).
- **Omit defaults from snapshots.** When no junction has a timing override, `snapshot()` omits the new field entirely — the same precedent as `parking.meterRateMultiplier` (omitted at the default of 1, `docs/SAVE_FORMAT.md:500`, asserted in `tests/save-v9.test.ts:399`). This keeps default snapshots, Prism hashes, and the fixture byte-identical.
- Stable ordering: snapshot timing entries sorted by `junctionId` (`localeCompare`, pattern at `IntersectionSystem.ts:645-647`).

## Evidence: where timing is hard-coded today

All line numbers verified against `origin/main` at planning time (audit F8 cited `:320` for the cycle constant; it has since moved to `:327`).

| What | Where | Notes |
|---|---|---|
| `SIGNAL_CYCLE_TICKS = 80` | `src/simulation/traffic/IntersectionSystem.ts:327` | The only cycle definition in `src/` (repo-wide grep for `SIGNAL_CYCLE`/`% 80` finds nothing else in `src/` or `cpp/`). |
| `HORIZONTAL_THROUGH_END = 30`, `HORIZONTAL_LEFT_END = 40`, `VERTICAL_THROUGH_END = 70` | `IntersectionSystem.ts:329-331` | Phase boundaries as absolute ends; vertical-left is the implied remainder `70–80` at `:487`. Splits are therefore H-through 30, H-left 10, V-through 30, V-left 10. |
| Phase derivation | `IntersectionSystem.ts:464-495` (`movementPermission`), phase at `:472-474` | `phase = ((floor(tick) % 80) + 80) % 80`; `throughGreen` `:480-483`; `protectedLeft` `:484-487`; turn-kind mapping `:489-494` (u-turn prohibited; left protected only in its phase, else prohibited; right protected in through-green else permissive; through protected in through-green else prohibited). Early exits: prohibited movement `:469`, stop control `:470`. |
| Axis classification | `IntersectionSystem.ts:352-366` (`axisForApproach`) | Falls back to `"horizontal"` when geometry is missing (`:362`). Unchanged by this slice. |
| Callers | `stepJunction`: `:579` (credit accrual `:578-592`), `:595-604` (protected/permissive/stop partition) | Recomputed per movement per tick; timing lookup must stay a cheap map read. |
| Control-type ownership (the model to mirror) | `controlOverrides` map `:380-383`; `setControlType` `:438-449`; `controlType` warrant `:451-462`; purge on reconfigure `:420-423` | Timing overrides mirror this exactly, including purge when a junction disappears. |
| Snapshot shape | `IntersectionControlSnapshot` `:301-325`; `snapshot()` `:642-690`; `restore()` `:692-783` | No timing field today. `restore()` is validate-then-swap (`:693-696` comment). |
| Legacy adapter trap | `MovementAwareIntersectionAdapter.restore` `:1022-1092`, converted snapshot `:1067-1091` (note `controls: []` at `:1068`) | Legacy `IntersectionSystem` (`:45-275`) has no signal concept; its restore rebuilds a 3R snapshot from queues only. A naive timing field would be **silently wiped** by this path. Task 2 must carry timing through. |
| Runtime facade | `TransportNetworkStore.ts:1859-1873` (`setJunctionControl`, ≥3-leg guard `:1865-1869`), `:1875-1879` (`junctionControlAt`) | Mirror for timing read/write. |
| Core facade | `SimulationCoreBase.ts:600-607` (`setIntersectionControl`), `:609-612` (`intersectionControlAt`) | Mirror for `setIntersectionSignalTiming` / `signalTimingAt`. |
| Persistence today | `saveV9.ts:276-306` (V10 `transportation3R.intersections` = `intersections.snapshot()` at `:300`), hydrate `:326-336`; chain `save.ts:58-65` | Timing rides inside this snapshot; no new top-level save field needed. |
| Reference validation | `saveV9.ts:426-441` (`validateTransportationReferences`: control → missing junction throws), prune `:352-424` (only `lastSteppedTicks` pruned, `:373-375`) | Timing junctions validate like controls (throw), not like lastSteppedTicks (prune) — see Task 4 decision. |
| Kernel invariant | `transportation-3r-consistent` registered `SimulationCoreBase.ts:415-427`; validator `validateTransportation3R` `TransportNetworkStore.ts:2107+`, controls checked `:2282-2294`; doc bullet "no phase is stored" `:2103-2105` | Extends to timing in Task 6; registration itself unchanged. |
| Transaction checkpoint | `AuthoritativeTransactionCheckpoint.ts:69` (capture), `:128` (restore) | Already snapshot/restore — timing is covered if it is in the snapshot. Task 6 adds the regression test. |
| Prism projection | `ShadowSimulationRunner.ts:478-491` (`projectTransportation`; control = `intersections.snapshot()` at `:483`), integer-key list `:445-458`, `hashTransportation` `:493-503` | New integer fields must join the integer list or they are quantized to 6 decimals. Fixture: `tests/fixtures/prism-transportation/hashes.json:5,13`, asserted at `tests/native-engine-bridge.test.ts:1233-1287`. |
| UI today | Inspector road lines `src/ui/Inspector.ts:83-91` (reads `intersectionControlAt` at `:86`); signal tool `src/ui/ToolController.ts:78-82`; tool definition `src/app/GameApp.ts:79`; citywide policy precedent (parking meter) `GameApp.ts:185-187`, `:304-315` | Read-only Inspector line first (Task 7); edit surface later (Task 8). |
| Tests pinning today | `tests/transport2-turn-movements.test.ts:268-292` (tick 5: west-through protected, north-through prohibited, north-right permissive; tick 45: north-through serves), `:294-322` (throughput), `:324-344` (round-trip) | Task 1 pins the full 0–79 phase table before refactoring. |
| Docs pinning today | Roadmap gap `Current-Status-and-Roadmap.md:32`; `SAVE_FORMAT.md:5-6,492,500`; `ARCHITECTURE.md:243-244,265`; `README.md:40-41`; `TESTING.md:341-342`; `Glossary.md:75` | Task 9 updates all of these. |

Out of scope: pedestrian phases, adaptive/actuated control, citywide default-cycle policy (a possible later layer over the same per-junction map), C++ engine changes (grep finds no signal cycle under `cpp/`; transportation is explicitly unowned natively, `docs/cpp/MIGRATION_BASELINE.md:55`).

## Design decisions

**Owned state (per junction, in `IntersectionControlSystem`):**

```ts
export type SignalTiming = Readonly<{
  cycleTicks: number;              // sum of the four durations
  horizontalThroughTicks: number;  // today: 30
  horizontalLeftTicks: number;     // today: 10
  verticalThroughTicks: number;    // today: 30
  verticalLeftTicks: number;       // today: 10 (implied remainder today; stored explicitly)
  phaseOffsetTicks: number;        // today: 0; 0 <= offset < cycleTicks
}>;

export const DEFAULT_SIGNAL_TIMING: SignalTiming = {
  cycleTicks: 80,
  horizontalThroughTicks: 30,
  horizontalLeftTicks: 10,
  verticalThroughTicks: 30,
  verticalLeftTicks: 10,
  phaseOffsetTicks: 0,
};
```

Durations (not absolute ends like today's `*_END` constants) so a cycle change rescales unambiguously; ends are derived in `movementPermission`: H-through `[0, hT)`, H-left `[hT, hT+hL)`, V-through `[hT+hL, hT+hL+vT)`, V-left remainder.

**Validation** (one internal `validateSignalTiming` used by setter, `restore()`, invariant, and save hydration):

- every field `Number.isSafeInteger`;
- `cycleTicks >= 4` (≥1 tick per phase) and each duration `>= 1`;
- durations sum exactly to `cycleTicks`;
- `0 <= phaseOffsetTicks < cycleTicks` (reject, never silently normalize, in persisted/restored data; the setter applies the same rule — the UI clamps before calling).

**Snapshot:** add one optional field to `IntersectionControlSnapshot`:

```ts
signalTimings?: readonly Readonly<{ junctionId: JunctionId; timing: SignalTiming }>[];
```

Optional (not required) so existing snapshot literals in tests and the legacy adapter keep compiling; `snapshot()` emits it only when non-empty, sorted by `junctionId`, deeply frozen like every sibling field (`:642-690`). `restore()` treats a missing field as "no overrides". Timing is independent of `controlOverrides`: a junction whose signal comes from the arterial warrant (`:457-461`) has no control entry but may still carry timing — hence a separate map, not fields on the control entry. Timing on a stop-controlled junction is stored but inert (stop early-exit at `:470` precedes phase math), exactly as a stored control override is inert until applicable.

**Phase math:** `phase = ((floor(tick) - offset) % cycle + cycle) % cycle`, extending today's double-mod pattern (`:472-474`). `Math.floor` semantics retained so fractional ticks behave as today. No phase index is persisted (validator doc `:2103-2105` remains true): phase is pure `f(tick, timing)`, so changing timing mid-run needs no phase-state migration.

**Save:** no new top-level field; timing persists inside `transportation3R.intersections.signalTimings`. A new save version is still required (AGENTS.md rule 4: persisted-state change ⇒ new version; an older hydrate would otherwise silently drop timing on downgrade). Migration from `N`: the inner restore sees no `signalTimings` ⇒ defaults ⇒ today's behaviour. Timing referencing a missing junction **throws** during hydration (consistent with controls at `saveV9.ts:435-441`): junctions are rebuilt from the save's own roads first (`:326`), so a missing junction means an internally inconsistent save, i.e. corruption — unlike `lastSteppedTicks`, which is derived bookkeeping and is pruned (`:373-375`).

## Determinism risks

- **Offsets and large ticks:** keep the double-mod normalization; validate safe integers at every entry point so `tick - offset` can never exceed exact-integer range. Negative ticks already fail in `stepJunction` (`:543`); `movementPermission` with a negative tick keeps today's floor+double-mod behaviour.
- **Mid-run timing edits:** phase jumps are deterministic — the edit is a player command applied between ticks through the core API (same status as `setIntersectionControl` today), and service credits (`:587-592`) only accrue while a movement is permitted, so no credit state depends on the old cycle. No stored phase ⇒ nothing to strand.
- **Integer-only:** durations/offsets reject fractions (`Number.isSafeInteger`); the later UI parses integers and treats the sim's rejection as authoritative.
- **Omit-when-empty:** default snapshots and Prism control hashes stay byte-identical to today; the existing fixture (`hashes.json`) must pass **unmodified** — that is the regression tripwire.
- **Two wipe risks, both tasked:** `configure()` must purge timing for removed junctions (`:420-423` pattern), and the legacy adapter restore (`:1067-1091`) must carry timing through instead of rebuilding an empty snapshot.
- **Ordering:** all timing iteration (snapshot, validation) sorted by `junctionId`; no `Object.keys` order dependence, no RNG, no wall-clock anywhere in the new code.

## File Map

Modify (no creates):

- `src/simulation/traffic/IntersectionSystem.ts` — `SignalTiming`, `DEFAULT_SIGNAL_TIMING`, validation, overrides map, `movementPermission`, snapshot/restore/configure, adapter carry-through.
- `src/simulation/transportation/TransportNetworkStore.ts` — runtime facade (`setJunctionSignalTiming`, `junctionSignalTimingAt`), invariant checks in `validateTransportation3R`.
- `src/simulation/core/SimulationCoreBase.ts` — core facade (`setIntersectionSignalTiming`, `signalTimingAt`).
- `src/save/saveV9.ts` — `SaveV<N+1>` type/serialize/hydrate, reference validation.
- `src/save/save.ts` — chain `serializeCore`/`hydrateCore` to the new version.
- `src/native/ShadowSimulationRunner.ts` — integer keys for timing fields.
- `src/ui/Inspector.ts` — read-only signal-timing line (Task 7); edit controls later (Task 8 may also touch `src/app/GameApp.ts`).
- Tests: `tests/transport2-turn-movements.test.ts`, `tests/transport2-network-store.test.ts`, `tests/save-v9.test.ts`, `tests/native-engine-bridge.test.ts`, `tests/compound-mutation-rollback.test.ts`, `tests/presentation-contract.test.ts`, plus version-expectation bumps wherever `grep -rn "saveVersion, 22\|0\.22\.0-" tests src` (at impl time: the then-current version) hits.
- Docs: `README.md`, `docs/ARCHITECTURE.md`, `docs/SAVE_FORMAT.md`, `docs/TESTING.md`, `docs/wiki/Current-Status-and-Roadmap.md`, `docs/wiki/Glossary.md`; `package.json` + the two version fields in `package-lock.json`.

---

### Task 1: Pin today's phases, then add the timing type (no behaviour change)

**Files:**
- Modify: `src/simulation/traffic/IntersectionSystem.ts`
- Modify: `tests/transport2-turn-movements.test.ts`

**Interfaces:**
- Produces: `SignalTiming`, `DEFAULT_SIGNAL_TIMING`, internal `validateSignalTiming`.

- [ ] **Step 1: Write the failing tests**

Characterization first, in `tests/transport2-turn-movements.test.ts` beside the signal test at `:268`: for ticks 0–79 assert today's exact permissions for `m:west-through`, `m:west-left` (if the fixture NETWORK has one; otherwise reuse the existing movements), `m:north-through`, `m:north-right` — H-through protected on `[0,30)`, H-left protected on `[30,40)`, V-through on `[40,70)`, V-left on `[70,80)`, rights permissive outside their through window. Add validation tests: each field fractional/`NaN`/unsafe throws; duration 0 throws; `cycleTicks < 4` throws; durations not summing to cycle throws; `phaseOffsetTicks` negative or `>= cycleTicks` throws; `DEFAULT_SIGNAL_TIMING` deep-equals `{80, 30, 10, 30, 10, 0}`.

- [ ] **Step 2: Verify RED**

```bash
node --experimental-strip-types --test tests/transport2-turn-movements.test.ts
```

Expected: characterization passes (it pins current behaviour); type/validation tests fail (symbols missing).

- [ ] **Step 3: Implement**

In `IntersectionSystem.ts` beside `IntersectionControlSnapshot` (`:301-325`): add `SignalTiming` and `DEFAULT_SIGNAL_TIMING` as in Design decisions; add `validateSignalTiming(value: unknown, label: string)` following `requireFiniteNonNegative` (`:334-337`) style but safe-integer based. Replace the three `*_END` constants (`:329-331`) with durations derived from `DEFAULT_SIGNAL_TIMING` — or delete them if Task 2 lands in the same commit; do not leave two sources of truth. `SIGNAL_CYCLE_TICKS` (`:327`) goes away or becomes `DEFAULT_SIGNAL_TIMING.cycleTicks`; `movementPermission` still uses it unchanged in this task.

- [ ] **Step 4: Verify GREEN**

Same command; characterization and validation tests pass; existing tests at `:268-344` unchanged and green.

**Proves:** the default timing table is captured before any refactor, and invalid timings are rejectable.

### Task 2: Per-junction timing in `IntersectionControlSystem` (simulation core)

**Files:**
- Modify: `src/simulation/traffic/IntersectionSystem.ts`
- Modify: `tests/transport2-turn-movements.test.ts`, `tests/transport2-network-store.test.ts`

**Interfaces:**
- Consumes: `SignalTiming`, `DEFAULT_SIGNAL_TIMING`, `validateSignalTiming` (Task 1).
- Produces: `setSignalTiming(junctionId, timing | null)`, `signalTiming(junctionId): SignalTiming` (effective timing), `signalTimings` in snapshot/restore, purging in `configure()`, adapter carry-through.

- [ ] **Step 1: Write the failing tests**

In `tests/transport2-turn-movements.test.ts`:
- Custom cycle shifts phases: timing `{cycleTicks: 40, 15/5/15/5, offset 0}` ⇒ tick 20 (V-through) makes `m:north-through` protected, where the default makes it prohibited; tick 5 still H-through.
- Offset shifts phases: default splits with `phaseOffsetTicks: 10` ⇒ tick 5 ⇒ phase 75 ⇒ vertical-left window; tick 15 ⇒ phase 5 ⇒ H-through protected.
- `setSignalTiming(j, null)` restores default behaviour; unknown junction throws (pattern `:442-443`); invalid timing throws and leaves the previous override intact.
- Snapshot round-trip with timing (extend `:324-344` pattern); `restore()` rejects a snapshot with duplicate-junction timing, unknown junction, or bad sum — and leaves the target system byte-identical (validate-before-swap, `:692-783` pattern; cf. atomicity assertions in `tests/save-v9.test.ts:726-752`).
- `configure()` purge: timing for a junction removed from the authority is dropped (mirror the `lastSteppedTicks` purge test at `tests/transport2-network-store.test.ts:831-845`).

- [ ] **Step 2: Verify RED** — same focused command; new tests fail because overrides are ignored.

- [ ] **Step 3: Implement**

- Add `private readonly signalTimingOverrides = new Map<JunctionId, SignalTiming>()` beside `controlOverrides` (`:380-383`).
- `setSignalTiming`: unknown junction throws; `null` deletes; otherwise `validateSignalTiming` then store a copy. `signalTiming(junctionId)` returns the override or `DEFAULT_SIGNAL_TIMING` (frozen copy).
- `movementPermission` (`:464-495`): after the stop early-exit (`:470`), read effective timing for `movement.junctionId`; compute `phase` with offset as in Design decisions; derive the four ends from durations; keep the turn-kind mapping (`:489-494`) byte-for-byte.
- `configure()` (`:395-436`): purge `signalTimingOverrides` entries whose junction vanished, beside the control purge (`:420-423`).
- `IntersectionControlSnapshot` (`:301-325`): add optional `signalTimings`. `snapshot()` (`:642-690`): emit sorted+frozen only when non-empty. `restore()` (`:692-783`): validate all timing entries (junction known, no duplicates, `validateSignalTiming`) while building replacement maps; swap timing map with the others in the commit block (`:768-782`); missing field ⇒ empty map.
- Adapter (`:1067-1091`): before building `converted`, read `this.runtime.intersections.snapshot().signalTimings` and include it in `converted`, so the legacy restore path preserves 3R timing instead of wiping it.

- [ ] **Step 4: Verify GREEN** — focused test files pass, including all Task 1 characterization tests unchanged.

**Proves:** a custom cycle/offset shifts phase permissions exactly as specified; defaults are untouched; timing survives snapshot/restore/reconfigure and the legacy adapter path.

### Task 3: Live-core facade (runtime + core APIs)

**Files:**
- Modify: `src/simulation/transportation/TransportNetworkStore.ts`
- Modify: `src/simulation/core/SimulationCoreBase.ts`
- Modify: `tests/transport2-compatibility.test.ts` (or `tests/save-v9.test.ts` live block)

**Interfaces:**
- Consumes: `IntersectionControlSystem.setSignalTiming`/`signalTiming` (Task 2).
- Produces: `Transportation3RRuntime.setJunctionSignalTiming(nodeId, timing | null): { ok, reason? }`, `junctionSignalTimingAt(nodeId): SignalTiming | null`; `SimulationCore.setIntersectionSignalTiming(x, y, timing | null)` and `signalTimingAt(x, y)` on `SimulationCoreBase`. UI (Task 8) consumes the setter; Inspector (Task 7) consumes the getter.

- [ ] **Step 1: Write the failing tests**

Live test mirroring `tests/save-v9.test.ts:374-400`: build a collector cross, `setIntersectionControl(…, "signal")`, assert `signalTimingAt` returns the default, set a custom timing via the core API, assert `signalTimingAt` returns it, assert `{ ok: false }` on a mid-block cell and on a 2-leg junction (guards mirror `TransportNetworkStore.ts:1864-1869`), assert clearing with `null` restores the default. Two seeded cores given the same custom timing step identically (`serializeCore` deep-equal after N ticks).

- [ ] **Step 2: Verify RED** — methods missing.

- [ ] **Step 3: Implement**

Runtime methods beside `setJunctionControl`/`junctionControlAt` (`TransportNetworkStore.ts:1859-1879`): resolve legacy node → junction, apply the same ≥3-leg guard, delegate to `this.intersections`; invalidate `markerCache` on set as `:1871` does. Core methods beside `setIntersectionControl`/`intersectionControlAt` (`SimulationCoreBase.ts:600-612`): `refreshNetwork` first, convert `(x, y)` to `` `n:${x},${y}` ``, delegate. No state stored outside `IntersectionControlSystem`.

- [ ] **Step 4: Verify GREEN** — focused live test passes.

**Proves:** the player-facing typed command and read API work end-to-end on a live core, with the same refusal semantics as stop/signal switching today.

### Task 4: Save version V24 (or next free) — serialize, hydrate, migrate, corrupt

**Files:**
- Modify: `src/save/saveV9.ts`, `src/save/save.ts`
- Modify: `tests/save-v9.test.ts`; version-expectation bumps in tests/smokes per File Map grep.

**Interfaces:**
- Consumes: `signalTimings` in `IntersectionControlSnapshot` (Task 2) — already serialized inside `transportation3R.intersections` since V10 (`saveV9.ts:300`).
- Produces: `SaveV<N+1>`, `serializeCoreV<N+1>`, `hydrateCoreV<N+1>`; `serializeCore`/`hydrateCore` end at the new version.

- [ ] **Step 1: Write the failing tests** (in `tests/save-v9.test.ts`, beside `:374-400` and the corruption block at `:430-459`)

- Round-trip: custom timing on a live core ⇒ `serializeCore` carries it under `transportation3R.intersections.signalTimings`; `hydrateCore(structuredClone(save))` restores it; re-serialize deep-equals.
- Default omitted: no overrides ⇒ serialized intersections has no `signalTimings` field (mirror `:399`).
- Continuation: custom timing, save at tick T, step both cores 400 ticks, serializations deep-equal (pattern `:402-428`).
- Migration: take a current save, downgrade its envelope to the previous version (`saveVersion`/`gameVersion` of `N`, no timing field) ⇒ `hydrateCore` succeeds, effective timing is `DEFAULT_SIGNAL_TIMING`, and 400-tick continuation equals an uninterrupted default core. This is the "old saves behave identically" proof.
- Corruption (clone a V<N+1> save, mutate, assert `hydrateCore` throws and a subsequent valid hydrate still works — pattern `:430-433`): timing junctionId unknown (`/missing/`-style message from `validateTransportationReferences`); duplicate junction entries; fractional `cycleTicks`; durations not summing to cycle; `phaseOffsetTicks >= cycleTicks`; negative duration; `signalTimings` not an array; timing entry not an object.

- [ ] **Step 2: Verify RED** — new version/tests fail.

- [ ] **Step 3: Implement**

- `saveV9.ts`: `SaveV<N+1> = Omit<SaveV<N>, "saveVersion" | "gameVersion"> & Readonly<{ saveVersion: N+1; gameVersion: "0.<N+1>.0-signal-timing" }>` following V22 (`:1028-1032`); `serializeCoreV<N+1>(core, base = serializeCoreV<N>(core))` following `:1034-1044` (no new field — timing already rides in the snapshot; the version bump is for the changed snapshot shape); `hydrateCoreV<N+1>` following V21/V22 (`:1011`, `:1280-1290`): wrong version ⇒ delegate to `hydrateCoreV<N>`; check `gameVersion`; strip envelope fields, downgrade to `N`, call `hydrateCoreV<N>` — the inner V10 hydrate restores intersections (and therefore timing) through the Task 2 `restore()`. Migration (Step 1 above) falls out of "missing field ⇒ defaults".
- `validateTransportationReferences` (`:426-441`): when `signalTimings` present, each `junctionId` must exist (throw `V<N+1> signal timing references missing junction: …`), mirroring the controls loop. Runs before any restore (`:328`), so a forged save commits nothing. No prune entry in `pruneStaleTransportationSaveState` (decision recorded in Design decisions).
- `save.ts`: import/export the new functions and type; `serializeCore` wraps the chain with the new serializer outermost (`:58-62` pattern); `hydrateCore` delegates to the newest hydrate (`:65`).
- Bump `package.json` version to `0.<N+1>.0-signal-timing` and the two matching `package-lock.json` fields by hand. Update every version-expectation assertion and Python smoke found by the File Map greps (representative sites at planning time: `tests/save-v9.test.ts:262-270,336-337,372,888,916`, `tests/smoke/phase6_smoke.py:120-121,155`, `tests/smoke/urban_fabric_smoke.py:133-134`).

- [ ] **Step 4: Verify GREEN** — `tests/save-v9.test.ts` plus every touched version-expectation file pass.

**Proves:** custom timing persists, round-trips, and continues identically; pre-slice saves migrate to default timing with identical continuation; forged timing payloads are rejected whole.

### Task 5: Prism transportation projection

**Files:**
- Modify: `src/native/ShadowSimulationRunner.ts`
- Modify: `tests/native-engine-bridge.test.ts`
- No change expected: `tests/fixtures/prism-transportation/hashes.json`

**Interfaces:**
- Consumes: `signalTimings` in the intersections snapshot (Task 2), surfaced automatically via `projectTransportation` (`ShadowSimulationRunner.ts:483`).

- [ ] **Step 1: Write the failing tests**

Beside `tests/native-engine-bridge.test.ts:1207-1218`: set a fractional timing value through a raw snapshot/`restore` forgery path the test controls, assert `projectTransportation` throws `/safe integer/`; set a valid custom timing on a seeded city, assert the projected `control` contains the timing integers, its hash differs from the default city's, and save→hydrate preserves the hash (pattern `:1194-1204`).

- [ ] **Step 2: Verify RED** — fractional values currently quantize silently to 6 decimals.

- [ ] **Step 3: Implement**

Add `cycleTicks`, `horizontalThroughTicks`, `horizontalLeftTicks`, `verticalThroughTicks`, `verticalLeftTicks`, `phaseOffsetTicks` to the integer-key list in `normalizeTransportation` (`:445-458`). Nothing else: `projectTransportation`/`hashTransportation` (`:478-503`) need no shape change because timing is inside `control`. Because default snapshots omit `signalTimings`, the committed fixture hashes (`hashes.json:5,13`) must pass **unmodified** — if they change, the implementer stopped omitting defaults; fix the omission, do not regenerate the fixture. No C++ changes (see Out of scope).

- [ ] **Step 4: Verify GREEN** — fixture test at `:1233-1287` passes with the untouched fixture; new tests pass.

**Proves:** the Prism reference projection treats timing as integers, default-city hashes are unchanged, and custom timing is visible to (and preserved across) projection round-trips.

### Task 6: Kernel invariant + transaction-checkpoint regression

**Files:**
- Modify: `src/simulation/transportation/TransportNetworkStore.ts`
- Modify: `tests/transport2-network-store.test.ts`, `tests/compound-mutation-rollback.test.ts`

**Interfaces:**
- Consumes: `signalTimings` in `IntersectionControlSnapshot` (already part of `Transportation3RConsistencyInput`, `:2026-2033`).

- [ ] **Step 1: Write the failing tests**

Invariant (beside the live-invariant block at `tests/transport2-network-store.test.ts:~1059-1105`): assemble a consistency input whose `intersections.signalTimings` has (a) an unknown junction, (b) a duplicate junction, (c) durations not summing to cycle, (d) `phaseOffsetTicks >= cycleTicks`, (e) a fractional field ⇒ `validateTransportation3R` throws each time; a valid custom timing passes; the live core passes after steps with custom timing set.
Checkpoint: set custom timing, capture checkpoint, change/clear timing, restore, assert `signalTimingAt` returns the captured timing (capture/restore already route through snapshot at `AuthoritativeTransactionCheckpoint.ts:69,128` — this test pins that).

- [ ] **Step 2: Verify RED** — validator currently ignores timing.

- [ ] **Step 3: Implement**

In `validateTransportation3R`, intersections section (`:2280+`), beside the controls loop (`:2282-2294`): iterate `intersections.signalTimings ?? []` with a `Set` for duplicates; junction must exist; reuse `transportation3RSafeCount` (`:2035-2041`) for safe-integer/non-negative, then the sum and offset-range rules from Task 1's validation (call the shared `validateSignalTiming` if exported from `IntersectionSystem.ts`, else inline the same checks — one implementation preferred). Update the doc bullet at `:2103-2105`: phase index is still not stored, but persisted timing config is now range-checked here. Registration at `SimulationCoreBase.ts:415-427` needs no change.

- [ ] **Step 4: Verify GREEN** — both test files pass; `npm run typecheck` clean.

**Proves:** corrupt timing cannot exist in a live core undetected, and transaction rollback restores timing exactly.

### Task 7: UI read-only — Inspector shows effective timing

**Files:**
- Modify: `src/ui/Inspector.ts`
- Modify: `tests/presentation-contract.test.ts`

**Interfaces:**
- Consumes: `SimulationCore.signalTimingAt(x, y)` (Task 3) and `intersectionControlAt` (existing).
- Produces: presentation-only lines; no writes anywhere.

- [ ] **Step 1: Write the failing tests**

Beside the road inspection at `tests/presentation-contract.test.ts:45`: on a ≥3-road junction with signal control, `inspectCell(core, x, y).lines` contains a signal-timing line naming cycle and splits (default values); stop-controlled and non-junction road cells show no timing line; with a custom timing set via the core API, the line shows the custom numbers. Assert the line is derived from read APIs only (inspection does not mutate: serialize before/after inspection, deep-equal).

- [ ] **Step 2: Verify RED** — line absent.

- [ ] **Step 3: Implement**

In `roadTransportLines` (`Inspector.ts:83-91`): when `control === 'signal'`, read `core.signalTimingAt(x, y)` and append e.g. `` `Signal cycle: 80 ticks (H through 30 · H left 10 · V through 30 · V left 10 · offset 0)` ``. Optionally append the current phase computed from `core.clock.tick` — display math only, never fed back into the sim. No changes to `ToolController` or `GameApp` in this task.

- [ ] **Step 4: Verify GREEN** — presentation tests pass; `npm run architecture:check` passes (ui → simulation read direction only).

**Proves:** players can see effective timing today, with zero presentation-side authority.

### Task 8: UI edit — typed command from the Inspector (separate, later worker)

**Files:**
- Modify: `src/ui/Inspector.ts` and/or `src/app/GameApp.ts` (street-policy block `:185-187`, binding pattern `:304-315`)
- Modify: `tests/presentation-contract.test.ts` (and a smoke only if the F7 smoke work has landed)

**Interfaces:**
- Consumes: `SimulationCore.setIntersectionSignalTiming(x, y, timing | null)` (Task 3) — the only write path.
- Produces: per-junction cycle/split/offset controls in the Inspector for the inspected junction; "reset to default" posts `null`.

- [ ] **Step 1: Write the failing tests:** UI-level test drives the control → core timing changes → save round-trips it; invalid input (non-integer, splits ≠ cycle, offset out of range) surfaces the core's rejection and changes nothing. Keep the traffic-signal toggle tool (`ToolController.ts:78-82`) untouched.

- [ ] **Step 2: Verify RED.**

- [ ] **Step 3: Implement:** controls render only for signal junctions the player is inspecting; values pass through as a typed `SignalTiming | null` to the core command; errors flash via the existing notification path (`GameApp.ts:310-313` pattern). UI never writes `transportation3R` stores directly (layer rules, AGENTS.md rule 3). A citywide "default cycle for new signals" policy, if ever wanted, is a separate slice layering on this map — not part of F8.

- [ ] **Step 4: Verify GREEN** — presentation tests + `npm run verify:fast` (or at minimum typecheck/lint/architecture + focused tests) pass.

**Proves:** editing is possible only through the typed, validated core command, and bad input is rejected by the simulation, not the widget.

### Task 9: Docs + final gate

**Files:**
- Modify: `README.md`, `docs/ARCHITECTURE.md`, `docs/SAVE_FORMAT.md`, `docs/TESTING.md`, `docs/wiki/Current-Status-and-Roadmap.md`, `docs/wiki/Glossary.md`

- [ ] **Step 1:** Update version mentions: `README.md:40-41`, `ARCHITECTURE.md:243-244`, `SAVE_FORMAT.md:5-6`, `TESTING.md:341-342`, `Glossary.md:75` (new `Save V<N+1>` entry; add a "signal timing" glossary term if the docs introduce one).
- [ ] **Step 2:** `docs/ARCHITECTURE.md` 3R section (`:243-247`) and invariant description (`:265`): timing owned by `IntersectionControlSystem`, stored in the intersection snapshot, omit-when-default, phase derived not stored; checkpoint covers it via snapshot.
- [ ] **Step 3:** `docs/SAVE_FORMAT.md`: note `signalTimings` inside `intersections` (`:492`), the omit-at-default rule beside the meter-rate rule (`:500`), and the `N → N+1` migration ("missing field ⇒ today's 80-tick default; continuation identical").
- [ ] **Step 4:** `docs/wiki/Current-Status-and-Roadmap.md:32`: remove "Signal timing (cycle, offsets) … not yet player-editable" (or narrow it to whatever Task 8's landing state actually supports — read-only visibility vs full edit — and say so precisely). `docs/TESTING.md`: add the new contracts (characterization table, migration identity, corruption set, fixture-unchanged tripwire).
- [ ] **Step 5: Verify**

```bash
npm run format
npm run verify:fast
```

Expected: all green. If `verify:full` can run (Chromium available), run it too and record the result; otherwise state it was not run.

**Proves:** docs match shipped behaviour and the full gate is green.

## Test list (consolidated)

| Kind | Where | Cases |
|---|---|---|
| Unit | `tests/transport2-turn-movements.test.ts` | 0–79 characterization of today's phases (Task 1); custom cycle shifts permissions; offset shifts permissions; setter validation + clear-to-default; snapshot/restore round-trip and atomic rejection; `configure()` purge (Task 2). |
| Live | `tests/transport2-compatibility.test.ts` or `tests/save-v9.test.ts` live block | Core facade set/get/clear, refusal on non-junction and <3-leg cells, twin-seeded-cores determinism with custom timing (Task 3). |
| Save round-trip | `tests/save-v9.test.ts` | Custom timing persists and re-serializes deep-equal; default omitted (Task 4). |
| Save continuation | `tests/save-v9.test.ts` | Save at T with custom timing ⇒ 400-tick continuation identical (Task 4). |
| Migration | `tests/save-v9.test.ts` | Previous-version save ⇒ default timing, 400-tick continuation identical to uninterrupted today-behaviour core (Task 4). |
| Corruption | `tests/save-v9.test.ts` | Unknown/duplicate junction, fractional, bad sum, bad offset, negative, non-array, non-object ⇒ hydrate throws, valid save still loads (Task 4). |
| Prism | `tests/native-engine-bridge.test.ts` | Integer enforcement; custom timing changes control hash and survives save/hydrate; default fixture `hashes.json` **unchanged** (Task 5). |
| Invariant | `tests/transport2-network-store.test.ts` | Validator throws on each corrupt timing shape; live core passes (Task 6). |
| Checkpoint rollback | `tests/compound-mutation-rollback.test.ts` | Timing restored after rollback (Task 6). |
| UI read-only | `tests/presentation-contract.test.ts` | Inspector line shows effective/default/custom timing; inspection mutates nothing (Task 7). |
| UI edit (later) | `tests/presentation-contract.test.ts` | Edit via typed command only; invalid input rejected by sim (Task 8). |

## Acceptance

F8 is done when: Tasks 1–7 and 9 have landed (Task 8 may be a declared follow-up slice using Task 3's command), `npm run verify:fast` is green, and the evidence above shows (a) default behaviour byte-identical — characterization table, unchanged Prism fixture, migration continuation — and (b) custom per-junction timing shifting phase permissions deterministically through the sim, the save, the invariant, and the checkpoint.
