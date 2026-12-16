# Phase 4R Acceptance Audit — Civic Institutions

Audit date: 2026-12-15. Branch: `docs/4r-acceptance-audit` from HEAD `8a49874a`.
Scope: evidence audit only; no `src/` or `tests/` files were changed.
Sources: roadmap `docs/wiki/Current-Status-and-Roadmap.md:44-64,158-160`;
master design `docs/superpowers/specs/2026-08-24-civic-foundry-2.0-master-design.md:548-596`
(4R.1–4R.5); `docs/ARCHITECTURE.md:237-241`; `docs/SAVE_FORMAT.md:389-424`;
implementation commits `3cc8c8eb` (4R.1+V11), `8d4099fb` (4R.2/4R.3), `1a32c885` (4R.4),
`24ca46d6` (rollback), `04983607` (4R.5), merge `2084901b`.

Note on sources: there is no 4R-specific spec or plan under `docs/superpowers/`
(a search for `CivicInstitutionSystem`/4R.1–4R.5 hits only the master-design bullets).
All concrete numbers (3/shift, 240 ticks, 150,000, 60%, 6/tick, 24/32) exist only in the
roadmap bullets and the code. Implementation is folded into existing files
(`ServiceFacilitySystem.ts:182` "folded here; the TypeScript file count is frozen").

## Verdict: accept with listed follow-ups

The roadmap's 4R claims (roadmap:47-59) are implemented in the live core with meaningful
tests, and `npm run verify:fast` passes at HEAD (full suite 744/744, §2). Acceptance should
be conditional on the gate items in §2 — most importantly the missing 4R kernel invariant
and performance budget, the unverified build/smokes on this machine, and several exact
numbers that are code-present but only weakly asserted (§1, §3). Statuses:
PROVEN = code + meaningful behavioural test; PARTIAL = code present but test weak/absent,
or only part of the promised surface; MISSING = no implementing code.

Doc/code number disagreements found (details in §1/§3):

- "Current" Save V11 does not exist at HEAD: `serializeCore` writes V20
  (`src/save/save.ts:54-61`, `saveV9.ts:860-876`, version `0.20.0-households`).
  Stale claims: `README.md:54`, `SAVE_FORMAT.md:529,535,544`, `docs/TESTING.md:335`,
  and the UI flashes "Saved V11"/"Loaded V11" while writing V20 (`src/app/GameApp.ts:178,616,639`,
  encoded by `tests/audit-hardening.test.ts:120-125`). Roadmap:59 / `ARCHITECTURE.md:237-239`
  are accurate as descriptions of the V11 *layer*, now carried inside V20.
- Fleet rule: roadmap:50 "takes half its vehicles off" vs code `ceil(fleetSize/2)`
  (`ServiceFacilitySystem.ts:472`) — a hospital (3) loses 2, a clinic (1) loses its only ambulance.
- School seats: roadmap:57 implies 24 design seats/classroom crowded up to 32, but
  effective capacity is `teachers * 32 * conditionFactor` (`:482`), i.e. 160 seats for a
  fully staffed school with 120 design seats (`src/data/services.ts:43`); the test encodes 160.
- Opening crew: roadmap:48 describes hiring per shift, but a newly placed facility instantly
  gets `ceil(required/2)` staff (`:319-327,366-374`) before any shift. Disclosed in
  `SAVE_FORMAT.md:420`, not in the roadmap bullet.
- Recovery scope: roadmap:55 "each unit restocks at base" vs garbage department recovery
  forced to 0 (`:566`); waste trucks keep the legacy loading model (`:555-556`).
