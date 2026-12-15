# Phase 3R Acceptance Audit — Transportation Engine 2.0

Audit date: 2026-12-15. Branch: `docs/3r-acceptance-audit` from HEAD `c19cb7d5`.
Scope: evidence audit only; no `src/` or `tests/` files were changed.
Sources: roadmap `docs/wiki/Current-Status-and-Roadmap.md:16-33,158-160`;
master design `docs/superpowers/specs/2026-08-24-civic-foundry-2.0-master-design.md:458-547`
(3R.1–3R.7); 3R-A spec/plan `2026-08-25-transportation-engine-2.0-network-semantics-design.md`
and `2026-08-25-...-network-semantics.md`; `docs/ARCHITECTURE.md:243-247`.

Note on sources: the only transportation spec/plan pair is the 3R-A tranche, which explicitly
excludes signals, dynamic rerouting, parking and crashes (design:43). The later capabilities
live in the master-design bullets and were implemented folded into
`TransportNetworkStore.ts` / `MovementAwarePathfindingSystem.ts` ("file count frozen" fold
comments, e.g. `TransportNetworkStore.ts:489,1223`). There is no separate 3R-B/C/D spec or plan.

## Verdict: accept with listed follow-ups

The roadmap's 3R claims (roadmap:19-25) are implemented with meaningful tests, and the full
Node suite passes (744/744, below). Acceptance should be conditional on closing the gate
items in §3 — most urgently the currently-red `verify:fast` at HEAD (unrelated to 3R code)
and the missing 3R kernel invariant / performance budget. Several master-design extras
(3R.3 signal timing config, tolls, playable six-class roads, non-through lanes) are
type-representable only; the roadmap already discloses the player-facing gaps
(roadmap:29-33). Statuses: PROVEN = code + meaningful behavioural test;
PARTIAL = code present but test weak/absent, or only part of the promised surface;
MISSING = no implementing code.

## 1. Capability evidence

