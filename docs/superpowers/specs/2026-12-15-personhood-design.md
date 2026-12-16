# Personhood — Individual-Resident Simulation Design

## Status

Design proposal, docs only. Written 2026-12-15 against `origin/main` HEAD
`4f965585495daa6ffc53fd98f53d81789a2f2bb9` on branch
`docs/personhood-design`. No production code, tests, or save versions are
changed by this document. The first-slice implementation plan is
`docs/superpowers/plans/2026-12-15-personhood-p1-derived-read-model.md`.

The product owner has decided Personhood is **GO** (2026-12-15). It was
parked for an owner decision since PR #71 (the Phase 3R Personhood Core
plan) and PR #72 (mislabelled "3R" code) — see `docs/repository/BRANCH_PR_CLASSIFICATION.md`
(PR #71 row: "Preserve until roadmap owner chooses canonical plan"; PR #72
row: "Unknown — requires owner decision… never treat as Transportation 3R").
This spec is that canonical decision's design. §14 reconciles PR #71/#72
line by line; nothing from those branches is merged.

At writing time the current save version is **V26**
(`src/save/save.ts:66-89`: `serializeCore` ends at `serializeCoreV26`,
`hydrateCore` delegates to `hydrateCoreV26`; `gameVersion`
`0.26.0-water-supply` at `src/save/saveV9.ts:1912-1926`). **V27 is reserved
by Phase 9.2 wastewater** (`feature/phase9-2-wastewater`). Personhood's
authoritative slices therefore start at **V28 or later** (§7). Every slice
must still read the then-current version from `serializeCore` at
implementation time and ship `N+1`; do not hard-code numbers beyond the
V27 reservation.

Sources, all verified against the base HEAD:

- Master individual-sim roadmap: `origin/design/full-individual-sim-roadmap`
  (`docs/superpowers/specs/2026-08-25-civic-foundry-individual-sim-master-roadmap-design.md`,
  commit `0dabda11`) — invariants §2, scale §3, data model §4, Phases 3R–12R
  of the Human Simulation Program, Tier A/B/C fidelity §9, save §10,
  performance §11. Its Phase 3R (Personhood Core) is what this spec
  supersedes in sequencing: the roadmap made persons authoritative in one
  step; §3 below splits that into five slices because the current city is
  aggregate and a big-bang cut-over cannot be migration-tested.
- Historical plan PR #71: `origin/plan/phase-3r-personhood-core-final3`
  (`docs/superpowers/plans/2026-08-25-phase-3r-personhood-core.md`, 10 tasks).
- Historical code PR #72: `origin/feature/phase-3r-personhood-core`
  (`src/simulation/people/*`, save V9 envelope `0.9.0-personhood`). Read-only
  evidence only; never merge (§14).
- Authority map: `docs/ARCHITECTURE.md` §Save V20 (`:201-210`), §Save V21
  (`:191-199`), §Phase 8 travel demand (`:212-218`), §Save V26 (`:244-248`).
- Code evidence is cited inline as `path:line` throughout §2 and §5–§11.

## 1. What Personhood requires

Every resident of the detailed city is **one persistent person** with a
stable identity, a date of birth, a life stage, exactly one household
membership, a residence (or unplaced status), employment/education status,
and — from slice P4 — a daily activity plan that is the sole generator of
their routine trips. The historical roadmap states this as invariants the
current aggregate model cannot satisfy (`master-roadmap §2`): one resident
one `PersonId`; population derived from living persons, never an
independently mutable scalar; no synthetic workers, students, travellers,
or household occupancy; life-event conservation. This spec adopts those
invariants **per slice**: P1 proves them as a derived read model, P2 makes
them authoritative, P3–P5 consume them. Nobody may claim the invariants
for a slice before that slice makes them true (§3 states exactly which
invariant each slice earns).

The standing master invariants bind every slice (AGENTS.md rules 1–4):
determinism (sorted iteration, kernel RNG streams, no `Math.random`, no
wall-clock); one authoritative owner per piece of state; explicit integer
conservation (people are integers from P1 onward); inspectable causality
(every count traceable to named persons); save compatibility is deliberate
(§7); tiered fidelity (persons are Tier A; cohort *views* of persons are
Tier B derivations and may exist for dashboards, never as authority).

Non-goals for this program: personality/memory/social-network simulation
(roadmap Phases 5R/7R — P5 notes where they would attach, nothing more);
regional Tier-C population (roadmap Phase 24R, still aggregate by design);
per-tick AI for resting persons (§9 event scheduling is the answer, not a
waiver); renaming or replacing the aggregate `PopulationSystem` scalar in
the frozen V7 oracle, which stays byte-identical forever.

## 2. Current state (evidence at base HEAD)

Today's population is aggregate in three stacked layers, each with its own
authority. Personhood P1–P5 replaces them in order; §4 names the owner at
each stage so no slice creates a second source of truth.

