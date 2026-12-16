# Phase 8 Acceptance Audit — Households & People (slices 1–2)

Audit date: 2026-12-15. Branch: `docs/phase8-acceptance-audit` from `origin/main` HEAD `91740513`.
Scope: evidence audit only; no `src/` or `tests/` files were changed (throwaway probes under `.tmp/` were run and deleted).
Slices audited: slice 1 households and people, Save V20, commit `1bc1a6b9`; slice 2 life cycle,
Save V21, PR #165 merge `167add8b`, commit `dd622a58`. Both layers are now carried inside the current
V22 envelope (`src/save/save.ts:58-65`, game version `0.22.0-construction-ledger`).
Sources: roadmap `docs/wiki/Current-Status-and-Roadmap.md:117-130` (Phase 8 section and gate at `:160`);
master design `docs/superpowers/specs/2026-08-24-civic-foundry-2.0-master-design.md:836-856` (Phase 8 umbrella);
`docs/ARCHITECTURE.md:191-208`; `docs/SAVE_FORMAT.md:32-93`; `docs/TESTING.md:199-230`.
Implementation is concentrated in `src/simulation/population/PopulationSystem.ts` (the legacy aggregate
`PopulationSystem` at `:3-28`, with `HouseholdRegistry` appended from `:31` and folded into the same file),
constants in `src/data/economy.ts:311-385`, kernel wiring in `src/simulation/core/SimulationCore.ts:151-192`
and `SimulationCoreBase.ts:241-242,910-954`, housing write-back in
`src/simulation/housing/HousingRelocationSystem.ts:398-418`, save layers in `src/save/saveV9.ts:941-1025`.
Note on sources: there is no per-slice Phase 8 spec or plan under `docs/superpowers/` on this HEAD; the
concrete numbers (type mixes, yearly life-cycle rates, cadences) exist only in the roadmap bullets, the
master-design umbrella, and the code. Statuses: PROVEN = code + meaningful behavioural test;
PARTIAL = code present but a gate is bypassable/weak or only part of the promised surface;
MISSING = no implementing code. File keys for tests below are `tests/city-foundation.test.ts` (registry
unit tests) and `tests/economy-integration.test.ts` (live-city tests) unless stated.

## Verdict: accept with listed follow-ups

Every roadmap claim for slices 1–2 (roadmap:120-123) is implemented in the live core with a behavioural
test, and `npm run verify:fast` passes at the base HEAD (907/907, §3). A 20,000-tick twin run and a
400-month registry run show no material floating-point drift (§2.2). Acceptance should be conditional on
the gate items in §3 — most importantly the birth-forfeiture semantics in a saturated city (§2.3, F1),
the missing cross-reference validation on household saves (§2.5, F2), the untested rollback of populated
household state (F3), and the absent performance budget (F6). The aggregate `PopulationSystem` remains
the population authority and households are derived followers plus one write-back path; the roadmap
already discloses this (`roadmap:127`, `ARCHITECTURE.md:208`), so it is not held against these slices.

Doc/code disagreements found (details in §1/§2):

- "Members always equal the housed residents" (roadmap:120) is exact for *housed* residents, but housed
  can be less than `PopulationSystem.population` when residents are unplaced; the kernel invariant checks
  households against housed only (`SimulationCore.ts:187-192`), never against the aggregate count (§2.6).
- Births "only where a home has room" (roadmap:122) understates the code: accrual beyond one whole
  birth per month that cannot happen is *discarded*, not deferred (`PopulationSystem.ts:286-288`), and in
  a saturated city births never happen at all because the legacy month tick refills the vacancy before the
  life-cycle room check (§2.3; probe: 0 births in 20,000 live ticks while 7 deaths occurred).
- `ARCHITECTURE.md:199` ("Births beyond room are then left to the existing capacity clamp") is stale
  against the room-fit scaling in `PopulationSystem.ts:218-233`.
