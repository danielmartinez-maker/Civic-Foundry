# Personhood P1 — Derived Person Read Model Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Add a derived, deterministic, integer person read model over today's household cohorts — every housed/unplaced resident gets a stable `person:N` view with exact age, household grouping, band/tenure, education and status — exposed read-only through `SimulationCore` getters and the Inspector, with **no authority change, no save change, and byte-identical saves**.

**Architecture:** New code folds into existing files only (AGENTS.md rule 11): person types, the largest-remainder materialisation (§6.2 of the spec), hash-draw helpers and the pure validator live in `src/simulation/population/PopulationSystem.ts` beside `HouseholdRegistry`; tuning constants and name pools in `src/data/economy.ts` (`PERSONHOOD_RULES`); a derived cache keyed on `(households.revision(), housingRelocation.allocationsView())` in `src/simulation/core/SimulationCoreBase.ts` mirroring `cachedTravelDemand()` (`SimulationCoreBase.ts:1207-1245`); read-only Inspector surfaces in `src/ui/Inspector.ts`. No kernel system or invariant is registered in P1 (travel-demand precedent); no checkpoint or save code is touched.

**Tech Stack:** Strict TypeScript (ES modules, `exactOptionalPropertyTypes`, no `any`), Node built-in test runner (`node --experimental-strip-types --test`), existing snapshot/validate patterns.

**Spec:** `docs/superpowers/specs/2026-12-15-personhood-design.md` (§3 P1, §5.1–5.4, §6.1–6.2, §9, §11; §13 Q1–Q4 defaults assumed below).

## Global Constraints

- **No authority change.** `HouseholdRegistry` cohorts, `PopulationSystem.population`, `HousingRelocationSystem` placements, life-cycle, finance and every consumer behave exactly as before. The frozen V7 oracle (`LegacySimulationCore`) is untouched and its saves byte-identical.
- **No save change.** `serializeCore` still ends at V26 (`src/save/save.ts:66-89`). Derived persons are never persisted and never checkpointed (travel-demand cache precedent, `docs/ARCHITECTURE.md:214`). Proof: a test serialises a live core before/after P1 reads and after stepping, deep-equal.
- **Existing files only.** No new `.ts` anywhere (`cpp:ts-count:guard`). Hosts: `PopulationSystem.ts`, `economy.ts`, `SimulationCoreBase.ts`, `Inspector.ts`; tests in existing `tests/economy-integration.test.ts`, `tests/city-foundation.test.ts`, `tests/presentation-contract.test.ts`.
- **Integer people.** Materialisation apportions by largest remainder (§6.2): floors then +1 by fractional remainder, ties by canonical key ordinal (`buildingId|band|tenure|type` cohort key order, then `HOUSEHOLD_TYPES` order). Citywide sum equals `population.population` exactly. Remainder comparison on `×10^6`-quantised integers (§6.2 note), never raw float equality.
- **Order-independent draws.** Per-person attributes derive from stateless hashes of `(rootSeed, seq, salt)` using the `RandomStreamRegistry` FNV-1a/mix32 construction (`src/simulation/kernel/RandomStreamRegistry.ts:13-30`). No sequential stream is touched by P1 reads; no `Math.random`; no wall-clock. Root seed source: the core's kernel seed — obtain via the same path existing per-system seeds use at construction (`SimulationCoreBase` construction; if the kernel's `RandomStreamRegistry` root seed is not exposed, expose a read-only `rootSeed()` getter on the registry in `RandomStreamRegistry.ts` — an existing file, allowed — rather than threading a second seed through).
- **Validate before commit** in every new `restore`-adjacent helper (P1 has no restore; the validator is pure and throws — archetype `validateHouseholdsAgainstHousing`, `PopulationSystem.ts:536-579`).
- **One slice, one worker-task sizing:** each task below is independently committable and keeps `npm run verify:fast` green. Test first (RED), then minimal code (GREEN), per AGENTS.md rule 7.

## Evidence: the aggregate model today

All line numbers verified against `origin/main` at `4f965585` (planning time). Spec §2 has the full table; the load-bearing rows for P1:

| What | Where | Notes |
|---|---|---|
| Cohort type + membership templates (1.5 children) | `PopulationSystem.ts:37-39,92`; `src/data/economy.ts:328-336` | `householdSize`, `residentShares` (`PopulationSystem.ts:96-100`) are the reuse points |
| Cohort snapshot (sorted, public) | `PopulationSystem.ts:470-476` | P1 input #1 — read via `households.snapshot()`, never internals |
| Housing allocations view (live array identity) | `HousingRelocationSystem.ts:415-418`; unplaced via `snapshotState()` `:420-426` | P1 input #2 — cache identity key, exactly as travel demand |
| `peopleSummary()` derived floats to reproduce | `PopulationSystem.ts:422-468` (`byAge/byEducation/byStatus`, `vehicles`) | Characterization target (Task 1) |
| Cache precedent (dual key, restore-bump) | `SimulationCoreBase.ts:1207-1245`; revision semantics `PopulationSystem.ts:124-141,400-407` | P1 cache copies this shape |
| Inspector households surface today | `src/ui/Inspector.ts:362-371` (`householdsIn`, `toFixed(1)`) | Task 6 extends, does not replace, this block |
| Phase 8 performance fixture pattern | `tests/kernel-performance-evidence.md:184-210` | Task 7 budget shape |

Out of scope: P2 authority/save (V28+), employment assignment, activity plans, health/education enrollment, Prism `persons` domain, any `src/simulation/people/` or `src/entities/` resurrection (§14 of the spec), renderer overlays, C++.

## Design decisions

Assumptions where the spec leaves §13 open. If the PO answers differently, the named task is where the change lands.

