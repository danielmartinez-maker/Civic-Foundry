# Phase 5R Evidence Audit — Mobility & Transit (implemented slices)

Audit date: 2026-12-15. Branch: `docs/5r-evidence-audit` from HEAD `36de2a9f`.
Scope: evidence audit only; no `src/` or `tests/` files were changed. Throwaway probes were run
from outside the repo (`5r-probes/probeA–E.mjs` in the machine temp dir) against the live code;
their outputs are quoted below.
Slices audited: `74cf612c` (5R.3+5R.4+Save V12, merge `8f44fbf1`) and `7d1d09f7`
(5R.1+5R.2+5R.5 queue role, merge `4c506c4a`), plus the later transit road-demolition settle
(`acc92423`, `f154f072`) where it touches fleet release. Sources: roadmap
`docs/wiki/Current-Status-and-Roadmap.md:67-77`; master design
`docs/superpowers/specs/2026-08-24-civic-foundry-2.0-master-design.md:598-641` (5R.1–5R.5 +
acceptance); `docs/ARCHITECTURE.md:238-249`; `docs/SAVE_FORMAT.md:453-494`;
`docs/TESTING.md:371-396`. There is no 5R-specific spec or plan under `docs/superpowers/`;
scope lives in the two commit messages. Implementation: `TransitFleetSystem` folded into
`src/simulation/transit/TransitOperationsSystem.ts` (989 lines), segments/active modes in
`src/simulation/mobility/MobilityScheduler.ts:492-662`, live wiring in
`src/simulation/core/SimulationCoreBase.ts:340-341,885-932,1029-1053,1371-1462`, Save V12 in
`src/save/saveV9.ts:608-669` carried inside the current V24 envelope (`src/save/save.ts:62-69`).
**The phase is still in progress** (roadmap:77: taxi, trolleybus, tram/rail variants, ferries,
step-free attributes still to come). This verdict is therefore on the five implemented slices
(5R.4, 5R.3, 5R.1, 5R.2, 5R.5) and the gap list for completing the phase. Statuses:
PROVEN = code + meaningful behavioural test; PARTIAL = code present but test weak/absent,
boundary untested, or a reproduced defect narrows the claim; MISSING = no implementing code.

## Verdict: accept the implemented slices with listed follow-ups; phase not complete

The roadmap's five implemented-slice claims (roadmap:70-75) are live in `SimulationCore`
(the frozen V7 oracle keeps headway dispatch and binary choice:
`LegacySimulationCoreBase.ts:609-623`), all 63 focused transit tests pass, and
`npm run verify:fast` passes at HEAD (970/970, §4). Acceptance of these slices should be
conditional on the gate items in §4 — above all a missing 5R kernel invariant, save-restore
validation/hardening gaps that forged saves walk through (reproduced, §3), a fare double-charge
on failed runs (reproduced, §2), a disable-line fleet reset (reproduced, §3), and an unbudgeted
per-tick fleet cost dominated by numeric `localeCompare` sorting (measured, §3).

Doc/code disagreements found (details in §1/§5):

- "Taxi, trolleybus, tram and rail remain to be built" (`README.md:32`, roadmap:77) vs the
  existing bus/BRT/**tram**/**metro** modes (`src/data/transit.ts:22-25`, mode select
  `src/app/GameApp.ts:201`). What is missing is taxi, trolleybus, ferries, commuter/regional
  rail as distinct variants, and step-free attributes — tram and metro already run.
- `TESTING.md:384` "two runs of the same city are identical" overstates
  `transit-integration.test.ts:57-64`, which deep-equals two scheduler-scenario fleet snapshots.
- `TESTING.md:382` "does not create vehicles" vs `TransitFleetSystem.prepare` instantly
  creating free condition-100 units up to the fleet limit whenever storage allows
  (`TransitOperationsSystem.ts:500-520`; §3, F2).
- `ARCHITECTURE.md:249` income-mix rounding "cannot change a choice" vs the reproduced share
  sum 0.999906 for a thirds mix (§3). Weights still conserve (the scheduler re-normalises),
  but the rounding can flip a near-tie.
- `SAVE_FORMAT.md:488` validation list is stronger than the code in places (zoning/utility
  depot cells, unit mode, schedule-counter relations and id counters are all accepted when
  forged; §3).

## 1. Capability evidence

