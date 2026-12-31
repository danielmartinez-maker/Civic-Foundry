# Kernel and Simulation Overhaul — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking. Each phase below is one roadmap claim: claim it, implement it, land it, then claim the next. Do not claim two phases at once.

Status: approved by the owner, 2026-12-26. Design, audit evidence, shortcomings, target architecture, Cities: Skylines mapping, keep/replace/delete, risks, and owner questions are in the paired [spec](../specs/2026-12-26-kernel-simulation-overhaul-design.md). Section numbers below (§7) continue the spec's numbering so cross-references in both documents stay stable.

**Goal:** Replace Civic Foundry's aggregate, scalar-driven simulation core with a deterministic agent-and-field kernel in the spirit of Cities: Skylines 1 and 2 — real households with jobs and trips, local accessibility and land-value fields, capacity-conserving services, network utilities, and a reconciled economy — without losing the determinism, save-validation rigor, and test harness that are the project's real assets.

**Architecture:** A new `prism-kernel` layer inside `prism-city` (no new crate until Phase 2 proves the boundary): typed generational IDs and arena stores replace string/cell identity; a phase scheduler with declared read/write sets replaces the hand-ordered `City::step()`; household agents and grid fields replace fractional cohorts and citywide scalars; a command journal makes sessions replayable. Existing authoritative systems (firm ledgers, developer pro-formas, transit operations, dispatch, water apportionment) are kept and re-plumbed, not rewritten.

**Tech Stack:** Rust (pinned toolchain in `engine/prism/rust-toolchain.toml`), serde/serde_json with `float_roundtrip`, libm via `prism_domain::math`, wasm-bindgen 0.2.130, Node 22, Electron 44. No new dependencies unless a phase explicitly says so and the owner approves.