| Capability | Status | Implementing code | Test evidence |
|---|---|---|---|
| Lane network projected from roads (3R.1/3R.2 core) | PROVEN | `LegacyRoadNetworkAdapter.ts:78-115,133-227` (stable IDs, directional carriageways, source-cell speed/capacity); `TransportNetworkStore.ts:163,331` validator+store; `LaneGroupBuilder.ts:57` | `transport2-legacy-projection` (stable identities:18, capacity conservation:37, source asymmetry:58); `transport2-lane-groups` conserve:31; `transport2-network-store` validator:78-125; `transport2-scale-determinism` 10k cells:89 |
| Six road classes; bus/bike/parking/reversible/shoulder lanes; vehicle permissions in live network (3R.1/3R.2 surface) | PARTIAL | Types only: `TransportNetworkTypes.ts:3,19-62`. Live `RoadType` has 3 classes (`src/data/roads.ts:1`); projection emits only `through` lanes with `ALL_VEHICLE_PERMISSIONS` (`LegacyRoadNetworkAdapter.ts:96-97`) and movements `allowed:true` (`TurnMovementBuilder.ts:110-111`) | `transport2-types` six classes:12 (type-level); synthetic only: closed parking/shoulder excluded (`transport2-lane-groups:47`), bus-only shortcut (`transport2-routing:165`). Avenue/expressway/highway are never produced by any road |
| Turn movements | PROVEN | `TurnMovementBuilder.ts:61-119` (u-turns omitted:94, penalties:52-58); effective permissions `:121-145`; store restriction mutations `TransportNetworkStore.ts:374-392` | `transport2-turn-movements`: 12 movements:38, classification:47, no fabricated u-turn:64, bounded permissions:72; prohibited-left detour `transport2-routing:117`; topology removal `transport2-routing-topology:76` |
| Stop/signal intersection control with movement queues (3R.3) | PARTIAL | `IntersectionSystem.ts:361` control system; default warrant signal-if-arterial `:435-446`; fixed 80-tick phases, protected/permissive `:320-324,448-479`; movement queues+service credits `:481-612,626-716`; live wiring via `MovementAwareIntersectionAdapter:814` (`SimulationCoreBase.ts:289-310`) | `transport2-turn-movements`: stop queues:234, signal phases:268, throughput acceptance:294 (local run logged stop=30 signal=71), round-trip:324; live facade `transport2-compatibility:152,170`. Gap vs master 3R.3: no cycle/offset/pedestrian/adaptive config — cycle is hardcoded (`IntersectionSystem.ts:320`); roadmap:32 discloses timing is not player-editable |
| Dynamic routing with cost epoch (3R.4) | PARTIAL | `MovementAwarePathfindingSystem.ts:58,382`; epoch increments only on state-signature change `:402-412`; arc cost = travel+congestion+incident, blocked carriageway/movement `:426-443`; runtime recompute+fingerprint `TransportNetworkStore.ts:1418-1492`; topology-revision cache clear `:75-86` | `transport2-routing`: cache keys:237, dynamic reacts to congestion/restrictions/incidents:387; runtime incident diversion `transport2-network-store:197`; live-core requests>0 `traffic-simulation.test.ts:159`. Gap: `tollPolicyId` is type-only (`TransportNetworkTypes.ts:85`), never costed — master 3R.4 tolls MISSING |
| Generalized cost, car vs transit (3R.4/3R.5 interface) | PARTIAL | `GeneralizedTravelCostSystem` `MovementAwarePathfindingSystem.ts:269-298`; live car branch (parking search+price+fuel, unavailable when full) and transit branch (wait/access/transfers/fare) `SimulationCoreBase.ts:1096-1135` | Unit breakdown `transport2-routing:434`; scarcity raises car cost via test-built lambda `transport2-network-store:326-350`. No live-core test asserts a mode flip when parking fills; `traffic-routing.test.ts:204` stubs `reserveCarTrip` instead of using live parking |
| Trip causality (3R.5) | PARTIAL | Not a 3R-runtime deliverable: trips originate in mobility/freight/service systems; 3R only routes them (`SimulationCoreBase.ts:466-490`, `prepareTransportationRouting`) | Live city routes through 3R router (`traffic-simulation.test.ts:155-161`). No 3R-specific causality test; causality behaviour belongs to the pre-existing mobility/freight suites |
| Parking inventory 3R.6 | PROVEN | `deriveParkingFacilities` curb/lot/garage, regulation+price by zone/intensity/frontage `TransportNetworkStore.ts:603-655`; reservations, occupancy, search penalty `1+2·ratio` `:804-903`; live lifecycle dwell/sweep/20-tick sync `SimulationCoreBase.ts:478,497-525,528-552`; citywide meter rate `:569-577` | `transport2-network-store`: inventory:289, managed sync:301, dwell+scarcity:326; capacity conservation `transport2-routing:500`; live persist+continue `save-v9.test.ts:402-428`. Known gap (roadmap:32): per-street curb regulation is derived, not player-editable; urgency is therefore the missing live mode-flip test above |
| Crash generation 3R.7 | PARTIAL | `generateCrashes` `TransportNetworkStore.ts:1610-1714` — volume×speed²×geometry×control×weather probability `:1664-1678`, severity profiles cut capacity/close severe segments `:1288-1317`, blocked in routing `:1451-1458`; responder request via incidents `:1707`; live dispatch to nearest occupied building within 6 cells, else silently none `SimulationCoreBase.ts:580-610` | `transport2-network-store`: deterministic/volume/speed/control:352, capacity/responders/cap/expiry:363. Weaknesses: weather test asserts only that wetness ∈ {0,>0.5} occurs (:359-360), not a crash-rate effect; pavement `conditionFactor` (:1668) is inert live because projection always sets `condition:1` (`LegacyRoadNetworkAdapter.ts:202`); `dispatchCrashResponse` has no direct test |
| Save V10 carried forward | PROVEN | `src/save/saveV9.ts:274-335` serialize/hydrate + reference validation `:337-399+`; chained V10→V20 in `src/save/save.ts:58`; network rebuilt from roads on load (docs `SAVE_FORMAT.md:441`) | `save-v9.test.ts`: V20 envelope round-trips 3R exactly:333, V9 neutral migration:354, signal+meter persist:374, live crash/parking continue 400 ticks identically:402-428; transaction rollback `compound-mutation-rollback.test.ts:110` (capture/restore `AuthoritativeTransactionCheckpoint.ts:68-72,123-127`). Gap: no corruption test injects a dangling 3R reference (see F3) |

