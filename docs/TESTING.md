# Testing Civic Foundry

[The test matrix](TEST_MATRIX.md) lists every command and where CI runs it. This page says what
kind of test to write.

For [complete construction closures](BLD02_CONSTRUCTION_CLOSURES.md), run `cargo test --locked -p prism-city --lib construction_closure` and the existing road-work tests, followed by `python tests/smoke/rust_construction_closure_smoke.py` on the current build. The native tests cover actual route costs, gateway and moving-bus refusal, expiry, save continuation and later topology loss; the browser smoke covers the actual controls at both standard viewport sizes.

For the planning-only [parcel survey](URB03_SUBDIVISION_SURVEY.md), run `cargo test -p prism-game --test subdivision_survey` in `engine/prism` and `python tests/smoke/rust_subdivision_smoke.py` after building. The housing smoke runs the same browser checks.

The [property assessment tests](REA04_ASSESSMENT_APPEALS.md#checking-the-rule) exercise ordinary one-bill correction, severe-condition two/three-bill appeals, actual per-bill tax settlement and expiry, stale/duplicate/refused requests, replacement, corrupt saves, exact journal replay and reload continuation. The separate multi-bill packaged smoke verifies term selection, keyboard focus, live countdown and expiry at both viewport sizes.

Original quicksave regression: build the Rust web game, then run `python tests/smoke/rust_quicksave_backup_smoke.py`. The test downloads real bytes at two viewport sizes, exercises damaged and empty stores, and reopens a V9 backup through the file picker without rewriting the original.

College partnerships: from `engine/prism`, run `cargo test -p prism-city idn01_college_cluster` for range, staffed jobs, deduplication and the monthly specialties learning comparison. `python tests/smoke/rust_college_clusters_smoke.py` exercises the actual college Inspector and Economy promotion, same-save continuation and withdrawal at two viewport sizes.

For [player-drawn opinion areas](POL01_PUBLIC_OPINION.md), run `cargo test -p prism-city player_drawn_opinion_areas` and `cargo test -p prism-game drawn_area_reports` in `engine/prism`. After building, run `python tests/smoke/rust_area_opinion_smoke.py` for actual home readback, empty-area handling, explicit sampling, reload reset and removal at both viewport sizes.

For [site-specific hearings](LAW01_HEARINGS.md), run `cargo test -p prism-city site_hearing`; the actual packaged smoke `python tests/smoke/rust_site_hearing_smoke.py` verifies both viewport sizes, an eligible pending permit, one fee, undo/redo, reload and the actual dates without a blanket policy.

## Where tests go

| What changed | Test |
| --- | --- |
| A rule of the simulation | A test in the module that owns it, in `engine/prism/city` or `world`, or in that crate's `tests/` |
| Text of a panel, a tool or what the map shows | `engine/prism/game` |
| A saved field, or how saves are read | `engine/prism/domain/tests`, and `game/tests/played/saves.rs` |
| How systems work together over time | `game/tests/played/futures.rs` notices it. Add a test that names the rule too |
| The page itself: buttons, keys, menus, drawing | A smoke in `tests/smoke/rust_*.py` |
| The build, the desktop host, repository rules | `tests/*.test.mjs` |

The [hospital bed review](INS02_HOSPITAL_BED_REVIEW.md) has native admission-boundary tests and a two-viewport Chromium smoke comparing the forecast with an actual intake tick after save/load.

For [specialist referrals](HLT01_FAMILY_DOCTORS.md), run `cargo test -p prism-city hlt01` in `engine/prism`. The tests check that the same people arrive, only staffed slots are used, earlier queues keep their place, ordinary routing is the fallback, and old/new saves continue correctly. After building, run `python tests/smoke/rust_specialist_referrals_smoke.py` for the two-viewport policy and reload test.

For the [service reach audit](SOC03_STEP_FREE.md), run `cargo test -p prism-city soc03`. Check all residents partition by age, measured zero/partial/full coverage, explicit missing observations, ranked site ties, actual building demolition and identity invalidation, exact reload and 50-tick continuation without audit mutation. After building, run `python tests/smoke/rust_service_reach_smoke.py` for the two-viewport sampling, location inspection and reload checks.

When integrating SOC-03 with LAW-06, `python tests/smoke/rust_service_appeal_independence_smoke.py` verifies that sampling real resident coverage neither alters a pending firm appeal nor charges the treasury, and the paid continuance neither changes the sampled partition nor prevents exact 50-tick save continuation. Both viewport sizes are part of portable acceptance.

## What to test

- **The rule**, with numbers that a reader can check by hand.
- **What must add up:** money, water, people and goods come from somewhere and go somewhere.
- **Refusals:** an edit that is refused leaves the city as it was.
- **Saves:** a city that is saved and opened goes on exactly like one that was not. A save without
  the new field still opens. A save that contradicts itself is refused.
- **Determinism:** the same city twice gives the same result. The played cities check this for
  all that they reach.

Write the test first and see it fail for the right reason. Test what can be observed, not how it is
done. Never weaken, skip or delete a test to get a change through.

## Played cities

`game/tests/futures.txt` holds fingerprints of cities that a random player builds up. They change
when anything changes that those cities reach. If that was not the intention, it is a bug. If it
was, record them again and explain it in the pull request. [Prism in Rust](PRISM_RUST.md#tests)
says how to record them and how to see what differs.

A replay failure names the first differing checkpoint and tick in each city, followed by the changed outputs in file order: save, panels, cells (Inspector), overlays and picture. It also reports missing or extra checkpoints. The raw recorded and actual rows remain below the explanation. A change confined to cells directs investigation to Inspector text, while a changed save calls for checking city state. These categories locate the evidence, and do not establish the cause.

Run `cargo test -p prism-game --test played replay_diagnostics` from `engine/prism` to check these reports. To investigate a full replay failure, set `PRISM_TEXTS=<folder>` when running `cargo test -p prism-game --test played cities_have_the_futures`. Compare the named output in that city's tick folder with a run from the recorded revision.

A fingerprint does not say which rule changed, and it cannot notice a rule that no played city
reaches. It does not replace a test of the rule.

## What must be so

`city/src/invariants.rs` lists what holds in every city between two ticks: people, homes, money, goods, jobs and riders. The played cities are checked after each tick, and `game/tests/played/properties.rs` lets random players do all that players can do, with saves in between. Play more of them after a change of a rule:

```bash
cd engine/prism && PRISM_SEEDS=0..1000 cargo test -p prism-game --test played no_player
```

A thousand take about a minute on four cores. A failure names the seed, and `PRISM_SEEDS=<seed>..<seed + 1>` plays it again. If your rule has something that must add up, add it there. See [Invariants](ANA07_INVARIANTS.md).

## People and households

`cargo test -p prism-city --lib -- life:: households:: residents:: old_people::` checks a life from school to pension, births, deaths, moving together and apart, that money and people add up, that all counts equal the people behind them, and saves that are refused. `cargo test -p prism-game --test played saves` opens older cities and compares their residents and money before and after. The time that many people take is measured with `cargo test --release -p prism-city --lib people_benchmark -- --ignored --nocapture`.

## Sewage charges

Warehouse admission: run `cargo test -p prism-city warehouse_admission` for capacity, cargo return and saved policy. With a current build, run `python tests/smoke/rust_warehouse_admission_smoke.py` to verify the Economy control and warehouse Inspector at two viewport sizes.

Freight dispatch: run `cargo test -p prism-city freight_dispatch_ordering` and the packaged browser `python tests/smoke/rust_freight_dispatch_smoke.py` for scarce-slot order priority, pending queue ages, return conservation, validated policy and exact reload. Paid freight contracts: focused `cargo test -p prism-city paid_freight_slots` and `python tests/smoke/rust_freight_expansion_smoke.py` verify actual capacity, exact one-time fee, refusal, journal and continuation.

Domestic freight price lock: `cargo test -p prism-city --lib domestic_price_lock` exercises real dispatch and delivery at changed indices, identical firm cost/revenue, return/retry, and invalid saved indices. `python tests/smoke/rust_domestic_price_lock_smoke.py` checks actual dispatched cargo, policy edit/undo, save/reload and continuation in both viewports.

For the firm stock outlook, run `cargo test -p prism-game --test inventory_outlook` in `engine/prism`. With a current build, `python tests/smoke/rust_inventory_outlook_smoke.py` checks a delivery and read-only arrival forecast/reload in the browser at desktop and compact sizes. The native `remaining_optimistic_road_ticks_use_actual_progress_and_refuse_waits` test exercises actual truck progress and queued, closed and dock-wait routes. See [input stock outlook](LOG05_INPUT_STOCK.md). The combined `rust_locked_input_forecast_smoke.py` checks an actual locked domestic cargo in the dispatched-input forecast, snapshot nonmutation and exact reload.

`cargo test -p prism-city --lib sewage_charges` checks the price limits, who pays for collected sewage, monthly settlement, firm costs, save round trips and refused saves. `cargo test -p prism-game --lib sewage` checks the Budget text and the Inspector bill. The play smoke sets a sewage price, steps the city and reloads it.

`cargo test -p prism-city --lib social_tariff` checks [help with water bills](UTL09_SOCIAL_TARIFF.md): only households with low incomes pay less, the city gets exactly what all pay, the panel and the bills of all buildings agree, and saves. The play smoke (`check_social_tariff`) makes the choice in the browser. `cargo test -p prism-city --lib water_charges` checks the base fee: each home and firm with water pays it, a board ends it, and a loaded city goes on with it.

## Who wants which home

`cargo test -p prism-city --lib pensions` checks [pensions](GOV04_PENSIONS.md): what a promise saves and costs, the fund, and how lenders count claims.

`cargo test -p prism-city --lib brain_drain` checks how many [graduates leave](EDU04_GRADUATES_LEAVE.md), what it costs to keep them, and saves.
`cargo test -p prism-city --lib renewal_budget` checks what the [budget for renewals](CIV02_RENEWAL_BUDGET.md) pays for and in which order, that it never spends more or takes money that bills need, and saves.

`cargo test -p prism-city --lib park` checks how weather and visitors [wear parks down](PUB01_PARK_WEAR.md), what a worn park is worth, and that a renewal costs what was agreed or changes nothing. `check_park_wear` of the play smoke renews one in the Inspector. It also checks that only parks under water suffer in a flood, and all of them in a storm.

`cargo test -p prism-city --lib chronicle` checks what the [chronicle](HIS04_CHRONICLE.md) tells, the limits of the notes that players write, and saves. `check_chronicle` of the play smoke writes a note in the browser and takes it out.

`cargo test -p prism-city --lib advertising` checks [advertising](IDN03_ADVERTISING.md): who has heard of the city, how many more visitors or new residents want to come, and saves. `check_advertising` of the play smoke chooses both in the browser.

`cargo test -p prism-game --lib sound` checks what can be [heard](AUD01_CITY_SOUNDS.md) and how captions say it. `check_sounds` and `check_sound_captions` of the play smoke use both in a browser.

`cargo test -p prism-city --lib profit_tax` checks who pays the [profit tax](ECO04_PROFIT_TAX.md), how losses lower it, that firms keep their losses in saves, and that they lose them when the rule ends. `check_profit_tax` of the play smoke sets all of its choices.

`cargo test -p prism-city --lib banks` checks that the [balance sheet of the banks](FIN01_BANKS.md) matches the ledger of firms, the households and the owners, that sectors that did not repay pay more, and saves. It also checks that losses in one sector make loans dearer in all, and which loans are at risk.

`cargo test -p prism-city --lib -- firm_moves moving::` checks that [firms without a building](URB05_FIRM_MOVES.md) move with all they have, that no money appears, when they close instead, and saves. `check_firm_moves` in the play smoke reads what players are told.

`cargo test -p prism-city --lib residents::` checks that [families move to schools and old people to clinics](HOU02_TASTES.md), who moves by choice, and saves.

## Last months of households

`cargo test -p prism-city --lib household_months` checks that [each month](HOU03_MONTHS.md) matches the households and their books, that only two years are kept, and saves. `cargo test -p prism-game --lib household_months` checks the panel.

`cargo test -p prism-city --lib household_kind_history` tests exact actual household-type classification, partitioned stocks, jobs, save/replay and malformed category sums. `python tests/smoke/rust_household_kind_history_smoke.py` tests opt-in, actual existing monthly records, undo/redo, missing history and exact continuation at both viewport sizes.

`cargo test -p prism-city --lib demography` compares the [outlook for the population](HOU05_POPULATION_OUTLOOK.md) with a town that lives for five years, and checks that it counts everyone. `check_population_outlook` of the play smoke reads it in the Housing panel.

## Tolls

`cargo test -p prism-city --lib tolls` checks points, rates, what cars pay, [prices that follow traffic](TRN05_BUSY_TOLLS.md) and saves. The play smoke (`check_tolls`) does the same in the browser.

## Desktop failure reports

Run `node --test tests/build_script.test.mjs` for desktop failure reports. The Electron stand-in checks the exact preview and copied text, unknown reasons, cancellation, clipboard exceptions and silent smoke exits. On Windows, check Escape with existing clipboard text and compare a copied report with the preview.

## Landfill closure guidance

From `engine/prism`, run `cargo test -p prism-game --lib landfill_guidance`. Check a lone site, disconnected roads, restored access, worn equipment and equal capacity. The button must agree with the city's decision. Inspecting a site and trying a refused closure must leave the same save bytes, and reloading must give the same advice.

## Browser smokes

`python tests/smoke/rust_appeal_continuance_smoke.py` validates the paid $250 deadline extension, unchanged refusal, actual undo/redo, reload and expiry at two viewport sizes.

Run `python tests/smoke/rust_council_bond_vote_smoke.py` against the built game. It verifies an actual council motion, recorded poll, binding borrowing authorization, no debt or cash movement, reload and refusal of a second motion at both viewport sizes.

Run `python tests/smoke/rust_road_appropriation_smoke.py` against the built game. Both viewport sizes adopt a road budget, verify the actual Treasury charge, refuse an over-budget build without changing the save, then reload and confirm the next month's allowance.

Run `python tests/smoke/rust_tutorial_language_smoke.py` against the packaged game. It exercises the six Spanish lessons, working zoning shortcut, backward and forward navigation, English fallback and reload at two viewport sizes.

The smokes play in Chromium: they press the buttons, use the tools, and compare saves and
pictures. Run `npm run build` before them. A smoke that fails leaves pictures in `test-artifacts/`.

## Before a change is done

Run `npm run verify`, and `npm run verify:full` when Chromium is there. Report the numbers that you
saw. Do not say that something passed that was not run.

The contracts of the TypeScript game, version by version, are in
`git show 0926cf72:docs/TESTING.md`.

The keyboard preference checks in `prism-game` cover conflicts, restoring shortcuts and damaged profiles. `check_key_preferences` in `tests/smoke/rust_play_smoke.py` uses the real shortcut editor, verifies persistence after reloading, and checks that a paused city is unchanged.

The planning-ruler rule tests verify actual map spacing (including a nonstandard raster scale), diagonal and reversed endpoints, same-cell and corner footprints, and invalid coordinates or scale. Run `python tests/smoke/rust_planning_ruler_smoke.py` against a built package at 1600×1000 and 1024×650 for keyboard and pointer selection, focus, cancellation, reload reset and exact unchanged city save/undo state.

The action-history tests cover the twelve-month selection bound, exact states and recording journals, failure without consuming a checkpoint, and discard accounting across alternate redo timelines. Run `python tests/smoke/rust_action_history_smoke.py` on a built package for keyboard opening, cancel, deep undo/redo, camera and speed preservation, large text, and reset on reload at 1600×1000 and 1024×650. The same smoke checks keyboard-accessible history and clear navigation with Services selected at 1100×700, strong contrast, and each reading size.

[Market Street, 1954](MOD02_MARKET_STREET.md): `cargo test -p prism-city --test market_street_1954` plays a real restored bus, reloads mid-trip, checks deadline and corruption cases. `python3 tests/smoke/rust_market_charter_smoke.py` checks the optional opening menu, service control, result and reload on the built game.

The POL-07 charter tests run with `cargo test -p prism-city charter_` and `cargo test -p prism-game charter_`. The main play smoke also adopts the charter and checks campaign eligibility in Chromium.

**Construction change orders (BLD-04).** From `engine/prism/`, run `cargo test -p prism-city reconstruction`. After building, run `python tests/smoke/rust_site_change_order_smoke.py` from the repository root for keyboard approval, withdrawal, and save reload in the real Inspector at two viewport sizes.

**Construction crew dispatch (BLD-01).** From `engine/prism/`, run `cargo test --locked -p prism-game --test crew_dispatch`. The portable Housing smoke exercises the calendar at two viewport sizes and the real candidate Inspector. The narrower packaged command is `python tests/smoke/rust_crew_dispatch_smoke.py`.

Last-mile loading overflow (LOG-04): `cargo test -p prism-city loading_overflow` exercises the exact final-edge threshold, closed receiving pause, legacy/free/absent/shared-frontage/export controls, actual Parking holds and release, real cargo and original order return/retry, sector and ledger conservation, optional format-2 validation and typed journal/reload. Run `python tests/smoke/rust_loading_overflow_smoke.py` against the packaged game for actual Economy policy, independent receiving/warehouse/dispatch choices, unchanged paused state, undo/redo and exact 100-tick continuation at both viewport sizes.

Freight receiving windows (LOG-03): the freight-window tests exercise the interval boundary, closed-door waiting without settlement, retained cargo and fleet capacity, cancellation, a reload while waiting, unrestricted legacy saves, invalid policies and unaffected exports. After building, run `python tests/smoke/rust_receiving_windows_smoke.py` for the Economy control and save/reopen at two viewport sizes.

## Street directory

Run `cargo test -p prism-game street_directory` in `engine/prism`. Tests cover disconnected runs, map edges, isolated road cells, stable axis names, exact cross-street navigation, the Inspector and unchanged saves after search/reload.

For the stop Inspector, run the `directional_sample_agrees_with_real_boarding_and_a_shared_stop_ceiling`
city test and the `terminal_capacity` game integration test. After building the game,
`python tests/smoke/rust_terminal_capacity_smoke.py` checks a real Market Street opening
queue, both Inspector buttons, keyboard access, stop switching and unchanged save data
at desktop and compact viewport sizes.

GOV-03 grant applications: `cargo test -p prism-city applications_` checks the award, refusals, settlement and reapplication boundary. `python tests/smoke/rust_grant_application_smoke.py` opens the City panel, applies, accepts and reloads at two viewport sizes.

School catch-up lessons: `cargo test -p prism-city catch_up` checks earned lessons, charges, closures, save refusal and continuation. Run `python3 tests/smoke/rust_school_catch_up_smoke.py` on the packaged game to exercise the City control, persistence and stop/restart behavior at two sizes.

For the Housing mortgage collateral report, run `python tests/smoke/rust_collateral_smoke.py` against the built game. It uses two screen sizes, three seeded loans (including an unpriced address), three scenarios, and save/reload. The independent Rust tests cover exact cents, no cross-loan netting, unpriced exposure, empty books and portfolio totals larger than i64.

Criminal benches: `cargo test -p prism-city bench_tests`, `cargo test -p prism-game staffing_round_trips`, and `python tests/smoke/rust_court_bench_smoke.py` against the packaged runtime.

School districts: `cargo test -p prism-city school_district_` checks funded seats and school trips on both sides of a boundary, area removal, and format-2 continuation. `python3 tests/smoke/rust_school_district_smoke.py` exercises the actual policy form and trips at both viewport sizes.

### Factory equipment (ECO-02)

From engine/prism, run cargo test -p prism-city --lib equipment_lifecycle and
cargo test -p prism-game --test firm_equipment. Cover productive shifts, no-input,
power and storage checks, exact firm/region cents, refusal, journal redo, and
format-2 save continuation. From the repository root, run npm run build and
python tests/smoke/rust_firm_equipment_smoke.py for the real Inspector purchase
at desktop and compact widths, via keyboard, with a balanced save fixture.

**Primary power feeder (UTL-10-PRIMARY).** `cargo test -p prism-city --lib primary_feeder` checks actual dual independent road groups, load and generation conservation, both switch combinations, exact reconnection, stable-ID refusal and save continuation. The portable map smoke includes `rust_primary_feeder_smoke.py` at two viewports with actual fire service power readings, undo/redo and reload.

**Drought source reserve (UTL-03).** `cargo test -p prism-city --lib drought_reserve` checks actual generated shared sources, well output and tank conservation; `cargo test -p prism-city --lib drought_source_reserve` verifies optional save, invalid values and exact continuation. The portable map smoke runs `rust_drought_reserve_smoke.py` at both viewport sizes with actual mapped facilities, dry-season forecasts, undo/redo and actual last-pass reserve readings.

**Stormwater detention (UTL-01).** From `engine/prism`, run `cargo test -p prism-world detention` for catchment inflows, capacity, pass-through, downstream channel relief, unchanged zero-storage routing, and conservation. The portable play smoke includes `python tests/smoke/rust_detention_smoke.py` for keyboard access, result invalidation, a dry storm, and paused-city save equality at two viewport sizes.

### Municipal rental covenants (REA-05)

From engine/prism run cargo test -p prism-city --lib covenant. The native cases check exact bill dates, global ceiling precedence, actual aid and rent accounting, refusals, journal, continuation, malformed saves and demolition. Run python tests/smoke/rust_rental_covenant_smoke.py against a built or packaged game at desktop and compact widths for selection, keyboard, exact save/reload, expiration and renewal.

### Clinical research review (EDU-05)

Native research tests cover a real staffed/occupied hospital, case cap, exact Treasury expense and knowledge gain, no healthcare mutation, refused quotes and insufficient cash, monthly boundary, malformed history, the minimum representable knowledge, typed replay and deterministic reload. Run `python tests/smoke/rust_clinical_research_smoke.py` on the production bundle for both viewport sizes, keyboard focus, actual quote, payment/undo/redo and closure/reload.

### Public research patents (EDU-03)

Native research tests cover the exact paid threshold, one-time posting, refusals, bounded sequence, corrupt saves, expiration and retained knowledge, typed replay, and continuation. Run `python tests/smoke/rust_public_patents_smoke.py` on the production bundle for keyboard filing, exact charge, undo/redo, college removal and deterministic reload at 1600×1000 and 1024×650.

The patent quote must also refresh in an already open Inspector as time passes. Run `python tests/smoke/rust_patent_focus_smoke.py` at the same two viewport sizes to verify unaffected research-effort focus, retained filing-button focus, and a focused filing offer that disappears as unpublished knowledge decays.

### Timed metro connections (MOB-06)

From engine/prism run cargo test -p prism-city --lib timed_metro_connection
and cargo test -p prism-city --lib timed_connection_window. The real 20-tick
feeder and 12-tick metro dwell fixture compares 0/5/10 caps, actual 8-tick
extension, seven riders, exact $28/$21 charges and exact mid-dwell continuation;
it checks direct and cancelled feeders, invalid settings and saves, counter
subset, and both line orders. Run python tests/smoke/rust_timed_metro_connection_smoke.py
against built or packaged game contents at both viewport sizes for the real
UI control, fare and hold readings, reload, disabled surface mode and Inspector.

Stress relocation: `cargo test -p prism-city soc04_stress` covers real market priority competition, whole-household capacity, affordability, unknown destinations, existing forced-round precedence, optional save validation and exact continuation. `python tests/smoke/rust_stress_relocation_smoke.py` verifies the Housing control, measured status, exact undo/redo and 50-tick continuation in two viewports.

**Municipal utility corridors (UTL-07).** From `engine/prism`, run `cargo test -p prism-domain --test cadastre_easement_mutation` and `cargo test -p prism-city --test municipal_corridors`. The portable housing smoke now calls `tests/smoke/rust_utility_corridor_smoke.py` at two viewport sizes to check reservation, refusal of conflicting edits, keyboard undo/redo, save reload, release and resumed zoning.

The BLD-02/UTL-07 native municipal_corridors integration additionally closes a real loop link next to a protected parcel, refuses conflicting road and zone edits with exact save equality, and verifies that reload, release and clear preserve the independent authorities. Run `python tests/smoke/rust_closure_corridor_smoke.py` on the package to exercise the same controls at both viewport sizes.

**Atomic legal corridor relocation (BLD-03).** From `engine/prism`, run `cargo test --locked -p prism-city --test municipal_corridors`. The native relocation tests build two actual surveyed municipal parcels, verify read-only eligible alternatives and one journal edit, reject stale and occupied targets unchanged, and compare exact saves and replay. Run `python tests/smoke/rust_corridor_relocation_smoke.py` on the actual package at both viewport sizes; the housing acceptance also exercises the control, accessibility, undo, redo, reload and continuing construction protection.

**Municipal soil treatment (ENV-04).** From `engine/prism`, run `cargo test -p prism-city --lib municipal_soil_treatment`. The portable housing smoke runs `rust_soil_treatment_smoke.py` at both viewport sizes with actual Inspector quote, treatment, protected land, keyboard undo/redo, save reload and contrast checks.

The ENV-04/BLD-03 cross regression exercises one real soil-treatment transaction and one legal reserve relocation with a controlled existing sewage spill, preserving the separate Soil, Treasury and cadastral authorities and exact reload/replay. The housing acceptance runs `rust_corridor_soil_cross_smoke.py` in both viewports.

BLD-05 commissioning: run the city commissioning tests and `tests/smoke/rust_construction_openings_smoke.py` at the two standard viewports.

HLT-05: `cargo test -p prism-city --lib counseling_desk` covers bounded actual capacity, invalid identities, unstaffed suspension and exact save continuation. The portable play smoke checks both desktop viewport sizes.

TRN-02-TURNS: native through-ban geometry and route tests, city save/replay and `rust_through_turn_smoke.py` (both viewports) exercise directionality, unchanged in-flight plans, invalid saves, demolition, undo and reload.

### Gateway commuting shed

`cargo test -p prism-city gateway_sweeps_match_legal_directed_routes_and_limits` and `cargo test -p prism-city regional_shed_is_gateway_specific_and_read_only` exercise the route oracle and city sample. `tests/smoke/rust_regional_shed_smoke.py` checks connected, cut-off and opposite gateways in the actual game at both standard sizes; also invoked by portable play acceptance. The native `gateway_shed_obeys_directional_through_bans_on_a_single_corridor` and `rust_regional_through_cross_smoke.py` exercise actual directional disconnection and restoration without changing road geometry or resident records.

BLD-06 bridge upkeep: focused city bridge_upkeep_tests and actual mountain-valley bridge fixture in rust_pavement_smoke.py, both viewport sizes.

Bridge upkeep / primary feeder cross-test: actual Mountain Valley bridge and a power station, independent journaled edits, exact cash and save/undo/redo/reload at both standard viewports.

### Regional gateway import quotas

`cargo test -p prism-city gateway_import_quota_is_bounded_and_journaled` and `gateway_quota_limits_real_dispatch_and_preserves_existing_cargo` exercise the save and real freight owners. `tests/smoke/rust_gateway_import_quota_smoke.py` covers actual new imports and legacy restore in both standard viewports.

SOC-06: `cargo test -p prism-city --lib district_association` exercises actual area resident billing, one membership share, scope refusal, overlap rebasing and removal/reuse. Portable play acceptance exercises both viewports, undo/redo and reload.

TRN-06 active network incident report: native `network_incident_report` regressions cover real overlap, lane-only versus capacity closure, expiry and bounded rankings; packaged `rust_incident_report_smoke.py` covers work starts/clearance/expiry, two viewports, exact reload and no report mutations.
