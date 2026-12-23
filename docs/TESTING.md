# Testing — Civic Foundry Acceptance Contract

The permanent suite/command/platform matrix is `docs/TEST_MATRIX.md`. This document explains the testing architecture and the domain contracts those commands prove.

## UX-07 economy advisor

`tests/economy-presentation.test.ts` covers distinct empty, forming and re-letting guidance; stable bounded priorities; observed stock shortages and distressed firms; skill versus grid-distance classifications; job shortage versus unfilled jobs; sub-percent shortages; missing derived labor data after load; deterministic immutable inputs; and unchanged save state after rendering. `tests/smoke/ux07_economy_advisor_smoke.py` opens the real drawer with the keyboard at 1600×1000, 1024×650 and 800×600, follows the suggested overlay, verifies neutral reads, steps a canonical occupied-neighborhood fixture through real economic formation, and compares save/load/continue with the unsaved run. It checks that labor guidance explicitly awaits its post-load update before matching the continued unsaved advice. Run after `npm run build:typescript` with the existing Playwright prerequisites.

## GAM-01 populated city

`tests/core-foundation.test.ts` compares independent starts, checks live trips and verifies save round-trip and continuation while vehicles complete trips. After building, run `python tests/smoke/workspace_smoke.py` for launch, existing save preservation, City panel navigation and walking and cycling route selection.

## WLD-01 terrain sculpting

Existing world terrain/foundation, presentation and save tests cover paid quotes, clipped brushes, grade/depth bounds, authored permissions, protected infrastructure/legal land, shared-owner identity, command/tick rollback, deterministic drainage, storm conservation and V31 migration/corruption/continuation. `tests/smoke/wld01_terrain_smoke.py` exercises real inspector input, blank rejection, keyboard submit and focus, paused terrain cache invalidation and save/load at two viewport sizes. Run after the production build with the existing browser prerequisites.

## BUG-07 audit regressions

`tests/audit-hardening.test.ts` verifies facility and zone exclusivity, service/stop placement in both orders, unchanged city state and funds after rejected placement, and deterministic V30 save continuation. A historical zone beneath an existing facility stays readable but cannot win a development auction. Facilities reserve their sites through the existing owners and placement APIs. No persisted fields or save versions change.

`tests/presentation-contract.test.ts` rejects blank and whitespace-only signal timing drafts before numeric conversion. `tests/smoke/bug04_interface_smoke.py` exercises road releases outside terrain, road and zoning releases over the HUD, category changes that disarm hidden tools, all housing policy percentage fields, explicit numeric zero, and retained transit service drafts after rejected placement. Existing mouse, touch, keyboard, budget and inspector cases remain in that smoke.

The default `phase3_smoke.py`, `phase4_smoke.py` and `phase5_smoke.py` entry points test the current workspace and current save persistence. Phase 3 seeds occupied independent parcels for its traffic scenario so that completed-trip checks do not depend on business entry. Phase 4 uses independent zoned parcels and still requires at least ten occupied buildings, active service vehicles and dispatch jobs. Phase 5 checks BRT route edits, boardings, fares and exact save restoration. Each script honors `CIVIC_FOUNDRY_CHROMIUM` and writes its screenshot to the system temporary directory. Run these scripts after `npm run build:typescript` with the dependencies in [TEST_MATRIX.md](TEST_MATRIX.md).

## TRN-07: parcel journey estimates

`tests/transit-routing.test.ts` covers street walking, multi-frontage selection, transit, closures and unchanged live mobility. `tests/urban-fabric-presentation.test.ts` checks real parcel frontage, missing frontage and unchanged serialized state. `tests/smoke/trn07_stop_journey_smoke.py` exercises the parcel form and save neutrality in Chromium at 1600×1000 and 1024×650. See [Parcel journey estimates](TRN07_PARCEL_JOURNEYS.md).

## KRN-01: issued ID counters

`tests/save-v9-adversarial.test.ts` checks that utility, service facility, job, incident, traffic, trip, transit, freight, shipment, firm and property transaction counters reject malformed or stale values during hydration and direct restore, preserve the original state on failure, accept valid gaps, and stop safely at ID exhaustion. It also checks that a failed job allocation does not consume an incident ID. See [Entity ID counter integrity](KRN01_ENTITY_COUNTERS.md).

## CIV-01: civic employment

`tests/service-core-integration.test.ts` covers resident and regional hiring, shared private labor, contraction and removal, between-cycle employment updates, the civic-employment kernel invariant, transaction rollback, building-removal service cleanup and deterministic save continuation. `tests/save-v9.test.ts` covers V29 attribution round trips, corrupt rows and older-save migration. `tests/audit-hardening.test.ts` checks whole-city save/load continuation; `tests/transport2-network-store.test.ts` pins seed-sensitive travel and crash scenarios after civic labor is reserved. `tests/service-presentation.test.ts` covers the facility inspector's staffing origin.

The civic integration tests also compare graduation flow with and without school access, check the quality multiplier, and run an organically developed city through save/load continuation. Graduation remains an aggregate flow; individual progression and education-driven skill changes require follow-up.

## UX-06: keyboard guidance and reduced-motion contract

Primary build tools, simulation-speed buttons, dock tabs, and save/load actions expose descriptive tooltips on hover and keyboard focus. Each icon-only button retains a concise accessible name and links to a real off-screen description via `aria-describedby`; the visual popup uses the same content and does not intercept pointer events. Tooltip text is presentation-only; no tooltip changes authoritative state or dispatches a command.

Keyboard shortcuts act only when a form control, button, or editable text target does not own the keystroke. In particular, Space must activate a focused button without toggling the simulation, while Space from the map/document context retains the global pause/play shortcut.

The OS `prefers-reduced-motion: reduce` preference removes decorative transition and animation durations, animated control displacement, and smooth scrolling. The GPU renderer already reads the same media query and disables vehicle interpolation; there is no competing preference or authoritative simulation mutation.

**Automated coverage:** `tests/desktop_gpu_runtime.test.ts` checks the static accessibility contracts; `tests/smoke/rust_play_smoke.py` checks hover/focus tooltips, Space-event ownership, and the reduced-motion presentation in Chromium. Run `npm run verify:fast`, `npm run verify`, then `npm run test:smoke` or `npm run test:smoke:portable`.

## KRN-01 identifier and allocation contracts

`tests/repository_policy.test.ts` covers the save allocation gate: exact accepted task/PIN/branch ownership, blocked-claim retention, duplicate and out-of-sequence reservations, fixed bootstrap baseline, the rule each reservation must name, kept V31 to V34 history, manifest mismatch, allocated serializer advances, archived landed claims and explicit release history. `npm run policy:check` validates the real JSON record against a small seeded core's public serializer and `package.json`; it is included in `verify:fast`. No save version or runtime state changes for this gate.

Run `node --experimental-strip-types --test tests/repository_policy.test.ts tests/save-v9-adversarial.test.ts` for the focused policy and existing owner-counter regressions, followed by `npm run verify:fast`.

## Verification commands

### Tier 1 — fast

```bash
npm run verify:fast
```

Runs:

- changed-file formatting;
- ESLint;
- repository policy;
- architecture policy;
- production TypeScript typecheck;
- test/tooling TypeScript typecheck;
- the complete Node test suite;
- asset repository policy.

### Compatibility core gate

```bash
npm run verify
```

Retained for existing plans and branches. It runs the fast tier plus deterministic atlas/source validation and the production build.

### Tier 2 — full portable

```bash
npm run verify:full
```

This is the preferred portable completion gate. It runs the compatibility core gate and then:

```bash
npm run test:smoke
python tests/smoke/rust_housing_smoke.py
python tests/smoke/rust_map_smoke.py
python tests/smoke/rust_pictures_smoke.py
python tests/smoke/rust_pavement_smoke.py
```

`npm run test:smoke:portable` is the canonical aggregate for those browser/visual suites. They test the Rust game through `window.__civicApp`, whose methods are in `engine/prism/web/src/hooks.rs`. All other smokes in `tests/smoke/` test the TypeScript reference and need `npm run build:typescript` first.

CI decomposes `verify:full` into the same constituent steps so cheap deterministic failures occur before Chromium installation while local and CI acceptance remain semantically aligned.

### Supply-chain audit

```bash
npm run security:audit
```

This network-backed npm audit is intentionally separate from `verify:fast` so the inner loop remains usable without registry access. Canonical CI runs it before browser setup.

### Tier 3 — platform / infrastructure

Tier 3 is reserved for checks that genuinely require a non-portable environment, including Windows packaging/launch, GitHub administrative rules, and future native/GPU checks that cannot execute in the portable Linux/browser environment.

Ordinary browser and visual smoke tests are not CI-only.

## TypeScript test compilation

Production and tests intentionally use separate compiler projects:

- `tsconfig.json` validates production `src/**/*.ts`;
- `tsconfig.tests.json` validates `tests/**/*.ts` and imported repository MJS tooling with `noEmit`.

Node strip-types execution is not treated as a replacement for test type safety. Both `npm run typecheck` and `npm run typecheck:tests` are required by the fast gate.

## Test classes

Civic Foundry tests are classified by contract rather than runner alone.

### Unit

Pure deterministic formulas, geometry, rules, validation, transitions, serialization helpers, and small utilities.

### Invariant

Conservation and integrity conditions such as:

- no negative conserved weight;
- inventory/freight conservation;
- occupancy not exceeding capacity;
- no conflicting ownership;
- valid parcel/building references;
- cadastral topology and lineage validity;
- no double-booked scarce service units.

### Deterministic replay / continuation

Equivalent authoritative save state, seed, and ordered commands must produce equivalent authoritative future state.

### Persistence and migration