| Capability | Status | Implementing code | Test evidence |
|---|---|---|---|
| Bus depots/rail yards store owned units, maintain in bays (5R.4) | PROVEN | Definitions `src/data/transit.ts:53-56` (bus depot 12 storage/2 bays, bus+BRT+tram; rail yard 8/2, metro); placement `SimulationCoreBase.ts:885-920` (buildable, no road/zone/building/service/stop/depot/utility cell, cardinal road frontage, treasury debit); wear→awaiting→bay→120-tick maintenance→ready@100 `TransitOperationsSystem.ts:443-462,637-648` | Depot placement/frontage/occupancy/treasury exact (`transit-integration:104-119`); wear sends units to maintenance and back over 6,000 ticks (`:77-83`) |
| Contract operator finite, 1.5× cost, idle units rehome (5R.4) | PROVEN | `contractUnits:6`, `contractCostMultiplier:1.5` (`transit.ts:60-62`); procurement cap `unitsAt(contract)<capacity` and ready-unit rehome `TransitOperationsSystem.ts:493-520`; cost charged per vehicle-tick `costMultiplier` `:590-596` applied `:125-127` | 8 units requested from 6-unit contract ⇒ shortfall exactly 2, depot clears it, ready units leave contract (`transit-integration:40-55`); probe E3: dispatch tick charges 0.09 = 0.06×1.5 |
| Timetable slots: late departure, miss after one headway, lateness carries (5R.3) | PARTIAL | Slot queue `dispatchLine` `:532-583` (slot missed when `tick-slot>headwayTicks` `:540`); unit round-trip reuse is the carry mechanism | Two units cap active vehicles at 2, late>0 and missed>0, wider fleet dispatches more (`transit-integration:26-38`); single-unit twin runs deep-equal with late departures and mean lateness>0 (`:57-64`). PARTIAL: the exact `age==headway` boundary is untested, and see the disable-line reset defect (§3/F2) |
| Arrival lateness, on-time share, bunching, headway holding (5R.3) | PARTIAL | Stop hook `:598-625`: lateness = departure lateness + vehicle delay; bunched when gap<½ headway; hold ≤12 only when on-time (≤5 tol) | Holding unit test exact: gap 5<20 holds capped 12, late vehicle (delay 30) not held, bunched=2 (`transit-integration:85-93`). PARTIAL: origin servicing counts as an "arrival" and the final return-terminus arrival never reaches the hook (`TransitVehicleSystem.ts:121-135` returns completed before hooking), so `onTimeShare` is a definitional blend, asserted only as `<1` (`:63`) |
| Traveler segments: income bands at origin × car access × 6% reduced mobility (5R.2) | PARTIAL | Live split `SimulationCoreBase.ts:1029-1053` from `originIncomeMix` `:1371-1408` (canonical sort `:1379-1384`); rules `TRAVELER_RULES` `:97-103` (ownership 55/85/95%, money weights 8/4/2, reduced share 0.06) | Sum-to-1 and segment presence on a seed-3 core (`transit-integration:259-262`) and a $3-fare lower-vs-upper diff of exactly 18 ticks (`:263-267`). PARTIAL: that core has no housed mix, so the *origin* wiring and the exact 55/85/95 shares are not isolated by any test; probe C7: a thirds origin mix yields shares summing to 0.999906, and the reduced segment is always `carAvailable:true` at the middle money weight regardless of band |
| Each segment picks cheapest car/transit/walk/cycle; competitive transit removes cars (5R.1/5R.2) | PARTIAL | Ranking + per-mode summation `MobilityScheduler.ts:498-662`; generalized cost by segment `SimulationCoreBase.ts:1410-1462` (fare/fuel/parking × money weight; reduced: wait×1.5, access×2, transfer×2, crowding×1.5 at `MobilityScheduler.ts:562-565`); walk 18/cell ≤12 (≤4 reduced), cycle 9/cell+40 ≤40, no cycling reduced (`MobilityScheduler.ts:99-107,568-584`) | Scheduler-level: with-transit car weight falls below without-transit and transit>0 (`transit-integration:220-227`); short walks / middle cycles / reduced neither cycles nor walks far (`:229-240`); weight conserved and ≤1 car submission (`:211-218`). PARTIAL: 12/13, 40/41, 4/5 boundaries untested; fuel/parking money diffs untested (only fare); no live-city test walks or cycles; same-node and no-route edge defects reproduced (§3/F8) |
| Passenger queues conserve weight; full vehicle leaves riders (5R.5) | PROVEN (conservation) / PARTIAL (accessibility) | FIFO by (enqueuedTick,id), partial-board split `PassengerQueueSystem.ts:16-30`; left-behind reported per stop arrival `TransitVehicleSystem.ts:129-133` into schedule counter `TransitOperationsSystem.ts:611` | Unit FIFO/split/transfer/snapshot/invalidate (`transit-passengers.test.ts` 6/6); fleet-limited conservation equation to <1e-6 over 700 ticks (`transit-integration:66-75`); 150 riders on 60-seat buses left behind yet conserved (`:242-251`). PARTIAL: cohorts carry no accessibility attributes (step-free is future work, roadmap:77), and the counter is cumulative per arrival, so the same waiting riders can be counted again by the next vehicle — panel wording says "riders left behind" (`GameApp.ts:430`) |
| Missed transfers / delay propagation to connections (master 5R.3) | PARTIAL | Transfer cohorts re-enqueue on alighting (`TransitVehicleSystem.ts:124`, `PassengerQueueSystem.ts:35-38`) and simply wait for the next vehicle; no transfer deadline exists | Transfer enqueue unit-proven (`transit-passengers.test.ts:8`). No missed-transfer event, expiry, or test — the master bullet "may create bunching or missed transfers" is only half-built |
| Comfort / toll in traveler utility (master 5R.2 list) | PARTIAL | Comfort: flat cycle penalty 40 + crowding terms; toll: none (no toll input reaches generalized cost, `SimulationCoreBase.ts:1422-1461`) | No comfort/toll isolation test; disclosed here, not in roadmap |
| UI exposure (depot inspector, panel fleet/timetable, shortfall alert) | PARTIAL | Depot inspector `src/ui/Inspector.ts:171-189`; panel state `src/ui/TransitPanel.ts:44-91` (units/contract/shortfall/on-time/late/missed/bunched/left-behind/active share); live labels + alert `src/app/GameApp.ts:422,430,643` | `transit-presentation.test.ts` (5/5) asserts pre-5R inspector/panel fields only — no depot-inspector line, panel fleet field, or alert is asserted. The line inspector (`Inspector.ts:474-499`) shows no fleet/timetable fields at all |
| Master acceptance: weight conserved; delay deterministic; fleet/depot limit departures; transit removes cars; V7 lines migrate | PROVEN | As rows above | As rows above; migration (`transit-integration:164-177`: capacity 7 covers fleet limit 7, in-flight units bound, steps clean) |

Pre-5R transit retained and re-verified (not 5R claims): network/stops/lines
(`transit-network.test.ts` 6/6), journey planner incl. transfer penalty and cache
(`transit-routing.test.ts` 6/6), vehicle lifecycle/road load/congestion
(`transit-vehicles.test.ts` 8/8), queue unit behaviour (`transit-passengers.test.ts` 6/6),
decisions/fiscal-cursor restore (`transit-state.test.ts` 3/3), failed-run passenger recovery
(`stack0-transit-recovery.test.ts` 1/1), mode-choice unit rules (`transit-mode-choice.test.ts` 6/6).

## 2. Money integrity

### 2.1 Single treasury, float dollars, no double entry

