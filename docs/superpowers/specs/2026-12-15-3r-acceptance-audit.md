# Phase 3R Acceptance Audit — Transportation Engine 2.0 (re-audit)

Audit date: 2026-12-15. Branch: `docs/3r-acceptance-audit-v2` from `origin/main` HEAD `208d7b4b`
(PR #196). Scope: evidence audit only; no `src/` or `tests/` files were changed.
This re-audit supersedes the first 3R audit (`8622bd4e`, merged via PR #170), which was written
against HEAD `c19cb7d5` before the Phase 8 audit (PR #195) existed. Most of its follow-ups have
since landed on `main`; §5 records their resolution, and §1–§4 re-audit the criteria at the
current HEAD. The requested branch name `docs/3r-acceptance-audit` already exists in another
worktree and is merged into `main`, so this commit sits on `docs/3r-acceptance-audit-v2` at the
same file path.
Sources: roadmap `docs/wiki/Current-Status-and-Roadmap.md:16-33` (3R section, gate at `:160`);
`docs/wiki/Transportation-and-Mobility.md:13-33`; master design
`docs/superpowers/specs/2026-08-24-civic-foundry-2.0-master-design.md:458-546` (3R.1–3R.7 and the
3R acceptance list at `:540-546`); 3R-A spec/plan
`2026-08-25-transportation-engine-2.0-network-semantics-design.md` and
`2026-08-25-...-network-semantics.md`; signal-timing plan
`docs/superpowers/plans/2026-12-15-3r-signal-timing.md`; `docs/ARCHITECTURE.md:259-265`;
`docs/SAVE_FORMAT.md:486-508`; `docs/TESTING.md:382,390-394`.

Note on sources: the only transportation spec/plan pair is the 3R-A tranche, which explicitly
excludes signals, dynamic rerouting, parking and crashes (`...network-semantics-design.md:43`).
The later capabilities live in the master-design bullets and were implemented folded into
`TransportNetworkStore.ts` / `MovementAwarePathfindingSystem.ts` ("file count frozen" fold
comments). There is no separate 3R-B/C/D spec or plan; the signal-timing follow-up now has a
plan (PR #191) but no implementation. Statuses: Met = code + meaningful behavioural test;
Partial = code present but test weak/absent, or only part of the promised surface;
Missing = no implementing code.

## Verdict: accept with listed follow-ups

Every roadmap claim for 3R (`Current-Status-and-Roadmap.md:19-25`) is implemented in the live
core with a behavioural test, and `npm run verify:fast` passes at the base HEAD (911/911, §3).
Since the first audit, the kernel invariant (`transportation-3r-consistent`), the save-corruption
suite, the live parking mode-shift test, the deterministic performance budget, priced off-street
lots and retail curb parking, and the wet-weather crash-rate test have all landed (§5).
Acceptance should be conditional on the open items in §4 — most importantly the crash-dispatch
silent drop with no live test (F1), the roadmap's pavement-condition claim against inert live
condition values (F2), and the still-unimplemented signal-timing configuration (F3, planned).
Open questions for the product owner are collected in §6.

Doc/code disagreements found (details in §1/§2):

- "Crash odds respond to … pavement condition" (roadmap:24) is not true of the live city:
  the legacy projection hardcodes `condition: 1` for every segment
  (`LegacyRoadNetworkAdapter.ts:202`), so `conditionFactor` in crash generation
  (`TransportNetworkStore.ts:1807`) is always 1 live. A test pins this inertness
  (`transport2-network-store.test.ts:717-724`) but the roadmap claim was not corrected (§2.5, F2).
- "Dispatch police or medical responders" (roadmap:24) holds only when an occupied building
  exists within 6 cells of the crash anchor; otherwise the live dispatch silently does nothing
  (`SimulationCoreBase.ts:642-672`, §2.5, F1). Roadmap:33 discloses building-targeting, not the drop.
- Master-design extras remain type-representable only: tolls (3R.4), the avenue/expressway/highway
  classes (3R.1), and non-through lanes in the live network (3R.2) — §1, F5.
- `Transportation-and-Mobility.md:11` ("These systems remain current until Transportation
  Engine 2.0 earns authority") contradicts roadmap:17 ("the 3R runtime is the routing authority
  for the live 3R core"), and its §3R body (`:17-27`) still describes targets under an
  "Implemented" status (`:15`). `SAVE_FORMAT.md:486,490` repeats the identical
  "Transportation 3R V10 additions" heading twice. Cosmetic; F7.

## 1. Capability evidence

| Capability | Status | Implementing code | Test evidence |
|---|---|---|---|
| Lane network projected from roads; stable identities; capacity conserved (master acceptance:542,546) | Met | `LegacyRoadNetworkAdapter.ts:117` (adapter), `:96-97` (through lanes, all permissions), `:214-219` (sorted output); `TransportNetworkStore.ts:167` validator, `:335` store; `LaneGroupBuilder.ts:62` | `transport2-legacy-projection`: stable identities:18, capacity conservation:37, source asymmetry:58, revision reuse/removal:77; `transport2-lane-groups:31` conservation; `transport2-scale-determinism:48` byte-identical under shuffled input |
| Turn movements (3R.2 surface) | Met | `TurnMovementBuilder.ts:35` classify, `:61` build (u-turns omitted), `:121,139` effective permissions; store restriction mutations in `TransportNetworkStore.ts` | `transport2-routing:117` prohibited-left detour; `transport2-routing-topology` removal invalidation; lane-group separation `transport2-lane-groups:77,95` |
| Stop/signal intersection control with movement queues (3R.3 core; roadmap:20,32) | Partial | `IntersectionSystem.ts:368` control system; warrant `controlType:451`; `movementPermission:464` with fixed 80-tick cycle (`SIGNAL_CYCLE_TICKS:327`); `stepJunction:538`; snapshot/restore `:642,692`; live wiring via `MovementAwareIntersectionAdapter:881`; player tool `GameApp.ts:79`, core facade `SimulationCoreBase.ts:617,626` | `transport2-turn-movements`: stop queues:234, signal phases:268, signals-clear-faster acceptance:294, round-trip:324; live facade `transport2-compatibility:152,170`. Partial: no cycle/offset/pedestrian/adaptive config — disclosed at roadmap:32; implementation plan exists, code does not (F3) |
| Dynamic routing with cost epoch (3R.4 core; roadmap:21) | Met | `MovementAwarePathfindingSystem.ts:411-421` epoch increments only on state-signature change; arc cost `:435-452` (travel + congestion + incident + movement penalty; blocked carriageway/movement → NaN); cache key includes topology revision + epoch `:82`; equal-cost topology-swap fingerprint `TransportNetworkStore.ts:1587` | `transport2-routing`: cache keys:237, dynamic reacts to congestion/restrictions/incidents:387; `transport2-routing-topology` (6 tests); live-core requests in `traffic-simulation:169` |
| Generalized travel cost, car vs transit (3R.4/3R.5 interface; roadmap:22) | Met | `GeneralizedTravelCostSystem` `MovementAwarePathfindingSystem.ts:269`; live car branch (parking availability, search penalty, price + fuel) and transit branch (wait/access/transfers/fare, reduced-mobility weights) `SimulationCoreBase.ts:1178-1230`; reservation gate `:1232-1241` | Unit breakdown `transport2-routing:434`; live mode shift under meter-rate repricing with exact decision weights `transport2-network-store:595-641`; car refused when reservation loses `traffic-routing:179,204` |
| Trip causality (3R.5) | Partial | Not a 3R-runtime deliverable: trips originate in mobility/freight/service systems; 3R routes them (`SimulationCoreBase.ts:526` `prepareTransportationRouting`) | Live city routes through the 3R router (`traffic-simulation:35,169`). No 3R-specific causality test; causality behaviour belongs to the mobility/freight suites. Ownership is disclosed by construction, not recorded as an acceptance decision (§6, Q3) |
| Explicit parking inventory (3R.6; roadmap:23) | Met | `deriveParkingFacilities` `TransportNetworkStore.ts:616-672`: curb by frontage with regulation/price by zone, intensity and retail flag (`:623-643`); off-street lots/garages always priced (`OFF_STREET_PRICE:607`); `ParkingAuthoritySystem:674` reservations/occupancy/search; 20-tick managed sync noted in `docs/SAVE_FORMAT.md:502`; player meter rate `GameApp.ts:186,309`, `SimulationCoreBase.ts:635` | Inventory/pricing `transport2-network-store:595-685` (incl. pre-change save repriced at next sync:643); capacity conservation `transport2-routing:500`; persist + continue `save-v9:374,402`. Caveat (disclosed, roadmap:32): per-street curb regulation is derived, not player-editable |
| Crash generation (3R.7; roadmap:24) | Partial | `generateCrashes` `TransportNetworkStore.ts:1749-1853`: probability = volume × speed² × geometry × control × condition × weather (`:1803-1817`), crash cap `:1766`, severity profiles cut capacity/close segments; live dispatch `SimulationCoreBase.ts:642-672` | Deterministic/volume/speed/control `transport2-network-store:687`; wet > dry under identical load:698-715; capacity/responders/cap/expiry:726-744; bulldozed-road crash ending:746. Partial: live condition inert (F2), dispatch silent drop + no live dispatch test (F1), weather is a synthetic window (disclosed roadmap:31) |
| Six road classes; bus/bike/parking/reversible/shoulder lanes; permissions in the live network (master 3R.1/3R.2) | Partial | Types only: `TransportNetworkTypes.ts:3` six classes, `:55-62` lane kinds, `:19-53` permission masks. Live `RoadType` has 3 classes (`src/data/roads.ts:1`); projection emits only `through` lanes with `ALL_VEHICLE_PERMISSIONS` (`LegacyRoadNetworkAdapter.ts:96-97`) | `transport2-types:12,16,20` (type-level); synthetic only: closed parking/shoulder excluded `transport2-lane-groups:47`, bus-only shortcut `transport2-routing:165`. Avenue/expressway/highway are never produced by any road (F5) |
| Tolls in generalized cost (master 3R.4) | Missing | `tollPolicyId` is type-only (`TransportNetworkTypes.ts:85`); the arc cost (`MovementAwarePathfindingSystem.ts:435-452`) has no toll term; repo-wide `src/` search for "toll" finds only the type field | None. Decide accept-as-deferred or scope (F5, §6 Q3) |
| Save V10 carried to the head envelope; migration (roadmap:25) | Met | V10 layer `src/save/saveV9.ts:287-335` (serialize `:299-303`, prune + validate + restore `:327-335`, `validateTransportationReferences:426`); chained to V22 in `src/save/save.ts:58-62`; network rebuilt from roads on load (`docs/SAVE_FORMAT.md:501`) | `save-v9`: V10 round-trip exactly:333, V9 neutral migration:354, controls + meter persist:374, live crash/parking 400-tick identical continuation:402; atomic restores:713,755,788,832 |
| Kernel invariant `transportation-3r-consistent` | Met | Registered `SimulationCoreBase.ts:425-437`, cadence 100 (`TransportNetworkStore.ts:2019`); pure validator `validateTransportation3R:2107`; documented `docs/ARCHITECTURE.md:265` | Registration + live pass `transport2-network-store:1054-1091`; no-side-effects twin-save test:1093-1122; ~30 validator rejection cases:1190-1660 (missing segment/lane/movement/carriageway refs, occupancy, duplicate queueing, …) |
| Frozen V7 compatibility oracle preserved (roadmap:27) | Met | `LegacyTransportationGraphAdapter.ts:70-71`; live-core-only registration of the 3R invariant (legacy exempt, tested) | `transport2-compatibility:152,170` (cut-over, same live authority); `transport2-network-store:1068-1078` (oracle has no 3R invariant); scale parity `transport2-scale-determinism:137-147` |

Master-design acceptance list (`...master-design.md:540-546`) mapping: volume conserved —
`transport2-legacy-projection:37`, `transport2-lane-groups:31`; topology edits invalidate
routes — `transport2-legacy-projection:77`, `transport2-routing-topology`,
`traffic-simulation:66` (demolition invalidates a queued vehicle); congestion responds to
lane/signal/capacity changes — `transport2-turn-movements:294`, `transport2-routing:387`;
parking scarcity moves generalized cost — `transport2-network-store:595-641`; existing V7 maps
migrate to equivalent defaults — `transport2-legacy-projection`, `transport2-compatibility:152`.

## 2. Conservation, integrity and determinism

### 2.1 Conservation by construction

Lane capacity is conserved end-to-end: the projection's directional lane capacity "exactly
conserves existing aggregate capacity" (`transport2-legacy-projection:37`) and lane groups
conserve it again (`transport2-lane-groups:31`); closed parking/shoulder lanes contribute zero
(`transport2-lane-groups:47`, matching the 3R-A design rule). Parking occupancy is
reservation-owned and bounded: the invariant rejects `occupied > capacity` and reservations
exceeding occupied spaces (`TransportNetworkStore.ts:2080-2082`), the save hydrator rejects the
same forgeries (`save-v9:460,472`), and capacity conservation under reservation churn is tested
at `transport2-routing:500`. Queues cannot double-book a vehicle: the invariant rejects any
vehicle queued twice across movements (`TransportNetworkStore.ts:2076-2078`), and demolition
removes queue entries (`traffic-simulation:66`, plus the rebuild purge in §2.2).

### 2.2 Kernel invariant — exact scope

Registered `transportation-3r-consistent`, cadence 100 ticks
(`SimulationCoreBase.ts:425-437`, `TRANSPORTATION_3R_INVARIANT_INTERVAL_TICKS`
`TransportNetworkStore.ts:2019` beside the 100-tick world-foundation invariant). The check is the
pure snapshot validator `validateTransportation3R` (`:2107`), assembled from the runtime's public
snapshots; it only reads them, and a twin-save test proves it has no side effects
(`transport2-network-store:1093-1122`). It throws on: duplicate network ids; unresolved
segment/carriageway/lane/junction/movement references in both directions; non-safe-integer
ticks/revisions/counts; signal-control, queue, pending-release and service-credit references to
unknown junctions/movements; `lastSteppedTicks` naming demolished junctions; non-finite routing
costs and cost/blocked keys naming unknown carriageways/movements; parking occupancy outside
capacity, reservations against unknown facilities or exceeding occupied spaces, release ticks not
in the future, out-of-range meter rate; invalid incident windows/capacity multipliers; active
incidents referencing missing segments or lanes (`:2072-2084`, `docs/ARCHITECTURE.md:265`).

Deliberately not checked, with reasons verified against the owning systems
(`TransportNetworkStore.ts:2086-2105`): ended-incident segment/lane existence (history only;
routing/capacity use the active view); future `startTick` (scheduled-but-inactive is
representable; rebuild/load reconciles remove vanished future incidents outright); parking
`destinationId → building` existence (a retired facility holding vehicles is legal until the
next sync); any signal phase index (none is stored; phase is derived from tick — see F3).
Two scope limits follow. First, **detection lag**: at cadence 100, corruption introduced into
live state between checks can tick for up to 99 ticks before the invariant throws; the save
path is independently validated at hydration (§2.3), so the exposure is live-tick behaviour,
not persistence. Second, the invariant is **live-core only** by design — the frozen V7 oracle
has no 3R state and registers nothing (tested, `transport2-network-store:1068-1078`).

Rebuild hygiene that keeps the invariant reachable: a network rebuild ends active incidents on
demolished segments/lanes (kept as history until pruned), purges `lastSteppedTicks` for
removed junctions, and `updateCosts` includes carriageway identity in its fingerprint so an
equal-cost topology swap rebuilds routing keys (`docs/ARCHITECTURE.md:265`,
`TransportNetworkStore.ts:1587`; tests `transport2-network-store:746` bulldozed-crash ending,
`transport2-routing-topology`).

### 2.3 Save validation and atomicity — exact scope

Hydration rebuilds the projection from persisted roads, then **prunes before it validates**:
active incidents whose segment/lane is gone are ended at the snapshot tick and kept as history,
not-yet-started dangling incidents are removed, ended incidents are kept as-is,
`lastSteppedTicks` for demolished junctions are dropped, and dynamic-routing record/blocked keys
for missing carriageways/movements are pruned with the cost epoch preserved; what survives
pruning is then reference-validated and a dangling survivor fails the load
(`docs/SAVE_FORMAT.md:501`, `src/save/saveV9.ts:326-335`,
`pruneStaleTransportationSaveState`/`validateTransportationReferences:426`).
This prune-vs-reject split is deliberate and tested: a dangling active incident loads as ended
history (`save-v9:497-551`, `transport2-network-store:1124`), while occupancy above capacity,
reservations against missing facilities, empty destination ids, duplicate incident ids,
out-of-range signal `controlType`, non-safe-integer `costEpoch`, string/null numerics and
`1e400` infinities are rejected (`save-v9:460-711`). Restore atomicity is per-system and tested:
a later invalid entry leaves the earlier systems untouched
(`save-v9:713` intersections, `:755` dynamic routing, `:788` parking, `:832` incidents;
commit `206a1b71`). Transaction checkpoint capture/restore covers all four snapshots
(`AuthoritativeTransactionCheckpoint.ts:68-72,124-128`), exercised by
`compound-mutation-rollback.test.ts` (3/3; `docs/TESTING.md:382`).

One accepted semantic to note: derived parking prices are **not** versioned state. The
priced-lots decision (no free lots, metered retail curb) was applied to existing saves by
re-derivation at the next 20-tick sync, with old values loading verbatim until then
(`TransportNetworkStore.ts:605-607` maintainer comment; test
`transport2-network-store:643-685`; documented `docs/SAVE_FORMAT.md:502`). This matches the
"derived values only" precedent but is recorded here because it changes what a loaded save
means for `pricePerTrip` without a new save version (§6, Q6).

### 2.4 Determinism

3R-owned code contains no `Math.random` and no wall clock: crash rolls are a stateless hash of
(seed, tick, edge id) (`TransportNetworkStore.ts:1819-1828`), weather is a deterministic
wet/dry window hash (`transportationWeatherWetness:1402`), and ids are content-derived
(`LegacyRoadNetworkAdapter.ts:53-66`). Iteration over junctions/segments/carriageways/lanes is
sorted (`LegacyRoadNetworkAdapter.ts:214-219`; same pattern across
`TurnMovementBuilder.ts:64-118`, `RoutingTopology.ts:99-211`, `LaneGroupBuilder.ts:22-107`),
and shuffled-input byte-identity is tested (`transport2-scale-determinism:48`).

Caveat: sorting is pervasive `localeCompare` — in every file under
`src/simulation/transportation/` and in `IntersectionSystem.ts` queue/release ordering
(e.g. `:348,620,646-686,994-1083`). That is deterministic within one runtime/ICU locale, but
ordering of ids containing punctuation (`j:legacy:12,4`, `s:legacy:…>…`, vehicle ids) is
theoretically locale-dependent, so cross-environment byte-identity (including Prism hashes
over these snapshots) rests on ICU behaviour rather than code-unit order. Mirrors the
Phase 8 audit's F10. See F6.

### 2.5 Crash chain — where the live behaviour narrows

Two narrowings between the store-level tests and the live city:

- **Pavement condition is inert live.** `generateCrashes` multiplies by
  `conditionFactor = 1 + max(0, 1 − segment.condition)` (`TransportNetworkStore.ts:1807`), but
  the projection sets `condition: 1` on every segment (`LegacyRoadNetworkAdapter.ts:202`), so
  the factor is 1 for every live segment. The test at `transport2-network-store:717-724` pins
  exactly this. Synthetic segments can carry condition < 1, so the store honours the input;
  the live city never supplies it. Roadmap:24 nevertheless claims odds respond to pavement
  condition (F2).
- **Live dispatch can silently drop a crash.** The store records a police/medical service
  request on the incident (tested, `transport2-network-store:739`), but converting that into a
  live service incident is `dispatchCrashResponse` (`SimulationCoreBase.ts:642-672`): it returns
  silently when the segment has no anchor cell (`:649`) or when no occupied building lies
  within `CRASH_RESPONSE_RADIUS_CELLS = 6` of the anchor (`:200,651-663`). A highway crash far
  from buildings therefore cuts capacity with a responder *request* on record but no responder
  ever dispatched, and no test drives the live dispatch path at all (repo-wide search finds no
  `dispatchCrashResponse` test). Roadmap:33 discloses building-targeting; neither the drop nor
  the missing test is disclosed (F1). An unmerged branch `fix/crash-responders-roadway`
  (`b3115adb`, "Route crash responders to the crash segment anchor") addresses the targeting
  half and is not on `main` at this HEAD.

## 3. Gate checklist (roadmap:160)

| Gate item | Status | Evidence |
|---|---|---|
| Design | Partial | Master 3R.1–3R.7 + acceptance list (`...master-design.md:462-546`) and the approved 3R-A spec cover the network-semantics tranche only (`...design.md:7,43`); signals/routing/parking/crash tranches were built from the master bullets. A signal-timing design now exists as the PR #191 plan, unimplemented (F3) |
| Implementation plan | Partial | 3R-A plan (Tasks 1–9) covers only the network tranche; `docs/superpowers/plans/2026-12-15-3r-signal-timing.md` covers the F8 follow-up. Later tranches (dynamic routing, parking, crashes) have no plan docs |
| Tests | PASS | Auditor runs (at `51f05964`; code unchanged by the docs-only PR #196): `transport2-*` 112/112 (types 3, legacy-projection 4, lane-groups 4, turn-movements 9, routing 12, routing-topology 6, network-store 64, compatibility 8, scale-determinism 2); `transport-graph` 3/3, `traffic-simulation` 8/8, `traffic-routing` 7/7, `save-v9` 31/31, `compound-mutation-rollback` 3/3, `transit-integration` 21/21. Full suite inside `verify:fast`: 911/911 |
| Typecheck / lint | PASS | Inside `verify:fast` (below) |
| Build | NOT VERIFIED HERE | `npm run verify`/`build` need Python (atlas step); Python is absent in this environment (`python` → Microsoft Store stub, `py` unrecognized). Not a code assertion failure (F4) |
| Invariants | PASS (scope §2.2) | `transportation-3r-consistent` registered every 100 ticks on the live core only (`SimulationCoreBase.ts:425-437`), validator tested incl. live pass and side-effect freedom (`transport2-network-store:1054-1122`) |
| Save/load/replay | PASS | Exact V10 round-trip and identical continuation after load (`save-v9:333,402`); crash rolls are stateless hashes, so continuation needs no unpersisted RNG state |
| Migration fixtures | Partial | V9→V10 neutral init constructed in-test (`save-v9:354`); no standalone 3R save fixture file (`tests/fixtures/` holds kernel-v7-parity, cpp-migration and prism-* dirs) |
| Corruption | PASS | Prune-then-validate semantics with rejected/accepted cases enumerated (`save-v9:430-883`, §2.3); per-system atomic restores tested |
| Performance budget | PASS (gap F8) | Phase 3R section in `tests/kernel-performance-evidence.md:58-97` (deterministic counts, ceilings, dated informational baseline, 6.0× compatibility/direct investigation ceiling at `:96`); bounds asserted in `tests/transport2-scale-determinism.test.ts:161-190`. Known gap: no A\* expansion counter — topology/output ceilings are the proxy (`kernel-performance-evidence.md:83`) |
| Smoke tests | Partial | No smoke references the traffic-signal tool, the parking-meter select (`GameApp.ts:79,186`), intersection control or crash markers (repo-wide search of `tests/smoke/` finds none); live-core traffic is exercised indirectly via Node tests. Not runnable here (no Python/Chromium) (F4) |
| Documentation | Partial (nits F7) | `ARCHITECTURE.md:259-265`, `SAVE_FORMAT.md:486-508`, roadmap:16-33, `TESTING.md:382,390-394` are current at HEAD (PR #196 swept the V11-envelope and pricing wording); residual nits in F7 |
| Verification evidence | PASS | `npm run verify:fast` at base `208d7b4b` (before this audit file): exit 0 — cpp ledger/guard, format:check, lint, policy, architecture, both typechecks, `npm test` 911/911, assets:policy pass |

## 4. Prioritised follow-ups (one worker each)

- F1 (P1, crash dispatch): Give `dispatchCrashResponse` (`SimulationCoreBase.ts:642-672`) a
  defined outcome when no occupied building is within 6 cells or the segment has no anchor —
  dispatch to the segment anchor node/junction instead of silently returning (`:649,663`), or
  record the drop where acceptance can see it. Land or supersede the unmerged
  `fix/crash-responders-roadway` branch (`b3115adb`) rather than leaving a third behaviour in
  flight. Tests: live-core case in `tests/transport2-network-store.test.ts` (crash near a
  building → police/medical service incident exists; crash with no building in radius → the
  decided fallback), replacing the store-only responder assertion at `:726-744`.
- F2 (P1, pavement-condition claim): Reconcile roadmap:24/master 3R.7 with the inert live
  factor. Either wire segment condition from an authoritative wear source into the projection
  (`LegacyRoadNetworkAdapter.ts:202` hardcodes 1; note this adds persisted/derived state —
  assess save impact under AGENTS.md rule 4), or correct the roadmap wording and keep the
  pinning test (`transport2-network-store:717-724`) as the recorded decision. Silence is the
  only unacceptable option: the claim is currently false for every live city.
- F3 (P2, signal timing): Implement `docs/superpowers/plans/2026-12-15-3r-signal-timing.md`:
  replace the hardcoded 80-tick cycle (`IntersectionSystem.ts:327`) with per-junction timing
  carried in `IntersectionControlSnapshot`, defaulting bit-identically to today, in a new save
  version per the plan's constraint (`:15`), with the plan's phase-table and migration tests.
  Player UI for timing (and per-street curb regulation, roadmap:32) remains a separate
  follow-up after the read-only Inspector line.
- F4 (P2, build/smokes): On a Python+Chromium machine run `npm run verify` and
  `verify:full`; extend `tests/smoke/phase3_smoke.py` to switch a ≥3-road junction with the
  traffic-signal tool (`GameApp.ts:79`) and assert `intersectionControlAt` flips, and to set
  `[data-testid="parking-meter-rate"]` (`GameApp.ts:186`) to 2 and assert
  `transportation3R.parking.meterRateMultiplier == 2` survives save/load. Neither the tool
  nor the meter select is referenced by any current smoke.
- F5 (P2, master-design surface decisions): Decide and record the disposition of the
  type-only surface: (a) tolls — cost `tollPolicyId` (`TransportNetworkTypes.ts:85`) in the
  arc cost (`MovementAwarePathfindingSystem.ts:435-452`) or record tolls as deferred;
  (b) six road classes and non-through lanes — project avenue/expressway/highway and
  bus/bike/parking/reversible/shoulder lanes from future road types, or record
  type-only representability as the accepted 3R scope in `docs/ARCHITECTURE.md:259-265`
  with the existing `transport2-types.test.ts:12` assertion as its test. Either outcome is
  acceptable; an unrecorded one is not, because master 3R.1/3R.2/3R.4 read as promises.
- F6 (P3, sort determinism): Replace `localeCompare` ordering in
  `src/simulation/transportation/*` and the `IntersectionSystem.ts` queue/release sorts
  (`:348,620,646-686,994-1083`) with code-unit comparison, so snapshot identity, queue
  service order and Prism hashes are identical across ICU locales. Existing
  twin/scale/round-trip tests must stay green unchanged (§2.4).
- F7 (P3, docs): Remove the duplicated `## Transportation 3R V10 additions` heading
  (`docs/SAVE_FORMAT.md:486,490`); rewrite the aspirational body of
  `docs/wiki/Transportation-and-Mobility.md:17-27` in implemented terms and fix `:11`
  ("remain current until Transportation Engine 2.0 earns authority") against roadmap:17.
  No code change.
- F8 (P3, perf instrumentation): Close the recorded budget gap
  (`tests/kernel-performance-evidence.md:83`): expose an A\* expansion counter in
  `MovementAwarePathfindingSystem` diagnostics and assert it in
  `transport2-scale-determinism.test.ts` beside the existing ceilings (`:161-190`), or record
  acceptance of the proxy in the evidence file. No wall-clock assertion either way.

## 5. Resolution of the first audit's follow-ups (8622bd4e)

| Prior item | Resolution at HEAD `208d7b4b` |
|---|---|
| F1 `verify:fast` TS-count guard red | Resolved. The offending example is now `.ts.txt`; `verify:fast` passes 911/911 (§3) |
| F2 register a 3R kernel invariant | Resolved (`b3877264`, extended by `6791fc83` stale-reference checks). `transportation-3r-consistent` at `SimulationCoreBase.ts:425-437`; scope §2.2 |
| F3 V10 dangling-reference corruption tests | Resolved (PR #177; `04d4253a`, `206a1b71`). `save-v9:430-883`; prune-vs-reject semantics §2.3 |
| F4 live generalized-cost mode flip | Resolved (`4a6b45c1`, priced lots `f0840b26`). `transport2-network-store:595-641` |
| F5 crash dispatch + weather test | Partially resolved (`c4e53323`): wet>dry rate test (`:698-715`) and condition-inert pin (`:717-724`) landed. Live dispatch test and the no-building drop remain → F1/F2 |
| F6 deterministic performance budget | Resolved (`72848cd6`). `tests/kernel-performance-evidence.md:58-97` + asserted ceilings; residual counter gap → F8 |
| F7 smoke coverage for signal tool / meter | Unresolved → F4 |
| F8 configurable signal timing | Plan written and merged (PR #191); implementation not started → F3 |
| F9 tolls / pavement condition / six classes | Unresolved → F2 (condition) and F5 (tolls, classes, lanes) |

Also landed since the first audit and reflected above: stale-reference pruning on rebuild and
load with `lastSteppedTicks` purge (`e5ebde38`, `e9c5816d`, `8d3ad6c3`), atomic 3R restores
(`206a1b71`), equal-cost topology-swap routing rebuild (`e8b82beb`), crashes ending on
demolished roads (`8e2ea867`), and the PR #196 doc sweep (head-envelope wording, priced-lot
and pruning documentation, Transportation wiki status line).

## 6. Open questions for the product owner

- Q1. Accept 3R now with F1–F8 as follow-ups, or hold acceptance until F1 (crash dispatch)
  and F2 (pavement-condition claim) are closed? The runtime behaviour in both is disclosed
  only in part (roadmap:31-33); the undisclosed halves are the silent responder drop and the
  pavement-condition sentence.
- Q2. Signal timing (F3): is executing the PR #191 plan — including its new save version —
  an acceptance condition for 3R, or accepted post-acceptance work? Roadmap:32 already
  discloses timing as not player-editable, so this is a sequencing decision, not a truthfulness
  one.
- Q3. Master-design surface (F5): are tolls, six playable road classes and non-through lanes
  accepted as type-only representability for 3R ("the routing authority" with a 3-class,
  through-lane live network), or are they deferred scope that should be struck from the
  master 3R.1/3R.2/3R.4 bullets so the design stops reading as a promise? Relatedly, is
  3R.5 trip causality accepted as owned by the mobility/freight systems with 3R as router only?
- Q4. Crash response target: nearest occupied building (current, roadmap:33), the crash
  segment anchor (`fix/crash-responders-roadway`, unmerged), or nearest facility by road
  distance? And when nothing is in radius: dispatch anyway at the anchor, or drop
  (current)? The unmerged branch should be landed, replaced or deleted on this answer.
- Q5. Pavement condition (F2): is condition intended to become live state (road wear feeding
  crash odds, maintenance budgets, inspector display) in a later phase, or is the master
  3R.1 "condition" segment field purely representational until then? The answer decides
  whether F2 is a wiring slice or a wording fix.
- Q6. Derived-price precedent (§2.3): is re-deriving persisted parking prices at the next
  sync — without a save version bump — the accepted pattern for future derived-value changes,
  or should the priced-lots change have been a new save version? This sets the precedent
  F3's save version must follow.
- Q7. Weather (roadmap:31): confirm the deterministic synthetic wet/dry window is the
  accepted 3R.7 "weather" for this phase, with climate coupling deferred to Phase 10, so
  acceptance does not silently import a climate obligation.

## 7. Addendum — F1 and F2 resolved (2026-12-15, branch `fix/3r-crash-dispatch-and-pavement`)

F1 and F2 are closed as follows; F3–F8 are unaffected.

- **F1 resolved (crash dispatch).** Re-verified against `origin/main` (Save V24): the V23
  roadway-target dispatch described in §2.5 is present, but `dispatchCrashResponse` still
  returned silently when the nearest occupied building was more than 6 cells from the crash
  anchor (`nearestOccupiedBuildingAt` radius), when the segment had no anchor cell, or when
  no anchor node existed. The carrier building only carries the incident record — targeted
  jobs travel to the recorded roadway anchor and facility choice uses roadway distance — so
  the lookup is now radius-free (nearest occupied building at any distance; the
  `CRASH_RESPONSE_RADIUS_CELLS` limit is removed). A crash is never silently dropped: when
  no occupied building exists anywhere or there is no roadway anchor, `IncidentSystem`'s new
  `recordUnansweredCrashResponse` records a failed outcome in the existing persisted
  outcomes list (no new save state); when no station, vehicle or route can take the job, the
  existing `waiting` job is retried on the 10-tick service-loop cadence and resolves as failed when its pruned crash
  record cancels it — a bounded wait (at most `min(6, 1 + floor(segments/40))` active crashes,
  records pruned after their duration plus the 300-tick crash history). Evidence: live-core
  tests (seed 33, far crash at tick 2095, anchor 7 cells from the nearest occupied building)
  asserting exactly one targeted incident/job per crash id and save -> load -> continue
  equality, plus a live zero-occupied-building crash pinning the recorded unanswered
  outcome, unit tests for the unanswered outcome and the radius-free lookup with its
  code-unit tie-break (`tests/transport2-network-store.test.ts`,
  `tests/service-incidents.test.ts`), and forged-`incidentOutcomes` load rejection
  (`tests/save-v9.test.ts`). The stale `fix/crash-responders-roadway` branch note is
  superseded by the merged V23 dispatch and is left untouched.
- **F2 resolved (pavement-condition claim).** Re-checked: no road-condition or road-wear
  value exists anywhere in the simulation (only the segment model's `condition` field, which
  the legacy projection always sets to 1), so there was nothing to wire without new persisted
  state. Per the product-owner decision for this follow-up, no state was added: the roadmap
  and the Transportation wiki now state that pavement condition is modelled in the crash
  formula but fed a constant until road wear is simulated, and wiring road wear is listed as
  future work. The store-level pinning test (`transport2-network-store.test.ts`, condition
  inert live) remains as the recorded decision. `conditionFactor` behaviour for synthetic
  segments is unchanged.