Save V9 tests cover current Urban Fabric round-trip, corruption/reference rejection, deterministic continuation, and historical-format migration. Save V8 remains an explicit historical World Foundation envelope rather than being silently repurposed as V9.

### Compatibility oracle

Transitional systems preserve accepted behavior while a replacement is being built. A replacement must earn authority through parity and migration gates before compatibility code is retired.

### Integration

Cross-domain causal boundaries, especially where one authority hands state to another. High-value chains include cadastre ↔ lots/buildings/property, development ↔ economy/housing, transportation ↔ transit/services, freight ↔ inventory, save payloads ↔ live invariants, and simulation state ↔ presentation.

### Browser smoke

Compiled application behavior that Node-only tests cannot prove, including UI event ordering, canvas/picking behavior, overlay integration, save/load through compiled modules, runtime asset loading, and browser console/page errors.

### Visual smoke

Deterministic presentation scenes and interaction expectations. Visual checks remain downstream of static/unit/build gates and produce diagnostic evidence on failure.

### Performance

Fixed deterministic scenarios that measure budgets separately from correctness assertions. Performance failures should not be disguised by weakening functional tests. The deterministic work-count budgets for 3R, 4R (the civic institution view cache) and 7R (the real-estate registry pass), with measured values and informational timing baselines, are recorded in `tests/kernel-performance-evidence.md`; none of them asserts wall-clock time. The Phase 9.1 water-supply budget in the same file asserts exactly 1 road-component index build over 10 or 100 steady-state passes (2 after one road extension), with `snapshot()` between passes adding zero builds — per-pass cost is O(buildings + facilities) with no topology rebuilds. The Phase 9.2 wastewater budget asserts the same counts for the wastewater pass (exactly 1 build over 10/100 steady passes, 2 after one road extension, closed-form treated = inflow in surplus), with its informational timing baseline recorded alongside.

### Architecture / repository policy

Machine-enforced engineering contracts such as source dependency boundaries, forbidden generated output, large-file policy, formatting scope, and repository safety rules.

### Asset pipeline

Source policy, deterministic generation/validation, manifest/reference integrity, and runtime atlas readiness.

### The Rust game and the C++ mirror

The C++ mirror's projections and bridge are tested by the `native-msvc` and `native-clang-sanitized` jobs in `.github/workflows/ci.yml`. The Rust workspace in `engine/prism/` is tested by `npm run prism:test` and the `prism-rust` CI job: formatting, lint, unit tests, and an exact comparison with the TypeScript simulation, panels and map. It is not part of `verify:fast`. See [Prism in Rust](PRISM_RUST.md).

## City dashboards (Housing dock presentation)

The Households & People and Real-estate & construction finance dashboards are pure view models in `src/ui/LandHousingPanel.ts`, built only from existing read-only snapshots (people summary, household cohorts, the development finance, mortgage, market and planning summaries and snapshots, lender exposure, contractor crew use and the property ledger) and rendered by `LandHousingUiController` in the Housing dock through the `collectHouseholdsPeople` / `collectRealEstateFinance` entry points. `tests/land-housing-presentation.test.ts` asserts the builders and renderers for an empty city, a grown city after 600 ticks, a construction boom with projects under way (crew use above the 60% threshold, cost escalation, delay ticks, and posted construction debt equal on the finance book and the ledger), mirror fidelity against the live core summaries, deterministic rendering, and identical views after save/load. `tests/presentation-contract.test.ts` additionally builds both view-models through those same collect entry points on fresh and ticked cores and asserts `serializeCore` is unchanged after rendering, checks hand-computed fixtures (savings totals, income-band mixes, build stages, delay ticks, lender exposure shares and ledger aggregation), and covers escaped labels, empty-state text and non-finite values rendering as a dash. Life-cycle figures are cumulative totals labelled "since founding": the household registry persists no monthly history, so no last-12-months trend is shown; adding one would need a new save version.

## Current Urban Fabric acceptance

The existing Node suite contains the accepted Urban Fabric and World Foundation contracts. Stack 7 does not weaken or replace them.

### Cadastral geometry and mutation

Coverage includes:

- canonical graph construction and snapshot restoration;
- parcel adjacency, area, centroid, frontage/access, and validation;
- deterministic parcel generation from inherited roads/zoning;
- split, assembly, easement create/remove, and right-of-way dedication;
- lineage and area conservation;
- runtime cross-domain mutation coordination;
- rollback on rejected or injected-fault commits;
- deterministic mutation sequences and fixed-seed fuzzing.

`tests/urban-fabric-fuzz.test.ts` uses fixed seeds and repeated controlled mutation attempts to expose topology/reference drift. After each operation the graph must validate and remain reconstructable from its snapshot; controlled land accounting must remain conserved within the accepted tolerance.

### Live Urban Fabric loop

`tests/urban-fabric-runtime-authority.test.ts` proves the lifecycle, renovation/adaptive-reuse, property-market, and highest-and-best-use passes advance from the kernel tick in a seeded city; that twin runs are byte-identical; that save → load → continue equals uninterrupted simulation; that an injected failure rolls back the whole tick; that site assembly executes atomically through the cadastral mutation boundary; and that a 4,000-tick soak preserves cadastral, canonical-building, and property invariants.

### Zoning, massing, development, and lifecycle

Coverage includes:

- dimensional parcel zoning;
- buildable envelopes;
- zoning-compliance rejection reasons;
- deterministic physical/mixed-use massing;
- floor-area/capacity derivation;
- canonical `BuildingV2` storage and identity;
- maintenance, deterioration, distress, renovation, and adaptive reuse;
- property holdings/transactions;
- highest-and-best-use and redevelopment pressure;
- site assembly;
- runtime development materialization;
- occupied-redevelopment safeguards and explicit project stages.

### World Foundation regressions

Urban Fabric continues to run the accepted physical-world coverage for geometry, geography hierarchy, terrain/soils, deterministic world presets and RNG isolation, hydrology/flooding, scenario overrides, World Foundation persistence, terrain economics, spatial indexes, and the invariant that ordinary city ticks do not mutate static world authority.

## Urban Fabric browser smoke

`tests/smoke/urban_fabric_smoke.py` boots the compiled application and verifies the live authority/presentation/save boundary. The deterministic scenario builds a real road and residential district, establishes required utilities, advances live simulation, requires canonical cadastral/building state, exercises cadastre/zoning overlays and picking, serializes the public save API, verifies Save V9 identity, hydrates, and confirms canonical parcel/building IDs remain stable.

`rust_housing_smoke.py` covers this in `npm run test:smoke:portable`.

## Transit operations panel

The MOB-06 tests in `tests/transit-vehicles.test.ts`, `tests/transit-integration.test.ts` and `tests/transit-presentation.test.ts` cover same-tick alighting/boarding with an earlier receiving vehicle ID, transfers before/at/after door closure, a 60-seat FIFO split, one charge per leg, replay, and save continuation across an open dwell. The depot and line dispatch views must agree about their booked slot and oldest pending slot; inspections do not alter saves. The stop only shows boarding windows from live, enabled vehicles with doors open. After building, `python tests/smoke/mob06_transfer_window_smoke.py` exercises the map and keyboard inspector paths in Chromium at 1600×1000 and 1024×650. Existing route repair, stop/line removal, early/late headway holding and full-vehicle conservation fixtures cover the adjacent failure paths.

`tests/presentation-contract.test.ts` covers the read-only Transit Operations board in the Transit dock:

- `collectTransitOperations` mirrors the authoritative getters: per line, mode/enabled/stops from the network, fleet in service/ready/maintenance and mean condition, dispatched/missed/failed runs and boardings and fare revenue/operating cost (with derived net) from operations, on-time share and bunching from the fleet view, and waiting weight grouped from the passenger-queue snapshot (the line's three busiest stops, ties by stop id);
- the network summary sums fare revenue and operating cost and names the worst (lowest-net) line, breaking ties by line id;
- building the view-model and rendering `TransitOperationsPanel` never change the serialized core, including for a line that has never ticked — which is why the whole dock render path (`collectTransitPanelState`, `collectTransitOperations`, the line inspector and the transit overlay) reads through the non-creating `peekLineWithVehicles`/`peekLineViews` getters instead of the ensuring snapshot getters, and the test drives those exact entries for never-ticked and ticked lines;
- the health hint names the most urgent problem first (too few stops, switched off, missed slots, failed runs, all units in maintenance, riders left behind, bunching, late arrivals, operating at a loss) and falls back to "running well", and a zero-fleet stepped line surfaces the missed-slots hint end to end.
## Save V26 and water supply (Phase 9.1)

`tests/core-city-loop.test.ts`, `tests/save-v9.test.ts`, `tests/compound-mutation-rollback.test.ts` and `tests/presentation-contract.test.ts` cover the water-supply slice:

- characterization pins today's legacy behaviour before the refactor: pro-rata shortfall (`served + unserved === demand`, every ratio equals the legacy float ratio), an orphaned facility (road demolished) producing 0 at ratio 0, and a building with no adjacent road at ratio 0; the legacy `UtilitySystem.evaluate` is untouched and the frozen V7 oracle stays byte-identical (legacy twin-core test);
- the pass conserves integer units exactly (`storageBefore + production = drawn + storageAfter + spilled` per facility and in total) in surplus (storage stays full, excess spilled), deficit (storage drains, then steady state at production per pass), multi-facility zones (drawn in facility-id order) and orphan freeze (storage unchanged); largest-remainder apportionment sums exactly to the zone total with each building at or below demand; snapshot/restore rejects unknown, duplicate and non-water facility ids, a missing record for a placed facility, fractional/negative/over-capacity storage and non-array input atomically, and snapshot/facilityView reads are pure (they neither seed nor prune storage; only the pass syncs);
- live wiring: a deficit city drains storage below capacity and `utilitySnapshot.water` equals the freshest pass while the legacy twin keeps legacy ratios; two seeded live cores step to deep-equal saves; `waterSupplyFacilityAt` returns the view only at water cells; the `water-supply-consistent` invariant throws on each corrupt shape (unknown/duplicate/missing record, storage bounds, non-conserving totals, delivered above demand, delivery with no supplying zone) and passes on a stepped live core;
- a captured transaction checkpoint restores storage and `utilitySnapshot` exactly, and the first post-restore pass conserves against the restored storage;
- Save V26 round-trips drained storage exactly (re-serialization deep-equal) and continues identically for 400 ticks after save/load; a city with no water facility carries `waterSupply.facilities: []`; a V25 save migrates to full storage and continues byte-identically on a surplus city, and a V25-labelled payload still carrying a forged `waterSupply` (including fractional storage) is stripped and ignored, including a surplus city whose facility fronts two road components beside an unconnected building, which stays tick-identical to the uninterrupted run over 2,000 ticks; forged V26 payloads — unknown, duplicate or non-water facility, missing facility record, fractional/negative/over-capacity storage, non-array `facilities`, non-object entry, missing field, wrong game version — fail the load whole, leave a pre-existing core untouched, and the valid save still loads afterwards;
- the facility Inspector shows storage/production/delivered/zone lines for water facilities only, with concrete numbers — and, before the first pass after placement or load, labels flows "pending next pass" instead of zero flow lines — and inspection mutates nothing (serialized core deep-equal before/after); a captured checkpoint that rolls roads back to lower revisions still rebuilds the water component index (monotonic revision keys) and delivers against the restored roads;
- the deterministic performance budget (no wall-clock assertions) pins exactly 1 component-index build over 10 and over 100 steady passes, exactly 2 after one road extension, and zero builds added by `snapshot()` between passes, recorded in `tests/kernel-performance-evidence.md`.
## Save V27 and wastewater (Phase 9.2)

`tests/core-city-loop.test.ts`, `tests/save-v9.test.ts`, `tests/compound-mutation-rollback.test.ts` and `tests/presentation-contract.test.ts` cover the wastewater slice:

- characterization pins the inflow basis before the refactor: today's delivered volumes (surplus 12 = 5 + 7, deficit first pass 300) are the only legal source, with inflow the integer floor of `delivered × 4/5`; the `WASTEWATER_RULES` tuning shape is pinned;
- the pass conserves integer units exactly (`pendingBefore + collected = treated + pendingAfter` per facility, and `inflow + Σ pendingBefore = treated + Σ pendingAfter + untreatedDischarge` in total, with zone excess reported only as `uncollectedUnits` = `untreatedDischargeUnits` — facility overflow cannot occur by the acceptance cap) in surplus (all inflow treated, queue stays empty), deficit (queue fills, then drains when inflow stops), zone excess (treatment + queue acceptance caps collection, the rest discharges untreated), treatment-first multi-facility allocation in facility-id order, and orphan freeze (queue unchanged, nothing collected or treated); a failed advance is atomic (injected late throw leaves queues, lastPass and the pass counter unchanged) and a stale (mismatched-tick) water pass throws while a null pass (rolled-back shape) runs with zero inflow; with no water pass yet inflow is 0, and an unconnected building (delivered 0 in the real water pass) returns nothing; per-building collected and FIFO-attributed treated sums are largest-remainder exact over inflow (expected values derived in the test by an independent first-principles largest-remainder computation over inflow 50/140/340, not hand-pinned); snapshot/restore rejects unknown, duplicate and non-water facility ids, a missing record for a placed facility and missing/invalid `facilityId` or `pendingUnits` fields, fractional/negative/over-capacity pending and non-array input atomically; V27 restore compatibility accepts reordered facility records and ignores extra record keys (while still restoring atomically), and snapshot/facilityView reads are pure (they neither seed nor prune queues; only the pass syncs);
- live wiring: the wastewater pass runs after `water-supply` in the same tick (same pass tick, inflow equals Σ `floor(delivered×4/5)` over the freshest water pass), a deficit city queues pending wastewater on its first passes, `advanceWastewater` leaves `utilitySnapshot` deep-equal (it writes nothing there), the legacy twin has no wastewater system and keeps legacy ratios, and two seeded live cores agree on wastewater snapshots and last passes; `wastewaterFacilityAt` returns the view only at water cells; the `wastewater-consistent` invariant throws on each corrupt shape (unknown/duplicate/missing record, pending bounds, non-conserving totals, inflow not the return flow of delivered water, collected/treated above inflow, treated above treatment capacity, discharged differing from treated) and passes on stepped live cores including a queue-draining pass;
- a captured transaction checkpoint restores pending queues exactly, and the first post-restore pass conserves against the restored queue;
- Save V27 round-trips queued pending exactly (re-serialization deep-equal) and continues identically for 400 ticks after save/load; a city with no water facility carries `wastewater.facilities: []`; a V26 save migrates to empty queues and continues byte-identically on a surplus city, and a V26-labelled payload still carrying a forged `wastewater` (including fractional pending) is stripped and ignored; forged V27 payloads — unknown, duplicate or non-water facility, missing facility record, fractional/negative/over-capacity pending, non-array `facilities`, non-object entry, missing field, wrong game version — fail the load whole, leave a pre-existing core untouched, and the valid save still loads afterwards; latest-version expectations across the save/economy/transit tests and Python smokes pin `saveVersion: 27` / `0.27.0-wastewater`;
- the facility Inspector shows wastewater pending (always, derived empty before any pass syncs a record) and collected/treated/discharged plus zone inflow/treated lines for water facilities only, and inspection mutates nothing (serialized core deep-equal before/after);
- the deterministic performance budget (no wall-clock assertions) pins exactly 1 component-index build over 10 and over 100 steady passes, exactly 2 after one road extension, closed-form treated = inflow in surplus, and zero builds added by `snapshot()` between passes, recorded in `tests/kernel-performance-evidence.md`.

## Save V25 and curb regulation

`tests/transport2-network-store.test.ts`, `tests/save-v9.test.ts`, `tests/compound-mutation-rollback.test.ts` and `tests/presentation-contract.test.ts` cover per-segment curb regulation:

- derivation groups a building's frontage cells by effective regulation: one metered segment beside a free derived segment yields two curb facilities (`inv:curb:<building>#metered` priced 1.5 and `#none` free, same total capacity), a uniform override keeps the single historical aggregate facility, `no-parking` curb is excluded from legal parking so the destination falls back to its priced lot (and a reservation lands there), and permit pricing scales with the meter rate like the derived permit curb;
- `ParkingAuthoritySystem` owns the overrides: snapshot omits them when none are set, set/clear validates the segment id and regulation enum without changing state on rejection, snapshot/restore round-trips, restore rejects non-array/null/unknown-regulation/duplicate/empty-segment/non-object entries atomically (prior snapshot byte-identical), and purge drops only vanished segments;
- the live core facade (`setCurbRegulationAt`/`curbRegulationOverrideAt`, and the runtime pair beneath it) reprices only the targeted segment's destination through the existing parking model (a free curb segment drops a metered office's trip-end price to 0 and a reserve lands on the curb; a metered home segment raises its price), clearing with `null` restores the derived price, unknown regulations, non-road cells and arterial segments are rejected with `{ ok: false }` and a serialized-core-deep-equal no-change, overrides purge when the segment is demolished (runtime refresh and through the core's `bulldozeAt`), and two seeded cores given the same override step to deep-equal saves;
- Save V25 round-trips custom overrides under `transportation3R.parking.curbRegulationOverrides` and continues identically for 400 ticks after save/load; with no overrides the field stays out of the save; a V24 save migrates to derived regulation and continues byte-identically (including a V24 save stripped of a custom override, which continues like an uninterrupted default core, and a V24-labelled payload still carrying the field, which is stripped and ignored — even when its regulation is forged);
- forged V25 overrides — unknown, non-road or malformed segment, arterial segment, duplicate segment, unknown regulation, non-array/null/string field, non-object entry, empty segment id, wrong game version — fail the load whole, leave a pre-existing core untouched, and the valid save still loads afterwards;
- the `transportation-3r-consistent` validator throws on each corrupt override shape (unknown segment, duplicate, unknown regulation, non-array field, non-object entry) and passes a valid override on a stepped live core;
- a captured transaction checkpoint restores the captured overrides exactly after they are cleared, changed or added to;
- the Inspector shows a set curb regulation line for road segments that carry one, shows nothing for segments using derived regulation, and the curb-regulation editor renders only for parking-legal road segments (default/free/metered/permit/no-parking/time-limited/loading, preselected from the current override) and edits only through the typed core command: a valid draft applies and round-trips the save, the empty draft and reset post `null` (no override stored, editor back to the default), and an unknown-regulation draft surfaces the core `reason` and changes nothing (serialized core deep-equal, previous regulation kept); arterial segments render no editor.

## Save V24 and signal timing

`tests/transport2-turn-movements.test.ts`, `tests/transport2-network-store.test.ts`, `tests/save-v9.test.ts`, `tests/native-engine-bridge.test.ts`, `tests/compound-mutation-rollback.test.ts` and `tests/presentation-contract.test.ts` cover per-junction signal timing:

- the default timing is pinned tick-for-tick over ticks 0–79 for through, left (both axes) and right (both axes) movements — horizontal through `[0,30)`, horizontal left `[30,40)`, vertical through `[40,70)`, vertical left `[70,80)`, rights protected only in their own through window and permissive otherwise — before any refactoring, and `DEFAULT_SIGNAL_TIMING` deep-equals that table;
- validation rejects every fractional/`NaN`/unsafe field, a zero duration, a cycle below 4, durations not summing to the cycle, and an offset outside `[0, cycle)`, in the shared validator, the setter, snapshot restore and save hydration;
- a custom 40-tick cycle and a default cycle with offset 10 shift phase permissions exactly as specified, clearing with `null` restores the default phase table, and a rejected set leaves the previous override (and snapshot) untouched; the stored timing is a copy, immune to later mutation of the caller's object;
- snapshot round-trips preserve timing, restore rejects duplicate/unknown-junction/bad-sum/forged entries atomically (target snapshot byte-identical afterwards), a missing field restores to no overrides, and `configure()` purges timing for a junction removed on refresh;
- the live core facade (`setIntersectionSignalTiming`/`signalTimingAt`, and the runtime pair beneath it) returns the default, then the custom timing, refuses mid-block and two-leg cells with `{ ok: false }`, reports invalid timings without changing state, survives a legacy-shaped `intersections.restore({})`, and two seeded cores given the same timing step to deep-equal saves;
- Save V24 round-trips custom timing under `transportation3R.intersections.signalTimings` and continues identically for 400 ticks after save/load; with no overrides the field stays out of the save; a V23 save migrates to the default timing and continues byte-identically (including a V23 save stripped of a custom timing, which continues like an uninterrupted default core, and a V23-labelled payload still carrying the field, which is stripped and ignored — even when forged);
- forged V24 timings — unknown or duplicate junction, fractional `cycleTicks`, bad sum, offset at the cycle, negative duration, non-array `signalTimings`, non-object entry or timing, wrong game version — fail the load whole, leave a pre-existing core untouched, and the valid save still loads afterwards;
- the Prism transportation projection treats the six timing fields as integers (a forged fractional timing throws `safe integer` instead of quantizing), a custom timing changes only the control hash and survives save/hydrate, and the committed `tests/fixtures/prism-transportation/hashes.json` fixture passes unmodified as the default-unchanged tripwire;
- the `transportation-3r-consistent` validator throws on each corrupt timing shape (unknown junction, duplicate, bad sum, bad offset, fractional) and passes a valid custom timing on a stepped live core;
- a captured transaction checkpoint restores the captured timing exactly after the timing is cleared or changed (and after a legacy-shaped intersections restore);
- the Inspector shows the effective timing line (default and custom values) for signal junctions only, shows nothing for stop-controlled or non-junction road cells, and inspection leaves the serialized core deep-equal;
- the Inspector signal-timing editor renders only for an inspected signal junction (all six fields plus Apply/Reset, seeded from the effective timing) and edits only through the typed core command: a valid draft changes the effective timing, shows in the Inspector line and round-trips Save V24, reset posts `null` (no override stored, editor back to the default), and non-integer, bad-sum and out-of-range-offset drafts surface the core `reason` and change nothing (serialized core deep-equal, previous timing kept).

## Save V23 and crash roadway targets

`tests/transport2-network-store.test.ts` covers the explicit crash roadway target:

- a crash-response incident and its job carry the recorded `{ crashId, segmentId, anchorNodeId, laneIds }`, exactly one job targets a crash, facility choice uses distance to the anchor (a station nearer the crash but farther from the anchored building wins), the responder's destination is the anchor node, and arrival ticks match the route to the anchor;
- an incident without a roadway target keeps building-access dispatch;
- the `crash-responders-consistent` validator rejects a job whose crash or service incident is missing, whose roadway disagrees with the crash record, a duplicate active job for one crash, a terminal job still referenced by an outbound/servicing vehicle, or a completed job referenced by any vehicle (a returning vehicle may still hold its cancelled/failed job, and a returning pair keeps the missing-crash/anchor exemptions only while no vehicle is actively serving it, but a crash record that is present is always compared);
- in the live core the first assigned crash responder's destination is the crash anchor, never a building access node;
- a live crash whose anchor is more than 6 cells from every occupied building (seed 33, tick 2095, nearest building 7 cells away) creates exactly one service incident and exactly one dispatch job for that crash id, both carrying the roadway target to the anchor node and anchored to the nearest occupied building at any distance, and the dispatch round-trips and continues identically after save/load — the carrier building's distance never drops a crash (3R audit F1); a second live test clears every building the tick before the same seeded crash generates, pinning the real no-carrier fallback in `dispatchCrashResponse` (no incident/job for the crash, exactly one additional failed police outcome recorded); `tests/service-incidents.test.ts` pins the unanswered-outcome recording (score impact, save/restore shape, 128 cap), the radius-free nearest-occupied lookup and its code-unit tie-break; `tests/save-v9.test.ts` pins forged `incidentOutcomes` rejection at load (empty/bogus-kind/non-boolean/negative or fractional ticks/null/over-cap entries) with genuine outcomes at the cap round-tripping;
- a responder arriving at the roadway shortens the crash to arrival plus scene service time, with the exact seeded ticks pinned (dispatch 10, arrival 27, scene 17, crash end 44 against an unstopped 60, call completion 59);
- demolishing the crash roadway after dispatch cancels the job, resolves its incident, ends the crash, and returns the vehicle home idle; demolishing the anchor cell settles the same cancellation synchronously in the `bulldozeAt` call itself, so an immediate save reloads; a pruned crash record cancels its live job at the next tick, and demolishing the roadway while the responder is servicing recalls it home; demolishing a road behind a *returning* responder (police and fire vehicles both covered) repairs its routes without cancelling the serviced job, so the immediate save reloads and continues identically, and demolishing the anchor road itself while returning likewise loads (the present crash record is still compared, only anchor presence is excused);
- bulldozing a road under traffic, transit or freight settles the named vehicles in the bulldoze call itself, so an immediate save reloads and continues identically — the former known limitation (legacy `TrafficSystem` vehicles kept dead edge ids until the next tick, so saving in between failed with `invalid traffic edge reference`) is now closed for service, legacy traffic, surface transit and freight vehicles: `tests/traffic-simulation.test.ts` pins the queued-vehicle outcome equivalence with the next traffic step, the traversed-edge prune behind a moving vehicle, and both core save -> load -> continue continuations (demolished edge ahead of the vehicle, and demolished road already traversed behind it); `tests/transit-vehicles.test.ts` and `tests/transit-integration.test.ts` pin the transit equivalent (passenger requeue, traversed prune, failed-run counting, fleet-unit release, and the core continuation); `tests/economy-freight-vehicles.test.ts` and `tests/save-v6.test.ts` pin the freight equivalent (`needs-replan` for an edge demolished ahead, `failed` at the origin, traversed prune still delivering, and the core continuation with cargo cancelled and the order waiting);
- `shortenIncident` never extends a crash (a later end is a no-op) and clamps an end at or before the start to `startTick + 1`; a failed tick rolls the whole authoritative state back, including crash-responder jobs and incidents with their roadway targets;
- a recalled ambulance reaching home does not admit a patient for its cancelled job (only a job marked completed admits), while a genuinely completed medical response still hands exactly one patient to intake;
- a mid-response V23 save round-trips deep-equal and continues identically to the unsaved run after load;
- a genuine V22 save migrates to V23 with no roadway target and no invented responder job, keeping building-access dispatch;
- forged V23 targets (missing crash incident, missing service incident, mismatched roadway segment, duplicate responder job, terminal job with a still-outbound vehicle, completed job still held by a returning vehicle, returning job held by no vehicle, forged lanes on a returning pair whose crash record is present) fail the load; a returning pair whose crash record was pruned, or whose anchor road was demolished while its present crash record still agrees, still loads.

## Save V22 and construction finance in the ledger

`tests/economy-integration.test.ts` covers the construction-ledger posting:

- completion debt equals the pro forma loan to the cent, and the developer's net cash after closing is lower by exactly the interest carry than a no-carry project's;
- completion debt equals `round(loan × 100)` exactly over seeded loan/carry pairs — fractional cents, zero and full carries, and carries above half the loan — with posted draw and interest targets non-negative and non-decreasing at every tick;
- advance is idempotent at a repeated tick, catches up identically from misaligned ticks, and reaches exactly the loan on a schedule the registry cadence does not divide;
- a cancellation between passes posts nothing further and repays exactly the posted balance with zero residual construction debt;
- a released, cancelled or bulldozed commitment settles its project in that same tick (several releases in sorted award-id order), so no tick or save carries a project without a live commitment;
- repaying beyond the recorded ledger debt throws and leaves every balance untouched;
- on every pass, ledger debt equals the finance book's posted balances and the ledger sums to zero, deterministically across two identical runs;
- a live core saves as V22, round-trips deep-equal with posted balances intact, and continues identically after load, matching a twin core exactly;
- a V21 save whose mid-construction project and ledger carry no postings migrates to zero posted balances, catches up once, and finishes with no residual construction debt and no negative debt;
- forged V22 posted balances (negative, fractional, above the completion target, or missing) fail the load and leave the live core untouched.

## Save V21 and Phase 8 life cycle acceptance

`tests/city-foundation.test.ts` covers the life cycle:

- coming of age, retirement and children leaving home keep each home's headcount, and every move is drawn from the start-of-the-month household weights, so newly-of-age singles do not retire and newborn families do not lose children in the same month;
- births and deaths happen in whole people, change household members by births less deaths, fit in their homes — a senior death this month frees a place a birth can claim, and a carried birth happens when room returns — and carry fractions up to one whole birth;
- housing takes births and deaths in place and rejects unknown placements or negative residents;
- forged life-cycle snapshots are rejected, including life-event totals (such as 10^15) beyond what the elapsed months could accrue, with the month tick inflated to loosen the bound, and per-household savings beyond what the settled months could accrue.

`tests/economy-integration.test.ts` runs a live city for 4,100 ticks:

- whole births and deaths happen, and households still match housing;
- in a saturated live city births happen over 400 months, bounded by the deaths and vacancies that made room for them;
- the panel shows life events;
- the current save envelope (carrying the V20 households and V21 life-cycle fields) round-trips and continues identically;
- V20 migration invents no events;
- forged household saves (a cohort in a nonexistent building, tripled cohort weight, empty cohorts over housed residents, 10^15 births, and the same totals with the last month tick — and the clock tick too — inflated to loosen the bound) are rejected through `hydrateCore` with the live core untouched, while a genuine save taken after months of life cycle round-trips and continues identically.

## Save V20 and Phase 8 household acceptance

`tests/city-foundation.test.ts` covers the household registry:

- households form in the band's mix of types and hold exactly the residents placed;
- everyone has one age group and one activity;
- leaving residents take a proportional share of every household, and arrivals blend savings;
- households emptied by housing leave;
- households short of money draw savings down, borrow, then repay;
- settling a month (`settleMonth`, via `settleHouseholds` on the live core) moves only registry savings/debt: the property-ledger snapshot and the treasury balance are unchanged (F7 — household money is registry-local shadow money, never posted);
- snapshots round-trip and forged ones are rejected;
- the pure household-housing validator passes matching state and rejects offsetting cross-building mismatches, empty cohorts over housed residents, cohorts referencing no placement, and housed-plus-unplaced disagreement with the population.

`tests/economy-integration.test.ts` checks the live city:

- households follow housing every tick, and the panel and inspector show them;
- the current save envelope (carrying the V20 households field) round-trips and continues identically;
- V19 migration forms households from the placed residents;
- the `households-match-housing` invariant validates households per building against placements, plus housed plus unplaced against the population, every 50 ticks on the live core;
- immediately after an outside-tick housing mutation (bulldozing a residential building, executing a site assembly), a save still loads and continues identically, because the mutation reconciles households synchronously;
- the Phase 8 performance budget (F6): deterministic wrapper counters over 1,000 ticks — reconcile calls passing the identity skip, the cohort ceiling (≤ 7 per placement key, ≤ 42 per building) and the cohort/placement sort input sizes — with no wall-clock assertion (see the Phase 8 section of `tests/kernel-performance-evidence.md`).

`tests/save-v6.test.ts` characterizes the pre-household migration boundary:

- a Save V6 loaded through the current chain (`hydrateCore`) seeds housing placements and household cohorts during hydration, before any step: population, housed, unplaced and people totals match both the uninterrupted run and a current-envelope load of the same city at the same tick, and stay conserved (housed plus unplaced equals the population, people equal housed residents) after further ticks. The band/tenure split is the fresh seed placement, because V6 stored no placements to restore;
- the version-pinned `hydrateCoreV6` envelope reader alone leaves housing uninitialized — no placements, cohorts or derived people at load despite a restored population — and forms them on the first tick-time housing sync after load, since seeding is the V7 migration link's step, not the V6 reader's.

## Phase 8 household travel demand acceptance

`tests/trip-demand-conservation.test.ts` covers the derivation and generator:

- the commute table equals workers per person from household membership;
- type-level car ownership and reduced mobility reproduce the legacy band averages (55/85/95% car ownership over non-reduced travelers, 6% reduced mobility) exactly at each band's legacy mix, and stay in range for every band and type;
- a legacy-mix home derives unit commute and shopping multipliers in every band, generates trips deep-equal to the no-demand generator, and splits travelers segment-for-segment like the legacy formula;
- a senior-only home emits no commute trips and shops below the flat legacy rate, family and single homes commute more, the employed pool total is conserved, and senior segments carry less car access and more reduced mobility;
- derivation is deterministic and cohort input order does not matter, with buildings ordered by code unit (matching registry snapshot order, locale-independent);
- quantised segment shares sum to 1 within half a quantum per cohort; `MobilityScheduler` normalises by the actual total, so mode weights stay exact.

`tests/city-foundation.test.ts` covers the registry revision and the live core:

- `HouseholdRegistry.revision()` bumps only when cohort types/weights change (effective reconcile, life-cycle month, restore, life-cycle restore), never on identity-skipped or no-change reconciles or money settling, and is absent from the persisted snapshot;
- demand follows households restored or reconciled alone with placements and life-cycle tick untouched (no stale cache), and checkpoint rollback restores demand with the city byte-identically;
- live-core multipliers are exactly 1 from formation until the first life-cycle month runs on formed households (seeded sites, tick 1 through tick 49), then drift;
- `travelDemandSnapshot()` covers exactly the housed people once households form;
- repeated reads return the identical cached object and perform zero registry-snapshot derivations, and a refresh after the registry changes performs at most one (counter wrapper on the public registry snapshot);
- derived demand is deep-equal after save/load, and further ticks continue identically.

`tests/save-v6.test.ts` pins the accepted pre-V20 limitation: a V6 load forms households at the legacy mix (demand exactly legacy at formation) while the uninterrupted run has drifted, so the two diverge only through household-type-dependent travel; from a current-version save, continuation is identical with no mirror.

The exact decision-weight pins in `tests/transport2-network-store.test.ts` (3R.6 meter-rate tests) and the final-balance pins in `tests/economy-integration.test.ts` (7R.6 completion) were re-derived for this slice: life-cycle drift moves homes away from the legacy mix over hundreds of ticks, so weights and balances shift slightly; their direction, conservation and zero-sum assertions are unchanged. The 3R.7 seeded-crash pin moved with them (tick 2095 → 1035): measured on the same fixture, decision weight first differs at tick 100 (9.984 merged vs 10.000 on main) and the en-route vehicle count first differs at tick 500 (10 vs 11), so the fleet-seeded crash generation lands earlier; the test's assertions are unchanged.

## Personhood P1 acceptance (derived persons)

Spec: `docs/superpowers/specs/2026-12-15-personhood-design.md` (§5/§6.2/§8–§12); plan tasks 1–8 in `docs/superpowers/plans/2026-12-15-personhood-p1-derived-read-model.md`. No save version change (Save V26 remains head) and no kernel invariant in P1 — calibration identities are pinned by tests, the travel-demand precedent.

`tests/economy-integration.test.ts` covers materialisation:

- characterization (Task 1): `peopleSummary()` people/byAge/byStatus/byEducation/vehicles, cohort count and population pinned exactly on the seed-77 fixture at tick 1,000 before materialisation existed;
- hash draws (Task 2): `personHashU01`/`personHashInt` deterministic over 1,000 seqs, in range, decorrelated across salts, `displayNameFor` pool-stable per seq;
- apportionment (Task 3): `apportionBuckets` sums exactly, stays within 1 per bucket, breaks `.5/.5` ties by key ordinal, and zeroes at population 0; `materialisePersons` conserves the population exactly citywide (housed + unplaced), per-bucket counts equal the apportioned targets, unplaced residents get full `homeBuildingId: null` persons from the `residentShares` mix, input order never matters, and by-age totals stay within one per cohort of the float summary (§6.2 bound);
- household grouping (Tasks 3–4 + review): a deterministic sweep over every household type × fractional weights asserts conservation, that no household holds a child without an adult, seniors appear only in all-senior households, reported types equal actual compositions, and per-cohort household counts stay within ±1 of the fractional weight (`planPersons`);
- attributes (Task 4): every `ageGroup` equals `ageGroupOf(birthTick, tick)`, ages stay in group ranges (senior ≤ 94), status follows the rate rule exactly at rates 0 and 1 without renumbering or changing birthTicks/education, and names come from the pools;
- validator (Task 4): `validatePersonReadModel` passes genuine models and rejects a dropped person, a duplicated sequence, an unknown home building, a member moved into another household, and an age group inconsistent with its birthTick;
- budget (Task 7): the synthetic 100k-resident/5,000-building/20,000-cohort counts in the Personhood P1 section of `tests/kernel-performance-evidence.md`.

`tests/city-foundation.test.ts` covers the live core (Task 5): cold diagnostics read zero; a lazy `personsInBuilding` first read builds one plan and materializes only that building, byte-identical to the same slice of the pure citywide pass and of `personReadModel()`; housed + unplaced persons equal the population with each building within 1 of its fractional housed residents (including a live fractional-allocation case past the 50-tick cadence); `personAt` round-trips the memoised view and resolves unknown/malformed ids to `undefined`; repeated reads return memoised arrays with zero new derivations/materialisations and at most one snapshot derivation plus exactly one plan rebuild after a registry-changing step (counting wrapper); reads leave `serializeCore` deep-equal and the registry revision unchanged; persons are identical after save/load and continue identically; checkpoint rollback restores persons with the city while the cache itself is never captured; twin seeded cores materialize identical people and work counters.

`tests/presentation-contract.test.ts` covers the Inspector (Task 6): the `Residents: N people` line with rows capped at 25 (`name · age · lifeStage · status`) plus the `and N more` overflow, the read-only `inspectPerson` card (household members named from the same household, agreement with `personAt`, unknown ids reported not thrown), and serialize-before/after identity for both.

## Save V19 and 7R redevelopment acceptance

`tests/economy-integration.test.ts` covers the sixth 7R slice:

- each safeguard blocks in turn: relocation capacity, lower-income protection and net loss of homes, and the protection policy scales the affordable rentals reserved;
- a vacant building displaces no one;
- settlement pays relocation aid and buyouts, pays off the building's mortgages and keeps the ledger balanced;
- only the 24 most recent cases are kept;
- forged records are rejected;
- a live displacement check matches the building's unit stock, and the housing panel shows the safeguards;
- Save V19 round-trips and continues identically, and V18 migrates with no cases.

`tests/redevelopment-core-integration.test.ts` checks that each live redevelopment that starts was settled, that the inspector can find its case, and that the ledger balances.

## Save V18 and 7R planning acceptance

`tests/economy-integration.test.ts` covers the fifth 7R slice:

- an application passes concept, zoning, planning review and permit in order, and financing closes only after the permit;
- a permit is used once;
- variances follow the by-right intensities and the density bonus;
- low-intensity by-right homes skip review;
- the permitting reduction shortens the schedule;
- unused permits lapse 500 ticks after they issue, swept on the 50-tick registry pass even when no new award arrives;
- forged pipelines are rejected;
- a live city files applications before it builds and every project under way was approved, and the inspector and housing panel show approvals and applications;
- Save V18 round-trips and continues identically, and V17 migrates with no applications.

Four existing live tests now allow for planning time before construction:

- city foundation: 160 ticks;
- routed garbage migration: 350 ticks;
- safeguarded redevelopment: steps until the replacement starts, and compares population across that step;
- 7R.6/7R.7 live finance: 80 ticks.

## Save V17 and 7R development finance acceptance

`tests/economy-integration.test.ts` covers the fourth 7R slice:

- a financed project's line items sum to its total cost, and debt plus equity fund it;
- the cheapest accepting lender lends, and the cheapest contractor with free crews builds;
- thin coverage is refused;
- a developer short of the extra equity is refused;
- a full lender sends later loans elsewhere, and no lender exceeds its exposure;
- a boom escalates hard costs, stretches the pro forma's `scheduleTicks` by `delayTicks`, and keeps lender and prefab baselines distinct. Crews run out, later awards are deferred, and crews free up at the finance completion tick. The REA-01 integration fixture checks occupancy and availability, the delayed commitment release and ledger, cancellation between lender and occupancy dates, and continuation of both new and pre-existing schedules across save/load. The Phase 7 Chromium smoke checks the resulting dates and transition in the Housing board;
- projects settle as completed or cancelled in the tick their commitment is released or cancelled, repaying exactly their posted balances;
- forged books are rejected, including a snapshot whose overlapping projects exceed a contractor's crews at a start tick or whose summed loans exceed a lender's exposure limit, while disjoint projects admitted after earlier ones complete restore fine;
- every live award has a pro forma, and the inspector and housing panel show the pipeline;
- Save V17 round-trips and continues identically, V16 migrates without inventing pro formas, and the V7 oracle has no finance book.

## Save V16 and 7R mortgages acceptance

`tests/economy-integration.test.ts` covers the third 7R slice:

- underwriting:
  - each band borrows its target loan-to-value;
  - high loan-to-value loans pay a premium;
  - debt-to-income caps the payment;
  - a down payment beyond savings disqualifies the buyer;
  - a higher rate shrinks the loan;
  - carrying costs match the V7 1.5% rate;
- the book:
  - a buyer turned down gives way to the next band up;
  - a home no band can finance is bought with cash;
  - payments amortize the loan, and a loan is fully repaid at the end of its term;
  - departing owners pay off the newest loans;
  - the ledger stays at zero cents;
- forged loans are rejected, including a payment below the first month's interest on principal, which would negative-amortize in service;
- a live city finances or pays cash for every home sale, the inspector and housing panel show loans and owner costs, Save V16 round-trips and continues identically, and V15 migrates owners debt-free.

## Save V15 and 7R markets acceptance

`tests/economy-integration.test.ts` covers the second 7R slice:

- landlords cut rents into vacancy and raise them in a tight market, within the premium bounds, and hold them in the healthy band;
- first sight records occupancy without counting leases, sales or rent;
- home sales settle between the offer and the seller's reservation; a sale is recorded only when its proceeds actually move to a registered owner — comparables, sale counters and the mortgage sale all sit inside that collection, as with rent, so an ownerless increase feeds none of them — and recorded sales move the index with weight in proportion to the number of sales;
- the ledger stays at zero cents through rent and sales;
- a live city posts rents and sells homes, the inspector and housing panel show both markets, Save V15 round-trips and continues identically, V14 migrates without inventing history, and forged markets are rejected.

## Save V14 and 7R acceptance

`tests/economy-integration.test.ts` covers the first 7R slice:

- residential units always sum to the building's units, each in exactly one state, and a unit with any resident is occupied;
- transfers reconcile buyer, seller and ledger, lenders finance shortfalls, sellers repay debt from proceeds, and adopted history is never replayed;
- a live city registers every holder, and a recorded sale posts on the next registry pass;
- Save V14 round-trips and continues identically, V13 migrates holders with zero balances, and forged ledgers are rejected.

## Save V13 and 6R acceptance

`tests/economy-integration.test.ts` covers the 6R slice:

- the 16-sector catalog: recipes and skill mixes sum to one, and every V7 archetype maps stably to a sector it supports;
- double-entry postings keep the ledger at exactly zero cents, and profit repays debt;
- insolvency closes a firm and its debt is written off, while stock on hand secures working capital;
- a live city keeps one balanced account per active firm, and the V7 oracle has no accounts;
- Save V13 round-trips and continues identically, V12 migrates with zero balances, and unbalanced, mis-sectored or orphaned accounts are rejected;
- the economy panel lists sectors and ledger totals;
- buyers choose suppliers by delivered cost, congestion can flip the choice to imports, and thin stock carries a risk premium;
- founders enter the sector idle local skills fit best, and saturated markets score lower;
- expansion is paid in cash and capped, contraction is floored, and the ledger stays balanced;
- skilled labor never exceeds the workers of a skill or the jobs of a tier, overqualified workers fill jobs below their skill but never above it, workers beyond commuting range are not hired, and the V7 oracle keeps its single labor pool;
- idle-by-skill counts workers in their own tier (the audit reproduction: 40 high-skill workers filling a retail firm's 10 jobs leave `{0, 0, 30}` idle, never negative, with employed + idle == supply per tier), and entrepreneurship decisions are unchanged where matching needed no substitution;
- firm-account restore is atomic and rejects negative cash, fractional or negative counters and duplicate firms without committing anything, the account binding is enforced in both directions, and forged V24 saves (negative cash, missing account, `writtenOff = -1`, duplicated account) fail the load while genuine multi-thousand-tick cities hydrate strictly;
- every firm closure path — eligible-building sync, building removal and lifecycle insolvency — winds the account up: account gone, debt written off, ledger still zero, and only firms that had opened count as closures; genuine play (paintZone on an occupied cell, bulldozing) reaches closure only through building removal, with the sync wind-up as a defensive fallback;
- loads with no accounts policy never trip the binding: an empty ledger binds to forming/closed-only firms, the V7 oracle ticks with operating firms and no accounts, and its V7 save hydrates into a live core whose accounts open lazily at settlement;
- the `economy-accounts-consistent` kernel invariant is registered on the live core only (every `ECONOMY_CADENCE.lifecycle` ticks, derived from that constant by test assertion, after that tick's settlement and production clearing) and passes a 3,000-tick genuine soak with a fresh clearing at every due tick, its pure validator rejects duplicated/missing/orphaned accounts, negative, fractional or non-finite cash, negative debt, an unbalanced ledger, a misfitting sector, capacity outside the 0.5×–2× band, filled jobs above capacity, and labor snapshots with employed above supply or filled above jobs, cross-checks a same-tick clearing's job tiers and filled total against the firms (exempting a stale clearing, which can legitimately lag outside-tick firm changes such as a bulldoze), and corrupting live account state faults the next due tick with rollback; its derived labor/supplier checkpoint capture is by reference (pinned by identity test, cost measured in `tests/kernel-performance-evidence.md`), not a per-tick sort/clone;
- `tests/compound-mutation-rollback.test.ts` injects a failure into the first production cycle of a lifecycle tick (after settlement posted and the tick-500 labor clearing allocated) and requires the full current save, firm accounts, economy scheduler state, derived labor/supplier views and both RNG stream sets to roll back byte-identically, then continue identically to an uninterrupted twin; the checkpoint also restores the derived labor and supplier views exactly when restored directly;
- the 6R performance budget in `tests/economy-integration.test.ts` counts deterministic work on a formation lifecycle tick and a settlement+dispatch lifecycle tick (labor allocations and their firm arguments, idle recomputations per forming firm, settlements, production cycles, candidate scorings and pathfinds per dispatch) through public-method wrappers; exact seed-77 counts are pinned with structural ceilings in firms, pools, gateways and dispatches, recorded in `tests/kernel-performance-evidence.md` — no wall-clock assertion.

### ECO-03 stock spoilage acceptance

The economy integration tests pin the production interval boundary, rates and protected reservations, freight arrivals and cancellations, unchanged accounts without sales, frozen legacy replay, exact save continuation, and late-fault stock rollback. The Economy drawer must label the amount as a projection on current stock; showing it must not write state. After the production build, run `python tests/smoke/eco03_stock_spoilage_smoke.py` to exercise the drawer before advancing ticks and after loading at both desktop and compact viewport sizes.

## Save V12 and 5R acceptance

Current persistence is save format 1. `tests/save-v9.test.ts` checks that it holds exactly the V34 city data, that V34 and format 1 cities continue identically after loading, and that mixed, malformed and newer markers are refused. `tests/smoke/krn03_save_atomicity_smoke.py` checks in the browser that a refused file leaves the running city and stored save unchanged.

The 5R tests are in `tests/transit-integration.test.ts`. They cover these acceptance criteria:

- owned units cap departures; a short headway queues slots late and then misses them, and does not create vehicles;
- the contract operator is finite, and a depot adds storage and takes idle units off the contract premium;
- timetable lateness carries from run to run through a single unit, and two runs of the same city are identical;
- passenger weight is conserved through fleet-limited partial boarding;
- wear sends units to maintenance bays, and they return restored;
- headway holding holds a bunched on-time vehicle and lets a late one run on;
- depots need road frontage, block other uses and are paid from the treasury;
- Save V12 round-trips fleet state exactly and continues identically;
- V11 saves migrate existing lines to contract-operated service plans;
- forged fleet state is rejected;
- segmented travelers conserve trip weight and submit at most one car trip;
- competitive transit removes car trips and serves travelers without a car;
- short trips walk, middle-length trips cycle, and reduced-mobility travelers neither cycle nor walk far;
- a full vehicle leaves riders behind without losing their weight;
- the live core prices money by income band and splits travelers by the bands housed at the origin;
- a save taken immediately after enabling, disabling or re-enabling a transit line round-trips and continues identically for 60 ticks, at every step of a toggle matrix (including toggles between the same ticks), in `tests/audit-hardening.test.ts`;
- live toggles separated by ticks keep the dispatch ledger (dispatched and missed runs, `nextDispatchTick`, scheduled and missed fleet slots, running slot ticks) recorded from the unfixed build — the toggle-time reset changes no live outcome;
- a legacy save whose transit ledger still names a stale dispatch tick loads unchanged, round-trips deep-equal, and continues materialising backlog slots exactly as restore did before the fix;
- disabling a line freezes its parked fleet (audit F2), in reachable states only: an `awaiting_bay` unit of a disabled line keeps its worn condition, takes no bay and starts no maintenance while disabled (an enabled line's awaiting unit takes the bay instead), a unit already in maintenance finishes and returns at condition 100, lowering the disabled line's fleet limit retires surplus idle units newest-first (limit 0 frees all), and an enabled line short of depot storage evicts the oldest idle disabled-line unit for a city-depot slot instead of a contract unit; the `removeStop` auto-disable path keeps the fleet parked, and a save taken while disabled with a unit still in service round-trips and continues identically, with the released unit returning to the fleet;
- the whole-city soak in `tests/audit-hardening.test.ts` saves and continues after every scripted mutation (including enabling the transit line, with no step before the checkpoint) and requires byte-identical saves across two seeded runs;
- the `transit-consistent` kernel invariant is registered on the live core (every 10 ticks): a genuine busy city (moving vehicles with riders, in-service units, waiting queues, accrued fares at a constant fare) passes the pure validator, each forged relation (missing line/stop/depot/vehicle references, a duplicated cohort, a fare ledger above or below `boardings x fare`, a negative fare ledger, completed weight exceeding boarded weight, an over-capacity depot, reset unit/depot/vehicle id counters, a ready unit below dispatch condition, inconsistent schedule counters) throws, a long soak across a fare change and a save/load never trips it, a refund larger than a restored fare ledger does not drift the fare baseline (`tests/transit-vehicles.test.ts`), and a migrated save whose riders are onboard against a zeroed ledger completes them without tripping residual-relative conservation, in `tests/transit-integration.test.ts`;
- V5 hydration binds every in-flight vehicle to a contract unit exactly once — including with three vehicles in flight under a forged ledger limit of one and a second line with no ledger entry — and the chained V12 migration binds none twice, in `tests/save-v5.test.ts`;
- a failed tick with a live fleet (depot-backed line, vehicles moving with riders aboard, units in service, queues non-empty, fares accruing) rolls back the fleet, queues, vehicles, operations, mobility and fares byte-identically, with the wrapper proving the fleet changed during the failing tick, in `tests/compound-mutation-rollback.test.ts`;
- the depot inspector (stored units/storage, maintenance bays, mean condition, lines served) and every 5R `collectTransitPanelState` field mirror the authoritative fleet/operations state, and the base operations snapshot carries no hard-coded active-vehicle count, in `tests/transit-presentation.test.ts`;
- exact boundaries: a timetable slot one headway old departs late while one tick older misses; reduced-mobility walking stops between 4 and 5 cells and cycling between 40 and 41 cells; fabricated lower-only and upper-only housing origins produce the exact 55%/95% car-ownership shares (after the 6% reduced-mobility carve-out) and band money weights, in `tests/transit-integration.test.ts`;
- the disabled-line fleet freeze never trips `transit-consistent`: soaks with lines repeatedly disabled/re-enabled, units retired by storage eviction and by fleet-limit lowering, and a save/load while disabled each run 60+ ticks past invariant cadence boundaries on the live core without a false trip, in `tests/transit-integration.test.ts`;
- deleting a stop outright settles synchronously in the removal call (5R audit addendum): cohorts queued at the removed stop strand into the schedule left-behind counter with no fare change, queued cohorts alighting at or transferring through it re-target to the nearest remaining stop (direction tie-break, transfer legs board where the re-targeted leg alights or truncate), onboard cohorts alight at the next stop, a vehicle dwelling at the removed stop or on a line dropping below two stops (which auto-disables through the existing path) fails through the requeue/refund path with its fleet unit released in the same call, and moving vehicles re-base their stop index (settling dwelling at the following stop when their destination vanished) — each case passes the pure validator immediately after removal, runs 40 ticks with the invariant active without throwing, conserves boarded weight and fares exactly, and a save taken right after the removal round-trips and continues identically on the restored core and on a twin core, in `tests/transit-integration.test.ts`, with the queue-level settle contract (atomic rejection of queue moves) in `tests/transit-passengers.test.ts`;
- a removal whose settle fails (a throwing stop-removed listener after the core settle has run) propagates out of `removeStop` and the transaction checkpoint restores the stop, queues, vehicles and ledgers byte-identically, after which the same removal succeeds and soaks clean, in `tests/transit-integration.test.ts`;
- the settle is atomic across its own phases: a throw injected in the vehicle phase (a requeue enqueue fails after the partition mutated the onboard list) or in the queue phase restores vehicles, queues, operations and fleet snapshots byte-identically, in `tests/transit-integration.test.ts`;
- reverse-direction moving vehicles settle coherently: a reverse destination removed (in either direction) settles the vehicle dwelling at the following stop with segment edges and running ticks cleared, a reverse departure from a removed origin settles dwelling at its destination, and removals before/after the current index leave the moving run's segment intact with only its index re-based, in `tests/transit-integration.test.ts`;
- a rider bound for the recovery stop alights there when its dwelling vehicle fails at a neighbouring removed stop, even when its alighting stop was never re-targeted; the beyond-recovery rider requeues with a refund, re-boards, and completes with each leg charged exactly once, in `tests/transit-integration.test.ts`;
- every cohort queued on a line dropping below two stops strands into the left-behind counter, referenced the dropped stop or not, in `tests/transit-integration.test.ts`;
- an onboard cohort dropped because its line has no stop left is refunded its paid fare and boardings weight through the refund path (never counted as a failed run beyond the run's own failure), keeping the fare ledger consistent, in `tests/transit-integration.test.ts`;
- the player's own commands settle: `TransitPanelController.removeStop` (which rewrites the line through `setLineStops`, leaving the stop itself in place) settles vehicles and queues synchronously in the command call, appending a stop leaves a moving run untouched, and reversing a route re-bases vehicles by stop id (adjacency-broken segments settle dwelling at their destination; rider references to still-served stops are unchanged) with the invariant active throughout, in `tests/transit-integration.test.ts`.

## Seeded command fuzzer

`tests/audit-hardening.test.ts` ends with a seeded, deterministic fuzzer over player commands. A tiny PRNG local to the test file (Mulberry32; never `Math.random`) picks from a weighted catalogue built from the public `SimulationCore` / `TransitPanelController` surface the UI calls — roads, zones, bulldoze, utilities, service facilities, transit stops/depots/lines (create, set stops, remove stop, enable/headway/fare/fleet incl. `applyLineConfig`), curb regulation, intersection control and signal timing, parking-meter rate, development policy, service funding, tax rates and site assembly — interleaved with ticks on a small flat starter city. After every mutation it requires: (1) a save taken right then loads and re-serializes byte-identically (hash-compared); (2) on a sampled subset, the restored core continues identically to the live core; (3) a command that reports failure (`ok: false`, a throw, or `painted: 0`) leaves the serialized core byte-identical — no partial mutation; (4) kernel invariants stay green (they throw during `step()`). A failure aborts with the seed and the full logged command history for minimisation. Regression tests minimised from fuzzer finds sit next to the fuzzer (a save taken right after removing a line stop under a vehicle, and building a road over a zoned cell).

The default run is 3 seeds × 30 commands and takes a few seconds. Scale it locally (not in CI) with the `FUZZ_SEEDS` environment variable, e.g. PowerShell `$env:FUZZ_SEEDS="20"` or shell `FUZZ_SEEDS=20`, then run `node --experimental-strip-types --test --test-name-pattern="seeded command fuzzer" tests/audit-hardening.test.ts`.

## Save V11 and 4R acceptance

Tests in `tests/save-v9.test.ts` require an exact V11 round-trip of `civicInstitutions`, identical continuation after load, rejection of forged records, and V10 → V11 migration that keeps every facility and seeds it fully staffed.

Tests in `tests/service-core-integration.test.ts` cover the 4R acceptance criteria:

- a facility with no staff has no capacity and no vehicles;
- capacity, vehicles in service and dispatch turnaround rise with staffing;
- hiring is limited by the labor pool, the regional allowance and funding;
- under-funded maintenance wears buildings and fleets and takes vehicles out of service;
- one crewed unit answers one call, and no unit is assigned to two incidents;
- hospitals are healthcare institutions with beds, staff and ambulances;
- patients wait for staffed beds, discharges free beds for the queue, long waits cut the healthcare outcome, and the queue is bounded by the maximum wait;
- walk-in patients arrive in proportion to residents;
- school seats need teachers, and crowded classes lower teaching quality;
- with one free unit the most severe call is dispatched first;
- time on scene scales with severity and crew strength, and an emergency unit restocks at base for its recovery time before it can be booked again, including across a save, while garbage units are exempt from recovery and return to service at once;
- each waste facility processes only its own intake at its staffed rate; recycling diverts 60% and hauls its residue to a landfill with room; a full landfill transfers its intake to another depot;
- the `civic-institutions-consistent` kernel invariant is registered on the live core only (every 25-tick shift) and passes while services operate, and forged `civicInstitutions` saves are rejected in the current head envelope with live restores atomic on failure;
- deterministic 4R performance budgets (no wall-clock assertions): derived views are cached between shifts and recomputed at most once per facility per shift, and transaction-checkpoint capture copies one civic record per facility while computing no derived views and restoring them exactly — recorded in `tests/kernel-performance-evidence.md`.

`tests/compound-mutation-rollback.test.ts` forces a failure late in a staffing-shift tick and requires the whole V11 save, including `transportation3R` and `civicInstitutions`, to roll back.

`tests/save-v9.test.ts` also runs a seeded live city in which an ambulance delivers a patient to a clinic, then checks the V11 intake round-trip, identical continuation, loading a V11 save without intake, and rejection of a stay at a non-healthcare facility.

## Save V10 acceptance

Tests in `tests/save-v9.test.ts` require:

- exact V10 round-trip of `transportation3R`;
- neutral 3R initialization when loading V9;
- that a seeded live city with generated crashes and a managed parking inventory continues identically after save, load and continue.

Tests in `tests/transport2-network-store.test.ts` cover:

- parking inventory derivation;
- managed sync and dwell release;
- priced off-street lots and garages at every zone and density, metered retail curb parking, and the resulting meter-rate mode shift (residential low/medium curb and industrial curb stay free; high-intensity residential curb is permit-priced);
- scarcity raising the generalized car cost;
- deterministic crash generation, and its sensitivity to volume, speed and control type;
- crash capacity effects, responders, the concurrency cap and pruning;
- the `transportation-3r-consistent` kernel invariant registered on the live core only (every 100 ticks), passing on an operating city with identical saves with and without it;
- corrupt 3R save payloads rejected at hydration, failed live 3R restores atomic, and stale references pruned on network rebuild and save load: active incidents on demolished segments or lanes end as history, not-yet-started dangling incidents are removed, and `lastSteppedTicks` and dynamic-routing keys for removed junctions, carriageways and movements are dropped with the cost epoch preserved.

## Save V9 acceptance (Urban Fabric layer)

Tests require:

- exact Urban Fabric cadastral/zoning/building/property round-trip;
- deterministic continuation after load;
- deterministic V8 → V9 migration;
- no fabricated legal/property history;
- legacy lots rebuilt from persisted cadastral topology;
- valid live parcel references in zoning, canonical buildings, and current holdings;
- historical transaction IDs to resolve to a live parcel or lineage-recognized retired parcel;
- mutation → save → hydrate → continue integrity;
- explicit Save V8 compatibility;
- inherited World Foundation restoration before dependent legacy gameplay construction.

Stack 7 changes no save field, save version, hydration authority, or migration semantics.

## CI behavior

`.github/workflows/ci.yml` is the single permanent workflow. Its canonical required job is `acceptance`.

Order is deliberate:

1. checkout with history needed for changed-file policy;
2. Node 22 setup and lockfile install;
3. fast deterministic verification;
4. network-backed dependency security audit;
5. Playwright/Pillow/Chromium setup;
6. deterministic asset source validation;
7. production build;
8. portable browser/visual acceptance;
9. diagnostic artifact upload on failure when `test-artifacts/` exists.

The browser setup and full smoke stack therefore do not run when formatting/type/policy/unit checks can fail first.

## Failure ownership

A required failure is evidence against the exact commit or PR merge ref under test. Do not mark a failing test as infrastructure without specific evidence. Diagnostic artifacts are preserved for failed runs when generated.

Historical feature-head CI remains evidence for the commit it actually tested. It must not be presented as evidence for a later merged state that did not execute that run.

## Completion rule

A tranche may be called green only after:

1. its relevant RED/contract failure was observed when test-first work applies;
2. the minimal implementation passes the focused test;
3. required fast checks pass;
4. required portable build/browser/visual checks pass;
5. platform-specific checks pass where they genuinely apply;
6. documentation reflects current authority and commands;
7. fresh exact-head CI evidence is read before claiming completion.

### TRN-07 stop journey estimates

The transit routing and presentation tests cover direct and two-line trips, a walking-only connection, missing endpoints, line disablement and road removal without waiting for a simulation tick. They also assert that requesting an estimate does not alter the save, active routing diagnostics, or the next five simulation ticks, and that a reloaded city can make the same estimate. The optional player-control smoke is `python3 tests/smoke/trn07_stop_journey_smoke.py` after `npm run build:typescript`; it exercises the actual map Inspector, keyboard submission and prompt route invalidation at two viewport sizes.

### KRN-04 current-save replay and recovery audit

Run the bounded synthetic city audit from the repository root:

```sh
node --experimental-strip-types scripts/audit-simulation-replay.mjs --seed 73 --ticks 2000
```

Two independently initialized mixed neighborhoods use the same ordered commands
and different step batch sizes. They exercise live housing, municipal service,
utilities, and a bus line. The replay lane round-trips through the current JSON
save envelope at selected boundaries. `--scenario` also accepts `service-stress`
(healthcare funding reduction and recovery) and `transit-disruption` (line
disablement, recovery and stop reversal). `--fault-stage` selects `command`,
`system` or the default `invariant`. Every probe observes a treasury credit,
enqueues a command, journals an event and draws from an audit random stream.
The audit requires the clock, full save, command queue, journal and random
streams to return to their pre-tick state, then verifies that the fault latch
rejects another step without mutation. It reloads the rolled-back
save into a clean runtime, retries the failing tick and continues against the
uninterrupted control.

The report includes the seed, command milestones, matched canonical SHA-256
save hashes, tested save version, rollback tick, and final observations. It is
repeatable without wall-clock timings. A mismatch exits nonzero and reports the
first divergent checkpoint and JSON Pointer path. Use `--fault-tick N` to select
another failure boundary; checkpoints also occur every 1,000 ticks and `--ticks`
is bounded to 20,000. All nine scenario/stage combinations, first/final fault
ticks, intermediate interruptions, stop reversal, repeatable reports and CLI
rejection have automated coverage in `tests/kernel-simulation.test.ts`. Three
20,000-tick scenario runs covering all fault stages matched 144 checkpoints in
total; see [the commands, exact hashes and limits](KRN04_REPLAY_MATRIX.md).
This is a synthetic,
same-build regression audit, not a cross-version golden, a general player
command-log importer, or proof of every possible failure. It does not read or
write player saves.

## Route planning (TRN-06)

`tests/traffic-routing.test.ts` checks that cars spread over equal ways before a street is full, that a withdrawn plan leaves nothing behind, that sirens do not queue, that closed streets are avoided, that a car takes another way when its street is demolished and only fails without one, and when signals let a queue through. The tests in `planner.rs`, `signals.rs`, `traffic.rs` and `travel/` of `engine/prism/city/src/` check the same in Rust, and that a loaded city goes on in the same way. `npm run prism:test` compares both on whole towns.

## Crossing priority

The V30 crossing test in `tests/save-v9.test.ts` creates a walking trip and a conflicting car. It checks the inspector, delay, clearance, demolition, migration, invalid records, round trip and deterministic continuation. `tests/isometric-render-order.test.ts` checks that an approaching private car respects priority while a service vehicle remains a conflict.

### Low-gradient transit approaches (MOB-05)

The focused transit-routing suite uses actual physical terrain and asserts the inclusive 8% slope boundary, both travel directions, same-stop versus street transfers, cache isolation, a viable alternate, a missing alternate, unique weighted cohorts, uncharged waiting passengers, and exact save/load continuation. The Chromium stop-journey smoke checks the grade count, keyboard checkbox, restricted preview, scope disclaimer, unchanged city, and existing parcel preview at both window sizes. See [MOB-05](MOB05_ACCESSIBLE_APPROACHES.md).

### CIV-02 district scorecard

`service-core-integration.test.ts` exercises a real routed fire call across generated district boundaries, weighted coverage including an unserved building, a queued call, and unchanged save/reload. It also covers the legacy single-district fallback and the distinction between missing assessment and a measured zero. `service-presentation.test.ts` checks the displayed distinction. Run `CIVIC_FOUNDRY_CHROMIUM=/path/to/chromium python tests/smoke/civ02_service_districts_smoke.py` after the production build for keyboard interaction, district comparison, and non-mutating refresh at desktop and compact widths.

## WLD-02 geological and watershed surveys

Existing world-foundation integration tests verify literal ground volumes, groundwater/bedrock/water/contamination constraints, a 7x7 convergent basin with hand-derived area and reach lengths, diagonal distance, basin partition, reordered channel stability and bounded malformed routes. They also verify current-state refresh after sculpting/rollback, seeded save neutrality/continuation and storm water balance. Presentation coverage exercises the real terrain inspection DTO. The dedicated `tests/smoke/wld02_surveys_smoke.py` checks both viewports, unchanged state on inspection, quantities after paid earthworks and V31 reload. No save fields or TS files are added.

## Municipal operating credit

`npm run prism:test` exercises municipal operating credit through WebAssembly on new, distressed and recovering saved cities. It compares the panel query with the report, checks the reserve boundary and verifies unchanged finances after repeated reads.