- Graduations are only counted (`PopulationSystem.ts:254`); the education derivation is fixed band shares
  (`:388-389`), so graduating changes no reported attainment. The roadmap wording ("Graduations are
  counted", roadmap:122) is accurate, but the master design's schooling/graduation surface
  (master:847-848) is not yet behaviour.
- Household money is registry-local: `settleMonth` creates/destroys savings and debt with no posting to
  the property ledger or treasury (`PopulationSystem.ts:337-355`), so there are two unlinked money
  representations for households (§2.4). No doc claims a ledger tie; this must be decided before later
  slices let demographics drive demand (master:856).
- `SAVE_FORMAT.md` repeats the "Households V20 additions" heading (`:64` and `:68`), and
  `TESTING.md:229` still says the live test "round-trips as V20" where the test now asserts the V22
  envelope (`economy-integration.test.ts:1947,1975`). Cosmetic; see F9.

## 1. Capability evidence

| Capability | Status | Implementing code | Test evidence |
|---|---|---|---|
| Weighted household cohorts: seven types, each income band's own mix (8.1) | PROVEN | Types and mixes `economy.ts:312,326-342`; resident shares derived from mix×size `PopulationSystem.ts:82-86`; arrivals create all seven types per placement `:313-331` | `city-foundation:154-171` (shares sum to 1, per-type people = 10×share, starting savings) |
| Households follow housing placements every tick; members equal housed residents | PROVEN | Kernel system `households.registry` cadence 1 `SimulationCore.ts:151-158`; `reconcileHouseholds` `SimulationCoreBase.ts:916-919`; proportional shrink / band-mix arrival `PopulationSystem.ts:139-151`; identity skip when placements array unchanged `:121-123` | `city-foundation:173-190` (halving scales every cohort, emptied building leaves); live `economy-integration:1931-1937`; probe §2.2 max \|people−housed\| = 1.4e-14 over 20,000 ticks |
| People derived by age group, education and activity (school/work/looking/retired) | PROVEN (derived, not stored) | Fixed membership by type `economy.ts:328-336`; `summary` `PopulationSystem.ts:370-416` (education = band shares `:388-389`, status from legacy employment rate `SimulationCoreBase.ts:910-914`) | `city-foundation:164-171` (age and status partitions sum to people; employed = laborForce×rate) |
| Households keep cars by income | PARTIAL | Derived only in `summary`: adults/youth/seniors capped at 2 per household × band car ownership `PopulationSystem.ts:396`, supplied via `peopleSummary` `SimulationCoreBase.ts:951-954`; no per-cohort car state | `city-foundation:170` asserts only 0 < vehicles ≤ 2×households |
| Monthly income, living costs, housing costs; save or borrow (8.1) | PROVEN (registry-local money, §2.4) | `settleMonth` `PopulationSystem.ts:337-355`; income rules `:92-98` + `economy.ts:352-358`; wiring charges posted rent (renter) or owner cost `SimulationCoreBase.ts:921-933` | `city-foundation:192-212` (savings drain then debt at 0 employment, debt repaid first, pension = 60%) |
| Life-cycle moves that keep headcount: coming of age, retirement, children leaving home (8.2) | PROVEN | `lifeCycleMonth` tail `PopulationSystem.ts:253-269`; rates `economy.ts:370-374,384` | `city-foundation:222-237` (20-person city: headcount kept, cameOfAge exact, leavers get reduced savings). Note §2.3: later moves in a month are computed on post-shift weights, not start-of-month weights |
| Births and deaths in whole people, only where a home has room, fractions carried (8.2) | PARTIAL | Citywide accrual + carried fraction `PopulationSystem.ts:203-233,279-288`; room fit per building/tenure `:218-230`; `advanceLifeCycle` applies the same net to housing and population `SimulationCoreBase.ts:939-949` | `city-foundation:239-262` (whole totals, people change by births−deaths, no-room ⇒ 0 births). PARTIAL: accrual beyond 1/month is forfeited, tiny cities pin at carried = 1 with no events ever (`:279-288`), and the saturated live city recorded 0 births in 20,000 ticks (probe §2.2–2.3); per-home changes are fractional (single-parent births add 1.5 per shifted household, `:241-242`) |
| Graduations counted (8.2) | PARTIAL | Flow counter youth×studentShare×month÷studyYears `PopulationSystem.ts:254`; shown in panel `LandHousingPanel.ts:65` | `city-foundation:230` asserts > 0 only. No effect on education derivation (`:388-389`) |
| Housing placements and aggregate population change with births/deaths, same whole number | PROVEN | `HousingRelocationSystem.adjustResidents` `HousingRelocationSystem.ts:398-413` (throws on unknown placement / below zero); `population.restore(pop + net)` `SimulationCoreBase.ts:945-948` | `city-foundation:264-271` (in-place adjust, both throws); live `economy-integration:1963-1970` (whole births/deaths, households still match housing after 4,100 ticks) |
| Panel shows life events; panel and inspector show households/people; UI read-only | PROVEN | `LandHousingPanel.ts:49-68` (Households, age, activity, education, Life events `:64-66`, money); `Inspector.ts:211-220`; controller passes `peopleSummary()` `LandHousingUiController.ts:84` | `economy-integration:1941-1944,1971-1972` (inspector line, panel substrings). No UI writes to the registry (search of `src/ui/`); `householdsIn` returns frozen copies `PopulationSystem.ts:366` |
| Determinism: sorted iteration, no wall clock / unseeded randomness | PROVEN | No `Math.random`, `Date.now` or kernel RNG draw in `PopulationSystem.ts`; births/deaths are arithmetic accrual with carried fractions (`:279-288`), not seeded draws. Sorted cohort keys in reconcile/settle/people/summary/snapshot (`:133,139,338,360,381,420`), sorted homes (`:197-201`), fixed `HOUSEHOLD_TYPES` order in arrivals (`:316`) | Twin live cores stepped 20,000 ticks produce byte-identical `serializeCore` JSON (probe §2.2); save→load→continue deep-equal at 300 ticks (`economy-integration:1948-1951`) and 600 ticks (`:1976-1979`). Caveat: `localeCompare` sorts at `:201,225,366` mixed with code-unit `.sort()` — same-runtime deterministic, theoretical cross-locale variance (F10) |
| Single authority: households/people vs aggregate `PopulationSystem` | PARTIAL (disclosed) | Aggregate still authoritative: legacy month tick updates it by attractiveness/capacity (`LegacySimulationCoreBase.ts:790,1015-1018`) and housing placements are forced to sum to it (`HousingRelocationSystem.ts:330-332,705-706`); households follow the *housed* subset; the only household write-back is the life-cycle net (`SimulationCoreBase.ts:946-947`). Kernel invariant ties households↔housed only (`SimulationCore.ts:175-192`) | Live test asserts households = housed (`economy-integration:1935-1939`), never households = population. Roadmap:127 and `ARCHITECTURE.md:208` disclose the deferred authority transfer. Population is therefore represented three ways (aggregate count, placements incl. unplaced, cohorts) kept in lockstep by construction, not counted independently — but only the households↔housed link is a registered invariant (§2.6) |
| Save V20: households field, migration forms households from placed residents | PARTIAL | `saveV9.ts:941-984` (serialize `:949-959`; older saves migrate via `reconcileHouseholds` after V19 hydrate `:966-969`); intrinsic restore validation `PopulationSystem.ts:426-449` | Migration `economy-integration:1953-1955`; snapshot round-trip `city-foundation:205-206`. PARTIAL for corruption: cross-reference/mismatch forgeries are accepted through `hydrateCore` (probe §2.5) |
| Save V21: carried fractions + life-event totals, migration invents none | PARTIAL | `saveV9.ts:986-1025`; defaults carried 0 / totals 0 / tick −1 `PopulationSystem.ts:113-115`; `restoreLifeCycle` `:298-311` | `economy-integration:1981-1984` (V20 migration births = 0; null `householdLifeCycle` rejected); forged carried/negative at unit level `city-foundation:258-261`. PARTIAL: totals have no upper bound and no cross-check (§2.5) |
| Transaction checkpoint covers new state | PARTIAL | Capture `AuthoritativeTransactionCheckpoint.ts:83-84`, restore `:155-156` (added by both slice commits) | No populated-state rollback test: `compound-mutation-rollback.test.ts:96-113` deep-equals `serializeCore` but at tick 26 on a core with no residences (households empty, cadence-50 passes never ran); the V9-serialize rollback tests (`:57-95`) predate the field (F3) |

## 2. Conservation and integrity

### 2.1 Headcount conservation by construction

The headcount-keeping moves preserve people per home exactly (weights aside): young_single → single
(1→1), single → senior_single (1→1), couple → senior_couple (2→2), family → couple + 2 young_single
(4 = 2+2), single_parent → single + 1.5 young_single (2.5 = 1+1.5)
(`PopulationSystem.ts:253-269`, sizes `economy.ts:328-336`). Births add exactly the children of the
households shifted (couple→family +2, single→single_parent +1.5, `:240-242`); deaths subtract exactly
one senior per shifted senior household (`:246-248`, counted in people at `:208` and shifted as
households). Per home, `bornHere − diedHere` is returned as the placement change (`:251`), and
`advanceLifeCycle` applies that same net to housing placements and to the aggregate population before
reconciling households back to placements (`SimulationCoreBase.ts:945-948`), so the three
representations cannot diverge through the life cycle itself.

### 2.2 Long-run drift measurement (auditor probes, deleted after use)

Live probe: the seed-77 boundary-connected fixture city (`economy-integration.test.ts:7-17` shape),
twins stepped 20,000 ticks each, sampled every 1,000 ticks. The city saturates at population 28
(capacity 28, unplaced 0 throughout). Final state: population = housed = households people = 28;
births 0, deaths 7, graduations 5.26, retirements 9.27, leftHome 8.03, cameOfAge 8.58; 42 cohorts
throughout, minimum cohort weight 0.00609, no cohort below 1e-6. Max |people − housed| over the run
1.42e-14; max |(housed+unplaced) − population| 7.11e-15; births/deaths integer error ≤ 1.78e-15.
The two twins' `serializeCore` JSON is byte-identical at 20,000 ticks, and a save taken at 20,000
ticks continued 600 ticks identically to the uninterrupted core. Both cores together took ~55 s
(~1.4 ms/tick/core on this 28-resident city; informational only, §3 performance).

Registry probe: four synthetic homes, 7,000 residents, 400 monthly `lifeCycleMonth` + `settleMonth`
passes (20,000 ticks) with unlimited room, applying each month's returned changes to the allocations
and reconciling. Result: people 8891.000000 = allocations 8891.000000; births 3469 (3468.9999999999995),
deaths 1578, graduations 1946.58, retirements 1953.44, leftHome 3624.60, cameOfAge 3178.09. Max
|people − allocations| over 400 months 8.19e-12; births/deaths integer error ≤ 3.18e-12; 28 cohorts,
minimum weight 7.84, all savings/debt safe integers. A no-room variant (3,000 residents, room always 0)
recorded births 0 and deaths 723 over 400 months with `carriedBirths` pinned at 1.

Floating-point drift is therefore negligible at any observed scale. The residual sources are all
bounded and local: the 1e-9 absolute reconcile epsilon (`PopulationSystem.ts:143-150`), the ≤1e-12
cohort deletion in `shift` (`:161`), and the 1e-9 negative clamp in `adjustResidents`
(`HousingRelocationSystem.ts:409-410`). Money blending rounds to integer cents per merge
(`PopulationSystem.ts:174-175,327-328`), a <0.5¢/merge wobble that is not a population drift and has
no ledger to drift against (§2.4).

### 2.3 Forfeiture and ordering (structural, not floating-point)

- **Carried cap.** `settleCarried` clamps the carry to at most 1 (`PopulationSystem.ts:287`): expected
  events beyond one whole person per month that do not happen (no room) are discarded, not deferred.
  `SAVE_FORMAT.md:57` ("the fraction carries to the next month") is exact only for the sub-1 residue
  when events do happen.
- **Tiny-city trap.** `eventMultiple` returns 0 when `floor(carried+expected)/expected` exceeds the
  guard (150 for both births and deaths at current rates, `:279-283`), and the carry then pins at 1:
  a city whose expected monthly births (or senior deaths) is below ~1/150 of the guard scale never
  records that event. The 20-person unit test asserts the no-event month (`city-foundation:227`)
  without noting the city can *never* event.
- **Saturated-city birth starvation.** On a month tick the legacy system runs first
  (`SimulationCore.ts:167-174` registers `households.life-cycle` after `legacy-v7-city`): the legacy
  tick refills population toward capacity and reconciles housing (`LegacySimulationCoreBase.ts:790,1015-1025`)
  before `advanceLifeCycle` measures room (capacity − assigned), so at capacity room is always 0.
  Deaths free a vacancy that the next month tick's aggregate refill occupies before births are
  measured. Probe consequence: 0 births in 20,000 ticks (carriedBirths = 1.0000 from ~tick 3,000 on)
  while the aggregate update kept population at 28. Natural increase thus cannot occur in a full city;
  growth is exclusively the aggregate attractiveness update. This is consistent with the roadmap's
  deferred-authority disclosure but not with any reader's expectation of "births happen where there is
  room" in a city that is full only because of same-tick refill ordering.
- **Within-month cascades.** Births/deaths are computed from start-of-month weights (`:203-214`), but
  coming-of-age uses the post-birth/death youth weight, retirement includes singles created by
  coming-of-age this month, and children leaving home includes families/single-parents created by
  births this month (`:253-265`). Second-order at the given rates, but the ordering is a semantics
  decision currently encoded only by statement order (F5).

### 2.4 Money integrity

Per-household savings/debt are integer cents: the monthly net is rounded (`:342`), arrival/shift
blends are weighted averages rounded to cents (`:174-175,327-328`), and restore requires non-negative
safe integers (`:428-441`). There is no conservation tie to anything else: `settleMonth` adjusts
cohort balances with no counterpart posting, arrivals are created with starting savings (`:89,323`),
and summary savings/debt (`:397-399`) are display aggregates. In particular the rent a renter cohort
"pays" in the registry is not the rent the 7R ledger collects from the `households` account, and the
two are never reconciled. The docs do not claim otherwise; F7 asks to pin this explicitly before
household money is allowed to drive behaviour.

### 2.5 Save validation and atomicity — exact scope

Atomicity is good where it exists. `HouseholdRegistry.restore` builds a local Map and assigns only at
the end (`:432-448`); `restoreLifeCycle` likewise (`:304-310`). The V20/V21 hydrators build a fresh
candidate core and strip the new field before delegating (`saveV9.ts:976-983,1017-1024`), so a throw
discards the candidate and cannot half-commit a pre-existing core (the hydrate API never mutates one).
Checkpoint restore is sequential in-place (`AuthoritativeTransactionCheckpoint.ts:155-156` among many
others) but its inputs come from a live registry snapshot, so it is infallible in practice.
`adjustResidents` is atomic (assignment after the map, `HousingRelocationSystem.ts:405-412`); the
life-cycle write-back as a whole relies on kernel checkpoint rollback if `adjustResidents` throws
after `lifeCycleMonth` has already mutated the registry (`SimulationCoreBase.ts:943-948`).

Validation is intrinsic only. Probe through `hydrateCore` on a genuine V22 save (stepped 600 ticks,
population 10, 42 cohorts): **accepted** — a cohort whose buildingId does not exist; a cohort weight
tripled (people no longer match placed residents); empty cohorts while residents are housed;
`totals.births = 1e15`. All four re-serialize verbatim if saved before any tick, and all self-heal on
the next ticks because `households.registry` reconciles to placements every tick (probe: after
`step(60)` people = housed again). **Rejected** — negative/zero cohort weight, unknown type, negative
savings, duplicate cohort, negative `formedHouseholds`, negative life totals, carried > 1,
`lastMonthTick` < −1, non-object `households`, null `householdLifeCycle`. The accepted forged
cohorts' savings/debt do persist through the healing reconcile (scaling preserves per-household
money), so a forged save can rewrite household balance sheets undetectably. Covering tests today:
unit-level forged type/savings/duplicate (`city-foundation:207-212`), forged carried/negative
(`:258-261`), and envelope-level only for `households = []` / `householdLifeCycle = null`
(`economy-integration:1956-1957,1983-1984`). `restore` also accepts any non-empty building string
(`:434`) and unbounded finite weights/totals (`:438,443`; `restoreLifeCycle` `:300`).