**Audited state:** `main` at `46926af8` (PR #991, 2026-12-26), fresh clone, read-only text audit of `engine/prism/` (148k lines of Rust; `city` 65k, `game` 33k, `domain` 16k, `art` 14k, `web` 9k, `view` 6k, `world` 4k), `AGENTS.md`, `docs/ARCHITECTURE.md`, `docs/MASTER_SPEC_AND_ROADMAP.md`, and the December superpowers plans. No builds or tests were run for this audit; performance figures are the repository's own recorded benchmarks, cited as such. Main moves ~100 PRs/day, so re-verify every file citation against current main before claiming a phase.

## Global Constraints

- Determinism is non-negotiable and unchanged in kind: same save, same edits, same ticks ⇒ byte-identical save. Stable defined iteration order, seeded RNG streams and stateless hash draws only, transcendentals only from `prism_domain::math`, no wall-clock, no `HashMap` iteration order in any authoritative path.
- One authority per piece of state (AGENTS.md rule 2). Every phase names the owner of each new piece of state and deletes or demotes the old owner in the same phase. No phase may leave two sources of truth standing.
- Saves: never reinterpret an existing format. New state is an optional field omitted at default unless a `docs/SAVE_FORMAT.md` bump rule applies, in which case the phase names the rule, reserves the version, and ships migration + round-trip/corruption/continuation tests. V9–V34 and format 1 keep loading through every phase.
- `futures.txt` changes only in phases that intentionally change how cities develop, and the PR says so and includes a `PRISM_TEXTS` diff summary. Phases marked "no futures change" must prove it.
- Claim protocol per phase: one AVAILABLE package, unique PIN, claim-only PR self-merged, verify on main, branch `feature/<id>-<pin>-<slug>`, ID+PIN in every PR. ANA-05 (15538) and CIV-04 (80938) are open claims and are not touched, absorbed, or blocked by this plan; phases that would edit `city/insight.rs` or `waste_sites.rs` wait for those to land or coordinate file overlap explicitly.
- No phase may regress the recorded benchmark fixture: 81×81 / 10,000 people, median tick 11.1 ms, month 713 ms native (`docs/PERFORMANCE_BENCHMARKS.md`). Phases 1–3 must improve or hold it; the month spike target is <150 ms by end of Phase 3.
- Stop conditions: if a phase cannot meet its Review Focus scenarios, stop and ask the owner before merging. Do not weaken a test, loosen an assertion, or re-record `futures.txt` to make a phase pass.

## Review Focus

1. A player demolishes a home and rebuilds on the same lot: no stale reference (trip, job, school seat, service call) may bind to the new building (Phase 1).
2. The same played session, replayed from its command journal on a fresh load, produces a byte-identical save; a single flipped command is detected at the first differing tick (Phase 2).
3. A 40,000-person city runs a full month with no single tick over 150 ms native, and speed 4 is actually achieved, not just due (Phase 3).
4. Two identical neighborhoods, one beside the job center and one across the map, develop differently: density, land value, rents, and who moves in all diverge (Phases 4–6).
5. Doubling a district's population against fixed fire capacity measurably worsens its fire access; adding a station restores it. Coverage can no longer be double-counted (Phase 7).
6. Every cent a household pays in rent is a cent a landlord receives; the sum of all ledgers is zero at every month end (Phase 9).
7. A save from format 1 loads into the final phase, plays 600 ticks, saves, reloads, and continues byte-identically (every phase).

---

## 7. Phased implementation plan

### 7.1 Roadmap mapping

New packages use collision-free IDs from the current register maxima (KRN→05, PRF→07, PER→05, HOU→06, TRN→08, URB→06, CIV→06, UTL→11, ECO→08, MOD→07, GAM→02, ANA→07). Each phase is one claim. Relationship to existing rows:

- **Absorbs:** PRF-03 remainder (parallel tick) into Phase 3; PRF-04 (deterministic reductions) into Phase 3 — coordinate with its current claim (89587) or wait; PER-01…04 (personhood P2–P5) into Phase 4 — PER rows are AVAILABLE, so this plan supersedes them with PER-05 and the PER-01…04 rows are marked SUPERSEDED with a pointer; MOD-03 remainder (replay) into Phase 2; MOD-04 (data-driven assets) into Phase 11.
- **Supersedes:** ENG-01…05 (overtaken by ADR 0004/0005); KRN-02's stale TS scope is reconciled in Phase 1 (its RNG-audit intent folds into the determinism hardening; if KRN-02 lands first, Phase 1 shrinks accordingly).
- **Leaves untouched:** ANA-05 (15538), CIV-04 (80938), and all other CLAIMED rows. Phases editing overlapping files (insight, waste) sequence after those land or coordinate explicitly.
- **ADR 0008** lands with Phase 1 (authority/scheduling/persistence boundaries).

Dependency order is strict for Phases 1–4 (identity → journal/scheduler → performance → agents); Phases 5–11 depend on 4 and may reorder among themselves if claims and file overlap allow, except 6 before 10 (fields before district policies that read them) and 9 after 4 (ledger needs household agents).

**State (2026-12-30): all twelve phases are built and merged.** A ticked step does not mean that it was built as written: each phase says below what changed and why. Two goals for a city of 40,000 people are not quite met: some ticks take more than 150 ms, how many depends on the machine, and it plays at about normal speed and not at speed 4.

### Phase 1 — KRN-05: Typed identity and single authorities

**Goal:** Every entity has one typed, generational ID and one store; buildings and land each have one authority; no string identity remains in authoritative state.

**Files:** `city/src/kernel/` (new: `id.rs`, `store.rs`), `city/src/buildings.rs`, `city/src/lots.rs`, `domain/src/cadastre/`, `domain/src/compat/city_save.rs`, `docs/adr/0008-kernel-authority.md` (new), `docs/ARCHITECTURE.md` (rewrite TS sections), roadmap register.

- [x] **Step 1: Failing tests** — `demolished_and_rebuilt_building_gets_a_new_identity`, `stale_building_id_resolves_to_none`, `lot_and_standing_building_are_the_same_entity`, `parcel_is_the_only_land_identity`, `save_round_trip_preserves_ids_and_generations`, `format_1_save_loads_with_identical_city` (aggregate conservation: population, money, placements).
- [x] **Step 2:** Run; expect compile failures on missing kernel types.
- [x] **Step 3: Implement** stores + IDs; migrate buildings, parcels, firms, transit, services, utilities, vehicles, trips; delete string IDs, `lot_id` text, `localeCompare` ordering, `Number` wrapper; single `Building` and parcel entities; save sections per store behind format-1-compatible optional fields where possible, else name the bump rule and reserve.
- [x] **Step 4:** Full gate; `futures.txt` unchanged or re-recorded with `PRISM_TEXTS` diff proving only identity representation changed.
- [x] **Step 5:** Docs + ADR 0008 + roadmap reconciliation (ENG superseded, KRN-02 scope, V1–V8 claim resolved). Commit.

**Acceptance:** Review Focus 1 and 7; zero `id: String` in authoritative city/domain state (grep-proven in PR); benchmark fixture not regressed.

**Done in KRN-08 (73496).** A building on a lot and what stands there share one identity. Until then a building that replaced another at once, as developers do, kept the floors, the age and the claims of the old one. Changes to this plan: the two records of a building stay apart, and there is no `ParcelId` and no save format 3, as they would change nothing for players. The reasons are in [ADR 0008](../../adr/0008-kernel-authority.md).

**Done in KRN-07 (11860).** Each kind of numbered thing has a type of its own, which reads and writes its names. Changes to this plan: their counters never repeat a number, so they need no generation and no store; and they stay in the order of their names, as another order would change every city for nothing.

### Phase 2 — KRN-06: Phase scheduler and command journal

**Goal:** `step()` becomes a declared-access phase scheduler; every player edit is a journaled command; sessions replay byte-identically; undo is journal truncation.

- [x] **Step 1: Failing tests** — `scheduler_orders_systems_by_declared_dependencies`, `dependency_cycle_is_refused_at_startup`, `replayed_session_matches_played_session_byte_for_byte`, `flipped_command_is_detected_at_first_differing_tick`, `undo_truncates_journal_and_restores_prior_state`, `phase_error_aborts_to_last_committed_boundary`.
- [x] **Step 2:** Run; expect failures (no scheduler/journal types).
- [x] **Step 3: Implement** system registry (name, cadence, read/write sets, phase), explicit snapshot reads replacing stale-report folklore, transactional phase commit, `Command` enum covering every player edit, journal in save with checkpoint compaction, replay tool extending `game/examples/replay_audit.rs`.
- [x] **Step 4:** Gate; futures unchanged (scheduling must be semantics-preserving; any change is a bug or a deliberate, documented reorder with re-record).
- [x] **Step 5:** Docs (`SIMULATION.md` rewrite), MOD-03 remainder closed. Commit.

**Acceptance:** Review Focus 2 and 7; every `step()` call site is a registered system; no system reads undeclared state (enforced by view types, not convention).

**Changed when it was built (2026-12-28; the owner allowed changes to phases):** the journal is not in saves but in a recording that players download; undo loads the city from before an edit and brings back its journal, instead of playing the journal again; the order of systems is a table and not worked out from declared reads and writes; a failed tick is not rolled back. Reasons are in [ADR 0009](../../adr/0009-journal-and-systems.md). So these planned tests do not exist: `scheduler_orders_systems_by_declared_dependencies`, `dependency_cycle_is_refused_at_startup` and `phase_error_aborts_to_last_committed_boundary`.

### Phase 3 — PRF-07: Amortized passes, pathfinding cache, deterministic parallelism, perf gate

**Goal:** No tick spikes: month/round work amortizes across ticks; pathfinding is cached and budgeted; disjoint systems run in parallel with worker-count-independent results; CI enforces budgets.

- [x] **Step 1: Failing tests** — `month_work_completes_before_month_end_without_spike_ticks`, `amortized_and_atomic_months_produce_identical_saves`, `path_cache_hit_matches_fresh_search`, `network_edit_invalidates_only_affected_paths`, `one_worker_and_many_workers_produce_identical_saves`, `benchmark_fixture_within_budget` (CI).
- [x] **Step 2:** Run; expect failures.
- [x] **Step 3: Implement** amortized cadence in scheduler (budget + deadline + persisted cursor), pathfinding service with cache/invalidation/request budget, deterministic partitioned reductions, parallel execution of disjoint-write systems, benchmark fixtures at 10k/40k/100k with CI thresholds, `PERFORMANCE_BUDGETS.md` rewritten to describe the real gate.
- [x] **Step 4:** Gate; futures unchanged.
- [x] **Step 5:** Docs; PRF-03/PRF-04 remainders closed or reconciled. Commit.

**Acceptance:** Review Focus 3 (40k month, no tick >150 ms native; speed 4 achieved); 10k fixture month spike <150 ms; perf gate red on deliberate regression (proven in PR).

**Changed when it was built (2026-12-28 and 29; the owner allowed changes to phases):**

- Work is spread by what tick it happens in, in the table of systems, and homes send out travelers in ten groups. So there is no budget, no deadline and no cursor in saves. Cities develop differently, and `futures.txt` was recorded again; the plan kept futures as they were.
- There is no cache of paths. Costs of streets change with traffic every tick, so a cache would seldom be right. That was not measured; what was, tables of distances, did not make searches faster.
- A tick still runs on one thread, and PRF-04 stays with its claim. Several threads were not tried.
- `benchmark_fixture_within_budget` is `game/tests/pace.rs`, which compares times of one run with each other and so works on any machine. It runs in CI with 2,000 people; larger cities are timed by hand. Of the other planned tests, only `a_city_loaded_between_two_rounds_goes_on_in_the_same_way` is close to one, `amortized_and_atomic_months_produce_identical_saves`.
- The goals for speed are met in part. With 10,000 people a month takes about 150 to 200 ms, depending on the machine, instead of under 150. With 40,000 the longest usual ticks take about a second, not 150 ms, and 5.7 ticks are played in a second. Journeys are most of what is left, and Phase 5 replaces how traffic flows, so the rest of that goal moves there. No city of 100,000 was tried.

What was measured is in [the benchmarks](../../PERFORMANCE_BENCHMARKS.md).

**Later, in PRF-03 (2026-12-30):** a grown city of 40,000 people takes about 290 ms for a tick instead of 400 or more, and its slowest ticks about 1.6 seconds instead of 2.3 or more. See [Grown cities](../../PRF03_GROWN_CITIES.md). The goal of 150 ms is still not met.

**Later that day:** in the optimized build, the slowest ticks with 10,000 people take 131 to 154 ms, which is about the goal for that size. With 40,000 people the longest takes about 740 ms, at the end of a month in which firms settle; rounds of services take about 350 ms and journeys 150 to 260 ms. Only some parts of the end of a month can run in other ticks, see [What can leave the end of a month](../../PRF03_GROWN_CITIES.md#what-can-leave-the-end-of-a-month).

**On 2026-12-31:** with 40,000 people, 2 to 5 of 330 ticks took more than 150 ms while the machine was quiet, and 8 to 206 in later runs of the same build while it was not. The goal is not met. A tick takes 92 to 159 ms on average, so that the city plays 6 to 11 ticks a second. Speed 4 would be 40. See [What is left](../../PRF03_GROWN_CITIES.md#what-is-left).

### Phase 4 — PER-05: Household agents and person records

**Goal:** Population is households and persons with identity, age, education, job, school, health, and money; cohorts become derived; migration is a flow.

- [x] **Step 1: Failing tests** — `household_agents_conserve_population_and_money_on_migration_from_cohorts`, `newcomers_arrive_in_proportion_to_vacancies_and_jobs`, `children_age_into_school_then_work_then_retirement`, `mortality_applies_at_all_ages_by_health`, `households_form_and_dissolve`, `derived_cohorts_equal_agent_counts`, `education_distribution_responds_to_schooling_quality`.
- [x] **Step 2:** Run; expect failures.
- [x] **Step 3: Implement** `Household`/`Person` stores; deterministic cohort→agent expansion migration (seeded, conservation-tested); lifecycle (birth, aging, education progression, employment states, retirement, death, household formation/dissolution, homelessness as a state with services interaction); housing search by household preferences over local fields (fields arrive Phase 6; until then, existing home scoring per household); labor matching persistent (hire/fire, unemployment duration per person); save bump under named rule (agent state has no truthful cohort default) with format-1 migration.
- [x] **Step 4:** Gate; futures re-recorded deliberately (cities develop differently now) with diff summary.
- [x] **Step 5:** Docs; PER-01…04 superseded; HOU rows reconciled. Commit.

**Acceptance:** Review Focus 7; 100k-resident fixture within tick budget; no fractional people remain (grep-proven: no `f64` population/cohort counts).

**Done (2026-12-29):** as planned, with these differences. "No `f64` counts" holds for what is stored: persons, households, jobs of people and cents are whole. Reports that are counted from them, and events in saves, still have the type `f64`, with whole values. What the city trained at the college (EDU-02) and trips to work (TRN-08) do not know single persons yet. A month of 100,000 people takes about 13 ms, but traffic keeps a whole city of that size from being playable. See [People and households](../../PER05_PEOPLE.md) and [the benchmarks](../../PERFORMANCE_BENCHMARKS.md).

### Phase 5 — TRN-08: Activity trips, mode choice, traffic flow, transit infrastructure

**Goal:** Trips come from real assignments; mode choice is heterogeneous; traffic spills back; parking and freight obey weight; transit has infrastructure and deletable lines.

- [x] **Step 1: Failing tests** — `commute_destination_is_the_assigned_workplace`, `school_trips_go_to_assigned_schools`, `mode_choice_varies_with_income_car_ownership_and_fare`, `congested_link_refuses_inflow_and_queue_spills_back`, `parking_consumes_one_space_per_trip`, `freight_trucks_queue_at_junctions`, `deleting_a_line_rescues_passengers`, `metro_without_track_carries_nobody`.
- [x] **Step 2:** Run; expect failures.
- [x] **Step 3: Implement** activity generation + departure slots, gravity shopping/leisure, logit mode choice, bundle = true trip count, link-queue flow with spillback over existing junction model, parking by weight, truck queueing, tram/BRT right-of-way effect, metro track requirement, line/stop deletion.
- [x] **Step 4:** Gate; futures re-recorded deliberately.
- [x] **Step 5:** Docs; MOB rows reconciled. Commit.

The phase comes in slices:

- **First slice:** commutes to real employers, pupils to their schools, shops by size and nearness, a split between ways that are about as good, and a parking place for each car. People who are still on the road do not leave again, which had made queues endless. One trip stands for about ten people, at most four for each building and purpose, so that a city of 40,000 is not slower. See [Journeys to real places](../../TRN08_JOURNEYS.md).
- **Second slice:** full streets hold others back, trucks queue at junctions, trams and BRT have lanes of their own on wide streets, metro lines need tunnels, and lines and stops can be deleted. Tunnels are dug by a button between the stations of a line instead of being drawn cell by cell. See [Full streets, tunnels and lines that end](../../TRN08_STREETS.md).
- **Third slice:** journeys count where they begin and end, so prices, building, firms and stress follow the access of each place. People walk to stops, which they never did, and give up waiting after a while. See [How good journeys are, place by place](../../TRN08_ACCESS.md).

**Done (2026-12-29)** with these differences: tunnels are dug by a button for each line, one trip stands for about ten people, with at most four for each building and purpose, and people walk to stops and give up waiting. The tests have other names than in step 1. Of the goal that no tick takes more than 150 ms with 40,000 people, the mean is about 250 ms and the slowest ticks take about 2 s. ANA-07 takes that up again.

**Acceptance:** Congestion emerges from assignment (closing a bridge measurably reroutes and delays named commutes); transit ridership responds to fare/headway/land-use changes in tests.

### Phase 6 — URB-06: Fields, land value, building lifecycle

**Goal:** Accessibility, land value, and environmental fields drive local decisions; buildings level and abandon; all districts and mixed-use are reachable.

- [x] **Step 1: Failing tests** — `identical_neighborhoods_at_different_accessibility_diverge`, `land_value_tracks_transaction_prices_where_they_exist`, `building_levels_up_with_occupancy_and_access`, `neglected_building_is_abandoned_then_reoccupied_at_lower_price`, `mixed_use_builds_under_mixed_use_district`, `rci_demand_equals_measured_unmet_need`.
- [x] **Step 2:** Run; expect failures.
- [x] **Step 3: Implement** field system (dirty-tile incremental diffusion, budgeted), accessibility by mode/purpose, land-value field with transaction calibration, environmental fields (air/noise/ground/water) persistent, local intensity caps, leveling/abandonment, district painting for all six districts, demand as measurement.
- [x] **Step 4:** Gate; futures re-recorded deliberately.
- [x] **Step 5:** Docs; URB rows reconciled. Commit.

**Acceptance:** Review Focus 4; global scalars (`person_accessibility` et al.) deleted as decision inputs (grep-proven), retained only as panel summaries if at all.

**Changed while it is built (from 2026-12-29; the owner allowed changes to phases):** the phase is built in slices, and the first does not wait for Phase 4.

- **First slice:** the share of all jobs and residents near each block of 8 × 8 cells changes prices, density and what families like, in place of one number for all lots. It is added to that number and does not replace it, as only journeys know about transit and walking. See [Nearness](../../URB06_NEARNESS.md).

- **Second slice:** a zone for apartments (`R5`), also over houses. Many jobs or people nearby now count by themselves, so the average quality of all journeys no longer keeps large cities low. `MU4` and `MU8` wait until households and firms can share a building, which touches what Phase 4 changes. See [Apartments](../../URB06_APARTMENTS.md).

- **Third slice:** prices, projects and firms use the services, power and water measured at a place, and firms open where people can get to. Averages of the city are left for demand, for how many can go to work (Phase 4 changes that part) and for opinion. See [Services and supplies by place](../../URB06_LOCAL_CONDITIONS.md).

- **Fourth slice:** owners give up empty buildings that nobody wants, and others take them over when they are cheap and in demand. There is no separate level of a building: renovation, replacement and rents by condition already do that, and now depend on the place. See [Abandoned buildings](../../URB06_ABANDONED.md).

- **Fifth slice:** street noise, abandoned neighbors and the prices of homes sold nearby change what land is worth. Dirt in the ground and in water moves to Phase 8, where pipes and sewage become networks. See [Noise, neighbors and sales nearby](../../URB06_SURROUNDINGS.md).

- **Moved to other phases:**
  - Demand as measured need, and `MU4` and `MU8`, go to Phase 9. Shops and factories get real customers and orders there, and households and firms can share a building once Phase 4 is done. Until then demand stays the score that it was, and decides how much is built in the whole city but not where.
  - `person_accessibility` and `freight_accessibility` still say how good journeys are in the whole city, and are the base that nearness changes. Phase 5 measures journeys by place and replaces them.
  - Dirt in the ground and in water goes to Phase 8.

**Done (2026-12-29)** with the differences above.

### Phase 7 — CIV-06: Capacity-conserving services, deathcare, secondary education

**Goal:** Coverage is assignment with decremented capacity; deathcare and high schools exist; fleet size is a player lever.

- [x] **Step 1: Failing tests** — `doubling_population_against_fixed_capacity_worsens_access`, `adding_a_station_restores_access`, `assigned_need_never_exceeds_facility_capacity`, `deaths_create_deathcare_demand_and_unmet_demand_harms_health`, `secondary_seats_constrain_education_progression`.
- [x] **Step 2:** Run; expect failures.
- [x] **Step 3: Implement** assignment-based access for all departments (schooling pattern generalized), deathcare (cemetery/crematorium, hearse dispatch), secondary schools, per-facility fleet sizing, incident rates from agent/building state.
- [x] **Step 4:** Gate; futures re-recorded deliberately. Coordinate with CIV-04 (80938) file overlap in waste.
- [x] **Step 5:** Docs. Commit.

The phase comes in slices:

- **First slice:** all departments share out what they can do, the nearest first, and players choose the size of fleets. Schools and access to education are worked out once. See [Services that run out](../../CIV06_SHARED_CAPACITY.md).
- **Second slice:** children go to elementary school from 6 and to a high school from 14 years, and finish school more often with a seat nearby. See [High schools](../../CIV06_HIGH_SCHOOLS.md).
- **Third slice:** cemeteries and crematoriums with hearses, and people fall ill where the dead wait. Hearses do not drive on the map; the length of their ways counts. See [Cemeteries and hearses](../../CIV06_FUNERALS.md).
- **Fourth slice:** how often buildings call for help follows the people who live there: their health, whether they have work and how full the building is. Before, each home counted as average.

**Done (2026-12-29)** with the differences above. The tests have other names than in step 1.

**Acceptance:** Review Focus 5.

### Phase 8 — UTL-11: Utility networks and heating

**Goal:** Power, water, sewage, and heating flow on networks with capacity, losses, priority shedding, and per-building connection state.

- [x] **Step 1: Failing tests** — `building_beyond_line_capacity_loses_supply`, `hospital_keeps_power_when_homes_shed`, `prolonged_outage_creates_abandonment_pressure`, `heating_demand_follows_season_and_insulation`, `sewage_overflow_pollutes_ground_field`.
- [x] **Step 2:** Run; expect failures.
- [x] **Step 3: Implement** network flow generalizing water apportionment to four utilities, edge capacities and losses, load-shedding priorities, connection state per building, heating plants and demand, sewage→ground/water pollution fields.
- [x] **Step 4:** Gate; futures re-recorded deliberately.
- [x] **Step 5:** Docs; UTL rows reconciled. Commit.

This phase began before Phase 4 was finished. It needs buildings and streets, but nothing of households. It comes in slices:

- **First slice:** power flows in lines along the streets, with capacities, losses and an order of who comes first. Services use power, come before homes, and do less without it. Long blackouts empty buildings until owners give them up, and nothing is decided by one utility ratio of the city any more. See [Power lines](../../UTL11_POWER_LINES.md).
- **Second slice:** pipes and sewers with capacities, and dirty ground where sewage overflows. See [Pipes, sewers and dirty ground](../../UTL11_PIPES.md).
- **Third slice:** heating by season and by the age of walls, heating plants, and cold homes in blackouts. See [Heating](../../UTL11_HEATING.md).
- **Fourth slice:** the prices of the whole city no longer follow one ratio of power and water. Each lot has its own.

**Done (2026-12-29).** The tests have other names than in step 1. What homes, shops and factories get on average still decides how many people and firms come to the city, as an average of what each building gets.

**Acceptance:** Utility failure is local and legible (inspector shows why this building is dark); no citywide utility ratio remains as a decision input.

### Phase 9 — ECO-08: Reconciled economy and dynamic prices

**Goal:** Household money is ledger money; prices and wages move within bounds; production chains are data-driven; gateways have moving prices.

- [x] **Step 1: Failing tests** — `rent_paid_equals_rent_received`, `all_ledgers_sum_to_zero_at_month_end`, `scarce_commodity_price_rises_and_glut_falls`, `tight_labor_market_raises_wages`, `import_price_moves_with_regional_supply`, `household_bankruptcy_has_consequences_without_money_creation`.
- [x] **Step 2:** Run; expect failures.
- [x] **Step 3: Implement** household accounts in double-entry ledger, bounded price/wage adjustment, chain definitions from data files (Phase 11 format, minimal version here if 11 hasn't landed), gateway price dynamics, professional/care occupations with education gates.
- [x] **Step 4:** Gate; futures re-recorded deliberately.
- [x] **Step 5:** Docs; ECO/FIN rows reconciled. Commit.

The phase comes in slices:

- **First slice:** prices of goods, prices of the region and wages move within limits. Every payment of households has two sides, landlords get what renters pay, and owners can go bankrupt. See [Prices, wages and the money of households](../../ECO08_PRICES.md). Households have books of their own instead of accounts in the ledger of firms, because both count in units of a different size.
- **Second slice:** offices with professional jobs, shops that share their customers, and demand by the jobs that a city lacks. See [Offices, customers and jobs that are missing](../../ECO08_OFFICES.md). Production chains as data move to Phase 11, which brings the files for them.
- **Third slice:** a mixed-use zone (`MU4`) with homes above shops and offices, which Phase 6 left for later. `MU8` stays unused. See [Homes above shops](../../ECO08_MIXED_USE.md).

**Done (2026-12-30)** with the differences above. Only owners can go bankrupt, and jobs in care stay with the city's services.

**Acceptance:** Review Focus 6.

### Phase 10 — GAM-02: Painted districts, policies, milestones

**Goal:** Players paint districts and set per-district policies; milestones unlock capabilities and tiles.

- [x] **Step 1: Failing tests** — `district_policy_applies_only_inside_the_district`, `milestone_unlocks_tool_without_changing_simulation_truth`, `locked_system_still_simulates`, `district_tax_modifier_moves_development_across_the_boundary`.
- [x] **Step 2:** Run; expect failures.
- [x] **Step 3: Implement** district painting + policy sets (tax, funding, density/height, traffic), milestone progression and unlocks, goals tied to chosen rewards.
- [x] **Step 4:** Gate; futures re-recorded only if default policies change development.
- [x] **Step 5:** Docs; POL/GAM rows reconciled. Commit.

**Acceptance:** A policy district visibly diverges from its neighbor in a played-city test.

**Done in GAM-02 (66022).** See [Policy areas, and tools step by step](../../GAM02_POLICY_AREAS.md). Changes to this plan:

- Tools come step by step only if the player wants that. The spec left open whether that suits the sandbox, so all tools stay the default.
- Land is not unlocked. The map has no tiles.
- Traffic rules keep through traffic away. Bans for trucks or parking do not exist yet.

### Phase 11 — MOD-07: Data-driven definitions and mod manifest

**Goal:** Content is data: definitions load from validated files; saves name their definition set; unknown definitions fail legibly.

- [x] **Step 1: Failing tests** — `new_building_definition_loads_without_code_change`, `invalid_definition_file_is_refused_with_named_error`, `save_with_unknown_definition_names_the_missing_definition`, `declared_fallback_substitutes_with_warning`, `balance_constants_come_from_definition_files`.
- [x] **Step 2:** Run; expect failures.
- [x] **Step 3: Implement** definition registry + schemas + versioning, migrate all const tables and triaged constants, mod manifest (name, version, definition files, compatibility), `BALANCING.md` generated or deleted.
- [x] **Step 4:** Gate; futures unchanged with stock definitions (proven), changed only under a test mod.
- [x] **Step 5:** Docs; MOD-04 closed. Commit.

**Acceptance:** A test mod adds a building type, a commodity, and a policy, plays 600 ticks, saves, reloads, continues byte-identically.

**Done in MOD-07 (96738).** See [Mods, and the game's own data](../../MOD07_MODS.md). Changes to this plan:

- A mod is one file, and saves contain it. So nothing can be missing, and there is no `declared_fallback_substitutes_with_warning` test: a stand-in for a building is never needed.
- Mods bring buildings, goods, trades and sets of rules. Services, utilities, streets and transit are data of the game, but mods cannot change them, as much of the code knows each of their kinds.
- Of the constants, those that define things moved to files. Algorithm parameters stay next to their code.
- Entities refer to definitions directly and not by interned ids, which saves a search each time.
- `BALANCING.md` is deleted.

### Phase 12 — ANA-07: Diagnostics, invariants, and documentation truth

**Goal:** The overhaul is observable and the docs describe the game that exists.

- [x] **Step 1: Failing tests** — `invariant_checker_catches_planted_conservation_violation`, `field_inspector_explains_land_value_at_a_parcel`, `agent_inspector_traces_a_household_month`, `docs_name_no_retired_typescript_systems` (policy check).
- [x] **Step 2:** Run; expect failures.
- [x] **Step 3: Implement** invariant checker (people/money/goods/capacity conservation) runnable in tests and debug builds, field/agent inspectors, property-test harness decision executed, `ARCHITECTURE.md`/`SIMULATION.md` final rewrite, roadmap §4 boilerplate replaced for touched prefixes.
- [x] **Step 4:** Gate (`npm run verify:full`).
- [x] **Step 5:** Docs; closeout evidence. Commit.

**Acceptance:** A new agent can read `ARCHITECTURE.md` and correctly predict where a rule lives; planted invariant violations are caught by name.

**Done in ANA-07 (34361) and KRN-09 (91513).** See [Invariants and explanations](../../ANA07_INVARIANTS.md). Changes to this plan:

- The checker runs in tests and not in debug builds of the game: the page is only ever built for release. Every played city is checked after each tick.
- The property tests need no new library. A seeded random player does what players can do, and a failure names its seed.
- The policy check reads the documents about the game as it is now, and also fails on files that do not exist and types that were renamed. Documents about older saves keep the old names.
- KRN-09 asked for the same rewrite of `ARCHITECTURE.md`, so both land together.

---