Fares and operating costs settle through the municipal treasury only — there is no
paying account. Boarding credits `fareRevenue += boardedWeight × line.fare`
(`TransitOperationsSystem.ts:248-251`, event built at
`TransitVehicleSystem.ts:131`); each tick every active vehicle accrues
`COST_PER_TICK[mode] × (contract ? 1.5 : 1)` (`:57-62,125-127`). `MobilityScheduler` turns
the cumulative counters into per-tick deltas by cursor (`MobilityScheduler.ts:291-304`) and
`EconomySystem.settle` credits fares and debits `min(totalCost, balance)` in one lump with
utility+service costs (`src/simulation/economy/EconomySystem.ts:31-55`). No household balance
is debited for fares (no fare term exists in household finance), so fare revenue is minted to
the treasury and operating cost is destroyed; conservation is treasury arithmetic only.
Amounts are dollar **floats**, not integer cents: `0.06×1.5` per tick, fractional traveler
weights × fares (segments are fractional, probe C7), and a live balance that accumulates
binary-float noise (probe E1 accrued `3.6000000000000028`). Snapshot validation consequently
only checks `operatingCost` finite ≥0 (`:232-244`). This matches the pre-6R municipal treasury,
but it is weaker than the 6R/7R integer-cent ledgers and should not be described as conserved
in their sense.

### 2.2 Reproduced defects and clamps

- **Fare double-charge on run failure (probe A1, P1/F1).** A 10-weight cohort at $2 boards
  ($20), the run fails, the cohort is requeued (`TransitVehicleSystem.ts:163-181`, no refund
  event), re-boards and completes: `fareRevenue=40`, `boardings=20`, `completed=10`. One
  completed trip paid twice. (Per-boarding charges on planned transfers are consistent with
  `JourneyPlanner` fare sums, `JourneyPlanner.ts:96`; the failure re-charge is not.)
- **Unpaid transit cost is consumed and forgiven (probe E1).** With an empty treasury,
  `consumeFiscalDelta` returns 3.6, `settle` pays 0 / records unpaid 3.6, and the next
  `consumeFiscalDelta` returns 0 — the scheduler cursor advances unconditionally
  (`MobilityScheduler.ts:301-302`) regardless of `paid=min(cost,balance)`
  (`EconomySystem.ts:39-41`). System-wide for utility/service costs too; flagged as a
  fiscal-semantics decision (F12/Q5), not a transit-only bug.
- **`costRecovery` is uncapped (probe E2).** Fare 100 / cost 10 ⇒ `costRecovery=10`, rendered
  as 1000% in panel/inspector; cost 0 with fare>0 is special-cased to 1 (`:178-183`).
- Contract multiplier fallback: a vehicle with no fleet run is charged 1.5×
  (`costMultiplier` `:593`). Unreachable in the live core (dispatch only via
  `dispatchLine`, which always binds a run; `assertBoundTo` blocks saves otherwise) — noted
  only because tests dispatch directly (`transit-presentation.test.ts:82,139`).
- No purchase price, depot upkeep, or driver cost exists beyond depot construction
  (12,000/40,000) and per-tick running cost; units themselves are free (see F2/Q1).

## 3. Determinism, save integrity, checkpoint, performance

### 3.1 Determinism

No `Math.random`, wall-clock, or RNG-stream use exists in `transit/` or `mobility/`
(grep-verified); trip generation is seeded (`LegacySimulationCoreBase.ts:286`) and its RNG
state is checkpointed (`AuthoritativeTransactionCheckpoint.ts:33,117`). Ordering is
sorted-ID based throughout (lines `:81`, vehicles, queues by (tick,id), planner tie-breaks by
edge id `JourneyPlanner.ts:39,47,62`, income mix canonical sort). Twin-run and
save→load→continue deep-equality are tested (`transit-integration:57-64,121-129,131-162`).
Residual risks, all P3: most sorts use default-locale `localeCompare` (environment/ICU
dependent) while `sortedUnits` pins `"en"` with numeric collation — the two orders genuinely
differ (probe B6: numeric `1,2,10,11` vs plain `1,10,11,2`, so snapshot order ≠ dispatch
order); income-mix rounding (probe C7) contradicts the ARCHITECTURE:249 claim; bunching
history is keyed by stop *index*, so editing a line's stops reinterprets stale arrivals.

### 3.2 Save V12 validation and atomic hydration — reproduced gaps (P1/F3–F4)

What works: `TransitFleetSystem.restore` is validate-then-commit over freshly built maps
(`:785-923`), checks depot references, condition∈[0,100], unit↔run bijection internally and,
via `assertBoundTo` after mobility restore (`saveV9.ts:667`), run↔vehicle bijection both
ways; depot cells are checked against road/building/service/stop/buildable (`saveV9.ts:657-666`);
exact round-trip + identical continuation and V11 migration are tested
(`transit-integration:121-129,164-177`), and a native V12 envelope loads through the current
chain (`tests/economy-integration.test.ts:119`). GameApp load is atomic at user level
(assignment only on success, `src/app/GameApp.ts:677`). Repo corruption tests cover only two
forgeries (`transit-integration:179-187`: unknown depot, emptied vehicle list).

What probes showed accepted (all through current-envelope `hydrateCore` unless noted):