## 2. Gate checklist (roadmap:160)

| Gate item | Status | Evidence |
|---|---|---|
| Design | PARTIAL | Master 3R.1–3R.7 (`...master-design.md:462-546`) + approved 3R-A spec (2026-08-25:5). No separate design docs for the signal/routing/parking/crash tranches |
| Implementation plan | PARTIAL | 3R-A plan Tasks 1–9 (`2026-08-25-...md:57-670`) covers only the network-semantics tranche; later tranches have no plan doc |
| Tests | PASS | Focused `transport2-*` (9 files): 61/61 pass. Full `npm test`: 744/744 pass |
| Typecheck | PASS | `npm run typecheck` and `typecheck:tests`: exit 0 |
| Lint | PASS | `npm run lint`: 0 errors, 62 warnings (pre-existing, repo-wide) |
| Build | NOT VERIFIED HERE | `npm run build` could not complete in this environment: Python not found, atlas step exit 9009. Not a code assertion failure; needs a Python-equipped run |
| Invariants | PARTIAL | Store-level invariants enforced+tested (`validateTransportAuthority`, `transport2-network-store:62-125`). No 3R kernel invariant is registered: only `kernel-clock-valid` (`SimulationKernel.ts:53`), `world-foundation-dimensions` (`SimulationCoreBase.ts:397`), `real-estate-units-and-ledger`, `households-match-housing`, `urban-fabric-live-references` (`SimulationCore.ts:146,167,172`) |
| Save/load/replay | PASS | Round-trip + 400-tick identical continuation (`save-v9.test.ts:402-428`); crash rolls are stateless hash (`TransportNetworkStore.ts:1259-1276`), so continuation does not depend on unpersisted RNG state |
| Migration fixtures | PARTIAL | V9→V10 neutral init tested (`save-v9.test.ts:354`); V10 carried to V20 (`save.ts:58`). No standalone fixture file and no V10 dangling-reference corruption test; `tests/fixtures/` holds only kernel-v7-parity + cpp-migration |
| Performance budget | PARTIAL | Complexity evidence exists: 10k-cell diagnostics, unchanged-revision reuse (`transport2-scale-determinism:89-165`). No budget/threshold is recorded anywhere: the scale test only logs ms (local run: physical 310 ms, direct V7 200 ms, compatibility 808 ms, ratio 4.03) and asserts no bound. `tests/kernel-performance-evidence.md` is Phase 0A only (title:1); `tests/world-performance.test.ts` covers 1R, not 3R tick/routing cost |
| Smoke tests | PARTIAL | Live-core traffic is exercised indirectly (`phase3_smoke.py:83-110` vehicles>0, congestion overlay; `phase5/6` rebuild graph). No smoke references the signal tool, parking-meter select (`src/app/GameApp.ts:79,186`), intersection control, or crash markers |
| Documentation updates | PASS | `ARCHITECTURE.md:243-247`, `SAVE_FORMAT.md:430-448`, roadmap:16-33, `README.md:56` |
| Verification evidence | FAIL (unrelated to 3R) | `npm run verify:fast` at HEAD `c19cb7d5` fails at step 3, `cpp:ts-count:guard`: baseline 326 vs current 327 tracked TS files, new path `.opencode/skills/systematic-debugging/condition-based-waiting-example.ts` (added in HEAD commit). Chain stopped there. Run individually: ledger verify pass, guard test 5/5 pass, `format:check`/`policy:check`/`architecture:check`/`assets:policy` pass, lint/typecheck/tests pass (above) |

## 3. Prioritised follow-ups (one worker each)