One local atomicity nit: `reconcile` records `reconciledWith` before validating residents
(`:122-126`), so a throw leaves the identity marked — harmless inside a kernel tick (rollback nulls
it via `restore`, `:446`), wrong for a direct caller retrying the same array.

### 2.6 Kernel invariant — exact scope

Registered `households-match-housing`, cadence 50 ticks (`SimulationCore.ts:175-179`). The check is
exactly one citywide sum: |households.people() − housed allocations| ≤ 1e-6 × max(1, housed)
(`:187-192`). It does **not** check per-building agreement (offsetting misplacements across buildings
would pass), households against the aggregate population, cohort weight/money validity, or any
life-cycle state. Those are carried by construction (reconcile), by housing's own conservation throw
(`HousingRelocationSystem.ts:330-332`, at housing-reconcile cadence, not a registered invariant), and
by restore-time validation. This is materially narrower than the slice-1 commit's "members always
equal the housed residents" if read per building.

## 3. Gate checklist (roadmap:160)

| Gate item | Status | Evidence |
|---|---|---|
| Design | PARTIAL | Master Phase 8 umbrella (master:836-856) + roadmap:117-130; no per-slice spec on this HEAD |
| Implementation plan | MISSING | No Phase 8 slice plan under `docs/superpowers/plans/` on this HEAD; scope lives in commit messages `1bc1a6b9`, `dd622a58` and SAVE_FORMAT/TESTING sections |
| Tests | PASS | Auditor runs: `city-foundation + compound-mutation-rollback` 14/14; `economy-integration` 66/66 (incl. 8.1 live `:1931`, 8.2 live `:1963`). Full suite inside `verify:fast`: 907/907 |
| Typecheck / lint | PASS | Inside `verify:fast` (below) |
| Build | NOT VERIFIED HERE | `npm run verify`/`build` need Python (atlas step); Python is not installed in this environment (`python` → Microsoft Store stub, `py` unrecognized). Not a code assertion failure |
| Invariants | PARTIAL | `households-match-housing` registered and passing every 50 ticks (`SimulationCore.ts:175-192`), scope limited to §2.6 |
| Save/load/replay | PASS | Round-trip deep-equal and identical continuation after load: 300 ticks (`economy-integration:1946-1951`), 600 ticks after 4,100 (`:1974-1979`); probe save@20,000 + 600 identical |
| Migration fixtures | PARTIAL | V19→V20 and V20→V21 migrations constructed in-test from live-core serializes (`economy-integration:1953-1955,1981-1982`); no standalone Phase 8 save fixture file (`tests/fixtures/` holds kernel-v7-parity, cpp-migration and prism-* dirs) |
| Corruption | PARTIAL | Intrinsic validators tested at unit level and two envelope cases; cross-reference/total-mismatch forgeries accepted through `hydrateCore` (probe §2.5, F2) |
| Transaction checkpoint | PARTIAL | Both snapshots captured/restored (`AuthoritativeTransactionCheckpoint.ts:83-84,155-156`); no test forces failure on a tick where finance/life-cycle ran over populated cohorts (F3) |
| Performance budget | MISSING | No Phase 8 section in `tests/kernel-performance-evidence.md` (sections are Phase 0A `:1`, 3R `:58`, 4R `:98`, 7R `:134`). Mitigations: no-copy `allocationsView` + identity skip (`PopulationSystem.ts:122`), cadence-1 reconcile. Unbudgeted costs: full cohort-key sort per reconcile/settle/people/summary (`:133,338,360,381`), `householdsIn` scans all cohorts per inspector render (`:366`). Probe timing (informational, twin 2×20,000 ticks ≈ 55 s on a 28-resident city) is not a budget (F6) |
| Smoke tests | PARTIAL | `phase6_smoke.py:120,155` and `urban_fabric_smoke.py:133` assert only saveVersion/gameVersion 22; no smoke references households, the housing panel life-events row, or the inspector household lines. Not runnable here (no Python/Chromium), see F8 |
| Documentation | PARTIAL (nits §Verdict) | `ARCHITECTURE.md:191-208`, `SAVE_FORMAT.md:32-93`, `TESTING.md:199-230`, roadmap:117-130, Glossary Save V20/V21/cohort entries (`Glossary.md:73-79`) |
| Verification evidence | PASS | `npm run verify:fast` at base `91740513` (before this audit file): exit 0 — cpp ledger/guard/parity/authority, format:check, lint, policy, architecture, both typechecks, `npm test` 907/907 pass, assets:policy pass |