| Forgery | Result |
|---|---|
| Two depots on one cell (probe C1) | ACCEPTED |
| Depot moved onto a zoned cell / a utility facility cell (C2/C3) — both rejected by `placeTransitDepot` | ACCEPTED |
| Schedule `onTimeArrivals=999 > arrivals=1`; fractional counters (C5, probe B) | ACCEPTED; `lineView.onTimeShare=5` |
| `nextUnitId=1` with `transit-unit:1..2` live (C4/C2) | ACCEPTED; after raising the fleet limit, procurement overwrites the two in-service units — runs for `transit-vehicle:1/:2` end bound to ready/mismatched units while both vehicles keep running. Same family: `nextDepotId` (`addDepot` `Map.set`, `:409-414`) and `TransitVehicleSystem.nextVehicleId` (probe D1: second dispatch overwrites the first vehicle) |
| Unit `mode='hovercraft'`; unit/run `lineId` naming no line or disagreeing with each other; duplicate `lastArrivals` keys; fractional `slotTick` (probe B, unit-level `TransitFleetSystem.restore`) | ACCEPTED |
| Ready unit at condition 10 (probe B) | ACCEPTED and livelocked: below `minDispatchCondition` 25 it can never dispatch, and `prepare` never routes a ready <60 unit to a bay, so every slot misses forever |
| `TransitOperationsSystem.restoreState` with `fleetLimit=-3`, `nextDispatchTick=NaN`, `missedRuns='x'` (probe B4) | ACCEPTED (only `lineId`/`operatingCost` are validated, `:234-243`) |

Atomicity below the hydrate level is not validate-then-commit: `PassengerQueueSystem.restore`
clears first (`PassengerQueueSystem.ts:45-49`), `TransitVehicleSystem.restoreState` clears
first (`:47-56`), and `MobilityScheduler.restoreState` commits decisions/cursors/passengers/
vehicles before operations can throw (`MobilityScheduler.ts:340-359`). Probes B2/B3/B5 show
each leaving partial state after a throw (original cohorts/vehicles lost, forged fields
committed). The grouped hydrate discards its candidate core, so players cannot lose a live
city this way; the checkpoint rollback path uses the same functions on trusted snapshots.
Severity is therefore save-integrity hardening (F3/F4), not live-city loss today.

### 3.3 The disable-line fleet reset (probe A3, P1/F2)

`prepare` deletes every non-in-service unit of a disabled (or mode-changed/depot-less) line
(`:464-472`). Reproduced: worn units (condition 30, one in service) → disable line 3 ticks →
**0 units**; re-enable → fresh `transit-unit:3/:4` at condition 100. Toggling a line off/on
thus erases wear and maintenance progress for free — the same free-recreation mechanism that
makes `TESTING.md:382` misleading. In-service vehicles still fail and requeue passengers
correctly; it is the unit identity/condition that is destroyed.

### 3.4 Checkpoint coverage (PARTIAL, probe C6)

Capture includes `transitFleet` (`AuthoritativeTransactionCheckpoint.ts:75`, restore `:144`)
after `mobility` (`:62,143`). Probe C6 (live core+depot, 120 ticks, capture, step 120,
restore) reproduces exact fleet and mobility snapshots. No repo test exercises this with a
transit fixture: `compound-mutation-rollback.test.ts:97-114` deep-equals the whole save after
a forced failure, but its core has no line or depot. F9 adds that fixture.

### 3.5 Performance (measured, no budget — P1/F6)

`tests/kernel-performance-evidence.md` has 3R/4R/7R budget sections and no 5R section.
`prepare()` runs **every tick** in the live core (`TransitOperationsSystem.ts:82-87`) and
re-sorts all units once per line plus three more times, each comparison calling
`localeCompare(id, id, "en", {numeric:true})` (`:938-942`) — a fresh collator per comparison.
Throwaway-probe timings on this machine (informational, not asserted):

| Shape | prepare()/call | Notes |
|---|---|---|
| 10 lines × 2 units (default fleet, 20 units) | 1.189 ms | every tick |
| 20 lines × 4 units (80) | 8.020 ms | 23 sorts of 80 per call |
| 10 lines × 12 units (120, depot-max) | 7.392 ms | 13 sorts of 120 |
| 40 lines × 12 units (480) | 123.898 ms | tick-freezing scale |
| Blocked `dispatchLine`, 120 units | 3.183 ms/call | re-sorts to find no ready unit, every tick (`:546-551`) |
| `lineView`, 120 units | 0.990 ms/call | panel per line + GameApp shortfall loop (`TransitPanel.ts:47`, `GameApp.ts:422`) |
| Sort 120 ids: numeric localeCompare vs plain `<` | 1.303 ms vs 0.026 ms | ~50× |

The queue-snapshot clone in `capacityPressureTicks` measured cheap (0.018 ms/call at 200
cohorts) and is not a finding; the multimodal rebuild's 16 pathfinds per segment on
revision/epoch change (`MobilityScheduler.ts:840-866`) was not separately timed.

## 4. Gate checklist (roadmap:159-161)

| Gate item | Status | Evidence |
|---|---|---|
| Design | PARTIAL | Master 5R.1–5R.5 + acceptance (master:602-641); no 5R-specific spec/plan under `docs/superpowers/` — slice shape lives in commits `74cf612c`, `7d1d09f7` |
| Implementation plan | MISSING | No 5R plan file; scope in commit messages and roadmap:67-77 |
| Tests | PASS | Focused: transit-integration 22, mode-choice 6, network 6, passengers 6, presentation 5, routing 6, state 3, vehicles 8, stack0-recovery 1 = **63/63**; save-v9 37/37, compound-rollback 5/5. Full suite in `verify:fast`: **970/970** |
| Typecheck / lint | PASS | `verify:fast` chain exit 0; lint 0 errors, 24 warnings (repo-wide, pre-existing) |
| Build | NOT VERIFIED HERE | Python not installed on this machine (`python` → Store stub, `py` unrecognized), so `npm run verify` (atlas build step) and Python smokes cannot run here. No build claim is made |
| Invariants | MISSING | No 5R kernel invariant is registered (contrast `civic-institutions-consistent` `SimulationCoreBase.ts:442-465`, `real-estate-units-and-ledger` `SimulationCore.ts:146-150`). Restore-time validators carry the load, with the gaps in §3.2 |
| Save/load/replay | PASS | Exact V24 round-trip of the V12 layer + identical 120-tick continuation (`transit-integration:121-129`); road-demolition settle continuation (`:131-162`); V11→contract migration (`:164-177`); native-V12 load via `tests/economy-integration.test.ts:119` |
| Corruption | PARTIAL | Two forged cases in `transit-integration:179-187`; fleet restore checks many unit/run/depot relations. Probes B/C/D1/C2 show accepted forgeries and counter collisions (§3.2) |
| Migration fixtures | PARTIAL | V11 and native-V12 saves constructed in-test (`transit-integration:166`, `economy-integration:119`); no standalone transit fixture file (`tests/fixtures/` has no transit entry) |
| Transaction checkpoint | PARTIAL | Fleet+mobility captured/restored (`AuthoritativeTransactionCheckpoint.ts:62,75,143-144`); probe C6 exact. No repo test forces a mid-tick failure with a live fleet (§3.4) |
| Performance budget | PARTIAL | No 5R budget/threshold in `tests/kernel-performance-evidence.md` (3R/4R/7R sections only); measured per-tick costs in §3.5, dominated by collator sorting |
| Smoke tests | PARTIAL | `tests/smoke/phase5_smoke.py` configures a BRT line incl. fleet limit and asserts boardings/ridership (`:127-169`) but places no depot and asserts no 5R fleet/on-time/active-mode surface. Not runnable here (no Python/Chromium) |
| Documentation | PARTIAL | Roadmap:67-77, `ARCHITECTURE.md:238-249`, `SAVE_FORMAT.md:453-494`, `TESTING.md:371-396`, `README.md:32`, Glossary 5R entries present; wordings to fix listed under Verdict/F12 |
| Verification evidence | PASS | `npm run verify:fast` at HEAD `36de2a9f` (before this audit file): exit 0 — ledgers/guards, format:check, lint, policy, architecture, both typechecks, 970/970 tests, assets policy |

