# Phase 9.2 — Wastewater Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use `civic-foundry-slice` +
> `test-driven-development` to implement this plan task-by-task, one commit
> per task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Add the live-core-only wastewater network (collection → pumping →
treatment → discharge/reuse) as a conserved integer-unit pass over today's
road-component zones. Inflow is 9.1's *delivered* water only (never demand or
production); each placed water facility is also a treatment node with a
bounded pending queue; treated effluent is discharged and untreated excess is
reported as a Phase 10 input. Persisted in Save V27, guarded by a kernel
invariant and the transaction checkpoint, visible read-only in the Inspector.
The frozen V7 oracle and every legacy consumer (`utilitySnapshot`, gates,
attractiveness, HUD) are unchanged by this slice.

**Architecture:** New `WastewaterSystem` folded into
`src/simulation/utilities/UtilitySystem.ts` (no new `.ts` file, AGENTS.md
rule 11), installed only on the live `SimulationCore` beside `waterSupply`
(`src/simulation/core/SimulationCoreBase.ts`). It reads placed `water`
facilities from `UtilitySystem` (which stays the facility owner), owns only
per-facility pending-queue levels keyed by facility id, and advances as kernel
system `wastewater` every 10 ticks **after `water-supply`** in the same tick,
so it always consumes the freshest delivered volumes. Power, landfill and the
water half of `UtilitySystem.evaluate` are untouched.

**Tech Stack:** Strict TypeScript (ES modules), Node built-in test runner
(`node --experimental-strip-types --test`), existing snapshot/restore
validate-before-commit pattern, kernel systems/invariants and the
authoritative transaction checkpoint.

**Spec:**
`docs/superpowers/specs/2026-12-15-phase9-infrastructure-networks-design.md`
(§3 slice table, §8 invariant sketch, §10 item 3, Q10 in §13); the 9.1 plan
`docs/superpowers/plans/2026-12-15-phase9-1-water-supply.md` is the pattern
for every task below, including its two review fixes (exact-coverage restore
and pure read paths that never seed/prune on read).

## Global Constraints

- **Save version:** ship **V27** (`0.27.0-wastewater`) migrating from V26.
  Re-confirm on `origin/main` (`src/save/save.ts`, `package.json`) immediately
  before the save tasks and again before finishing; if V27 has been claimed,
  stop with `STATUS: partial`. Do not hard-code any other version.
- **Legacy oracle untouched.** `LegacySimulationCore` output stays
  byte-identical. All new behaviour is live-core-only; the pass writes
  nothing into `utilitySnapshot`.
- **Integer units only.** Every persisted or pass-carried flow/level is a
  safe integer. Validate with `Number.isSafeInteger` at every
  restore/hydration boundary; reject, never clamp or normalize.
- **One owner.** `UtilitySystem` owns facility existence/placement;
  `WaterSupplySystem` owns storage and delivered volumes; `WastewaterSystem`
  owns pending queues and pass output. UI/rendering read through typed core
  getters only.
- **Validate before commit + exact coverage.** `restore()` builds the whole
  replacement map, validates every record against the restored facility
  list, and requires exactly one record per placed water facility (a missing
  record is corruption, not a full/empty reseed); only then swaps. Migration
  never calls `restore` — it derives the empty starting queue.
- **Pure reads.** `snapshot()`/`facilityView()` derive records from the
  current facility list without seeding or pruning the authoritative map
  (9.1 review fix). Seeding/pruning happens only inside `advance()`.
- **Stable ordering:** facility/building/zone iteration sorted by id; no
  `Object.keys`-order dependence, no `Math.random`, no wall-clock. This slice
  draws no RNG.
- **No new money movement, no new facility types, no new dependencies.**

## Product-owner decisions (recorded 2026-12-15, spec Q10/Q3/Q9/Q14 applying to 9.2)

- **D1 — Return fraction (Q10): 80%** of delivered water returns as
  wastewater, expressed as integers `returnNumerator: 4,
  returnDenominator: 5`. Per-building inflow is
  `floor(deliveredWaterUnits * 4 / 5)` in integer arithmetic; the remainder
  is consumed/lost inside the building and never enters the network.
- **D2 — Treatment capacity is per-facility:** each placed `water` facility
  is the zone's treatment node and treats up to the existing catalogue
  capacity (`UTILITY_DEFINITIONS.water.capacity` = 150 units/pass), reusing
  the catalogue as the single source of truth. No new placeable facility
  type or tool in 9.2.