## 4. Prioritised follow-ups (one worker each)

- F1 (P1, birth semantics): Decide and fix birth forfeiture/starvation (§2.3). Options, worker's choice
  with the decision recorded in `docs/SAVE_FORMAT.md`: (a) measure room before the legacy refill on
  month ticks (reorder `households.life-cycle` or compute room from pre-refill placements in
  `advanceLifeCycle`, `SimulationCoreBase.ts:939-949`); (b) persist an uncapped birth backlog —
  note this changes the meaning of the V21 `carriedBirths` field (restore bound at
  `PopulationSystem.ts:306`), so assess whether a new save version is required under AGENTS.md rule 4.
  Tests: saturated live city (economy fixture at capacity) asserts births > 0 over 400 months bounded
  by deaths + vacancies; registry no-room-then-room case asserts deferred births occur (option b) or
  the documented forfeiture (option a).
- F2 (P1, save corruption): Cross-validate household state at hydration. In `hydrateCoreV20/V21`
  (`saveV9.ts:965-1025`) reject cohorts whose buildingId is absent from the candidate's housing
  allocations, per-allocation cohort people totals mismatching placed residents beyond the invariant
  tolerance, and empty cohorts while housed > 0; bound life-cycle totals in `restoreLifeCycle`
  (`PopulationSystem.ts:298-311`). Tests: forged-V22 cases through `hydrateCore` in
  `tests/economy-integration.test.ts` beside `:1956-1957,1983-1984`, covering the probe's accepted
  list (unknown building, tripled weight, empty cohorts, totals 1e15).