- Roadmap internal tension: :56 (linked waste chain) vs :64 ("waste routing is still on
  the legacy formulas") — generation/collection/dispatch routing are legacy
  (`WasteCollectionSystem.ts:73-101`); processing/transfer is new (`ServiceFacilitySystem.ts:596-636`).

## 1. Capability evidence

| Capability | Status | Implementing code | Test evidence |
|---|---|---|---|
| Per-facility staff headcount, building condition, fleet condition (4R.1) | PROVEN | Records `ServiceFacilitySystem.ts:185-193`; derived view `:460-506`; snapshot/restore `:769-868` | `service-core-integration`: capacity/vehicles scale:166; hiring/maintenance:183 |
| Hiring ≤3 per 25-tick shift toward funding×ability-to-pay target, from unemployed + commuter allowance of half required staff | PARTIAL | Shift gate `:277,417-418`; `MAX_HIRES_PER_SHIFT=3` `:278`; target `req*funding*paying` clamped 1.25× `:427`; pool = unemployed − total civic staff `:421`; regional room `ceil(req*0.5)-staff` `:430-431`; attrition 1/shift above target `:435-436` | Multi-shift only: 0 unemployed stays at opening 6, 500 fills to 12, 150% funding →15 (`service-core-integration:186-192`). No single-shift delta test, and no test hiring from below the opening crew on commuters alone (code would give +3/shift from 0) |
| Capacity, vehicles in service, dispatch turnaround from staffing+condition; no staff ⇒ no service | PROVEN | `effectiveness = staffingRatio*(0.5+0.5*condition/100)` `:464-465`; capacity `:477`; department effectiveness (floor 0.35) `:535`; live wiring `SimulationCoreBase.ts:311-312`; legacy oracle keeps funding formula `LegacySimulationCoreBase.ts:629-630` | `service-core-integration:166-181` (0 staff ⇒ capacity 0, vehicles 0, none available); turnaround rises with staffing `:204-225`; fiscal shortfall cuts capacity `:63-76` |
| Each vehicle needs a crew; fleet below 40% condition takes half the fleet off | PARTIAL | Crew `max(1,floor(req/(fleet+1)))`, `crewed=floor(staff/crew)` `:470-471`; below 40 out-of-service `ceil(fleet/2)` `:285,472` | Crew: 4 staff ⇒ 1 engine, 12 ⇒ 2 (`:174-179,217-218`). 40% rule: only fire (fleet 2) after 200 underfunded shifts, asserted weakly as `<2` and `fleetCondition<40` (`:199-200`); no boundary (39 vs 40) or odd-fleet test |
| Maintenance wear under under-funding | PROVEN | Per shift: condition −0.6 + 0.75·funding·paying, fleet −0.8 + same maintenance `:282-284,438-442` | `service-core-integration:194-201` (200 shifts at 50% funding: condition <90, fleet <40); exact rates are code-only |
| Dispatch assigns only idle crewed units; no double-booking | PROVEN | `availableVehicleIds` idle+unassigned `ServiceVehicleSystem.ts:157-167`; `dispatchVehicle` rechecks `:169-184`; dispatch picks `available[0]` `ServiceDispatchSystem.ts:96-110` | `service-core-integration:204-225` (unique vehicle ids across assigned jobs, count ≤ crewed vehicles) |
| Hospitals: 80 beds, 40 staff, 3 ambulances, joining clinics in healthcare | PROVEN | `src/data/services.ts:36-40` (clinic 20/14/1 at `:31-35`); tool `ToolController.ts:13,24`, `GameApp.ts:89` | `service-core-integration:227-237` (department, physicalCapacity 80, fleetSize 3) |
| Ambulance return hands patient to intake; walk-ins each shift ∝ residents | PARTIAL | Hand-off on completed medical job `SimulationCoreBase.ts:674-682`; `admitAmbulancePatient` `ServiceFacilitySystem.ts:676-683`; walk-ins `0.003/resident/shift`, shared by physical beds `:685-705`, called from shift `:446` | Direct admit (`:267-288`) and walk-in count 2000 residents ⇒ 6 (`:291-298`) proven. Live hand-off *wiring* not isolated: no test completes a `medical_response` job; the seeded-city `admitted>=1` (`save-v9.test.ts:497`) could be walk-ins |
| Staffed beds, FCFS waiting, untreated departure after 240 ticks | PARTIAL | Beds = `floor(effectiveCapacity)` `:720,751`; queue processed in arrival order `:716-739`; `waited>=240` ⇒ turned away `:732-735`, `MAX_INTAKE_WAIT_TICKS=240` `:306` | Beds/queue/240 proven (`:267-288`: 25 patients, 20 beds, 5 wait, turned away at 240). FCFS *ordering* across distinct arrival groups is not asserted |
| Long waits cut healthcare outcome by up to half | PARTIAL | `healthcareOutcomeFactor = 1-0.5*clamp(recentWait/120)` `:309,764-767`; live score multiplication `SimulationCoreBase.ts:685-687` | Only `factor()<1` after waits (`service-core-integration:277-278`); exact 0.5 at recentWait ≥120 and the live-score wiring are untested |
| Severity-first dispatch chain (4R.4) | PROVEN | Triage sort severity↓, createdTick↑, id↑ `ServiceDispatchSystem.ts:36-39,82-84`; enabled live `SimulationCoreBase.ts:313`; route+scene+return legs pre-existing | `service-core-integration:325-333` (one engine ⇒ severe call dispatched first) |
| Scene time grows with severity, shrinks with crew; unit restocks scaled by crew and fleet condition before rebooking | PARTIAL | Scene: base×(0.6+0.8·severity)/crew `:554-561`; recovery `turnaround/crew/fleetFactor` `:564-571` (garbage 0, `:566`); `recovering` state `ServiceVehicleSystem.ts:242-249,397-410`, preserved across fleet sync `:122-127` and saves | Severity+crew scene scaling and recovery across save proven (`:335-362`). Fleet-condition effect on recovery is formula-only (no isolated test); garbage exemption undocumented in roadmap |
| Waste: truck unloads at own depot/recycling center, processes only own queue at staffed rate | PROVEN | Deliver `ServiceFacilitySystem.ts:573-579`; per-facility processing at `effectiveCapacity*efficiency` `:596-619`; live policy `SimulationCoreBase.ts:314-318`, `WasteCollectionSystem.ts:35-46,103-129` | `service-core-integration:376-392` (unstaffed depot processes 0, staffed processes 30, backlog counts intake) |
| Finite landfill 150,000; recycling diverts 60%, residue hauled 6/tick to depot with most room | PROVEN | `LANDFILL_VOLUME=150_000` `:297`; `RECYCLING_RECOVERY_SHARE=0.6` `:298`; `TRANSFER_HAUL_PER_TICK=6` `:300,628`; most-room destination `:638-651` | `service-core-integration:394-410` (50 ⇒ 30 recycled, residue 20−6 hauled tick 1, fully transferred ≤10 ticks, piles up with no landfill) |
| Full depot hauls new intake to other depots; nowhere to go ⇒ stays in backlog | PARTIAL | Full-depot (`landfillUsed>=volume`) intake joins outbound haul `:623-633`; no destination ⇒ intake/residue retained `:626-627` | Full→other depot proven with exact 6/tick (`:412-424`). "Nowhere to go" proven only for recycling residue alone (`:406-409`), not for a full depot alone |
| Classrooms per 24 design seats, teacher per classroom, crowding to 32 lowers quality scaling education score | PARTIAL | `DESIGN_CLASS_SIZE=24`, `MAX_CLASS_SIZE=32` `:287-288`; classrooms/teachers/seats `:478-483`; quality `1-0.25*crowding` `:542-548`; score wiring `EducationSystem.ts:95-100`, `SimulationCoreBase.ts:689-694` | Seats/teachers/quality proven in isolation (`:251-265`, incl. capacity 160 at full staff). No live test asserts `educationSnapshot` drops with crowding (twins with same enrollment, different staff) |
| Facility inspector shows staff, condition, vehicles in service, bottleneck, job queue | PARTIAL | `src/ui/Inspector.ts:307-324` (staffing, capacity, vehicles+restocking, building/fleet condition, `Bottleneck:` `:321`, open/waiting jobs `:323`) plus beds/classrooms/landfill lines `:19-42` | `service-presentation.test.ts:75-86` asserts staffing/capacity/vehicles/open-jobs lines only; bottleneck, condition and institution lines are unasserted |
| Save V11 seeds pre-4R facilities fully staffed; round-trip/continuation/corruption; rollback | PARTIAL | `SaveV11`/`serializeCoreV11`/`hydrateCoreV11` `saveV9.ts:448-493` (seed `:474-478,:398-409`); restore validation `ServiceFacilitySystem.ts:793-868` (validate-then-commit `:855-867`); carried in V20 `save.ts:54-61`; checkpoint capture/restore `AuthoritativeTransactionCheckpoint.ts:74,122` | Round-trip exact + 120-tick identical continuation (`save-v9.test.ts:443-455`), V10→V11 fully-staffed migration (`:462-475`), live intake/waste continuation +200 ticks (`:480-517`), rollback (`compound-mutation-rollback.test.ts:96-113`). Corruption via hydrate: only staff=−1 (`save-v9:457-459`) and non-healthcare stay (`:514-516`); unknown/duplicate/condition>100/waste-overflow/`recentWait>240` are code-only (one unit-level restore throw, `:424`) |
| Master-design surface beyond roadmap (4R.1 per-facility budget/queue/catchment; 4R.3 graduation; 4R.4 non-medical transport/clearance; 4R.5 treatment/transfer vehicles) | PARTIAL | Department funding % + fiscal ratio (no per-facility budget) `ServiceFacilitySystem.ts:425-427`; queues are per-department jobs / per-facility only for health+waste; catchment pre-existing accessibility; patient transport only for medical (`SimulationCoreBase.ts:674-682`); waste transfers are accounting hauls, no vehicle entity (`:620-634`); pooled legacy queue still drained `WasteCollectionSystem.ts:131-142` | Graduation/attainment MISSING (roadmap:64 discloses); civic staff excluded from employment stats disclosed roadmap:63 (`EmploymentSystem` derives from firms; civic pool only subtracted at `:421`) |

## 2. Gate checklist (roadmap:158-160)

| Gate item | Status | Evidence |
|---|---|---|
| Design | PARTIAL | Master bullets only (`...master-design.md:548-596`); no 4R-specific design doc |
| Implementation plan | MISSING | No 4R plan under `docs/superpowers/plans/`; scope lives in commit messages `3cc8c8eb, 8d4099fb, 1a32c885, 04983607` |
| Tests | PASS | Focused run: `service-core-integration + save-v9 + compound-mutation-rollback + service-presentation` 42/42 pass. Full suite in `verify:fast`: 744/744 pass |
| Typecheck | PASS | `npm run typecheck` + `typecheck:tests` exit 0 (inside `verify:fast`) |
| Lint | PASS | `npm run lint`: 0 errors, 62 warnings (pre-existing, repo-wide) |
| Build | NOT VERIFIED HERE | Python is not installed on this machine (`python` → Microsoft Store stub, `py` unrecognized), so the production build (atlas step) and Python smokes cannot run here. Needs a Python-equipped run; no build claim is made |
| Invariants | MISSING | No 4R kernel invariant is registered. Existing: `kernel-clock-valid` (`SimulationKernel.ts:53-56`), `world-foundation-dimensions` (`SimulationCoreBase.ts:397-408`), `real-estate-units-and-ledger`, `households-match-housing`, `urban-fabric-live-references` (`SimulationCore.ts:146,167,172`) |
| Save/load/replay | PASS | Exact round-trip and identical continuation after load, incl. live intake/waste (`save-v9.test.ts:443-455,480-517`); failed-tick rollback of civic state (`compound-mutation-rollback.test.ts:96-113`) |
| Migration fixtures | PARTIAL | V10→V11 migration constructed in-test (`save-v9.test.ts:462-475`); pre-intake V11 (absent `healthcare`/`waste`) loads empty (`:510-513`); hydration validates before committing (`ServiceFacilitySystem.ts:793-868`). No standalone V11 fixture file (`tests/fixtures/` holds only kernel-v7-parity + cpp-migration) |
| Performance budget | PARTIAL | Derived-view cache exists (`ServiceFacilitySystem.ts:333-336,388-396,450-458`) and commit `24ca46d6` claims no measurable checkpoint cost on a seeded 1,500-tick city, but no 4R budget/threshold or recorded measurements exist in the repo (`tests/kernel-performance-evidence.md` is Phase 0A only, title :1) |
| Smoke tests | PARTIAL | `tests/smoke/phase4_smoke.py` exercises live services generically (6 facilities, vehicles, jobs, funding :71-72,104-125) but asserts no 4R surface (no hospital tool, `civicInstitutions`, inspector bottleneck) and carries stale pre-4R labels (`Save V4` :46,139,155 vs current button text `GameApp.ts:178`). Not runnable here (no Python/Chromium environment) |
| Documentation updates | PARTIAL | Roadmap:44-64, `ARCHITECTURE.md:237-241`, `SAVE_FORMAT.md:389-424`, `TESTING.md:333-354`, `README.md:31`. Stale "current V11" claims listed under Verdict |
| Verification evidence | PASS | `npm run verify:fast` on branch `docs/4r-acceptance-audit` @ `8a49874a`: all steps pass (ledger/guard 5, parity 6, authority 7, format, lint 0 errors, policy, architecture, typecheck×2, tests 744/744, assets policy) |

## 3. Prioritised follow-ups (one worker each)

- F1 (P1, docs/UI stale V11): Replace "current Save V11" claims with the V20 default
  (V11 as carried layer): `README.md:54`, `docs/SAVE_FORMAT.md:529,535,544`,
  `docs/TESTING.md:335`; derive the save-button/flash version from the serializer instead
  of hardcoding V11 in `src/app/GameApp.ts:178,616,639`. Update the encoding test
  `tests/audit-hardening.test.ts:120-125` to assert the V20 presentation.
- F2 (P1, invariants): Register a `civic-institutions` kernel invariant next to
  `SimulationCoreBase.ts:397`: every record references a placed facility, staff is a
  non-negative integer, conditions ∈ [0,100], occupied beds ≤ staffed beds per facility,
  `landfillUsed ≤ 150,000`, and no vehicle is assigned to two jobs. Factor the check as a
  pure snapshot validator in `ServiceFacilitySystem.ts` (restore already validates most of
  this at `:793-854`) so it is unit-testable; test in `tests/service-core-integration.test.ts`
  that the invariant id is registered and passes on a live core after shifts/intake/waste.
- F3 (P1, exact-number tests): In `tests/service-core-integration.test.ts` add: (a) from
  staff 0, one shift with 0 unemployed ⇒ +3 (commuter hiring below opening crew);
  (b) fleetCondition 39 vs 40 exact `vehiclesInService` for fire (2) and hospital (3);
  (c) snapshot with `recentWaitTicks=120` ⇒ `healthcareOutcomeFactor()==0.5`;
  (d) two waiting groups with different arrival ticks competing for 1 bed ⇒ earlier group admitted.
- F4 (P1, live-wiring tests): In `tests/service-core-integration.test.ts` (4R.4 block pattern):
  (a) complete a `medical_response` job via a clinic and assert `waitingPatients` increases by 1
  (isolates `SimulationCoreBase.ts:674-682` from walk-ins);
  (b) twin schools with equal enrollment but different staff ⇒ crowded twin's live
  `educationSnapshot.educationServiceRatio` is lower (isolates `EducationSystem.ts:98-100` wiring).
- F5 (P1, save corruption): In `tests/save-v9.test.ts` add forged-V20 cases through
  `hydrateCore` (mirroring `:457-459,514-516`): unknown facility, duplicate record,
  condition 101, waste `landfillUsed=150001`, waste record on a non-waste facility,
  `recentWaitTicks>240` — each must throw, exercising `ServiceFacilitySystem.ts:793-854`.
- F6 (P2, performance budget): Add a 4R section to `tests/kernel-performance-evidence.md`:
  recorded baseline for view-cache behaviour (assert cached view identity between shifts —
  functions, not wall-clock — in `tests/service-core-integration.test.ts`) and for checkpoint
  capture cost, replacing the unrecorded claim in commit `24ca46d6` with dated local numbers.
- F7 (P2, build/smoke): On a Python+Chromium machine, run `npm run build` and
  `tests/smoke/phase4_smoke.py`; fix its stale `Save V4` labels (:46,139,155) or retire it,
  and add one smoke assertion placing a hospital via the `service-hospital` tool and checking
  the inspector shows staff/bottleneck lines (`Inspector.ts:317-321`).
- F8 (P2, semantics decisions): Decide and then document-or-fix: odd-fleet `ceil(half)`
  (`ServiceFacilitySystem.ts:472`), school baseline capacity 160 vs 120 design (`:482`),
  instant opening crew (`:319-327`), garbage recovery exemption (`:566`). Amend roadmap
  :48,50,55,57 to match the decision; encode the decision in `tests/service-core-integration.test.ts`.
- F9 (P3, disclosed master gaps): Separate slices, already disclosed at roadmap:63-64:
  (a) count civic staff in employment statistics (`EmploymentSystem` + `SimulationCoreBase.ts:668`
  pool hand-off); (b) graduation/attainment tracking; (c) per-facility operating budget /
  queue / catchment records if master 4R.1 (`...master-design.md:560-563`) is taken literally.

## Resolution addendum (2026-12-15, branch `fix/4r-audit-followups`)

Most P1 items had already landed on current main (Save V24) before this branch; each was
re-verified there (`service-core-integration` + `audit-hardening` 57/57 and `save-v9` 37/37
passing) and is recorded resolved below rather than reimplemented. No save version changed.

| Finding | Outcome | Commits |
|---|---|---|
| F1 (P1, stale V11 labels) | Resolved earlier: save button title and Saved/Loaded flashes derive the version from the save object; docs point at `serializeCore` as the authority with V11 as a carried layer | `a2ff46a5` (PR #168) |
| F2 (P1, kernel invariant) | Resolved earlier: `civic-institutions-consistent` registered live-only, pure `validateCivicInstitutions` validator, per-rule rejection tests. Two deliberate non-bounds documented in `docs/ARCHITECTURE.md`: occupied beds are not bounded by staffed beds (patients stay until release tick; overstaffing can exceed physical beds) and enrollment is not bounded by current classrooms (stale-evaluation fix `d1516a79`; ARCHITECTURE wording corrected on this branch) | `c0670efc`, `d1516a79` (PR #174); docs `12deb232` |
| F3 (P1, exact numbers) | Resolved earlier: +3 commuter hire from staff 0 on one shift, fleet 39 vs 40 exact counts for fleets 1/2/3, `recentWaitTicks=120` ⇒ factor exactly 0.5, FCFS by arrival tick across waiting groups, 240-tick departure boundary | `75e35690` (PR #169), `daf3c6db`, `0cb25ba7` (PR #173) |
| F4 (P1, live wiring) | Resolved earlier: completed `medical_response` job raises clinic `waitingPatients` by exactly 1 on a zero-resident core; twin schools at equal enrollment/effectiveness show the crowded twin's live education ratio at exactly 3/4 | `fd5a31b5` (PR #183) |
| F5 (P1, save corruption) | Resolved earlier: forged current-envelope cases (unknown/duplicate record, condition 101, fractional staff, landfill 150001, waste/healthcare records on wrong departments, waits >240, string/null numerics) each throw with the live core unchanged; live restore atomicity pinned | `746d2e51` (PR #183) |
| F6 (P2, performance budget) | View-cache budget resolved earlier (`27fd2e34`, PR #187). Checkpoint-capture half closed on this branch: capture copies one civic record per facility, computes no derived views over 100 captures, restore returns the snapshot exactly; bound + dated timing baseline recorded in `tests/kernel-performance-evidence.md` | `27fd2e34`; `9538e0c5` |
| F7 (P2, build/smoke) | Smoke updated on this branch (`6592de7f`): stale `Save V4`/`PHASE IV` labels replaced with version-derived assertions (phase6 pattern), hospital placed via `service-hospital`, inspector staffing/bottleneck lines asserted. **Still unverified by execution**: no Python/Chromium on the working machine (same gap as §2); needs one run on a Python+Chromium host, which also covers the `npm run build` check | `6592de7f` |
| F8 (P2, semantics) | Decisions taken and documented in the roadmap 4R entry: odd fleet loses `floor(fleet/2)` so a clinic keeps its ambulance (`0cb25ba7`); school capacity is 32 per staffed classroom (160 at full staffing for 120 design seats) with 24 design seats per classroom; new facilities open with a half-strength crew; garbage trucks are exempt from base recovery and keep the legacy loading model (pinned by test and stated in the roadmap on this branch, the only F8 item still open at branch start) | `20ea9b2f`, `0cb25ba7`; `9538e0c5` |
| F9 (P3, master gaps) | Skipped by design: separate future slices, already disclosed as roadmap known gaps (civic staff in employment statistics, graduation/attainment, literal per-facility budget/queue/catchment). No behaviour invented for them here | — |