- **D3 — Pending queue:** each facility queues untreated collected
  wastewater awaiting treatment, capacity **150 units**
  (`queueCapacityPerFacility`, one pass of treatment). Newly placed and
  migrated facilities start with an **empty** queue (0) — there was no
  wastewater authority before 9.2, so no backlog is fabricated. Migration
  byte-identical continuation is therefore pinned on a fixture whose queue
  stays empty (inflow ≤ treatment capacity every pass), the analogue of
  9.1's full-storage surplus fixture.
- **D4 — Zones/topology (Q3):** distribution stays implicit in road
  corridors. Zones are road components (cached by
  `(roads.geometryRevision, utilities.facilityRevision)`, the 9.1 key);
  a building joins the adjacent component with the most treatment capacity
  (tie: lowest component id); a facility's zone is its lowest adjacent
  component. An orphaned facility (no adjacent road) collects and treats
  nothing and its queue freezes, mirroring 9.1.
- **D5 — Collection allocation:** a zone's collected total is allocated to
  its facilities treatment-first in facility-id order: round 1 fills each
  facility's treatment space (`treatmentCapacity - pendingBefore`), round 2
  fills queue space up to `treatmentCapacity + queueCapacity -
  pendingBefore` total accepted this pass (so its post-treatment queue can
  never overflow by construction, and no facility queues wastewater while a
  sibling's treatment sits idle). Zone inflow
  no facility can accept is untreated discharge this pass. Per-building
  `collectedUnits` is apportioned from the zone collected total by largest
  remainder over inflow (existing `apportionWaterUnits`, ties by building
  id), so per-building sums are exact. Per-building `treatedUnits` uses FIFO
  attribution: treatment first drains the queued backlog, and only treatment
  beyond a facility's `pendingBefore` is attributed to this pass's inflow
  (apportioned the same way); backlog treatment remains facility-level
  accounting, so the per-building treated sum can be below the pass treated
  total when a queue drains.
- **D6 — Discharge/reuse boundary (Q10):** all treated effluent is
  **discharged** in 9.2 (`dischargedUnits === treatedUnits`); reuse share is
  0 and deferred. Untreated discharge is exactly the zone excess reported
  as `uncollectedUnits` (facility-level overflow cannot occur by the D5
  acceptance cap, so there is no overflow term) and is a reported pass
  output for Phase 10 only — it has **no**
  effect on population, health, development gates or any ratio in 9.2.
- **D7 — Cadence:** every 10 ticks as kernel system `wastewater` after
  `water-supply` (and transitively after `legacy-v7-city`); invariant
  `wastewater-consistent` at the same cadence. Inflow with no water pass yet
  (fresh core, just after load) is 0 until the next aligned pass, where the
  water pass runs first in the same tick — deterministic and identical for
  save→load→continue twins.
- **D8 — Deferred exactly as the spec records:** explicit pipes (Q3),
  condition/failures/staffing (Q9), demand-driver switch (Q7 — inflow comes
  only from 9.1 delivered volumes), tariffs (Q8), regional boundary flows
  (Q14), stormwater/power/telecom (9.3–9.5).

**Known limitation — zone choice (recorded in review of PR #236):** a
building adjacent to two road components joins the component with the
largest *total* treatment capacity, even if that zone's facilities have no
free treatment or queue space this pass while the neighbouring zone's sit
idle. Assignment is by capacity, never re-evaluated against free space, and
there is no spillover re-assignment: inflow assigned to a saturated zone
discharges untreated instead of travelling to the idle zone. This mirrors
9.1's assignment by production capacity (the same zone a building's water
came from need not be the zone with free wastewater capacity) and is
accepted for 9.2; a free-space-aware assignment would be a later,
separately-decided behaviour change.

## Design: owned state and the pass

```ts
export type WastewaterFacilityState = Readonly<{ facilityId: string; pendingUnits: number }>;
export type WastewaterSnapshot = Readonly<{ facilities: readonly WastewaterFacilityState[] }>; // sorted by facilityId

export type WastewaterFacilityPassRow = Readonly<{
  facilityId: string;
  collectedUnits: number;
  treatedUnits: number;
  dischargedUnits: number;        // == treatedUnits in 9.2 (D6)
  pendingUnits: number;           // queue after the pass
  zoneInflowUnits: number;
  zoneCollectedUnits: number;
  zoneTreatedUnits: number;
}>;

export type WastewaterPass = Readonly<{
  tick: number;
  perBuilding: Readonly<Record<string, Readonly<{
    deliveredWaterUnits: number; inflowUnits: number;
    collectedUnits: number; treatedUnits: number;
  }>>>;
  facilities: readonly WastewaterFacilityPassRow[];
  inflowUnits: number;
  collectedUnits: number;
  treatedUnits: number;
  dischargedUnits: number;
  untreatedDischargeUnits: number; // == uncollectedUnits in 9.2 (zone excess only; no facility overflow term)
  uncollectedUnits: number;        // inflow - collected
  pendingUnits: number;            // sum of queue levels after the pass
}>;
```

**Tuning (`src/data/utilities.ts`):**

```ts
export const WASTEWATER_RULES = Object.freeze({
  passIntervalTicks: 10,
  returnNumerator: 4,
  returnDenominator: 5,
  queueCapacityPerFacility: 150,
});
```

**The pass** (`advance(tick, buildings, waterPass)`):

1. Sync queues to the current water-facility list (new ⇒ 0 pending; vanished ⇒ pruned).
2. Per facility sorted by id, zone = lowest adjacent component (cached index);
   per-component treatment capacity = facilities × catalogue capacity.
3. Occupied buildings sorted by id; `deliveredWaterUnits` from the supplied
   `WaterSupplyPass.perBuilding` (0 when the building/pass is absent);
   `inflowUnits = floor(delivered * 4 / 5)` in integers (BigInt, mirroring
   `apportionWaterUnits`); zone assignment by most treatment capacity, tie
   lowest component id.
4. Per zone, allocate zone inflow to facilities in id order per D5; per
   facility `available = pendingBefore + collected`,
   `treated = min(treatmentCapacity, available)`,
   `pendingAfter = min(queueCapacity, available - treated)`,
   `discharged = treated` (the D5 acceptance cap means `available - treated`
   never exceeds the queue cap, so there is no facility overflow term).
   Conservation per facility:
   `pendingBefore + collected = treated + pendingAfter`.
5. Apportion zone `collected`/`treated` to buildings by largest remainder
   over inflow. Zone excess (`zoneInflow - zoneCollected`) is untreated
   discharge. Totals conservation:
   `inflow + Σ pendingBefore = treated + Σ pendingAfter + untreatedDischarge`.

**Snapshot write-back (live core):** none (D6). `advanceWastewater(tick)`
only runs the pass; `utilitySnapshot` is exactly what the legacy tick and
the water pass wrote.

**Save:** new top-level `wastewater: WastewaterSnapshot`, always emitted
(empty list when no water facility). Migration from V26: strip any forged
`wastewater` field, hydrate through `hydrateCoreV26`, never call `restore`;
queues derive empty (0) for every placed water facility.

## Determinism risks

- **Freshest-water ordering.** `wastewater` registers `after: ['water-supply']`,
  so at every 10-tick boundary the pass consumes that same tick's delivered
  volumes. After a load both twins have `lastPass === null` and re-align at
  the next boundary the same way, so continuation stays identical.
- **Checkpoint restore vs cache.** Both cache keys are monotonic across
  restore (9.1 argument); the wastewater cache uses the same key.
- **Mid-run placement.** A facility placed between ticks syncs with an empty
  queue at the next pass; it collects from that pass onward. Pinned by test.
- **Floats.** None are persisted or drive apportionment; the return fraction
  is integer floor division. Zone untreated fraction, if ever shown, is a
  derived read-time float.

## File Map

Modify (no creates):

- `src/data/utilities.ts` — `WASTEWATER_RULES`.
- `src/simulation/utilities/UtilitySystem.ts` — `WastewaterSystem`, pass/snapshot
  types, `validateWastewater`.
- `src/simulation/core/SimulationCoreBase.ts` — `wastewater` field + install,
  `advanceWastewater(tick)`, `wastewaterFacilityAt(x, y)` getter,
  `wastewater-consistent` invariant registration.
- `src/simulation/core/SimulationCore.ts` — kernel system `wastewater` registration.
- `src/simulation/core/AuthoritativeTransactionCheckpoint.ts` — capture/restore `wastewater`.
- `src/save/saveV9.ts` — `SaveV27`, serialize/hydrate, strip-on-migration.
- `src/save/save.ts` — chain to V27.
- `src/ui/Inspector.ts` — wastewater lines on the water-facility card.
- Tests: `tests/core-city-loop.test.ts`, `tests/save-v9.test.ts`,
  `tests/compound-mutation-rollback.test.ts`, `tests/presentation-contract.test.ts`,
  plus latest-version expectation bumps wherever
  `grep -rn "saveVersion, 26\|0\.26\.0-" tests src` hits at implementation time
  (including `tests/smoke/*.py` `== 26` assertions).
- Docs: `README.md`, `docs/ARCHITECTURE.md`, `docs/SAVE_FORMAT.md`,
  `docs/TESTING.md`, `docs/wiki/Current-Status-and-Roadmap.md`,
  `docs/wiki/Glossary.md`, `tests/kernel-performance-evidence.md`;
  `package.json` + the two version fields in `package-lock.json`.

---

### Task 1: Plan (this document)

- [ ] Record D1–D8 above; confirm V27 unclaimed on `origin/main`.

### Task 2: Tuning constants + characterization pins

**Files:** `src/data/utilities.ts`, `tests/core-city-loop.test.ts`

- Return-fraction pins against today's delivered volumes (hand-computed
  `floor(delivered * 4 / 5)` cases) and `WASTEWATER_RULES` deep-equals
  `{ passIntervalTicks: 10, returnNumerator: 4, returnDenominator: 5, queueCapacityPerFacility: 150 }`.
