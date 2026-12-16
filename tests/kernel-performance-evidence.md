# Phase 0A Performance Investigation Evidence

This file records diagnostic evidence for the Phase 0A performance acceptance gate. It is not a gameplay contract.

## Initial hosted-CI comparison

The existing `tests/phase6-headless.test.ts` 5,000-tick economy diagnostic was used because it predates kernel integration.

Pre-kernel samples (ms): 1903.3, 1929.4, 2594.6, 2824.1. Median: 2262.0 ms.

Post-kernel samples (ms): 2358.4, 2538.6, 2625.5, 2981.8. Median: 2582.05 ms.

Observed median delta: +14.1%. Because `npm test` runs test files concurrently on GitHub-hosted runners, this triggered investigation rather than immediate acceptance or optimization.

## Kernel hot-path profile

A 100,000-iteration isolated diagnostic on Node 22 reported:

- raw clock: 0.35 ms
- empty kernel: 67.06 ms
- one every-tick no-op system: 112.29 ms
- empty command drain: 10.15 ms
- scheduler `dueSystems`: 68.34 ms
- invariant runner: 23.62 ms

The measured whole one-system kernel cost extrapolates to roughly 5.61 ms over 5,000 ticks, far below the ~320 ms initial median gap. This evidence indicates the initial full-suite timing comparison is dominated by hosted-runner/test-concurrency variance rather than Phase 0A orchestration work.

## Controlled isolated pre/post benchmark

To eliminate cross-file Node test contention, temporary verification branches were created from the exact pre-integration and post-integration commits. On each branch, the existing `tests/phase6-headless.test.ts` file was executed alone five times under Node 22 on GitHub-hosted Ubuntu runners. The product runtime and benchmark body were unchanged.

Pre-kernel isolated `economy5000_ms` samples:

- 1475.7
- 1392.7
- 1369.2
- 1405.7
- 1336.2

Median: **1392.7 ms**.

Post-kernel isolated `economy5000_ms` samples:

- 1507.9
- 1433.4
- 1417.1
- 1361.4
- 1388.8

Median: **1417.1 ms**.

Controlled median delta: **+1.75%**.

The Phase 0A warning threshold is 5%. The controlled result is therefore inside the accepted envelope. No kernel optimization or semantic change is justified by the earlier noisy full-suite samples.

Temporary control PRs #17 and #18 existed only to expose these isolated CI runs through the repository's normal Actions interface and must not be merged.

## Phase 3R — Transportation Engine 2.0 performance budget

Recorded 2026-12-15. Scenario: the 10,000-road-cell test in `tests/transport2-scale-determinism.test.ts` — a 100×100 flat buildable grid fully paved with `local` roads (road revision 31), projected by `LegacyRoadNetworkAdapter`, rebuilt directly as a V7 `TransportationGraph`, projected again through the authority/compatibility path (`projectAuthorityIfNeeded` + `LegacyTransportationGraphAdapter`), and routed via lane groups + routing topology + `MovementAwarePathfindingSystem`.

Per the 3R-A plan (Task 9, Step 6), there are deliberately **no wall-clock assertions**: timings below are an informational local baseline only. The gate is deterministic work/output counts. Exact counts pin the fixture geometry; ceilings allow small legitimate growth while failing on superlinear blow-ups.

### Asserted bounds

| Counter (per 10,000 road cells) | Measured | Asserted bound |
| --- | --- | --- |
| Adapter builds, first projection | 1 | exactly 1; unchanged revision adds 0 |
| `roadCellsVisited` | 10,000 | exactly 10,000 (1.00/cell); unchanged repeat adds 0 |
| `adjacencyChecks` | 40,000 | exactly 40,000 (4.00/cell, cardinal neighbours) |
| Junctions | 10,000 | exactly 10,000 (1.00/cell) |
| Segments | 19,800 | exactly 19,800 (1.98/cell) |
| Carriageways | 39,600 | exactly 39,600 (3.96/cell) |
| Lanes | 39,600 | exactly 39,600 (3.96/cell) |
| Turn movements | 117,608 | exactly 117,608 for this fixture; ceiling ≤ 120,000 (12/cell) |
| Lane groups | 39,600 | exactly 39,600; ceiling ≤ 40,000 (4/cell) |
| Routing states | 49,600 | exactly 49,600; ceiling ≤ 50,000 (5/cell) |
| Routing arcs | 157,208 | exactly 157,208; ceiling ≤ 160,000 (16/cell) |
| Direct V7 nodes / edges | 10,000 / 39,600 | exactly, and equal to the compatibility projection |
| Direct rebuild on unchanged revision | 0 additional rebuilds | `rebuildIfNeeded` returns `false`, graph revision unchanged |
| Pathfinding, route (0,0)→(2,0) requested twice | requests 2, misses 1, hits 1 | exactly; repeat returns the cached result object |