- F1 (P0, gate): Fix the `verify:fast` TS-count guard. Decide where
  `.opencode/skills/systematic-debugging/condition-based-waiting-example.ts` belongs
  (exclude `.opencode/` from the count in `scripts/cpp/check-ts-rewrite-monotonic.mjs`,
  or raise the ledger baseline in `docs/cpp/TS_REWRITE_LEDGER.json`).
  Done when `npm run verify:fast` passes the guard step.
- F2 (P1, invariants): Register a 3R kernel invariant in
  `src/simulation/core/SimulationCoreBase.ts` (next to `:397`): every parking facility
  has `occupied <= capacity` and every reservation references an existing facility;
  every queued movement exists in the current network snapshot. Test: new cases in
  `tests/transport2-network-store.test.ts` asserting the check throws on a corrupted
  authority and passes on a live `SimulationCore`.
- F3 (P1, save corruption): Add V10 dangling-reference tests in `tests/save-v9.test.ts`
  mirroring the V11 forged-record pattern (`:457-459`): clone a V20 save, corrupt
  `transportation3R.intersections.controls[0].junctionId` /
  `queues[0].movementId` / a `dynamicRouting` carriageway key, assert `hydrateCore`
  throws `/V10 .*missing/`. Exercises `saveV9.ts:337-399`.
- F4 (P1, generalized cost e2e): In `tests/transport2-network-store.test.ts` (live
  `SimulationCore` block, cf. `save-v9.test.ts:402` fixture): saturate a destination's
  parking, step, and assert car trips to it are refused/unmet while transit still
  serves — replacing the stubbed assertion in `traffic-routing.test.ts:204`.
- F5 (P1, crash dispatch): (a) Test `SimulationCoreBase.ts:580-610` live dispatch in
  `tests/save-v9.test.ts`: after a generated crash near a building, a police/medical
  service incident exists. (b) Decide the no-building-within-6-cells case (`:601`
  silently drops): dispatch to the segment anchor node instead, or document the drop.
  (c) In `tests/transport2-network-store.test.ts:352`, assert wet-window crash counts
  exceed dry-window counts under identical load (weather factor `:1642`), not just
  wetness range.
- F6 (P2, perf budget): Record a 3R budget in `tests/kernel-performance-evidence.md`
  (new section): diagnostics bounds already asserted in
  `transport2-scale-determinism.test.ts:107-116`, plus a recorded local baseline and an
  accepted compatibility/direct ratio ceiling (local run 4.03). No wall-clock assertion;
  assert diagnostics only, per the 3R-A plan's scale gate.
- F7 (P2, smoke): Extend `tests/smoke/phase3_smoke.py`: use the traffic-signal tool
  (`GameApp.ts:79`) on a ≥3-road junction and assert `intersectionControlAt` flips;
  set `[data-testid="parking-meter-rate"]` (`GameApp.ts:186`) to `2` and assert
  `transportation3R.parking.meterRateMultiplier == 2` survives save/load.
- F8 (P2, signal timing): Make the signal cycle configurable: replace hardcoded
  `SIGNAL_CYCLE_TICKS` (`IntersectionSystem.ts:320`) with per-junction or citywide
  config carried in `IntersectionControlSnapshot` (`:294-318`) and the save;
  test in `tests/transport2-turn-movements.test.ts` that a custom cycle shifts phase
  permissions. Player UI for timing/per-street curb regulation (roadmap:32) is a
  separate follow-up.
- F9 (P3, master-design surface decisions): (a) Tolls: cost `tollPolicyId`
  (`TransportNetworkTypes.ts:85`) in `DynamicRoutingSystem` arc cost
  (`MovementAwarePathfindingSystem.ts:426-443`) + test in `transport2-routing.test.ts`.
  (b) Pavement condition: either wire segment wear (projections hardcode
  `condition:1`, `LegacyRoadNetworkAdapter.ts:202`) or drop the claim at
  `TransportNetworkStore.ts:1606`. (c) Six classes/non-through lanes: either project
  them from future road types or record type-only representability as accepted in
  `docs/ARCHITECTURE.md:243-247` with a `transport2-types.test.ts` assertion.
