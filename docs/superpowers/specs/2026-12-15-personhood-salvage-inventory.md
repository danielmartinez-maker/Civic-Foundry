# Personhood Salvage Inventory — Historical Branches Against Current Main

Date: 2026-12-15. Branch: `docs/personhood-salvage-inventory` from `origin/main`
HEAD `4f965585` (merge PR #230, 2026-12-15). Scope: research only. No code was
changed, no branch was merged, cherry-picked, pushed, or deleted; this report
and one link line in `docs/wiki/Current-Status-and-Roadmap.md` are the only
changes.

Method: read-only git against `origin/main...<branch>` (three-dot diff from the
merge-base), `git log`, `git show`, `git grep`, and `git ls-tree`, plus the
current-main authority docs (`docs/ARCHITECTURE.md`, `docs/SAVE_FORMAT.md` via
`src/save/save.ts`, `docs/wiki/Current-Status-and-Roadmap.md`) and the
repository classification docs already on main
(`docs/repository/BRANCH_PR_CLASSIFICATION.md`,
`docs/repository/STACK_7_HEALTH_BASELINE.md`; both were captured against an
older main baseline, `6e1b9870`, so their PR rows are evidence, not current
state). "Main since base" below is `git rev-list --count <merge-base>..origin/main`.

## Verdict

- **Nothing lands as-is.** Every historical ref diverges from a 2026-08-24/25
  base (`747b45fe`, `b063ef10`, `f8771e96`) or the 2026-09-01 C++ base
  (`28417765`); main has moved 618–1,213 commits past those bases and now sits
  at Save V26 with Phase 8 households, 6R labor pools, 3R transportation, and
  the transaction checkpoint.
- **The plan family is mostly duplicate refs, not ten plans.** Nine of the ten
  `plan/phase-3r-personhood-core*` refs and `design/full-individual-sim-roadmap`
  point at the identical commit `0dabda11` (identical tree). Only
  `plan/phase-3r-personhood-core-final3` (`8fd8ec80`) adds content: a 955-line
  implementation plan. It is the canonical-plan candidate among the `plan/*`
  variants (Section 1.3).
- **PR #72's person domain is small and largely salvageable as ideas; its
  platform is not.** The eight `src/simulation/people/` modules (509 lines
  total) are coherent (Section 2). The Phase 0B entity-registry stack under
  `src/entities/` (2,260 lines), the old Save V9 envelope, and the
  "freeze the scalar population" facade are obsolete or conflicting today.
- **Three hard blockers if PR #72 were landed verbatim now:** (1) it adds 41
  new `.ts` files against a ts-count guard at baseline 326 / current 326;
  (2) its "Save V9" name is already taken — V9 on main means
  `0.9.0-urban-fabric`, and head is V26, so personhood must be a new V27;
  (3) its `PopulationSystem` facade makes `restore()` throw and `update()`
  inert, which breaks today's transaction checkpoint and life-cycle paths
  that call exactly those methods.
- **Stack-3 is a different artifact.** `feature/stack-3-cpp-economy-personhood-prism`
  contains no TypeScript person domain at all; its personhood piece is a C++
  sparse-column registry inside the native socioeconomic mirror plus a
  transactional labor binding. Salvage it as C++ design input only
  (Sections 1.2, 3).

## 1. Branch inventory

28 refs were inventoried: 10 `plan/phase-3r-personhood-core*` variants,
`design/full-individual-sim-roadmap`, `archive/phase-3r-personhood-core-pre-v9`,
14 `plan/phase-3r-v9-restack*` refs, `feature/phase-3r-personhood-core`
(PR #72), and `feature/stack-3-cpp-economy-personhood-prism`.

### 1.1 Plan and design refs (docs only)

All eleven refs below share merge-base `747b45fe` (2026-08-24 22:08,
"Merge Isometric Pass A"); main has moved **1,123 commits** since. Except for
`final3`, every row is the same commit, same tree, same one-file diff.

| Ref | Tip | Ahead | Diff vs merge-base (`origin/main...<ref>`) | Type |
| --- | --- | --- | --- | --- |
| `plan/phase-3r-personhood-core` | `0dabda11` 2026-08-25 | 1 | 1 file, +1,255 | docs |
| `plan/phase-3r-personhood-core-v2` | `0dabda11` 2026-08-25 | 1 | 1 file, +1,255 | docs |
| `plan/phase-3r-personhood-core-v3` | `0dabda11` 2026-08-25 | 1 | 1 file, +1,255 | docs |
| `plan/phase-3r-personhood-core-v4` | `0dabda11` 2026-08-25 | 1 | 1 file, +1,255 | docs |
| `plan/phase-3r-personhood-core-v5` | `0dabda11` 2026-08-25 | 1 | 1 file, +1,255 | docs |
| `plan/phase-3r-personhood-core-real` | `0dabda11` 2026-08-25 | 1 | 1 file, +1,255 | docs |
| `plan/phase-3r-personhood-core-real2` | `0dabda11` 2026-08-25 | 1 | 1 file, +1,255 | docs |
| `plan/phase-3r-personhood-core-final` | `0dabda11` 2026-08-25 | 1 | 1 file, +1,255 | docs |
| `plan/phase-3r-personhood-core-final2` | `0dabda11` 2026-08-25 | 1 | 1 file, +1,255 | docs |
| `plan/phase-3r-personhood-core-final3` | `8fd8ec80` 2026-08-25 | 2 | 2 files, +2,210 | docs |
| `design/full-individual-sim-roadmap` | `0dabda11` 2026-08-25 | 1 | 1 file, +1,255 | docs |

The single shared file is
`docs/superpowers/specs/2026-08-25-civic-foundry-individual-sim-master-roadmap-design.md`
(1,255 lines): the full individual-Sim master roadmap — product ambition,
15 non-negotiable invariants (one resident one `PersonId`, derived population,
no synthetic workers/students/travelers/voters, backstory provenance, and so
on), scale/performance tiers (100k mandatory, 250–500k target, 1M stress),
the core data model (identity, family graph, personality, life history,
memory, household, schedule, employment/education, health/aging, economics),
and a revised phase sequence (Phase 0B/1R/2R, then Human Simulation
3R-personhood through 12R, then city systems 13R–29R). Per
`BRANCH_PR_CLASSIFICATION.md`, this is PR #69 (base `main@747b45fe`, design
only, "Active design"), and PR #71 is the `final3` plan above it (base
`design/full-individual-sim-roadmap`, documentation-only, "Historical
archive … Preserve until roadmap owner chooses canonical plan").

`final3`'s extra commit (`8fd8ec80`, "plan: define Phase 3R personhood core
implementation") adds
`docs/superpowers/plans/2026-08-25-phase-3r-personhood-core.md` (955 lines):
10 TDD tasks (types, store, entity-registry integration, bootstrap,
population projection, invariants/snapshots, persistence, `SimulationCore`
cutover behind a flag, 100k/1M performance gates, completion audit) with
concrete file lists and RED test snippets. Its stated spec link points at
`2026-08-25-full-individual-sim-master-roadmap.md`, a filename that does not
exist in its own tree (the actual file carries the
`-civic-foundry-…-design` name) — a broken cross-reference to fix in any new
design, not a reason to discard it.

### 1.2 Code refs

| Ref | Tip | Merge-base (main since) | Ahead | Diff vs merge-base | Type |
| --- | --- | --- | --- | --- | --- |
| `archive/phase-3r-personhood-core-pre-v9` | `432b8c24` 2026-08-25 | `b063ef10` 2026-08-24 (1,213) | 116 | 59 files, +8,939 / −42 | code + docs |
| `plan/phase-3r-v9-restack`, `-final`, `-final2` … `-final12` (13 refs) | `432b8c24` 2026-08-25 | `b063ef10` 2026-08-24 (1,213) | 116 | 59 files, +8,939 / −42 | code + docs |
| `plan/phase-3r-v9-restack-final13` | `eb6c6592` 2026-08-25 | `b063ef10` 2026-08-24 (1,213) | 120 | 60 files, +9,569 / −42 | code + docs |
| `feature/phase-3r-personhood-core` (PR #72) | `b48a9128` 2026-08-26 | `f8771e96` 2026-08-25 (1,066) | 25 | 64 files, +9,911 / −46 | code + docs |
| `feature/stack-3-cpp-economy-personhood-prism` | `5bc6d7cb` 2026-09-02 | `28417765` 2026-09-01 (618) | 108 (incl. 6 merges) | 91 files, +8,498 / −47 (82 C++/other, 8 TS, 1 md) | code (C++ mirror) |

**Archive / v9-restack family (15 refs, 2 distinct trees).** Fourteen refs
(including the `archive/*` ref itself) are byte-identical at `432b8c24`
("docs: clarify Personhood save router semantics"); each is 116 commits ahead
of `b063ef10` ("Merge Civic Foundry 2.0 Phase 0A kernel") — that count
includes the whole Phase 0B patch-runner history it was stacked on, so the
diffstat is the meaningful size: 54 `.ts` files (39 added — Phase 0B
`src/entities/*` 6, person domain 8, `src/save/saveV8.ts`, 24 tests — and 15
modified, mostly legacy systems) plus 5 docs (Phase 0B design + 2 plans, partitioned-projection design,
and `2026-08-25-phase-3r-personhood-v9-integration-design.md`, 293 lines).
Its save layer claims **V8** for personhood (`0.8.0-personhood`) — the version
Phase 1R then took on main — which is exactly why it is named "pre-v9" and
why a restack family exists. `final13` (`eb6c6592`, 4 commits past
`432b8c24`, direct diff = 1 file, +630) adds only
`docs/superpowers/plans/2026-08-25-phase-3r-personhood-v9-execution.md`:
the re-stack procedure (preserve V8 world-foundation, ship personhood as the
next layer, expected V9), 6 tasks, and the 100k CI determinism / 1M stress
gates. Per `STACK_7_HEALTH_BASELINE.md` all 14 restack refs were classed
"Active design" with the note "should be collapsed only after an owner
selects the canonical plan."

**PR #72 (`feature/phase-3r-personhood-core`, tip `b48a9128`).** Merge-base
with main is `f8771e96` ("Merge Phase 1R World Foundation 2.0", 2026-08-25);
the classification doc records its PR base as
`civic-2.0-phase-0b-forward-port` (PR #89), i.e. the Phase 0B forward-port is
also inside its 25 ahead-commits. It is the archive implementation re-stacked
onto the post-1R base with three material changes: Save V8 (world
foundation) stays pure and personhood becomes **Save V9**
(`0.9.0-personhood`); `EntityProjection.ts`/`LegacyV7EntityProjector.ts` gain
partition-index fastpaths; and it carries the v9-integration spec plus the
v9-execution plan as docs. The eight `people/` modules and four of the six
`entities/` modules are **byte-identical** to the archive tree (verified file
by file); the other two differ only by the fastpath indexing. The
classification doc's warning stands and is now sharper: this "Phase 3R" is
human-simulation personhood, not the landed Transportation 3R — "never treat
as Transportation 3R." On today's roadmap the natural home is the Phase 8
(Households & People) continuation, not a new 3R.

**Stack-3 (`feature/stack-3-cpp-economy-personhood-prism`, tip `5bc6d7cb`).**
Merge-base `28417765` (2026-09-01, C++ migration); main has moved 618 commits
since — the least stale code ref, but in a different tree. Of its 91 files,
82 are C++ (`cpp/engine/.../socioeconomic/`, transport, prism) and only 8 are
TypeScript. There is **no** `src/simulation/people/` and no `src/entities/`
in this tree (`git ls-tree` empty for both). Its personhood slice is: a
columnar `PersonRegistry` with sparse per-person state overrides in
`cpp/engine/include/civic/socioeconomic/SocioeconomicRuntime.hpp`, an
`EconomyPersonhoodIntegrator` binding workers to persons transactionally in
`SocioeconomicIntegration.hpp/.cpp`, V9-extension persistence in
`SocioeconomicPersistence.hpp/.cpp`, a `personhood_lifecycle` authority gate,
and one new TS file (`src/native/SocioeconomicAuthorityCutover.ts`, 89 lines)
that can disable the legacy `PopulationSystem` writer when native owns that
gate. Eight commits mention personhood (six `cpp-personhood`, two
labor-personhood transactional fixes). This is native-mirror design evidence,
not a candidate to merge into the TS simulation.

### 1.3 Canonical-plan candidate

Pairwise `git diff` between every pair of the ten `plan/*` variants (and the
design ref) is **empty**, except that every variant differs from `final3` by
exactly that one 955-line plan file. There was never a v2/v3/v4/v5/real/real2/
final textual evolution; the suffixes are duplicate refs at one commit (the
Stack 7 baseline lists all of them as preserved-but-uncollapsed). Judgement:

- **Among `plan/phase-3r-personhood-core*` variants, `-final3` is the only
  complete candidate** — it is the strict superset (roadmap + 10-task
  implementation plan with file structure, RED tests, and constraints such as
  "an isolated branch containing Phase 0B `src/entities/*`; do not create a
  second identity registry" and named-RNG isolation). Picking any other
  suffix adds nothing and loses the plan.
- **Across all plan artifacts, the later v9 pair is a necessary amendment,
  not a replacement:** `…-personhood-v9-integration-design.md` (293 lines:
  persistence architecture, router semantics, non-goals, rollback) and
  `…-personhood-v9-execution.md` (630 lines, in `final13` and PR #72) answer
  "how to land this after 1R took V8" — a question `final3`'s pre-1R plan
  cannot answer. But that pair lives only inside code branches and neither
  mentions V7-era compatibility beyond V8.
- **Neither is sufficient today.** Both predate Save V20–V26, the
  `HouseholdRegistry` cohorts, 6R labor pools, `PersonTripSystem`, and the
  transaction checkpoint. The recommended canonical starting point for the
  new design is therefore `final3`'s pair (roadmap + plan) **as amended by**
  the v9-integration/execution pair — i.e. a new design doc that cites all
  four historical files, not a revived branch.

## 2. PR #72 code mapped to current main

Current authorities this must fit (all on `origin/main` @ `4f965585`):

- **People/households:** `src/simulation/population/PopulationSystem.ts` owns
  both the scalar `population` (lines 3–29) and the Phase 8.1
  `HouseholdRegistry` (weighted cohorts keyed by building, income band,
  tenure, household type; fractional weights; registry-local shadow savings/
  debt), plus the 8.2 life-cycle (`lifeCycleMonth`) and the
  `validateHouseholdsAgainstHousing` pure validator. The live core installs
  it in `SimulationCoreBase.ts` (`households`, kernel systems
  `households.registry`/`households.finance`/`households.life-cycle`,
  invariant `households-match-housing`); the frozen V7 oracle in
  `LegacySimulationCoreBase.ts` does not have it. Checkpoint capture/restore
  includes households + life-cycle
  (`AuthoritativeTransactionCheckpoint.ts:84-85,163-164`).
- **Labor (6R):** `SkilledLaborMarket` in
  `src/simulation/economy/LaborMarketSystem.ts` apportions a workforce of
  `floor(population × 0.5)` from per-building residence pools by income band
  (band → skill tier per `LABOR_RULES`), fills sector skill mixes within
  40 cells, and exposes `idleBySkill`. No saved state; a pure function of
  placements and population.
- **Trips:** `src/simulation/mobility/PersonTripSystem.ts` turns
  `TripGenerationSystem` output into weighted `PersonTripCohort`s
  (`travelerWeight`, origin/destination buildings and road nodes); Phase 8
  travel demand derives weights from household cohorts in `SimulationCoreBase`
  (cached on `HouseholdRegistry.revision()` + placements identity). PR #72
  does not touch trips at all.
- **Saves:** head is **V26** (`0.26.0-water-supply`):
  `serializeCore` in `src/save/save.ts:66-89` always writes V26 through the
  chain; V9 on main already means `0.9.0-urban-fabric` (2R cadastre/zoning/
  buildingsV2/propertyMarket, `src/save/saveV9.ts:20-27`, which is also the
  head file holding V10–V26). V20 households, V21 life-cycle, V22 posted
  balances, V23 crash-dispatch targets, V24 signal timing, V25 curb
  regulation, V26 water supply all postdate PR #72's V8-based envelope.

Verdict key: **Salvage** = compatible idea, reuse with stated amendments;
**Conflict** = collides with current authority, needs redesign;
**Obsolete** = do not reuse (superseded approach or dead dependency).

| PR #72 addition | Path (on `feature/phase-3r-personhood-core`) | Verdict | Mapping to current main |
| --- | --- | --- | --- |
| `PersonId`, `HouseholdId`, `PersonRecord`, `PersonLifeStage`, `PersonLocationState`, provenance enum, `createPersonId`/`personSequence`/`normalizePersonCreateInput` | `src/simulation/people/PersonTypes.ts` (83 lines) | Salvage | `person:<positive int>` scheme is sound; amend `lifeStage` (`child/teen/adult/senior`) to current `AGE_GROUPS` (`child/youth/adult/senior`, `src/data/economy.ts:315`) or derive stage from age; `householdId`/`homeEntityId` must gain real referents (below). |
| `PersonStore` (create/get/require/update/markDead/list/livingResidents) | `people/PersonStore.ts` (53) | Salvage | Sorted-by-sequence `list()` and retain-on-death fit determinism and save rules; needs checkpoint capture and household/building reference validation. |
| `PersonBootstrapSystem` (16×16 name lists; 18/7/57/18 lifeStage roll; `birthTick` = start − 1..1000 ticks) | `people/PersonBootstrapSystem.ts` (104) | Conflict | Deterministic 1-person-per-resident assignment and provenance are right; the distribution and all-null `householdId`/`homeEntityId` are not. Today bootstrap must distribute people across actual housing placements/cohorts (building, band, tenure, type) matching `HOUSEHOLD_RULES`, or the household validator and travel-demand calibration break. |
| `PersonPopulationProjection` (`population`, `totalPersonRecords`, `nonresidentLiving`, `deceased`) | `people/PersonPopulationProjection.ts` (40) | Salvage | Counts living residents only — matches roadmap invariant 2. Must reconcile with today's housed + unplaced accounting (`validateHouseholdsAgainstHousing`). |
| `validatePersonState` (store↔registry bijection, deceased-not-resident, household-ref check) | `people/PersonInvariantSystem.ts` (42) | Conflict | Check list is reusable, but the household check requires a `household` entity in `EntityRegistry` that nothing ever creates (bootstrap leaves it null), so it is vacuous as written. Rewrite against `HouseholdRegistry`/housing placements in the `validateHouseholdsAgainstHousing` style. |
| `buildPersonSnapshot` (deep-frozen sorted snapshot) | `people/PersonSnapshot.ts` (28) | Salvage | Read-only diagnostics pattern matches current snapshot practice. |
| `parsePersonSavePayload` / `serializePeople` / `restorePeople` (strict parse, duplicate + deceased-resident rejection) | `people/PersonPersistence.ts` (91) | Salvage | Strict-parse-then-create is the right shape; add pre-commit reference validation (home building, household) per AGENTS save rule 4 — currently refs are unchecked until the invariant runs. |
| `PersonEntityBridge` (atomic batch create via registry partition projection) | `people/PersonEntityBridge.ts` (68) | Conflict | Batch atomicity (validate all → project → store) is salvageable; the `EntityRegistry` coupling is not (next rows). |
| `EntityTypes` (kinds, generation handles, canonical keys, reference semantics) | `src/entities/EntityTypes.ts` (88) | Obsolete as a platform | Generation/incarnation ideas only matter if a global registry is revived. Kind vocabulary (`person`, `household`, `cohort`, `parcel`, `unit`, …) is still a useful naming inventory. |
| `EntityRegistry`, `EntityProjection`, `EntityReferenceGraph`, `EntityDiagnostics` | `src/entities/*.ts` (1,656 lines) | Obsolete | Phase 0B never landed on main; PR #89 forward-port is classed "Historical archive … pending EntityRegistry owner decision" (`BRANCH_PR_CLASSIFICATION.md:28`). Current main has no `src/entities/` and no `EntityRegistry` use. Person identity does not need a global partitioned registry for a first slice. |
| `LegacyV7EntityProjector` (projects lots/buildings/firms/facilities/transit/traffic/freight/incidents) | `src/entities/LegacyV7EntityProjector.ts` (516) | Obsolete | Its world model (legacy lots, pre-3R traffic, pre-BuildingV2) is superseded by cadastre/`BuildingV2`/Transportation 3R on main. |
| Old `SaveV9` (`0.9.0-personhood`, `personhood: PersonSavePayload` over V8) + router in `save.ts`/`saveV7.ts` | `src/save/saveV9.ts` (56, PR #72 version) | Obsolete envelope, Salvage semantics | Envelope collides with landed V9 and is 17 versions behind head (V26). Router semantics are the keeper: pinned-version hydrators stay personhood-free; canonical hydrate upgrades older saves exactly once; exact restore never bootstraps. Re-home as V27 in the head file `src/save/saveV9.ts`, chained in `src/save/save.ts`. |
| `SimulationCore` wiring: `enablePersonhoodAuthority`, `restorePersonhoodAuthority`, entity sync every tick, runtime `registerPersonDiagnostics` | modified `src/simulation/core/SimulationCore.ts`, `kernel/SimulationKernel.ts` | Conflict | Today the live core is `SimulationCoreBase.ts` and the frozen oracle is separate — PR #72 wired the then-single core (and calls `rebuildEntityProjection()` from `hydrateCoreV7`), which would touch oracle paths that must stay byte-identical. Runtime kernel registration must become constructor-time installation in the live core, beside `households`/`waterSupply`. |
| `PopulationSystem` facade: derived `population` getter, `attachPersonProjection`, inert `update()`, throwing `restore()` | modified `src/simulation/population/PopulationSystem.ts` | Conflict | Breaks live paths: checkpoint restore calls `core.population.restore(...)` unconditionally (`AuthoritativeTransactionCheckpoint.ts:106`); life-cycle calls it after applying births/deaths (`SimulationCoreBase.ts:1413`); the legacy tick calls `update()` every tick (`LegacySimulationCoreBase.ts:1036`). Freezing the scalar also freezes housing placements, household reconcile, 6R workforce, and trip generation. Personhood must replace these flows (births/deaths/migration as record create/retire), not inert them. |
| `_entityRevision` getters in 9 legacy systems | buildings, firms, freight, incident, service-facility, service-vehicle, traffic, utility systems; `src/world/lots/LotSystem.ts` | Obsolete | Existed only to feed the entity projector's fastpaths. Current systems carry their own revisions where needed (e.g. `HouseholdRegistry.revision()`, roads revision). |

Tests added by PR #72 (26 new test files, ~115 `test()` cases; counts from
`git show`):

| Test file(s) | Cases | Verdict | Note |
| --- | --- | --- | --- |
| `tests/person-types.test.ts`, `person-store.test.ts` | 3 + 4 | Salvage | ID validation, numeric ordering, retain-on-death, missing-person errors — carry over almost verbatim (into an existing test file; see ts-count below). |
| `tests/person-bootstrap.test.ts` | 4 | Salvage with rework | Exact-count, determinism, seed-isolation, zero/invalid inputs. Distribution and null-home assertions must be rewritten for placement-based bootstrap. |
| `tests/person-population-projection.test.ts` | 3 | Salvage | Living-resident counting; scalar-before-attach behaviour disappears with the facade redesign. |
| `tests/person-invariants.test.ts` | 5 | Salvage with rework | Bijection/deceased/household-ref rejections map onto a rewritten validator. |
| `tests/person-persistence.test.ts` | 4 | Salvage | Canonical round-trip, deep isolation, atomic restore with no partial mutation, malformed-payload rejection. Add corruption cases for dangling building/household refs. |
| `tests/person-entity-registry.test.ts` | 3 | Obsolete | Asserts registry-partition behaviour; only revives if `EntityRegistry` does. |
| `tests/person-core-integration.test.ts` | 4 | Salvage with rework | Exact-once cutover, no double RNG consumption, isolated bootstrap stream, legacy stepping stays valid — re-target to live-core installation, checkpoint rollback, and life-cycle flow. |
| `tests/save-v9-personhood.test.ts` | 6 | Salvage scenarios, obsolete envelope | Pinned-V8-stays-pure, canonical migrate-exactly-once, exact-restore-without-bootstrap-stream, population-mismatch rejection. Re-target to V27 (and note the file uses `as any` for its corruption case). |
| `tests/entity-*.test.ts` (17 files) | ~79 | Obsolete | Phase 0B registry/projection/perf-fastpath contracts for a superseded stack. Only the determinism/integrity *ideas* transfer, as person-invariant tests. |
| Modified: `development-policy-controls.test.ts`, `phase1r-headless.test.ts` (pin to explicit `serializeCoreV7/V8`), `kernel-core-integration.test.ts` (system-list assertion) | — | Pattern salvage | Version-pinned tests are the correct pattern when head moves (main now has many). The system-list assertion style is brittle against today's long kernel system list. |

Notably absent: `final3` Task 9 promised `tests/person-performance.test.ts`
(100k bootstrap < 5s, hash-replay, 1M stress doc). PR #72 never added it
(no such file in its tree), so the 100k/1M scale claims are plan text, not
evidence. The v9-execution plan repeats the gates as future tasks.

### AGENTS.md rule check (PR #72 as written, judged by today's rules)

- **New TypeScript files (rule 11) — hard conflict.** PR #72 adds 41 `.ts`
  files (15 src: 6 entities + 8 people + `save/saveV9.ts` old; 26 tests).
  Today's guard requires *zero* new paths and non-increasing count vs
  baseline (`scripts/cpp/check-ts-rewrite-monotonic.mjs:45`; baseline 326,
  current 326, verified passing). Landing the branch as-is fails
  `cpp:ts-count:guard` in `verify:fast`. Precedent for folding exists:
  `HouseholdRegistry` lives inside `PopulationSystem.ts`, and V10–V26 live
  inside `save/saveV9.ts`. The guard/ledger must not be weakened (rule 11).
- **Saves (rule 4) — conflict today, was legal then.** Redefining V9/V8
  personhood was the next free version on its 2026-08 base. On main, V9 =
  urban-fabric and head = V26; personhood must be a new V27 with
  serialize/hydrate in `saveV9.ts`, chained in `save.ts`, migration from V26,
  round-trip/corruption/continuation tests, and ref validation before commit.
  PR #72's conditional head type (`SaveV8 | SaveV9` from `serializeCore`)
  also conflicts with today's always-head `serializeCore(): SaveV26` contract
  and every smoke/test that pins the head version.
- **Determinism (rule 1) — mostly clean, one latent issue.** No
  `Math.random`, no wall-clock (`git grep` clean on people/entities/saveV9).
  Bootstrap correctly derives from the named stream
  `demographics/person-bootstrap` by taking `stream.getState()` as its seed
  without advancing the stream (exact restore therefore never consumes it —
  asserted in tests). Latent issue: `EntityRegistry.metadataMatches` compares
  `Object.keys(current)` **unsorted** against sorted incoming keys
  (`EntityRegistry.ts:62-63`); it only works because `cloneMetadata` inserts
  keys sorted, and JS reorders integer-like keys first — harmless for its
  fixed internal metadata keys, wrong as a general pattern. Also three
  non-null assertions (`value!`, `lastProjectedPartitions![index]`) sit
  uneasily with rule 5's strictness, though main itself uses `!` sparingly.
- **Layer boundaries (rule 3) — passes the checker, fails the map.** No
  `app`/`ui`/`rendering` imports in the new modules (grep clean), and
  `src/entities/` is not a listed importer in `scripts/check-architecture.mjs`.
  But `LegacyV7EntityProjector` (`src/entities/`) importing
  simulation/world types while `simulation/people/` imports `src/entities/`
  creates a new top-level layer with no row in `docs/ARCHITECTURE.md`'s
  authority map — a placement decision a new design must make explicitly.
- **One authority (rule 2) — unresolved by design then, blocking now.** PR #72
  freezes rather than replaces the scalar/household-cohort authorities. The
  roadmap wiki is explicit that "households rather than the aggregate count
  as the source of population" is still-to-come Phase 8 work; personhood is
  precisely that step, so the new design must state which store owns
  residents, which owns households, and how cohorts summaries are derived
  after cutover, instead of leaving three counts that can disagree.
- **Composition/testing (rules 6–7) — genuinely good.** Explicit constructor
  wiring, no globals, RED-style contract tests per module, atomic batch
  restore. This is the strongest part of the branch and should be kept.

## 3. Salvage table — concrete reusable ideas

| Idea | Historical file (branch) | Reuse note for the new design |
| --- | --- | --- |
| `person:<positive int>` IDs, `createPersonId`/`personSequence` validation | `src/simulation/people/PersonTypes.ts` (PR #72 & archive, identical) | Keep scheme; sequence must be monotonic and never reused (persist next-id with V27). |
| `PersonRecord` minimal shape + provenance (`bootstrap_background` / `simulated_event` / `imported_fact`) | `PersonTypes.ts` (PR #72) | Keep fields; add home building + household cohort ref, band/tenure or derive from placement; align life stage with `AGE_GROUPS`. |
| Location as discriminated union (`unknown` / `building` / `network`) | `PersonTypes.ts` (PR #72); C++ mirror diverges to nullable location (`cpp/.../SocioeconomicRuntime.hpp`, stack-3) | Pick one shape and record the divergence; `unknown` is honest for pre-trip people. |
| Store: numeric-sort listing, `livingResidents()`, `markDead` retains identity | `people/PersonStore.ts` (PR #72) | Keep; add checkpoint snapshot/restore and resume-safe ordering tests. |
| Atomic batch creation (validate whole batch before any mutation) | `people/PersonEntityBridge.ts`, `people/PersonPersistence.ts` (PR #72) | Keep pattern without the registry: parse+validate all refs, then commit store+households together. |
| Bootstrap contract: exactly one person per resident, deterministic, provenance-tagged, isolated named RNG stream (`demographics/person-bootstrap`), exact restore consumes no bootstrap stream | `people/PersonBootstrapSystem.ts` + core wiring + `tests/person-core-integration.test.ts`, `tests/save-v9-personhood.test.ts` (PR #72) | Keep contracts; replace null home/household and name/lifeStage rolls with placement/cohort-driven generation. Consider dotted stream name to match current `world.*` precedent. |
| Population projection snapshot (`population` / `totalPersonRecords` / `nonresidentLiving` / `deceased`) | `people/PersonPopulationProjection.ts` (PR #72) | Keep; reconcile with housed+unplaced accounting. |
| Invariant check list (bijection, deceased-not-resident, household ref, projection==count) | `people/PersonInvariantSystem.ts` (PR #72) | Rewrite as pure validator over store + households + housing, registered like `households-match-housing`. |
| Deep-frozen snapshot builder | `people/PersonSnapshot.ts` (PR #72) | Keep for inspector/diagnostics read models. |
| Strict payload parser (duplicate IDs, deceased-resident, malformed fields, deep isolation) | `people/PersonPersistence.ts` + `tests/person-persistence.test.ts` (PR #72) | Keep; extend to dangling-ref corruption cases. |
| Save router semantics: pinned hydrator personhood-free; canonical hydrate migrates exactly once; exact restore rejects population mismatch | old `src/save/saveV9.ts` (PR #72) / `src/save/saveV8.ts` (archive) + `tests/save-v9-personhood.test.ts` | Re-home as V27-over-V26; validate people against candidate core before committing. |
| Master invariants, Active/Scheduled/Dormant model, scale tiers, Tier A/B/C entity rule | `docs/superpowers/specs/2026-08-25-civic-foundry-individual-sim-master-roadmap-design.md` (all plan refs, PR #69) | Product-level north star; cite rather than copy into new spec. |
| 10-task plan structure, file list, RED snippets, perf-gate sketch | `docs/superpowers/plans/2026-08-25-phase-3r-personhood-core.md` (`final3` only) | Reuse task decomposition; fix spec cross-ref; add missing checkpoint/household/labor/trip tasks. |
| Persistence architecture, non-goals, rollback containment | `docs/superpowers/specs/2026-08-25-phase-3r-personhood-v9-integration-design.md` (PR #72 & archive) | Update version numbers (V8/V9 → V26/V27) and core structure (`SimulationCoreBase`). |
| Re-stack procedure, 100k CI / 1M stress gates | `docs/superpowers/plans/2026-08-25-phase-3r-personhood-v9-execution.md` (`final13`, PR #72) | Keep gates as acceptance criteria; actually implement the perf test this time. |
| Sparse-column registry storage (columns + override map) | `cpp/engine/src/socioeconomic/SocioeconomicRuntime.cpp` + header (stack-3, commits `878498df`, `6ddf21a3`) | C++-mirror input only; relevant if/when the native mirror reaches personhood. |
| Transactional labor binding: staged clear-and-apply with rollback, worker↔person consistency | `cpp/.../SocioeconomicIntegration.cpp` (`EconomyPersonhoodIntegrator`, stack-3; commits `0d07ecb9`, `ef53efdb`) | Best historical sketch for 6R labor↔person reconciliation; port the *protocol*, not the code. |
| Age→life-stage thresholds (child <13, teen <18, adult <65, senior ≥65), `PopulationFidelity` enum | `cpp/.../SocioeconomicPersistence.cpp`, `SocioeconomicRuntime.hpp` (stack-3) | Reference values for life-cycle work; reconcile with `LIFE_CYCLE_RULES`/`AGE_GROUPS` on main. |
| Personhood test contracts (30 cases across 8 `person-*` files) | `tests/person-*.test.ts` (PR #72) | Salvage test names/scenarios into existing test files on main. |

## 4. Risks

1. **ts-count guard.** Any verbatim revival adds 41 `.ts` paths and fails
   `verify:fast` at its third step. The new slice must fold people code into
   existing files (precedents: `PopulationSystem.ts`, `save/saveV9.ts`) or
   remove equivalent files — an owner decision, never a ledger edit.
2. **Stale save versions.** V8/V9 personhood envelopes collide with landed
   1R/2R meanings; head is V26. Designing V27 means re-homing all router
   semantics, updating version pins in older save tests and Python smokes,
   and re-validating against V20–V26 fields (households, life-cycle, posted
   balances, crash targets, signal timing, curb regulation, water supply)
   that PR #72's envelope does not contain.
3. **Checkpoint and life-cycle breakage.** Today's checkpoint restores
   `population` unconditionally and life-cycle adjusts it via `restore()`;
   PR #72's throwing/inert facade breaks both. A mid-tick fault after
   cutover is exactly the path that must roll people back byte-identically —
   people state must be in `AuthoritativeTransactionCheckpoint.ts`.
4. **Double (triple) population truth.** Scalar population, weighted
   household cohorts (fractional, with shadow money), and explicit persons
   must not coexist as independent authorities. Bootstrap with null
   household/home would also fail the spirit of
   `validateHouseholdsAgainstHousing` (every cohort person must equal placed
   residents per allocation) and corrupt the calibrated travel-demand
   derivation, which assumes the legacy mix at formation.
5. **Labor and trips are untouched by PR #72.** 6R pools derive skill from
   income band and workforce from `population × 0.5`; `PersonTripSystem`
   cohorts are weighted. The roadmap's "no synthetic workers/travelers"
   invariants remain unmet by the historical code — budget design time for
   both, and note the naming collision with `PersonTripCohort`/`personTrips`.
6. **Scale is asserted, not measured.** `PersonStore.list()` sorts on every
   call and the bridge re-projects the full roster per batch; Task 9's 100k
   test was never implemented. 100k/1M claims must be re-earned with tests
   inside the existing perf-evidence pattern before any scale promise.
7. **Entity-registry gravity.** Reviving `src/entities/` drags in a
   superseded PR #89 stack, a new top-level layer, and ~79 tests of
   fastpath contracts — scope creep that has already stalled once. Decide
   explicitly: minimal identity inside existing systems first.
8. **Label rot.** "Phase 3R personhood" now collides with landed
   Transportation 3R; Stack 7 already flagged the rename. New work should be
   named under Phase 8 (Households & People) continuation to avoid
   re-creating the confusion in docs, branches, and save version names.
9. **C++ divergence.** Stack-3's person shape (nullable location, age,
   employment/income sparse fields, lifecycle stepping) evolved separately
   from the TS `PersonRecord`. Treating either as "the accepted model"
   without reconciliation creates a parity debt in the native mirror.

## 5. Recommended consolidation (list only — nothing deleted here)

After the new personhood design lands and the product owner confirms:

| Refs | Recommended action | Condition |
| --- | --- | --- |
| `plan/phase-3r-personhood-core`, `-v2`, `-v3`, `-v4`, `-v5`, `-real`, `-real2`, `-final`, `-final2` (9 refs @ `0dabda11`) | Delete remote refs | Commit `0dabda11` remains reachable via `design/full-individual-sim-roadmap`, `final3`, and PR #69 history. Zero unique content (verified empty pairwise diffs). |
| `plan/phase-3r-v9-restack`, `-final`, `-final2` … `-final12` (13 refs @ `432b8c24`) | Delete remote refs | Tip remains reachable via `archive/phase-3r-personhood-core-pre-v9`. Zero unique content. |
| `plan/phase-3r-personhood-core-final3` (`8fd8ec80`) | Keep until new design cites it, then archive-tag and delete ref | It is the canonical plan candidate (Section 1.3). |
| `plan/phase-3r-v9-restack-final13` (`eb6c6592`) | Keep until new design cites it, then archive-tag and delete ref | Sole carrier of the v9-execution plan outside PR #72. |
| `design/full-individual-sim-roadmap` (`0dabda11`, PR #69) | Keep while it is the roadmap of record; close PR #69 and archive ref only when the new design explicitly supersedes §8's phase sequence | Stack 7 classed it "Active design / Preserve." |
| `archive/phase-3r-personhood-core-pre-v9` (`432b8c24`) | Keep as the named archive (its purpose); optionally delete after V27 slice lands and tags exist | Already the designated backup for the restack family. |
| `feature/phase-3r-personhood-core` (PR #72, `b48a9128`) | Close PR #72 under its 3R label (do not retarget); keep branch until V27 slice lands, then archive-tag (`archive/personhood-ts-2026-08-26`) and delete ref | Code is the salvage source; classification doc already requires rename/reclassify before any integration. |
| `feature/stack-3-cpp-economy-personhood-prism` (`5bc6d7cb`) | **No personhood-driven action** — belongs to the C++ Stack 3 consolidation decision | Its personhood content is C++-mirror-only (Section 1.2). |
| Commits `0dabda11`, `8fd8ec80`, `432b8c24`, `eb6c6592`, `b48a9128` | Consider lightweight tags before any ref deletion | Tags preserve the archaeology trail independently of branch hygiene. |
| `docs/repository/BRANCH_PR_CLASSIFICATION.md` rows #69/#71/#72 | Update in the follow-up docs slice (not here) | Records the owner decision this report recommends. |

## Appendix — evidence anchors

- Main at inventory time: `origin/main` = `4f965585495daa6ffc53fd98f53d81789a2f2bb9`,
  `serializeCore(): SaveV26` (`src/save/save.ts:66`), V26 = `0.26.0-water-supply`.
- Merge-bases: `747b45fe` (2026-08-24, plan/design family, main +1,123);
  `b063ef10` (2026-08-24, archive/restack family, main +1,213);
  `f8771e96` (2026-08-25, PR #72, main +1,066);
  `28417765` (2026-09-01, stack-3, main +618).
- Identical-tree groups: `0dabda11`/`2fbc16c1` (10 refs) and
  `432b8c24`/`112cc6e4` (14 refs) by `git rev-parse <ref>` and
  `<ref>^{tree}`; pairwise diffs empty except `final3` (+955-line plan) and
  `final13` (+630-line plan over archive).
- PR #72 vs archive: 12 of 14 shared `people/`+`entities/` modules
  byte-identical; `EntityProjection.ts` and `LegacyV7EntityProjector.ts`
  differ by partition-index fastpaths (115 insertions, 49 deletions);
  save layer differs V8→V9 as described.
- Greps on PR #72 new src: `Math.random`/`Date.now` none;
  `Object.keys` only in `EntityRegistry.ts:55,62,63` (63 unsorted);
  app/ui/rendering imports none.
- Current-main anchors: `HouseholdRegistry` and scalar `PopulationSystem`
  in `src/simulation/population/PopulationSystem.ts`;
  `SkilledLaborMarket` in `src/simulation/economy/LaborMarketSystem.ts:74`;
  `PersonTripSystem`/`PersonTripCohort` in
  `src/simulation/mobility/PersonTripSystem.ts:5,19`;
  checkpoint population/household lines in
  `src/simulation/core/AuthoritativeTransactionCheckpoint.ts:22,84-85,106,163-164`;
  ts-count guard in `scripts/cpp/check-ts-rewrite-monotonic.mjs:45`
  (baseline 326 = current 326).