Known gaps (no production code added for these): `MovementAwarePathfindingSystem` diagnostics expose requests/cache hits/cache misses but **no expansion counter**, so A\* expansions are unbudgeted — topology ceilings and cache counts are the proxy. `TransportationGraph` and `LegacyTransportationGraphAdapter` expose no work counters, so the direct budget uses the no-op boolean plus revision, and the compatibility budget uses authority counts plus exact node/edge parity with the direct graph. The lane-group and topology builders likewise have no counters; output-size ceilings stand in for work counts.

### Local timing baseline (informational only, not asserted)

Three isolated runs of the scale test file on 2026-12-15 (Windows workstation, Node v24.23.0). Absolute times varied several-fold between runs on this machine, and the acceptance audit's local run recorded 310 ms / 200 ms / 808 ms (ratio 4.03) — do not treat any single number as portable.

| Run | Physical projection (ms) | Direct V7 graph (ms) | Compatibility path (ms) | Compatibility/direct ratio |
| --- | --- | --- | --- | --- |
| 1 | 759.14 | 297.54 | 1540.45 | 5.18 |
| 2 | 350.47 | 197.23 | 835.92 | 4.24 |
| 3 | 272.54 | 158.91 | 657.33 | 4.14 |
| Median | 350.47 | 197.23 | 835.92 | 4.24 |

Accepted informational ceiling: a **median compatibility/direct ratio of 6.0×** over repeated runs. This is a target that triggers investigation (per the 3R-A plan: optimize if the compatibility path materially regresses the direct rebuild), not a test assertion — single-run ratios observed locally ranged 3.98×–5.84× because the direct-graph denominator is small and noisy.

## Phase 4R — Civic Institutions performance budget

Recorded 2026-12-15. Scenario: the seed-21 city in `tests/service-core-integration.test.ts` ("4R performance budget") — a fire station plus a police station and clinic on one road, later joined by an elementary school. A counting wrapper installed by the test on the public `CivicInstitutionSystem.view()` observes every call, including internal callers that dispatch through `view()` (`effectiveCapacity`, department effectiveness): each distinct returned object is one view computation, each repeated identical object (`strictEqual`) is a cache hit.

As with 3R, there are deliberately **no wall-clock assertions**: the gate is deterministic work counts. Exact counts pin the scripted sequence; ceilings allow small legitimate growth while failing on a recompute-per-read regression.

### Asserted bounds