| Fact | Evidence |
|---|---|
| Aggregate scalar `PopulationSystem.population` (integer, floored), grown/shrunk by attractiveness vs residential capacity in whole people per tick step | `src/simulation/population/PopulationSystem.ts:3-29` (`update` `:10-23`) |
| Housing placements are fractional: `HousingCohortAllocation.residents: number` per (building, band, tenure); entrants split by band-profile shares; conservation checked to `1e-6`, not exactly | `src/simulation/housing/HousingRelocationSystem.ts:17-22,224-242,330-332`; `adjustResidents` `:398-413`; `allocationsView()` `:415-418` (live array, replaced never edited) |
| Household cohorts are fractional weights: `HouseholdCohort.households: number` (e.g. a `single_parent` cohort is 1.5 children per household — `HOUSEHOLD_RULES.members` at `src/data/economy.ts:328-336`), money in **integer cents per household** (the registry's one integer discipline today) | `PopulationSystem.ts:37-39,92`; `src/data/economy.ts:326-359` |
| Cohorts follow placements every tick (`households.registry`, cadence 1) via `reconcile` (arrive as band type-mix, leave proportionally); identity skip when the placements array is unchanged | `PopulationSystem.ts:146-187,356-374`; kernel registration `src/simulation/core/SimulationCore.ts:157-164` |
| People, age groups, education, employment status are **derived floats** over cohorts: `peopleSummary()`/`summary()` multiply weights by membership (`1.5` children ⇒ fractional people); status splits by the citywide `employmentRate` scalar | `PopulationSystem.ts:409-468,422-452` (`byAge/byEducation/byStatus` all weighted sums); core facade `SimulationCoreBase.ts:1417-1420` |
| Life cycle is fractional shifts between cohort types monthly (50 ticks = 1 month, 12 months = 600 ticks/year): come-of-age `1/7`/yr, retirement `1/40`/yr, children leave `1/18`/yr; births/deaths accrue citywide into whole people via carried fractions, scaled to building room, then applied back through `HousingRelocationSystem.adjustResidents` + `population.restore` | `PopulationSystem.ts:226-326`; `src/data/economy.ts:366-385`; wiring `SimulationCoreBase.ts:1401-1415`; kernel `SimulationCore.ts:173-180` |
| Invariant `households-match-housing` (50 ticks) already states the conservation law Personhood inherits: per-allocation cohort people == placed residents within `1e-6` relative, housed + unplaced == population | `PopulationSystem.ts:517-579` (`validateHouseholdsAgainstHousing`); registration `SimulationCore.ts:189-193`; `docs/ARCHITECTURE.md:208` |
| Money is registry-local shadow cents, never posted to the property ledger (Phase 8 audit F7) | `PopulationSystem.ts:380-398`; `docs/ARCHITECTURE.md:210` |
| Travel demand (8.x, derived, no save change): cohorts → per-home commute/shopping multipliers, car shares, reduced-mobility shares, quantised `1e-4`, cached on `(cohortRevision, allocationsView identity)` in the live core; trip **weights** move, trip RNG stream and destinations do not | `src/simulation/traffic/TripGenerationSystem.ts:137-250,276-333`; cache `SimulationCoreBase.ts:1207-1245`; `docs/ARCHITECTURE.md:212-218` |
| `PersonTripSystem` is a misnomer today: it wraps aggregate trips 1:1 into "person trip cohorts" with fractional `travelerWeight`; there are no persons in it | `src/simulation/mobility/PersonTripSystem.ts:5-63` (whole file) |
| Labor (6R): transitional `LaborMarketSystem` (half of scalar population × access × utilities, firm-priority greedy) and live `SkilledLaborMarket` (residence pools from placements, band→skill-tier, sector skill-mix jobs apportioned by largest remainder, ≤40-cell commute, substitution). Both recompute a pure clearing each cycle; **no worker↔job assignment exists anywhere** | `src/simulation/economy/LaborMarketSystem.ts:6-21,74-170` (`apportion` `:62-72`) |
| Prism/native: `population` and `households` domains project `{aggregate, cohorts, lifeCycle}` (`projectPopulation`/`projectHouseholds`, cohorts sorted, floats quantised to 6dp, money/ticks integer) | `src/native/ShadowSimulationRunner.ts:115-128,620-707` |
| Checkpoint captures `households` + `householdLifeCycle` last, deliberately after housing restore (`:160-164` comment) | `src/simulation/core/AuthoritativeTransactionCheckpoint.ts:84-85,163-164` |
| Inspector shows weighted households per building (`householdsIn`, `toFixed(1)` people) | `src/ui/Inspector.ts:362-371` |
| Performance law (standing): deterministic work counts, no wall-clock assertions, recorded in `tests/kernel-performance-evidence.md` (Phase 8 household budget: 1,000 reconcile calls, 979 identity-skipped, ≤42 cohorts fixture) | `tests/kernel-performance-evidence.md:184-247` |

Verified absent at base HEAD (repo-wide): no `src/simulation/people/`, no
`src/entities/` (the Phase 0B registry PR #72 was built on never landed on
`main`), no `Person*` type, no person inspector, no per-person employment,
education-enrollment, health, or schedule state anywhere under `src/`.

## 3. Slice split

Five slices, each landed the way recent slices landed (owning-system
change behind the live-core seam, kernel invariant or calibration tests,
checkpoint capture, one new save version with migration where state
becomes authoritative, read-only UI, docs — the `civic-foundry-slice`
checklist). P1 is derived and changes **no authority and no save**; P2 is
the cut-over; P3–P5 rewire consumers one at a time behind the same seam.
The frozen V7 oracle is untouched by every slice.

| Slice | What becomes true | Owner of new state | Save |
|---|---|---|---|
| **P1 — Derived person read model** | Every housed/unplaced resident has a deterministic integer person view (identity, exact age, household grouping, band/tenure, education/status derivations matching today's `peopleSummary` within stated rounding). One person ↔ one slot; counts conserve exactly. Authority unchanged: cohorts still own population. | `PersonReadModel` folded into `PopulationSystem.ts`, no new file; cached in `SimulationCoreBase` beside the travel-demand cache | **No change** (still V26). Derived state is never persisted (travel-demand precedent) |
| **P2 — Persons authoritative** | Persons own household membership and life-cycle events. Population is the count of living resident persons. Cohorts become a Tier-B derived view (re-aggregated from persons for panels/validators). Housing placements become integer counts of persons. | `PersonRegistry` in `PopulationSystem.ts` (replaces `HouseholdRegistry` internals; the class name `households` and its public snapshot shape survive as the derived view during transition) | **V28+** (§7): `persons` + person-households persisted; migration materialises persons from cohorts by P1's exact algorithm |
| **P3 — Employment & commute assignment** | Each employed person references an actual firm job slot. `SkilledLaborMarket`'s aggregate pools are replaced (live core) by person↔job assignment; employment totals reconcile to assignments exactly; firm closure releases named workers | Person employment fields owned by `PersonRegistry`; matching pass owned by `SkilledLaborMarket` in `LaborMarketSystem.ts` | **Next version**: assignment fields persisted (or deterministically re-derivable — Q7 decides; default persist) |
| **P4 — Daily activity plans drive trips** | Each person's routine trips originate from a scheduled activity in their daily plan. `TripGenerationSystem`'s population multipliers and `PersonTripSystem`'s wrapper are replaced by plan execution; OD grouping for vehicle capacity preserves exact traveller counts | Activity-plan templates + due-event buckets owned by `PersonRegistry`; trip emission in `PersonTripSystem.ts`; demand derivation in `TripGenerationSystem.ts` becomes plan-driven | **Next version if plan state persists** (default: plans are hash-derived per (person, day) and not persisted — §5.5) |
| **P5 — Needs, health, education** | Persons own education enrollment (actual school, attainment, skill tier source), health state feeding mortality and 4R patient identity, and basic needs/energy shaping P4 plans | Education/health fields on persons; enrollment owned with `CivicInstitutionSystem` read APIs | **Next version** |

Order rationale: P1 de-risks the two hard problems (fractional→integer
materialisation, §6.2; lazy scale, §9) with zero authority risk. P2 is the
only slice that changes who owns population, so it lands alone with its
own save version and migration tests. P3/P4 each replace one aggregate
consumer whose replacement is independently provable (assignments reconcile;
trips trace to plans). P5 is last because its inputs (skill source, school
destinations, mortality factors) are decisions P3/P4 force into the open
(Q7/Q9).

### 3.1 The first slice (P1) in one paragraph

P1 adds a pure materialisation function over the registry's public sorted
cohort snapshot plus the housing allocations view: integer people are
apportioned per building/band/tenure by largest remainder (§6.2), grouped
into households by the cohort type they came from (§5.3), and given exact
ages, names, education and status by per-person hash draws that depend
only on `(rootSeed, personSeq)` — never on materialisation order — so a
building's residents can be materialised lazily on Inspector open and
always agree with a citywide materialisation. The live core caches the
per-building index keyed on `(cohortRevision, allocationsView)` exactly
like travel demand (`SimulationCoreBase.ts:1214-1245`), exposes
`personAt`/`personsInBuilding` read getters, and the Inspector lists a
building's persons with a person detail card. No kernel system runs P1;
no invariant is registered (calibration identities are pinned by tests,
the travel-demand precedent, `docs/ARCHITECTURE.md:214`); saves, hashes,
checkpoint, and every current consumer are byte-identical.

## 4. Authority map

One owner per piece of state (AGENTS.md rule 2). "Reads" never writes
another system's stores.

| State | Owner before P1 | Owner after P2 (P3–P5 noted) |
|---|---|---|
| Aggregate population scalar | `PopulationSystem.population` (`PopulationSystem.ts:4`) | **Derived**: count of living resident persons. `PopulationSystem` scalar retires live-core-side (frozen oracle keeps its copy); `core.population.population` becomes a getter over the registry count |
| Housing placements (who lives where, band/tenure counts) | `HousingRelocationSystem` fractional allocations (`HousingRelocationSystem.ts:266-273`) | Placements are **derived integer counts** of persons by (building, band, tenure). `HousingRelocationSystem` keeps owning the *solver* (scoring, vacancy, moves) but its resident input/output become integer person counts, and its allocations are reconciled from persons each cycle — it may not invent fractional residents (P2) |
| Household membership & money | `HouseholdRegistry` cohorts (`PopulationSystem.ts:122-141`) | **Persons + person-households** owned by `PersonRegistry` (same file). Household = `{householdId, memberSeqs, band, tenure, buildingId, savingsCents, debtCents}`. Cohort snapshot = derived aggregation, same public shape, grouped by (building, band, tenure, householdType(member ages)) as a compatibility view only |
| Life-cycle events | `HouseholdRegistry.lifeCycleMonth` fractional shifts (`PopulationSystem.ts:226-310`) | Per-person events in `PersonRegistry.advanceLifeCycleMonth` (P2): ageing is `birthTick` arithmetic, births create persons (next seq), deaths tombstone persons. Events are integer and named in the month pass order (§6.3) |
| Exact age / life stage | Derived float by age group in `summary()` | `birthTick` (integer, may be negative for bootstrap) owned by the person record; age group/life stage always derived from `(tick − birthTick) / 600` — never stored separately, so the two cannot disagree |
| Employment | Citywide `employmentRate` scalar × derived labour force | P1: derived per-person status from hash draw vs rate (view only). P3: per-person assignment owned by `PersonRegistry`, matching owned by `SkilledLaborMarket` |
| Education | Band table shares over grown-ups (`PopulationSystem.ts:441`) | P1: per-person draw from the same table (view). P5: enrollment/attainment owned per person, school capacity read from 4R |
| Trips | `TripGenerationSystem` weights + `PersonTripSystem` wrapper | P4: activity plans owned by `PersonRegistry` (templates + deterministic per-day derivation); emission/grouping in `PersonTripSystem.ts` |
| Health / needs | — (4R healthcare intake is facility-side weighted) | P5: per-person health owned by `PersonRegistry`; 4R reads patient person ids |

Cross-domain writes go through typed APIs only, following the
`setXPolicy` install pattern (`SimulationCoreBase.ts` installs) and the
water-supply precedent (`WaterSupplySystem` folded into `UtilitySystem.ts`,
live core only, `docs/ARCHITECTURE.md:244-248`). New code lives in existing
files only (AGENTS.md rule 11): §5.6 maps every slice to its host file.

## 5. Data model

### 5.1 Person identity and record (all slices)

```ts
export type PersonId = `person:${number}`;        // sequence >= 1, never reused
export type HouseholdId = `household:${number}`;  // sequence >= 1, never reused

export type PersonRecord = Readonly<{
  id: PersonId;
  birthTick: number;              // integer; negative allowed (bootstrap ages)
  sex: 'female' | 'male';         // P2+ fields; P1 derives by hash (Q2)
  householdId: HouseholdId;       // exactly one household while resident-alive
  homeBuildingId: string | null;  // legacy building id; null = unplaced
  provenance: 'bootstrap_background' | 'simulated_event' | 'imported_fact';
}>;
// P3 adds:  employment: { firmId, jobTier, sinceTick } | null  (present-or-null, exactOptionalPropertyTypes-safe)
// P5 adds:  education: { level, schoolFacilityId | null, enrolled }, health: number (0..100 int)
```

Decisions baked into the shape:

- **Sequence is identity.** `person:N` with N dense in allocation order
  (§6.2) is both the id and the store index (§9 structure-of-arrays). No
  UUIDs, no name-derived ids. The PR #72 `person:N` pattern is retained
  (§14); its stored `displayName` is not (§5.4).
- **Age is derived, never stored.** `ageYears(tick) = floor((tick −
  birthTick)/600)` with 600 = `LIFE_CYCLE_RULES.cadenceTicks ×
  monthsPerYear` (50×12, `src/data/economy.ts:367-368`). Life stage =
  existing `AGE_GROUPS` bands (child 0–17, youth 18–24, adult 25–64,
  senior 65+, `src/data/economy.ts:314-316`). Storing a `lifeStage` enum
  beside `birthTick` (PR #72 did) creates a second source of truth that
  drifts; it is forbidden here.
- **Deceased persons are tombstones** in P2+: `alive=false, resident=false`
  (§5.2). P1 has no deaths (cohorts only describe the living).
- **Band/tenure are household attributes**, not person attributes. A
  person's band/tenure/building are read through their household. This
  matches today's model (cohorts key on band/tenure) and keeps one owner
  for the money that settles per household (`settleMonth`,
  `PopulationSystem.ts:380-398`).

### 5.2 Person-household (P2 authoritative; P1 derived grouping)

```ts
export type PersonHousehold = Readonly<{
  id: HouseholdId;
  memberIds: readonly PersonId[];   // sorted by sequence; >= 1 while alive-resident
  band: HousingIncomeBand;
  tenure: HousingTenure;
  buildingId: string | null;        // null = unplaced household (Q4)
  savingsCents: number;             // integer, registry-local shadow money until F7 lifts
  debtCents: number;                // integer >= 0
}>;
```

In P1 these are derived groupings (§5.3) with the cohort's per-household
money copied to each derived household. In P2 they are the authority:
`settleMonth` iterates households (not cohorts), life-cycle shifts mutate
member lists, and the cohort snapshot is re-aggregated on read.

### 5.3 P1 derived household grouping (the honest rounding)

Cohort membership templates include a non-integer member (`single_parent`:
1 adult + 1.5 children, `src/data/economy.ts:333`). Integer persons cannot
realise that template exactly, and pretending otherwise would corrupt the
conservation law. P1 therefore materialises **people** exactly and
**households** approximately, with the approximation bounded and tested:

1. People per cohort are integer (§6.2 largest remainder). By-age-group
   expected counts `E_g = households_weight × members[type][g]` are
   apportioned to integers summing to the cohort's integer people
   (largest remainder over the four age groups, ties in `AGE_GROUPS`
   order).
2. Slots are grouped into households by cohort type, deterministically:
   take slots in canonical order (adults, then youth, then seniors, then
   children — the order that pairs partners before attaching children);
   `couple`/`senior_couple` take 2 adult/senior slots; `family` takes
   2 adults + up to 2 children; `single_parent` takes 1 adult + remaining
   children (1 or 2); singles take their one slot. Leftover slots that
   cannot complete a template (e.g. 3 adults in a `couple` cohort) form
   households of the nearest smaller template (`single`s) — the derived
   household's reported type is its *actual* member composition.
3. The P1 invariants are therefore: people totals, by-building, by-band/
   tenure and **by-age-group exact**; household count per cohort within
   ±1 of the fractional weight; derived `peopleSummary()` recomputed from
   P1 persons equals the cohort summary's `people/byAge` exactly and
   `households/byType` within the ±1-per-cohort bound. Tests pin both
   halves. P2 removes the approximation: real households have integer
   children by construction, and the 1.5 template retires live-core-side.

### 5.4 Names, sex, education, status draws (P1 derived; P2 stored where noted)

All per-person pseudo-random attributes derive from a stateless hash of
`(rootSeed, personSeq, purposeSalt)` — the same FNV-1a + mix32 construction
as `RandomStreamRegistry` (`src/simulation/kernel/RandomStreamRegistry.ts:13-30`),
applied per person instead of sequentially. This is load-bearing: lazy
per-building materialisation (§9) must produce identical persons regardless
of which buildings were materialised first, which a sequential stream
cannot guarantee. Sequential kernel streams (`kernel.random.stream(name)`)
are used only where order is part of the semantics: P2 life-cycle events
and P3 matching tie-breaks (§6.3).

- **Display name**: generated on read from hash draws over small pools in
  `src/data/economy.ts` (`PERSONHOOD_RULES.namePools`, seeded with the
  PR #72 16×16 lists as the starting pools — §14). Names are **never
  stored**; the same seq always renders the same name at any scale.
- **Status** (P1 view): child ⇒ `student`; senior ⇒ `retired`; youth ⇒
  `student` with probability `HOUSEHOLD_RULES.youthStudentShare` else in
  the labour pool; adult/youth labour pool ⇒ `employed` iff
  `drawU01(seq,'status') < employmentRate`. The stored draw is the uniform
  `u∈[0,1)`; status is recomputed against the current rate at read time,
  so a rate change needs no re-materialisation and expected employed
  share equals today's `labor × rate` (`PopulationSystem.ts:446-447`)
  within binomial tolerance, pinned by test with exact seeds.
- **Education** (P1 view): draw against `HOUSEHOLD_RULES.education[band]`
  (`src/data/economy.ts:344-348`) for youth/adult/senior; children report
  `basic`. Same tolerance pinning as status.
- **Exact age within group**: uniform integer draw over the group's year
  range (child 0–17, youth 18–24, adult 25–64, senior 65–94 — Q3), then
  `birthTick = tick − ageYears×600 − drawU01×600` quantised to integer.
  Because age is tick-derived afterwards, a person's exact age advances
  with the clock and their group transitions fall out of the arithmetic.

### 5.5 Activity plans (P4 design, stated here for authority completeness)

A plan is **not stored per person**. For `(personSeq, dayIndex)` where
`dayIndex = floor(tick / DAY_TICKS)` and `DAY_TICKS = 100` (today's trip
generation cadence, so P4 emits on the existing generation boundary), the
plan is a pure function: work/shopping/school commitments from the
person's P3 employment, P5 enrollment, household type and hash draws from
`TRAVEL_DEMAND_RULES` rates (`src/data/economy.ts:424-447`). Plans are
recomputed when read; the only persisted plan-adjacent state is durable
assignments (employer, school) and household vehicle count. Deviations
from plan (evacuation, incidents) are events, not plan edits, in P4
scope. Whether plans should persist for replay/inspection after the fact
is Q8; the default above keeps saves identical in size to P3's.

### 5.6 Host files (existing `.ts` only — AGENTS.md rule 11)

| Slice | Host file(s) | Contents |
|---|---|---|
| P1 | `src/simulation/population/PopulationSystem.ts` | `PersonRecord`, `PersonReadModel` materialisation + validator, beside `HouseholdRegistry` |
| P1 | `src/data/economy.ts` | `PERSONHOOD_RULES` (ticks/year, age ranges, stream salts, name pools) |
| P1 | `src/simulation/core/SimulationCoreBase.ts` | derived cache + `personAt`/`personsInBuilding` getters + diagnostics |
| P1 | `src/ui/Inspector.ts` | building residents list + person card (read-only) |
| P2 | `PopulationSystem.ts`, `src/simulation/housing/HousingRelocationSystem.ts`, `src/simulation/core/SimulationCore.ts` (system swaps), `src/simulation/core/AuthoritativeTransactionCheckpoint.ts`, `src/save/saveV9.ts` + `src/save/save.ts` | `PersonRegistry`, life-cycle rewrite, integer placements, checkpoint, V28+ save |
| P3 | `PopulationSystem.ts` (employment fields), `src/simulation/economy/LaborMarketSystem.ts` (assignment matching) | replaces live `SkilledLaborMarket` pools |
| P4 | `PopulationSystem.ts` (plan derivation), `src/simulation/mobility/PersonTripSystem.ts` (emission + OD grouping), `src/simulation/traffic/TripGenerationSystem.ts` (plan-driven generation) |  |
| P5 | `PopulationSystem.ts`, `src/simulation/services/ServiceFacilitySystem.ts` (read APIs for enrollment/healthcare) |  |
| P2+ | `src/native/ShadowSimulationRunner.ts` | Prism `persons` domain (§10) |

Tests live in existing files only: `tests/economy-integration.test.ts`
(household/person integration + budgets, where the Phase 8 budget already
lives), `tests/city-foundation.test.ts` (live-core travel/person views),
`tests/save-v9.test.ts` (P2+ round-trip/corruption/continuation),
`tests/compound-mutation-rollback.test.ts` (P2+ checkpoint),
`tests/presentation-contract.test.ts` (Inspector read-only). No new test
files are created by any slice in this spec.

## 6. Determinism and integer rules

### 6.1 Determinism

- AGENTS.md rule 1 verbatim: sorted iteration everywhere (building id,
  then band in `lower|middle|upper` order, tenure `renter|owner`, then
  `HOUSEHOLD_TYPES` order — the registry snapshot's canonical key order,
  `PopulationSystem.ts:90,470-476`); kernel RNG streams only; no
  `Math.random`, no wall-clock, no `Object.keys` order over loaded data.
- Named streams (created via `kernel.random.stream(name)`,
  `RandomStreamRegistry.ts:41-49`; adding a stream never perturbs others):
  - `personhood.life-cycle` — P2 monthly event draws, consumed in
    person-sequence order per month pass. Never drawn in P1/P3/P4.
  - `personhood.matching` — P3 hire tie-breaks among equal-distance
    candidates, consumed in firm-id order.
  - P1/P4 draws are stateless hashes (§5.4), deliberately **not** streams,
    so reads cannot perturb any stream and rollback needs no stream-state
    care for derived state. (P2's life-cycle stream state rides the
    kernel snapshot/checkpoint like every other stream —
    `SimulationKernel.ts` snapshot includes `random`, and
    `AuthoritativeTransactionCheckpoint.ts:13` already captures core RNG;
    P2 must verify the registry streams are inside that capture and add
    them if the capture is per-stream explicit at implementation time.)
- Materialisation is a pure function of `(rootSeed, cohort snapshot,
  allocations, population)`. Same inputs ⇒ same persons, in any
  chunking of `step()` calls and any materialisation order.

### 6.2 Fractional weights → integer persons (normative for P1; P2 migration reuses it)

Today: placements `residents` are floats summing (with unplaced) to the
integer `population` within `1e-6` (`HousingRelocationSystem.ts:330-332`,
`PopulationSystem.ts:577-578`); cohort people `households × householdSize`
are floats in 0.5 steps. The conversion is largest-remainder
**citywide first, then per building** — never per-building independent
rounding, which drifts by up to ±(buildings/2) from the population:

1. **Buckets.** One bucket per housing allocation
   `(buildingId|band|tenure, residents)` plus one per unplaced cohort
   `(band|tenurePreference|displaced|displacedFrom, residents)` — exactly
   the arrays `allocationsView()` and the housing snapshot expose.
2. **Global apportionment.** Apportion the integer total
   `population.population` across buckets by largest remainder on
   `residents`: floor each, then +1 to the largest fractional remainders
   (ties: bucket key ordinal). Result: `Σ bucketIntegers = population`
   **exactly**, each bucket within 1 of its float. (Housed+unplaced float
   sums already equal population to `1e-6`; the apportionment absorbs
   that residue deterministically — the buckets whose remainders win the
   last units are named by the tie-break, never by float noise.)
3. **Within a housed bucket**, apportion its integer residents across its
   cohort types by fractional people `households × householdSize(type)`
   (largest remainder, ties in `HOUSEHOLD_TYPES` order). Within an
   unplaced bucket there are no cohorts (unplaced are in no household
   today, `docs/ARCHITECTURE.md:208`): P1 forms derived households from
   the band's `residentShares` mix (`PopulationSystem.ts:96-100`) by the
   same apportionment, with `homeBuildingId = null`.
4. **Within a cohort**, apportion people to age groups (§5.3 step 1), then
   group into households (§5.3 step 2).
5. **Sequence allocation.** Person sequences are assigned in canonical
   order — building id ordinal, band, tenure, household type order,
   household index, member slot — so the same city always allocates the
   same seq to the same slot. Unplaced persons allocate after all housed
   buckets (band, tenure, type order). Sequence `N` is the dense index;
   a lazy per-building materialisation computes its seq window from the
   citywide apportionment prefix sums without materialising other
   buildings (§9), and prefix sums are recomputed only when the cache
   key changes.

Worked bound (pinned by test): for every allocation,
`|integerPeople − floatPeople| ≤ 1` per bucket and `= 0` citywide;
by-age-group city totals differ from `summary().byAge` by at most the
number of cohorts (each cohort's apportionment moves <1 person per age
group) — the test asserts the exact seeded values, not just bounds.

Integer arithmetic note: apportionment compares remainders as
`residents × 10^6` quantised integers (like the `1e-4` share quantum,
`TripGenerationSystem.ts:62-64`) so float representation noise in
migrated placements cannot flip a unit between runs — the standing
hazard named at `docs/ARCHITECTURE.md:249`.

### 6.3 Life-cycle events (P2)

Monthly pass (existing 50-tick cadence), persons in sequence order:

- **Ageing** needs no draw: groups fall out of `birthTick`.
- **School→work, work→retirement, leaving home** are household-structure
  events triggered when a member crosses the age boundary that day
  (18, 25, 65): leaving home at 25 (or at leaving-age draw) splits the
  person into a new household with `startingSavingsShare` of the band
  (today's rule, `src/data/economy.ts:384`, `PopulationSystem.ts:296-300`),
  at the same building if room else unplaced.
- **Births/deaths** are per-person Bernoulli draws from stream
  `personhood.life-cycle` at today's rates (`LIFE_CYCLE_RULES`,
  `src/data/economy.ts:376-380`): a couple household draws per adult
  female member (Q2); a senior draws death at 4%/yr ÷ 12. Expected values
  therefore match the aggregate month in expectation; the carried-fraction
  machinery (`PopulationSystem.ts:138,317-326`) retires. Room check uses
  integer building occupancy vs tenure-option capacity (§4) — births
  without room do not happen, exactly as today (`PopulationSystem.ts:251-268`).
- Each event appends to a month event list consumed by housing
  reconciliation in the same tick (the `advanceLifeCycle` write-back
  shape, `SimulationCoreBase.ts:1401-1415`), keeping
  `households-match-housing` true at every observable boundary.

### 6.4 Integer sizes everywhere else

- Money stays integer cents per household (already true; P2 inherits
  `settleMonth` arithmetic unchanged per household).
- All persisted person fields are safe integers or bounded enums,
  validated with `Number.isSafeInteger` at restore/hydration; fractional
  or negative values throw, never clamp (V26 water precedent,
  `docs/SAVE_FORMAT.md:22`).

## 7. Save and migration strategy

One new save version **per authoritative slice** (P1: none; P2: first;
P3/P4/P5: as their persisted state requires). Template: the V21/V26 chain
in `src/save/saveV9.ts` (`SaveV<N+1>` as
`Omit<SaveV<N>, "saveVersion" | "gameVersion">` plus new fields,
`serializeCoreV<N+1>(core, base)`, `hydrateCoreV<N+1>` delegating older
input through `hydrateCoreV<N>`, strip-on-old-envelopes for forged fields;
`src/save/save.ts:66-89` rewired to end at the new version).

- **Reservation.** Current head is V26. **V27 is reserved by Phase 9.2
  wastewater** and Personhood must not claim it. P2 therefore ships
  **V28 if wastewater has landed, otherwise `N+1` at implementation time
  with a save-layer-only adjustment** — the plan's save task lands last
  for exactly this reason (Phase 9.1 plan precedent). Game version
  `0.<N+1>.0-personhood` (P2), correspondingly for later slices.
- **P2 envelope** (additive top-level fields, always emitted):
  `persons: Array<{ id, birthTick, sex, householdId, homeBuildingId,
  provenance }>` sorted by sequence, and
  `personHouseholds: Array<{ id, memberIds, band, tenure, buildingId,
  savingsCents, debtCents }>` sorted by household sequence, plus
  `nextPersonSeq`, `nextHouseholdSeq`. The existing `households` cohorts
  field is retained in V28 as the derived compatibility view (old readers
  and the frozen-oracle path keep working), written from the same
  aggregation the live core serves; whether it is dropped in a later
  version is a named decision then, not now. Tombstones (deceased) are
  persisted in P2 (Q5 default) — they carry family-graph value and their
  count is bounded by lifetime deaths.
- **Validate before commit.** Hydration validates the complete candidate
  first — id format/uniqueness, sequence density vs `nextPersonSeq`,
  every member reference reciprocal (person.householdId ↔ household
  member list), home building exists in the restored building list,
  band/tenure enums, integer bounds, household money bounds by the same
  settled-months rule as cohort savings (`PopulationSystem.ts:492-494`) —
  and cross-checks the derived cohort view against placements with the
  `validateHouseholdsAgainstHousing` law (§8). Any failure throws whole,
  leaving no partial state (AGENTS.md rule 4). A forged `persons` field
  on a pre-V28 envelope is stripped and ignored (V24/V26 precedent).
- **Migration (V≤27 → P2 version).** Hydrate through `hydrateCoreV<N>`
  (cohorts restored exactly as today), then materialise persons by the
  §6.2 algorithm from the restored cohorts+allocations — the identical
  code path P1 uses, so P1's tests become P2's migration fixtures.
  Provenance of every migrated person is `imported_fact` for facts the
  cohorts actually assert (building, band, tenure, household type, money)
  and `bootstrap_background` for generated attributes (exact age within
  group, name draws are not stored, sex) — migrated residents must not
  be dressed in simulated history they never lived (roadmap invariant 10).
  **Continuation honesty:** a migrated save re-saved is a native save
  (idempotent, byte-identical), and at the migration tick every aggregate
  (population, per-building housed, by-age) matches the pre-migration
  values within §6.2 bounds. Tick-identical continuation against the
  *uninterrupted aggregate run* is impossible by construction — integer
  life events diverge from fractional shifts from the first month — and
  no slice may claim it. The continuation test therefore proves
  migrated-twin determinism (two cores migrated from the same save step
  identically), not aggregate parity.
- **Round-trip/corruption/continuation tests** per slice follow
  `tests/save-v9.test.ts` patterns; version-expectation sites bumped by
  grep at implementation time incl. Python smokes; `package.json`/
  `package-lock.json` by hand.

## 8. Kernel invariants and checkpoint

- **P1:** no kernel invariant registered (derived state; calibration
  identities pinned by tests — travel-demand precedent,
  `docs/ARCHITECTURE.md:214`). The pure validator
  `validatePersonReadModel(persons, cohorts, allocations, population)`
  still ships in P1 and is callable by tests and by P2's invariant.
  Cache is **not** checkpointed and **not** saved; a restored core
  recomputes from restored cohorts (revision bump on restore guarantees
  no stale entry — same argument as travel demand,
  `SimulationCoreBase.ts:1200-1206`).
- **P2:** register `persons-consistent` at the 50-tick life-cycle cadence
  beside `households-match-housing` (`SimulationCore.ts:189-193`). Pure
  snapshot validator throws when: duplicate/out-of-density sequences;
  a living resident person with no household or a household listing a
  missing/deceased-as-member person; member↔household non-reciprocity;
  home building unknown (non-null); living-resident count ≠ derived
  population; housed (persons with homes) + unplaced ≠ per-allocation
  integer placements; money non-integer/negative. The cohort-level
  `households-match-housing` check continues over the derived view.
- **P3** adds assignment conservation to the same validator (every
  employment record names a live firm; per-firm assignees ≤ job slots;
  employed count == assignment count). **P4** adds plan non-overlap as a
  unit property (plans are pure functions; no stored state to corrupt).
- **Checkpoint (P2+):** capture `persons` + `personHouseholds` snapshots
  in `AuthoritativeTransactionCheckpoint.ts` beside (not instead of, in
  P2) households/life-cycle, restoring **after** households exactly as
  today (`:160-164` reasoning inverts: persons are authority, cohorts
  derived — restore persons first, then re-derive cohorts, then land the
  captured cohort snapshot only if it is still emitted… implementation
  must pick the order that makes rollback byte-identical and test it via
  `tests/compound-mutation-rollback.test.ts` patterns). P1 captures
  nothing (derived cache invalidation covers rollback).

## 9. Performance budget approach

House rules: deterministic work-count budgets, no wall-clock assertions,
recorded in `tests/kernel-performance-evidence.md` (3R/4R/7R/8/9.1 sections
are the templates). Personhood adds a budget section per slice.

**The 100k-person question, answered structurally.** A design that cannot
hold 100,000 persons at kernel cadence is unacceptable; the historical
roadmap targets 100k mandatory, 250–500k normal, 1M stress
(`master-roadmap §3, §11`). Personhood meets 100k by refusing three
expensive habits, each with a budget-visible counter:

1. **No object-per-person in the hot store.** P2's `PersonRegistry` is
   structure-of-arrays: parallel typed arrays indexed by `seq−1`
   (`Int32Array birthTick`, `Int32Array householdIndex`, `Int32Array
   homeBuildingIndex`, `Uint8Array sex/alive/resident/provenance`,
   `Int32Array employmentFirmIndex / jobTier` from P3, `Uint8Array
   health/education` from P5), grown by doubling; households likewise
   (member lists as `(start,count)` ranges into a member array, since
   members are created in household order and splits append). Budget:
   ≤ 64 bytes/person resident core (P2), ≤ 96 bytes with P3+P5 fields —
   ≈6.4 MB at 100k, ≈64 MB at 1M, before tombstone growth. Object records
   (PR #72's `Map<string, PersonRecord>`) exist only as Inspector-facing
   clones from `personAt`. Names are never stored (§5.4).
2. **No per-tick scans.** Nothing iterates all persons per tick. Monthly
   life-cycle/finance passes iterate persons/households once per 50
   ticks (100k ⇒ 2,000 person-visits/tick amortised, each a handful of
   integer ops and at most one stream draw); P3 matching runs per
   250-tick economy cycle over *eligible* persons sorted by seq (already
   array order — no sort); P4 emits only persons whose plan has a due
   departure in the generation window, bucketed by day-boundary hash
   rather than scanned. Budgets assert exact visit counts as functions of
   `persons`, `households`, `dueTrips`.
3. **Lazy materialisation (P1) / lazy attributes (P2+).** P1 materialises
   a building's persons from its apportionment window on first read
   (`O(residentsInBuilding)`), citywide only when a citywide read occurs;
   counters: `buildingsMaterialised`, `personsMaterialised`, cache
   rebuilds per `(revision, allocations)` change ≤ 1 (travel-demand
   shape). P2 stores arrays from migration, so laziness survives as
   *attribute* laziness: names/status/education views are computed per
   read, never precomputed citywide.

**Save size at 100k (P2 budget):** columnar object array ≈ 60–90 bytes/
person ⇒ ≤ 9 MB JSON for persons at 100k, emitted in `O(persons)` with
zero float formatting (all integers/enums — also the Prism-friendly form,
§10). If a future slice measures worse, columnar encoding is a save-layer
change with its own version (Q12).

**Scale scenarios (per slice budget section):** (a) P1: synthetic
registry snapshot restored at 100,000 residents over ~40k cohorts/10k
buildings — assert per-building materialisation visits ≤ building
residents + bucket count, citywide = persons exactly once, repeat reads
= 0. (b) P2: 100k-person registry (constructed via test-side restore of a
generated snapshot, not 100k ticks of play) × 20 life-cycle months —
assert per-month visits = living residents + households, zero per-tick
visits between months. (c) 250k/1M identity stress (roadmap §11) is a
**stretch recording**, not a P2 gate: record counts/memory class at
250k; 1M remains the roadmap's architecture target and must not be
claimed by any slice until measured. Timings informational only,
median-of-3, never asserted.

## 10. Native Prism projection plan

Current domains: `world, cadastre, buildings, transportation, households,
population, economy, realestate, propertymarkets, services`
(`ShadowSimulationRunner.ts:47-57`); `population`/`households` hash the
cohort snapshot with floats quantised to 6dp (`:625-707`). TypeScript
stays authoritative; the native engine is a shadow mirror (AGENTS.md
layout: `cpp/` is transitional shadow).

- **P1: no projection change.** Derived read models are not hashed
  (travel-demand precedent: "their hashes do not consume live-core trip
  demand", `docs/ARCHITECTURE.md:216`). `hashPopulation`/`hashHouseholds`
  remain byte-identical; adding persons to the hash in P1 would churn
  every stored expected hash for zero authority gain.
- **P2: add a `persons` section** to the population projection, bumping
  its version 1→2: sorted by sequence, fields `{seq, birthTick, sex,
  householdSeq, homeBuildingId, alive, resident}` + household section
  `{seq, memberSeqs, band, tenure, buildingId, savingsCents, debtCents}`.
  All integers/enums ⇒ quantisation is exact (precision 0), removing the
  6dp float path for this domain on the P2 side. Add `"persons"` to
  `ProjectionDomain` and `loadReferenceProjections` in the same slice;
  the C++ domain hash follows the existing sorted-JSON/FNV-1a contract
  (`:209-210,297-303`) over the identical projection — specified here,
  implemented as its own cpp slice task (this spec changes no cpp).
- **P3** adds the assignment section (firmId, jobTier, sinceTick per
  employed seq). **P4** adds nothing (plans are pure functions of hashed
  person+employment state; trips stay transient). **P5** adds
  education/health columns. Each addition is a projection version bump
  with reference-hash tests beside the existing domain-hash tests.

## 11. UI surfaces

Presentation reads state and emits typed commands only (AGENTS.md rule
3). Per slice:

1. **P1 — person inspector foundation.** Building card (today:
   weighted households line, `Inspector.ts:362-371`) gains a residents
   list: the building's derived persons in sequence order, capped
   display (first 25 + "and N more"), each row `name · age(lifeStage) ·
   status`. Selecting a row opens the person card: name, age + life
   stage, household type + members (clickable, same list mechanism),
   band/tenure, home building, education, status. All reads through
   `core.personsInBuilding(buildingId)` / `core.personAt(personId)`
   typed getters (frozen clones — the `signalTimingAt` /
   `waterSupplyFacilityAt` precedent). Inspection mutates nothing
   (serialize-before/after test, standards pattern).
2. **P2:** the same cards now read authoritative persons; the building
   card's household mix line switches to the derived cohort view
   (identical text shape, integer people). Life-event lines (births/
   deaths this month) gain named counts from the month event list.
3. **P3:** person card shows employer, job tier, since-tick; firm card
   lists assigned workers (capped). **P4:** person card shows today's
   plan (activities with ticks) — pure derivation read. **P5:** education
   enrollment/attainment, health band. No new tools or overlays are
   proposed in any slice; a people-search overlay is presentation work
   for a later slice, mutually exclusive with other analytical modes per
   `docs/ARCHITECTURE.md`.

## 12. Testing and acceptance

Per slice (P1 plan expands into tasks):

- **Characterization first (P1):** pin today's `peopleSummary()` numbers
  (byAge/byStatus/byEducation, vehicles) and cohort snapshots for seeded
  fixtures before materialisation exists; P1 must reproduce people/byAge
  exactly and status/education within seeded exact values.
- **Unit:** §6.2 apportionment (global sum exact, ±1/bucket, tie-breaks,
  unplaced buckets, single_parent grouping bounds), hash-draw stability
  (same seq ⇒ same attributes at any tick/materialisation order; rate
  change flips status without seq change), validator corrupt shapes.
- **Live:** twin seeded cores deep-equal persons views; inspector reads
  mutate nothing; frozen `LegacySimulationCore` byte-identical; saves
  byte-identical in P1 (serialize before/after task — the strongest P1
  no-authority-change proof).
- **P2+:** round-trip deep-equal, migration fixtures from V26/V27-era
  saves, migrated-twin continuation (§7 honesty clause), corruption set
  (duplicate seq, non-reciprocal membership, unknown home, fractional
  birthTick) rejected whole, checkpoint rollback byte-identical with
  persons live, `persons-consistent` corrupt shapes throw.
- **Performance:** §9 budgets recorded per slice; a budget failure is
  fixed by fixing the algorithm/cache, never by weakening assertions
  (`docs/TESTING.md` house rule).
- **Gate:** `npm run verify:fast` green per slice; `verify:full` when
  Chromium available, else stated not run. Phase acceptance additionally
  requires the roadmap completion gate (design, plan, tests, invariants,
  save/load/replay, migration fixtures, performance budget, smokes, docs).

## 13. Open questions for the product owner

Decisions this spec deliberately does not make. Each carries a
recommendation; P1's plan assumes R-defaults for Q1–Q4 only.

- **Q1 — Names & culture pools.** Hash-generated names from small pools
  (`src/data/economy.ts`) vs stored names vs unnamed-by-default?
  **Recommendation:** generated-on-read pools (starter: PR #72's 16×16,
  §14), expandable per scenario/culture later; never stored (memory +
  save size). Displayed names are presentation-provenance, not history.
- **Q2 — Sex attribute.** Needed for P2 fertility/parentage symmetry.
  **Recommendation:** store `sex: 'female'|'male'` from P2 (hash-drawn
  50/50 at materialisation/migration, stream-drawn at birth); P1 derives
  the same draw for view consistency. Not a UI headline field.
- **Q3 — Bootstrap age distribution.** P1 draws uniform within age group
  (senior cap 94). Mortality-shaped (fewer 90+ survivors) vs uniform?
  **Recommendation:** uniform in P1 (matches template arithmetic);
  revisit with P5 mortality data.
- **Q4 — Unplaced persons.** Full persons with `homeBuildingId=null` in
  formed households (counts conserve with zero special casing) vs
  excluded from the read model until housed? **Recommendation:** full
  persons (roadmap invariant 1 admits no statistical residents);
  housing solver treats their households as the demand queue in P2.
- **Q5 — Deceased retention.** Persist all tombstones forever (family
  graph completeness) vs cap/archive (save growth on century runs)?
  **Recommendation:** persist all in P2; add a measured cap only with
  evidence (Q12) — correctness before compression.
- **Q6 — Band authority.** Household band stored (today's model) vs
  derived monthly from household income? **Recommendation:** stored per
  household, re-derived at migration only; income-driven re-banding is a
  P5-scale behaviour change, not smuggled into P2.
- **Q7 — P3 skill source & assignment persistence.** Skill tier from
  P1 education draws (frozen at P3 migration) vs today's band→tier
  mapping (`LaborMarketSystem.ts:91`); assignments persisted in save vs
  re-derived deterministically each load? **Recommendation:** band→tier
  at P3 migration (parity with 6R), education replaces it in P5;
  assignments persisted (re-derivation would re-run matching against a
  changed firm set — persistence is the honest form).
- **Q8 — Plan persistence (P4).** Pure derivation (default, §5.5) vs
  persisted plans for inspection/replay of past days?
  **Recommendation:** pure derivation; past-day inspection derives from
  (seq, day) retrospectively — same answer, no storage.
- **Q9 — School trips & destinations (P4/P5).** Children currently ride
  shopping purpose (`docs/ARCHITECTURE.md:218`). Nearest-school trip in
  P4 (needs school buildings as destinations) or wait for P5 enrollment?
  **Recommendation:** wait; P4 keeps school/escort trips on shopping
  purpose with person-level origins; P5 introduces real enrollment +
  destinations together.
- **Q10 — Life-event stochasticity (P2).** Stream Bernoulli draws
  (§6.3) vs deterministic per-person thresholds (hash `u < rate` each
  month — order-independent, stream-free)? **Recommendation:** stream
  draws in seq order (matches kernel idiom; persons attenuate
  deterministically). Either is defensible; thresholds would let P2
  skip stream-state checkpoint questions entirely — PO may prefer that.
- **Q11 — Home identity: legacy building id vs canonical `BuildingV2`.**
  Housing allocations key legacy ids; Urban Fabric parcels are canonical
  (`docs/ARCHITECTURE.md:52,77`). **Recommendation:** legacy id through
  P2–P4 (parity with housing authority); canonical home linkage rides a
  future cadastre slice, never a silent dual-key.
- **Q12 — Save encoding at scale.** Object-array persons (default, ≤9 MB
  @100k) vs columnar arrays if evidence demands? **Recommendation:**
  ship object-array in P2; measure in the §9 budget; columnar only with
  a new version + evidence.
- **Q13 — Twin/kinship disclosure.** Family graph beyond household
  (parents, siblings) is roadmap Phase 4R. P2 households imply immediate
  kinship (partners, parent–child) — expose derived parent/child links
  in P2's inspector or wait for the family-graph slice?
  **Recommendation:** household-implied links only in P2 (no stored
  kinship edges); full family graph remains its own later slice.

**Save-version reservation (restated):** V26 is current; **V27 reserved
by Phase 9.2 wastewater**; Personhood authority starts at **V28 or
later**, reading `serializeCore` at implementation time (§7).

## 14. Reconciliation with PR #71 / PR #72

Evidence: `origin/plan/phase-3r-personhood-core-final3` (PR #71 plan,
commit `8fd8ec80`, 10 tasks, based on `origin/design/full-individual-sim-roadmap`
`0dabda11`) and `origin/feature/phase-3r-personhood-core` (PR #72 code,
based on `civic-2.0-phase-0b-forward-port`; `docs/repository/BRANCH_PR_CLASSIFICATION.md`
rows #71/#72). Both are read-only donors. PR #72 is mislabelled "3R"
(Transportation) — it must never be treated as 3R work.

| PR #71/#72 element | Verdict | Why (current architecture) |
|---|---|---|
| `PersonId = person:N`, `HouseholdId = household:N`, sequence validation (`PersonTypes.ts`) | **Salvage (adopt)** | Matches §5.1 identity; dense seq doubles as SoA index (§9). PR #72's regex validation retained in spirit |
| Provenance enum `bootstrap_background \| simulated_event \| imported_fact` | **Salvage (adopt)** | Roadmap invariant 10; §7 migration uses it exactly. PR #72 stored it per record — §5.1 keeps it on the record |
| `PersonStore` API semantics (create/get/require/list-by-seq, duplicate throws) | **Salvage semantics, reject implementation** | API is right; `Map<string, PersonRecord>` object store fails §9 (100k persons ⇒ tens of MB + GC churn + slow sorted `list()` per read). P2 store is structure-of-arrays behind the same semantics |
| Deterministic bootstrap from a scalar population (`PersonBootstrapSystem`, own `SeededRandom(seed)`) | **Reject mechanism, salvage intent** | (a) Bypasses `RandomStreamRegistry` — standalone seeds fork determinism (§6.1). (b) Scalar→persons ignores buildings/bands/tenures/household types: bootstrapped lifeStage rolls (18/7/57/18%) contradict `HOUSEHOLD_RULES.members` and break `households-match-housing` on contact. §6.2 materialises from cohorts instead — the bootstrap *is* the cohort snapshot, no second distribution |
| Name pools (16 first × 16 last) + generated display names | **Salvage (adopt pools, reject storage)** | Pools seed `PERSONHOOD_RULES.namePools` (Q1). Storing names per record (PR #72) wastes the §9 budget; §5.4 generates on read from seq hashes |
| `PersonPopulationProjection` (population = count of living residents) | **Salvage (adopt as P2 definition)** | Exactly §4. In PR #72 it was a parallel view beside a scalar; §4 makes it the authority |
| `PersonEntityBridge` + `src/entities/*` (Phase 0B `EntityRegistry`, 5 files, prerequisite branch `civic-2.0-phase-0b-forward-port`) | **Reject (conflicts)** | `src/entities/` does not exist on `main` and never landed; the live seam is `SimulationCore`/`SimulationKernel` + `RandomStreamRegistry`. Adopting it would import an entire unmerged identity stack and collide with the kernel checkpoint that evolved since (V10–V26). Persons need no entity registry to satisfy §8 |
| Big-bang authority switch (`enablePersonhoodAuthority()`, legacy facade made "tick-inert", `PersonPopulationProjection` replacing scalar at cutover) | **Reject (conflicts)** | One-step cutover with no derived-read-model proof stage cannot be migration-tested against cohort invariants; also endangers the frozen oracle contract. §3's P1→P2 split is the corrective: prove materialisation derived-first, then flip one owner |
| Save envelope `saveVersion 9 / 0.9.0-personhood` in `saveV9.ts` | **Reject (conflicts, dangerous)** | On current `main`, V9 means Urban Fabric (`src/save/saveV9.ts` chain through V26). PR #72's V9-personhood would corrupt the chain irreparably. §7 reserves V28+ and chains through every intervening version |
| `birthTick` from a fake `chronologyOffset` (1..1000 ticks) with comment "must not be interpreted as age" | **Reject (conflicts)** | Age is `tick/600` arithmetic today (§5.1); a non-age birthTick makes lifeStage a stored assertion that ageing contradicts. §5.1 derives exact age from birthTick within the agent's age group |
| `location: 'unknown' \| building \| network` with `homeEntityId: null` bootstrap | **Reject for P1/P2 scope** | Persons without homes cannot satisfy housing conservation. §5.2 households carry the home; current-activity/location state is P4 plan derivation (§5.5), not a stored field at P2 |
| PR #71 file plan: 8 new `src/simulation/people/*.ts` + 8 new `tests/person-*.test.ts` | **Reject (conflicts)** | AGENTS.md rule 11 + `cpp:ts-count:guard`: tracked `.ts` count may only fall during the C++ migration. §5.6 folds everything into existing files (`PopulationSystem.ts`, `economy.ts`, cores, Inspector, existing tests) |
| PR #72 integrations touching `BuildingSystem`, `FirmSystem`, `TrafficSystem`, `UtilitySystem`, `ServiceFacilitySystem`, `SimulationKernel`, lots (diffstat: 40+ files incl. ~25 new entity/person test files) | **Reject (conflicts)** | Built on the unlanded Phase 0B base; each touchpoint has since been rebuilt by 3R–9.1 slices on `main`. Cherry-picking any of it reopens settled authorities. The salvageable contracts above are re-expressed against current seams instead |
| PR #71 Tasks 5–7 shape (population-as-projection, invariants, canonical persistence with validate-before-commit) | **Salvage shape** | §7/§8 adopt the shape against the V26 chain and current checkpoint. PR #71's Task 3 (entity bridge) and Task 4 (scalar bootstrap) are the rejected mechanisms above; Tasks 1–2 contracts survive per §5.1 |

Net: PR #71/#72 contributed the vocabulary (ids, provenance, projection
definition, name pools) and one correct instinct (population must become a
count of persons). Its mechanisms — entity registry, scalar bootstrap,
big-bang flag, V9 envelope, new-file layout — all conflict with the
current architecture and are replaced, not ported.

## Appendix — evidence map for the P1 plan

| Spec claim | Verified at |
|---|---|
| Fractional cohorts, 1.5-child template, money cents | `PopulationSystem.ts:37-39,92,122-141`; `src/data/economy.ts:326-359` |
| Reconcile/identity-skip, life-cycle shifts, validation bounds | `PopulationSystem.ts:146-187,226-310,336-354,478-514,536-579` |
| Housing fractional placements + conservation to 1e-6 | `HousingRelocationSystem.ts:17-22,266-343,398-418` |
| Kernel wiring (registry/finance/life-cycle/invariant) | `SimulationCore.ts:157-193`; `SimulationCoreBase.ts:1382-1415` |
| Travel-demand derived-cache precedent | `SimulationCoreBase.ts:1207-1245`; `TripGenerationSystem.ts:137-250`; `docs/ARCHITECTURE.md:212-218` |
| Labor pools (what P3 replaces) | `LaborMarketSystem.ts:6-21,62-72,74-170` |
| Checkpoint households-last ordering | `AuthoritativeTransactionCheckpoint.ts:84-85,160-164` |
| Prism population/households domains + quantization | `ShadowSimulationRunner.ts:47-57,115-128,209-210,620-707` |
| RNG stream registry construction (hash salts) | `RandomStreamRegistry.ts:13-49` |
| Save head V26 + chain shape | `src/save/save.ts:66-89`; `src/save/saveV9.ts:1912-1951`; `docs/SAVE_FORMAT.md:1-24` |
| Performance budgets (house law + Phase 8 fixture) | `tests/kernel-performance-evidence.md:184-247` |
| Inspector households wiring | `src/ui/Inspector.ts:362-371` |
| Historical roadmap/plan/code | `origin/design/full-individual-sim-roadmap` `0dabda11`; PR #71 `8fd8ec80`; PR #72 `origin/feature/phase-3r-personhood-core`; `docs/repository/BRANCH_PR_CLASSIFICATION.md` rows #71/#72 |