- RED: rules missing. GREEN: constants only, no behaviour change.

### Task 3: `WastewaterSystem` pass, snapshot and restore (unit)

**Files:** `src/simulation/utilities/UtilitySystem.ts`, `tests/core-city-loop.test.ts`

Produces `WastewaterSystem` with
`advance(tick, buildings, waterPass): WastewaterPass`,
`snapshot()/restore(snapshot, facilities)`,
`facilityView(facilityId)`, `lastPass()`,
`diagnostics()` (`passes`, `componentIndexBuilds`, `lastPassTick`).

Tests: surplus treats all inflow (queue stays 0, treated = inflow, discharged
= treated); deficit queues (inflow > treatment ⇒ pending grows to cap, then
zone untreated discharge; queue drains when inflow stops); conservation per
facility and in total every pass; multi-facility sequential allocation in id
order; orphan freeze (queue frozen, collects/treats 0, ratios n/a);
no-water-pass ⇒ zero inflow; unconnected building (delivered 0) ⇒ inflow 0;
new facility syncs empty in snapshot before any pass; snapshot/restore
round-trip; restore rejects atomically (unknown/duplicate/non-water/missing
record, fractional/negative/over-capacity pending, non-array, non-object);
pure reads (snapshot/view during a facilities-list absence neither prune nor
seed — 9.1 review-fix pattern); cache rebuild counts (1 steady, +1 after a
road change, snapshot adds none).