## 5. Prioritised follow-ups (one worker each)

- F1 (P1, money): Charge each boarding leg once. Record the fare actually charged on the
  cohort at boarding (split cohorts keep their proportional share) and refund exactly that
  amount when a run fails before requeue, or mark legs paid so re-boarding is free; decide
  transfer semantics explicitly (per-leg charging matches `JourneyPlanner` fare sums and
  presumably stays). Files: `TransitVehicleSystem.ts:121-181` (serviceStop/fail),
  `PassengerQueueSystem.ts:18-30` (split clones), `TransitOperationsSystem.ts:245-257`
  (apply/refund event). Save compatibility: cohorts in existing saves lack the new field —
  restore must default it (pre-load boardings then keep today's behaviour; say so in
  `SAVE_FORMAT.md`). Test: probe A1 scenario in `tests/transit-integration.test.ts` — one
  10-weight $2 trip, fail once, complete: `fareRevenue==20`, `boardings==10`.
- F2 (P1, fleet lifecycle): Stop deleting units of disabled lines. In `prepare`
  (`TransitOperationsSystem.ts:464-472`) treat `!line.enabled` as pause (skip orphan
  deletion and procurement/retirement for that line; keep `clearPending` behaviour in
  `step`), deleting only for missing line, mode change, or missing depot. Test: probe A3 —
  worn units (ids, condition, maintenance state) survive disable→enable unchanged; vehicles
  on the disabled line still fail/requeue as today (`transit-mode-choice`/`stack0` mobility
  of passengers unaffected).
- F3 (P1, save validation — fleet): In `TransitFleetSystem.restore` (`:785-923`) reject:
  non-`TransitMode` unit modes, `run.lineId ≠ unit.lineId`, fractional schedule counters or
  `onTimeArrivals>arrivals`/`missedSlots>scheduledRuns`, duplicate `lastArrivals` keys,
  duplicate depot cells, and `nextDepotId`/`nextUnitId` not strictly greater than every
  existing numeric suffix. In `hydrateCoreV12` (`saveV9.ts:657-666`) also reject depot cells
  that are zoned, hold a utility facility, or hold another depot (mirror
  `placeTransitDepot`). Tests: forged cases from probes B/C1–C5/C2 beside
  `transit-integration:179-187`, each throwing with the live core unchanged; after F2,
  prefer also routing ready units with condition<60 to `awaiting_bay` in `prepare` so a
  restored ready@10 cannot livelock (probe B).
- F4 (P1, save validation — atomic restores): Make `PassengerQueueSystem.restore`,
  `TransitVehicleSystem.restoreState`, `TransitOperationsSystem.restoreState` and
  `MobilityScheduler.restoreState` validate-then-commit (build candidate state first; check
  every operations numeric field finite ≥0 with integer counts/ticks at `:232-244`; reject
  duplicate queue keys, cohort/queue key mismatches, and `nextSplitId`/`nextVehicleId` not
  greater than existing split/vehicle ids). Tests: probes B2–B5/D1 as unit tests asserting
  the pre-restore snapshot is intact after each throw.
- F5 (P1, invariant): Register `transit-fleet-consistent` beside
  `SimulationCoreBase.ts:442` with a pure validator (fleet snapshot + vehicles + lines):
  unit↔run↔vehicle bijection, unique unit/depot ids and depot cells, depot storage/bay
  bounds per definition, schedule counter relations (onTime≤arrivals, missed≤scheduled),
  unit condition∈[0,100] with ready≥dispatch minimum or awaiting semantics per F2/F3.
  Cadence every 10 ticks. Tests: live depot+line core steps clean; validator rejects each
  forged relation from §3.2.
- F6 (P1, performance): Replace per-comparison collators with a locale-free numeric-suffix
  comparator (prefix compare, then integer suffix, then plain string compare), compute the
  sorted unit list **once** per `prepare` and pass it to the per-line loops, avoid re-sorting
  in `dispatchLine`/`lineView` (filter the canonical list), and record the §3.5 baseline plus
  an asserted bound in a new 5R section of `tests/kernel-performance-evidence.md` (3R/4R/7R
  pattern). Done when probes D2 shapes drop by an order of magnitude and the 63 focused
  tests still pass byte-identically (sort order is behaviour).