| Counter | Measured | Asserted bound |
| --- | --- | --- |
| Repeated views between shifts (10 rounds × facilities) | identical cached object every round | `strictEqual` identity per facility |
| View computations per facility per shift | 1 (epoch deltas 3, 3, 3 for 3 facilities) | exactly 1; ceiling ≤ 1 per facility |
| View calls made by a due shift `advance()` itself | 0 | exactly 0 |
| Non-due `advance()` (tick gap < 25) | 0 recomputations, same objects | exactly; cached identity survives |
| Internal readers (`effectiveCapacity` ×3, `fundingEffectiveness('fire')` ×2) | 0 additional computations (epoch A: 37 calls incl. the test's own comparison views) | computations unchanged |
| Placement of another facility (revision bump + fleet sync) | 3 recomputations (one per existing facility during placement), station view is a new object with deep-equal values | exactly 3 for the 3 existing facilities |
| New facility before its first sync | 2 calls → 2 distinct objects (opening-crew fallback, not cached) | documented exception, pinned as-is |
| After `syncFacilities()` (4 facilities) | epoch delta 4 computations, all views cached | exactly 1 per facility; ceiling ≤ 4 |
| `restore()` with changed records | 1 recomputation on next view; restored staff visible | new object, then cached again |
| Scripted sequence totals | 148 view calls, 19 computations (seed 21) | checkpoint call counts asserted exactly (30/37/100/104/106/146/147) |

| Checkpoint capture (`captureAuthoritativeTransactionCheckpoint`, 100 captures, 2 facilities) | 0 view computations; civic records copied exactly (one per facility); checkpoint restore returns the civic snapshot exactly | exactly 0 new computations; record count = facility count |

Checkpoint capture timing (informational only, not asserted): three isolated runs of `tests/service-core-integration.test.ts` on 2026-12-15 (Windows workstation, Node v24.23.0), logging capture of the whole authoritative checkpoint 100 times on the 2-facility seed-21 city: 2.40 ms, 2.21 ms, 2.27 ms; median **2.27 ms per 100 whole-checkpoint captures**. The civic slice of that cost is the record copy asserted above; the rest is the other checkpointed systems, budgeted by their own slices.

Known gaps: the distinct-object count observes computations that return through `view()`; there is no production counter for `computeView` calls that never surface, and the pre-sync exception above means the ≤1-per-facility bound applies once a facility record exists (after a sync, shift, snapshot or restore).

### Local timing baseline (informational only, not asserted)

Three isolated runs of `tests/service-core-integration.test.ts` on 2026-12-15 (Windows workstation, Node v24.23.0), logging the whole scripted budget sequence (148 view calls, 19 computations, including the placements and restore inside the timed sequence):

| Run | Sequence (ms) |
| --- | --- |
| 1 | 1.59 |
| 2 | 1.50 |
| 3 | 1.12 |
| Median | 1.50 |

## Phase 7R — Real Estate performance budget

Recorded 2026-12-15. Scenario: the seed-77 fixture in `tests/economy-integration.test.ts` ("7R performance budget") — a 120×40 flat grid with five collector rows, 580 residential lots each carrying a restored occupied home and a seeded public tenure entry (580 tenure buildings / unit stocks), plus 240 property-market holdings (`parcel:budget:*`, one distinct owner each) and 60 committed sales of the first 60 parcels. `advanceRealEstate()` — the 50-tick registry/markets/mortgage pass — is then run twice under test-side wrappers on public methods only (`registerOwner`, `kindOf`, `classifyOwner`, `postTransactions`, `propertyMarkets.clear`, `mortgages.cycle`); no production counters were added, and `src/simulation/development/PropertyMarketSystem.ts` was not touched (the wrappers observe the pass through the core).

Note on scale: the 240 registry parcels are property-market holdings. Cadastre block parcels in this fixture number only 5 (contiguous zoned rows merge), so "parcels" for the registry pass means holdings, which is what `advanceRealEstate` scans. Live-city holdings originate from cadastre parcels via the holdings sync; the pass work is a function of the holding count either way.

As with 3R, there are deliberately **no wall-clock assertions**: the gate is deterministic work counts. Exact counts pin this seed's fixture; ceilings are expressed as functions of parcels (holdings), transaction history and tenure buildings.

### Asserted bounds

First pass on the seeded state:

| Counter (per pass) | Measured | Asserted bound |
| --- | --- | --- |
| `postTransactions` calls | 1 | exactly 1 |
| Transactions scanned | 60 | exactly 60; ceiling ≤ history length |
| Transactions posted | 60 (= transfers delta) | exactly 60; ceiling ≤ scanned |
| Holding owner probes (`kindOf`) | 240 | exactly 240; ceiling ≤ parcels (240) |
| `registerOwner` calls | 360 | exactly 360; ceiling ≤ parcels + 2×scanned (240 + 120) |
| `classifyOwner` calls | 360 | exactly 360; ceiling ≤ parcels + 2×scanned |
| Market `clear` calls / inputs evaluated | 1 / 580 | exactly 1 / 580; ceiling ≤ tenure buildings (580) |
| Listings after the pass | 580 | exactly 580 (one per evaluated input in this fixture) |
| Mortgage cycle calls / sales evaluated | 1 / 0 | exactly 1 / 0; ceiling ≤ market inputs |
| Owners registered after / transfer volume / transfer taxes | 300 / 7,770,000 / 77,700 | exactly; ledger total 0 cents |

Steady-state pass (nothing new committed):

| Counter | Measured | Asserted bound |
| --- | --- | --- |
| `registerOwner` / `classifyOwner` calls | 0 / 0 | exactly 0 |
| Transactions posted (history never replayed) | 0 | exactly 0; transfers stay 60 |
| Holding owner probes (`kindOf`) | 240 | exactly parcels — the holdings scan repeats every pass |
| Transactions scanned | 60 | exactly history length — the whole history is handed to the ledger again |
| Market inputs evaluated | 580 | exactly tenure buildings |

Known gaps (no production code added for these): the ledger exposes no per-move counter, so ledger moves are uncounted directly — the 7R acceptance audit (§2.1) enumerates 2–4 moves per posted transfer (lender shortfall financing, price, 1% tax, possible seller debt repayment), giving a derived ceiling of ≤240 moves for the 60 posted transfers. The scanned-equals-history pin above exposes the unbounded-history cost noted in audit §4: per-pass posting work grows linearly with lifetime history even when nothing new posted; this budget pins that relationship but does not cap history growth. `classifyOwner` call count is a proxy — the per-call building search cost inside classification is not counted. Mortgage sales evaluated is 0 in this fixture (the restored homes are ownerless — no canonical parcel owner — so `clear` evaluates listings but produces no sales); sales posting is covered by the live-city 7R tests, not by this budget.

### Local timing baseline (informational only, not asserted)

Three isolated runs of `tests/economy-integration.test.ts` on 2026-12-15 (Windows workstation, Node v24.23.0), logging each manual `advanceRealEstate()` pass at 240 parcels / 60 history / 580 market inputs. Fixture setup is excluded from these numbers (the whole budget test took ~0.75 s including setup):

| Run | First pass (ms) | Steady-state pass (ms) |
| --- | --- | --- |
| 1 | 6.38 | 4.34 |
| 2 | 4.04 | 2.44 |
| 3 | 5.97 | 4.27 |
| Median | 5.97 | 4.27 |

## Phase 8 — Households & People performance budget

Recorded 2026-12-15. Scenario: the seed-77 boundary-connected fixture in `tests/economy-integration.test.ts` ("Phase 8 household performance budget") — a freshly built city (one residential building materializes from the painted rows) with test-side wrappers installed on the public `HouseholdRegistry` methods (`reconcile`, `settleMonth`, `lifeCycleMonth`, `people`, `summary`) before the first tick, then `core.step(1000)`. No production counters were added, and `src/simulation/population/PopulationSystem.ts` was not touched (the wrappers observe the registry through the core).

The identity skip is observed by reference: `HousingRelocationSystem.allocationsView()` returns the live placements array, which is replaced — never edited — whenever placements change, and the registry skips a reconcile handed the identical array it last reconciled with. A wrapper call whose array reference repeats the previous call's is therefore exactly a pass through that skip; a new reference is an effective reconcile. Placement keys are the distinct `buildingId|band|tenure` entries in `allocationsView()` at tick 1,000; buildings are the distinct `buildingId`s among them.

As with 3R, 4R and 7R, there are deliberately **no wall-clock assertions**: the gate is deterministic work counts. Exact counts pin this seed's fixture and window (ticks 0–1,000, including construction and lease-up, so cohorts are 0 until the building is occupied); ceilings are expressed as functions of placement keys and buildings so they keep their meaning if the fixture grows.

### Asserted bounds

Per 1,000 ticks on the freshly built fixture city:

| Counter | Measured | Asserted bound |
| --- | --- | --- |
| `reconcile` calls | 1,000 | exactly 1,000 (1 per tick; no life-cycle write-back reconcile fired in this window) |
| Reconciles passing the identity skip | 979 | exactly 979 for this seed/window |
| Effective reconciles (new placements array) | 21 | exactly 21; ceiling ≤ ticks + life-cycle write-backs |
| `settleMonth` calls (`households.finance`) | 20 | exactly 20 (cadence 50) |
| `lifeCycleMonth` calls / with placement changes | 20 / 0 | exactly 20 / 0 |
| `people` calls (`households-match-housing` invariant) | 20 | exactly 20 (cadence 50) |
| `summary` calls inside the tick loop | 0 | exactly 0; one explicit `peopleSummary()` afterwards sorts the live cohorts |
| Placement keys / buildings at tick 1,000 | 6 / 1 | exactly, for this fixture |
| Cohorts at tick 1,000 | 42 | exactly 42; ceiling ≤ 7 × placement keys (one cohort per household type per key) and ≤ 42 × buildings |
| Sort input, cohort keys (`reconcile`, `settleMonth`, `lifeCycleMonth`, `people`, `summary` entry maxima) | 42 each | exactly 42 observed; ceiling ≤ 7 × placement keys |
| Sort input, placement keys (largest `reconcile` argument) | 6 | ≤ placement keys |

Known gaps (no production code added for these): there is no production sort counter, so sort input sizes are the cohort/placement counts observed at the wrapped entry points — every pass that sorts cohort keys (`reconcile`, `settleMonth`, `people`, `summary`, and `lifeCycleMonth`'s home derivation) is wrapped, but sorts inside `snapshot()` and `householdsIn()` are not separately counted. `householdsIn` (inspector/UI only, never in the tick loop) scans all cohorts and sorts the matching building's subset per call; the cohort ceiling above bounds that scan at ≤ 42 × buildings. The wrappers' own cohort-count probe (`snapshot().cohorts.length`) adds test-side sorts that are not production work and do not affect the wrapped-call counts. A life-cycle month that produces births/deaths would add one effective reconcile (the `advanceLifeCycle` write-back); none fired in ticks 0–1,000 of this seed, so that path's cost rides on the ≤ ticks + write-backs ceiling rather than an exact count.

### Local timing baseline (informational only, not asserted)

Three isolated runs of the budget test on 2026-12-15 (Windows workstation, Node v24.23.0), logging the wrapped `core.step(1000)` only (fixture construction and wrapper installation excluded; the wrappers add one snapshot sort per wrapped call):

| Run | 1,000 wrapped ticks (ms) |
| --- | --- |
| 1 | 289.42 |
| 2 | 335.64 |
| 3 | 317.17 |
| Median | 317.17 |

<## Phase 6R — Economy & Labor performance budget

Recorded 2026-12-15. Scenario: the seed-77 boundary-connected fixture in `tests/economy-integration.test.ts` ("6R performance budget") — one collector road row, residential/commercial/industrial zones, power/water/landfill utilities. Test-side wrappers on public methods only (`SkilledLaborMarket.allocateDetailed`/`idleBySkill`, `FirmAccountsSystem.settle`/`open`, `ProductionSystem.runFirmCycle`, `PathfindingSystem.findRoute`, `SupplierChoiceSystem.deliveredCost`/`recordChoice`, `FreightVehicleSystem.dispatch`) count work during two measured ticks: tick 250 (first lifecycle tick: eligible-building sync creates a forming firm, entrepreneurship evaluates it, it forms, opens its account, and production allocates labor and runs its first cycle) and tick 500 (lifecycle settlement + production + replenishment dispatch on one tick). No production counters were added.

As with 3R, 4R, 7R and 8, there are deliberately **no wall-clock assertions**: the gate is deterministic work counts. The test asserts the structural ceilings below (functions of forming firms, firms, pools, gateways and dispatches), not exact seed-77 counts — the Measured column records this fixture's values at recording time (1 firm, 1 residence pool, 2 boundary gateways) — plus exactly one documented drift alarm: tick-500 `findRoute` calls === 3, which must be updated consciously if dispatch routing work changes.

### Asserted bounds

Tick 250 (formation tick; no firms existed before it):

| Counter | Measured | Asserted bound |
| --- | --- | --- |
| Residence pools / gateways | 1 / 2 | ≥ 1 / ≥ 1 (fixture witnesses) |
| Forming firms evaluated | 1 | ≥ 1 (fixture witness) |
| `idleBySkill` recomputations | 1 | ceiling ≤ forming evaluations; ≥ 1 |
| `allocateDetailed` calls | 2 | ceiling ≤ 1 + forming; exactly 1 production (allocations − idle recomputations = 1) |
| Firm arguments summed over allocation calls | 2 | ceiling ≤ allocations × firms |
| `settle` calls | 0 | ceiling ≤ 0 (just-formed firms settle next cycle) |
| `open` calls | 1 | ceiling ≤ forming + settlements |
| Production cycles | 1 | ceiling ≤ active firms |
| `findRoute` calls | 1 | ceiling ≤ forming × 4 access nodes × gateways |
| `deliveredCost` / `recordChoice` / dispatches | 0 / 0 / 0 | ceilings ≤ 0 / 0 / 0 |

Tick 500 (settlement + production + dispatch tick):

| Counter | Measured | Asserted bound |
| --- | --- | --- |
| Residence pools | 1 | ≥ 1 (fixture witness) |
| `idleBySkill` recomputations | 0 | ceiling ≤ forming evaluations this tick |
| `allocateDetailed` calls | 1 | ceiling ≤ 1 + idle recomputations; exactly 1 production (allocations − idle recomputations = 1) |
| Firm arguments summed over allocation calls | 1 | ceiling ≤ allocations × firms; firms × pools work ≤ allocations × firms × pools |
| `settle` calls | 1 | ceiling ≤ settle-eligible pre-existing active firms |
| `open` calls | 1 | ceiling ≤ settlements + formations (`settle` always calls `open`, a no-op for held accounts) |
| Production cycles | 1 | ceiling ≤ active firms |
| Dispatches / `recordChoice` calls | 1 / 1 | dispatches ≥ 1 (fixture witness); recordChoice between 1 and dispatches |
| `deliveredCost` calls | 2 | between dispatches and dispatches × (gateways + firms) |
| `findRoute` calls | 3 | **drift alarm: exactly 3** in this test = candidate-scoring routes + 1 winner re-route; ceiling ≤ delivered × 16 + dispatches × 16 + export firms × gateways × 4 |

Known gaps (no production code added for these): the labor market exposes no production counter for its internal firms × pools loops, so that work is proxied by the firm-argument sums over `allocateDetailed` calls times the pool count derived from housing allocations by the same derivation `SimulationCoreBase.residencePools()` uses. The entrepreneurship idle cache never hits on the live path — `runLifecycle` passes a fresh `firms.list()` array to each forming firm's evaluation while `EntrepreneurshipSystem` keys its cache on array identity — so idle is recomputed once per forming firm per lifecycle tick; the budget pins that relationship (≤ forming evaluations) rather than the cache hit. Hoisting one list for the whole formation loop was not taken here because it would change the idle counts later forming firms see after earlier ones form. `findRoute` counts every pathfinding call during the measured tick (all legacy systems, not economy alone); at these two ticks the delivered/dispatch counters corroborate that the totals are the economy routes (1 reachability route at 250; 2 scoring + 1 re-route at 500), and the winner-re-route double routing in `dispatchWaitingOrders` is pinned by the exact 3. The export-order creation scan routes 0 times in this fixture (the firm has no surplus stock), so that term appears only in the ceiling.

### Local timing baseline (informational only, not asserted)

Three isolated runs of the budget test on 2026-12-15 (Windows workstation, Node v24.23.0), logging the wrapped `core.step(1)` at tick 250 and tick 500 only (fixture construction and wrapper installation excluded; the wrappers add per-call counting to the measured ticks, and each measured tick is a whole kernel tick including non-economy legacy systems):

| Run | Tick 250 (ms) | Tick 500 (ms) |
| --- | --- | --- |
| 1 | 11.18 | 6.62 |
| 2 | 8.30 | 5.61 |
| 3 | 8.46 | 7.93 |
| Median | 8.46 | 6.62 |

### Per-tick checkpoint capture cost (derived labor/supplier views)

The kernel captures the authoritative transaction checkpoint every tick, including the derived-view snapshots added for the 6R rollback guarantee. The first implementation sorted each firm's map with `localeCompare` and cloned every per-firm view (plus its two inner records) on every capture — O(F log F) sorts and ~3F cloned objects per tick for labor, plus an O(F log F) sort and F clones for supplier choices, even on idle ticks. Measured at review time (2026-12-15, Windows workstation, Node v24.23.0 — note CI runs Node v22.23.5) with a 600-firm unit-level probe (2,000 captures per run, warm-up excluded):

| Capture | Before (ms/call) | After (ms/call) |
| --- | --- | --- |
| `SkilledLaborMarket.snapshotDerived` | 0.119 / 0.132 (2 runs) | 0.0001 (3 runs; O(1) by reference) |
| `SupplierChoiceSystem.snapshotDerived` | 0.105 / 0.138 (2 runs) | 0.018 / 0.019 / 0.019 (3 runs; O(F) map copy) |

At 600 firms the two captures cost ~0.25 ms per tick before (≈500 ms over a 2,000-tick run, plus GC pressure from ~2,400 cloned objects per tick) and ~0.019 ms per tick after. The fix captures by reference where safe: `allocateDetailed` replaces the labor clearing and per-firm map wholesale with fresh frozen views and never mutates a published map/view (`idleBySkill` only swaps and restores references), so the labor capture is O(1); supplier views are frozen scalars captured by reference inside an O(F) map copy (the choice map itself mutates in place on `recordChoice`). Restore copies the map (rollback path only). A test pins the by-reference identity, and the lifecycle rollback test pins byte-identical restoration. Timing is informational only; the work-count claim is the identity/no-sort property asserted in the test.

## Phase 8 — household travel demand performance budget

Recorded 2026-12-15. Scenario: the seed-9 city in `tests/city-foundation.test.ts` ("8.x live travel demand derives from households…") — roads, two residential lots, utilities, stepped until households form. A counting wrapper on the public `HouseholdRegistry.snapshot()` observes derivations: the live core's cache (keyed on the registry cohort revision plus placements identity — see ARCHITECTURE.md) recomputes by taking exactly one registry snapshot, so snapshot calls made through `travelDemandSnapshot()` count recomputes one-for-one, and the key read itself is a plain counter read with no snapshot copy. As with 3R/4R/7R, there are deliberately **no wall-clock assertions**: the gate is deterministic work counts.

### Asserted bounds

| Counter | Measured | Asserted bound |
| --- | --- | --- |
| Derivations on repeated `travelDemandSnapshot()` reads with no tick between | 0 (identical cached object, `strictEqual`) | exactly 0 |
| Derivations to refresh after ticks that changed the registry (placements and/or life-cycle month) | at most 1 around the refreshing read, then 0 on cached reads | ≤ 1 per registry change |
| Empty city (no households) | 1 registry snapshot, empty demand, no per-building work | exactly the empty snapshot |

One recompute is one registry snapshot (cohorts in sorted order) plus one accumulation pass over those cohorts in `deriveTravelDemand`, so recompute cost is O(cohorts) and happens at most once per placements change or life-cycle month — never per tick, and never per trip (segment lookups are map gets on the cached derivation). Known gap: the wrapper counts derivations that surface through `snapshot()`; a recompute triggered inside a tick (trip generation every 100 ticks) is bounded by the same ≤1-per-change rule but is not separately counted, exactly as the 4R budget notes for its pre-sync exception.

### Local timing baseline (informational only, not asserted)

Isolated runs on 2026-12-15 (Windows workstation, Node v24.23.0) of `deriveTravelDemand` over the fixture city's 42 cohorts, and of cached `travelDemandSnapshot()` reads:

| Run | Derivation ×1000 (ms) | Cached reads ×1000 (ms) |
| --- | --- | --- |
| 1 | 110.14 | 0.96 |
| 2 | 133.13 | 0.19 |
| 3 | 112.79 | 0.16 |

That is ~0.11 ms per recompute at 42 cohorts (scaling linearly in cohorts) against ~0.0002 ms per cached read; recomputes are bounded by registry changes, not by ticks or trips.

## Personhood P1 — derived person read model performance budget

Recorded 2026-12-15. Scenario: the synthetic budget in `tests/economy-integration.test.ts` ("Personhood P1 budget: 100k synthetic residents…") — 5,000 buildings × 20 residents (100,000 people), 4 cohorts per building (20,000 cohorts), fabricated directly as a materialisation input (no 100k-tick live city). Work is counted by the plan's own diagnostics (`cohortVisits`, `sortComparisons`) and by the live core's cumulative `personDiagnostics()` counters in `tests/city-foundation.test.ts`; there are deliberately **no wall-clock assertions**.

### Asserted bounds

| Counter | Measured | Asserted bound |
| --- | --- | --- |
| Cohort grouping visits in `planPersons` (one sorted pass through nested bucket maps) | 20,000 | exactly the cohort count (never buildings × cohorts) |
| Sort comparisons across the plan's canonical sorts | 52,723 | < 1,000,000 (O(n log n); the synthetic input is near-sorted, so this is a ceiling, not a pin) |
| Lazy one-bucket materialisation at 100k scale | 20 people (the bucket's exact apportionment) | exactly the bucket's integer people; identical to its slice of the citywide pass |
| Citywide materialisation | 100,000 persons, `personsMaterialised` 100,000 in one call | exactly the population, once |
| Live-core lazy first read (`personsInBuilding` on a cold seeded city) | `cacheBuilds` 1, `personsMaterialised` = that building's people only | 1 plan build, only that building's windows |
| Repeated live reads (same tick/rate) | 0 new derivations, 0 new materialisations, memoised arrays `strictEqual` | exactly 0 |
| Refresh after a registry-changing step | ≤ 1 registry snapshot derivation, exactly 1 plan rebuild (`cacheBuilds` +1) | ≤ 1 derivation, 1 rebuild per revision change |

One plan build is one registry snapshot plus O(cohorts + buckets + households) apportionment/grouping (the §6.2 prefix sums); a bucket window is O(people in bucket); a tick/rate view rebuild over an already-materialised window is O(people in window) with no snapshot derivation and no re-materialisation. Nothing iterates persons per tick: the plan rebuilds only when the cohort revision or placements identity changes (at most once per life-cycle month in a steady city, plus placement changes), and windows only on first read per building. Known gaps: 250k/1M scale is the spec §9 stretch recording, not measured here and not claimed; `personAt` resolves its bucket by a linear scan of bucket seq windows (O(buckets) per cold read, ~5,000 at this scale), which a binary search can tighten if a future budget needs it.

### Local timing baseline (informational only, not asserted)

One local run on 2026-12-15 (Windows workstation, Node v24.23.0) of the budget test's plan-plus-first-bucket pass: 68.96 ms (`# PERSONHOOD_P1_BUDGET` log line), covering the 20,000-cohort plan build and one 20-person window.

## Phase 9.1 — Water Supply performance budget

Recorded 2026-12-15. Scenario: the budget fixture in `tests/core-city-loop.test.ts` ("water pass performance budget") — a 100×100 flat grid with one 100-cell road row, 80 occupied residential cottages (400 units of demand) on the row's frontage, and 3 placed water facilities on the same road component (450 units of production per pass, so the fixture is in steady surplus and every pass delivers exactly 400 units). Direct `WaterSupplySystem.advance` calls are timed/measured, so fixture setup is off the budget.

As with 3R, 4R, 7R and 8, there are deliberately **no wall-clock assertions**: the gate is deterministic work counts (`diagnostics()` passes and component-index builds). The road-component index is cached by `(roads.geometryRevision, utilities.facilityRevision)`, both monotonic across restores, so steady-state passes rebuild zero times. The test pins this for two pass counts (10 and 100) on fresh systems, and was verified able to fail by smashing the cache key in a scratch run (10 builds over 10 passes instead of 1), then restoring it.

### Asserted bounds

| Counter | Measured | Asserted bound |
| --- | --- | --- |
| `componentIndexBuilds` over 10 steady passes (snapshot after each) | 1 | exactly 1 |
| `componentIndexBuilds` over 100 steady passes (snapshot after each) | 1 | exactly 1, independent of pass count |
| `passes` | 10 / 100 | exactly the pass count |
| `componentIndexBuilds` after one road extension + 1 pass | 2 | exactly 2 (one rebuild) |
| Delivered per pass | 400 | exactly zone demand (closed-form surplus expectation) |
| `snapshot()` between passes | 0 builds added | exactly 0; cost is O(facilities) |

Known gaps: per-pass building/facility scans are O(buildings + facilities) by construction but carry no separate counter — the delivered-total and pass-count assertions pin the work that ran, and the index-build counter pins the topology work that did not. Checkpoint capture cost for water storage is one record per facility (the snapshot), budgeted by the same O(facilities) row as 4R.

### Local timing baseline (informational only, not asserted)

Three isolated runs of the 100-pass loop (advance + snapshot per pass on the fixture above) on 2026-12-15 (Windows workstation, Node v24.23.0):

| Run | 100 passes (ms) |
| --- | --- |
| 1 | 11.49 |
| 2 | 12.83 |
| 3 | 11.42 |
| Median | 11.49 |

## Phase 9.2 — Wastewater performance budget

Recorded 2026-12-15. Scenario: the budget fixture in `tests/core-city-loop.test.ts` ("wastewater pass performance budget") — a 100×100 flat grid with one 100-cell road row, 80 occupied residential cottages on the row's frontage, and 3 placed water facilities on the same road component (450 units of treatment per pass). Each pass is fed a water pass delivering 5 units to every building, so return inflow is `floor(5 × 4/5) = 4` per building = 320 units/pass, all treated in steady surplus. Direct `WastewaterSystem.advance` calls are timed/measured, so fixture setup is off the budget.

As with 9.1, there are deliberately **no wall-clock assertions**: the gate is deterministic work counts (`diagnostics()` passes and component-index builds). The road-component index is cached by `(roads.geometryRevision, utilities.facilityRevision)`, the same key as water supply, so steady-state passes rebuild zero times in this system. The test pins this for two pass counts (10 and 100) on fresh systems.

### Asserted bounds

| Counter | Measured | Asserted bound |
| --- | --- | --- |
| `componentIndexBuilds` over 10 steady passes (snapshot after each) | 1 | exactly 1 |
| `componentIndexBuilds` over 100 steady passes (snapshot after each) | 1 | exactly 1, independent of pass count |
| `passes` | 10 / 100 | exactly the pass count |
| `componentIndexBuilds` after one road extension + 1 pass | 2 | exactly 2 (one rebuild) |
| Treated per pass | 320 | exactly inflow (closed-form surplus expectation) |
| `snapshot()` between passes | 0 builds added | exactly 0; cost is O(facilities) |

Known gaps: per-pass building/facility scans are O(buildings + facilities) by construction but carry no separate counter — the treated-total and pass-count assertions pin the work that ran, and the index-build counter pins the topology work that did not. Checkpoint capture cost for wastewater pending queues is one record per facility (the snapshot), budgeted by the same O(facilities) row as 4R/9.1.

### Local timing baseline (informational only, not asserted)

Three isolated runs of the 100-pass loop (advance + snapshot per pass on the fixture above) on 2026-12-15 (Windows workstation, Node v24.23.0), measured with a scratch script reproducing the fixture (not committed):

| Run | 100 passes (ms) |
| --- | --- |
| 1 | 120.18 |
| 2 | 121.05 |
| 3 | 65.81 |
| Median | 120.18 |

The wastewater pass is roughly an order of magnitude slower than the water pass on the same fixture, because per-building collected/treated attribution runs the BigInt largest-remainder apportionment twice per zone; this is recorded informationally only and is not a gate.