- F3 (P1, rollback test + reconcile nit): Add a populated-household rollback case to
  `tests/compound-mutation-rollback.test.ts`: live city with residents, stepped to a multiple of 50,
  inject a late failure after `households.finance`/life-cycle ran (e.g. wrap `incidents.advance` as
  in `:101-104` on a month tick), assert `serializeCore` deep-equals including `households` and
  `householdLifeCycle`. In the same change, move the `reconciledWith` assignment in
  `PopulationSystem.ts:122-126` after the validation loop.
- F4 (P1, invariant scope): Factor a pure per-building validator (allocations vs cohorts, plus
  housed+unplaced vs population within tolerance) in `PopulationSystem.ts` modelled on 4R's
  `validateCivicInstitutions`; register it in place of the citywide-sum check at
  `SimulationCore.ts:187-192`. Tests: unit cases in `tests/city-foundation.test.ts` (offsetting
  cross-building mismatch throws; matching state passes) and live-core pass in
  `tests/economy-integration.test.ts`.
- F5 (P2, life-cycle ordering semantics): Decide start-of-month vs sequential semantics for
  coming-of-age/retirement/leaving-home (`PopulationSystem.ts:253-265` currently uses post-shift
  weights). Either snapshot all type weights at month start (as births/deaths already do at
  `:203-209`) or pin the cascade with tests: newborn families losing children within the month,
  newly-of-age singles retiring within the month, and the tiny-city carried-pinned-at-1 case (§2.3).
  Files: `PopulationSystem.ts`, `tests/city-foundation.test.ts` (8.2 block `:222-262`).