### Task 4: Live-core wiring — field, kernel system, getter

**Files:** `src/simulation/core/SimulationCoreBase.ts`,
`src/simulation/core/SimulationCore.ts`, `tests/core-city-loop.test.ts`

`core.wastewater` field; `advanceWastewater(tick)` passes
`this.buildings.occupied()` and `this.waterSupply.lastPass()`; kernel system
`wastewater` every 10 ticks after `water-supply`; `wastewaterFacilityAt(x,y)`
null except at water cells. Tests: deficit city accumulates pending and
`lastPass().inflowUnits` equals Σ `floor(delivered*4/5)` from the same tick's
water pass; `utilitySnapshot` is untouched by wastewater (deep-equal before/
after a wastewater-only boundary is covered by the water assertions);
legacy twin unchanged; twin live cores deep-equal saves.

### Task 5: Kernel invariant `wastewater-consistent`

**Files:** `src/simulation/utilities/UtilitySystem.ts`,
`src/simulation/core/SimulationCoreBase.ts`, `tests/core-city-loop.test.ts`

`validateWastewater({facilities, snapshot, lastPass})` throws on: unknown/
duplicate/missing snapshot record; pending out of bounds; per-building
inflow ≠ `floor(delivered*4/5)`, collected > inflow, treated > collected;
per-building sums ≠ pass totals; treated above per-facility treatment
capacity; row pending ≠ snapshot pending; per-facility or total conservation
failure; `discharged ≠ treated`; untreated discharge not reconciling.
Registration beside `water-supply-consistent` at 10-tick cadence; a stepped
live deficit core passes.

### Task 6: Transaction checkpoint capture/restore

**Files:** `src/simulation/core/AuthoritativeTransactionCheckpoint.ts`,
`tests/compound-mutation-rollback.test.ts`

Capture `wastewater: core.wastewater.snapshot()` beside `waterSupply`;
restore after `waterSupply.restore(...)`. Test beside the water checkpoint
test: capture with pending > 0, step until pending changes, restore, assert
snapshot deep-equal and post-restore pass conserves.

### Task 7: Save V27 — serialize, hydrate, migrate, corrupt

**Files:** `src/save/saveV9.ts`, `src/save/save.ts`, `tests/save-v9.test.ts`,
version-expectation bumps, `package.json` + `package-lock.json` (by hand).