- **Q1 (names):** generated-on-read from `PERSONHOOD_RULES.namePools` (PR #72 16×16 starter lists); never stored. **Q2 (sex):** P1 view derives `sex` by hash draw (§5.4) so P2 can persist the identical draw; not shown as a headline Inspector field. **Q3 (ages):** uniform within age group, senior range 65–94. **Q4 (unplaced):** full derived persons, `homeBuildingId: null`, households formed from `residentShares(band)` mix.
- **Owned derived types (in `PopulationSystem.ts`):**

  ```ts
  export type PersonId = `person:${number}`;
  export type PersonHouseholdId = `household:${number}`;
  export type PersonView = Readonly<{
    id: PersonId;
    householdId: PersonHouseholdId;
    seq: number;                      // == numeric suffix; dense in canonical order
    birthTick: number;                // integer, may be negative
    ageGroup: AgeGroup;               // derived from birthTick at read tick
    sex: 'female' | 'male';
    band: HousingIncomeBand;
    tenure: HousingTenure;
    homeBuildingId: string | null;
    householdType: HouseholdType;     // actual derived composition (§5.3)
    education: EducationLevel;
    status: EmploymentStatus;         // 'student'|'employed'|'unemployed'|'retired'
    displayName: string;              // generated on read, never stored
  }>;
  export type PersonReadModel = Readonly<{
    persons: readonly PersonView[];               // seq order (citywide materialisation only)
    byBuilding: ReadonlyMap<string, readonly PersonView[]>;
    diagnostics: Readonly<{ personsMaterialised: number; buildingsMaterialised: number; cacheBuilds: number }>;
  }>;
  ```

  `PersonView` is the Inspector-facing clone shape; internally the materialiser may keep columnar scratch, but the public surface is this frozen record (P1 scale is read-mostly; SoA is a P2 store requirement, spec §9).
- **Tuning (in `src/data/economy.ts`):**

  ```ts
  export const PERSONHOOD_RULES = Object.freeze({
    ticksPerYear: 600,                 // LIFE_CYCLE_RULES.cadenceTicks (50) × monthsPerYear (12)
    seniorAgeCapYears: 94,
    hashSalt: Object.freeze({ birth: 0x50e250e2, sex: 0x9e3779b9, name: 0x85ebca6b, education: 0xc2b2ae35, status: 0x27d4eb2f }),
    namePools: Object.freeze({ first: Object.freeze([/* 16 from PR #72 */]), last: Object.freeze([/* 16 from PR #72 */]) }),
  });
  ```
- **Materialisation algorithm** (`materialisePersons(input)` pure function, spec §6.2): input `{ cohorts, allocations, unplaced, population, rootSeed, tick }`. Steps: (1) global largest-remainder over allocation+unplaced buckets to `population`; (2) per-bucket largest-remainder over cohort people (housed) or `residentShares` mix (unplaced); (3) per-cohort age-group apportionment + household grouping per spec §5.3; (4) seq allocation in canonical order with prefix sums retained so a per-building window can slice seqs without materialising other buildings; (5) per-person hash attributes: exact age → `birthTick = tick − ageYears×600 − floor(u_birth×600)`, sex, education draw, status `u_status` stored internally so reads recompute status against the *current* employment rate without re-materialising (the view's `status` is filled at read time by the core getter, which knows today's rate — materialiser takes `employmentRate` for the snapshot it builds, cache key additionally includes the rate rounded to `1e-4` so a rate change rebuilds status only).
- **Cache (core):** `personReadModelCache: { allocations, revision, rateQuantum, model } | null` beside `travelDemandCache`; getters `personsInBuilding(buildingId)`, `personAt(personId)`, `unplacedPersons()`, `personReadModel()` (citywide — materialises all, for tests/dashboards), `personDiagnostics()`. All return frozen clones; none mutate cohorts/housing/population. Cache is not in the checkpoint and not saved (restore bumps revision ⇒ recompute).
- **Validator:** `validatePersonReadModel({persons, cohorts, allocations, unplaced, population})` — pure, throws on: seq gaps/dupes, citywide count ≠ population, per-bucket person count ≠ apportioned target (recompute §6.2 targets inside? No — validator takes the materialiser's bucket targets as part of input snapshot type to avoid duplicating the algorithm; simpler: validator recomputes targets by calling the same pure `apportionBuckets` helper exported for tests), unknown home building (non-null not in allocations), household member non-reciprocity, ageGroup inconsistent with birthTick at the snapshot tick.

## Determinism risks

- **Float residue in placements.** Allocations carry `1e-6`-conservation floats; §6.2 quantises remainders to `×10^6` integers before comparison so load-order float noise cannot flip a +1. Characterisation fixtures (Task 1) include a migrated-save-derived placement set.
- **Cache staleness.** Dual key `(allocations identity, cohortRevision)` has the same two holes travel demand documented (`docs/ARCHITECTURE.md:214`) — both keys checked, rate quantum added for status. Checkpoint rollback restores cohorts (revision bump) ⇒ stale model unreachable. A test forces rollback with persons materialised and asserts post-rollback views equal pre-tick views.
- **Hash uniformity.** FNV-1a+mix32 over `(rootSeed ^ seq ^ salt)` must pass the seeded tolerance pins (status/education shares within exact seeded counts — pins are exact integers for the fixture seeds, not statistical hopes). If a fixture misses, adjust the *salt mixing* (e.g. multiply seq by a large odd constant before xor) in Task 3 — never widen tolerances to fit.
- **Name collisions** are acceptable (16×16 pools, 100k people); names are labels, ids are identity. No uniqueness test on names.

## File Map

Modify (no creates):

- `src/data/economy.ts` — `PERSONHOOD_RULES`.
- `src/simulation/population/PopulationSystem.ts` — `PersonView`/`PersonId` types, `materialisePersons`, `apportionBuckets` helper, hash-draw helpers, `validatePersonReadModel`.
- `src/simulation/kernel/RandomStreamRegistry.ts` — (only if needed) read-only `rootSeed()` getter.
- `src/simulation/core/SimulationCoreBase.ts` — cache + getters + diagnostics.
- `src/ui/Inspector.ts` — residents list + person card.
- Tests: `tests/economy-integration.test.ts` (materialisation, determinism, budgets), `tests/city-foundation.test.ts` (live-core views + save-identity), `tests/presentation-contract.test.ts` (Inspector read-only).
- Docs (Task 8): `docs/ARCHITECTURE.md` (P1 derived section beside Phase 8 travel demand), `docs/wiki/Current-Status-and-Roadmap.md`, `docs/wiki/Glossary.md` (Personhood entries — note: this design branch already adds the pointer; the implementation slice extends it), `docs/TESTING.md` (P1 contracts), `tests/kernel-performance-evidence.md` (P1 budget section).

---

### Task 1: Characterize today's derived people numbers

**Files:**
- Modify: `tests/economy-integration.test.ts`

**Interfaces:**
- Consumes: seeded city fixture already in the file (Phase 8 household tests).
- Produces: pinned expectations for `core.peopleSummary()` (`people`, `byAge`, `byStatus`, `byEducation`, `households`) and `core.households.snapshot()` cohort count at fixed ticks — the parity oracle for Tasks 3–5.

- [ ] **Step 1: Write the characterization test** — step a seeded core until households form (reuse the file's existing fixture pattern, cf. `tests/kernel-performance-evidence.md:186` seed-77 city), then assert exact `peopleSummary()` values and cohort count at tick 1,000. Pin `people == housed` (today's identity, P1 must preserve it as integer equality).
- [ ] **Step 2: Run RED→GREEN baseline:** `node --experimental-strip-types --test tests/economy-integration.test.ts` — test must pass against *today's* code (characterization, no production change). If a pinned value is wrong, fix the pin from observed output and record why in the commit body.
- [ ] **Step 3: Commit** `test: pin derived people numbers before personhood P1`.

### Task 2: Tuning constants + hash-draw helpers

**Files:**
- Modify: `src/data/economy.ts`
- Modify: `src/simulation/population/PopulationSystem.ts`
- Modify: `src/simulation/kernel/RandomStreamRegistry.ts` (only if `rootSeed()` absent)
- Modify: `tests/economy-integration.test.ts`

**Interfaces:**
- Produces: `PERSONHOOD_RULES`; `personHashU01(rootSeed, seq, salt): number` in `[0,1)`; `personHashInt(rootSeed, seq, salt, bound): number`; `displayNameFor(rootSeed, seq): string`. Consumes: `RandomStreamRegistry` hash construction (copy the mix, do not import privates).

- [ ] **Step 1: Write failing tests** — determinism (same inputs ⇒ same outputs, 1,000 seqs), range (`0 ≤ u < 1`, int in `[0,bound)`), decorrelation sanity (different salts ⇒ different streams for a fixed seq set — assert at least one differing value per salt pair over seqs 1..100), name pool membership + same-seq same-name.
- [ ] **Step 2: Run RED** — expect failure (symbols missing).
- [ ] **Step 3: Implement** minimal constants + helpers. Name pools: PR #72's 16 first / 16 last (spec §14) as frozen arrays with a comment citing the donor branch.
- [ ] **Step 4: Run GREEN** + `npm run typecheck`.
- [ ] **Step 5: Commit** `feat: personhood hash draws and tuning constants`.

### Task 3: Largest-remainder apportionment + materialisation core

**Files:**
- Modify: `src/simulation/population/PopulationSystem.ts`
- Modify: `tests/economy-integration.test.ts`

**Interfaces:**
- Produces: `apportionBuckets(buckets: readonly {key, residents}[], total: number): Map<string, number>` (quantised remainders, key-ordinal ties); `materialisePersons(input): PersonReadModel` per Design decisions (allocations+cohorts housed path; unplaced via `residentShares`). Consumes: Task 2 helpers, `householdSize`/`residentShares`, `HOUSEHOLD_RULES.members`.

- [ ] **Step 1: Write failing tests:**
  - apportionment: sum exact; each bucket within 1; tie case (two buckets `.5/.5`, total odd) goes to ordinal-first key; zero-population city ⇒ empty.
  - materialisation on a hand-built input (2 buildings, known cohorts incl. one `single_parent`, one unplaced bucket): citywide count == population; per-building counts == apportioned targets; by-age totals == age-group apportionment; household grouping: `family` households have 2 adults, children counts differ from 2 by the §5.3 bound only; unplaced persons have `homeBuildingId === null` and formed household ids.
  - order independence: materialise buildings in reverse input order (shuffle `cohorts`/`allocations` arrays) ⇒ identical person views (sort-insensitive canonicalisation inside).
- [ ] **Step 2: Run RED.**
- [ ] **Step 3: Implement** §6.2 steps 1–5 + §5.3 grouping. Keep bucket prefix sums in the returned model (internal field) for Task 4 lazy windows.
- [ ] **Step 4: Run GREEN**; run Task 1 characterization — add assertions there: materialised `people`/`byAge` equal cohort summary exactly on the seeded fixture.
- [ ] **Step 5: Commit** `feat: derived integer person materialisation from cohorts`.

### Task 4: Per-person attributes (age, sex, education, status) + validator

**Files:**
- Modify: `src/simulation/population/PopulationSystem.ts`
- Modify: `tests/economy-integration.test.ts`

**Interfaces:**
- Produces: attribute filling inside `materialisePersons` (exact age→`birthTick`, sex, education, status-at-rate via stored `u_status`); `validatePersonReadModel(...)` per Design decisions. Consumes: Task 2 draws; `HOUSEHOLD_RULES.education/youthStudentShare`.

- [ ] **Step 1: Write failing tests:**
  - every person's `ageGroup` equals `ageGroupOf(birthTick, tick)`; ages within group ranges (senior ≤ 94 at materialisation tick).
  - status/education seeded distributions: on the Task 1 fixture, employed count == exact pinned integer at the fixture's employment rate (compute expected by running the draw rule in the test over seqs — or pin observed count after first GREEN with the rule independently re-derived in a comment; never pin without the derivation note).
  - validator: corrupt mutations (drop a person, duplicate a seq, point a home at an unknown building, break a household member list) each throw naming the person/bucket.
- [ ] **Step 2: Run RED.**
- [ ] **Step 3: Implement** attributes + validator (validator reuses `apportionBuckets`).
- [ ] **Step 4: Run GREEN.**
- [ ] **Step 5: Commit** `feat: person attributes and read-model validator`.

### Task 5: Live-core cache + typed getters

**Files:**
- Modify: `src/simulation/core/SimulationCoreBase.ts`
- Modify: `tests/city-foundation.test.ts`

**Interfaces:**
- Produces: `personAt(personId)`, `personsInBuilding(buildingId)`, `unplacedPersons()`, `personReadModel()`, `personDiagnostics()` on the live core; cache keyed `(allocationsView identity, households.revision(), employmentRate quantised 1e-4)`. Consumes: Tasks 2–4; cache shape from `cachedTravelDemand()`.

- [ ] **Step 1: Write failing tests** — in a live seeded city: `personsInBuilding` counts sum (housed) + `unplacedPersons()` == `population.population`; `personAt(id)` round-trips a member of the building list; repeated reads return identical frozen objects (`strictEqual` cache hit) with zero new materialisations (diagnostics); after stepping until placements change, views rebuild exactly once; **save identity:** `serializeCore(core)` deep-equal before any person read vs after reads + steps (import from `src/save/save.ts` as other tests do); frozen oracle: `LegacySimulationCore` has no person getters (compile-time absence — assert `typeof (legacy as any).personAt === 'undefined'` is forbidden (`any`); instead assert via a typed probe object literal cast through `unknown` in test only if lint allows — prefer asserting the live class declares them and the legacy save bytes are unchanged from Task 1 pins).
- [ ] **Step 2: Run RED.**
- [ ] **Step 3: Implement** cache + getters. Lazy per-building path: `personsInBuilding` materialises only that building's window when citywide model is cold (counter: `buildingsMaterialised` increments by 1, `personsMaterialised` by building size); `personAt` resolves seq → building via prefix sums without citywide materialisation.
- [ ] **Step 4: Run GREEN** + checkpoint rollback probe: capture checkpoint, step, restore, assert person views equal pre-step views (cache invalidation via revision bump).
- [ ] **Step 5: Commit** `feat: live-core derived person cache and getters`.

### Task 6: Inspector residents list + person card

**Files:**
- Modify: `src/ui/Inspector.ts`
- Modify: `tests/presentation-contract.test.ts`

**Interfaces:**
- Produces: building card persons line(s) after the existing households line (`Inspector.ts:362-371` untouched in behaviour): `Residents: N people` + up to 25 rows `name · age · lifeStage · status`; person selection state local to the Inspector rendering persons from `core.personsInBuilding`/`personAt` only. No core writes; no new tools.

- [ ] **Step 1: Write failing tests** (presentation-contract pattern): render building inspector for a fixture building with housed persons ⇒ lines contain the exact resident count and first person's display name (derive expected name via exported `displayNameFor` with the fixture seed through the core getter — never hard-code a hash output); person card for a selected seq shows age/lifeStage/household members consistent with `personAt`; serialize-before/after inspection deep-equal (mutates nothing).
- [ ] **Step 2: Run RED.**
- [ ] **Step 3: Implement** read-only rendering. Selection: reuse the Inspector's existing selected-entity mechanism if present; otherwise local state keyed by personId with fallback to building card when the person leaves the building (household change ⇒ card shows unknown-person line, never throws).
- [ ] **Step 4: Run GREEN.**
- [ ] **Step 5: Commit** `feat: inspector residents list and person card (read-only)`.

### Task 7: Performance budget evidence (100k lazy materialisation)

**Files:**
- Modify: `tests/economy-integration.test.ts`
- Modify: `tests/kernel-performance-evidence.md`

**Interfaces:**
- Produces: budget test + recorded section per spec §9(a). Synthetic input: fabricate a `HouseholdSnapshot`-shaped cohort set at 100,000 integer residents (test-side construction: `HouseholdRegistry.restore` with generated cohorts — respect its savings bounds `PopulationSystem.ts:492-494` by using modest cents — plus matching allocations via direct `materialisePersons` input, avoiding a 100k-tick live city).

- [ ] **Step 1: Write the budget test first** asserting: per-building materialisation visits ≤ residents + buckets; citywide `personsMaterialised == 100000` exactly once; repeat `personsInBuilding` reads add 0; cache rebuild after a revision bump adds ≤ 1 citywide pass. Count via `personDiagnostics()` / materialiser counters — no wall-clock asserts.
- [ ] **Step 2: Run RED/GREEN** against Tasks 3–5 code; fix algorithm (lazy windows) if citywide-on-first-building-read — never weaken counts.
- [ ] **Step 3: Record** measured counts + informational median-of-3 timings in `kernel-performance-evidence.md` (new `## Personhood P1` section), following the Phase 8 section shape (`:184-210`).
- [ ] **Step 4: Commit** `test: personhood P1 100k lazy-materialisation budget`.

### Task 8: Docs + full gate

**Files:**
- Modify: `docs/ARCHITECTURE.md`, `docs/TESTING.md`, `docs/wiki/Current-Status-and-Roadmap.md`, `docs/wiki/Glossary.md`

- [ ] **Step 1:** `docs/ARCHITECTURE.md`: new `## Personhood P1 (derived; no save change)` section after Phase 8 travel demand — owner, cache keys, §6.2 rounding law, lazy windows, no-invariant rationale, save/hash/checkpoint non-effects.
- [ ] **Step 2:** `docs/TESTING.md`: P1 contracts (exact people/byAge, seeded status/education pins, save-identity, budget counters).
- [ ] **Step 3:** Roadmap Phase 8 subsection: append P1 bullet + pointer to spec/plan; Glossary: extend `Personhood`/`Person` entries added by the design branch with P1-as-derived status. (No `package.json` version bump — P1 ships no save version.)
- [ ] **Step 4:** `npm run format` (branch files only per AGENTS.md), `npm run typecheck && npm run typecheck:tests`, `npm run lint`, focused suites, then `npm run verify:fast`. Paste real counts in the commit/PR body; state `verify:full` not run unless Chromium smokes actually ran.
- [ ] **Step 5: Commit** `docs: record personhood P1 derived read model`.

## Out-of-scope follow-ups (named, not silent)

P2–P5 slices get their own specs/plans against this design (§3 table).
Known P1 limitations to state in docs, not fix: household composition ±1
child rounding (§5.3); status is rate-derived, not assigned (P3);
school trips still ride shopping purpose (P4/Q9); names collide by pool
size (Q1); unplaced households are derived, not chosen (P2/Q4).