- F6 (P2, performance budget): Add a Phase 8 section to `tests/kernel-performance-evidence.md`
  following the 3R/4R/7R pattern: deterministic counters via test-side wrappers (reconcile invocations
  that pass the identity skip per 1,000 ticks on the boundary-connected city; cohort-count ceiling
  ≤ 42 × placement keys; sort input sizes), no wall-clock assertion, plus a dated informational
  baseline. Assert in `tests/economy-integration.test.ts` or `tests/city-foundation.test.ts`.
- F7 (P2, household money authority): Pin the §2.4 decision: either document in
  `docs/ARCHITECTURE.md` (Save V20/V21 sections) and `docs/SAVE_FORMAT.md` that household
  savings/debt are registry-local shadow balances never posted to the ledger — with a test in
  `tests/city-foundation.test.ts` asserting `settleMonth` moves no ledger balance — or scope the
  ledger wiring as a separate slice. Documentation-only decision is acceptable; silence is not,
  because master:856 intends demographics to drive demand.
- F8 (P2, build/smokes): On a Python+Chromium machine run `npm run verify` and `verify:full`; extend
  `tests/smoke/phase6_smoke.py` to assert the housing panel shows a Households row and a Life events
  row after stepping, and that `households`/`householdLifeCycle` survive save/load in the raw save.
  Cannot run here: Python absent (§3).
- F9 (P3, docs): Fix the stale wordings: `ARCHITECTURE.md:199` capacity-clamp sentence;
  `SAVE_FORMAT.md:64,68` duplicate heading; `TESTING.md:229` V20→V22 envelope wording; roadmap:120
  "equal the housed residents" clarified against the unplaced case. No code change.
- F10 (P3, sort determinism): Replace `localeCompare` sorts in `PopulationSystem.ts:201,225,366` with
  code-unit comparison (as the file's `.sort()` calls already use), so summation/shift order is
  identical across ICU locales. Test: existing twin/save-continue tests must stay green unchanged.