First: `git fetch origin`, confirm V27 still unclaimed on `origin/main`.
`SaveV27 = Omit<SaveV26, ...> & { saveVersion: 27; gameVersion:
"0.27.0-wastewater"; wastewater: WastewaterSnapshot }`;
`serializeCoreV27` spreads the V26 base; `hydrateCoreV27` strips the field
for pre-V27 input (forged field incl. fractional pending ignored, never
honoured), throws on wrong game version, delegates V27 payloads through
`hydrateCoreV26` then `core.wastewater.restore(...)` (exact coverage).
Tests beside the V26 block: round-trip with pending > 0 persists and
re-serializes deep-equal; empty city carries `wastewater.facilities: []`;
400-tick continuation identical; V26 migration ⇒ pending 0 everywhere and
byte-identical 400-tick continuation on the surplus (queue-empty) fixture;
forged field on a V26 envelope stripped; corruption set (unknown/duplicate/
non-water/missing record, fractional/negative/over-capacity pending,
non-array, non-object entry, missing field, wrong game version) rejected
whole with a pre-existing core untouched (`assertCorruptRejected` pattern).

### Task 8: UI read-only — facility Inspector shows wastewater state

**Files:** `src/ui/Inspector.ts`, `tests/presentation-contract.test.ts`

On a water facility card, after the water lines: pending-queue line always
(pure read), and collected/treated/untreated-discharge flow lines only when
a pass row exists (else the existing pending-pass wording pattern). Power
cell unaffected; inspection mutates nothing (serialize deep-equal).

### Task 9: Performance budget (deterministic work counts)

**Files:** `tests/core-city-loop.test.ts`, `tests/kernel-performance-evidence.md`,
`docs/TESTING.md`

Mirror the 9.1 budget: direct `WastewaterSystem` runs of 10 and 100 passes
over a 100×100 fixture assert `componentIndexBuilds === 1` steady-state
(2 after one road extension), `passes === P`, closed-form delivered/totals,
and `snapshot()` adding zero builds. Record measured counts in the evidence
file; no wall-clock assertions.

### Task 10: Docs + final gate

**Files:** `README.md`, `docs/ARCHITECTURE.md`, `docs/SAVE_FORMAT.md`,
`docs/TESTING.md`, `docs/wiki/Current-Status-and-Roadmap.md`,
`docs/wiki/Glossary.md`

Update current-version mentions to V27/`0.27.0-wastewater` (historical V26
sections stay), add the V27 architecture/save sections in the 9.1 style
(owner, tick order after `water-supply`, invariant, checkpoint, D1–D8
decisions, untreated-discharge Phase-10 boundary), testing contracts and
glossary terms (`Wastewater`, `Save V27`). Then:

```bash
npm run format
npm run verify:fast
```

Re-confirm V27 unclaimed on `origin/main` immediately before finishing.

## Test list (consolidated)

| Kind | Where | Cases |
|---|---|---|
| Characterization + tuning | `tests/core-city-loop.test.ts` | Return-fraction floors; `WASTEWATER_RULES` shape (Task 2). |
| Unit | `tests/core-city-loop.test.ts` | Surplus/deficit/queue-drain, conservation, sequential allocation, orphan freeze, no-pass zero inflow, atomic restore, pure reads, cache counts (Task 3). |
| Live | `tests/core-city-loop.test.ts` | Freshest-water ordering, pending accumulates, `utilitySnapshot` untouched, legacy twin, twin-core determinism, getter nulls (Task 4). |
| Invariant | `tests/core-city-loop.test.ts` | Each corrupt shape throws; stepped core passes (Task 5). |
| Checkpoint | `tests/compound-mutation-rollback.test.ts` | Pending restored exactly; post-restore pass conserves (Task 6). |
| Save | `tests/save-v9.test.ts` | Round-trip, empty city, continuation, V26 migration (surplus byte-identical), stripped forged field, corruption set (Task 7). |
| UI read-only | `tests/presentation-contract.test.ts` | Pending/flow lines on water facility; power unaffected; no mutation (Task 8). |
| Performance | `tests/core-city-loop.test.ts` + evidence | Exact rebuild counts independent of pass count (Task 9). |

## Acceptance

9.2 is done when Tasks 1–10 have landed (one commit each), `npm run
verify:fast` is green, and the evidence shows (a) the legacy oracle and
`utilitySnapshot` byte-identical, (b) conservation-exact integer wastewater
from delivered water only — through the pass, invariant, checkpoint and
save, (c) V26 saves migrating with byte-identical surplus continuation, and
(d) player-visible wastewater state read-only in the Inspector. Deferred
exactly as recorded in D8.