- F7 (P2, exact-number + origin-wiring tests): In `transit-integration.test.ts` add: slot
  age==headway departs, headway+1 misses; walk 12 vs 13 cells, cycle 40 vs 41, reduced walk
  4 vs 5; two origins with fabricated housing mixes (lower-only vs upper-only) produce the
  exact 55/85/95 ownership shares and money-weight splits (isolates
  `originIncomeMix` :1371-1408, which today's test never exercises with real allocations);
  car generalized cost lower-vs-upper diffs for fuel and parking exactly; each reduced
  factor (wait/access/transfer/crowding) isolated; a left-behind cohort boards a named later
  vehicle and completes (`completed==generated` at drain).
- F8 (P2, active-mode edges): Route same-node trips through segment ranking when segments
  are present (probe A4: a car-free segment is currently recorded as mode `car`, inflating
  car share, `MobilityScheduler.ts:382-391`). Guard `tripCells` (`:664-688`) so walk/cycle
  eligibility uses route cells when a route exists and does not invent walk eligibility from
  Manhattan distance when the endpoints are graph nodes with no car route (probe A5);
  document the chosen rule in `SAVE_FORMAT.md`. Tests: A4/A5 scenarios in
  `transit-integration.test.ts`.
- F9 (P2, checkpoint + presentation tests): (a) In `compound-mutation-rollback.test.ts` add a
  transit fixture (line+depot, fleet mutated in the failing tick, wrapper asserts the fleet
  changed at failure) proving rollback of `transitFleet`+`mobility` by deep-equal — probe
  C6 shows the mechanism works, the repo test does not. (b) In
  `transit-presentation.test.ts` assert depot-inspector lines (storage/bays/condition),
  `collectTransitPanelState` 5R fields (units/contract/shortfall/onTime/leftBehind/
  activeModeShare), and fix `snapshotLine().activeVehicles` (hard-coded 0 at
  `TransitOperationsSystem.ts:177`, probe A2) by removing it from the base snapshot type so
  only `snapshotLineWithVehicles` reports it.
- F10 (P2, depot lifecycle — after Q1/Q2): Implement the product decision: depot removal
  (bulldoze path, unit disposition, refund) and/or unit purchase price + procurement delay
  in `prepare`. Whichever is decided, encode it in `transit-integration.test.ts`
  (placement/removal treasury and unit-count assertions) and bump the save version only if
  persisted shape changes.
- F11 (P2, build/smoke): On a Python+Chromium host run `npm run verify` and
  `tests/smoke/phase5_smoke.py`; extend the smoke to place a bus depot via its tool, step
  until a unit rehomes off contract, and assert the panel summary shows fleet/on-time/active
  text (`GameApp.ts:430`). Cannot run here: Python absent (§4).
- F12 (P3, semantics + docs): Decide and then fix-or-document: `costRecovery` cap/label
  (>100% today), `onTimeShare` counting definition (origin counts, final terminus doesn't),
  `leftBehindWeight` cumulative-vs-distinct wording, bunching keyed by stopId instead of
  stopIndex (needs care: keys persist in V12 snapshots), unpaid-cost carry-forward vs
  forgiveness (probe E1; system-wide, Q5). Fix wordings: README/roadmap tram+rail claim,
  `TESTING.md:382,384`, `ARCHITECTURE.md:249` rounding claim, `SAVE_FORMAT.md:488`
  validation list (after F3). No behaviour change beyond labels unless Q5/Q8 decide else.

## 6. Open product-owner questions

- Q1. Are vehicle units intentionally free and instant (only the depot building costs
  money), or should units have a purchase price and/or delivery delay per mode? This decides
  F10 and whether F2's "recreation" is a bug or a feature with a price tag.
- Q2. Should depots be bulldozable? Today there is no removal path at all (the depot cell
  returns "nothing to bulldoze" and its frontage road is protected). If removable: refund?
  Do stored units transfer to the contract operator, vanish, or block demolition while
  in maintenance/in service?
- Q3. Fare semantics: is per-boarding charging (including each transfer leg) intended, as
  F1 assumes? Should a failed run refund, or should the passenger's already-paid leg simply
  not charge again on re-boarding?
- Q4. Should a disabled line keep its owned units parked (F2's assumption), or should units
  return to a shared depot pool assignable to other lines? The current model binds units to
  one line for life; a pool is a bigger redesign touching procurement and dispatch.
- Q5. When the treasury cannot pay operating costs, is silent forgiveness (current,
  system-wide) intended, or should unpaid transit/utility/service costs carry forward as
  payable debt? F1's fare minting also has no household debit — is the treasury-as-counterparty
  model deliberate for transit?
- Q6. Should the 6% reduced-mobility segment inherit each band's car ownership and money
  weight (carved within bands), instead of always having a car at the middle weight?
- Q7. Are walk/cycle trips meant to be instantaneous accounting (today: recorded at decision
  tick, never arrive), or should active trips occupy time and complete like transit cohorts?
- Q8. Metric definitions: should `costRecovery` be capped at 100% in displays, should
  `onTimeShare` exclude origin servicing and include the final terminus, and is
  `leftBehindWeight` meant as cumulative events or distinct riders?
- Q9. Contract allocation: the 6-unit contract is global and first-lines-by-sorted-id win
  (`prepare` line order). Intended, or should scarce contract units be shared/fair?
- Q10. Remaining-mode scope: does the existing tram/metro implementation satisfy the master
  list's tram/metro entries, with only variants (stop spacing, low-floor/step-free) to come?
  Is step-free a prerequisite slice for accessibility acceptance, ahead of new modes?

## 7. Recommended ordering of the remaining 5R slices

1. **Step-free station attributes** — stops gain step-free flags; cohorts must carry their
   segment/accessibility into the queue (today cohorts are anonymous weight,
   `PassengerQueueSystem.ts:2`), so this retrofit is cheapest before more modes multiply
   the cohort producers. It also gives the reduced-mobility segment real eligibility
   semantics instead of weight-only penalties.
2. **Trolleybus** — smallest delta: one more `TransitMode` reusing surface running and
   bus-depot storage (`transit.ts:54` modes list), proving the mode-expansion path (data,
   vehicle movement tweak, renderer, panel) before bigger investments.
3. **Commuter/regional rail variants** — metro-family extensions (dedicated movement
   exists, `TransitVehicleSystem.ts:142`): rail-yard storage, longer headways/stop spacing,
   then regional scope when Phase 15 needs it. Reuses fleet/timetable machinery unchanged.
4. **Taxi / ride-hail** — the first non-timetable mode: needs a dispatch model (ranks or
   depot-based roaming units), per-trip pricing, and a traveler-utility option. Decide
   whether it reuses `TransitFleetSystem` units or stays a lighter pool; do it after the
   mode-addition path is proven by trolleybus.
5. **Ferries** — last: depends on water geography/terminals that the world layer does not
   yet model for transport, and on the stop/step-free and depot patterns being settled.

## Resolution addendum (2026-12-15, branch `fix/5r-audit-followups`)

| Finding | Outcome | Commits |
|---|---|---|
| F1 (P1, fare double-charge) | Resolved: the fare actually charged is recorded on the cohort at boarding (`paidFare`, proportional for splits, cleared while waiting) and refunded in the fare statistics with its boardings weight when the run fails. Treasury-side, a fare already credited is netted against future fare revenue through the persisted fiscal cursor rather than debited back at failure (review fix; the completed trip is never credited twice). Pre-existing cohorts without the field keep the previous no-refund behaviour; the field is optional, so no save version changed | `dfe145d2`; test `8386485d`; treasury review fix follows the test commit |
| F3 (P1, fleet save validation) | Resolved: fleet restore rejects non-mode units, run/line mismatches, fractional or inconsistent schedule counters, duplicate depot cells/arrival keys, ready units below dispatch condition and id-counter reuse; V12 hydration mirrors depot placement against zoning/utility cells and checks line references before committing. Genuine busy-city saves still round-trip | `804897df`; tests `8386485d` |
| F4 (P1, atomic restores) | Resolved: queue, vehicle and operations restores are validate-then-commit (duplicate keys/cohorts, cohort/queue and cohort/vehicle mismatches, split/vehicle counter reuse rejected); `MobilityScheduler.restoreState` rolls all subsystems back on any rejection | `804897df`; tests `8386485d` |
| F6 (P1, prepare cost) | Resolved: `sortedUnits` uses a locale-free code-unit/numeric-suffix comparator with the identical order for genuine `transit-unit:<n>` ids (retirement test plus a 1..1000 order probe); measured prepare at 480 units drops from ~99 ms to ~4 ms per call on the audit machine class, with a 1000 ms/20-call budget test | `ef8e0953`; tests `8386485d` |

| F5 (P1, invariant) | Resolved on `feature/5r-invariant-and-rollback`: `transit-consistent` registered live-only every 10 ticks in `SimulationCoreBase`; pure `validateTransitConsistency` checks line/stop/depot references for units, runs, cohorts and vehicles, the unit-run-vehicle bijection, depot storage/bay and contract-capacity bounds, schedule-counter relations, cohort uniqueness, per-line passenger accounting (boarded covers completed+onboard; surplus boarded weight is transfer alightings, not separable per line from snapshots), a never-negative fare ledger matching boardings×fare since the line's in-memory fare baseline (fare changes re-baseline rather than reprice; baselines are not persisted and re-establish after restore, so no save version changed), and `nextUnitId`/`nextDepotId`/`nextVehicleId` ahead of live ids. Tests: genuine busy city passes, 16 forged relations throw, long soak across fare change + reload never trips | tests `fa955732`; implementation `b3512180` (+ format `582647ec`) |
| F9 (P2, checkpoint + presentation) | Resolved on the same branch: (a) `compound-mutation-rollback` gains a live-fleet fixture (depot, moving vehicle with riders, in-service unit, non-empty queues, accrued fares) proving mid-tick rollback of fleet/queues/vehicles/operations/mobility/fares byte-identically, with the wrapper asserting the fleet changed at failure; (b) `transit-presentation` asserts depot-inspector lines and every panel 5R field against authoritative state, and `snapshotLine` no longer hard-codes `activeVehicles: 0` (removed from the base snapshot type; only `snapshotLineWithVehicles` reports it) | (a) `8879f6e1`; (b) `d00d9fe7` |
| F7 (P2, exact numbers — partial) | Partially resolved on the same branch: slot age==headway departs / +1 misses, reduced-walk 4-vs-5 and cycle 40-vs-41 boundaries, and exact origin-income shares (55%/95% after the 6% carve-out, fabricated lower-only/upper-only origins) are now tested. Still open as written: fuel/parking generalized-cost diffs, per-factor reduced-mobility isolation, and the left-behind-cohort completion trace | `8896febd` |

F2 (disable-line fleet reset) was deliberately not touched here — its enable/disable
logic is owned by a parallel worker. All other findings (F5, F7–F12) remain open as
written; F5 and F9 have since been resolved as recorded in the table above.

Update (later, branch `fix/transit-disable-keeps-fleet`, PR #230 + review follow-up):
F2 resolved. `prepare` no longer treats `!line.enabled` as orphaning, and the pause
is a real freeze: a disabled line's `ready`/`awaiting_bay` units keep identity and
condition, take no maintenance bay and start no maintenance, and nothing is
procured for the line; a unit already in maintenance finishes (ready at condition
100); a unit in service fails its run and returns to the parked fleet. Two
retirement paths still apply to disabled lines: lowering the fleet limit (including
to 0) retires surplus idle units newest-first, and an enabled line short of depot
storage evicts the oldest idle disabled-line unit in a mode-compatible depot — in
`compareTransitIds` order — before falling back to a premium contract unit, so
parked units never starve live service of bays or storage. Deletion remains only
for a missing line, a mode change, or a missing depot. Saves taken while disabled
carry and restore the parked units under the existing V12 envelope, so no save
version changed. Tests in `tests/transit-integration.test.ts` use reachable states
only (worn `awaiting_bay`, in-maintenance, `removeStop` auto-disable, save/load
with a bound in-service unit). Status in §3.3/§5 above is superseded by this note.

Update (same day): this branch merged `origin/main` (PR #216/#218) and then
`origin/fix/transit-enable-save-divergence` (PR #220 pending). That branch removes the
hidden `wasEnabled` ledger flag and re-anchors dispatch synchronously at the toggle
call (`TransitNetworkSystem.onEnabledChange` → `applyEnabledTransition`); the
`restoreState` conflict was resolved by keeping this branch's validate-then-commit
candidate map over the unified `PersistedLineState`. Note that fix addresses the
toggle/save ledger divergence, not audit F2 itself: `prepare` still deletes
non-in-service units of disabled lines, so F2 remains open as written above.
`npm run verify:fast` on the merged branch: 999 passed, 0 failed, 1 skipped.

Update (same day, branch `feature/5r-invariant-and-rollback` from
`origin/fix/5r-audit-followups`): F5, F9, and the boundary/origin-mix parts of F7
are resolved as recorded above. F7's remaining items (fuel/parking diffs,
per-factor reduced-mobility isolation, left-behind completion trace) and F2,
F8, F10–F12 remain open. One pre-existing defect surfaced while designing F5
was fixed on this branch (`86084261` test, then the one-line fix): deleting the
stop a vehicle dwells unserviced at silently deleted the vehicle, losing its
onboard riders and leaking the fleet run; `serviceStop` now fails such a run
(requeue at the remaining terminus, fare/boardings refunded, fleet unit
released) exactly like a missing-line failure. Still open for a follow-up
settle slice: deleting a stop outright while cohorts queue for it or ride
toward it leaves dangling stop references (the requeued cohort's alighting
stop), which `transit-consistent` now fails loudly on — the
road-demolition-style synchronous settle for stop removal does not exist yet,
and neither does queue invalidation on stop deletion in the live core.

Update (later, branch `fix/transit-stop-removal-settle`): that follow-up is
resolved. `TransitNetworkSystem.removeStop` now fires `onStopRemoved`
synchronously after updating every line (the enabled-change listeners fire
first, during the update; restore never fires it), and the core's listener
runs `TransitOperationsSystem.settleAfterStopRemoval` in the same call, in
the road-change-settle shape: `TransitVehicleSystem.settleAfterStopRemoval`
re-targets onboard cohorts (a vanished alighting stop becomes the next
remaining stop in the direction of travel; a vanished boarding stop becomes
the stop that took its place; transfer legs re-target to the nearest
remaining stop on their line or truncate), re-bases `stopIndex` on the
post-deletion list (a vehicle moving toward the removed stop settles
dwelling at the following stop), and fails vehicles dwelling at the removed
stop and every vehicle on a line dropping below two stops (which
auto-disables through the existing enabled path) through the existing
requeue/refund path — riders whose re-targeted alighting stop is the
recovery stop alight there instead of requeueing onto a degenerate same-stop
leg. `PassengerQueueSystem.settleAfterStopRemoval` drops cohorts queued at
the removed stop as stranded (no fare charged yet, so no refund) and
re-targets or strands cohorts queued elsewhere by the same nearest-stop
rule; all stranded weight (waiting and dropped onboard) is accounted in the
fleet schedule's existing `leftBehindWeight` counter, and the affected
lines' index-keyed arrival history is dropped. Only existing persisted
shapes are mutated, so no save version changed (V26 stands; V27 remains
reserved for Phase 9.2 wastewater), and the transaction checkpoint already
captures the network, queues, vehicles, operations and fleet, so a settle
that throws rolls back byte-identically. Tests in
`tests/transit-integration.test.ts` (queued + onboard cohorts through a
removal with 40 invariant-active ticks and exact conservation, dwelling-
vehicle failure, below-two-stops auto-disable, transfer-leg re-target and
truncation inputs, moving-toward and departed-origin vehicles, save/load
right after removal with twin-core continuation equality, checkpoint
rollback of a failing removal) and `tests/transit-passengers.test.ts`
(queue settle contract) pass with the invariant live. Standalone systems
with no listener wired keep the previous next-tick behaviour (the PR #228
dwelling-terminus failure still applies there); the settle is a live-core
wiring of the same owning systems, exactly like the enabled-change
re-anchor.

Update (PR #234 review, same branch): the review found no HIGH defects and
four follow-ups, all fixed test-first. (1) Reverse moving vehicles: the
destination-dropped branch was unreachable in reverse (the destination
index-1 always took the origin-shift branch, leaving the vehicle travelling
on the deleted segment's edges); the vehicle settle is now destination-first
and stop-id based — a moving vehicle keeps travelling only when origin and
destination remain adjacent in the same direction, otherwise it settles
dwelling at its destination (or the following survivor), with reverse
before/after-index guards tested live. (2) Partition completion: any rider
whose alighting stop is the recovery stop now alights there on failure,
not only re-targeted riders, so no same-stop degenerate leg requeues and
re-pays. (3) Onboard cohorts dropped for want of a re-target stop are now
refunded through a `fare_refunded` event (shared refund accounting with
`run_failed`, never counted as an extra failed run), tested on a zero-stop
line where boardings and fare revenue return to zero. (4) The settle is
atomic across vehicles, queues, operations (including fare baselines) and
fleet: snapshots are captured first and restored on a throw from either
phase, tested with injected failures in each phase. Two scope items from
the same review are also closed: the player's remove-stop command reaches
`setLineStops`, not `removeStop`, so `setLineStops` rewrites (shrink,
grow, reorder — the only other production path that changes a stop list;
road demolition cannot strand a stop's sole frontage and never deletes
stops, building demolition never touches stops, and there is no
line-deletion API) now fire `onLineStopsChange` into the same settle,
with vehicles re-based by stop id and riders re-targeted by id position;
and every cohort queued on a line dropping below two stops strands
accounted, referenced or not. Save format remains V26 throughout.
