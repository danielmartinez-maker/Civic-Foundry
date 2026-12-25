# Civic Foundry — Canonical Product Specification and Delivery Roadmap

Revision: 2026-12-16. This document is the canonical **product scope, work selection and claim register**. Technical authority remains accepted code, fresh verification, architecture and save contracts. This is a target specification, not a statement that every described feature exists.

## 1. Product contract

Civic Foundry is a deterministic, systems-heavy city, metropolitan and regional simulator. The player governs a living city through infrastructure, regulation, budgets, political institutions and investment. Private households, people, firms and developers respond to incentives and physical constraints rather than spawning because a score crosses a threshold. The game must support both readable sandbox play and consequential long-horizon governance.

Core loop: observe → diagnose → plan → preview → commit typed command → operate → inspect consequences → adapt. Time scales range from vehicle movement to decades of urban change. No universal perfect-city score; scenarios use explicit fiscal, accessibility, housing, environmental and social objectives. Every measurable outcome has a causal trace. The model must distinguish fictional individual state, weighted/aggregate distant populations and presentation-only detail.

### Non-negotiable architecture

- One authoritative owner per fact; typed commands and immutable read models. No renderer-driven outcomes, duplicate authoritative ledgers or accidental compatibility cutovers.
- Deterministic stable ordering, integer cents and conserved integer/weighted physical quantities as appropriate; seeded simulation RNG, never wall-clock inputs. Claim PIN randomness is **repository coordination only**, not simulation RNG.
- Explicit units, cadence, spatial scope, boundary flows, rounding and missing-data rules. Each new state owner participates in transaction checkpoints, invariant checks and save migration. Do not reinterpret existing save versions.
- Keep existing playable systems working until the replacement passes parity and acceptance. Preserve frozen compatibility oracles. Follow AGENTS.md and the architecture; no new dependencies unless explicitly authorized.
- UI and graphics consume authoritative snapshots; expose bottlenecks, cause, magnitude, time and affected entities. Provide clear errors, keyboard access, redundant visual encodings and adjustable motion.
- Native Prism authority transfers require an explicit reviewed decision; native hashes or mirrors alone are not proof of cutover.

## 2. Status and evidence policy

The baseline below is a documentation-derived snapshot, not a fresh execution of tests. Read current main, `engine/prism/`, current PRs and actual source before selecting work. New saves use format 1, which replaced the V numbers on 2026-12-22; raise it only under [the save format rules](SAVE_FORMAT.md#when-the-save-format-may-go-up). 0A/1R/2R and desktop GPU are documented implemented; 3R/4R/7R and six 6R slices await acceptance; 5R/8/9 are incomplete; P1 is derived only. Later phases are targets. Existing historical plans can use obsolete numbering; map by behavior and authority, never by number alone.

Allowed delivery states: AVAILABLE, CLAIMED, IN_PROGRESS, BLOCKED, REVIEW, DONE, SUPERSEDED. AVAILABLE means eligible for inspection, not proof of absence or readiness. DONE requires merged implementation plus evidence; a design or open PR cannot establish DONE. If source already fulfills a slice, reconcile it with tests and evidence rather than reimplementing. Priorities: P0 correctness/dependency/production-critical; P1 core gameplay; P2 breadth; P3 optional long-term. No completion percentages inferred from task counts.

## 3. Mandatory five-digit claim protocol

Every agent must claim one bounded work item in this document **before editing implementation**. A PIN is a public coordination token, not a secret, credential or authorization. Generate a random integer uniformly from 10000 through 99999 using a local OS-backed random source. Example: `python -c "import secrets; print(10000 + secrets.randbelow(90000))"`. Never reuse a PIN already present in this register or in archived claim records; regenerate on collision. Claim is tied to task ID + PIN + agent/branch; PIN alone cannot establish ownership.

1. Fetch latest origin/main and inspect active PRs, existing branches, dependency states, and the claim register. Choose exactly one AVAILABLE task whose dependencies and file scope are viable. Existing unmerged work is not yours by default.
2. Generate the PIN; edit only that task's register row: CLAIMED, PIN, agent identity, UTC timestamp, intended implementation branch, scope/owned files, and evidence link or dash. Publish a **claim-only PR** against main, with title `claim(<ID>): <PIN>`. Do not open a competing claim or touch other rows. Claim-only self-merges are authorized under step 3; use normal repository merge permissions and required checks; never bypass protection, force-push, or silently commit to main.
3. Claimants with GitHub merge permission are expressly authorized to self-merge their own claim-only PRs without a separate human or integrator approval, provided repository-required checks and protections are satisfied. Immediately before merging, refresh main, bring the claim branch up to date without overwriting other rows, confirm the task is AVAILABLE, the PIN is absent from active and historical claims, the diff changes only the intended claim row, and no accepted or competing pending claim/PR overlaps its files or scope. Use the repository merge queue if available; otherwise use the normal PR merge operation with an expected head SHA, never force-push or bypass protections. After merging, fetch main again and verify the exact task/PIN/agent and global PIN uniqueness and scope compatibility. Concurrent conflicts must be resolved before implementation: the first compatible merged claim wins; the later conflicting claimant stops and requests an authorized release/correction, preserving history. A claimant may perform these checks as the claim integrator; separate approval is not required for a valid claim-only self-merge. If merge permission or mandatory checks are unavailable, report BLOCKED; no implementation on an unmerged claim. Standing owner authorization also permits implementation and other in-scope PR merges under the autonomous integration policy below. It does not permit unilateral conflicting save-version allocation.
4. Fetch main again; confirm your exact row and PIN, then create isolated branch `feature/<lowercase-id>-<pin>-<slug>` (or fix/docs/chore as appropriate) from the accepted claim commit. Mark IN_PROGRESS in your implementation branch, include ID/PIN in PR title/body and report. Coordinate overlapping file changes with the integrator; do not widen scope silently. Reserve save-version changes centrally with the integrator; parallel agents must not independently choose the same next save version.
5. Heartbeat via the claim PR/implementation PR at least every 24 hours during active work, updating the row on main through an authorized claim-update PR when necessary. Lease review after 72 hours without a heartbeat: integrator contacts claimant, checks branches/PRs and records explicit release or reassignment. Expiry is not automatic permission to steal a task. BLOCKED records blocker, evidence and next action. Keep the PIN on review/blocked rows.
6. Work test-first, run focused and broad gates, document decisions, add evidence. Mark REVIEW in the implementation PR only after tests actually ran. The claimant or any authorized integrating agent may merge it without separate approval once the autonomous integration gates below pass. Verify the merged implementation on main, then update the row to DONE via a completion-record PR with merge SHA/PR, verification commands/counts, and date; the agent may merge that record PR under the same policy. If work is partial, keep remaining work as separate AVAILABLE IDs and record what landed; do not mark DONE prematurely.
7. Released or superseded claims retain their PIN, task ID, agent, time and reason in the append-only history below. Clear active PIN only after explicit authorized release; never erase history. To subdivide, add stable child IDs and explicit dependencies, not competing duplicate claims. No PIN needed for read-only research; any agent changing a roadmap implementation item must claim it.

### Standing autonomous integration authority

The repository owner grants every implementation and integration agent standing permission to create branches, commit, push, open/update/review PRs and merge their own or another agent's valid, in-scope PRs. This covers claims, implementation, bug fixes, documentation, maintenance, integration and completion records. No additional human, orchestrator or integrator approval is required by repository policy. This does not override a specifically restricted task or the live permissions, mandatory checks and review requirements enforced by GitHub.

Before any implementation or integration merge, refresh main, inspect the complete diff, verify the exact head SHA, confirm the accepted task claim and scope (where applicable), reconcile overlapping changes and save-version reservations, and independently examine verification evidence appropriate to the change. Required CI must be green; mandatory reviews must be satisfied; the PR must be non-draft and free of unresolved conflicts. Review does not imply a separate human sign-off unless GitHub or an explicit owner instruction requires one. Use a normal permitted merge method or the merge queue. Do not bypass protection, dismiss required reviews to evade them, weaken tests, force-push, push directly to main, or modify repository access/settings under this authority. If a required gate cannot be satisfied, document the specific blocker.

After merging, refresh main and verify the intended result, merge SHA and claim status. Record completion only with actual evidence. Then continue with another AVAILABLE work package if execution time and scope permit. A successful merge does not by itself prove correctness or eliminate the need for acceptance evidence. Standing authorization is permission to integrate verified work, not permission to merge every open PR indiscriminately.

### Register schema

Each row is independently editable. Scope is a short description or actual owned file list once claimed. Dates are UTC ISO-8601. Dash = unassigned. Claim rows are not simulation state. Use the repository merge queue where available; otherwise claimants must perform pre-merge and post-merge conflict checks. Markdown alone is not an atomic lock, and simultaneous independent merges can still conflict; stop and reconcile before implementation. A branch or local edit is not a valid claim.

| Task ID | State | PIN | Agent | UTC claim/heartbeat | Branch | Scope | Evidence |
| --- | --- | --- | --- | --- | --- | --- | --- |

| KRN-01 | DONE | 71746 | Codex | 2026-12-18T14:34:39.172Z | feature/krn-01-71746-save-allocation | Complete remaining cross-domain identifier policy and checked save-version allocation. Own scripts/repository-policy.mjs, tests/repository_policy.test.ts, docs/SAVE_VERSION_RESERVATIONS.json, docs/KRN01_ENTITY_COUNTERS.md, docs/ARCHITECTURE.md, docs/SAVE_FORMAT.md, docs/TESTING.md, roadmap and scoped design/plan docs. Extend existing policy gate only; no persisted state, save version, dependencies or new TS files. | Claim [#490](https://github.com/danielmartinez-maker/Civic-Foundry/pull/490); implementation [#492](https://github.com/danielmartinez-maker/Civic-Foundry/pull/492), merged `326150e5bd4a8e571f9823962265f2182e19ae0a` on 2026-12-18. Verified implementation blobs on main and reran focused suite: 43 passed, 0 failed. Final verify:fast: 1487 passed, 0 failed, 5 configured skips. Acceptance/native [50315255169](https://github.com/danielmartinez-maker/Civic-Foundry/actions/runs/50315255169) and Windows package [50315255184](https://github.com/danielmartinez-maker/Civic-Foundry/actions/runs/50315255184) passed on exact head 88dcb1b52dea5579b0a49456d415a42ff8202c05. Remaining KRN-01 policy/allocation scope complete; prior counter work #369/#396 retained. Save V30 unchanged. |
| KRN-02 | CLAIMED | 86548 | ChatGPT-GPT-6 | 2026-12-16T16:45:03.436Z | feature/krn-02-86548-bounded-journal-rng-audit | Bounded deterministic event retention and RNG continuity audit; src/simulation/kernel/DomainEventJournal.ts, src/simulation/kernel/RandomStreamRegistry.ts, tests/kernel-command-event.test.ts, tests/kernel-core-integration.test.ts, docs/KRN02_RNG_JOURNAL.md, docs/MASTER_SPEC_AND_ROADMAP.md; no persisted state, save migration, dependencies or new TS files | - |
| KRN-03 | DONE | 64455 | Zonko | 2026-12-16T17:03:40Z | fix/krn-03-64455-atomic-save-rejection | Current-save adversarial corpus and atomic failed-load continuation through existing hydration; own tests/save-v9-adversarial.test.ts and dedicated fixtures/smoke, no save schema change | [#263](https://github.com/danielmartinez-maker/Civic-Foundry/pull/263), merged `fe8f1ed3c4f56802da323445601b96100b5b9ef7`; 9 focused, 1219 verify:fast passed, 1 native-addon skip; build and dedicated Chromium rejection/recovery passed; exact main CI 49854086729 and Windows 49854087388 passed. This closes the claimed save-load verification slice only. |
| KRN-04 | DONE | 74806 | Codex | 2026-12-18T15:30:44.982Z | feature/krn-04-74806-replay-matrix | Complete remaining replay audit coverage: deterministic scenario matrix, 20000-tick soak evidence, and command/system/invariant fault recovery through existing public APIs. Own scripts/audit-simulation-replay.mjs, tests/kernel-simulation.test.ts, docs/KRN04_REPLAY_MATRIX.md, docs/TESTING.md KRN-04 section, scoped plan/spec docs and this roadmap row. Excludes KRN-02 journal/RNG implementation and PRF-04 reduction/soak harness; no simulation ownership, persisted state, save reservation, dependency, tooling or TS file additions. | Claim [#495](https://github.com/danielmartinez-maker/Civic-Foundry/pull/495); implementation [#496](https://github.com/danielmartinez-maker/Civic-Foundry/pull/496), merged `5b7640bf67fead9311695cd271d95c31e1182d38` on 2026-12-18. All seven blobs verified on main; post-merge boundary/repeated-report tests 2 passed, 0 failed. Focused 28 passed; verify:fast 1501 passed, 0 failed, 5 configured skips. Three 20000-tick scenarios matched 144 checkpoints and both scheduled round trips per scenario; command/system/invariant recovery and fault latches passed. Independent review approved. Acceptance/native [50325646402](https://github.com/danielmartinez-maker/Civic-Foundry/actions/runs/50325646402) and Windows package [50325646300](https://github.com/danielmartinez-maker/Civic-Foundry/actions/runs/50325646300) passed on exact head ca62d8f5493f2f311fb7912c087bf54a951e0690. Evidence: docs/KRN04_REPLAY_MATRIX.md. Save V30 unchanged. |
| WLD-01 | DONE | 52993 | Codex | 2026-12-18T16:51:24Z | feature/wld-01-52993-terrain-sculpting | Complete terrain sculpting on accepted regional maps: bounded raise/lower/level quotes and typed paid commands, infrastructure/parcel safeguards, WorldFoundation-owned atomic terrain/drainage updates preserving shared facades, lightweight rollback, inspector controls and terrain-cache invalidation. Own WorldFoundation/TerrainField/TerrainGrid/LegacyTerrainAdapter/HydrologyModel, UtilitySystem water-intake cache only, SimulationCore/Base/checkpoint, save.ts/saveV9.ts, GameApp terrain-inspector wiring, Inspector terrain branch, GpuWorldRenderer terrain-revision cache only, existing world/save/presentation tests, dedicated non-TS smoke, version manifests and canonical docs. Preserve CIV-04 waste, GFX-03 culling/LOD, UX-05 preferences and all other claimed hunks. Reserve Save V31 through docs/SAVE_VERSION_RESERVATIONS.json for this exact task/PIN/implementation branch; no other save version allocated. No new dependencies/tooling/TS files or native changes. | Claim [#498](https://github.com/danielmartinez-maker/Civic-Foundry/pull/498); reservation #509; implementation [#516](https://github.com/danielmartinez-maker/Civic-Foundry/pull/516), merged e8e9dd2239c9ebccdff2610568c6ba340855315a on2026-12-18. Eleven implementation blobs verified on main; post-merge18 passed0 failed. Local verify:fast1533 passed0 failed5 configured skips using two-CPU process affinity; initial default-concurrency fleet timing failure and passing rerun documented. Build, atlas source validation, portable browser suite, generated120x72 terrain controls and adjacent-domain smokes passed. Independent review finding fixed. Exact head8f6d77d1 acceptance/native50341557855 and Windows package50341557864 all passed. Save V31 allocation landed. Evidence: docs/WLD01_TERRAIN_SCULPTING.md. |
| WLD-02 | REVIEW | 70512 | Codex | 2026-12-18T17:06:23Z | feature/wld-02-70512-geology-watersheds | Complete WorldFoundation geological-material and watershed surveys from existing physical strata, engineering soils and D8 drainage: honest in-place material/dry-cut quantities, groundwater/contamination limits, upstream contributing area, outlet/reach and basin area/channel summaries, actionable terrain inspector, refresh after sculpting and rollback, seeded/storm/save/performance evidence. Own WorldFoundation/Types, HydrologyModel read APIs, Inspector terrain-survey branch, existing world/presentation tests, dedicated non-TS smoke and scoped canonical docs. Preserve CIV-04 waste, UTL-04 water metering, CIV-02 districts and other claimed hunks. Mining/extraction/depletion belongs to RES-03; no invented ore, new persisted state, save reservation, dependencies, tooling, TS files or native changes. | Claim #525 merged1563d962. Focused49 passed0 failed1 opt-in skip; seven new WLD-02 tests observed RED/GREEN. verify:fast1544 passed0 failed5 configured skips with two-CPU process affinity. Build and both WLD-02 viewports passed; WLD-01 two viewports/generated120x72 regression passed. Regional1000 geological/watershed query pairs187.68ms, unchanged save and matching reload. Independent review approved with no actionable findings. No persisted state, save version or reservation changes. Integration pending. |
| WLD-03 | AVAILABLE | - | - | - | - | Local raster resampling with preserved span shipped. Remaining: CRS reprojection, direct GIS formats, and broader coastal erosion. | See completed claim 59209. |
| WLD-04 | DONE | 18228 | ChatGPT-GPT-6 | 2026-12-16T16:47:04.299Z | feature/wld-04-18228-land-suitability | Read-only land-suitability classification and terrain-based feasibility gating; src/world/terrain/SoilModel.ts, src/world/foundation/WorldFoundation.ts, src/simulation/development/DevelopmentFeasibilitySystem.ts, src/simulation/core/SimulationCoreBase.ts, tests/world-terrain.test.ts, tests/world-cost-integration.test.ts, docs/WLD04_LAND_SUITABILITY.md, roadmap; no persisted state/save version | Merged PR #269 on 2026-12-16 UTC, SHA a7bcb24fc822f94705c61f19186556f9e317de16; Node 24 focused tests 14 passed/0 failed; npm run verify:fast 1220 passed/0 failed/1 skipped; GitHub CI acceptance, native Clang/MSVC, Windows x64 package: passed; no new save version |
| URB-01 | AVAILABLE | - | - | - | - | Exact generated geometry reuse and linear canonical outline rotation with single-pass district indexing shipped. Broader localized topology generation and reconciliation optimizations remain available. | See completed claims 85319 and 68780. |
| URB-02 | AVAILABLE | - | - | - | - | Remaining: easements. District parking minimums by use are enforced through the buildable envelope, zoning compliance, development feasibility and adaptive reuse, with provided spaces derived from uncovered site area plus a curb frontage credit; parcel inspector shows required/provided/shortfall. | [#337](https://github.com/danielmartinez-maker/Civic-Foundry/pull/337), merged `ac2aedf751c8da60eb9afec2c1c3cdbcb7c77a29` |
| URB-03 | AVAILABLE | - | - | - | - | subdivision; land readjustment | - |
| URB-04 | AVAILABLE | - | - | - | - | historic preservation; lifecycle feedback into rents/taxes | - |
| URB-05 | AVAILABLE | - | - | - | - | nonresidential relocation | - |
| TRN-01 | DONE | 79583 | Zonko | 2026-12-16T20:33:45.035Z | feature/trn-01-79583-pavement-maintenance | Complete road maintenance vertical slice: deterministic traffic and prevailing model wetness deteriorate pavement, condition drives existing crash-risk factor, paid resurfacing restores connected road segments without rebuilding topology, road inspection and player action, versioned save migration and replay/rollback evidence. Reserve V28 for this scope only when this claim is integrated and after final uniqueness recheck. Own TransportNetworkStore.ts, SimulationCoreBase.ts/SimulationCore.ts/AuthoritativeTransactionCheckpoint.ts, ToolController.ts, GameApp.ts road action only, Inspector.ts road branch only, save.ts/saveV9.ts and declared version manifests, associated transport/save/desktop tests, docs/architecture/save/roadmap. No separate weather system or new dependencies. | Focused transport/save batch 168 passed before added fixtures; final TRN-01 focused 7 passed; verify:fast 1273 passed, 0 failed, 3 configured skips; production build, Chromium click/charge/reload at 1600x1000 and 1024x650. Wear-pass benchmark 2484 links / 4968 metrics: 2.19 ms median, 3.48 ms p95 on cloud CPU. Save V28 migration/corruption, deterministic replay and paid rollback verified. Merged [#316](https://github.com/danielmartinez-maker/Civic-Foundry/pull/316) at `91cc09d174af3f8609b78901eaf0b40c0bdea9e7`; CI 49899983737 and Windows package/smoke 49899983915 passed; V28 accepted. |
| TRN-02 | DONE | 21698 | Zonko-Sol-Roads | 2026-12-18T17:55:22Z | feature/trn-02-21698-directional-turn-restrictions | Directional left-turn restrictions for newly planned private-car trips; existing routes and all other modes unchanged. Road hierarchy and design-speed routing already existed. Save V32 adds stable movement IDs and live validation. Further turn policies are TRN-02-TURNS. | Claim [#542](https://github.com/danielmartinez-maker/Civic-Foundry/pull/542), V32 reservation [#549](https://github.com/danielmartinez-maker/Civic-Foundry/pull/549), implementation [#554](https://github.com/danielmartinez-maker/Civic-Foundry/pull/554) merged and verified at `b8b301df9e7d8a24610d36cf9b94ab4adf53b36c`. Exact runtime verify:fast 1,570 passed, 0 failed, 5 configured skips; three focused post-merge tests passed; production build and turn, loading and terrain Chromium smokes passed at 1600×1000 and 1024×650. Actual dispatch probe confirmed no unrestricted car fallback. Exact-head [CI/native](https://github.com/danielmartinez-maker/Civic-Foundry/actions/runs/50365409409) and [Windows packaged smoke](https://github.com/danielmartinez-maker/Civic-Foundry/actions/runs/50365409391) passed. See [turn restrictions](TRN02_TURN_RESTRICTIONS.md). |
| TRN-02-TURNS | AVAILABLE | - | - | - | - | Remaining turn policy scope: evaluate right-turn or through restrictions and additional vehicle classes, including explicit in-flight enforcement semantics. Reuse Transportation3R ownership and preserve queue and shipment conservation. Private-car left-turn routing already landed in TRN-02. | - |
| TRN-03 | AVAILABLE | - | - | - | - | Remaining: reversible lanes; the ring of a roundabout and the way around it in the 3D view. Roundabouts are playable; see [Roundabouts](TRN03_ROUNDABOUTS.md). | [#723](https://github.com/danielmartinez-maker/Civic-Foundry/pull/723); see completed claims. |
| TRN-04 | AVAILABLE | - | - | - | - | Remaining: dedicated freight lanes. Tolls shipped: toll points on roads, a citywide rate, and mode and route responses of private cars. | See [Road tolls](ARCHITECTURE.md#road-tolls). |
| TRN-05 | DONE | 48579 | Zonko-Sol-Roads | 2026-12-18T16:39:43Z | feature/trn-05-48579-loading-curb-logistics | Loading-only curb operations: new private parking excludes loading bays; old reservations drain normally; firm-endpoint freight waits when bays are full, then uses bounded ordinary receiving fallback. Loading holds reuse existing checkpoint/save records. Save V31 unchanged. This closes the loading-curb slice; broader demand management is TRN-05-TDM. | Claim [#522](https://github.com/danielmartinez-maker/Civic-Foundry/pull/522); implementation [#531](https://github.com/danielmartinez-maker/Civic-Foundry/pull/531), merged and verified on main at `ab231b7dc748c344c6d55467e5f63cfe17c376af`. Twelve freight-vehicle tests and eight combined focused cases passed. Combined verify:fast 1,556 passed, 0 failed, 5 configured skips; production build and loading/WLD-02 Chromium smokes at 1600×1000 and 1024×650 passed. Exact-head [CI/native](https://github.com/danielmartinez-maker/Civic-Foundry/actions/runs/50346740114) and [Windows packaged smoke](https://github.com/danielmartinez-maker/Civic-Foundry/actions/runs/50346740130) passed. Verified merged runtime tree unchanged from tested prospective merge. See [loading curbs](TRN05_LOADING_CURBS.md). |
| TRN-05-TDM | AVAILABLE | - | - | - | - | Remaining TRN-05 traffic demand management: mode and route responses to access/cost controls at peak times; preserve authoritative mobility, finance, and freight accounting. Physical street-wide bay placement, if added, must not duplicate building-frontage parking authority. TRN-05 loading operations already landed. | - |
| TRN-06 | AVAILABLE | - | - | - | - | Directional road closure preview, sparse bounded Rust preview and actual diversion behavior shipped. Remaining: broader incident analytics and network policy. | See completed claims 62565, 65725 and 52846. |
| TRN-07 | AVAILABLE | - | - | - | - | Remaining: step-free journey analysis pending authoritative accessibility data. Read-only parcel-to-parcel frontage estimates delivered in [#373](https://github.com/danielmartinez-maker/Civic-Foundry/pull/373). | [#299](https://github.com/danielmartinez-maker/Civic-Foundry/pull/299), [#341](https://github.com/danielmartinez-maker/Civic-Foundry/pull/341), [#373](https://github.com/danielmartinez-maker/Civic-Foundry/pull/373), merged `efa04b5ffda670b1ddfe85aeff697bf425860582`; verify:fast 1379 passed, 0 failed, 5 skipped; CI acceptance 50101838139, Windows package 50101838205, MSVC and Clang passed; Save V29 unchanged. |
| CIV-01 | DONE | 49110 | Zonko-Sol-Civic-Round2 | 2026-12-18T19:37:09Z | feature/civ-01-49110-household-pupil-enrollment | Drive elementary school eligibility, per-home demand and enrolled seat allocation from actual housed child cohorts through HouseholdRegistry and EducationSystem, with player-visible cohort/seat reconciliation. Preserve stable weighted occupants, funded capacity, legacy oracle and existing save schema; individual graduation progression and skills remain separate. Own bounded cohort read API, live education wiring in core/service demand/enrollment, existing education tests, school-only inspector and scoped docs. | Claim [#559](https://github.com/danielmartinez-maker/Civic-Foundry/pull/559); implementation [#575](https://github.com/danielmartinez-maker/Civic-Foundry/pull/575) merged 02015b3a841e1031287feddeee59668dcc0ac9ef. Combined verify:fast 1,582 passed / 0 failed / 5 skips, 94 focused, production build and Chromium 1600×1000 and 1024×650; hosted CI/native 50385147954 and Windows 50385147714 passed. Main three focused regressions and runtime tree verified. No save schema change. Individual progression remains CIV-01-PROGRESS. |
| CIV-01-PROGRESS | AVAILABLE | - | - | - | - | Remaining individual pupil progression toward graduation. Reuse existing enrollment and person/household owners; do not fabricate pupils or duplicate education/skills. Education-driven skills remain EDU-01/PER-02. | Depends on CIV-01; reconcile both weighted cohort and any future persistent person authority. |
| CIV-02 | AVAILABLE | - | - | - | - | District procurement planning queue and bounded Rust report/view reuse shipped. Remaining: Timed procurement, district editing and policy. | See completed claims 34522 and 94234. |
| CIV-03 | AVAILABLE | - | - | - | - | Remaining: paid aid from outside the city. Local-first fire dispatch with staffed, reachable in-city district mutual aid is playable; fire prevention remains intact. | Prevention [#346](https://github.com/danielmartinez-maker/Civic-Foundry/pull/346); district mutual aid [#547](https://github.com/danielmartinez-maker/Civic-Foundry/pull/547), merged `e86d41b79e877052b817ccebe8c25ff9b87a3740`. |
| CIV-04 | CLAIMED | 80938 | Nyx | 2026-12-17T14:52:34Z | feature/civ-04-80938-recycling-markets | Recycling-markets slice: derived recyclable-stream market assessment (material recovery rates, contamination, market price/revenue and diversion from landfill) from existing waste-collection state, with facility/city inspector surface; own src/simulation/services/WasteCollectionSystem.ts, ServiceDemandSystem.ts waste inputs, Inspector waste/facility branch, tests/service-*.test.ts, docs/ARCHITECTURE.md, roadmap; derived only, no persisted state, save version, dependencies or new TS files unless justified. Ambulance triage/healthcare queue delivered in [#310](https://github.com/danielmartinez-maker/Civic-Foundry/pull/310). | - |
| CIV-05 | AVAILABLE | - | - | - | - | Safe empty and reference-free landfill closure shipped; capping, remediation, hazardous waste, and sites with deposited waste or retained references remain available. | See completed claim 50841. |
| MOB-01 | AVAILABLE | - | - | - | - | Taxi and ride-hailing; trolleybus | - |
| MOB-02 | AVAILABLE | - | - | - | - | trams; metro | - |
| MOB-03 | AVAILABLE | - | - | - | - | commuter rail; intercity rail | - |
| MOB-04 | AVAILABLE | - | - | - | - | Remaining: protected cycling infrastructure and ferries. Live bicycle mode choice and trace routing use legal shared streets; the parcel inspector shows a fastest-time shared-street estimate. | Claim #560; verified implementation #573; see completed claims. |
| MOB-05 | DONE | 30824 | Zonko-Sol-Mobility | 2026-12-18T16:22:14.611Z | feature/mob-05-30824-accessible-approaches | Terrain-based low-gradient road-to-stop approaches in route choice and stop Inspector; bounded slice only. Station interiors and fare integration are tracked by MOB-09 and MOB-10. No new save fields. | Claim [#501](https://github.com/danielmartinez-maker/Civic-Foundry/pull/501); implementation [#512](https://github.com/danielmartinez-maker/Civic-Foundry/pull/512), merged `9463a4585601d278203f3e547489c70c9a53350e` on 2026-12-18. Verified merged runtime/tests identical to exact PR aside from unrelated claim documentation. Post-merge suite: five focused passed, 0 failed. Local exact branch: 98 transit tests, verify:fast 1509 passed, 0 failed, 5 configured skips; production build and mobility/ENV Chromium at 1600×1000 and 1024×650. Exact head 5536eee hosted [CI/native](https://github.com/danielmartinez-maker/Civic-Foundry/actions/runs/50335550449) and [Windows package smoke](https://github.com/danielmartinez-maker/Civic-Foundry/actions/runs/50335550589) passed. Save V30 unchanged; two same-queue itineraries boarded 40 weighted riders at exactly $120 total and restored identically. [Evidence](MOB05_ACCESSIBLE_APPROACHES.md). |
| MOB-06 | AVAILABLE | - | - | - | - | Tick-local Rust fleet scheduling index shipped; previous same-tick transfer and dispatch diagnostics retained. Remaining: player-configurable cross-line holds, synchronized timetable planning, crew scheduling and broader depot policy. | See completed claims 76969 and 34078. |
| MOB-07 | DONE | 83395 | Zonko-Sol-Mobility | 2026-12-18T16:33:25.617Z | feature/mob-07-83395-shared-platform-boarding | Shared per-tick boarding throughput for simultaneous fleet-backed service at each stop. Own transit stop tuning, TransitVehicleSystem boarding and stop inspection, focused transit tests and packet docs. Preserve FIFO, seat and fare accounting, dwell, native and legacy paths; no maintenance changes, queue holding cap, save fields or reservation. | Claim [#518](https://github.com/danielmartinez-maker/Civic-Foundry/pull/518); implementation [#543](https://github.com/danielmartinez-maker/Civic-Foundry/pull/543) merged at `9161ff74550f074532b5a3c4891b6f446a19eef1`. Post-merge regression passed; runtime/test blobs matched exact hosted [CI](https://github.com/danielmartinez-maker/Civic-Foundry/actions/runs/50355047873) and [Windows](https://github.com/danielmartinez-maker/Civic-Foundry/actions/runs/50355047966) green head (only unrelated roadmap doc differed). Local: 99 focused and verify:fast 1558 passed, 0 failed, 5 skips, production Chromium at both viewports. Save V31 unchanged. Existing fleet maintenance remains; finite holding-capacity modeling is still future scope. |
| MOB-08 | AVAILABLE | - | - | - | - | Directional intermodal transfer inspection shipped. Remaining: Station design, terminal capacity and broader interchange policy. | See completed claim 84168. |
| MOB-09 | AVAILABLE | - | - | - | - | Station interior step-free access, lifts and transfer accessibility; builds on MOB-05's ground approaches. | - |
| MOB-10 | AVAILABLE | - | - | - | - | Remaining: integrated fare entitlements and discounts. Transit now reconciles current fares, unposted credits and refunds against actual fiscal transfers. | Claim #584; implementation #593; see completed claims. |
| ECO-01 | AVAILABLE | - | - | - | - | Expand sector and occupation taxonomy; wage bargaining | - |
| ECO-02 | AVAILABLE | - | - | - | - | Remaining: equipment purchases and aging; distinct sector intermediate stocks. Existing installed capacity now affects production and is shown in the Inspector. | [Claim #523](https://github.com/danielmartinez-maker/Civic-Foundry/pull/523); [implementation #540](https://github.com/danielmartinez-maker/Civic-Foundry/pull/540) merged at `00893d89af6f2758d7be4e2c324d51777db3b4b4`. Five post-merge production, Inspector, Prism and frozen V7 checks passed. [Hosted CI/native](https://github.com/danielmartinez-maker/Civic-Foundry/actions/runs/50353510200): 1,560 passes, zero fails, five skips; [Windows packaging and smoke](https://github.com/danielmartinez-maker/Civic-Foundry/actions/runs/50353510089) passed. Exact tested runtime unchanged by intervening MOB-07 claim. Save V31 unchanged. |
| ECO-03 | DONE | 34734 | Zonko-Sol-Economy | 2026-12-18T16:31:22Z | feature/eco-03-34734-inventory-spoilage | Completed: automatic shelf spoilage for unreserved consumer goods and an Economy drawer projection on current stock. Freight, accounts, frozen V7 and the existing save envelope are preserved. | Claim [#504](https://github.com/danielmartinez-maker/Civic-Foundry/pull/504); implementation [#513](https://github.com/danielmartinez-maker/Civic-Foundry/pull/513) merged at [`83794fca6`](https://github.com/danielmartinez-maker/Civic-Foundry/commit/83794fca6bfed1ba56bc6de765835d6711d1b9ad). Published merge ancestry and exact tree were verified; the tested combined tree differed only by the CIV-02 claim row. Post-merge, 21 ECO-03/MOB-05/V7 checks passed. 11 related package tests and Chromium save/reload at 1600 × 1000 and 1024 × 650 passed; hosted [acceptance/native](https://github.com/danielmartinez-maker/Civic-Foundry/actions/runs/50337131897) passed with 1,515 fast tests, 0 failures and 5 configured skips, and [Windows packaging and smoke](https://github.com/danielmartinez-maker/Civic-Foundry/actions/runs/50337131831) passed. Save V30 unchanged. Previous business entry, closure and premises re-letting in [#330](https://github.com/danielmartinez-maker/Civic-Foundry/pull/330) remain intact. |
| ECO-04 | AVAILABLE | - | - | - | - | regional competition; business taxes | - |
| ECO-05 | AVAILABLE | - | - | - | - | Remaining: training. The Economy drawer shows bounded estimated aggregate unemployment duration bands from the authoritative labor clearance; no individual spells are claimed. | Claim [#557](https://github.com/danielmartinez-maker/Civic-Foundry/pull/557); implementation [#568](https://github.com/danielmartinez-maker/Civic-Foundry/pull/568); see completed claims. |
| ECO-06 | AVAILABLE | - | - | - | - | Rust freight supplier shortlist and round-local frontage caching shipped. Remaining: inflation, substitutions and broader commodity price policy. | See completed claims 29568 and 58879. |
| ECO-07 | AVAILABLE | - | - | - | - | Remaining: broader regional supply shocks such as natural disasters, price shifts and supply recovery outside temporary road work. Existing road-work disruptions now limit new inbound awards at affected gateways. | Claim #582; implementation #590; see completed claims. |
| REA-01 | AVAILABLE | - | - | - | - | Remaining: formal residential lease contracts (terms, fixed agreed rent and renewals). Crew pressure now delays actual construction, occupancy and equity release, with a Housing finance calendar in [#329](https://github.com/danielmartinez-maker/Civic-Foundry/pull/329). | - |
| REA-02 | AVAILABLE | - | - | - | - | arrears and eviction with due process; commercial leases | - |
| REA-03 | AVAILABLE | - | - | - | - | Live mortgage equity and loan-to-value inspection shipped. Remaining: Broader credit exposure, delinquency and foreclosure. | See completed claim 95715. |
| REA-04 | AVAILABLE | - | - | - | - | Remaining: property assessment appeals. Real Estate and Finance now shows the current institutional property footprint and title coverage. | Claim [#527](https://github.com/danielmartinez-maker/Civic-Foundry/pull/527); implementation [#544](https://github.com/danielmartinez-maker/Civic-Foundry/pull/544); see completed claims. |
| REA-05 | AVAILABLE | - | - | - | - | Remaining: affordability policy instruments and unit-specific covenants. Housing drawer vacancy classification, budget-screened listings and faster ordered Rust housing reports shipped. | See completed claims 48972 and 76436. |
| REA-06 | AVAILABLE | - | - | - | - | Remaining: changes to developer competition rules and redevelopment/displacement beyond the existing safeguards. The parcel Inspector shows current-cycle bid ranks, tentative winner, actual gate result and live commitment. | Claim #578; implementation #586; see completed claims. |
| HOU-01 | AVAILABLE | - | - | - | - | Formation, partnership, separation; migration | - |
| HOU-02 | AVAILABLE | - | - | - | - | household income and spending linked to ledger; age-specific housing preferences | - |
| HOU-03 | AVAILABLE | - | - | - | - | labor and service demand; monthly histories | - |
| HOU-04 | AVAILABLE | - | - | - | - | childcare; retirement | - |
| HOU-05 | AVAILABLE | - | - | - | - | inheritance; demographic projections | - |
| PER-01 | AVAILABLE | - | - | - | - | P2 persistent person identity and authoritative household membership; P3 employment and commute assignments | - |
| PER-02 | AVAILABLE | - | - | - | - | P4 activity schedules and trip generation; P5 individual health, education and needs | - |
| PER-03 | AVAILABLE | - | - | - | - | social ties; privacy-safe fictional identities | - |
| PER-04 | AVAILABLE | - | - | - | - | scalable lazy presentation | - |
| UTL-01 | AVAILABLE | - | - | - | - | 9.3 stormwater catchments, inlets, detention and outfalls; 9.4 power generation, grid and outages | - |
| UTL-02 | AVAILABLE | - | - | - | - | 9.5 telecom coverage and capacity; explicit pipes and wires | - |
| UTL-03 | AVAILABLE | - | - | - | - | Shared intake allocation audit shipped. Remaining: Broader source policy, drought and utility behavior. | See completed claim 12830. |
| UTL-04 | DONE | 29041 | Zonko-Sol-Utilities | 2026-12-18T15:44:37.251Z | feature/utl-04-29041-potable-property-meter | Actual per-property potable consumption metering through WaterSupplySystem completed pass and property inspector, including demand, primary and alternate delivery, unmet demand, sampling tick and pending state. Own meter-only UtilitySystem, core and Inspector paths, existing utility/presentation tests and docs. Keeps existing storage unchanged; no tariff collection, save fields, or dependencies. | [#526](https://github.com/danielmartinez-maker/Civic-Foundry/pull/526), merged 600a1b8595c2e1ec4a0e5643f59727428707cd66; exact combined tree c9d9bd7f09bf867228d1941539dd33ba5fbfc4d5 verified on main. Combined verify:fast 1542 passed / 0 failed / 5 skips, production build, property metering across V31 reload and Budget cash audit in Chromium at 1600×1000 and 1024×650. Exact PR acceptance/native 50345231918 and Windows 50345231149 succeeded. Existing storage unchanged; tariffs remain UTL-09. |
| UTL-05 | AVAILABLE | - | - | - | - | Remaining: reuse of wastewater, crews with a number and a place, and breakdowns of pipes and lines. Wear, breakdowns, repairs and overhauls of power stations and water plants are playable; see [Breakdowns](UTL05_BREAKDOWNS.md). | [#732](https://github.com/danielmartinez-maker/Civic-Foundry/pull/732); see completed claims. |
| UTL-06 | DONE | 95492 | Zonko-Sol-Utilities | 2026-12-16T20:53:26.774Z | feature/utl-06-95492-water-network-failover | Potable water alternate frontage failover following primary allocation; src/simulation/utilities/UtilitySystem.ts water supply pass/types/invariant only, src/ui/Inspector.ts water facility branch only, tests/core-city-loop.test.ts, focused Python browser smoke, docs/UTL06_WATER_NETWORK_FAILOVER.md and this register. No save changes, wastewater routing changes, or new TypeScript files. Easements and other utility networks remain outside this slice. | Merged [#325](https://github.com/danielmartinez-maker/Civic-Foundry/pull/325) at `f128867ff6c55c29d9f80e8794c282b56b694331`; exact tested head `031e7023746498788c65bf594dd174d4373c3bd2` verified on main. 69 combined focused checks, clean build (8 atlases), Chromium 1600×1000/1024×650 with V28 save/reload; local verify:fast 1279 passed/0 failed/3 skipped before transit refresh; exact refreshed [CI](https://github.com/danielmartinez-maker/Civic-Foundry/actions/runs/49905855610) and [Windows package](https://github.com/danielmartinez-maker/Civic-Foundry/actions/runs/49905855513) passed. No schema change. |
| UTL-07 | AVAILABLE | - | - | - | - | Explicit utility easements and protected rights-of-way; coordinate parcel changes with cadastral/zoning owners | - |
| UTL-08 | DONE | 25620 | Zonko-Sol-Utilities | 2026-12-18T17:36:27.073Z | feature/utl-08-25620-alternate-power-feeders | Use the existing live power allocator to let independently road-fed loads draw genuinely spare generation from a plant with alternate feeder frontage, preserving primary service, capacity conservation, road isolation, and frozen V7 parity. Expose actual backup in the utility inspector. Own power-only UtilitySystem, live core wiring, Inspector facility display, existing tests and scoped docs. No potable change, explicit main isolation, or save allocation. | [#548](https://github.com/danielmartinez-maker/Civic-Foundry/pull/548), merged cc3f7b4cf618c93ae3c38d38cc1ab88dce859ff0. Combined production tree 101b167aacbd69c84867d4a1a3d8eb64af92de15 with CIV-03: verify:fast 1568 passed / 0 failed / 5 skips, production build, and actual Inspector Save V31 reload in Chromium 1600×1000 / 1024×650. Merged tree differs only by independently accepted #549 reservation document; all three focused checks reran on main. Exact implementation CI and Windows passed. Save V31 unchanged; explicit isolation remains UTL-10. |
| UTL-09 | AVAILABLE | - | - | - | - | Remaining: different prices for homes and firms or by district, base fees, discounts, disconnection for unpaid bills, and sewage charges. One citywide price for metered water is playable; see [Water charges](UTL09_WATER_CHARGES.md). | [#726](https://github.com/danielmartinez-maker/Civic-Foundry/pull/726); see completed claims. |
| UTL-10 | DONE | 51478 | Zonko-Sol-Utility-2 | 2026-12-18T20:58:02Z | feature/utl-10-51478-manual-alternate-feeder-isolation | Player isolates or reconnects one generating station’s alternate feeder exports without changing primary generation or roads, through the existing UtilitySystem owner. Inspector control and truthful next-pass measured supply, stable valid plant IDs, topology transitions, retention/recovery, deterministic capacity and transactional rollback. Own scoped utility authority, core/UI binding, save/checkpoint, existing tests and docs; persist only through separately accepted next save reservation. Excludes potable, primary shutdown and new wires. | [#592](https://github.com/danielmartinez-maker/Civic-Foundry/pull/592) merged `f2dfca3c37c1501ddb4932107d12703392a6809c`; claim #579 and V34 allocation #588. Combined 1,591 passed / 0 failed / 5 skips, production build and full portable, UTL-10 and ECO-07 Chromium proofs; exact hosted 50395398056/50395397729, post-merge 5 focused passes. Save V34 landed. |
| UTL-10-PRIMARY | AVAILABLE | - | - | - | - | Remaining explicit primary feeder or utility-main isolation, with separate interruption and reconnection checks. Manual plant-level alternate-export isolation already shipped in UTL-10. | - |
| ENV-01 | DONE | 78465 | Zonko-Sol-World | 2026-12-16T21:26:59.414Z | feature/env-01-78465-seasonal-heat | Deterministic seasonal temperature, modeled heat islands, real cooling load in the existing power allocator, and tile/building inspection. Long-horizon climate forcing remains AVAILABLE in ENV-07. | [#328](https://github.com/danielmartinez-maker/Civic-Foundry/pull/328), merged `196cbc9041f4cf50222223aeae9a7f8be9fdfb51`; exact [CI 49907535243](https://github.com/danielmartinez-maker/Civic-Foundry/actions/runs/49907535243) 1297 passed / 0 failed / 3 configured skips and both native jobs, [Windows 49907535215](https://github.com/danielmartinez-maker/Civic-Foundry/actions/runs/49907535215) package/smoke/upload passed; 108 combined tests and 12 focused tests on main; production build and Chromium 1600×1000/1024×650 with exact V28 continuation. No save schema changes. |
| ENV-02 | AVAILABLE | - | - | - | - | Relative road noise inspection shipped. Remaining: Calibrated noise, exposure effects and environmental policy. | See completed claim 66213. |
| ENV-03 | AVAILABLE | - | - | - | - | groundwater depletion; habitat fragmentation | - |
| ENV-04 | AVAILABLE | - | - | - | - | Remaining: remediation and enforceable corridor protections. Local green connectivity and single-tile reconnection diagnostics shipped. | Claim [#499](https://github.com/danielmartinez-maker/Civic-Foundry/pull/499); implementation [#508](https://github.com/danielmartinez-maker/Civic-Foundry/pull/508) merged at [`00ed77598`](https://github.com/danielmartinez-maker/Civic-Foundry/commit/00ed775980ab908348fa6cdfc864830448324b6a); six non-roadmap blobs and claim state verified on main, focused checks after merge 3 passed/0 failed. 23 world tests, verify:fast 1,504 passed/0 failed/5 configured skips, production build and ENV-01/04/07 Chromium at two viewports passed. Exact head [CI/native](https://github.com/danielmartinez-maker/Civic-Foundry/actions/runs/50331214475) and [Windows package smoke](https://github.com/danielmartinez-maker/Civic-Foundry/actions/runs/50331214331) passed. Save V30 unchanged. [Details](ENV04_GREEN_CORRIDORS.md). |
| ENV-05 | AVAILABLE | - | - | - | - | Remaining: applied climate adaptation and broader environmental impact assessments. Single-tile storm surface assessment is playable. | Claim [#511](https://github.com/danielmartinez-maker/Civic-Foundry/pull/511); implementation [#534](https://github.com/danielmartinez-maker/Civic-Foundry/pull/534), merged `420b868fea612760b147e08381cb992ca82f5db4`. Actual main tree matched the clean prospective tree; 3 post-merge ENV-05/loading curb regressions passed. Combined verify:fast 1557 passed, 0 failed, 5 configured skips, build and Chromium 1600 × 1000 and 1024 × 650 passed. Exact PR [CI/native](https://github.com/danielmartinez-maker/Civic-Foundry/actions/runs/50350898398) and [Windows smoke](https://github.com/danielmartinez-maker/Civic-Foundry/actions/runs/50350898274) passed. Save V31 and storm journal unchanged. [Details](ENV05_STORM_SURFACE_IMPACT.md). |
| ENV-06 | AVAILABLE | - | - | - | - | carbon policies | - |
| ENV-07 | AVAILABLE | - | - | - | - | Remaining: Applied climate forcing, emissions feedback, and future migration if persisted. | Claim [#386](https://github.com/danielmartinez-maker/Civic-Foundry/pull/386); implementation [#392](https://github.com/danielmartinez-maker/Civic-Foundry/pull/392). City drawer compares illustrative warming and cooling load at current land cover; both browser sizes passed without save mutations. Integrated by [#394](https://github.com/danielmartinez-maker/Civic-Foundry/pull/394) at [`9298b2b3e`](https://github.com/danielmartinez-maker/Civic-Foundry/commit/9298b2b3e34d2f04715a2d3ef43af985f47f0f05); verify:fast 1,407 passed, 0 failed, 5 configured skips; [main CI/native](https://github.com/danielmartinez-maker/Civic-Foundry/actions/runs/50131846757) and [Windows package smoke](https://github.com/danielmartinez-maker/Civic-Foundry/actions/runs/50131846812) passed. [Windows package](https://github.com/danielmartinez-maker/Civic-Foundry/actions/runs/50131846812/artifacts/17152568067). Save V29 unchanged. |
| GOV-01 | AVAILABLE | - | - | - | - | Remaining: authoritative segmented funds, appropriations, and operating/capital budget controls. The Budget cash statement now reconciles actual journal classifications and actual paid/unpaid settlement. | Claim #562; implementation #577; see completed claims. |
| GOV-02 | AVAILABLE | - | - | - | - | Remaining: procurement; bonds for a certain project, votes on debt and refinancing. Issue, monthly debt service and early repayment are playable; see [Municipal bonds](GOV02_BONDS.md). | [#718](https://github.com/danielmartinez-maker/Civic-Foundry/pull/718); see completed claims. |
| GOV-03 | AVAILABLE | - | - | - | - | Remaining: regular transfers between governments, grants that the mayor applies for, and broader tax policy. Rate comparison and grants from the region are done. | Claims #595 and #820; implementations #600 and #821; see completed claims. |
| GOV-04 | AVAILABLE | - | - | - | - | Remaining: pension obligations and broader fiscal rules. New transit depots, including rail yards, must protect one settlement of base utility and funded civic costs. Budget shows the current floor. | Claim [#538](https://github.com/danielmartinez-maker/Civic-Foundry/pull/538); implementation [#550](https://github.com/danielmartinez-maker/Civic-Foundry/pull/550); see completed claims. |
| GOV-05 | AVAILABLE | - | - | - | - | Remaining broader municipal audits and long-term credit history. Rust operating credit is available in Prism Budget and the save report. | See completed claims 44669 and 14679. |
| GOV-06 | AVAILABLE | - | - | - | - | budget negotiations; municipal default and recovery | - |
| POL-01 | AVAILABLE | - | - | - | - | Remaining: districts and constituencies that players draw, and memory of earlier times. What residents care about, how satisfied they are and whether they approve is playable for the city, each service district and each home; see [Public opinion](POL01_PUBLIC_OPINION.md). | [#739](https://github.com/danielmartinez-maker/Civic-Foundry/pull/739); see completed claims. |
| POL-02 | AVAILABLE | - | - | - | - | Remaining: other candidates, parties and coalitions. Elections every 24 months with turnout, and a council that limits taxes and bonds after a defeat, are playable; see [Elections](POL02_ELECTIONS.md). | [#746](https://github.com/danielmartinez-maker/Civic-Foundry/pull/746); see completed claims. |
| POL-03 | AVAILABLE | - | - | - | - | Remaining: council votes, and campaigns against the mayor. The mayor can pay for one campaign about one topic before each election; see [Election campaigns](POL03_CAMPAIGNS.md). | [#810](https://github.com/danielmartinez-maker/Civic-Foundry/pull/810); see completed claims. |
| POL-04 | AVAILABLE | - | - | - | - | Remaining: lobbying, petitions of firms, and several petitions at once. Residents of a district ask for what they miss, and remember the answer when they vote; see [Petitions](POL04_PETITIONS.md). | Claim #834; implementation #836; see completed claims. |
| POL-05 | AVAILABLE | - | - | - | - | Remaining: protests, votes that residents start, votes about single buildings or streets, and campaigns for or against a question. The mayor can ask voters to allow higher taxes or new bonds after a lost election; see [Referendums](POL05_REFERENDUMS.md). | Claim #843; implementation #845; see completed claims. |
| POL-06 | AVAILABLE | - | - | - | - | scandals and oversight; legitimacy | - |
| POL-07 | AVAILABLE | - | - | - | - | intergovernmental bargaining; term limits | - |
| POL-08 | AVAILABLE | - | - | - | - | policy reversals | - |
| LAW-01 | AVAILABLE | - | - | - | - | Comprehensive plans; public hearings | - |
| LAW-02 | AVAILABLE | - | - | - | - | appeals; zoning amendments | - |
| LAW-03 | AVAILABLE | - | - | - | - | environmental review; eminent domain with compensation | - |
| LAW-04 | AVAILABLE | - | - | - | - | heritage controls; inspections and enforcement | - |
| LAW-05 | AVAILABLE | - | - | - | - | civil courts; criminal justice, rehabilitation, prisons | - |
| LAW-06 | AVAILABLE | - | - | - | - | procedural deadlines | - |
| BLD-01 | AVAILABLE | - | - | - | - | Construction schedules and dependencies; crews, materials and machinery | - |
| BLD-02 | AVAILABLE | - | - | - | - | staging; temporary closures | - |
| BLD-03 | AVAILABLE | - | - | - | - | utility relocation; bids and contracts | - |
| BLD-04 | AVAILABLE | - | - | - | - | overruns; change orders | - |
| BLD-05 | AVAILABLE | - | - | - | - | inspections; tunneling | - |
| BLD-06 | AVAILABLE | - | - | - | - | bridges; dams | - |
| BLD-07 | AVAILABLE | - | - | - | - | megaproject financing; commissioning and maintenance | - |
| REG-01 | AVAILABLE | - | - | - | - | Multiple municipalities; commuting sheds | - |
| REG-02 | AVAILABLE | - | - | - | - | regional land markets; intercity freight | - |
| REG-03 | AVAILABLE | - | - | - | - | shared utilities; suburbs and rural settlements | - |
| REG-04 | AVAILABLE | - | - | - | - | jurisdictional tax competition; metropolitan authorities | - |
| REG-05 | AVAILABLE | - | - | - | - | regional plans; external shocks | - |
| REG-06 | AVAILABLE | - | - | - | - | aggregate distant simulation | - |
| IDN-01 | AVAILABLE | - | - | - | - | Industrial clusters; knowledge spillovers | - |
| IDN-02 | AVAILABLE | - | - | - | - | neighborhood reputation; architectural districts | - |
| IDN-03 | AVAILABLE | - | - | - | - | cultural identity; tourism branding | - |
| IDN-04 | AVAILABLE | - | - | - | - | path dependence; city specialization | - |
| IDN-05 | AVAILABLE | - | - | - | - | business networks; urban amenities | - |
| SOC-01 | AVAILABLE | - | - | - | - | Income and wealth distribution; poverty | - |
| SOC-02 | AVAILABLE | - | - | - | - | homelessness; segregation | - |
| SOC-03 | AVAILABLE | - | - | - | - | access to jobs and services; disability access | - |
| SOC-04 | AVAILABLE | - | - | - | - | social mobility; household stress | - |
| SOC-05 | AVAILABLE | - | - | - | - | affordable housing programs; inequality measures | - |
| SOC-06 | AVAILABLE | - | - | - | - | social networks; community organizations | - |
| INS-01 | AVAILABLE | - | - | - | - | Independent utility boards; transit authorities | - |
| INS-02 | AVAILABLE | - | - | - | - | school boards; hospitals | - |
| INS-03 | AVAILABLE | - | - | - | - | universities; developers | - |
| INS-04 | AVAILABLE | - | - | - | - | regulators; competing objectives | - |
| INS-05 | AVAILABLE | - | - | - | - | governance mandates; delegated budgets | - |
| INS-06 | AVAILABLE | - | - | - | - | performance contracts; institutional failure and restructuring | - |
| ANA-01 | CLAIMED | 88103 | ChatGPT-GPT-6 | 2026-12-16T16:58:15.646Z | feature/ana-01-88103-hud-trends-provenance | Bounded HUD tick-series and source-trace read model; src/ui/Hud.ts, tests/economy-presentation.test.ts, docs/TESTING.md, docs/MASTER_SPEC_AND_ROADMAP.md; no authoritative state or save change | - |
| ANA-02 | CLAIMED | 19344 | ChatGPT-GPT-6-ANA02 | 2026-12-16T17:37:23Z | feature/ana-02-19344-od-fiscal-analytics | Derived active-road origin-destination matrix of in-flight trips and explicitly conditional municipal cash-flow forecast under existing liquidity rules; src/simulation/traffic/TrafficAnalytics.ts, src/simulation/economy/EconomySystem.ts, src/ui/TransitPanel.ts, tests/traffic-simulation.test.ts, tests/economy-integration.test.ts, tests/presentation-contract.test.ts, README.md, docs/ARCHITECTURE.md, docs/SAVE_FORMAT.md, docs/ANA02_OD_FISCAL.md, roadmap; derived only, no new state or save schema | - |
| ANA-03 | DONE | 25959 | Zonko | 2026-12-16T17:53:12Z | feature/ana-03-25959-project-stress-test | Read-only development project appraisal: existing pro forma provenance, break-even and explicit value/cost downside; src/ui/Inspector.ts, tests/development-policy-presentation.test.ts, dedicated doc; no simulation or save changes | Focused tests 4 passed; verify:fast 1250 passed, 0 failed, 1 native-addon skip; production build and real Chromium selected-project read-only smoke passed; no save version change. Merged [#285](https://github.com/danielmartinez-maker/Civic-Foundry/pull/285) at `5951c2e8ec7f1268fa9f2b01b78bc6e92bbbd28d`; CI 49864848649 and Windows packaged smoke 49864848625 passed. |
| ANA-04 | DONE | 43025 | Zonko | 2026-12-16T18:25:42.930Z | feature/ana-04-43025-housing-comparison | Read-only city housing comparison: pin one session baseline and compare live housed/unplaced residents, cost burden and income-band placement using existing housing snapshots and distribution overlays. Own src/ui/LandHousingPanel.ts, src/ui/LandHousingUiController.ts, tests/land-housing-presentation.test.ts, tests/smoke/phase7_land_housing_smoke.py, dedicated docs and this row. No renderer, simulation or save changes. | Focused 13 passed; verify:fast 1253 passed, 0 failed, 1 native-addon skip; production build and phase-seven Chromium smoke passed at 1680×1050 and 1024×650, including keyboard pin/replace/clear, unchanged save, and reset on load. Session-only snapshot; existing distribution overlays unchanged. Merged [#288](https://github.com/danielmartinez-maker/Civic-Foundry/pull/288) at `09570691a6294361b2649b89b20ac317bac10178`; CI 49875990542 and Windows package/smoke 49875990431 passed. |
| ANA-05 | CLAIMED | 15538 | Nyx | 2026-12-24T04:13:12Z | feature/ana-05-15538-fragile-road-access | Remaining capacity, turn and route constraints: derived fragile-access diagnostics for connected occupied parcels (single live frontage road, local-only frontage, banned left turns at every doorstep junction) in city insight and the Budget road-access panel, with named tests. Own engine/prism/city/src/city/insight.rs, engine/prism/game/src/panels/budget.rs, docs/ARCHITECTURE.md, README.md, roadmap. Derived only: no persisted state, save change, dependencies, or simulation outcome change. | - |
| ANA-06 | AVAILABLE | - | - | - | - | reproducible exports; performance diagnostics | - |
| MOD-01 | AVAILABLE | - | - | - | - | Remaining: the map and scenario editor, terrain and import tools, and more designed maps. The first designed map, Mountain Valley, is playable. | [#702](https://github.com/danielmartinez-maker/Civic-Foundry/pull/702); see completed claims. |
| MOD-02 | AVAILABLE | - | - | - | - | scripted objectives; historical starts | - |
| MOD-03 | AVAILABLE | - | - | - | - | Native Rust deterministic replay audit restored with bounded checkpoint exact-byte verification. Remaining: broader replay tooling and scenario authoring. | See completed claims 38163 and 67259. |
| MOD-04 | AVAILABLE | - | - | - | - | data-driven assets; validated mod manifests | - |
| MOD-05 | AVAILABLE | - | - | - | - | compatibility and dependency resolution; safe scripting | - |
| MOD-06 | AVAILABLE | - | - | - | - | localization | - |
| LIF-01 | AVAILABLE | - | - | - | - | Remaining: museums, theaters, cinemas, restaurants, cafes, nightlife, religious venues, markets, clubs, and other places for leisure. Public libraries with opening hours are done; see [Public libraries](LIF01_LIBRARIES.md). | Claim #840; implementation #842; see completed claims. |
| LIF-02 | AVAILABLE | - | - | - | - | cultural funding; neighborhood traditions | - |
| ARC-01 | AVAILABLE | - | - | - | - | Regional architectural families; eras and material palettes | - |
| ARC-02 | AVAILABLE | - | - | - | - | procedural facade grammar; rooflines and setbacks | - |
| ARC-03 | AVAILABLE | - | - | - | - | adaptive reuse; landmarks | - |
| ARC-04 | AVAILABLE | - | - | - | - | lot-fit variants; building aging | - |
| ARC-05 | AVAILABLE | - | - | - | - | interiors as occupancy abstractions; modular asset kits | - |
| ARC-06 | AVAILABLE | - | - | - | - | asset metadata and licensing | - |
| INT-01 | AVAILABLE | - | - | - | - | Airports, runways, gates, airline schedules, seaports, berths, container yards, customs, intermodal rail, international passengers, tariffs, exchange-rate scenarios, external demand, trade corridors | - |
| RSK-01 | AVAILABLE | - | - | - | - | Remaining: floods, earthquakes, wildfires, industrial incidents, large blackouts, evacuation routes, and damage to homes and firms. Heat waves, droughts and storms are playable; see [Heat waves](RSK01_HEAT_WAVES.md), [Droughts](RSK01_DROUGHTS.md) and [Storms](RSK01_STORMS.md). | [#789](https://github.com/danielmartinez-maker/Civic-Foundry/pull/789); see completed claims. |
| RSK-02 | AVAILABLE | - | - | - | - | Remaining: shelters for other hazards, and emergency budgets. Schools, fire stations and police stations can open as cooling centers in heat waves; see [Cooling centers](RSK02_COOLING_CENTERS.md). | [#766](https://github.com/danielmartinez-maker/Civic-Foundry/pull/766); see completed claims. |
| RSK-03 | AVAILABLE | - | - | - | - | insurance and recovery; resilience standards | - |
| RSK-04 | AVAILABLE | - | - | - | - | reconstruction | - |
| EDU-01 | AVAILABLE | - | - | - | - | Enrollment and attendance; progression | - |
| EDU-02 | AVAILABLE | - | - | - | - | Remaining: universities, tuition fees, students from outside the city, and higher incomes or other homes for graduates. A college that teaches workers a trade or a degree is done; see [The college](EDU02_COLLEGE.md). | Claim #832; implementation #833; see completed claims. |
| EDU-03 | AVAILABLE | - | - | - | - | research funding; patents | - |
| EDU-04 | AVAILABLE | - | - | - | - | commercialization; skilled migration | - |
| EDU-05 | AVAILABLE | - | - | - | - | research hospitals; innovation clusters | - |
| EDU-06 | AVAILABLE | - | - | - | - | educational access | - |
| RES-01 | AVAILABLE | - | - | - | - | Soil fertility; crop rotation | - |
| RES-02 | AVAILABLE | - | - | - | - | livestock; forestry regrowth | - |
| RES-03 | AVAILABLE | - | - | - | - | mines and quarries; extraction depletion | - |
| RES-04 | AVAILABLE | - | - | - | - | water rights; irrigation | - |
| RES-05 | AVAILABLE | - | - | - | - | food processing; rural labor and logistics | - |
| RES-06 | AVAILABLE | - | - | - | - | reclamation | - |
| FIN-01 | AVAILABLE | - | - | - | - | Deposit and lending balance sheets; credit risk | - |
| FIN-02 | AVAILABLE | - | - | - | - | reserves; interest rates | - |
| FIN-03 | AVAILABLE | - | - | - | - | municipal bonds; refinancing | - |
| FIN-04 | AVAILABLE | - | - | - | - | business loans; insurance premiums/claims | - |
| FIN-05 | AVAILABLE | - | - | - | - | bankruptcy priority; financial shocks | - |
| FIN-06 | AVAILABLE | - | - | - | - | systemic exposure | - |
| LOG-01 | AVAILABLE | - | - | - | - | Warehouses; distribution centers | - |
| LOG-02 | AVAILABLE | - | - | - | - | fleet dispatch; shipment consolidation | - |
| LOG-03 | AVAILABLE | - | - | - | - | delivery windows; cold chain | - |
| LOG-04 | AVAILABLE | - | - | - | - | intermodal transfers; last mile | - |
| LOG-05 | AVAILABLE | - | - | - | - | inventory forecasting; disruptions and alternate suppliers | - |
| HLT-01 | AVAILABLE | - | - | - | - | Primary care; specialist referrals | - |
| HLT-02 | AVAILABLE | - | - | - | - | disease incidence; prevention | - |
| HLT-03 | AVAILABLE | - | - | - | - | Remaining: chronic illness, other epidemics, and closing schools or firms. Seasonal flu with vaccinations is playable; see [Flu](HLT03_FLU.md). | [#768](https://github.com/danielmartinez-maker/Civic-Foundry/pull/768); see completed claims. |
| HLT-04 | AVAILABLE | - | - | - | - | pharmaceuticals; staffing credentials | - |
| HLT-05 | AVAILABLE | - | - | - | - | insurance/coverage; mental health | - |
| HLT-06 | AVAILABLE | - | - | - | - | public health surveillance | - |
| TOU-01 | AVAILABLE | - | - | - | - | Remaining: arrivals by train or plane, visitors who go to parks, hotels that use power, water and workers, and a room tax that players set. Hotels, visitors who come by car, their spending and the room tax are done. | Claim #815; implementation #818; see completed claims. |
| TOU-02 | AVAILABLE | - | - | - | - | Remaining: conventions, several clubs or leagues, clubs that leave a city, and fans who are seen on the seats. A stadium with a club, regular matches and a ticket price is done; see [The stadium](TOU02_STADIUM.md). | Claim #826; implementation #829; see completed claims. |
| TOU-03 | AVAILABLE | - | - | - | - | Remaining: a calendar of several events, events in other places than parks, season tickets, refunds, and people seen at the event. Festivals in parks with a date and a ticket price are done; see [Festivals in parks](TOU03_FESTIVALS.md). | Claim #823; implementation #824; see completed claims. |
| TOU-04 | AVAILABLE | - | - | - | - | venue economics; seasonal peaks | - |
| TOU-05 | AVAILABLE | - | - | - | - | destination accessibility; crowd management | - |
| HIS-01 | AVAILABLE | - | - | - | - | Historical start years; technology availability | - |
| HIS-02 | AVAILABLE | - | - | - | - | infrastructure vintages; changing construction methods | - |
| HIS-03 | AVAILABLE | - | - | - | - | vehicle transitions; demographic regimes | - |
| HIS-04 | AVAILABLE | - | - | - | - | energy transitions; archival city history | - |
| PUB-01 | AVAILABLE | - | - | - | - | Remaining: trips to parks, plazas, pedestrian streets, tree canopy, lighting, vendors, waterfronts, accessibility, wear of parks and programs. Pocket parks, playgrounds and sports courts are playable; see [Parks](PUB01_PARKS.md). | [#378](https://github.com/danielmartinez-maker/Civic-Foundry/pull/378), [#714](https://github.com/danielmartinez-maker/Civic-Foundry/pull/714); see completed claims. |
| MED-01 | AVAILABLE | - | - | - | - | Newspapers, local broadcasters, public notices, investigative reporting, issue salience, transparency, competing editorial perspectives, crisis communication | - |
| SUB-01 | AVAILABLE | - | - | - | - | Subsurface layers; utility corridors | - |
| SUB-02 | AVAILABLE | - | - | - | - | metro tunnels; stations | - |
| SUB-03 | AVAILABLE | - | - | - | - | underground parking; geological constraints | - |
| SUB-04 | AVAILABLE | - | - | - | - | excavation spoil; groundwater and flooding | - |
| SUB-05 | AVAILABLE | - | - | - | - | maintenance access | - |
| ENG-01 | AVAILABLE | - | - | - | - | Native projection parity per domain; save bridge | - |
| ENG-02 | AVAILABLE | - | - | - | - | deterministic differential tests; native scheduling | - |
| ENG-03 | AVAILABLE | - | - | - | - | profiling; ownership cutover proposals | - |
| ENG-04 | AVAILABLE | - | - | - | - | fallback and migration; ABI contracts | - |
| ENG-05 | AVAILABLE | - | - | - | - | native packaging | - |
| GFX-01 | IN_PROGRESS | 94460 | Claude-Terrain | 2026-12-24T03:42:00Z | feature/gfx-01-94460-real-3d | Proof of a real-time 3D renderer that the owner approved: new crates engine/prism/view and engine/prism/models with chunks and batches kept on the graphics card through wgpu, a separate page for a speed test in the Windows app, and a report of frame times. Adds the libraries wgpu and glam. Reads the models of engine/prism/art. Does not change the map that players see, the simulation or saves. Owns the two new crates, tests/smoke/rust_view_smoke.py, and edits engine/prism/Cargo.toml, Cargo.lock, engine/prism/bundle, scripts/build.mjs, desktop/main.mjs and docs/adr. Since ART-01 (38931) was released: also owns scripts/build-view.mjs and edits engine/prism/art/src/lib.rs, which lets other crates use the models, engine/prism/game/src/scene where the 3D view needs something public, package.json for its smoke, and their docs. The pictures that players see stay as they are. Second slice: a 3D button in the game that shows the city through engine/prism/view, where the tools, the Inspector, the camera keys and saving work; the flat map stays the default. For it, edits engine/prism/web/Cargo.toml and src/{app,map,city,events,hooks,lib,menu,layers}.rs, src/page.html, web/{styles,workspace}.css, electron-builder.yml, and adds web/src/solid.rs and tests/smoke/rust_solid_smoke.py. No new tool, rule or saved state. | Claim [#701](https://github.com/danielmartinez-maker/Civic-Foundry/pull/701), widened in [#712](https://github.com/danielmartinez-maker/Civic-Foundry/pull/712). On main: the renderer and its own page [#711](https://github.com/danielmartinez-maker/Civic-Foundry/pull/711) (`1c8db744`), building in 3D in the game [#717](https://github.com/danielmartinez-maker/Civic-Foundry/pull/717) (`12c75d82`), map layers in 3D [#721](https://github.com/danielmartinez-maker/Civic-Foundry/pull/721) (`764fcaa4`). All three CI checks passed on each. Speed on real graphics cards is still to be measured. |
| GFX-02 | AVAILABLE | - | - | - | - | Flat WebGL2 order-preserving multi-atlas batching and adaptive GPU selection shipped. Remaining: broader instancing, retained GPU geometry and atlas improvements, hardware-specific FPS/VRAM verification. | Claim #827; implementation #828; see completed claim 53462 and [GFX02_ATLAS_BATCHING.md](GFX02_ATLAS_BATCHING.md). |
| GFX-03 | REVIEW | 53704 | ChatGPT-GPT-6 | 2026-12-16T16:55:43.180Z | feature/gfx-03-53704-precise-culling-lod | Pixel-accurate sprite and terrain culling, deterministic zoom LOD and observable counts; src/rendering/gpu/GpuWorldRenderer.ts, src/rendering/isometric/IsometricCulling.ts, tests/isometric-projection.test.ts, tests/desktop_gpu_runtime.test.ts, docs/ARCHITECTURE.md, docs/MASTER_SPEC_AND_ROADMAP.md; presentation-only, no saves | [PR #271](https://github.com/danielmartinez-maker/Civic-Foundry/pull/271) merged [dbfe72e](https://github.com/danielmartinez-maker/Civic-Foundry/commit/dbfe72ed877da774d97092e5a390f9e9c9f8ca7a) 2026-12-16; refreshed CI acceptance 1231 passed, 1 skipped, MSVC and Clang success; Windows x64 packaging success; quantitative GPU frame-time/VRAM evidence pending |
| GFX-04 | AVAILABLE | - | - | - | - | Remaining: Lighting and shadows, and additional camera transition types. | Claim [#385](https://github.com/danielmartinez-maker/Civic-Foundry/pull/385); implementation [#393](https://github.com/danielmartinez-maker/Civic-Foundry/pull/393). Home and Connections ease with cancellation and reduced-motion snap; instant focus preserved, both viewport sizes and portable acceptance passed. Integrated by [#394](https://github.com/danielmartinez-maker/Civic-Foundry/pull/394) at [`9298b2b3e`](https://github.com/danielmartinez-maker/Civic-Foundry/commit/9298b2b3e34d2f04715a2d3ef43af985f47f0f05); verify:fast 1,407 passed, 0 failed, 5 configured skips; [main CI/native](https://github.com/danielmartinez-maker/Civic-Foundry/actions/runs/50131846757) and [Windows package smoke](https://github.com/danielmartinez-maker/Civic-Foundry/actions/runs/50131846812) passed. [Windows package](https://github.com/danielmartinez-maker/Civic-Foundry/actions/runs/50131846812/artifacts/17152568067). Save V29 unchanged. |
| GFX-05 | AVAILABLE | - | - | - | - | Coastal tint and shallow water sunlight patterns shipped. Remaining work includes simulated depth and broader water rendering. | See completed claims 91164 and 50497. |
| GFX-06 | AVAILABLE | - | - | - | - | configurable depth of field; analytical overlays | - |
| GFX-07 | AVAILABLE | - | - | - | - | GPU picking; interpolation | - |
| GFX-08 | CLAIMED | 82761 | ChatGPT-GPT-6 | 2026-12-16T16:35:14.715869Z | feature/gfx-08-82761-visual-regression | tests/smoke/isometric_visual_smoke.py, tests/smoke/test_visual_regression.py, docs/GFX08_VISUAL_REGRESSION.md, docs/TEST_MATRIX.md, docs/MASTER_SPEC_AND_ROADMAP.md; presentation-only screenshots and visual parity, no save/state/dependencies/TS files | - |
| ART-01 | AVAILABLE | - | - | - | - | Rendered pictures for all buildings, vehicles, people, roads, water, rock and nights have shipped. Remaining: further art, to be agreed with the 3D map of GFX-01, which may replace the rendered pictures. | See completed claim 38931. Earlier bounded runtime art slice integrated in [#359](https://github.com/danielmartinez-maker/Civic-Foundry/pull/359). |
| ART-02 | AVAILABLE | - | - | - | - | Remaining flora and streetscape coverage. Thirty Blender-authored furniture sprites ship in three families. | [#376](https://github.com/danielmartinez-maker/Civic-Foundry/pull/376); verified on main. |
| ART-03 | AVAILABLE | - | - | - | - | Remaining: additional facade variants and terrain families. 18 terrain decals and six modular facades already ship. | Claim [#403](https://github.com/danielmartinez-maker/Civic-Foundry/pull/403); implementation [#407](https://github.com/danielmartinez-maker/Civic-Foundry/pull/407) merged [`f74b9a132`](https://github.com/danielmartinez-maker/Civic-Foundry/commit/f74b9a13282eb2a585e88a97cfa9646d00cf82ce). Six Blender facades across walk-ups, shops and workshops ship in stable slots; 16 focused tests and two WebGL viewports, four orientations, identical saves and retained sprite counts, other seven atlas PNGs unchanged. [Main CI/native](https://github.com/danielmartinez-maker/Civic-Foundry/actions/runs/50155125528): 1,420 fast passes, zero failures, 5 configured skips; [Windows package and launch smoke](https://github.com/danielmartinez-maker/Civic-Foundry/actions/runs/50155125659), [artifact](https://github.com/danielmartinez-maker/Civic-Foundry/actions/runs/50155125659/artifacts/17164251389). Another 14 editable designs remain source-only. No save, simulation or runtime drawing changes. |
| ART-04 | AVAILABLE | - | - | - | - | Private cars yield to scheduled crossings. Remaining work includes fleet yielding and adapting priority to later delays. | Save V30 shipped in #475 at d1a953c940b8efd72eca13bf9b06ce56d17308a8. |
| ART-05 | AVAILABLE | - | - | - | - | asset metadata; licenses | - |
| ART-06 | DONE | 81221 | ChatGPT-GPT-6 | 2026-12-16T16:32:27.110Z | feature/art-06-81221-automated-atlas-validation | Automated procedural atlas SVG geometry, layout, provenance and metadata validation; tools/render_isometric_atlases.py, src/rendering/assets/AssetManifestValidation.ts, src/rendering/assets/AssetRegistry.ts, tests/isometric-assets.test.ts, tests/asset_policy.test.ts, docs/art/ASSET_BIBLE.md, docs/MASTER_SPEC_AND_ROADMAP.md; no save or simulation changes | Merged [PR #255](https://github.com/danielmartinez-maker/Civic-Foundry/pull/255) on 2026-12-16T17:24:43Z; accepted merge `b0c3605b61aff81e56f078c054352f4f092e3b3f`; [final acceptance + native CI 49855337370](https://github.com/danielmartinez-maker/Civic-Foundry/actions/runs/49855337370) and [Windows package 49855337231](https://github.com/danielmartinez-maker/Civic-Foundry/actions/runs/49855337231): 4/4 jobs green after transient external Clang download retry; npm run verify:fast (1,222 pass, 0 fail, 1 skip), npm run assets:check (8/8), production build, browser/visual smokes, native MSVC and Clang, Windows package smoke; no save or simulation change |
| AUD-01 | AVAILABLE | - | - | - | - | Remaining: music, a volume for each kind of sound, text that says what can be heard, sirens and sounds of single buildings. Players can hear traffic, trams, building sites, people and weather on the screen; see [City sounds](AUD01_CITY_SOUNDS.md). | [#813](https://github.com/danielmartinez-maker/Civic-Foundry/pull/813); see completed claims. |
| AUD-02 | AVAILABLE | - | - | - | - | adaptive original music; audio priorities | - |
| AUD-03 | AVAILABLE | - | - | - | - | virtualization; volume groups | - |
| AUD-04 | AVAILABLE | - | - | - | - | subtitles and hearing accessibility | - |
| UX-01 | DONE | 67817 | Codex | 2026-12-18T05:13:31.228Z | feature/ux-01-67817-city-workspace | Map-first UI redesign and GIS layer controls via src/main.ts, src/workspace.css, index.html, scripts/build.mjs, tests/smoke/workspace_smoke.py and docs/MASTER_SPEC_AND_ROADMAP.md. Presentation only, no save changes. | Claim #474. Implementation #477 merged 2026-12-18 UTC at 421bcafe7b10f0c9c53928635a82ca246914d066. Grouped construction tools, collapsible panels and six existing GIS selectors with layer clearing. No new overlay data. verify:fast 1457 passed, 0 failed, 5 skipped. Production build, workspace and phase6 Chromium smokes passed with V30 save/load. |
| UX-02 | AVAILABLE | - | - | - | - | Remaining: undo of policies, taxes, loans and transit lines on their own; what an edit leads to later. Undo and redo of edits on the map and previews of what they do and cost are playable; see [Undo and redo](UX02_UNDO.md) and [Previews of edits](UX02_PREVIEWS.md). | [#798](https://github.com/danielmartinez-maker/Civic-Foundry/pull/798); see completed claims. |
| UX-03 | AVAILABLE | - | - | - | - | Remaining planning tools and keyboard shortcuts beyond rectangular zoning. | Area zoning merged in #411 at 38450648888488116249e9d47fd6aa7a00521a37. |
| UX-04 | DONE | 31771 | Grok | 2026-12-24T23:53:37Z | feature/ux-04-31771-parcel-layers | Search finds Cadastre, Zoning envelope and Redevelopment and shows that layer. It also finds tools, panels, other map layers, problems, places, occupied homes, streets, service districts, transit lines and people. The news keeps problems, what is over, and the last messages after an edit or a save. Kinds of news can be muted. See [Search](UX04_SEARCH.md) and [City news](UX04_CITY_NEWS.md). Nothing is saved. | [#816](https://github.com/danielmartinez-maker/Civic-Foundry/pull/816) merged `e73edf32`; see completed claims. |
| UX-05 | AVAILABLE | - | - | - | - | Remaining: larger texts on the map itself, and a map that screen readers can read. Texts and panels have sizes and a strong contrast, see [Text size and contrast](UX05_READABLE_PANELS.md), and map layers have colors for people with color blindness, see [Clear map colors](UX05_CLEAR_COLORS.md). | Claims #837 and earlier; implementation #839; see completed claims. |
| UX-06 | DONE | 52730 | ChatGPT-GPT-6 | 2026-12-16T17:13:08.024Z | feature/ux-06-52730-accessible-motion-tooltips | src/app/GameApp.ts; src/styles.css; tests/desktop_gpu_runtime.test.ts; tests/smoke/phase6_smoke.py; docs/TESTING.md; presentation-only, no save version | Integrated PR #249 on 2026-12-16 at merge 721d99caa91c4b648145b1cc346f9eb3a1b2e810; final implementation 9e6f27f5b6891896093896d9f68f4513eb4babaa; npm run verify:fast passed (1217 pass, 0 fail, 1 skip); https://github.com/danielmartinez-maker/Civic-Foundry/actions/runs/49856230398 acceptance, asset, build, browser and native success; https://github.com/danielmartinez-maker/Civic-Foundry/actions/runs/49856230577 Windows package success; post-merge main CI to be confirmed by integrator |
| UX-07 | AVAILABLE | - | - | - | - | Remaining guidance for other systems and workspace localization. Launch, first neighborhood, bus route, draft tax guides and an evidence-based Economy advisor shipped. | See claim history for #606, #609 and #617; docs/UX07_ECONOMY_ADVISOR.md. |
| GAM-01 | IN_PROGRESS | 76075 | Claude | 2026-12-25T13:15:25Z | feature/gam-01-76075-save-files | Saves as files. Players can download the running city or a save slot as a file, and open such a file later, in this browser or on another computer. The file is the usual save, in all formats that the game loads. A file that is not a save, is damaged or is too large changes nothing, and the game says why. Opening one does not overwrite any slot, and asks first if unsaved work would be lost. The save format is unchanged. Out of scope: campaign, scenarios, challenges, mayoral terms, onboarding, saves in the cloud, and changing the level of difficulty later. Playable before: goals, save slots with an autosave, and levels of difficulty; see [Goals](GAM01_GOALS.md), [Save slots](GAM01_SAVE_SLOTS.md) and [Difficulty and sandbox](GAM01_DIFFICULTY.md). | Claim [#846](https://github.com/danielmartinez-maker/Civic-Foundry/pull/846); see completed claims |
| PRF-01 | DONE | 56873 | ChatGPT-GPT-6 | 2026-12-16T16:59:13.690Z | feature/prf-01-56873-benchmark-fixtures | CPU seeded scenario benchmark, camera replay GPU/frame diagnostics; scripts/benchmark-simulation.mjs, tests/kernel-simulation.test.ts, tests/perf/camera_replay.py, tests/perf/README.md, docs/PERFORMANCE_BENCHMARKS.md, roadmap; no save/state changes | [PR #251](https://github.com/danielmartinez-maker/Civic-Foundry/pull/251), merged `82c984ffdcdfb45f8ba18e1dc60d30589ef9ab3a` on 2026-12-16T17:42:20Z; `npm run verify:fast` (1,218 passed, 0 failed, 1 skipped), focused kernel test 12 passed; [CI](https://github.com/danielmartinez-maker/Civic-Foundry/actions/runs/49861282520) acceptance/native-msvc/native-clang-sanitized passed and [Windows package](https://github.com/danielmartinez-maker/Civic-Foundry/actions/runs/49861282604) passed on verified implementation head `48ceb625e571`; GPU hardware camera replay not run
| PRF-02 | DONE | 81873 | ChatGPT-GPT-6 | 2026-12-16T16:41:42.531Z | feature/prf-02-81873-memory-spatial-budgets | Read-only reproducible memory/save-size and spatial index workload budgets; scripts/perf/memory-save-budgets.mjs, tests/perf-budget.test.mjs, docs/PERFORMANCE_BUDGETS.md, docs/MASTER_SPEC_AND_ROADMAP.md; no state/save changes or TS files | [PR #264](https://github.com/danielmartinez-maker/Civic-Foundry/pull/264), merged `43f1877afaa3c010a8f2fb2721ee91c420a7b7a5` on 2026-12-16T17:00:26Z; `npm run verify:fast` (1215 passed, 0 failed, 1 skipped); focused PRF-02 tests (3 passed, 0 failed); CI acceptance, native-msvc, native-clang-sanitized, package all passed |
| PRF-03 | AVAILABLE | - | - | - | - | incremental recompute; parallel read-only jobs | - |
| PRF-04 | CLAIMED | 89587 | ChatGPT-GPT-6 | 2026-12-16T16:30:57.189Z | feature/prf-04-89587-deterministic-soak | Deterministic reduction invariants and long-horizon replay/soak harness; scripts/repository/deterministic-soak.mjs, tests/kernel-random-invariant-snapshot.test.ts, docs/PRF04_SOAK.md, roadmap; no save or simulation ownership changes | - |
| PRF-05 | AVAILABLE | - | - | - | - | Explicit recovery of another stored browser copy after failed Load shipped. Remaining: broader crash recovery and regression dashboards. | See completed claim 96459. |
| PRF-06 | DONE | 36786 | ChatGPT-GPT-6 | 2026-12-16T16:39:53.110Z | feature/prf-06-36786-hardware-tiers | Desktop-only minimum hardware/profile advisory; desktop/hardware-tiers.mjs, desktop/main.mjs, tests/build_script.test.ts, docs/PRF06_HARDWARE_TIERS.md, docs/TEST_MATRIX.md, docs/MASTER_SPEC_AND_ROADMAP.md; no gameplay/save authority or dependencies | Completed 2026-12-16T17:39:59Z; merge fd531d2aff74a7754ec84f03580c147aed56695f; [PR #268](https://github.com/danielmartinez-maker/Civic-Foundry/pull/268); focused 9 passed / 0 failed; npm run verify:fast 1227 passed / 1 skipped; CI acceptance, native MSVC, Clang sanitizer, Windows package all passed |
| REL-01 | AVAILABLE | - | - | - | - | Installer/update channel; signing | - |
| REL-02 | AVAILABLE | - | - | - | - | crash reporting opt-in; offline mode | - |
| REL-03 | AVAILABLE | - | - | - | - | save backups; localization | - |
| REL-04 | AVAILABLE | - | - | - | - | accessibility review; release notes | - |
| REL-05 | AVAILABLE | - | - | - | - | platform compatibility; Steam readiness | - |
| REL-06 | AVAILABLE | - | - | - | - | support tooling | - |
| MUL-01 | AVAILABLE | - | - | - | - | Optional cooperative regional governance; command synchronization | - |
| MUL-02 | AVAILABLE | - | - | - | - | permissions; conflict arbitration | - |
| MUL-03 | AVAILABLE | - | - | - | - | asynchronous turns; multiplayer saves | - |
| MUL-04 | AVAILABLE | - | - | - | - | desync diagnosis; reconnect | - |
| MUL-05 | AVAILABLE | - | - | - | - | abuse prevention | - |
| BUG-01 | DONE | 36767 | Zonko-Sol-Integrity | 2026-12-17T21:35:58Z | fix/bug-01-36767-integrity | Freight gateway and firm history integrity, active order query, deterministic traffic accumulation, bounded treasury restore, and flood event ordering. Own EconomyScheduler/FreightDemandSystem, saveV6, TrafficSystem accumulation, treasury/checkpoint, and SimulationCoreBase flood entrypoint; no format change. | Claim [#454](https://github.com/danielmartinez-maker/Civic-Foundry/pull/454); fixes [#462](https://github.com/danielmartinez-maker/Civic-Foundry/pull/462) merged at [`3a05cde2a`](https://github.com/danielmartinez-maker/Civic-Foundry/commit/3a05cde2a187cc5749b0d46c732139d1c7e9c9a1); verified closed issues [#422](https://github.com/danielmartinez-maker/Civic-Foundry/issues/422), [#424](https://github.com/danielmartinez-maker/Civic-Foundry/issues/424), [#432](https://github.com/danielmartinez-maker/Civic-Foundry/issues/432), [#433](https://github.com/danielmartinez-maker/Civic-Foundry/issues/433), [#438](https://github.com/danielmartinez-maker/Civic-Foundry/issues/438), [#439](https://github.com/danielmartinez-maker/Civic-Foundry/issues/439). Final combined main [`8b1cb2f11`](https://github.com/danielmartinez-maker/Civic-Foundry/commit/8b1cb2f115bd5f62b6d20015a0c92f918e4202d6): [CI/native](https://github.com/danielmartinez-maker/Civic-Foundry/actions/runs/50173344699), 1,456 fast passed, 0 failed, 5 configured skips; [Windows packaged launch](https://github.com/danielmartinez-maker/Civic-Foundry/actions/runs/50173344884), [artifact](https://github.com/danielmartinez-maker/Civic-Foundry/actions/runs/50173344884/artifacts/17171509862). |
| BUG-02 | DONE | 20509 | Zonko-Sol-Services | 2026-12-17T21:36:17Z | fix/bug-02-20509-services | 5k service cadence and path-cache generations, emergency same-node and expiry, active-service queries and measured water. Own LegacySimulationCoreBase service/water passes, SimulationCoreBase water hook, PathfindingSystem cache, emergency/service owners; avoid CIV-04 recycling and waste-demand work. | Claim [#455](https://github.com/danielmartinez-maker/Civic-Foundry/pull/455); fixes [#465](https://github.com/danielmartinez-maker/Civic-Foundry/pull/465) merged at [`eae1c3fb4`](https://github.com/danielmartinez-maker/Civic-Foundry/commit/eae1c3fb43601868c87e805b0df2047e39626f2f); verified closed issues [#417](https://github.com/danielmartinez-maker/Civic-Foundry/issues/417), [#425](https://github.com/danielmartinez-maker/Civic-Foundry/issues/425), [#427](https://github.com/danielmartinez-maker/Civic-Foundry/issues/427), [#428](https://github.com/danielmartinez-maker/Civic-Foundry/issues/428), [#434](https://github.com/danielmartinez-maker/Civic-Foundry/issues/434), [#441](https://github.com/danielmartinez-maker/Civic-Foundry/issues/441). Final combined main [`8b1cb2f11`](https://github.com/danielmartinez-maker/Civic-Foundry/commit/8b1cb2f115bd5f62b6d20015a0c92f918e4202d6): [CI/native](https://github.com/danielmartinez-maker/Civic-Foundry/actions/runs/50173344699), 1,456 fast passed, 0 failed, 5 configured skips; [Windows packaged launch](https://github.com/danielmartinez-maker/Civic-Foundry/actions/runs/50173344884), [artifact](https://github.com/danielmartinez-maker/Civic-Foundry/actions/runs/50173344884/artifacts/17171509862). |
| BUG-03 | DONE | 25435 | Zonko-Sol-Transit | 2026-12-17T21:36:36Z | fix/bug-03-25435-transit | Transit help, BRT edge-cost parity, active trip eligibility, transit-input validation and compatible stops. Own GameApp transit-only sections, TransitPanel input controls only (preserve ANA-02 derived views), transit and mobility owners. | Claim [#456](https://github.com/danielmartinez-maker/Civic-Foundry/pull/456); fixes [#460](https://github.com/danielmartinez-maker/Civic-Foundry/pull/460) merged at [`60cc1164d`](https://github.com/danielmartinez-maker/Civic-Foundry/commit/60cc1164dd1bf2472248658f91105f8c32bb969b); verified closed issues [#419](https://github.com/danielmartinez-maker/Civic-Foundry/issues/419), [#429](https://github.com/danielmartinez-maker/Civic-Foundry/issues/429), [#430](https://github.com/danielmartinez-maker/Civic-Foundry/issues/430), [#437](https://github.com/danielmartinez-maker/Civic-Foundry/issues/437), [#446](https://github.com/danielmartinez-maker/Civic-Foundry/issues/446), [#451](https://github.com/danielmartinez-maker/Civic-Foundry/issues/451). Final combined main [`8b1cb2f11`](https://github.com/danielmartinez-maker/Civic-Foundry/commit/8b1cb2f115bd5f62b6d20015a0c92f918e4202d6): [CI/native](https://github.com/danielmartinez-maker/Civic-Foundry/actions/runs/50173344699), 1,456 fast passed, 0 failed, 5 configured skips; [Windows packaged launch](https://github.com/danielmartinez-maker/Civic-Foundry/actions/runs/50173344884), [artifact](https://github.com/danielmartinez-maker/Civic-Foundry/actions/runs/50173344884/artifacts/17171509862). |
| BUG-04 | DONE | 63294 | Zonko-Sol-Interface | 2026-12-17T21:36:55Z | fix/bug-04-63294-interface | Notice priority, compact tool strip, budget validation, keyboard zoning, cancelable road gestures, inspector composition. Own GameApp UI/input/notice hunks only, UrbanFabric controller and compact CSS; coordinate the existing UI claims and packet 3/6 sections. | Claim [#457](https://github.com/danielmartinez-maker/Civic-Foundry/pull/457); fixes [#463](https://github.com/danielmartinez-maker/Civic-Foundry/pull/463) merged at [`4b08af5dc`](https://github.com/danielmartinez-maker/Civic-Foundry/commit/4b08af5dc7635fc542f38950995246da92eb6188); verified closed issues [#418](https://github.com/danielmartinez-maker/Civic-Foundry/issues/418), [#420](https://github.com/danielmartinez-maker/Civic-Foundry/issues/420), [#445](https://github.com/danielmartinez-maker/Civic-Foundry/issues/445), [#447](https://github.com/danielmartinez-maker/Civic-Foundry/issues/447), [#449](https://github.com/danielmartinez-maker/Civic-Foundry/issues/449), [#450](https://github.com/danielmartinez-maker/Civic-Foundry/issues/450). Final combined main [`8b1cb2f11`](https://github.com/danielmartinez-maker/Civic-Foundry/commit/8b1cb2f115bd5f62b6d20015a0c92f918e4202d6): [CI/native](https://github.com/danielmartinez-maker/Civic-Foundry/actions/runs/50173344699), 1,456 fast passed, 0 failed, 5 configured skips; [Windows packaged launch](https://github.com/danielmartinez-maker/Civic-Foundry/actions/runs/50173344884), [artifact](https://github.com/danielmartinez-maker/Civic-Foundry/actions/runs/50173344884/artifacts/17171509862). |
| BUG-05 | DONE | 91242 | Zonko-Sol-WorldRender | 2026-12-17T21:37:13Z | fix/bug-05-91242-world-rendering | Zoning topology holes, GPU semantic overlays, flattening metadata, collinear correctness, cached housing overlay and parcel projection. Own cadastre/generation predicates, GPU overlay/projection hunks only, LandHousing UI; no GFX-03 culling/LOD or pending PRF-03 optimization scope. | Claim [#458](https://github.com/danielmartinez-maker/Civic-Foundry/pull/458); fixes [#464](https://github.com/danielmartinez-maker/Civic-Foundry/pull/464) merged at [`8b1cb2f11`](https://github.com/danielmartinez-maker/Civic-Foundry/commit/8b1cb2f115bd5f62b6d20015a0c92f918e4202d6); verified closed issues [#423](https://github.com/danielmartinez-maker/Civic-Foundry/issues/423), [#431](https://github.com/danielmartinez-maker/Civic-Foundry/issues/431), [#435](https://github.com/danielmartinez-maker/Civic-Foundry/issues/435), [#436](https://github.com/danielmartinez-maker/Civic-Foundry/issues/436), [#440](https://github.com/danielmartinez-maker/Civic-Foundry/issues/440), [#442](https://github.com/danielmartinez-maker/Civic-Foundry/issues/442). Final combined main [`8b1cb2f11`](https://github.com/danielmartinez-maker/Civic-Foundry/commit/8b1cb2f115bd5f62b6d20015a0c92f918e4202d6): [CI/native](https://github.com/danielmartinez-maker/Civic-Foundry/actions/runs/50173344699), 1,456 fast passed, 0 failed, 5 configured skips; [Windows packaged launch](https://github.com/danielmartinez-maker/Civic-Foundry/actions/runs/50173344884), [artifact](https://github.com/danielmartinez-maker/Civic-Foundry/actions/runs/50173344884/artifacts/17171509862). |
| BUG-06 | DONE | 52650 | Zonko-Sol-Platform | 2026-12-17T21:37:31Z | fix/bug-06-52650-platform | Offscreen smoke fixtures, safe in-app resume, normal Electron startup recovery, atomic build promotion, domain-hash contract, shadow-runner faults. Own GameApp frame/fault/speed scheduling only, desktop/build/schema/native shadow and focused tests; no native authority transfer. | Claim [#459](https://github.com/danielmartinez-maker/Civic-Foundry/pull/459); fixes [#461](https://github.com/danielmartinez-maker/Civic-Foundry/pull/461) merged at [`849e52e01`](https://github.com/danielmartinez-maker/Civic-Foundry/commit/849e52e014316675cda38c015b968a0cf8dca4b7); verified closed issues [#421](https://github.com/danielmartinez-maker/Civic-Foundry/issues/421), [#426](https://github.com/danielmartinez-maker/Civic-Foundry/issues/426), [#443](https://github.com/danielmartinez-maker/Civic-Foundry/issues/443), [#444](https://github.com/danielmartinez-maker/Civic-Foundry/issues/444), [#448](https://github.com/danielmartinez-maker/Civic-Foundry/issues/448), [#452](https://github.com/danielmartinez-maker/Civic-Foundry/issues/452). Final combined main [`8b1cb2f11`](https://github.com/danielmartinez-maker/Civic-Foundry/commit/8b1cb2f115bd5f62b6d20015a0c92f918e4202d6): [CI/native](https://github.com/danielmartinez-maker/Civic-Foundry/actions/runs/50173344699), 1,456 fast passed, 0 failed, 5 configured skips; [Windows packaged launch](https://github.com/danielmartinez-maker/Civic-Foundry/actions/runs/50173344884), [artifact](https://github.com/danielmartinez-maker/Civic-Foundry/actions/runs/50173344884/artifacts/17171509862). |
| BUG-07 | DONE | 97401 | Codex | 2026-12-18T05:47:23.972810+00:00 | fix/bug-07-97401-audit-regressions | Issues #479-#487. Own GameApp input/transit hunks, main workspace filters, Inspector signal drafts, LandHousing policy controls, LegacySimulationCoreBase placement guards, existing regression tests and phase3/4/5 smokes; docs/TESTING.md and claim register. No persisted state changes or save reservation. | Claim #489. Fixes #491 merged 2026-12-18 at 94195161e8178254486af76ff9f93fc5dc25c5a6. Verified the merged tree matches the tested implementation. Issues #479-#487 have failing-before/passing-after regression coverage. verify:fast 1474 passed, 0 failed, 5 skipped; build and assets:check passed; 27 of 28 browser scripts passed. GFX04 camera timing smoke also fails against unchanged main and remains a verification limitation. No save change. |

## 4. Detailed work packages

Each item is an independently claimable investigation/implementation slice. Split further if more than one authoritative owner or incompatible migration is needed. Scope and exact implementation plan must be verified on current main; the target is not permission to violate existing rules.

### BUG: Six packets from the December 17 audit (P0/P1)

BUG-01 through BUG-06 each reserve a specific six-issue corrective scope in the register. Issue URLs provide exact reproduction and expected behavior. Each packet ships as one PR with six real fixes, tests and evidence, not as six partial patches. Keep active work from other claims intact; same-file changes have disjoint ownership within each scope. Coordinate cross-packet overlap and any required format reservation before editing affected lines. The audit is not a request to transfer subsystem authority or refactor unrelated systems.

### KRN — Kernel and persistence (P0; 0A)

Baseline: Deterministic scheduling, typed commands, conservation, transactions, replay, migrations. Verify against current code and live PRs before implementation.

Target behavior: Stable entity identifiers; save version allocation; RNG persistence audit; bounded event journal; cross-domain atomicity; adversarial save corpus; long-horizon replay; fault recovery.

Domain acceptance: Same seed and command log produce identical canonical hashes; malformed saves fail atomically; every persisted field has a migration and owner.

#### KRN-01 — Stable entity identifiers / save version allocation

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for Stable entity identifiers and save version allocation. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Same seed and command log produce identical canonical hashes; malformed saves fail atomically; every persisted field has a migration and owner.

#### KRN-02 — RNG persistence audit / bounded event journal

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for RNG persistence audit and bounded event journal. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Same seed and command log produce identical canonical hashes; malformed saves fail atomically; every persisted field has a migration and owner.

#### KRN-03 — cross-domain atomicity / adversarial save corpus

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for cross-domain atomicity and adversarial save corpus. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Same seed and command log produce identical canonical hashes; malformed saves fail atomically; every persisted field has a migration and owner.

#### KRN-04 — long-horizon replay / fault recovery

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for long-horizon replay and fault recovery. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Same seed and command log produce identical canonical hashes; malformed saves fail atomically; every persisted field has a migration and owner.


### WLD — Geography and world foundation (P1; 1R)

Baseline: Terrain, hydrology, geography, engineering soils. Verify against current code and live PRs before implementation.

Target behavior: Large regional maps; terrain sculpting; geological resources; realistic watersheds; coastal erosion; geographic import; land suitability; terrain construction costs.

Domain acceptance: Terrain edits preserve parcel and infrastructure integrity; drainage conserves water; generated maps reproducible.

#### WLD-01 — Large regional maps / terrain sculpting

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for Large regional maps and terrain sculpting. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Terrain edits preserve parcel and infrastructure integrity; drainage conserves water; generated maps reproducible.

#### WLD-02 — geological resources / realistic watersheds

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for geological resources and realistic watersheds. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Terrain edits preserve parcel and infrastructure integrity; drainage conserves water; generated maps reproducible.

#### WLD-03 — coastal erosion / geographic import

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for coastal erosion and geographic import. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Terrain edits preserve parcel and infrastructure integrity; drainage conserves water; generated maps reproducible.

#### WLD-04 — land suitability / terrain construction costs

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for land suitability and terrain construction costs. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Terrain edits preserve parcel and infrastructure integrity; drainage conserves water; generated maps reproducible.


### URB — Cadastre, zoning and urban fabric (P0; 2R)

Baseline: Canonical parcels, building envelopes, mixed use, lifecycle. Verify against current code and live PRs before implementation.

Target behavior: Local topology reconciliation; automatic site assembly; setback/FAR/height/parking controls; easements; subdivision; land readjustment; historic preservation; lifecycle feedback into rents/taxes; nonresidential relocation.

Domain acceptance: Parcel polygons never overlap illegally; rights and ownership survive mutations; feasibility responds to regulation and cost.

#### URB-01 — Local topology reconciliation / automatic site assembly

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for Local topology reconciliation and automatic site assembly. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Parcel polygons never overlap illegally; rights and ownership survive mutations; feasibility responds to regulation and cost.

#### URB-02 — setback/FAR/height/parking controls / easements

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for setback/FAR/height/parking controls and easements. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Parcel polygons never overlap illegally; rights and ownership survive mutations; feasibility responds to regulation and cost.

#### URB-03 — subdivision / land readjustment

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for subdivision and land readjustment. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Parcel polygons never overlap illegally; rights and ownership survive mutations; feasibility responds to regulation and cost.

#### URB-04 — historic preservation / lifecycle feedback into rents/taxes

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for historic preservation and lifecycle feedback into rents/taxes. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Parcel polygons never overlap illegally; rights and ownership survive mutations; feasibility responds to regulation and cost.

#### URB-05 — nonresidential relocation

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for nonresidential relocation. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Parcel polygons never overlap illegally; rights and ownership survive mutations; feasibility responds to regulation and cost.


### TRN — Roads and transportation (P0; 3R)

Baseline: Lane networks, routing, signals, parking, crashes. Verify against current code and live PRs before implementation.

Target behavior: Road wear and resurfacing; actual weather coupling; road hierarchy and design speeds; turn restrictions; reversible lanes; roundabouts; dedicated freight lanes; tolls; curb logistics; traffic demand management; construction closures; road safety; accessibility.

Domain acceptance: Travel and vehicle weights conserved; congestion reacts to bottlenecks and interventions; closures replan without orphaned trips.

#### TRN-01 — Road wear and resurfacing / actual weather coupling

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for Road wear and resurfacing and actual weather coupling. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Travel and vehicle weights conserved; congestion reacts to bottlenecks and interventions; closures replan without orphaned trips.

#### TRN-02 — road hierarchy and design speeds / turn restrictions

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for road hierarchy and design speeds and turn restrictions. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Travel and vehicle weights conserved; congestion reacts to bottlenecks and interventions; closures replan without orphaned trips.

#### TRN-03 — reversible lanes / roundabouts

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for reversible lanes and roundabouts. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Travel and vehicle weights conserved; congestion reacts to bottlenecks and interventions; closures replan without orphaned trips.

#### TRN-04 — dedicated freight lanes / tolls

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for dedicated freight lanes and tolls. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Travel and vehicle weights conserved; congestion reacts to bottlenecks and interventions; closures replan without orphaned trips.

#### TRN-05 — curb logistics / traffic demand management

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for curb logistics and traffic demand management. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Travel and vehicle weights conserved; congestion reacts to bottlenecks and interventions; closures replan without orphaned trips.

#### TRN-06 — construction closures / road safety

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for construction closures and road safety. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Travel and vehicle weights conserved; congestion reacts to bottlenecks and interventions; closures replan without orphaned trips.

#### TRN-07 — accessibility

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for accessibility. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Travel and vehicle weights conserved; congestion reacts to bottlenecks and interventions; closures replan without orphaned trips.


### CIV — Civic institutions and waste (P0; 4R)

Baseline: Staffing, hospitals, schools, emergency dispatch, waste logistics. Verify against current code and live PRs before implementation.

Target behavior: Civic workers integrated into employment; school enrollment and graduation; service districts; procurement and asset replacement; fire prevention; mutual aid; ambulance triage; recycling markets; hazardous waste; landfill closure and remediation.

Domain acceptance: Staff, patients, pupils, vehicles and waste reconcile; service access and budgets influence real outcomes.

#### CIV-01 — Civic workers integrated into employment / school enrollment and graduation

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for Civic workers integrated into employment and school enrollment and graduation. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Staff, patients, pupils, vehicles and waste reconcile; service access and budgets influence real outcomes.

#### CIV-02 — service districts / procurement and asset replacement

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for service districts and procurement and asset replacement. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Staff, patients, pupils, vehicles and waste reconcile; service access and budgets influence real outcomes.

#### CIV-03 — fire prevention / mutual aid

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for fire prevention and mutual aid. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Staff, patients, pupils, vehicles and waste reconcile; service access and budgets influence real outcomes.

#### CIV-04 — ambulance triage / recycling markets

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for ambulance triage and recycling markets. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Staff, patients, pupils, vehicles and waste reconcile; service access and budgets influence real outcomes.

#### CIV-05 — hazardous waste / landfill closure and remediation

**Bounded closure-readiness slice (PIN 98802):** Map layers → Services → Landfill closure readiness reads the existing civic waste ledger. It reports queued waste, deposited waste, and storage headroom at the other civic depots after their already-queued waste, excluding recycling centers and legacy utility landfills. The storage check needs enough room for pending diversion and a positive remainder. The HTML legend shows up to three highest-blocker depots by stable ID on ties; the Canvas overlay marks all civic depots. It does not check haul access or staffed throughput, permit closure, cap or remediate land, move waste, or add save state. Those operational stages and hazardous waste remain open.

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for hazardous waste and landfill closure and remediation. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Staff, patients, pupils, vehicles and waste reconcile; service access and budgets influence real outcomes.


### MOB — Public transportation and active mobility (P0; 5R)

Baseline: Fleet, timetables, queues, bus/rail foundations, traveler choice. Verify against current code and live PRs before implementation.

Target behavior: Taxi and ride-hailing; trolleybus; trams; metro; commuter rail; intercity rail; ferries; cycling networks; step-free stations; integrated fares; timed transfers; depot scheduling; maintenance; platform capacity; intermodal terminals.

Domain acceptance: No passenger disappearance on transfers or line removal; schedules feasible with fleet and crew; fare and cost postings reconcile.

#### MOB-01 — Taxi and ride-hailing / trolleybus

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for Taxi and ride-hailing and trolleybus. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: No passenger disappearance on transfers or line removal; schedules feasible with fleet and crew; fare and cost postings reconcile.

#### MOB-02 — trams / metro

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for trams and metro. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: No passenger disappearance on transfers or line removal; schedules feasible with fleet and crew; fare and cost postings reconcile.

#### MOB-03 — commuter rail / intercity rail

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for commuter rail and intercity rail. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: No passenger disappearance on transfers or line removal; schedules feasible with fleet and crew; fare and cost postings reconcile.

#### MOB-04 — ferries / cycling networks

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for ferries and cycling networks. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: No passenger disappearance on transfers or line removal; schedules feasible with fleet and crew; fare and cost postings reconcile.

#### MOB-05 — step-free stations / integrated fares

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for step-free stations and integrated fares. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: No passenger disappearance on transfers or line removal; schedules feasible with fleet and crew; fare and cost postings reconcile.

#### MOB-06 — timed transfers / depot scheduling

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for timed transfers and depot scheduling. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: No passenger disappearance on transfers or line removal; schedules feasible with fleet and crew; fare and cost postings reconcile.

#### MOB-07 — maintenance / platform capacity

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for maintenance and platform capacity. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: No passenger disappearance on transfers or line removal; schedules feasible with fleet and crew; fare and cost postings reconcile.

#### MOB-08 — intermodal terminals

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for intermodal terminals. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: No passenger disappearance on transfers or line removal; schedules feasible with fleet and crew; fare and cost postings reconcile.


#### MOB-09 — Station interior accessibility

- Model actual vertical access and connections inside station assets. Preserve MOB-05's street approach rule and explain limitations on boarding, transfers and interrupted service. Connect to reduced-mobility route choice and verify previously queued cohorts remain represented. Reserve a save version if lifts, availability or other persisted state are introduced.

#### MOB-10 — Integrated fares

- Use existing transit planning, boarding, transfer, fare refund and fiscal settlement owners. Explain eligibility, time windows, cost and reasons for rejection; preserve already charged legs and close the fare ledger under early alighting, failed service, route edits and migration. Reserve a save version if recording per-trip fare entitlement or policy.

### ECO — Economy and labor (P0; 6R)

Baseline: 16 sectors, firm ledger, labor matching, suppliers. Verify against current code and live PRs before implementation.

Target behavior: Expand sector and occupation taxonomy; wage bargaining; productivity and capital equipment; intermediate goods; inventory spoilage; business formation and exit; regional competition; business taxes; unemployment duration; training; inflation and price formation; input substitution; supply shocks.

Domain acceptance: Goods, labor and money conserved; insolvency, wages and shortages respond to causal market constraints.

#### ECO-01 — Expand sector and occupation taxonomy / wage bargaining

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for Expand sector and occupation taxonomy and wage bargaining. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Goods, labor and money conserved; insolvency, wages and shortages respond to causal market constraints.

#### ECO-02 — productivity and capital equipment / intermediate goods

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for productivity and capital equipment and intermediate goods. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Goods, labor and money conserved; insolvency, wages and shortages respond to causal market constraints.

#### ECO-03 — inventory spoilage / business formation and exit

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for inventory spoilage and business formation and exit. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Goods, labor and money conserved; insolvency, wages and shortages respond to causal market constraints.

#### ECO-04 — regional competition / business taxes

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for regional competition and business taxes. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Goods, labor and money conserved; insolvency, wages and shortages respond to causal market constraints.

#### ECO-05 — unemployment duration / training

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for unemployment duration and training. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Goods, labor and money conserved; insolvency, wages and shortages respond to causal market constraints.

#### ECO-06 — inflation and price formation / input substitution

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for inflation and price formation and input substitution. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Goods, labor and money conserved; insolvency, wages and shortages respond to causal market constraints.

#### ECO-07 — supply shocks

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for supply shocks. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Goods, labor and money conserved; insolvency, wages and shortages respond to causal market constraints.


### REA — Real estate and development finance (P0; 7R)

Baseline: Ownership, rental/sale markets, mortgages, permits, construction finance. Verify against current code and live PRs before implementation.

Target behavior: Actual schedule delays coupled to construction; lease contracts; arrears and eviction with due process; commercial leases; refinancing; foreclosures; property assessment appeals; institutional ownership; vacancies; affordable housing; developer competition; redevelopment and displacement.

Domain acceptance: No double title or occupancy; ledgers reconcile; underwriting and permits constrain projects; displacement accounted for.

#### REA-01 — Actual schedule delays coupled to construction / lease contracts

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for Actual schedule delays coupled to construction and lease contracts. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: No double title or occupancy; ledgers reconcile; underwriting and permits constrain projects; displacement accounted for.

#### REA-02 — arrears and eviction with due process / commercial leases

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for arrears and eviction with due process and commercial leases. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: No double title or occupancy; ledgers reconcile; underwriting and permits constrain projects; displacement accounted for.

#### REA-03 — refinancing / foreclosures

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for refinancing and foreclosures. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: No double title or occupancy; ledgers reconcile; underwriting and permits constrain projects; displacement accounted for.

#### REA-04 — property assessment appeals / institutional ownership

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for property assessment appeals and institutional ownership. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: No double title or occupancy; ledgers reconcile; underwriting and permits constrain projects; displacement accounted for.

#### REA-05 — vacancies / affordable housing

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for vacancies and affordable housing. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: No double title or occupancy; ledgers reconcile; underwriting and permits constrain projects; displacement accounted for.

#### REA-06 — developer competition / redevelopment and displacement

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for developer competition and redevelopment and displacement. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: No double title or occupancy; ledgers reconcile; underwriting and permits constrain projects; displacement accounted for.


### HOU — Households and demographics (P0; 8)

Baseline: Household cohorts, life cycle, demographics-driven travel. Verify against current code and live PRs before implementation.

Target behavior: Formation, partnership, separation; migration; household income and spending linked to ledger; age-specific housing preferences; labor and service demand; monthly histories; childcare; retirement; inheritance; demographic projections.

Domain acceptance: Population mass and household membership reconcile; household financial flows match counterparties; lifecycle events deterministic.

#### HOU-01 — Formation, partnership, separation / migration

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for Formation, partnership, separation and migration. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Population mass and household membership reconcile; household financial flows match counterparties; lifecycle events deterministic.

#### HOU-02 — household income and spending linked to ledger / age-specific housing preferences

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for household income and spending linked to ledger and age-specific housing preferences. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Population mass and household membership reconcile; household financial flows match counterparties; lifecycle events deterministic.

#### HOU-03 — labor and service demand / monthly histories

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for labor and service demand and monthly histories. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Population mass and household membership reconcile; household financial flows match counterparties; lifecycle events deterministic.

#### HOU-04 — childcare / retirement

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for childcare and retirement. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Population mass and household membership reconcile; household financial flows match counterparties; lifecycle events deterministic.

#### HOU-05 — inheritance / demographic projections

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for inheritance and demographic projections. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Population mass and household membership reconcile; household financial flows match counterparties; lifecycle events deterministic.


### PER — Persistent personhood (P0; 8/P1–P5)

Baseline: P1 derived integer read model documented as landed; no individual authority yet. Verify against current code and live PRs before implementation.

Target behavior: P2 persistent person identity and authoritative household membership; P3 employment and commute assignments; P4 activity schedules and trip generation; P5 individual health, education and needs; social ties; privacy-safe fictional identities; scalable lazy presentation.

Domain acceptance: Every resident exactly one identity; no duplicated household/job enrollment; person aggregates match city totals; deterministic migration; performance bounded.

#### PER-01 — P2 persistent person identity and authoritative household membership / P3 employment and commute assignments

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for P2 persistent person identity and authoritative household membership and P3 employment and commute assignments. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Every resident exactly one identity; no duplicated household/job enrollment; person aggregates match city totals; deterministic migration; performance bounded.

#### PER-02 — P4 activity schedules and trip generation / P5 individual health, education and needs

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for P4 activity schedules and trip generation and P5 individual health, education and needs. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Every resident exactly one identity; no duplicated household/job enrollment; person aggregates match city totals; deterministic migration; performance bounded.

#### PER-03 — social ties / privacy-safe fictional identities

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for social ties and privacy-safe fictional identities. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Every resident exactly one identity; no duplicated household/job enrollment; person aggregates match city totals; deterministic migration; performance bounded.

#### PER-04 — scalable lazy presentation

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for scalable lazy presentation. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Every resident exactly one identity; no duplicated household/job enrollment; person aggregates match city totals; deterministic migration; performance bounded.


### UTL — Metropolitan infrastructure (P0; 9)

Baseline: 9.1 water and 9.2 wastewater documented as landed. Verify against current code and live PRs before implementation.

Target behavior: 9.3 stormwater catchments, inlets, detention and outfalls; 9.4 power generation, grid and outages; 9.5 telecom coverage and capacity; explicit pipes and wires; pumping; source yield; storage; metering/tariffs; maintenance, crews and failures; reuse; easements; network redundancy.

Domain acceptance: Flow conservation by network; service interruptions propagate; connected topology matters; repair and capacity investments affect reliability.

#### UTL-01 — 9.3 stormwater catchments, inlets, detention and outfalls / 9.4 power generation, grid and outages

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for 9.3 stormwater catchments, inlets, detention and outfalls and 9.4 power generation, grid and outages. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Flow conservation by network; service interruptions propagate; connected topology matters; repair and capacity investments affect reliability.

#### UTL-02 — 9.5 telecom coverage and capacity / explicit pipes and wires

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for 9.5 telecom coverage and capacity and explicit pipes and wires. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Flow conservation by network; service interruptions propagate; connected topology matters; repair and capacity investments affect reliability.

#### UTL-03 — pumping / source yield

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for pumping and source yield. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Flow conservation by network; service interruptions propagate; connected topology matters; repair and capacity investments affect reliability.

#### UTL-04 — storage / metering/tariffs

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for storage and metering/tariffs. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Flow conservation by network; service interruptions propagate; connected topology matters; repair and capacity investments affect reliability.

#### UTL-05 — maintenance, crews and failures / reuse

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for maintenance, crews and failures and reuse. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Flow conservation by network; service interruptions propagate; connected topology matters; repair and capacity investments affect reliability.

#### UTL-06 — Potable water alternate-frontage backup

- Delivered: the water owner allocates spare production/storage only to unmet, occupied properties directly adjacent to a distinct secondary road component. Existing primary allocation is preserved. Both plant withdrawals and building receipts reconcile in integer units; alternate flow does not connect two road components for other properties.
- Player surface: select a water facility to see its backup contribution and measurement tick. Save V28 retains its existing schema; both water and wastewater reproduce the next pass after load.
- Acceptance: three-grid constrained reassignment, route loss/restoration, 2,700 homes over eight passes without a topology rebuild, actual local browser save/reload, exact GitHub acceptance and Windows packaging. See [UTL-06 design and tests](UTL06_WATER_NETWORK_FAILOVER.md).

#### UTL-07 — Explicit easements and protected utility corridors

- Derive and validate rights-of-way with the existing parcel and zoning owners. Cover creation, conflicting development, authorized removal, and player-visible reasons; coordinate any save version before introducing persistent rights.

#### UTL-08 — Additional utility network redundancy and isolation

- Scope one additional network or isolation mechanic per claim after inspecting its owner. Demonstrate interruption propagation, recovery, conservation and topology; prove what an asset can actually back up without duplicating UTL-06's potable allocation.

#### UTL-09 — Potable tariffs and bill settlement

- Use actual UTL-04 measured delivery and the treasury, household and firm authorities. Define billing cadence, payer attribution, conserved postings, vacancy, arrears and rollback before adding a charge. Quotes do not post charges. Coordinate any required save-version reservation.

#### UTL-10 — Explicit utility main isolation

- Model player-visible cutoffs or feeder switching, protected shared routes, and restoration without bypassing authoritative utility allocation or counting generation twice. Use UTL-08 continuity evidence and coordinate any required save reservation.

### ENV — Environment, climate and ecology (P1; 10)

Baseline: Terrain/flooding foundation; future climate phase. Verify against current code and live PRs before implementation.

Target behavior: Weather seasons and climate forcing; heat islands; air, water and noise pollution; emissions inventory; groundwater depletion; habitat fragmentation; green corridors; remediation; climate adaptation; environmental impact assessments; carbon policies.

Domain acceptance: Physical stocks and emissions have traceable sources/sinks; weather and infrastructure affect exposure and costs; climate scenarios reproducible.

#### ENV-01 — Weather seasons / heat islands

- Design: `WorldFoundation` derives seasonal reference air and local heat from the existing seed/calendar, the unchanged transport wetness signal, and authoritative physical terrain. The live facade projects existing road and occupied-building owners; no parallel weather or build-cover authority.
- Implement: `UtilitySystem` allocates real occupied domestic and commercial cooling demand in the existing grid. Exact seasonal boundaries, cover/removal and elevation fixtures pin the exposure calculation; temperature and cooling loads are bounded, including disconnected loads and recovery when the season cools.
- Player surface: empty-land and building inspectors show the season, local and regional air temperature, cover, and eligible building cooling load. No new persisted fields or migration; the frozen legacy oracle retains baseline demand.
- Acceptance: normal and boundary/capacity cases, removal, seeded repeatability, demand/served/unserved accounting, water isolation, read-only inspection, and exact Save V28 replay passed. [Detailed ENV-01 model and verification](ENV01_SEASONAL_HEAT.md). Long-horizon forcing and scenario comparison remain independently available in ENV-07.

#### ENV-02 — air, water and noise pollution / emissions inventory

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for air, water and noise pollution and emissions inventory. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Physical stocks and emissions have traceable sources/sinks; weather and infrastructure affect exposure and costs; climate scenarios reproducible.

#### ENV-03 — groundwater depletion / habitat fragmentation

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for groundwater depletion and habitat fragmentation. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Physical stocks and emissions have traceable sources/sinks; weather and infrastructure affect exposure and costs; climate scenarios reproducible.

#### ENV-04 — green corridors / remediation

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for green corridors and remediation. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Physical stocks and emissions have traceable sources/sinks; weather and infrastructure affect exposure and costs; climate scenarios reproducible.

#### ENV-05 — climate adaptation / environmental impact assessments

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for climate adaptation and environmental impact assessments. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Physical stocks and emissions have traceable sources/sinks; weather and infrastructure affect exposure and costs; climate scenarios reproducible.

#### ENV-06 — carbon policies

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for carbon policies. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Physical stocks and emissions have traceable sources/sinks; weather and infrastructure affect exposure and costs; climate scenarios reproducible.


#### ENV-07 — Long-horizon climate forcing scenarios

- Dependency: ENV-01. Extend the existing world climate read model with explicit, reproducible scenario forcing over a longer horizon. Account for scenario inputs and assign one authority for any new state; do not introduce competing weather, terrain, power, or emissions stock authorities.
- Implement bounded forcing and named baseline comparisons, with traceable weather/exposure and downstream utility or infrastructure consequences. If the design uses emissions, use the accepted emissions interfaces (ENV-02/ENV-06); do not invent emissions state in the world facade. Reserve a save version when persisted state warrants one.
- Player surface and acceptance: disclose scenario input, units, horizon, baseline and live effects. Verify neutral, bounded extreme and recovery cases; seeded scenario repeatability; adjacent domain integration; and relevant save continuation, invariants and performance. Seasonal heat, cooling allocation and its inspector already landed in ENV-01.

### GOV — Municipal government and public finance (P1; 11)

Baseline: Legacy treasury, taxation and budgets. Verify against current code and live PRs before implementation.

Target behavior: Fund accounting; operating/capital budgets; debt service and bond issuance; procurement; grants and transfers; tax bases and collection; pensions; fiscal rules; audits; credit ratings; budget negotiations; municipal default and recovery.

Domain acceptance: Every public transaction balances; budgets authorize spending; no unexplained cash creation; debt commitments survive saves.

#### GOV-01 — Fund accounting / operating/capital budgets

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for Fund accounting and operating/capital budgets. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Every public transaction balances; budgets authorize spending; no unexplained cash creation; debt commitments survive saves.

#### GOV-02 — debt service and bond issuance / procurement

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for debt service and bond issuance and procurement. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Every public transaction balances; budgets authorize spending; no unexplained cash creation; debt commitments survive saves.

#### GOV-03 — grants and transfers / tax bases and collection

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for grants and transfers and tax bases and collection. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Every public transaction balances; budgets authorize spending; no unexplained cash creation; debt commitments survive saves.

#### GOV-04 — pensions / fiscal rules

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for pensions and fiscal rules. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Every public transaction balances; budgets authorize spending; no unexplained cash creation; debt commitments survive saves.

#### GOV-05 — audits / credit ratings

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for audits and credit ratings. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Every public transaction balances; budgets authorize spending; no unexplained cash creation; debt commitments survive saves.

#### GOV-06 — budget negotiations / municipal default and recovery

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for budget negotiations and municipal default and recovery. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Every public transaction balances; budgets authorize spending; no unexplained cash creation; debt commitments survive saves.


### POL — Politics, opinion and civic power (P1; 12)

Baseline: Future phase. Verify against current code and live PRs before implementation.

Target behavior: Districts and constituencies; issue preferences; turnout and elections; parties and coalitions; council votes; campaigning; lobbying; petitions; protests; referendums; scandals and oversight; legitimacy; intergovernmental bargaining; term limits; policy reversals.

Domain acceptance: Votes derive from eligible fictional population and preferences; institutional rules constrain enactment; consequences feed future opinion.

#### POL-01 — Districts and constituencies / issue preferences

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for Districts and constituencies and issue preferences. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Votes derive from eligible fictional population and preferences; institutional rules constrain enactment; consequences feed future opinion.

#### POL-02 — turnout and elections / parties and coalitions

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for turnout and elections and parties and coalitions. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Votes derive from eligible fictional population and preferences; institutional rules constrain enactment; consequences feed future opinion.

#### POL-03 — council votes / campaigning

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for council votes and campaigning. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Votes derive from eligible fictional population and preferences; institutional rules constrain enactment; consequences feed future opinion.

#### POL-04 — lobbying / petitions

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for lobbying and petitions. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Votes derive from eligible fictional population and preferences; institutional rules constrain enactment; consequences feed future opinion.

#### POL-05 — protests / referendums

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for protests and referendums. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Votes derive from eligible fictional population and preferences; institutional rules constrain enactment; consequences feed future opinion.

#### POL-06 — scandals and oversight / legitimacy

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for scandals and oversight and legitimacy. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Votes derive from eligible fictional population and preferences; institutional rules constrain enactment; consequences feed future opinion.

#### POL-07 — intergovernmental bargaining / term limits

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for intergovernmental bargaining and term limits. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Votes derive from eligible fictional population and preferences; institutional rules constrain enactment; consequences feed future opinion.

#### POL-08 — policy reversals

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for policy reversals. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Votes derive from eligible fictional population and preferences; institutional rules constrain enactment; consequences feed future opinion.


### LAW — Planning law and justice (P1; 13)

Baseline: Development permits and variances present. Verify against current code and live PRs before implementation.

Target behavior: Comprehensive plans; public hearings; appeals; zoning amendments; environmental review; eminent domain with compensation; heritage controls; inspections and enforcement; civil courts; criminal justice, rehabilitation, prisons; procedural deadlines.

Domain acceptance: Decisions have authority, jurisdiction and audit trails; due process and appeals are modeled; legal outcomes constrain development.

#### LAW-01 — Comprehensive plans / public hearings

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for Comprehensive plans and public hearings. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Decisions have authority, jurisdiction and audit trails; due process and appeals are modeled; legal outcomes constrain development.

#### LAW-02 — appeals / zoning amendments

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for appeals and zoning amendments. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Decisions have authority, jurisdiction and audit trails; due process and appeals are modeled; legal outcomes constrain development.

#### LAW-03 — environmental review / eminent domain with compensation

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for environmental review and eminent domain with compensation. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Decisions have authority, jurisdiction and audit trails; due process and appeals are modeled; legal outcomes constrain development.

#### LAW-04 — heritage controls / inspections and enforcement

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for heritage controls and inspections and enforcement. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Decisions have authority, jurisdiction and audit trails; due process and appeals are modeled; legal outcomes constrain development.

#### LAW-05 — civil courts / criminal justice, rehabilitation, prisons

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for civil courts and criminal justice, rehabilitation, prisons. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Decisions have authority, jurisdiction and audit trails; due process and appeals are modeled; legal outcomes constrain development.

#### LAW-06 — procedural deadlines

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for procedural deadlines. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Decisions have authority, jurisdiction and audit trails; due process and appeals are modeled; legal outcomes constrain development.


### BLD — Construction and megaprojects (P1; 14)

Baseline: Contractors and project pro formas present. Verify against current code and live PRs before implementation.

Target behavior: Construction schedules and dependencies; crews, materials and machinery; staging; temporary closures; utility relocation; bids and contracts; overruns; change orders; inspections; tunneling; bridges; dams; megaproject financing; commissioning and maintenance.

Domain acceptance: Materials and labor constraints affect actual completion; milestones unlock assets only after commissioning; cancellation settles finance.

#### BLD-01 — Construction schedules and dependencies / crews, materials and machinery

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for Construction schedules and dependencies and crews, materials and machinery. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Materials and labor constraints affect actual completion; milestones unlock assets only after commissioning; cancellation settles finance.

#### BLD-02 — staging / temporary closures

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for staging and temporary closures. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Materials and labor constraints affect actual completion; milestones unlock assets only after commissioning; cancellation settles finance.

#### BLD-03 — utility relocation / bids and contracts

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for utility relocation and bids and contracts. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Materials and labor constraints affect actual completion; milestones unlock assets only after commissioning; cancellation settles finance.

#### BLD-04 — overruns / change orders

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for overruns and change orders. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Materials and labor constraints affect actual completion; milestones unlock assets only after commissioning; cancellation settles finance.

#### BLD-05 — inspections / tunneling

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for inspections and tunneling. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Materials and labor constraints affect actual completion; milestones unlock assets only after commissioning; cancellation settles finance.

#### BLD-06 — bridges / dams

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for bridges and dams. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Materials and labor constraints affect actual completion; milestones unlock assets only after commissioning; cancellation settles finance.

#### BLD-07 — megaproject financing / commissioning and maintenance

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for megaproject financing and commissioning and maintenance. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Materials and labor constraints affect actual completion; milestones unlock assets only after commissioning; cancellation settles finance.


### REG — Regional and metropolitan simulation (P1; 15)

Baseline: Regional boundary allowances and flows in transitional systems. Verify against current code and live PRs before implementation.

Target behavior: Multiple municipalities; commuting sheds; regional land markets; intercity freight; shared utilities; suburbs and rural settlements; jurisdictional tax competition; metropolitan authorities; regional plans; external shocks; aggregate distant simulation.

Domain acceptance: Boundary flows reconcile; jurisdictions retain separate budgets and laws; regional aggregation preserves totals.

#### REG-01 — Multiple municipalities / commuting sheds

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for Multiple municipalities and commuting sheds. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Boundary flows reconcile; jurisdictions retain separate budgets and laws; regional aggregation preserves totals.

#### REG-02 — regional land markets / intercity freight

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for regional land markets and intercity freight. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Boundary flows reconcile; jurisdictions retain separate budgets and laws; regional aggregation preserves totals.

#### REG-03 — shared utilities / suburbs and rural settlements

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for shared utilities and suburbs and rural settlements. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Boundary flows reconcile; jurisdictions retain separate budgets and laws; regional aggregation preserves totals.

#### REG-04 — jurisdictional tax competition / metropolitan authorities

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for jurisdictional tax competition and metropolitan authorities. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Boundary flows reconcile; jurisdictions retain separate budgets and laws; regional aggregation preserves totals.

#### REG-05 — regional plans / external shocks

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for regional plans and external shocks. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Boundary flows reconcile; jurisdictions retain separate budgets and laws; regional aggregation preserves totals.

#### REG-06 — aggregate distant simulation

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for aggregate distant simulation. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Boundary flows reconcile; jurisdictions retain separate budgets and laws; regional aggregation preserves totals.


### IDN — Agglomeration and city identity (P2; 16)

Baseline: Future phase. Verify against current code and live PRs before implementation.

Target behavior: Industrial clusters; knowledge spillovers; neighborhood reputation; architectural districts; cultural identity; tourism branding; path dependence; city specialization; business networks; urban amenities.

Domain acceptance: Identity is derived from measurable history and activity, not arbitrary bonuses; clusters influence firm and household decisions.

#### IDN-01 — Industrial clusters / knowledge spillovers

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for Industrial clusters and knowledge spillovers. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Identity is derived from measurable history and activity, not arbitrary bonuses; clusters influence firm and household decisions.

#### IDN-02 — neighborhood reputation / architectural districts

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for neighborhood reputation and architectural districts. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Identity is derived from measurable history and activity, not arbitrary bonuses; clusters influence firm and household decisions.

#### IDN-03 — cultural identity / tourism branding

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for cultural identity and tourism branding. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Identity is derived from measurable history and activity, not arbitrary bonuses; clusters influence firm and household decisions.

#### IDN-04 — path dependence / city specialization

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for path dependence and city specialization. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Identity is derived from measurable history and activity, not arbitrary bonuses; clusters influence firm and household decisions.

#### IDN-05 — business networks / urban amenities

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for business networks and urban amenities. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Identity is derived from measurable history and activity, not arbitrary bonuses; clusters influence firm and household decisions.


### SOC — Social outcomes and equity (P1; 17)

Baseline: Income bands and displacement safeguards present. Verify against current code and live PRs before implementation.

Target behavior: Income and wealth distribution; poverty; homelessness; segregation; access to jobs and services; disability access; social mobility; household stress; affordable housing programs; inequality measures; social networks; community organizations.

Domain acceptance: Metrics aggregate actual household/person state; policies have budget and distributional effects; no identity-based deterministic stereotypes.

#### SOC-01 — Income and wealth distribution / poverty

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for Income and wealth distribution and poverty. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Metrics aggregate actual household/person state; policies have budget and distributional effects; no identity-based deterministic stereotypes.

#### SOC-02 — homelessness / segregation

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for homelessness and segregation. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Metrics aggregate actual household/person state; policies have budget and distributional effects; no identity-based deterministic stereotypes.

#### SOC-03 — access to jobs and services / disability access

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for access to jobs and services and disability access. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Metrics aggregate actual household/person state; policies have budget and distributional effects; no identity-based deterministic stereotypes.

#### SOC-04 — social mobility / household stress

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for social mobility and household stress. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Metrics aggregate actual household/person state; policies have budget and distributional effects; no identity-based deterministic stereotypes.

#### SOC-05 — affordable housing programs / inequality measures

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for affordable housing programs and inequality measures. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Metrics aggregate actual household/person state; policies have budget and distributional effects; no identity-based deterministic stereotypes.

#### SOC-06 — social networks / community organizations

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for social networks and community organizations. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Metrics aggregate actual household/person state; policies have budget and distributional effects; no identity-based deterministic stereotypes.


### INS — Institutional decision systems (P2; 18)

Baseline: Future phase. Verify against current code and live PRs before implementation.

Target behavior: Independent utility boards; transit authorities; school boards; hospitals; universities; developers; regulators; competing objectives; governance mandates; delegated budgets; performance contracts; institutional failure and restructuring.

Domain acceptance: Decisions use bounded information and budgets; actors cannot bypass state owners; incentives create explainable outcomes.

#### INS-01 — Independent utility boards / transit authorities

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for Independent utility boards and transit authorities. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Decisions use bounded information and budgets; actors cannot bypass state owners; incentives create explainable outcomes.

#### INS-02 — school boards / hospitals

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for school boards and hospitals. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Decisions use bounded information and budgets; actors cannot bypass state owners; incentives create explainable outcomes.

#### INS-03 — universities / developers

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for universities and developers. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Decisions use bounded information and budgets; actors cannot bypass state owners; incentives create explainable outcomes.

#### INS-04 — regulators / competing objectives

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for regulators and competing objectives. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Decisions use bounded information and budgets; actors cannot bypass state owners; incentives create explainable outcomes.

#### INS-05 — governance mandates / delegated budgets

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for governance mandates and delegated budgets. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Decisions use bounded information and budgets; actors cannot bypass state owners; incentives create explainable outcomes.

#### INS-06 — performance contracts / institutional failure and restructuring

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for performance contracts and institutional failure and restructuring. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Decisions use bounded information and budgets; actors cannot bypass state owners; incentives create explainable outcomes.


### ANA — Analytics and explainability (P0; 19)

Baseline: Inspectors, operations and finance dashboards present. Verify against current code and live PRs before implementation.

Target behavior: Time series; causal traces; origin-destination matrices; fiscal forecasts; sensitivity analysis; project appraisal; distribution maps; comparison snapshots; alerts; accessibility analysis; reproducible exports; performance diagnostics.

Domain acceptance: Every KPI links to source state, units, time window and provenance; analytical reads never mutate authoritative state.

#### ANA-01 — Time series / causal traces

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for Time series and causal traces. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Every KPI links to source state, units, time window and provenance; analytical reads never mutate authoritative state.

#### ANA-02 — origin-destination matrices / fiscal forecasts

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for origin-destination matrices and fiscal forecasts. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Every KPI links to source state, units, time window and provenance; analytical reads never mutate authoritative state.

#### ANA-03 — sensitivity analysis / project appraisal

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for sensitivity analysis and project appraisal. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Every KPI links to source state, units, time window and provenance; analytical reads never mutate authoritative state.

#### ANA-04 — distribution maps / comparison snapshots

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for distribution maps and comparison snapshots. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Every KPI links to source state, units, time window and provenance; analytical reads never mutate authoritative state.

#### ANA-05 — alerts / accessibility analysis

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for alerts and accessibility analysis. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Every KPI links to source state, units, time window and provenance; analytical reads never mutate authoritative state.

#### ANA-06 — reproducible exports / performance diagnostics

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for reproducible exports and performance diagnostics. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Every KPI links to source state, units, time window and provenance; analytical reads never mutate authoritative state.


### MOD — Scenarios, editor, replay and modding (P2; 20)

Baseline: Deterministic infrastructure and browser/desktop foundations. Verify against current code and live PRs before implementation.

Target behavior: Map and scenario editor; terrain/import tools; scripted objectives; historical starts; replay timeline; sandbox and challenge modes; data-driven assets; validated mod manifests; compatibility and dependency resolution; safe scripting; localization.

Domain acceptance: Scenario commands replay identically; mods validate before load; incompatible mods fail safely; editors use typed commands.

#### MOD-01 — Map and scenario editor / terrain/import tools

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for Map and scenario editor and terrain/import tools. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Scenario commands replay identically; mods validate before load; incompatible mods fail safely; editors use typed commands.

#### MOD-02 — scripted objectives / historical starts

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for scripted objectives and historical starts. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Scenario commands replay identically; mods validate before load; incompatible mods fail safely; editors use typed commands.

#### MOD-03 — replay timeline / sandbox and challenge modes

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for replay timeline and sandbox and challenge modes. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Scenario commands replay identically; mods validate before load; incompatible mods fail safely; editors use typed commands.

#### MOD-04 — data-driven assets / validated mod manifests

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for data-driven assets and validated mod manifests. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Scenario commands replay identically; mods validate before load; incompatible mods fail safely; editors use typed commands.

#### MOD-05 — compatibility and dependency resolution / safe scripting

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for compatibility and dependency resolution and safe scripting. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Scenario commands replay identically; mods validate before load; incompatible mods fail safely; editors use typed commands.

#### MOD-06 — localization

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for localization. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Scenario commands replay identically; mods validate before load; incompatible mods fail safely; editors use typed commands.


### LIF — Urban life and culture (P1; Expansion)

Baseline: No dedicated production track in current roadmap. Verify against current code and live PRs before implementation.

Target behavior: Restaurants, cafes, nightlife, libraries, museums, cinemas, theaters, religious venues, markets, festivals, clubs, sports, public gatherings; hours, capacity, staffing, prices, trip demand; cultural funding; neighborhood traditions.

Domain acceptance: Venues consume labor and resources, generate scheduled visits and revenue; attendance bounded by capacity and accessibility.

#### LIF-01 — Restaurants, cafes, nightlife, libraries, museums, cinemas, theaters, religious venues, markets, festivals, clubs, sports, public gatherings / hours, capacity, staffing, prices, trip demand

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for Restaurants, cafes, nightlife, libraries, museums, cinemas, theaters, religious venues, markets, festivals, clubs, sports, public gatherings and hours, capacity, staffing, prices, trip demand. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Venues consume labor and resources, generate scheduled visits and revenue; attendance bounded by capacity and accessibility.

#### LIF-02 — cultural funding / neighborhood traditions

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for cultural funding and neighborhood traditions. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Venues consume labor and resources, generate scheduled visits and revenue; attendance bounded by capacity and accessibility.


### ARC — Architectural content and evolution (P1; Expansion)

Baseline: Isometric renderer and asset catalog expansion documented. Verify against current code and live PRs before implementation.

Target behavior: Regional architectural families; eras and material palettes; procedural facade grammar; rooflines and setbacks; adaptive reuse; landmarks; lot-fit variants; building aging; interiors as occupancy abstractions; modular asset kits; asset metadata and licensing.

Domain acceptance: Visual variants reflect legal envelope and actual use; deterministic asset selection; no visual-only invented occupancy; asset performance budgets.

#### ARC-01 — Regional architectural families / eras and material palettes

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for Regional architectural families and eras and material palettes. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Visual variants reflect legal envelope and actual use; deterministic asset selection; no visual-only invented occupancy; asset performance budgets.

#### ARC-02 — procedural facade grammar / rooflines and setbacks

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for procedural facade grammar and rooflines and setbacks. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Visual variants reflect legal envelope and actual use; deterministic asset selection; no visual-only invented occupancy; asset performance budgets.

#### ARC-03 — adaptive reuse / landmarks

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for adaptive reuse and landmarks. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Visual variants reflect legal envelope and actual use; deterministic asset selection; no visual-only invented occupancy; asset performance budgets.

#### ARC-04 — lot-fit variants / building aging

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for lot-fit variants and building aging. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Visual variants reflect legal envelope and actual use; deterministic asset selection; no visual-only invented occupancy; asset performance budgets.

#### ARC-05 — interiors as occupancy abstractions / modular asset kits

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for interiors as occupancy abstractions and modular asset kits. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Visual variants reflect legal envelope and actual use; deterministic asset selection; no visual-only invented occupancy; asset performance budgets.

#### ARC-06 — asset metadata and licensing

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for asset metadata and licensing. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Visual variants reflect legal envelope and actual use; deterministic asset selection; no visual-only invented occupancy; asset performance budgets.


### INT — International transport and trade (P1; Expansion / 15)

Baseline: Transitional freight and regional connections. Verify against current code and live PRs before implementation.

Target behavior: Airports, runways, gates, airline schedules, seaports, berths, container yards, customs, intermodal rail, international passengers, tariffs, exchange-rate scenarios, external demand, trade corridors.

Domain acceptance: Passenger and cargo manifests reconcile; terminal capacity and customs delay affect trade; external balances explicit.

#### INT-01 — Airports, runways, gates, airline schedules, seaports, berths, container yards, customs, intermodal rail, international passengers, tariffs, exchange-rate scenarios, external demand, trade corridors

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for Airports, runways, gates, airline schedules, seaports, berths, container yards, customs, intermodal rail, international passengers, tariffs, exchange-rate scenarios, external demand, trade corridors. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Passenger and cargo manifests reconcile; terminal capacity and customs delay affect trade; external balances explicit.


### RSK — Disasters, resilience and recovery (P1; Expansion / 10)

Baseline: Flooding, crashes and emergency dispatch present. Verify against current code and live PRs before implementation.

Target behavior: Floods, drought, storms, heatwaves, earthquakes, wildfires, industrial incidents, epidemics, blackouts; evacuation routes; shelters; emergency budgets; insurance and recovery; resilience standards; reconstruction.

Domain acceptance: Hazards have geographically and temporally grounded exposure; evacuation and recovery conserve people/resources; reproducible scenarios.

#### RSK-01 — Floods, drought, storms, heatwaves, earthquakes, wildfires, industrial incidents, epidemics, blackouts / evacuation routes

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for Floods, drought, storms, heatwaves, earthquakes, wildfires, industrial incidents, epidemics, blackouts and evacuation routes. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Hazards have geographically and temporally grounded exposure; evacuation and recovery conserve people/resources; reproducible scenarios.

#### RSK-02 — shelters / emergency budgets

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for shelters and emergency budgets. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Hazards have geographically and temporally grounded exposure; evacuation and recovery conserve people/resources; reproducible scenarios.

#### RSK-03 — insurance and recovery / resilience standards

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for insurance and recovery and resilience standards. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Hazards have geographically and temporally grounded exposure; evacuation and recovery conserve people/resources; reproducible scenarios.

#### RSK-04 — reconstruction

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for reconstruction. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Hazards have geographically and temporally grounded exposure; evacuation and recovery conserve people/resources; reproducible scenarios.


### EDU — Education, research and innovation (P1; Expansion / 4R/6R)

Baseline: School capacity and cohort education present. Verify against current code and live PRs before implementation.

Target behavior: Enrollment and attendance; progression; vocational training; universities; research funding; patents; commercialization; skilled migration; research hospitals; innovation clusters; educational access.

Domain acceptance: Graduations change skills, employment and future productivity; research costs and benefits traceable over time.

#### EDU-01 — Enrollment and attendance / progression

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for Enrollment and attendance and progression. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Graduations change skills, employment and future productivity; research costs and benefits traceable over time.

#### EDU-02 — vocational training / universities

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for vocational training and universities. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Graduations change skills, employment and future productivity; research costs and benefits traceable over time.

#### EDU-03 — research funding / patents

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for research funding and patents. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Graduations change skills, employment and future productivity; research costs and benefits traceable over time.

#### EDU-04 — commercialization / skilled migration

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for commercialization and skilled migration. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Graduations change skills, employment and future productivity; research costs and benefits traceable over time.

#### EDU-05 — research hospitals / innovation clusters

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for research hospitals and innovation clusters. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Graduations change skills, employment and future productivity; research costs and benefits traceable over time.

#### EDU-06 — educational access

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for educational access. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Graduations change skills, employment and future productivity; research costs and benefits traceable over time.


### RES — Agriculture and natural resources (P2; Expansion / 1R/15)

Baseline: World geography foundation. Verify against current code and live PRs before implementation.

Target behavior: Soil fertility; crop rotation; livestock; forestry regrowth; mines and quarries; extraction depletion; water rights; irrigation; food processing; rural labor and logistics; reclamation.

Domain acceptance: Resource stocks deplete/regenerate correctly; production obeys land, water, labor and transport constraints.

#### RES-01 — Soil fertility / crop rotation

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for Soil fertility and crop rotation. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Resource stocks deplete/regenerate correctly; production obeys land, water, labor and transport constraints.

#### RES-02 — livestock / forestry regrowth

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for livestock and forestry regrowth. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Resource stocks deplete/regenerate correctly; production obeys land, water, labor and transport constraints.

#### RES-03 — mines and quarries / extraction depletion

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for mines and quarries and extraction depletion. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Resource stocks deplete/regenerate correctly; production obeys land, water, labor and transport constraints.

#### RES-04 — water rights / irrigation

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for water rights and irrigation. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Resource stocks deplete/regenerate correctly; production obeys land, water, labor and transport constraints.

#### RES-05 — food processing / rural labor and logistics

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for food processing and rural labor and logistics. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Resource stocks deplete/regenerate correctly; production obeys land, water, labor and transport constraints.

#### RES-06 — reclamation

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for reclamation. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Resource stocks deplete/regenerate correctly; production obeys land, water, labor and transport constraints.


### FIN — Banking, capital markets and insurance (P1; Expansion / 6R/7R/11)

Baseline: Firm accounts, mortgages and developer lenders present. Verify against current code and live PRs before implementation.

Target behavior: Deposit and lending balance sheets; credit risk; reserves; interest rates; municipal bonds; refinancing; business loans; insurance premiums/claims; bankruptcy priority; financial shocks; systemic exposure.

Domain acceptance: Double-entry balance sheets reconcile; loans and deposits have counterparties; defaults allocate losses exactly; interest assumptions visible.

#### FIN-01 — Deposit and lending balance sheets / credit risk

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for Deposit and lending balance sheets and credit risk. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Double-entry balance sheets reconcile; loans and deposits have counterparties; defaults allocate losses exactly; interest assumptions visible.

#### FIN-02 — reserves / interest rates

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for reserves and interest rates. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Double-entry balance sheets reconcile; loans and deposits have counterparties; defaults allocate losses exactly; interest assumptions visible.

#### FIN-03 — municipal bonds / refinancing

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for municipal bonds and refinancing. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Double-entry balance sheets reconcile; loans and deposits have counterparties; defaults allocate losses exactly; interest assumptions visible.

#### FIN-04 — business loans / insurance premiums/claims

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for business loans and insurance premiums/claims. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Double-entry balance sheets reconcile; loans and deposits have counterparties; defaults allocate losses exactly; interest assumptions visible.

#### FIN-05 — bankruptcy priority / financial shocks

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for bankruptcy priority and financial shocks. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Double-entry balance sheets reconcile; loans and deposits have counterparties; defaults allocate losses exactly; interest assumptions visible.

#### FIN-06 — systemic exposure

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for systemic exposure. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Double-entry balance sheets reconcile; loans and deposits have counterparties; defaults allocate losses exactly; interest assumptions visible.


### LOG — Advanced logistics (P1; Expansion / 6R/15)

Baseline: Freight and supplier selection present. Verify against current code and live PRs before implementation.

Target behavior: Warehouses; distribution centers; fleet dispatch; shipment consolidation; delivery windows; cold chain; intermodal transfers; last mile; inventory forecasting; disruptions and alternate suppliers.

Domain acceptance: Cargo conserved from production to consumption; deliveries constrained by capacity, time and cost.

#### LOG-01 — Warehouses / distribution centers

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for Warehouses and distribution centers. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Cargo conserved from production to consumption; deliveries constrained by capacity, time and cost.

#### LOG-02 — fleet dispatch / shipment consolidation

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for fleet dispatch and shipment consolidation. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Cargo conserved from production to consumption; deliveries constrained by capacity, time and cost.

#### LOG-03 — delivery windows / cold chain

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for delivery windows and cold chain. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Cargo conserved from production to consumption; deliveries constrained by capacity, time and cost.

#### LOG-04 — intermodal transfers / last mile

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for intermodal transfers and last mile. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Cargo conserved from production to consumption; deliveries constrained by capacity, time and cost.

#### LOG-05 — inventory forecasting / disruptions and alternate suppliers

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for inventory forecasting and disruptions and alternate suppliers. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Cargo conserved from production to consumption; deliveries constrained by capacity, time and cost.


### HLT — Healthcare and public health (P1; Expansion / 4R/P5)

Baseline: Hospitals, intake and ambulance operations present. Verify against current code and live PRs before implementation.

Target behavior: Primary care; specialist referrals; disease incidence; prevention; chronic illness; epidemics; pharmaceuticals; staffing credentials; insurance/coverage; mental health; public health surveillance.

Domain acceptance: Patient states and treatment transitions reconcile; outcomes depend on capacity/access/exposure; ethical fictional modeling.

#### HLT-01 — Primary care / specialist referrals

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for Primary care and specialist referrals. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Patient states and treatment transitions reconcile; outcomes depend on capacity/access/exposure; ethical fictional modeling.

#### HLT-02 — disease incidence / prevention

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for disease incidence and prevention. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Patient states and treatment transitions reconcile; outcomes depend on capacity/access/exposure; ethical fictional modeling.

#### HLT-03 — chronic illness / epidemics

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for chronic illness and epidemics. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Patient states and treatment transitions reconcile; outcomes depend on capacity/access/exposure; ethical fictional modeling.

#### HLT-04 — pharmaceuticals / staffing credentials

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for pharmaceuticals and staffing credentials. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Patient states and treatment transitions reconcile; outcomes depend on capacity/access/exposure; ethical fictional modeling.

#### HLT-05 — insurance/coverage / mental health

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for insurance/coverage and mental health. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Patient states and treatment transitions reconcile; outcomes depend on capacity/access/exposure; ethical fictional modeling.

#### HLT-06 — public health surveillance

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for public health surveillance. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Patient states and treatment transitions reconcile; outcomes depend on capacity/access/exposure; ethical fictional modeling.


### TOU — Tourism, sports and events (P2; Expansion)

Baseline: No dedicated roadmap track. Verify against current code and live PRs before implementation.

Target behavior: Hotels; visitor cohorts; conventions; stadiums and clubs; event calendars; ticket pricing; venue economics; seasonal peaks; destination accessibility; crowd management.

Domain acceptance: Visitors remain separate from permanent residents; events create bounded travel and spending; congestion and hotel demand respond.

#### TOU-01 — Hotels / visitor cohorts

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for Hotels and visitor cohorts. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Visitors remain separate from permanent residents; events create bounded travel and spending; congestion and hotel demand respond.

#### TOU-02 — conventions / stadiums and clubs

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for conventions and stadiums and clubs. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Visitors remain separate from permanent residents; events create bounded travel and spending; congestion and hotel demand respond.

#### TOU-03 — event calendars / ticket pricing

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for event calendars and ticket pricing. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Visitors remain separate from permanent residents; events create bounded travel and spending; congestion and hotel demand respond.

#### TOU-04 — venue economics / seasonal peaks

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for venue economics and seasonal peaks. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Visitors remain separate from permanent residents; events create bounded travel and spending; congestion and hotel demand respond.

#### TOU-05 — destination accessibility / crowd management

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for destination accessibility and crowd management. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Visitors remain separate from permanent residents; events create bounded travel and spending; congestion and hotel demand respond.


### HIS — Historical evolution and technology (P2; Expansion)

Baseline: Long-run path dependence stated. Verify against current code and live PRs before implementation.

Target behavior: Historical start years; technology availability; infrastructure vintages; changing construction methods; vehicle transitions; demographic regimes; energy transitions; archival city history.

Domain acceptance: Era rules constrain available assets and technology; transitions migrate existing infrastructure without retroactive changes.

#### HIS-01 — Historical start years / technology availability

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for Historical start years and technology availability. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Era rules constrain available assets and technology; transitions migrate existing infrastructure without retroactive changes.

#### HIS-02 — infrastructure vintages / changing construction methods

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for infrastructure vintages and changing construction methods. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Era rules constrain available assets and technology; transitions migrate existing infrastructure without retroactive changes.

#### HIS-03 — vehicle transitions / demographic regimes

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for vehicle transitions and demographic regimes. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Era rules constrain available assets and technology; transitions migrate existing infrastructure without retroactive changes.

#### HIS-04 — energy transitions / archival city history

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for energy transitions and archival city history. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Era rules constrain available assets and technology; transitions migrate existing infrastructure without retroactive changes.


### PUB — Public realm and streetscape (P1; Expansion)

Baseline: Roads and zoning foundations. Verify against current code and live PRs before implementation.

Target behavior: Parks, plazas, pedestrian streets, tree canopy, benches, lighting, street vendors, waterfront access, playgrounds, accessibility, maintenance and public-space programming.

Domain acceptance: Public space has area, upkeep, access and capacity; amenities influence actual trip choices and neighborhood outcomes.

#### PUB-01 — Parks, plazas, pedestrian streets, tree canopy, benches, lighting, street vendors, waterfront access, playgrounds, accessibility, maintenance and public-space programming

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for Parks, plazas, pedestrian streets, tree canopy, benches, lighting, street vendors, waterfront access, playgrounds, accessibility, maintenance and public-space programming. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Public space has area, upkeep, access and capacity; amenities influence actual trip choices and neighborhood outcomes.


### MED — Media and civic information (P2; Expansion / 12)

Baseline: Future public opinion phase. Verify against current code and live PRs before implementation.

Target behavior: Newspapers, local broadcasters, public notices, investigative reporting, issue salience, transparency, competing editorial perspectives, crisis communication.

Domain acceptance: Reports reference actual simulation events; information diffusion influences opinion with uncertainty; no fabricated authoritative events.

#### MED-01 — Newspapers, local broadcasters, public notices, investigative reporting, issue salience, transparency, competing editorial perspectives, crisis communication

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for Newspapers, local broadcasters, public notices, investigative reporting, issue salience, transparency, competing editorial perspectives, crisis communication. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Reports reference actual simulation events; information diffusion influences opinion with uncertainty; no fabricated authoritative events.


### SUB — Underground infrastructure (P1; Expansion / 9/14)

Baseline: Hydrology and rail foundations. Verify against current code and live PRs before implementation.

Target behavior: Subsurface layers; utility corridors; metro tunnels; stations; underground parking; geological constraints; excavation spoil; groundwater and flooding; maintenance access.

Domain acceptance: Vertical clearance and ownership constraints validated; excavation costs and risks derive from geology; networks connect correctly.

#### SUB-01 — Subsurface layers / utility corridors

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for Subsurface layers and utility corridors. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Vertical clearance and ownership constraints validated; excavation costs and risks derive from geology; networks connect correctly.

#### SUB-02 — metro tunnels / stations

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for metro tunnels and stations. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Vertical clearance and ownership constraints validated; excavation costs and risks derive from geology; networks connect correctly.

#### SUB-03 — underground parking / geological constraints

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for underground parking and geological constraints. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Vertical clearance and ownership constraints validated; excavation costs and risks derive from geology; networks connect correctly.

#### SUB-04 — excavation spoil / groundwater and flooding

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for excavation spoil and groundwater and flooding. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Vertical clearance and ownership constraints validated; excavation costs and risks derive from geology; networks connect correctly.

#### SUB-05 — maintenance access

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for maintenance access. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Vertical clearance and ownership constraints validated; excavation costs and risks derive from geology; networks connect correctly.


### ENG — Prism native engine (P0; Cross-cutting)

Baseline: The game is written in Rust, in `engine/prism`. TypeScript was removed ([ADR 0005](adr/0005-retire-typescript.md)), so paths under `src/` in older entries are history. Verify against current code and live PRs before implementation.

Target behavior: Native projection parity per domain; save bridge; deterministic differential tests; native scheduling; profiling; ownership cutover proposals; fallback and migration; ABI contracts; native packaging.

Domain acceptance: Zero unexplained parity differences over seeded replays; explicit reviewed cutover; no dual authoritative writes; rollback path documented.

#### ENG-01 — Native projection parity per domain / save bridge

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for Native projection parity per domain and save bridge. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Zero unexplained parity differences over seeded replays; explicit reviewed cutover; no dual authoritative writes; rollback path documented.

#### ENG-02 — deterministic differential tests / native scheduling

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for deterministic differential tests and native scheduling. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Zero unexplained parity differences over seeded replays; explicit reviewed cutover; no dual authoritative writes; rollback path documented.

#### ENG-03 — profiling / ownership cutover proposals

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for profiling and ownership cutover proposals. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Zero unexplained parity differences over seeded replays; explicit reviewed cutover; no dual authoritative writes; rollback path documented.

#### ENG-04 — fallback and migration / ABI contracts

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for fallback and migration and ABI contracts. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Zero unexplained parity differences over seeded replays; explicit reviewed cutover; no dual authoritative writes; rollback path documented.

#### ENG-05 — native packaging

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for native packaging. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Zero unexplained parity differences over seeded replays; explicit reviewed cutover; no dual authoritative writes; rollback path documented.


### GFX — Rendering and visual technology (P0; Production)

Baseline: PixiJS/WebGL desktop path present. Verify against current code and live PRs before implementation.

Target behavior: Retained chunks; batching; instancing; texture atlases; culling; LOD; camera transitions; lighting/shadows; weather and seasons; water rendering; configurable depth of field; analytical overlays; GPU picking; interpolation; visual regression.

Domain acceptance: Rendering never mutates simulation; measured frame time and VRAM at representative scales; overlays preserve spatial detail.

#### GFX-01 — Retained chunks / batching

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for Retained chunks and batching. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Rendering never mutates simulation; measured frame time and VRAM at representative scales; overlays preserve spatial detail.

#### GFX-02 — instancing / texture atlases

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for instancing and texture atlases. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Rendering never mutates simulation; measured frame time and VRAM at representative scales; overlays preserve spatial detail.

#### GFX-03 — culling / LOD

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for culling and LOD. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Rendering never mutates simulation; measured frame time and VRAM at representative scales; overlays preserve spatial detail.

#### GFX-04 — camera transitions / lighting/shadows

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for camera transitions and lighting/shadows. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Rendering never mutates simulation; measured frame time and VRAM at representative scales; overlays preserve spatial detail.

#### GFX-05 — weather and seasons / water rendering

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for weather and seasons and water rendering. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Rendering never mutates simulation; measured frame time and VRAM at representative scales; overlays preserve spatial detail.

#### GFX-06 — configurable depth of field / analytical overlays

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for configurable depth of field and analytical overlays. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Rendering never mutates simulation; measured frame time and VRAM at representative scales; overlays preserve spatial detail.

#### GFX-07 — GPU picking / interpolation

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for GPU picking and interpolation. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Rendering never mutates simulation; measured frame time and VRAM at representative scales; overlays preserve spatial detail.

#### GFX-08 — visual regression

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for visual regression. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Rendering never mutates simulation; measured frame time and VRAM at representative scales; overlays preserve spatial detail.


### ART — Asset production and animation (P1; Production)

Baseline: Asset catalog and deterministic atlas pipeline present. Verify against current code and live PRs before implementation.

Target behavior: Building variants; vehicle fleets; street furniture; flora; terrain decals; modular facade kits; pedestrians; construction and emergency animations; asset metadata; licenses; automated atlas validation.

Domain acceptance: Every asset has source/license and bounds; variants fit footprints; readable at zoom; no oversized tracked binaries.

#### ART-01 — Building variants / vehicle fleets

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for Building variants and vehicle fleets. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Every asset has source/license and bounds; variants fit footprints; readable at zoom; no oversized tracked binaries.

#### ART-02 — street furniture / flora

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for street furniture and flora. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Every asset has source/license and bounds; variants fit footprints; readable at zoom; no oversized tracked binaries.

#### ART-03 — terrain decals / modular facade kits

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for terrain decals and modular facade kits. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Every asset has source/license and bounds; variants fit footprints; readable at zoom; no oversized tracked binaries.

#### ART-04 — pedestrians / construction and emergency animations

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for pedestrians and construction and emergency animations. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Every asset has source/license and bounds; variants fit footprints; readable at zoom; no oversized tracked binaries.

#### ART-05 — asset metadata / licenses

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for asset metadata and licenses. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Every asset has source/license and bounds; variants fit footprints; readable at zoom; no oversized tracked binaries.

#### ART-06 — automated atlas validation

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for automated atlas validation. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Every asset has source/license and bounds; variants fit footprints; readable at zoom; no oversized tracked binaries.


### AUD — Audio and music (P2; Production)

Baseline: No dedicated production roadmap. Verify against current code and live PRs before implementation.

Target behavior: Spatial ambience; traffic, rail, weather, construction and crowd layers; adaptive original music; audio priorities; virtualization; volume groups; subtitles and hearing accessibility.

Domain acceptance: Audio reacts to actual events and location; bounded voices; no gameplay state mutation; licensed/original assets.

#### AUD-01 — Spatial ambience / traffic, rail, weather, construction and crowd layers

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for Spatial ambience and traffic, rail, weather, construction and crowd layers. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Audio reacts to actual events and location; bounded voices; no gameplay state mutation; licensed/original assets.

#### AUD-02 — adaptive original music / audio priorities

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for adaptive original music and audio priorities. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Audio reacts to actual events and location; bounded voices; no gameplay state mutation; licensed/original assets.

#### AUD-03 — virtualization / volume groups

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for virtualization and volume groups. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Audio reacts to actual events and location; bounded voices; no gameplay state mutation; licensed/original assets.

#### AUD-04 — subtitles and hearing accessibility

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for subtitles and hearing accessibility. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Audio reacts to actual events and location; bounded voices; no gameplay state mutation; licensed/original assets.


### UX — Interface, controls and accessibility (P0; Production)

Baseline: HUD, inspector, docks and product vision present. Verify against current code and live PRs before implementation.

Target behavior: Workspace redesign; GIS overlays; command previews; undo where safe; planning tools; keyboard shortcuts; search; notifications; accessible contrast and patterns; scaling; reduced motion; tooltips; tutorials; localization-ready layouts.

Domain acceptance: Critical tasks keyboard-accessible; no color-only meaning; rejected commands explain reasons; UI reads immutable views.

#### UX-01 — Workspace redesign / GIS overlays

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for Workspace redesign and GIS overlays. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Critical tasks keyboard-accessible; no color-only meaning; rejected commands explain reasons; UI reads immutable views.

#### UX-02 — command previews / undo where safe

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for command previews and undo where safe. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Critical tasks keyboard-accessible; no color-only meaning; rejected commands explain reasons; UI reads immutable views.

#### UX-03 — planning tools / keyboard shortcuts

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for planning tools and keyboard shortcuts. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Critical tasks keyboard-accessible; no color-only meaning; rejected commands explain reasons; UI reads immutable views.

#### UX-04 — search / notifications

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for search and notifications. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Critical tasks keyboard-accessible; no color-only meaning; rejected commands explain reasons; UI reads immutable views.

#### UX-05 — accessible contrast and patterns / scaling

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for accessible contrast and patterns and scaling. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Critical tasks keyboard-accessible; no color-only meaning; rejected commands explain reasons; UI reads immutable views.

#### UX-06 — reduced motion / tooltips

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for reduced motion and tooltips. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Critical tasks keyboard-accessible; no color-only meaning; rejected commands explain reasons; UI reads immutable views.

#### UX-07 — tutorials / localization-ready layouts

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for tutorials and localization-ready layouts. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Critical tasks keyboard-accessible; no color-only meaning; rejected commands explain reasons; UI reads immutable views.


### GAM — Game modes and progression (P1; Production)

Baseline: Observe-diagnose-plan-operate loop defined. Verify against current code and live PRs before implementation.

Target behavior: Sandbox, campaign, historical scenarios, challenges, mayoral terms, achievement conditions, difficulty presets, onboarding, objective feedback, failure/recovery, save slots, scenario progression.

Domain acceptance: Objectives measure real outcomes; difficulty changes documented inputs; no arbitrary unlock that violates simulation rules.

#### GAM-01 — Sandbox, campaign, historical scenarios, challenges, mayoral terms, achievement conditions, difficulty presets, onboarding, objective feedback, failure/recovery, save slots, scenario progression

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for Sandbox, campaign, historical scenarios, challenges, mayoral terms, achievement conditions, difficulty presets, onboarding, objective feedback, failure/recovery, save slots, scenario progression. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Objectives measure real outcomes; difficulty changes documented inputs; no arbitrary unlock that violates simulation rules.


### PRF — Performance and reliability (P0; Production)

Baseline: Deterministic work-count budgets and verification gates present. Verify against current code and live PRs before implementation.

Target behavior: Benchmark fixtures; CPU/GPU profiling; memory and save budgets; spatial indexes; incremental recompute; parallel read-only jobs; deterministic reductions; soak tests; crash recovery; regression dashboards; minimum hardware tiers.

Domain acceptance: Publish reproducible benchmarks with hardware/build/seed; deterministic results across worker counts; no unbounded queues or memory growth.

#### PRF-01 — Benchmark fixtures / CPU/GPU profiling

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for Benchmark fixtures and CPU/GPU profiling. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Publish reproducible benchmarks with hardware/build/seed; deterministic results across worker counts; no unbounded queues or memory growth.

#### PRF-02 — memory and save budgets / spatial indexes

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for memory and save budgets and spatial indexes. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Publish reproducible benchmarks with hardware/build/seed; deterministic results across worker counts; no unbounded queues or memory growth.

#### PRF-03 — incremental recompute / parallel read-only jobs

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for incremental recompute and parallel read-only jobs. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Publish reproducible benchmarks with hardware/build/seed; deterministic results across worker counts; no unbounded queues or memory growth.

#### PRF-04 — deterministic reductions / soak tests

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for deterministic reductions and soak tests. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Publish reproducible benchmarks with hardware/build/seed; deterministic results across worker counts; no unbounded queues or memory growth.

#### PRF-05 — crash recovery / regression dashboards

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for crash recovery and regression dashboards. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Publish reproducible benchmarks with hardware/build/seed; deterministic results across worker counts; no unbounded queues or memory growth.

#### PRF-06 — minimum hardware tiers

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for minimum hardware tiers. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Publish reproducible benchmarks with hardware/build/seed; deterministic results across worker counts; no unbounded queues or memory growth.


### REL — Release, localization and distribution (P2; Production)

Baseline: Windows Electron packaging and CI documented. Verify against current code and live PRs before implementation.

Target behavior: Installer/update channel; signing; crash reporting opt-in; offline mode; save backups; localization; accessibility review; release notes; platform compatibility; Steam readiness; support tooling.

Domain acceptance: Clean install and upgrade preserve saves; offline play works; no telemetry without consent; reproducible packaged builds.

#### REL-01 — Installer/update channel / signing

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for Installer/update channel and signing. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Clean install and upgrade preserve saves; offline play works; no telemetry without consent; reproducible packaged builds.

#### REL-02 — crash reporting opt-in / offline mode

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for crash reporting opt-in and offline mode. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Clean install and upgrade preserve saves; offline play works; no telemetry without consent; reproducible packaged builds.

#### REL-03 — save backups / localization

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for save backups and localization. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Clean install and upgrade preserve saves; offline play works; no telemetry without consent; reproducible packaged builds.

#### REL-04 — accessibility review / release notes

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for accessibility review and release notes. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Clean install and upgrade preserve saves; offline play works; no telemetry without consent; reproducible packaged builds.

#### REL-05 — platform compatibility / Steam readiness

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for platform compatibility and Steam readiness. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Clean install and upgrade preserve saves; offline play works; no telemetry without consent; reproducible packaged builds.

#### REL-06 — support tooling

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for support tooling. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Clean install and upgrade preserve saves; offline play works; no telemetry without consent; reproducible packaged builds.


### MUL — Multiplayer and shared regions (P3; Expansion)

Baseline: Not established as current scope. Verify against current code and live PRs before implementation.

Target behavior: Optional cooperative regional governance; command synchronization; permissions; conflict arbitration; asynchronous turns; multiplayer saves; desync diagnosis; reconnect; abuse prevention.

Domain acceptance: Single-player remains unaffected; deterministic replay across peers; authenticated commands and explicit permissions; no hidden remote state.

#### MUL-01 — Optional cooperative regional governance / command synchronization

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for Optional cooperative regional governance and command synchronization. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Single-player remains unaffected; deterministic replay across peers; authenticated commands and explicit permissions; no hidden remote state.

#### MUL-02 — permissions / conflict arbitration

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for permissions and conflict arbitration. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Single-player remains unaffected; deterministic replay across peers; authenticated commands and explicit permissions; no hidden remote state.

#### MUL-03 — asynchronous turns / multiplayer saves

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for asynchronous turns and multiplayer saves. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Single-player remains unaffected; deterministic replay across peers; authenticated commands and explicit permissions; no hidden remote state.

#### MUL-04 — desync diagnosis / reconnect

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for desync diagnosis and reconnect. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Single-player remains unaffected; deterministic replay across peers; authenticated commands and explicit permissions; no hidden remote state.

#### MUL-05 — abuse prevention

- Design: identify existing authority and affected commands, entities, units, cadence, topology, constraints and dependency seams for abuse prevention. Preserve existing accepted behavior; document what is already present versus missing.
- Implement: model the causal inputs, bounded state transitions, observable outputs and failure/recovery paths for this slice; connect only through typed owner APIs. If persisted, allocate the next save version through the integrator and add migration, validation and rollback coverage. If presentation-only, prove no mutation.
- Player surface: expose actionable controls or a read-only view appropriate to the slice, with cost/capacity/status, reasons for rejection and downstream consequences; no placeholder controls or fabricated data.
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: Single-player remains unaffected; deterministic replay across peers; authenticated commands and explicit permissions; no hidden remote state.

## 5. Dependency and integration schedule

- Wave A (now): KRN, PRF, ENG parity work, UX/GFX read-only work; resolve acceptance evidence for TRN/CIV/ECO/REA. Reconcile all already implemented work before claiming new behavior.
- Wave B: HOU and PER authority transition, MOB missing modes, UTL remaining networks. Sequence PER P2 before P3–P5; reserve save versions centrally. UTL water → wastewater → stormwater → electricity → telecom, unless an approved design justifies independent nonconflicting slices.
- Wave C: ENV, GOV, FIN, BLD, LOG, EDU, HLT. ENV consumes UTL discharge and TRN emissions; GOV and FIN consume audited ledgers; BLD consumes REA permits, ECO labor and LOG materials; EDU/HLT integrate personhood only after its authority gates.
- Wave D: POL, LAW, SOC, INS, REG, IDN, INT, RES, RSK, MED. Elections require population/district and finance authority; regional flows require explicit boundaries; disasters require environment, utilities and civic response.
- Wave E: LIF, ARC, PUB, TOU, HIS, SUB and GAM content integrated progressively with Wave B–D capabilities. ART, AUD, UX, GFX and PRF run in parallel as long as they do not change simulation authority. MOD and REL mature alongside release gates. MUL is optional only after stable single-player replay, permission and networking design.
- These are dependency waves, not calendar commitments. A specific task may be reordered with documented dependency evidence. Do not claim a dependent task merely because its priority is high.

### Cross-system acceptance scenarios

1. Transit-oriented development: station capacity/access → land values → permits → finance → construction → occupancy → new trips → congestion → fare and tax receipts.
2. Industrial district shock: supplier disruption → freight delay → inventory shortages → prices and layoffs → household spending → fiscal consequences → alternative suppliers.
3. Water emergency: drought → supply shortfall → tariff/budget decisions → firm and household demand → wastewater/discharge → health and recovery.
4. Housing affordability: zoning and rates → project underwriting → completion → vacancy/rents → migration/displacement → commuting and public opinion.
5. Election cycle: budgets and service outcomes → issue preferences → turnout and election → council mandate → legal policy changes → subsequent outcomes.
6. Regional growth: intercity transport → migration and firms → infrastructure demand → shared regional governance and external balances.
7. Disaster: geographically exposed assets → emergency dispatch → evacuation and shelter → service restoration → insurance and reconstruction.
8. Long-run history: successive technologies, aging infrastructure, economic shocks and political decisions produce distinct city trajectories while replay remains deterministic.

Each scenario needs an authored seed, initial snapshot, ordered commands, assertions on conservation and causal direction, final hash, save/load continuation and a documented performance budget. Avoid asserting subjective outcomes or arbitrary exact ratios except for controlled fixtures.

## 6. Production acceptance and performance

Use existing verification commands and repository policy. Run focused RED/GREEN tests; `npm run verify:fast` required; `npm run verify` for build/assets; `npm run verify:full` for portable visual/browser acceptance where relevant; desktop smoke and native differential gates where relevant. Report actual command output and counts, including skipped tests and blockers. No weakened checks, fabricated passes or generated artifacts committed.

Proposed benchmark tiers (targets pending calibration, not achieved measurements): 10k, 100k, 500k and 1m residents; record map area, network size, population representation, hardware, build hash, seed, tick cadence, p50/p95 tick and frame times, peak RSS/VRAM, save size and load latency. Reference desktop tier should target 60 FPS at normal play and configurable 120 Hz presentation where hardware permits; simulation throughput independent of render refresh. Establish budgets with measured baselines before imposing regression thresholds; deterministic work-count guards remain mandatory. Native migration must demonstrate parity and meaningful measured benefit.

Release gates: reproducible build; clean install/upgrade and rollback; save migration matrix; long soak; scenario completion; accessibility review; asset licensing; localization readiness; documented minimum hardware; known issues triage; no critical conservation, corruption or crash defects.

## 7. Documentation governance

This file replaces the duplicate wiki roadmap as product scope/claim authority. README is a concise entry point; wiki status and known-debt pages are pointers or verified current summaries, not parallel roadmaps. AGENTS.md carries mandatory process. Technical architecture, save format, ADRs and verification evidence remain separate authorities. Historical design/audit records are dated evidence, not live status; retain them unless demonstrably redundant, unreferenced and explicitly reviewed for deletion. Remove stale assertions from current-facing docs instead of deleting migration evidence. Update this register and affected technical documents in every relevant PR; avoid mass formatting and rewriting historical records.

## 8. Claim history (append-only)

| Task ID | PIN | Agent | Claimed UTC | Released/completed UTC | Outcome | Evidence |
| --- | --- | --- | --- | --- | --- | --- |

No claims initialized by this specification. Existing PRs require explicit reconciliation before any overlapping claim.

| KRN-03 | 64455 | Zonko | 2026-12-16T16:18:23Z | 2026-12-16T17:03:40Z | DONE: scoped Save V27 corruption and atomic failed-load continuation suite; no runtime or schema change | [#263](https://github.com/danielmartinez-maker/Civic-Foundry/pull/263), `fe8f1ed3c4f56802da323445601b96100b5b9ef7` |
| ANA-03 | 25959 | Zonko | 2026-12-16T17:53:12Z | 2026-12-16T18:16:56Z | DONE: scoped read-only project appraisal, break-even, and combined downside in the building inspector; no simulation or save schema change | [#285](https://github.com/danielmartinez-maker/Civic-Foundry/pull/285), `5951c2e8ec7f1268fa9f2b01b78bc6e92bbbd28d` |
| ANA-04 | 43025 | Zonko | 2026-12-16T18:25:42.930Z | 2026-12-16T18:53:53.402Z | DONE: scoped read-only housing comparison, existing spatial overlays retained, no simulation or save changes | [#288](https://github.com/danielmartinez-maker/Civic-Foundry/pull/288), `09570691a6294361b2649b89b20ac317bac10178` |
| ANA-05 | 37773 | Codex-GPT-6 | 2026-12-16T19:03:53Z | 2026-12-16T19:15:44Z | COMPLETED bounded parcel frontage diagnostic slice; remaining ANA-05 work returned to AVAILABLE | [#293](https://github.com/danielmartinez-maker/Civic-Foundry/pull/293), `9c4ae1973b45a802cd4b33f5708dda639cb3603b`; focused 10 passed; verify:fast 1255 passed, 1 skipped; GitHub acceptance, Windows packaging, native MSVC and Clang checks passed. No save changes. |
| WLD-01 | 35458 | Codex-GPT-6 | 2026-12-16T19:08:04Z | 2026-12-16T19:21:49Z | COMPLETED bounded hydrology argument-limit fix; remaining WLD-01 work returned to AVAILABLE | [#294](https://github.com/danielmartinez-maker/Civic-Foundry/pull/294), `b962f79a9dc7e30724bf43444b90632be8b4cf0f`; focused 5 passed; verify:fast 1254 passed, 0 failed, 1 skipped; build and four GitHub checks passed; no save changes. |
| WLD-01 | 56588 | Codex-GPT-6 | 2026-12-16T19:35:37Z | 2026-12-16T19:47:48Z | COMPLETED bounded terrain and legacy projection argument-limit fix; remaining WLD-01 work returned to AVAILABLE | [#300](https://github.com/danielmartinez-maker/Civic-Foundry/pull/300), `acf8a8663bb28891a631c55069c6eb8d4e01d996`; focused 9 passed; verify:fast 1258 passed, 0 failed, 1 skipped; GitHub acceptance, Windows packaging, native MSVC and Clang checks passed. Local build lacked Pillow and Playwright; no save changes. |
| WLD-01 | 51645 | Codex-GPT-6 | 2026-12-16T19:53:57Z | 2026-12-16T20:07:43Z | COMPLETED bounded channel proximity scaling; remaining WLD-01 work returned to AVAILABLE | [#304](https://github.com/danielmartinez-maker/Civic-Foundry/pull/304), `3075c680c85081a53face629a3206f0654a48bd1`; focused 6 passed, 1 optional benchmark skipped; verify:fast 1261 passed, 0 failed, 2 skipped; GitHub acceptance, Windows package, native MSVC and Clang checks passed. Local build lacked Pillow and Playwright; no save changes. |
| WLD-01 | 56606 | Codex-GPT-6 | 2026-12-16T20:10:45Z | 2026-12-16T20:21:44Z | COMPLETED bounded watershed summary aggregation; remaining WLD-01 work returned to AVAILABLE | [#309](https://github.com/danielmartinez-maker/Civic-Foundry/pull/309), `dec09733d2f2652bf6386abfbb4e9dd0cb3e1eb2`; focused 7 passed, 2 optional diagnostics skipped; verify:fast 1262 passed, 0 failed, 3 skipped; GitHub acceptance, Windows package, native MSVC and Clang checks passed. Local build lacked Pillow and Playwright; no save changes. |
| WLD-01 | 17325 | Codex-GPT-6 | 2026-12-16T20:26:24Z | 2026-12-16T23:39:42Z | COMPLETED deterministic drainage queue scaling; remaining WLD-01 work returned to AVAILABLE | [#347](https://github.com/danielmartinez-maker/Civic-Foundry/pull/347), `273b1de0ae8230babb3e9d0b61f237d14e70336d`; focused 6 passed, 1 optional diagnostic skipped; verify:fast 1327 passed, 0 failed, 4 skipped; GitHub acceptance, Windows package, native MSVC and Clang checks passed. Local build lacked Pillow and Playwright; no save changes. |
| WLD-01 | 85488 | Codex-GPT-6 | 2026-12-17T00:31:50Z | 2026-12-17T00:42:35Z | COMPLETED deterministic design-storm routing scaling; remaining WLD-01 work returned to AVAILABLE | [#351](https://github.com/danielmartinez-maker/Civic-Foundry/pull/351), `77d7dec84c53988668928f83b7731ff22479eddf`; focused 5 passed, 1 optional diagnostic skipped; verify:fast 1338 passed, 0 failed, 5 skipped; GitHub Windows package, native MSVC and Clang checks passed; non-required acceptance pending at merge. Local build lacked Pillow and Playwright; no save changes. |
| WLD-01 | 59805 | Zonko | 2026-12-17T03:58:24Z | 2026-12-17T05:39:00Z | COMPLETED the expanded coastal starter region and outside road slice; remaining WLD-01 work AVAILABLE | [#362](https://github.com/danielmartinez-maker/Civic-Foundry/pull/362) merged `d05ae11a01b8c83d638c85ca7053d18c935ac3ba`. 120 × 72 tiles, 145 starter roads, two routable gateways and a Connections control. Four focused tests, complete portable browser suite, exact PR [CI](https://github.com/danielmartinez-maker/Civic-Foundry/actions/runs/49981562220) and [Windows smoke](https://github.com/danielmartinez-maker/Civic-Foundry/actions/runs/49981562222) passed. Existing dimensions and Save V29 unchanged. |
| TRN-07 | 44315 | Zonko | 2026-12-16T19:05:36.273Z | 2026-12-16T19:47:46.307Z | COMPLETED bounded transit stop walking access map (GPU and Canvas); remaining journey-level accessibility returned to AVAILABLE | [#299](https://github.com/danielmartinez-maker/Civic-Foundry/pull/299), `f3936a7a3e14c99b6b3e7700349558cd73edc125`; focused 20 passed; verify:fast 1258 passed, 0 failed, 1 native-addon skip; build and real Chromium 1600x1000/1024x650 passed; CI 49886982556 and Windows packaged smoke/upload 49886982860 passed. No routing-rule or save changes. |
| CIV-04 | 15424 | Zonko | 2026-12-16T20:08:05.258Z | 2026-12-16T20:31:40.526Z | COMPLETED bounded simulated ambulance triage and healthcare insight; recycling markets remain AVAILABLE | [#310](https://github.com/danielmartinez-maker/Civic-Foundry/pull/310), `583acde7caf7ab88a9505f7a36225a81747d1516`; focused 63 passed; verify:fast 1266 passed, 0 failed, 2 configured skips; production build, Chromium 1600x1000 and 1024x650, exact CI 49895857802 and Windows package/smoke/upload 49895857582 passed. No save schema changes. |
| TRN-01 | 79583 | Zonko | 2026-12-16T20:33:45.035Z | 2026-12-16T20:52:09.270Z | DONE: traffic and wetness pavement wear, crash-risk coupling, paid repair, and Save V28; no separate climate or route-speed model | [#316](https://github.com/danielmartinez-maker/Civic-Foundry/pull/316), `91cc09d174af3f8609b78901eaf0b40c0bdea9e7`; verify:fast 1273 passed, 0 failed, 3 configured skips; Windows CI and Chromium acceptance passed. |
| MOB-06 | 76969 | Zonko / Sol Mobility | 2026-12-16T20:54:14.470Z | 2026-12-16T21:10:04.284Z | COMPLETED bounded connection-window and dispatch-inspection slice; remaining timed-hold, timetable planning, and depot/crew optimization work returned to AVAILABLE | [#324](https://github.com/danielmartinez-maker/Civic-Foundry/pull/324), `e7455e9b16470f623c10e789c634c2756e60f152`; 128 focused tests passed; verify:fast 1279 passed, 0 failed, 3 configured skips; Chromium stop/depot map and keyboard line inspection at 1600x1000 and 1024x650; exact CI 49904374902 and Windows packaged app 49904375029 passed; no save schema change. |
| REA-01 | 31847 | Zonko-Sol-Housing | 2026-12-16T20:56:58.440Z | 2026-12-16T21:18:46.878Z | COMPLETED bounded physical construction-delay, capital hold and finance calendar slice; formal residential lease contracts remain AVAILABLE | [#329](https://github.com/danielmartinez-maker/Civic-Foundry/pull/329), `b661da05a71482ab9d915ad449e53667c18f6e78`; six focused cases passed on the verified main merge tree; exact-source verify:fast 1285 passed, 0 failed, 3 configured skips; cloud Chromium Phase 7 with save/reload at 1680×1050 and 1024×650; exact CI 49906196802 (production build, portable browser/visual, native Clang/MSVC) and Windows packaged smoke/upload 49906196798 passed. No new save fields. |
| CIV-02 | 48979 | Zonko / Sol Civic | 2026-12-16T20:52:40.287Z | 2026-12-16T21:20:57.031Z | COMPLETED scoped capital renewal with treasury-backed building overhaul and fleet replacement, quote and rollback guards, maintained crews/jobs and Save V28 continuity. Service districts remain AVAILABLE. | [#326](https://github.com/danielmartinez-maker/Civic-Foundry/pull/326), `5ff6fa6fb52a4ed82595a8f5c2bf68d2de907ac3`; 74 focused service tests; refreshed verify:fast 1,286 passed, 0 failed, 3 configured skips; refreshed production build and CIV-02/MOB-06 Chromium at 1600×1000 and 1024×650; exact CI [49905901250](https://github.com/danielmartinez-maker/Civic-Foundry/actions/runs/49905901250) and Windows packaging/smoke [49905901323](https://github.com/danielmartinez-maker/Civic-Foundry/actions/runs/49905901323) passed. Accepted main tree matched the 242-test candidate exactly; 7 CIV-02 checks reran on that tree. No save changes. |
| ENV-01 | 78465 | Zonko-Sol-World | 2026-12-16T20:57:41.388Z | 2026-12-16T21:26:59.414Z | DONE: seasonal heat and cooling power; long-horizon forcing remains AVAILABLE in ENV-07 | [#328](https://github.com/danielmartinez-maker/Civic-Foundry/pull/328), merged `196cbc9041f4cf50222223aeae9a7f8be9fdfb51`; exact [CI 49907535243](https://github.com/danielmartinez-maker/Civic-Foundry/actions/runs/49907535243) 1297 passed / 0 failed / 3 configured skips and both native jobs, [Windows 49907535215](https://github.com/danielmartinez-maker/Civic-Foundry/actions/runs/49907535215) package/smoke/upload passed; 108 combined tests and 12 focused tests on main; production build and Chromium 1600×1000/1024×650 with exact V28 continuation. No save schema changes. |
| URB-02 | 94542 | Nyx | 2026-12-16T20:36:29Z | 2026-12-16T21:49:02Z | COMPLETED bounded parking-controls slice; easements remain AVAILABLE | Claim [#315](https://github.com/danielmartinez-maker/Civic-Foundry/pull/315); implementation [#337](https://github.com/danielmartinez-maker/Civic-Foundry/pull/337) merged `ac2aedf751c8da60eb9afec2c1c3cdbcb7c77a29` (superseded #334 closed: aged snapshot merge-base conflicted in the register); 49 focused urban-fabric tests passed; typecheck and typecheck:tests passed; lint 0 errors; verify:fast 1,292 passed, 0 failed, 3 skipped; GitHub CI acceptance, native Clang/MSVC and Windows x64 package passed. Derived only, no save fields or version change. |
| ECO-03 | 55565 | Zonko / Sol Economy | 2026-12-16T20:55:51.851Z | 2026-12-16T21:34:14.688Z | COMPLETED bounded operating-cycle settlement, business exit, re-letting and Economy diagnostics; inventory spoilage remains AVAILABLE | [#330](https://github.com/danielmartinez-maker/Civic-Foundry/pull/330), `2092dc801129c726d0b6f8b817d1db8686bb1291`; exact merged tree `0be3cde9113790333dba1305ac757e0b5756a88d`; 8 focused passed, verify:fast 1310 passed, 0 failed, 3 configured skips; full build and Chromium at 1600x1000/1024x650 passed; [acceptance, native MSVC and Clang](https://github.com/danielmartinez-maker/Civic-Foundry/actions/runs/49909247118) and [Windows package and smoke](https://github.com/danielmartinez-maker/Civic-Foundry/actions/runs/49909246954) passed. Save V28 replay exact; no save schema change. |
| TRN-07 | 20234 | Zonko | 2026-12-16T21:57:16.181Z | 2026-12-16T22:09:00.881Z | COMPLETED bounded stop-to-stop itinerary and Inspector slice; parcel and step-free analysis remains AVAILABLE | [#341](https://github.com/danielmartinez-maker/Civic-Foundry/pull/341) merged `33edbc88859888360d4b102ba15f7413c291c905`; 19 focused tests, 1,325 fast tests passed with 3 configured skips, clean eight-atlas build, two-width keyboard and read-only save browser smoke, exact [hosted CI](https://github.com/danielmartinez-maker/Civic-Foundry/actions/runs/49915880389) and [Windows packaged-app smoke](https://github.com/danielmartinez-maker/Civic-Foundry/actions/runs/49915880176) passed. Derived only; no save impact. |
| ART-01 | 45856 | Zonko | 2026-12-16T22:16:01.282Z | 2026-12-16T22:29:22.615Z | COMPLETED bounded Blender municipal fleet atlas slice; buildings and other families remain AVAILABLE | [#344](https://github.com/danielmartinez-maker/Civic-Foundry/pull/344) merged `9d74edd7d1d7331c4489f241f3479d4b6e640815`; 1326 passed, 0 failed, 3 configured skips in exact [CI 49919386962](https://github.com/danielmartinez-maker/Civic-Foundry/actions/runs/49919386962); nine local policy tests and nine browser visual scenes; eight source contracts and atlases; exact [Windows package and smoke](https://github.com/danielmartinez-maker/Civic-Foundry/actions/runs/49919386774) passed. Exactly 36 vehicle slots updated; seven other atlases unchanged. No save changes. |
| ART-04 | 90662 | Zonko runtime animation | 2026-12-17T03:42:55Z | 2026-12-17T03:56:11Z | COMPLETED bounded municipal 60 Hz light cue integration; unimplemented ART-04 work remains AVAILABLE | [#358](https://github.com/danielmartinez-maker/Civic-Foundry/pull/358) merged `acf087263275814b17f2e2d348fdef64ccfeb3d4`; verified on main. Focused 17 passed, verify:fast 1358 passed / 0 failed / 5 configured skips; eight-atlas build, two WebGL viewport smokes, actual Blender lamp timing confirmed. Exact [CI 49970879275](https://github.com/danielmartinez-maker/Civic-Foundry/actions/runs/49970879275) and [Windows 49970879300](https://github.com/danielmartinez-maker/Civic-Foundry/actions/runs/49970879300) green; no state or save change. |
| ART-01 | 44024 | Zonko | 2026-12-17T03:43:04Z | 2026-12-17T05:00:00Z | COMPLETED bounded Blender fleet, road-detail and building runtime slice; remaining ART-01 work AVAILABLE | [#359](https://github.com/danielmartinez-maker/Civic-Foundry/pull/359) merged `937b30ce8d57e9893d3f5d6e0ac312510ad0e2e3`. Exact main [CI](https://github.com/danielmartinez-maker/Civic-Foundry/actions/runs/49973039234) and [Windows smoke and artifact](https://github.com/danielmartinez-maker/Civic-Foundry/actions/runs/49973039227) passed. 320 mapped vehicle frame slots, 192 road detail slots, 10 building slots and time-preserving 60 Hz surface vehicle playback; no authoritative state or save change. |
| ART-02 | 56246 | Zonko | 2026-12-17T17:03:45Z | 2026-12-17T18:10:57Z | COMPLETED bounded slice; ART-02 remains AVAILABLE for omitted scope. | Claim [#375](https://github.com/danielmartinez-maker/Civic-Foundry/pull/375); implementation [#376](https://github.com/danielmartinez-maker/Civic-Foundry/pull/376) merged [`e47c9a8b8`](https://github.com/danielmartinez-maker/Civic-Foundry/commit/e47c9a8b86730bc2057679be6951829b02ea26a6). 34 focused; 1,381 fast tests passed, 5 configured skips; original flora preserved; deterministic roadside placement. Packaged with park scenery in Windows run 50119204404. Save format unchanged. |
| PUB-01 | 21398 | Zonko | 2026-12-17T17:27:15Z | 2026-12-17T18:10:57Z | COMPLETED bounded slice; PUB-01 remains AVAILABLE for omitted scope. | Claim [#377](https://github.com/danielmartinez-maker/Civic-Foundry/pull/377); implementation [#378](https://github.com/danielmartinez-maker/Civic-Foundry/pull/378) merged [`ce343088f`](https://github.com/danielmartinez-maker/Civic-Foundry/commit/ce343088fe5c0d45d54e6af1d0bc88c1b1d22076). 37 focused; 1,384 fast tests passed, 5 configured skips; 20 starter placements, two Chromium viewports, all original GPU acceptance tests, native CI 50119204273 and Windows smoke 50119204404 passed. Save format unchanged. |
| MOB-04 | 71622 | Zonko | 2026-12-17T17:46:44Z | 2026-12-17T18:10:57Z | COMPLETED bounded slice; MOB-04 remains AVAILABLE for omitted scope. | Claim [#379](https://github.com/danielmartinez-maker/Civic-Foundry/pull/379); implementation [#380](https://github.com/danielmartinez-maker/Civic-Foundry/pull/380) merged [`de2249fa2`](https://github.com/danielmartinez-maker/Civic-Foundry/commit/de2249fa25be7098c9f79a0845e22d5519c38baa). 13 focused; 1,382 fast tests passed, 5 configured skips; 50 combined focused tests with parks; exact Chromium route/rejection at two sizes; CI 50121298385 and Windows smoke 50121298577 passed. Save format unchanged. |
| KRN-04 | 16935 | Zonko-Sol Replay | 2026-12-17T18:04:11Z | 2026-12-17T19:01:17Z | COMPLETED bounded slice; KRN-04 remains AVAILABLE for omitted scope. | Claim [#382](https://github.com/danielmartinez-maker/Civic-Foundry/pull/382); implementation [#388](https://github.com/danielmartinez-maker/Civic-Foundry/pull/388). Bounded replay and rollback audit; seed 314 preserved 27 checkpoints and two Save V29 round trips across 4,000 ticks. Integrated by [#394](https://github.com/danielmartinez-maker/Civic-Foundry/pull/394) at [`9298b2b3e`](https://github.com/danielmartinez-maker/Civic-Foundry/commit/9298b2b3e34d2f04715a2d3ef43af985f47f0f05); verify:fast 1,407 passed, 0 failed, 5 configured skips; [main CI/native](https://github.com/danielmartinez-maker/Civic-Foundry/actions/runs/50131846757) and [Windows package smoke](https://github.com/danielmartinez-maker/Civic-Foundry/actions/runs/50131846812) passed. [Windows package](https://github.com/danielmartinez-maker/Civic-Foundry/actions/runs/50131846812/artifacts/17152568067). Save V29 unchanged. |
| CIV-05 | 98802 | Zonko-Sol-Civic | 2026-12-17T18:04:30Z | 2026-12-17T19:01:17Z | COMPLETED bounded slice; CIV-05 remains AVAILABLE for omitted scope. | Claim [#383](https://github.com/danielmartinez-maker/Civic-Foundry/pull/383); implementation [#389](https://github.com/danielmartinez-maker/Civic-Foundry/pull/389). Landfill closure-readiness layer reports queued and deposited waste and alternate depot headroom; both Chromium sizes passed. Integrated by [#394](https://github.com/danielmartinez-maker/Civic-Foundry/pull/394) at [`9298b2b3e`](https://github.com/danielmartinez-maker/Civic-Foundry/commit/9298b2b3e34d2f04715a2d3ef43af985f47f0f05); verify:fast 1,407 passed, 0 failed, 5 configured skips; [main CI/native](https://github.com/danielmartinez-maker/Civic-Foundry/actions/runs/50131846757) and [Windows package smoke](https://github.com/danielmartinez-maker/Civic-Foundry/actions/runs/50131846812) passed. [Windows package](https://github.com/danielmartinez-maker/Civic-Foundry/actions/runs/50131846812/artifacts/17152568067). Save V29 unchanged. |
| UTL-03 | 58664 | Zonko-Sol-Water | 2026-12-17T18:04:23.108Z | 2026-12-17T19:01:17Z | COMPLETED bounded slice; UTL-03 remains AVAILABLE for omitted scope. | Claim [#381](https://github.com/danielmartinez-maker/Civic-Foundry/pull/381); implementation [#390](https://github.com/danielmartinez-maker/Civic-Foundry/pull/390). Mapped water intakes share deterministic source caps, with high-lift pumping and actual versus rated output; both intake and backup browser checks passed. Integrated by [#394](https://github.com/danielmartinez-maker/Civic-Foundry/pull/394) at [`9298b2b3e`](https://github.com/danielmartinez-maker/Civic-Foundry/commit/9298b2b3e34d2f04715a2d3ef43af985f47f0f05); verify:fast 1,407 passed, 0 failed, 5 configured skips; [main CI/native](https://github.com/danielmartinez-maker/Civic-Foundry/actions/runs/50131846757) and [Windows package smoke](https://github.com/danielmartinez-maker/Civic-Foundry/actions/runs/50131846812) passed. [Windows package](https://github.com/danielmartinez-maker/Civic-Foundry/actions/runs/50131846812/artifacts/17152568067). Save V29 unchanged. |
| ART-03 | 20238 | Zonko-Sol-TerrainArt | 2026-12-17T18:05:08.235Z | 2026-12-17T19:01:17Z | COMPLETED bounded slice; ART-03 remains AVAILABLE for omitted scope. | Claim [#384](https://github.com/danielmartinez-maker/Civic-Foundry/pull/384); implementation [#391](https://github.com/danielmartinez-maker/Civic-Foundry/pull/391). 18 Blender-derived meadow, forest and rock decals in the live terrain atlas; eight atlases and both browser sizes verified. Integrated by [#394](https://github.com/danielmartinez-maker/Civic-Foundry/pull/394) at [`9298b2b3e`](https://github.com/danielmartinez-maker/Civic-Foundry/commit/9298b2b3e34d2f04715a2d3ef43af985f47f0f05); verify:fast 1,407 passed, 0 failed, 5 configured skips; [main CI/native](https://github.com/danielmartinez-maker/Civic-Foundry/actions/runs/50131846757) and [Windows package smoke](https://github.com/danielmartinez-maker/Civic-Foundry/actions/runs/50131846812) passed. [Windows package](https://github.com/danielmartinez-maker/Civic-Foundry/actions/runs/50131846812/artifacts/17152568067). Save V29 unchanged. |
| ENV-07 | 90213 | Zonko-Sol-Climate | 2026-12-17T18:05:46Z | 2026-12-17T19:01:17Z | COMPLETED bounded slice; ENV-07 remains AVAILABLE for omitted scope. | Claim [#386](https://github.com/danielmartinez-maker/Civic-Foundry/pull/386); implementation [#392](https://github.com/danielmartinez-maker/Civic-Foundry/pull/392). City drawer compares illustrative warming and cooling load at current land cover; both browser sizes passed without save mutations. Integrated by [#394](https://github.com/danielmartinez-maker/Civic-Foundry/pull/394) at [`9298b2b3e`](https://github.com/danielmartinez-maker/Civic-Foundry/commit/9298b2b3e34d2f04715a2d3ef43af985f47f0f05); verify:fast 1,407 passed, 0 failed, 5 configured skips; [main CI/native](https://github.com/danielmartinez-maker/Civic-Foundry/actions/runs/50131846757) and [Windows package smoke](https://github.com/danielmartinez-maker/Civic-Foundry/actions/runs/50131846812) passed. [Windows package](https://github.com/danielmartinez-maker/Civic-Foundry/actions/runs/50131846812/artifacts/17152568067). Save V29 unchanged. |
| GFX-04 | 92423 | Zonko-Sol-Camera | 2026-12-17T18:05:19Z | 2026-12-17T19:01:17Z | COMPLETED bounded slice; GFX-04 remains AVAILABLE for omitted scope. | Claim [#385](https://github.com/danielmartinez-maker/Civic-Foundry/pull/385); implementation [#393](https://github.com/danielmartinez-maker/Civic-Foundry/pull/393). Home and Connections ease with cancellation and reduced-motion snap; instant focus preserved, both viewport sizes and portable acceptance passed. Integrated by [#394](https://github.com/danielmartinez-maker/Civic-Foundry/pull/394) at [`9298b2b3e`](https://github.com/danielmartinez-maker/Civic-Foundry/commit/9298b2b3e34d2f04715a2d3ef43af985f47f0f05); verify:fast 1,407 passed, 0 failed, 5 configured skips; [main CI/native](https://github.com/danielmartinez-maker/Civic-Foundry/actions/runs/50131846757) and [Windows package smoke](https://github.com/danielmartinez-maker/Civic-Foundry/actions/runs/50131846812) passed. [Windows package](https://github.com/danielmartinez-maker/Civic-Foundry/actions/runs/50131846812/artifacts/17152568067). Save V29 unchanged. |
| ART-04 | 63309 | Codex | 2026-12-17T19:40:41.680Z | 2026-12-17T19:49:46Z | COMPLETED Blender tower cranes and hoists. Remaining ART-04 work AVAILABLE. | Claim [#399](https://github.com/danielmartinez-maker/Civic-Foundry/pull/399), [#400](https://github.com/danielmartinez-maker/Civic-Foundry/pull/400) merged 8ae02cdc30be0cc28d162853fefd3be9844c874d. Blender 5.3 loop and 40 frames verified. Three focused tests passed. verify:fast 1409 passed, 0 failed, 5 skipped. assets:check and build passed for eight atlases. Chromium 1440x900 and 1280x720 verified movement, pause, reduced motion and removal. Save V29 unchanged. |
| ART-04 | 19793 | Codex | 2026-12-17T20:07:01.226Z | 2026-12-17T20:15:48Z | COMPLETED ambient pedestrians and cyclists. Remaining ART-04 work AVAILABLE. | Claim [#402](https://github.com/danielmartinez-maker/Civic-Foundry/pull/402), [#404](https://github.com/danielmartinez-maker/Civic-Foundry/pull/404) merged 6b9f5898e28a5e3394a134f6e97fa9df166bde07. Blender 5.3, 240 frames, 43 focused tests passed. verify:fast 1413 passed, 0 failed, 5 skipped. Eight atlases validated and built. Chromium verified movement, depth, four headings, pause, reduced motion, zoom, viewport culling and removal at 1440x900 and after resize to 1280x720. Save V29 unchanged. |
| ART-04 | 61961 | Codex | 2026-12-17T20:20:38.410Z | 2026-12-17T20:28:11Z | COMPLETED bounded slice. Remaining work AVAILABLE. | Journey tracking and crossings merged in #408 at 36e0d52038d660717608c71aa599ad385238deb1. Claim #406. 80 focused tests, verify:fast 1416 passed, 0 failed, 5 skipped. Eight atlas build and Chromium signal crossing, journey tracking and arrival passed. Save V29 unchanged. |
| UX-03 | 10291 | Codex | 2026-12-17T20:28:47.120Z | 2026-12-17T20:35:22Z | COMPLETED bounded slice. Remaining work AVAILABLE. | Area zoning merged in #411 at 38450648888488116249e9d47fd6aa7a00521a37. Claim #410. Area zoning preview and commit, keyboard and cancellation. 30 focused passed, verify:fast 1418 passed, 0 failed, 5 skipped. Production build, Chromium rotated zoning, map edge and save/load smoke passed. Save V29 unchanged. |
| ART-04 | 78311 | Codex | 2026-12-17T20:39:30.811Z | 2026-12-17T20:46:07.880Z | COMPLETED runtime animation integration. Remaining ART-04 work AVAILABLE. | Claim #413, #414 merged f269223cf4afdbf6181f3fc7f07a153aa93150d5. verify:fast 1419 passed, 0 failed, 5 skipped. Build and assets:check passed. Chromium verified 2150 GPU frames across 8 atlases, 9 scenes, signal changes, journeys, street figures and hoists. Save V29 unchanged. |
| ART-03 | 56427 | Zonko-Astra-Facades | 2026-12-17T20:12:46Z | 2026-12-17T21:00:09Z | COMPLETED bounded slice; ART-03 remains AVAILABLE for additional variants. | Claim [#403](https://github.com/danielmartinez-maker/Civic-Foundry/pull/403); implementation [#407](https://github.com/danielmartinez-maker/Civic-Foundry/pull/407) merged [`f74b9a132`](https://github.com/danielmartinez-maker/Civic-Foundry/commit/f74b9a13282eb2a585e88a97cfa9646d00cf82ce). Six Blender facades across walk-ups, shops and workshops ship in stable slots; 16 focused tests and two WebGL viewports, four orientations, identical saves and retained sprite counts, other seven atlas PNGs unchanged. [Main CI/native](https://github.com/danielmartinez-maker/Civic-Foundry/actions/runs/50155125528): 1,420 fast passes, zero failures, 5 configured skips; [Windows package and launch smoke](https://github.com/danielmartinez-maker/Civic-Foundry/actions/runs/50155125659), [artifact](https://github.com/danielmartinez-maker/Civic-Foundry/actions/runs/50155125659/artifacts/17164251389). Another 14 editable designs remain source-only. No save, simulation or runtime drawing changes. |
| BUG-01 | 36767 | Zonko-Sol-Integrity | 2026-12-17T21:35:58Z | 2026-12-17T22:37:09Z | COMPLETED six exact issue fixes. | Claim [#454](https://github.com/danielmartinez-maker/Civic-Foundry/pull/454); fixes [#462](https://github.com/danielmartinez-maker/Civic-Foundry/pull/462) merged at [`3a05cde2a`](https://github.com/danielmartinez-maker/Civic-Foundry/commit/3a05cde2a187cc5749b0d46c732139d1c7e9c9a1); verified closed issues [#422](https://github.com/danielmartinez-maker/Civic-Foundry/issues/422), [#424](https://github.com/danielmartinez-maker/Civic-Foundry/issues/424), [#432](https://github.com/danielmartinez-maker/Civic-Foundry/issues/432), [#433](https://github.com/danielmartinez-maker/Civic-Foundry/issues/433), [#438](https://github.com/danielmartinez-maker/Civic-Foundry/issues/438), [#439](https://github.com/danielmartinez-maker/Civic-Foundry/issues/439). Final combined main [`8b1cb2f11`](https://github.com/danielmartinez-maker/Civic-Foundry/commit/8b1cb2f115bd5f62b6d20015a0c92f918e4202d6): [CI/native](https://github.com/danielmartinez-maker/Civic-Foundry/actions/runs/50173344699), 1,456 fast passed, 0 failed, 5 configured skips; [Windows packaged launch](https://github.com/danielmartinez-maker/Civic-Foundry/actions/runs/50173344884), [artifact](https://github.com/danielmartinez-maker/Civic-Foundry/actions/runs/50173344884/artifacts/17171509862). |
| BUG-02 | 20509 | Zonko-Sol-Services | 2026-12-17T21:36:17Z | 2026-12-17T22:37:09Z | COMPLETED six exact issue fixes. | Claim [#455](https://github.com/danielmartinez-maker/Civic-Foundry/pull/455); fixes [#465](https://github.com/danielmartinez-maker/Civic-Foundry/pull/465) merged at [`eae1c3fb4`](https://github.com/danielmartinez-maker/Civic-Foundry/commit/eae1c3fb43601868c87e805b0df2047e39626f2f); verified closed issues [#417](https://github.com/danielmartinez-maker/Civic-Foundry/issues/417), [#425](https://github.com/danielmartinez-maker/Civic-Foundry/issues/425), [#427](https://github.com/danielmartinez-maker/Civic-Foundry/issues/427), [#428](https://github.com/danielmartinez-maker/Civic-Foundry/issues/428), [#434](https://github.com/danielmartinez-maker/Civic-Foundry/issues/434), [#441](https://github.com/danielmartinez-maker/Civic-Foundry/issues/441). Final combined main [`8b1cb2f11`](https://github.com/danielmartinez-maker/Civic-Foundry/commit/8b1cb2f115bd5f62b6d20015a0c92f918e4202d6): [CI/native](https://github.com/danielmartinez-maker/Civic-Foundry/actions/runs/50173344699), 1,456 fast passed, 0 failed, 5 configured skips; [Windows packaged launch](https://github.com/danielmartinez-maker/Civic-Foundry/actions/runs/50173344884), [artifact](https://github.com/danielmartinez-maker/Civic-Foundry/actions/runs/50173344884/artifacts/17171509862). |
| BUG-03 | 25435 | Zonko-Sol-Transit | 2026-12-17T21:36:36Z | 2026-12-17T22:37:09Z | COMPLETED six exact issue fixes. | Claim [#456](https://github.com/danielmartinez-maker/Civic-Foundry/pull/456); fixes [#460](https://github.com/danielmartinez-maker/Civic-Foundry/pull/460) merged at [`60cc1164d`](https://github.com/danielmartinez-maker/Civic-Foundry/commit/60cc1164dd1bf2472248658f91105f8c32bb969b); verified closed issues [#419](https://github.com/danielmartinez-maker/Civic-Foundry/issues/419), [#429](https://github.com/danielmartinez-maker/Civic-Foundry/issues/429), [#430](https://github.com/danielmartinez-maker/Civic-Foundry/issues/430), [#437](https://github.com/danielmartinez-maker/Civic-Foundry/issues/437), [#446](https://github.com/danielmartinez-maker/Civic-Foundry/issues/446), [#451](https://github.com/danielmartinez-maker/Civic-Foundry/issues/451). Final combined main [`8b1cb2f11`](https://github.com/danielmartinez-maker/Civic-Foundry/commit/8b1cb2f115bd5f62b6d20015a0c92f918e4202d6): [CI/native](https://github.com/danielmartinez-maker/Civic-Foundry/actions/runs/50173344699), 1,456 fast passed, 0 failed, 5 configured skips; [Windows packaged launch](https://github.com/danielmartinez-maker/Civic-Foundry/actions/runs/50173344884), [artifact](https://github.com/danielmartinez-maker/Civic-Foundry/actions/runs/50173344884/artifacts/17171509862). |
| BUG-04 | 63294 | Zonko-Sol-Interface | 2026-12-17T21:36:55Z | 2026-12-17T22:37:09Z | COMPLETED six exact issue fixes. | Claim [#457](https://github.com/danielmartinez-maker/Civic-Foundry/pull/457); fixes [#463](https://github.com/danielmartinez-maker/Civic-Foundry/pull/463) merged at [`4b08af5dc`](https://github.com/danielmartinez-maker/Civic-Foundry/commit/4b08af5dc7635fc542f38950995246da92eb6188); verified closed issues [#418](https://github.com/danielmartinez-maker/Civic-Foundry/issues/418), [#420](https://github.com/danielmartinez-maker/Civic-Foundry/issues/420), [#445](https://github.com/danielmartinez-maker/Civic-Foundry/issues/445), [#447](https://github.com/danielmartinez-maker/Civic-Foundry/issues/447), [#449](https://github.com/danielmartinez-maker/Civic-Foundry/issues/449), [#450](https://github.com/danielmartinez-maker/Civic-Foundry/issues/450). Final combined main [`8b1cb2f11`](https://github.com/danielmartinez-maker/Civic-Foundry/commit/8b1cb2f115bd5f62b6d20015a0c92f918e4202d6): [CI/native](https://github.com/danielmartinez-maker/Civic-Foundry/actions/runs/50173344699), 1,456 fast passed, 0 failed, 5 configured skips; [Windows packaged launch](https://github.com/danielmartinez-maker/Civic-Foundry/actions/runs/50173344884), [artifact](https://github.com/danielmartinez-maker/Civic-Foundry/actions/runs/50173344884/artifacts/17171509862). |
| BUG-05 | 91242 | Zonko-Sol-WorldRender | 2026-12-17T21:37:13Z | 2026-12-17T22:37:09Z | COMPLETED six exact issue fixes. | Claim [#458](https://github.com/danielmartinez-maker/Civic-Foundry/pull/458); fixes [#464](https://github.com/danielmartinez-maker/Civic-Foundry/pull/464) merged at [`8b1cb2f11`](https://github.com/danielmartinez-maker/Civic-Foundry/commit/8b1cb2f115bd5f62b6d20015a0c92f918e4202d6); verified closed issues [#423](https://github.com/danielmartinez-maker/Civic-Foundry/issues/423), [#431](https://github.com/danielmartinez-maker/Civic-Foundry/issues/431), [#435](https://github.com/danielmartinez-maker/Civic-Foundry/issues/435), [#436](https://github.com/danielmartinez-maker/Civic-Foundry/issues/436), [#440](https://github.com/danielmartinez-maker/Civic-Foundry/issues/440), [#442](https://github.com/danielmartinez-maker/Civic-Foundry/issues/442). Final combined main [`8b1cb2f11`](https://github.com/danielmartinez-maker/Civic-Foundry/commit/8b1cb2f115bd5f62b6d20015a0c92f918e4202d6): [CI/native](https://github.com/danielmartinez-maker/Civic-Foundry/actions/runs/50173344699), 1,456 fast passed, 0 failed, 5 configured skips; [Windows packaged launch](https://github.com/danielmartinez-maker/Civic-Foundry/actions/runs/50173344884), [artifact](https://github.com/danielmartinez-maker/Civic-Foundry/actions/runs/50173344884/artifacts/17171509862). |
| BUG-06 | 52650 | Zonko-Sol-Platform | 2026-12-17T21:37:31Z | 2026-12-17T22:37:09Z | COMPLETED six exact issue fixes. | Claim [#459](https://github.com/danielmartinez-maker/Civic-Foundry/pull/459); fixes [#461](https://github.com/danielmartinez-maker/Civic-Foundry/pull/461) merged at [`849e52e01`](https://github.com/danielmartinez-maker/Civic-Foundry/commit/849e52e014316675cda38c015b968a0cf8dca4b7); verified closed issues [#421](https://github.com/danielmartinez-maker/Civic-Foundry/issues/421), [#426](https://github.com/danielmartinez-maker/Civic-Foundry/issues/426), [#443](https://github.com/danielmartinez-maker/Civic-Foundry/issues/443), [#444](https://github.com/danielmartinez-maker/Civic-Foundry/issues/444), [#448](https://github.com/danielmartinez-maker/Civic-Foundry/issues/448), [#452](https://github.com/danielmartinez-maker/Civic-Foundry/issues/452). Final combined main [`8b1cb2f11`](https://github.com/danielmartinez-maker/Civic-Foundry/commit/8b1cb2f115bd5f62b6d20015a0c92f918e4202d6): [CI/native](https://github.com/danielmartinez-maker/Civic-Foundry/actions/runs/50173344699), 1,456 fast passed, 0 failed, 5 configured skips; [Windows packaged launch](https://github.com/danielmartinez-maker/Civic-Foundry/actions/runs/50173344884), [artifact](https://github.com/danielmartinez-maker/Civic-Foundry/actions/runs/50173344884/artifacts/17171509862). |
| ART-04 | 24858 | Codex | 2026-12-18T04:32:15.403Z | 2026-12-18T04:36:17.628Z | COMPLETED visual crossing yields. Remaining ART-04 work AVAILABLE. | Claim #467, #468 merged c5c600b0ec799ac8a27e25cf5144f261d5088e4c. Focused 14 passed, verify:fast 1456 passed, 0 failed, 5 skipped. Build and Chromium fire engine crossing passed. |
| ART-04 | 42407 | Codex | 2026-12-18T04:40:07.864Z | 2026-12-18T04:45:09.966Z | COMPLETED approach prediction and visual braking. Remaining ART-04 scope AVAILABLE. | Claim #470, #471 merged 57451b7636255b85794487624798799ab67071d5. Focused 28 passed. verify:fast 1456 passed, 0 failed, 5 skipped. Build and 9-scene Chromium smoke passed with predicted curb wait and brake lamps. |
| ART-04 | 85751 | Codex | 2026-12-18T05:07:22.400Z | 2026-12-18T05:15:28.322Z | COMPLETED private traffic crossing priority and Save V30. Remaining ART-04 scope AVAILABLE. | Claim #473, #475 merged d1a953c940b8efd72eca13bf9b06ce56d17308a8. 155 focused tests passed. verify:fast 1457 passed, 0 failed, 5 skipped. Production build, Chromium exact V30 restore and nine visual scenes passed. |
| ENV-04 | 46046 | Zonko-Sol-Environment | 2026-12-18T15:40:48.163Z | 2026-12-18T16:01:37.262Z | COMPLETED bounded green-corridor assessment slice; remediation and protections remain AVAILABLE. | Claim [#499](https://github.com/danielmartinez-maker/Civic-Foundry/pull/499); implementation [#508](https://github.com/danielmartinez-maker/Civic-Foundry/pull/508) merged at [`00ed77598`](https://github.com/danielmartinez-maker/Civic-Foundry/commit/00ed775980ab908348fa6cdfc864830448324b6a); six non-roadmap blobs and claim state verified on main, focused checks after merge 3 passed/0 failed. 23 world tests, verify:fast 1,504 passed/0 failed/5 configured skips, production build and ENV-01/04/07 Chromium at two viewports passed. Exact head [CI/native](https://github.com/danielmartinez-maker/Civic-Foundry/actions/runs/50331214475) and [Windows package smoke](https://github.com/danielmartinez-maker/Civic-Foundry/actions/runs/50331214331) passed. Save V30 unchanged. [Details](ENV04_GREEN_CORRIDORS.md). |
| ECO-03 | 34734 | Zonko-Sol-Economy | 2026-12-18T15:41:03Z | 2026-12-18T16:31:22Z | COMPLETED remaining inventory spoilage. | Claim [#504](https://github.com/danielmartinez-maker/Civic-Foundry/pull/504); implementation [#513](https://github.com/danielmartinez-maker/Civic-Foundry/pull/513) merged at [`83794fca6`](https://github.com/danielmartinez-maker/Civic-Foundry/commit/83794fca6bfed1ba56bc6de765835d6711d1b9ad). Published merge ancestry and exact tree were verified; the tested combined tree differed only by the CIV-02 claim row. Post-merge, 21 ECO-03/MOB-05/V7 checks passed. 11 related package tests and Chromium save/reload at 1600 × 1000 and 1024 × 650 passed; hosted [acceptance/native](https://github.com/danielmartinez-maker/Civic-Foundry/actions/runs/50337131897) passed with 1,515 fast tests, 0 failures and 5 configured skips, and [Windows packaging and smoke](https://github.com/danielmartinez-maker/Civic-Foundry/actions/runs/50337131831) passed. Save V30 unchanged. Previous business entry, closure and premises re-letting in [#330](https://github.com/danielmartinez-maker/Civic-Foundry/pull/330) remain intact. |
| WLD-01 | 52993 | Codex | 2026-12-18T15:53:11.724Z | 2026-12-18T16:51:24Z | COMPLETED remaining terrain sculpting on accepted regional maps. | Claim [#498](https://github.com/danielmartinez-maker/Civic-Foundry/pull/498); reservation #509; implementation [#516](https://github.com/danielmartinez-maker/Civic-Foundry/pull/516), merged e8e9dd2239c9ebccdff2610568c6ba340855315a on2026-12-18. Eleven implementation blobs verified on main; post-merge18 passed0 failed. Local verify:fast1533 passed0 failed5 configured skips using two-CPU process affinity; initial default-concurrency fleet timing failure and passing rerun documented. Build, atlas source validation, portable browser suite, generated120x72 terrain controls and adjacent-domain smokes passed. Independent review finding fixed. Exact head8f6d77d1 acceptance/native50341557855 and Windows package50341557864 all passed. Save V31 allocation landed. Evidence: docs/WLD01_TERRAIN_SCULPTING.md. |
| REA-05 | 48972 | Zonko-Sol-Housing | 2026-12-18T15:41:04Z | 2026-12-18T16:39:16Z | COMPLETED bounded vacancy and affordability diagnostics; further affordability-policy implementation remains AVAILABLE. | Claim [#503](https://github.com/danielmartinez-maker/Civic-Foundry/pull/503); implementation [#514](https://github.com/danielmartinez-maker/Civic-Foundry/pull/514), merged `d3bfeedb387fcd450481aa4630c587fa926657e1`; exact merged tree matched head 3094e18. Focused housing 14 passed; combined verify:fast 1516 passed, 0 failed, 5 configured skips. Hosted CI [50339292574](https://github.com/danielmartinez-maker/Civic-Foundry/actions/runs/50339292574) and Windows x64 smoke [50339292562](https://github.com/danielmartinez-maker/Civic-Foundry/actions/runs/50339292562) passed including Phase 6/7 browser and V30 save continuation. No save fields added. |
| CIV-02 | 77661 | Zonko-Sol-Civic | 2026-12-18T15:44:06.164Z | 2026-12-18T16:48:45Z | COMPLETED scoped district planning scorecard. Existing geography, civic staffing, demand/access and dispatch remain authoritative; exact save/reload and road-loss acceptance. Timed procurement and editable district policy remain AVAILABLE. | Claim [#505](https://github.com/danielmartinez-maker/Civic-Foundry/pull/505), implementation [#519](https://github.com/danielmartinez-maker/Civic-Foundry/pull/519) merged `72242daaa25270d08978bc7db3c44056dd1e7994`. PR head `e5bfbb4d33e87dfa6d02885913b75cd499dcf19c`: 207 focused service/economy tests, verify:fast 1518 passed / 0 failed / 5 configured skips, production build, district and prior capital-renewal Chromium at 1600×1000 and 1024×650. Exact [CI/native 50339998837](https://github.com/danielmartinez-maker/Civic-Foundry/actions/runs/50339998837) and [Windows package/smoke 50339998838](https://github.com/danielmartinez-maker/Civic-Foundry/actions/runs/50339998838) passed. Prospective Housing/ECO integration passed verify:fast 1519 / 0 / 5; the sole subsequent utility claim was a one-row docs change. Accepted main tree matched prediction and 5 main-focused tests passed; Save V30 unchanged. |
| GOV-05 | 44669 | Zonko / Sol Finance | 2026-12-18T15:46:58.016Z | 2026-12-18T17:09:14.314Z | COMPLETED bounded recent municipal cash audit; broader audits and credit ratings remain AVAILABLE. | Claim [#507](https://github.com/danielmartinez-maker/Civic-Foundry/pull/507); implementation [#520](https://github.com/danielmartinez-maker/Civic-Foundry/pull/520), merged `8db83934cd047e48d28c4660d5c91a6c17ee81af`. Exact prospective tree verified on main; 3 post-merge regressions passed. Combined Save V31 verify:fast 1,540 pass, 0 fail, 5 configured skips; production build and Budget keyboard refresh, posting reconciliation and Save V31 load at both Chromium viewports passed. Exact hosted [CI/native](https://github.com/danielmartinez-maker/Civic-Foundry/actions/runs/50344598115) and [Windows package/smoke](https://github.com/danielmartinez-maker/Civic-Foundry/actions/runs/50344598110) passed. No save or authoritative cash change. [Evidence](GOV05_RECENT_CASH_AUDIT.md). |
| ENV-05 | 83865 | Zonko-Sol-Environment | 2026-12-18T16:08:14.051Z | 2026-12-18T17:47:53.976Z | COMPLETED bounded storm surface comparison; other adaptation remains AVAILABLE. | Claim [#511](https://github.com/danielmartinez-maker/Civic-Foundry/pull/511); implementation [#534](https://github.com/danielmartinez-maker/Civic-Foundry/pull/534), merged `420b868fea612760b147e08381cb992ca82f5db4`. Actual main tree matched the clean prospective tree; 3 post-merge ENV-05/loading curb regressions passed. Combined verify:fast 1557 passed, 0 failed, 5 configured skips, build and Chromium 1600 × 1000 and 1024 × 650 passed. Exact PR [CI/native](https://github.com/danielmartinez-maker/Civic-Foundry/actions/runs/50350898398) and [Windows smoke](https://github.com/danielmartinez-maker/Civic-Foundry/actions/runs/50350898274) passed. Save V31 and storm journal unchanged. [Details](ENV05_STORM_SURFACE_IMPACT.md). |
| ECO-02 | 39576 | Zonko-Sol-Economy | 2026-12-18T16:40:29Z | 2026-12-18T17:54:46Z | COMPLETED installed operating capacity slice; equipment lifecycle and distinct intermediate stocks remain AVAILABLE. | [Claim #523](https://github.com/danielmartinez-maker/Civic-Foundry/pull/523); [implementation #540](https://github.com/danielmartinez-maker/Civic-Foundry/pull/540) merged at `00893d89af6f2758d7be4e2c324d51777db3b4b4`. Five post-merge production, Inspector, Prism and frozen V7 checks passed. [Hosted CI/native](https://github.com/danielmartinez-maker/Civic-Foundry/actions/runs/50353510200): 1,560 passes, zero fails, five skips; [Windows packaging and smoke](https://github.com/danielmartinez-maker/Civic-Foundry/actions/runs/50353510089) passed. Exact tested runtime unchanged by intervening MOB-07 claim. Save V31 unchanged. |
| REA-04 | 48923 | Zonko-Sol-Housing | 2026-12-18T17:07:32Z | 2026-12-18T18:13:31Z | COMPLETED institutional ownership footprint and concentration; property assessment appeals remain AVAILABLE. | Claim [#527](https://github.com/danielmartinez-maker/Civic-Foundry/pull/527); implementation [#544](https://github.com/danielmartinez-maker/Civic-Foundry/pull/544), merged `c5359a6153678514c6dfab992f825a4c633becc0`; verified exact prospective merge tree on main. Focused 15 passed; combined verify:fast 1562 passed, 0 failed, 5 configured skips; production build and Chromium Phase 7 with V31 save/reload passed. Hosted CI [50356601425](https://github.com/danielmartinez-maker/Civic-Foundry/actions/runs/50356601425) and Windows [50356601129](https://github.com/danielmartinez-maker/Civic-Foundry/actions/runs/50356601129) passed exact head. No state or save changes. |
| CIV-03 | 17733 | Zonko-Sol-Civic | 2026-12-18T17:36:11.623Z | 2026-12-18T18:34:18Z | COMPLETED scoped in-city district fire mutual aid, including verified local priority over unclassified and known external-district crews. Paid outside-city aid remains AVAILABLE. | Claim [#536](https://github.com/danielmartinez-maker/Civic-Foundry/pull/536); implementation [#547](https://github.com/danielmartinez-maker/Civic-Foundry/pull/547) merged `e86d41b79e877052b817ccebe8c25ff9b87a3740`; exact head `4d63588ef3bacdb5f2694c99137284c64dc5c932`: 105 focused, verify:fast 1565 passed / 0 failed / 5 configured skips, production build, Chromium 1600×1000 and 1024×650. Exact hosted runs 50360295754 and 50360295766 succeeded. Accepted tree matched prediction; 8 focused checks reran on main. Save V31 unchanged. |
| GOV-04 | 92088 | Zonko / Sol Finance | 2026-12-18T17:36:45.856Z | 2026-12-18T18:47:59Z | COMPLETED scoped transit depot operating reserve. Pension obligations and broader fiscal rules remain AVAILABLE. | Claim [#538](https://github.com/danielmartinez-maker/Civic-Foundry/pull/538); [#550](https://github.com/danielmartinez-maker/Civic-Foundry/pull/550) merged `0b30a84eddaf1476c5cba0efabb9708ce4b4bd5d`. Combined `verify:fast` 1,569 passed / 0 failed / 5 configured skips; production build and Chromium at both viewports; exact hosted checks 50362026038 and 50362025314; focused test passed on main. Save V31 unchanged. |
| TRN-06 | 10813 | Zonko-Sol-Roads-R2 | 2026-12-18T19:36:23Z | 2026-12-18T19:55:47Z | COMPLETED bounded partial work-zone commands; full closures and longer-lived safety remain AVAILABLE. | Claim [#556](https://github.com/danielmartinez-maker/Civic-Foundry/pull/556); [#564](https://github.com/danielmartinez-maker/Civic-Foundry/pull/564) merged `62d148a87a99b3cf7127ff9103ccdff2af189182`. Exact hosted CI/native 50375252856 and Windows 50375252948 passed. verify:fast 1,573 passed / 0 failed / 5 configured skips; three focused tests passed on main. Production, three Chromium smokes at both viewports, unchanged Save V32 schema, and a 5,000-resident work-zone save/continue fixture verified. |
| REA-03 | 77492 | Zonko-Sol-Housing | 2026-12-18T19:36:54Z | 2026-12-18T20:26:42Z | COMPLETED residential rate-and-term refinancing. Foreclosure and due process remain AVAILABLE. | Claim [#558](https://github.com/danielmartinez-maker/Civic-Foundry/pull/558); [#567](https://github.com/danielmartinez-maker/Civic-Foundry/pull/567) merged `6d511c10622a8113315f38660fdc8550370c633c`. `verify:fast` 1,576 passed / 0 failures / 5 configured skips; production, Chromium 1600×1000 and 1024×650, and exact CI [50377650703](https://github.com/danielmartinez-maker/Civic-Foundry/actions/runs/50377650703) and Windows [50377650704](https://github.com/danielmartinez-maker/Civic-Foundry/actions/runs/50377650704) passed. Three focused tests passed from fetched main. No Save V32 schema change. |
| ECO-05 | 96807 | Zonko-Sol-Economy | 2026-12-18T19:36:54Z | 2026-12-18T20:32:43Z | COMPLETED scoped aggregate duration; training remains AVAILABLE. | Claim [#557](https://github.com/danielmartinez-maker/Civic-Foundry/pull/557); reservation [#565](https://github.com/danielmartinez-maker/Civic-Foundry/pull/565); [#568](https://github.com/danielmartinez-maker/Civic-Foundry/pull/568) merged `0fbaeed228a0d3392a553e7268b6a8ae9d21527f`. Combined verify:fast 1,578 passed / 0 failed / 5 configured skips; production, full portable, and both ECO-05 and REA-03 save/load browser viewports passed. Exact hosted CI and Windows passed; both focused tests passed on main. V33 stores modeled cohorts and last clearance tick; V32 begins with no recorded history. |
| UTL-05 | 13566 | Zonko-Sol-Utility-2 | 2026-12-18T19:37:27Z | 2026-12-18T20:43:42Z | COMPLETED scheduled power maintenance; crew dispatch, unplanned failures and reuse remain AVAILABLE. | Claim #561; implementation #569 landed `84af5fea0dc9e1f9f38c8e950ad2456b2705815d`. Combined 1579 passed / 0 failed / 5 configured skips; production and two Save V33 browser checks; exact hosted 50382816267 and 50382816642; four focused tests passed after merge. No new save fields. |
| MOB-04 | 52432 | Zonko-Sol-Mobility | 2026-12-18T19:37:18Z | 2026-12-18T20:58:15Z | COMPLETED bounded live shared-street bicycle routing. Protected cycling infrastructure and ferries remain AVAILABLE. | Claim [#560](https://github.com/danielmartinez-maker/Civic-Foundry/pull/560); implementation [#573](https://github.com/danielmartinez-maker/Civic-Foundry/pull/573) merged `20c476bc37f0665805c082805ee3ca274c93c015`; two focused actual main tests, combined verify:fast 1581 passed / 0 failed / 5 configured skips; production build and Chromium 1600×1000 and 1024×650 exact V33 restoration; hosted CI/native 50384409141 and Windows 50384409289 on exact tested PR head. No saved fields. |
| GOV-01 | 47363 | Zonko-Sol-Government | 2026-12-18T19:38:16.616Z | 2026-12-18T21:22:27Z | COMPLETED scoped municipal cash statement with known operating, capital, renewal and unknown postings. Fund accounting and adopted budget authority remain available. | Claim #562 and implementation #577; merged and verified `e6dbdebb10477d6810098c69e548444cf136fbe2`. Combined 1,584 passed / 0 failed / 5 configured skips, production build and Budget Chromium at both viewport sizes. Exact hosted CI 50385528524 and Windows 50385528477 passed. Two targeted proofs checked actual main; no save schema change. |
| WLD-03 | 20534 | Zonko-Sol-World | 2026-12-18T19:38:35Z | 2026-12-18T21:34:50.147Z | COMPLETED scoped local terrain raster import; coastal erosion and direct GIS formats remain available. | Claim #563; implementation #580 merged `eb5046d`. Combined verify:fast 1586 passed / 0 failed / 5 configured skips; production build and Chromium at both viewports; refreshed hosted 50391070514 and 50391070515 green; 2/2 focused actual-main checks. No save schema change. |
| REA-06 | 89797 | Zonko-Sol-Housing | 2026-12-18T20:57:59Z | 2026-12-18T21:41:16Z | COMPLETED live auction and admission evidence in parcel Inspector; future arbitration and displacement policy remain available. | Claim #578; #586 merged `605820e858064739afb121319d9788bd76eca546`. Composed verify:fast 1,588 passed / 0 failures / 5 skips; build and Phase 7 browser passed; exact hosted CI and Windows passed. Two focused tests passed from main. No save shape change; historical trace stays absent after reload. |
| ECO-07 | 57368 | Zonko-Sol-Economy | 2026-12-18T20:58:21Z | 2026-12-18T21:53:29+00:00 | COMPLETED temporary gateway supply shock from existing road works; broader shocks remain AVAILABLE. | #582 claim; #590 merged `1165572c0f6894cb825354c4d8e9f78164eda037`; combined verify:fast 1,590 passed / 0 failed / 5 skips; production, both ECO-07 Chrome sizes and REA-06 phase7 pass; exact hosted CI/Windows 50393947362/50393947462 green; both focused cases passed on main. No save change. |
| UTL-10 | 51478 | Zonko-Sol-Utility-2 | 2026-12-18T20:58:02Z | 2026-12-18T22:00:52Z | COMPLETED alternate export isolation; remaining main isolation available as UTL-10-PRIMARY. | Claim #579; reservation #588; implementation #592 at `f2dfca3c37c1501ddb4932107d12703392a6809c`. Combined 1591/0/5, portable/browser and production build passed, exact hosted gates green, post-merge 5 focused tests passed. |
| MOB-10 | 24529 | Zonko-Sol-Mobility | 2026-12-18T21:14:57Z | 2026-12-18T22:07:58Z | COMPLETED actual fare/refund reconciliation; fare entitlements and discounts remain AVAILABLE. | Claim #584; #593 merged `63b75fd5b926d44e67c745653952850c90912271`; verify:fast 1,591 passed / 0 failed / 5 configured skips; production, both Chrome sizes for fare and feeder, V34 save/load; exact hosted CI/Windows 50395663833/50395663907; three focused checks on main. No schema change. |
| GOV-03 | 88338 | Zonko-Sol-Government | 2026-12-18T21:54:08.969Z | 2026-12-18T22:15:15Z | COMPLETED live assessment and rate comparison, atomic rate application and reconciled last collection; grants and transfers remain AVAILABLE. | Claim #595; #600 merged `86aefc144ed5f6f3cea4462242112ce1c14435a0`; combined 1,594 passed / 0 failed / 5 skips, production, Budget and feeder browser proofs at both sizes, hosted CI/Windows 50398705310/50398705376, three focused on actual main. No save shape or cadence change. |
| CIV-05 | 50841 | Zonko-Sol-Civic-Round2 | 2026-12-18T21:54:15Z | 2026-12-18T22:43:32Z | COMPLETED: Safe empty and reference-free landfill closure shipped; capping, remediation, hazardous waste, and sites with deposited waste or retained references remain available. | Claim #596; #601 merged `6bd24391904262e7b531d35a1c21ac3918a9bdc4`. 1,595 passed / 0 failed / 5 skipped; 91 focused, V34 landfill and Budget browser at both sizes, exact CI and Windows 50399881727/50399881817. Actual main passed three targeted regressions. No save change. |
| ANA-05 | 92489 | Zonko-Sol-Roads-R2 | 2026-12-18T20:26:19Z | 2026-12-18T23:14:08Z | COMPLETED: Physical road continuity for occupied parcels shipped; capacity, turn and route constraints remain available. | Claim #570; #585 merged `d94f01063f535fb9302563d53051c40169661f12`. 1,596 passed / 0 failed / 5 skipped; road audit, import/load, fares and landfill browser at both sizes. Exact CI and Windows 50404084426/50404084405. Targeted proof on exact main. No save change. |
| URB-01 | 85319 | Zonko-Sol-World | 2026-12-18T21:54:38.201Z | 2026-12-18T23:14:21Z | COMPLETED: Exact generated cadastral geometry reuse shipped; broader localized topology and reconciliation optimizations remain available. | Claim #598; #603 merged `f8b1eaa2ece8fb24970f76cbaf6127db57e0d5f7`. Final composition 1,598 passed / 0 failed / 5 skipped; production and cadastre, road-work, Budget and landfill browser smokes. Exact CI and Windows 50404565036/50404565074. Four focused on exact main. All 12 geometry results identical; median 0.136 ms reused vs 5.227 ms fresh on a 5,000-resident fixture (generator only). No save change. |
| UX-07 | 82736 | Codex | 2026-12-19T19:42:39.492Z | 2026-12-19T19:51:21.684Z | COMPLETED first-city menu and six interactive lessons. Remaining work AVAILABLE. | Claim #605 and implementation #606 merged at 4a0b14829a2af78e4a554c6a2963be1028f436f3. Verified identical tree on main. Build and Chromium workspace, load receipt, terrain and tick recovery passed. verify:fast 1598 passed, 0 failed, 5 skipped. No save changes. |
| UX-07 | 48112 | Codex | 2026-12-19T20:33:54.403Z | 2026-12-19T20:39:52.598Z | COMPLETED bus route and draft tax comparison lessons. Remaining work AVAILABLE. | Claim #608 and implementation #609 merged at 6711ffcc7663e13ebf3b508e75121be812b649e2. Verified identical tree on main. Build and Chromium workspace, BUG-03 and GOV-03 passed. verify:fast 1598 passed, 0 failed, 5 skipped. No save changes. |
| GAM-01 | 39708 | Codex | 2026-12-19T20:51:27.545Z | 2026-12-19T21:00:27.249Z | COMPLETED populated sandbox and live traveler finder. Remaining work AVAILABLE. | Claim #611 and implementation #614 merged at 5fa1ea84407201168a8b5b2d954da59b23c318cb. Identical tree verified on main. Core 10 passed. verify:full passed with 1599 passed, 0 failed, 5 skipped. Workspace and Chromium motion and pause checks passed. Save V34 unchanged. |
| UX-07 | 22361 | Codex-Economy-Advisor | 2026-12-19T20:55:45.450Z | 2026-12-19T21:15:07.975Z | COMPLETED bounded contextual Economy advisor; other guidance/localization remain AVAILABLE. | Claim [#613](https://github.com/danielmartinez-maker/Civic-Foundry/pull/613); implementation [#617](https://github.com/danielmartinez-maker/Civic-Foundry/pull/617) merged at 6178b3207d7422a8244f2adad3cc4668f254f7f2. All ten non-register blobs verified on main; post-merge focused 15 passed, 0 failed. verify:fast 1609 passed, 0 failed, 5 configured skips; production build, advisor Chromium at 1600x1000/1024x650/800x600 and existing workspace smoke passed. Both independent-review findings fixed and regression-tested. Save V34 unchanged. Details: docs/UX07_ECONOMY_ADVISOR.md. |
| UTL-03 | 12830 | Zonko-Sol-Utilities | 2026-12-19T20:52:31Z | 2026-12-19 | COMPLETED: Shared intake allocation audit. | #623 merged `436e867`. Exact hosted Civic Foundry CI and Windows green; combined main runtime 1,614 passed, 0 failed, 5 skipped, build and feature browser checks. No save version changes. |
| ECO-06 | 29568 | Zonko-Sol-Economy-Dec19 | 2026-12-19T21:08:41Z | 2026-12-19 | COMPLETED: Actual supplier quote breakdown. | #620 merged `4aee402`. Exact hosted Civic Foundry CI and Windows green; combined main runtime 1,614 passed, 0 failed, 5 skipped, build and feature browser checks. No save version changes. |
| MOB-08 | 84168 | Zonko-Sol-Mobility-Dec19 | 2026-12-19T21:14:48.286Z | 2026-12-19 | COMPLETED: Directional intermodal transfer inspection. | #625 merged `761a6bd`. Exact hosted Civic Foundry CI and Windows green; combined main runtime 1,614 passed, 0 failed, 5 skipped, build and feature browser checks. No save version changes. |
| CIV-02 | 34522 | Zonko-Sol-Civic-Dec19 | 2026-12-19T21:25:53.344Z | 2026-12-19 | COMPLETED: District procurement planning queue. | #626 merged `5290370`. Exact hosted Civic Foundry CI and Windows green; combined main runtime 1,614 passed, 0 failed, 5 skipped, build and feature browser checks. No save version changes. |
| WLD-03 | 59209 | Zonko-Sol-World-Dec19 | 2026-12-19T21:31:33.458Z | 2026-12-19 | COMPLETED: Local raster resampling with preserved span. | #627 merged `28b1ade`. Exact hosted Civic Foundry CI and Windows green; combined main runtime 1,614 passed, 0 failed, 5 skipped, build and feature browser checks. No save version changes. |
| TRN-06 | 62565 | Zonko-Sol-Roads-Dec19 | 2026-12-19T21:40:26.549Z | 2026-12-19T22:50:12Z | COMPLETED: Directional road closure preview. | #630 merged `264bbe25313d1bd0b8784c2f0a63b15e35146eb6`. Exact hosted Civic Foundry CI and Windows green. Combined main runtime 1,619 passed, 0 failed, 5 configured skips; production build, applicable browser and focused checks passed. Save V34 unchanged. |
| REA-03 | 95715 | Zonko-Sol-Housing-Dec19 | 2026-12-19T22:13:44.688Z | 2026-12-19T22:50:16Z | COMPLETED: Live mortgage equity and loan-to-value inspection. | #632 merged `0138679482b9e64e287a8f37c67b8c4a4ee16d18`. Exact hosted Civic Foundry CI and Windows green. Combined main runtime 1,619 passed, 0 failed, 5 configured skips; production build, applicable browser and focused checks passed. Save V34 unchanged. |
| GFX-05 | 91164 | Zonko-Sol-Renderer | 2026-12-19T22:20:48.169Z | 2026-12-19T23:13:17Z | COMPLETED: Retained coastal water tint. | #635 merged `73e900600cd0cbc9c5c0b35feab05a967eab9670`. Exact hosted Civic Foundry CI and Windows green. Combined main runtime 1,619 passed, 0 failed, 5 configured skips; production build, applicable browser and focused checks passed. Save V34 unchanged. |
| ENV-02 | 66213 | Zonko-Sol-Environment-Dec19 | 2026-12-19T22:44:37.142Z | 2026-12-19T23:33:44Z | COMPLETED: Relative road noise inspection. | #637 merged `e82cbb287bb7ff2c8da1df5b1fc94172beda8b6c`. Exact hosted Civic Foundry CI and Windows green. Combined main runtime 1,619 passed, 0 failed, 5 configured skips; production build, applicable browser and focused checks passed. Save V34 unchanged. |
| MOD-03 | 67259 | Zonko-Sol-Kernel-Dec19 | 2026-12-19T22:50:53.954Z | 2026-12-19T23:33:58Z | COMPLETED: Opt-in deterministic replay audit timeline. | #638 merged `1c2830433e61faf29613b7293a8c6895f5c8a729`. Exact hosted Civic Foundry CI and Windows green. Combined main runtime 1,619 passed, 0 failed, 5 configured skips; production build, applicable browser and focused checks passed. Save V34 unchanged. |
| GOV-05 | 14679 | Codex-Rust | 2026-12-22T16:33:35Z | 2026-12-22T18:09:56Z | COMPLETED Rust operating credit assessment, optional offline Budget display and save report. Broader audits remain AVAILABLE. | Claim [#675](https://github.com/danielmartinez-maker/Civic-Foundry/pull/675), implementation [#677](https://github.com/danielmartinez-maker/Civic-Foundry/pull/677) merged 377c2ab4bdd5cdf906c809991ad854f9fe5ed107. npm run verify:fast passed (1,638 passed, 0 failed, 5 skipped). All five CI checks passed on 0732e5ef, including npm run prism:test. Chromium verified all five grades and the unavailable warning. Post-merge on 98fbf600, verify:fast passed (1,639 passed, 0 failed, 5 skipped) and rebuilt debug WebAssembly passed checkOperatingCredit. No save format change. |
| TRN-06 | 65725 | Claude | 2026-12-23T09:23:51Z | 2026-12-23T12:20:20Z | COMPLETED: Actual diversion behavior. Everyone on the streets plans with expected delay, and vehicles on their way divert around jams and closures. Incident analytics and network policy remain AVAILABLE. | Claim [#693](https://github.com/danielmartinez-maker/Civic-Foundry/pull/693), implementation [#695](https://github.com/danielmartinez-maker/Civic-Foundry/pull/695) merged `fbfe5ec8d781747bc1bc0ca8700423d4a56267ea`. All five CI checks passed on `00e64c5b`, including npm run prism:test. npm run verify:fast passed (1,654 passed, 0 failed, 5 skipped), as did the production build and the portable browser smokes. Main has the same files as the checked head. No save format change. |
| ART-01 | 38931 | Claude | 2026-12-23T04:43:25Z | 2026-12-23T20:24:33Z | COMPLETED: Rendered buildings, vehicles and people with at least 15 times as many looks, animated building work, one scale, avenues, water and rock, day and night, and a map that redraws only what changed. All files of the claim are released. Further art remains AVAILABLE. | Claim [#686](https://github.com/danielmartinez-maker/Civic-Foundry/pull/686), implementation [#689](https://github.com/danielmartinez-maker/Civic-Foundry/pull/689), [#691](https://github.com/danielmartinez-maker/Civic-Foundry/pull/691), [#694](https://github.com/danielmartinez-maker/Civic-Foundry/pull/694), [#697](https://github.com/danielmartinez-maker/Civic-Foundry/pull/697), [#699](https://github.com/danielmartinez-maker/Civic-Foundry/pull/699) and [#703](https://github.com/danielmartinez-maker/Civic-Foundry/pull/703), the last merged `5b7b8acdba9c438d4545a1ab51e0c4f666af8ae1`. All three CI checks passed on `e6a66abc`. Main has the same files as a merge on which npm run verify:fast, npm run prism:check, the production build and all portable browser smokes passed. Recorded cities differ only in their pictures. No save format change. |
| GFX-05 | 50497 | Codex | 2026-12-23T21:03:20Z | 2026-12-23T21:37:29Z | COMPLETED shallow water sunlight patterns. Remaining GFX-05 work is AVAILABLE. | Claim #705. [#706](https://github.com/danielmartinez-maker/Civic-Foundry/pull/706) merged at 6f5e73d4a8e2b36916ca6a756b78118cf212e16d, verified on main. Hosted [acceptance and Rust](https://github.com/danielmartinez-maker/Civic-Foundry/actions/runs/51441573137) and [Windows package](https://github.com/danielmartinez-maker/Civic-Foundry/actions/runs/51441573046) passed. Locally, cargo test -p prism-art nature passed 3 tests and npm run assets:check passed 8 contracts. npm run verify passed 68 Node and 225 Rust tests before Windows Application Control blocked the prism-world executable (4551). No simulation or save changes. |
| PUB-01 | 59614 | Claude | 2026-12-24T01:13:12Z | 2026-12-24T02:20:38Z | COMPLETED: Pocket parks, playgrounds and sports courts that players build, with upkeep, a walk along streets, limited room and an effect on homes. The rest of PUB-01 remains AVAILABLE. | Claim [#709](https://github.com/danielmartinez-maker/Civic-Foundry/pull/709), implementation [#714](https://github.com/danielmartinez-maker/Civic-Foundry/pull/714) merged `9a36149ba4f5b45560eaa14bbfa8eef5847d3b40`. All three CI checks passed on `8fe6aed6`. Locally verify:fast, prism:check, assets:check, the build and the six portable browser smokes passed on the same commit. Main has the same files as that commit. Two optional save fields, no new format. |
| GOV-02 | 83296 | Claude | 2026-12-24T02:07:12Z | 2026-12-24T02:51:18Z | COMPLETED: Municipal bonds with a rate and a limit from the finances of the city, monthly debt service, missed payments and early repayment. The rest of GOV-02 remains AVAILABLE. | Claim [#715](https://github.com/danielmartinez-maker/Civic-Foundry/pull/715), implementation [#718](https://github.com/danielmartinez-maker/Civic-Foundry/pull/718) merged `60fe732e84dedface72079943a420a6f40a64dd9`. All three CI checks passed on `a49e1844`. Locally verify:fast, prism:check, the build, the six portable browser smokes and the smoke of the 3D page passed on the same commit. Main has the same files, but for the claim of TRN-03. Optional save fields, no new format. |
| MOD-01 | 30138 | Claude-Terrain | 2026-12-23T19:13:57Z | 2026-12-23T20:11:50Z | COMPLETED: Mountain Valley, the first designed map, in the menu of new cities. The rest of MOD-01 remains AVAILABLE. | Claim [#700](https://github.com/danielmartinez-maker/Civic-Foundry/pull/700), implementation [#702](https://github.com/danielmartinez-maker/Civic-Foundry/pull/702) merged `6e935ff1928cd65a76f7554de4d6ee08a77f2475`. All three CI checks passed on `75303a07`. No save format change. |
| TRN-03 | 46163 | Claude | 2026-12-24T02:39:13Z | 2026-12-24T04:01:30Z | COMPLETED: Roundabouts as a third control of junctions, with a price, capacity and delay by street, route planning, crash risk, a tool, the Inspector, the picture and saves. The rest of TRN-03 remains AVAILABLE. | Claim [#719](https://github.com/danielmartinez-maker/Civic-Foundry/pull/719), implementation [#723](https://github.com/danielmartinez-maker/Civic-Foundry/pull/723) merged `12e21d8a887829894ab9aa715aadc4489c332511`. All three CI checks passed on `a101924b`. Locally verify:fast, prism:check, the build and the play and solid browser smokes passed on the same commit; all eight passed before main was merged in for the last time. Main has the same files, but for this document. Optional save fields, no new format. |
| UTL-09 | 60370 | Claude | 2026-12-24T03:47:11Z | 2026-12-24T04:50:06Z | COMPLETED: Water charges with one price for the city, paid by residents and firms for what their meter shows, revenue at each settlement, appeal, Budget panel, Inspector and saves. The rest of UTL-09 remains AVAILABLE. | Claim [#724](https://github.com/danielmartinez-maker/Civic-Foundry/pull/724), implementation [#726](https://github.com/danielmartinez-maker/Civic-Foundry/pull/726) merged `87104726212df415bb624058bce1a51f89fe5446`. All three CI checks passed on `27b7723d`. Locally verify:fast, prism:check, assets:check, the build and all eight portable browser smokes passed on the same files. Main has the same files, but for this document. Optional save fields, no new format. |
| UTL-05 | 58063 | Claude | 2026-12-24T04:34:42Z | 2026-12-24T05:43:51Z | COMPLETED: Wear and breakdowns of power stations and water plants, repairs by a free or a hired crew, overhauls, a sign on the map, alert, Inspector and saves. The rest of UTL-05 remains AVAILABLE. | Claim [#727](https://github.com/danielmartinez-maker/Civic-Foundry/pull/727), implementation [#732](https://github.com/danielmartinez-maker/Civic-Foundry/pull/732) merged `ae4834836d0b00966f9dcd032993bf7c4c818fe6`. All three CI checks passed on `ed7162e4`. Locally verify:fast, prism:check, assets:check, the build and all eight portable browser smokes passed on the same files. Main has the same files, but for this document. Optional save field, no new format. |
| URB-01 | 68780 | Zonko-Sol-Cadastre-Dec24 | 2026-12-24T04:40:56Z | 2026-12-24T06:18:07Z | COMPLETED: Exact linear canonical rotation of Rust cadastral outlines and single-pass district indexing, retaining geometry, union order, errors, protected boundaries and lineage. Broader work remains AVAILABLE. | Claim [#729](https://github.com/danielmartinez-maker/Civic-Foundry/pull/729); implementation [#735](https://github.com/danielmartinez-maker/Civic-Foundry/pull/735) merged `35d3f120cc97a35127ab18deea503e76ada07690`. Final exact head `a444d8265346333d551839aebe6799bee6a77dfc` hosted [CI](https://github.com/danielmartinez-maker/Civic-Foundry/actions/runs/51523135372) and [Windows](https://github.com/danielmartinez-maker/Civic-Foundry/actions/runs/51523135299) green; merged runtime identical. Original implementation local full verify 69 Node, 364 Rust passed, 0 failed, 2 ignored; production WASM build and assets passed. Postmerge exact main focused 6 passed, 0 failed, 1 manual benchmark ignored. Release median 27.581 ms reference versus 42.733 µs optimized for rotation of 4,096 keys only, identical output; not whole-city performance. No save changes. |
| TRN-06 | 52846 | Zonko-Sol-Traffic-Rust | 2026-12-24T05:30:24Z | 2026-12-24T06:46:07Z | COMPLETED: Sparse bounded Rust road closure preview. Broader incident analytics and network policy remain AVAILABLE. | Claim [#734](https://github.com/danielmartinez-maker/Civic-Foundry/pull/734), implementation [#738](https://github.com/danielmartinez-maker/Civic-Foundry/pull/738) merged `d7d59e6245da10b41ac70326b0cabe2256409c95`. Exact `ed2367cac12d5e7f2a8422da4b1327821ec74a06` hosted [CI](https://github.com/danielmartinez-maker/Civic-Foundry/actions/runs/51526284078) and [Windows](https://github.com/danielmartinez-maker/Civic-Foundry/actions/runs/51526284062) green. Local exact composed UI 1/1, played 5/5 (19 city futures), obstructions 6/6 with one opt-in benchmark ignored; manually benchmarked 300 paired 96×96 queries median 29,340 ns dense versus 3,130 ns sparse (9.37× closure preview only), 875,520-byte dense vector avoided. Merged non-roadmap tree identical to tested head; no tick, FPS, presentation text, futures or save changes. |
| REA-05 | 76436 | Zonko-Sol-Rust-Housing | 2026-12-24T05:44:48.189Z | 2026-12-24T07:35:57.657Z | COMPLETED bounded Rust housing vacancy and affordability report optimization; remaining policy instruments/covenants AVAILABLE. | Claim [#737](https://github.com/danielmartinez-maker/Civic-Foundry/pull/737); implementation [#743](https://github.com/danielmartinez-maker/Civic-Foundry/pull/743) merged `83333304a9a14632c1b1fb1f74ef170f87fbc123`. Exact combined release city library suite 171 passed, 0 failed, 1 ignored; same 4,096-address fingerprint 23aa6e9d0d99678c and saved state unchanged. Thirty paired report calls 540.729ms baseline to 59.133ms optimized (~9.14x synthetic workload only). Exact hosted CI [51534692004](https://github.com/danielmartinez-maker/Civic-Foundry/actions/runs/51534692004) and Windows [51534692115](https://github.com/danielmartinez-maker/Civic-Foundry/actions/runs/51534692115) green. Actual main runtime matches tested head; no save or future fingerprint changes. See [evidence](REA05_HOUSING_REPORT_PERFORMANCE.md). |
| POL-01 | 81733 | Claude | 2026-12-24T05:27:44Z | 2026-12-24T07:47:22Z | COMPLETED: public opinion by home, district and city, derived and not saved. | [#739](https://github.com/danielmartinez-maker/Civic-Foundry/pull/739), merged `9aaca79c`. Five rule tests failed first; `prism:check`, `verify:fast`, assets, build and all eight portable browser smokes passed; hosted CI green on `004a6d91`. The saved city is the same in all 430 recorded readings. |
| POL-02 | 75682 | Claude | 2026-12-24T06:12:49Z | 2026-12-24T07:47:22Z | COMPLETED: elections with turnout, and a council that limits taxes and bonds after a defeat. | [#746](https://github.com/danielmartinez-maker/Civic-Foundry/pull/746), merged `0cbc90e0`. Six tests failed first; `prism:check`, `verify:fast`, assets, build and all eight portable browser smokes passed; hosted CI green on `46c38225`. With elections off, all 430 recorded readings were unchanged. Optional save field `elections`. |
| RSK-01 | 49560 | Claude | 2026-12-24T07:00:22Z | 2026-12-24T08:33:34Z | COMPLETED: heat waves by the seed of the map, with more need for power and healthcare, a forecast, and the risk at each home. | [#755](https://github.com/danielmartinez-maker/Civic-Foundry/pull/755), merged `37236017`. Five tests failed first; `prism:check`, `verify:fast`, assets, build and all eight portable browser smokes passed; hosted CI green on `31ec7026`. With heat waves off, all 430 recorded readings were unchanged. The transit fleet change of MOB-06 reached main just before the merge; the combination was tested on main right after it. Nothing is saved. |
| RSK-02 | 36633 | Claude | 2026-12-24T08:20:41Z | 2026-12-24T09:22:59Z | COMPLETED: cooling centers in public buildings, with room, walking distance, need for power, and a cost. | [#766](https://github.com/danielmartinez-maker/Civic-Foundry/pull/766), merged `ed1fb3c1`. Three rule tests failed first; `prism:check`, `verify:fast`, assets, build, all eight portable browser smokes and the recovery and procurement smokes passed; hosted CI green on `be42527b`. The saved city is the same in all 430 recorded readings while centers are closed. Optional save field `coolingCenters`. |
| HLT-03 | 96364 | Claude | 2026-12-24T09:23:30Z | 2026-12-24T10:24:14Z | COMPLETED: seasonal flu that spreads between homes, workplaces and schools, with vaccinations. | [#768](https://github.com/danielmartinez-maker/Civic-Foundry/pull/768), merged `347c9a77`. Four rule tests failed first; `prism:check`, `verify:fast`, assets, build and ten browser smokes passed; hosted CI green on `13383cae`. With flu off, all 430 recorded readings were unchanged. Optional save field `flu`. |
| UX-04 | 82177 | Claude | 2026-12-24T10:24:39Z | 2026-12-24T11:06:17Z | COMPLETED: a list of all problems the city has now and of those that are over, with ways to where players can act. | [#771](https://github.com/danielmartinez-maker/Civic-Foundry/pull/771), merged `2ab1232e`. Five rule tests failed first; `prism:check`, `verify:fast`, assets, build and ten browser smokes passed; hosted CI green on `3ee16303`. Recorded readings unchanged; nothing is saved. |
| GAM-01 | 75810 | Claude | 2026-12-24T11:06:41Z | 2026-12-24T12:11:01Z | COMPLETED: ten goals for the size of the city and for a year of doing well. | [#774](https://github.com/danielmartinez-maker/Civic-Foundry/pull/774), merged `58912dac`. Four rule tests failed first; `prism:check`, `verify:fast`, assets, build and ten browser smokes passed; hosted CI green on `65ce9770`. With goals off, all 430 recorded saves were unchanged. Optional save field `goals`. |
| UX-02 | 84088 | Claude | 2026-12-24T12:11:26Z | 2026-12-24T13:01:35Z | COMPLETED: undo for edits on the map, with a button and Ctrl+Z. | [#777](https://github.com/danielmartinez-maker/Civic-Foundry/pull/777), merged `315634b1`. Five rule tests failed first; `prism:check`, `verify:fast`, assets, build and ten browser smokes passed; hosted CI green on `20504752`. Futures unchanged; nothing new is saved. |
| RSK-01 | 83370 | Claude | 2026-12-24T13:02:13Z | 2026-12-24T14:10:34Z | COMPLETED: droughts by the source of each water plant, and saving water. | [#780](https://github.com/danielmartinez-maker/Civic-Foundry/pull/780), merged `ab516085`. Three rule tests failed first; `prism:check`, `verify:fast`, assets, build and ten browser smokes passed; hosted CI green on `92233f75`. With droughts off, all 430 recorded readings were unchanged. Optional save field `waterSaving`. |
| UX-02 | 37644 | Claude | 2026-12-24T14:11:04Z | 2026-12-24T15:08:50Z | COMPLETED: previews of what an edit does and costs. | [#783](https://github.com/danielmartinez-maker/Civic-Foundry/pull/783), merged `cdbcf2a6`. Four tests failed first; every edit in the recorded cities matches its preview, with their futures unchanged; `prism:check`, `verify:fast`, assets, build and ten browser smokes passed; hosted CI green on `2f388b87`. Nothing is saved. |
| GAM-01 | 77488 | Claude | 2026-12-24T15:09:59Z | 2026-12-24T16:02:48Z | COMPLETED: five save slots and an autosave in the browser. | [#786](https://github.com/danielmartinez-maker/Civic-Foundry/pull/786), merged `2efc0e59`. Four tests failed first; `prism:check`, `verify:fast`, assets, build and ten browser smokes passed; hosted CI green on `778b7338`. Slots hold usual saves in IndexedDB; the save format is unchanged. |
| RSK-01 | 37628 | Claude | 2026-12-24T16:03:14Z | 2026-12-24T17:12:39Z | COMPLETED: storms that break worn plants and block streets, and crews that stand by. | [#789](https://github.com/danielmartinez-maker/Civic-Foundry/pull/789), merged `32091e23`. Five rule tests and three panel tests failed first; with storms off, all recorded futures were unchanged; `prism:check`, `verify:fast`, assets, build and ten browser smokes passed; hosted CI green on `0c5ff12c`. One optional save field, format unchanged. |
| GAM-01 | 32196 | Claude | 2026-12-24T17:12:56Z | 2026-12-24T18:22:20Z | COMPLETED: easy, normal and hard cities, and a sandbox. | [#792](https://github.com/danielmartinez-maker/Civic-Foundry/pull/792), merged `68028830`. Tests of rules and texts failed first; recorded futures unchanged; `prism:check`, `verify:fast`, assets, build and ten browser smokes passed; hosted CI green on `9af2488d`. Optional save field `difficulty`, format unchanged. |
| UX-04 | 88339 | Claude | 2026-12-24T18:22:56Z | 2026-12-24T19:17:23Z | COMPLETED: a search for tools, panels, layers, problems and places, and kinds of news that can be muted. | [#795](https://github.com/danielmartinez-maker/Civic-Foundry/pull/795), merged `91b6bf68`. Seven tests failed first; `prism:check`, `verify:fast`, assets, build and ten browser smokes passed; hosted CI green on `b92a2421`. The browser keeps what is muted; saves are unchanged. |
| UX-02 | 36414 | Claude | 2026-12-24T19:17:53Z | 2026-12-24T20:22:05Z | COMPLETED: redo for edits on the map that were undone, with a button, Ctrl+Y and Ctrl+Shift+Z. | [#798](https://github.com/danielmartinez-maker/Civic-Foundry/pull/798), merged `3c202f45`. Four tests failed first; `prism:check`, `verify:fast`, assets, build and ten browser smokes passed; hosted CI green on `4636884e`. Nothing is saved. |
| UX-05 | 42161 | Claude | 2026-12-24T20:22:46Z | 2026-12-24T22:51:10Z | COMPLETED: colors of map layers from orange to blue, with stripes on the worst values, on the flat map and in 3D. | [#802](https://github.com/danielmartinez-maker/Civic-Foundry/pull/802), merged `ee2d8c38`. Three new tests and a stricter one failed first; a simulation of color blindness checks the colors; `prism:check`, `verify:fast`, assets, build and ten browser smokes passed; hosted CI green on `00d3c0cc`. The browser keeps the choice; saves are unchanged. |
| POL-03 | 81372 | Claude | 2026-12-24T22:51:47Z | 2026-12-25T00:00:45Z | COMPLETED: one paid campaign about one topic in the six months before an election, which then weighs twice in the votes. Council votes remain AVAILABLE. | [#807](https://github.com/danielmartinez-maker/Civic-Foundry/pull/807) claim; [#810](https://github.com/danielmartinez-maker/Civic-Foundry/pull/810), merged `dd818b95`. Five tests of the rules failed first; `prism:check` (496 tests), `verify:fast`, assets, build and ten browser smokes passed; hosted CI green on `baee0b76`. One optional save field, no new format. |
| AUD-01 | 99537 | Claude | 2026-12-25T00:01:17Z | 2026-12-25T00:55:57Z | COMPLETED: sounds of traffic, trams, building sites, people, rain and wind that follow what is on the screen, made by the game itself. Music, volumes for each kind and subtitles remain AVAILABLE. | [#812](https://github.com/danielmartinez-maker/Civic-Foundry/pull/812) claim; [#813](https://github.com/danielmartinez-maker/Civic-Foundry/pull/813), merged `2c31ab5f`. Seven tests of the mix and the sounds failed first; `prism:check` (504 tests), `verify:fast`, assets, build and ten browser smokes passed; hosted CI green on `66233419`. Presentation only. Nobody has judged the sounds by ear yet. |
| TOU-01 | 97985 | Claude | 2026-12-25T00:56:31Z | 2026-12-25T02:40:03Z | COMPLETED: hotels, visitors who drive in by how much there is to see and how well the city works, trips to shops, spending and room tax. Other ways to arrive, visits to parks, what hotels use and a rate that players set remain AVAILABLE. | [#815](https://github.com/danielmartinez-maker/Civic-Foundry/pull/815) claim; [#818](https://github.com/danielmartinez-maker/Civic-Foundry/pull/818), merged `ac417dbc`. Nine of the first ten tests of the rules failed first; `prism:check` (519 tests) and `verify:fast` passed on `23541a93`, assets, build and ten browser smokes on `04bfa535`, after which only test files changed; hosted CI green on `23541a93`. Optional save fields, no new format. `futures.txt` was recorded again, because the random player has two more tools and offices lost two pictures. |
| GOV-03 | 41670 | Claude | 2026-12-25T02:40:38Z | 2026-12-25T03:43:39Z | COMPLETED: grants from the region for what a city lacks, half at once and half when it is done in time, and paying the first half back. Transfers, applying for grants and broader tax policy remain AVAILABLE. | [#820](https://github.com/danielmartinez-maker/Civic-Foundry/pull/820) claim; [#821](https://github.com/danielmartinez-maker/Civic-Foundry/pull/821), merged `b0a99129`. Eight of nine tests of the rules failed first; `prism:check` (530 tests), `verify:fast`, assets, build and ten browser smokes passed; hosted CI green on `a5b36aba`. One optional save field, no new format. `futures.txt` was recorded again, because cities get offers. |
| TOU-03 | 54542 | Claude | 2026-12-25T03:43:50Z | 2026-12-25T04:55:27Z | COMPLETED: festivals in parks for a date and a ticket price, with residents and guests who travel there and pay, and more visitors before it. A calendar of events, other places and refunds remain AVAILABLE. | [#823](https://github.com/danielmartinez-maker/Civic-Foundry/pull/823) claim; [#824](https://github.com/danielmartinez-maker/Civic-Foundry/pull/824), merged `0084a890`. All twelve tests of the rules and the Inspector failed first; `prism:check` (542 tests), `verify:fast`, assets, build and ten browser smokes passed; hosted CI green on `990e6826`. One optional save field, no new format. `futures.txt` was recorded again, because the random player plans festivals; without that it did not change. |
| TOU-02 | 60799 | Claude | 2026-12-25T04:55:50Z | 2026-12-25T06:39:29Z | COMPLETED: a stadium beside a road with a club that plays every four months, a ticket price, fans who travel there and pay, and more visitors before a match. Conventions, more clubs and leagues remain AVAILABLE. | [#826](https://github.com/danielmartinez-maker/Civic-Foundry/pull/826) claim; [#829](https://github.com/danielmartinez-maker/Civic-Foundry/pull/829) merged at `ca5071c45e580fab075cf84114a43e279dbbd06d`. At `45757bd9`: verify gates passed with 565 Rust tests, 0 failed, and all eleven browser smokes passed. Optional save field, format stays 1. |
| EDU-02 | 98486 | Claude | 2026-12-25T06:39:29Z | 2026-12-25T08:25:39Z | COMPLETED: a college beside a road that teaches workers a trade or a degree. They travel there, graduates count as workers with the next higher skill, and firms that lack staff get more done with them. Universities, tuition fees and students from outside remain AVAILABLE. | [#832](https://github.com/danielmartinez-maker/Civic-Foundry/pull/832) claim; [#833](https://github.com/danielmartinez-maker/Civic-Foundry/pull/833) merged at `a894a6d5111288465d75b725e1898e08d89defd7`. At `ff2b556b`: verify gates passed with 584 Rust tests, 0 failed, and all eleven browser smokes passed. Optional save field, format stays 1. |
| POL-04 | 63291 | Claude | 2026-12-25T08:21:36Z | 2026-12-25T09:28:46Z | COMPLETED: petitions of residents of a service district, which the mayor promises or declines, and which change how that district votes in the next election. Lobbying and petitions of firms remain AVAILABLE. | [#834](https://github.com/danielmartinez-maker/Civic-Foundry/pull/834) claim; [#836](https://github.com/danielmartinez-maker/Civic-Foundry/pull/836) merged at `4f370d6ed0ed0c90fce74db6a3c399e2e798ad0c`. At `fc2510c5`: verify gates passed with 597 Rust tests, 0 failed, and all eleven browser smokes passed. Optional save field, format stays 1. |
| UX-05 | 15732 | Claude | 2026-12-25T09:28:09Z | 2026-12-25T10:34:13Z | COMPLETED: texts and panels up to 150% as large, a strong contrast, and enough contrast for all texts of the usual look. Texts on the map and screen readers for the map remain AVAILABLE. | [#837](https://github.com/danielmartinez-maker/Civic-Foundry/pull/837) claim; [#839](https://github.com/danielmartinez-maker/Civic-Foundry/pull/839) merged at `49a2e4b09d3b784c1ea9dd0f1dd5790f1ab988b5`. At `1a9f1650`: verify gates passed with 600 Rust tests, 0 failed, and all eleven browser smokes passed. Saves do not change. |
| LIF-01 | 85645 | Claude | 2026-12-25T10:22:58Z | 2026-12-25T12:24:12Z | COMPLETED: public libraries with opening hours, the residents who travel to them, and what they are worth to homes. Other places for leisure remain AVAILABLE. | [#840](https://github.com/danielmartinez-maker/Civic-Foundry/pull/840) claim; [#842](https://github.com/danielmartinez-maker/Civic-Foundry/pull/842) merged at `ca067b24d328b487db85eb3d3fb4590b3ec75b7d`. At `c5fe0dbf`: verify gates passed with 615 Rust tests, 0 failed, and all eleven browser smokes passed; hosted CI green. Saves get an optional field, without a new format. |
| POL-05 | 29873 | Claude | 2026-12-25T12:15:51Z | 2026-12-25T13:32:20Z | COMPLETED: referendums about higher taxes and new bonds while the council watches the money. Protests and other votes remain AVAILABLE. | [#843](https://github.com/danielmartinez-maker/Civic-Foundry/pull/843) claim; [#845](https://github.com/danielmartinez-maker/Civic-Foundry/pull/845) merged at `0262c51fb44000057855c8da61c3231c5c69223d`. At `a29c9e1e`: verify gates passed with 630 Rust tests, 0 failed, and all eleven browser smokes passed; hosted CI green. Saves get an optional field, without a new format. |
| ECO-06 | 58879 | Zonko-Sol-Economics | 2026-12-24T06:46:44.196Z | 2026-12-24T07:49:51.424Z | COMPLETED: Exact Rust supplier shortlist and frontage caching. | Claim #745; implementation [#750](https://github.com/danielmartinez-maker/Civic-Foundry/pull/750) merged 475e26d88f4ba8d587a4743efa7f1bc8a5bf6608; exact green CI 51537467057 and Windows 51537467075. Runtime tree verified byte-identical on actual main. Local 171 city tests passed, 0 failed, 2 ignored on prior prospective; final exact refreshed hosted pass includes REA-05. Same-binary non-LTO 5,000 firms × 500 orders lookup median 35,502→1,379 µs including cache build; 25.7× lookup only. Exact ordered quotes and full dispatch/save equality. No save/future/dependency change; see [ECO06 supplier index](ECO06_SUPPLIER_INDEX.md). |
| MOD-03 | 38163 | Zonko-Sol-RustReplay | 2026-12-24T07:00:36Z | 2026-12-24T08:06:15Z | COMPLETED: Native Rust replay audit (bounded input, deterministic JSON, exact checkpoint reload comparisons). | Claim #749; implementation #753 merged cd04abae05ee363fa132d6294ec5d7c12f5e3b12. Exact hosted CI 51539610566 and Windows 51539610597 green. Focused 6/6 and strict Clippy on accepted, REA-composed, ECO-composed and merged MOB-composed 452e8c86. Living 51 ticks and legacy V29 5k fixture 15 ticks exact. Postmerge runtime bytes equal tested tree, repeated MOB-composed replay output matched byte-for-byte. Input SHA unchanged. No runtime/save change. |
| MOB-06 | 34078 | Zonko-Sol-Transit-Dec24 | 2026-12-24T06:18:58.368Z | 2026-12-24T08:06:37.000Z | COMPLETED: deterministic tick-local fleet scheduling index. | Claim #741; #747 merged `452e8c86d9b2d4abf493e286e050ae72da51105b`. Exact hosted CI 51539605477 and Windows 51539605478 passed. Refreshed runtime matched; actual main focused release 2 passed, 0 failed, 1 ignored manual benchmark. Prior full city release 164 passed, Clippy and formatting passed. 1,000 lines/6,000 units 29.885→7.303 ms (4.09x), small workload overhead 0.013ms. No save change. |
| PRF-05 | 96459 | Zonko-Sol-Recovery-Dec24 | 2026-12-24T07:36:09Z | 2026-12-24T08:35:33Z | COMPLETED: explicit bounded browser-save recovery, no raw slot writes or automatic downgrade. Regression dashboards and broader crash recovery remain AVAILABLE. | Claim [#752](https://github.com/danielmartinez-maker/Civic-Foundry/pull/752), implementation [#758](https://github.com/danielmartinez-maker/Civic-Foundry/pull/758) merged `cc855c5751b04d63390c6a57e404326c115d133b`. Exact hosted CI [51544234041](https://github.com/danielmartinez-maker/Civic-Foundry/actions/runs/51544234041) and Windows [51544234047](https://github.com/danielmartinez-maker/Civic-Foundry/actions/runs/51544234047) green. Actual main tree verified, runtime/test blobs byte-identical. Local RED browser observed, production build, Rust web Clippy/format, fast 69/69, Chromium 1600×1000 and 1024×650 passed including raw-slot preservation, future-version refusal and async cancellation. Recovery timings 399.4 / 266.9 ms controlled 24×24 fixture; no general speed claim. Save format 1 unchanged. |
| CIV-02 | 94234 | Zonko-Sol-Services-Dec24 | 2026-12-24T07:50:34.165Z | 2026-12-24T08:56:55Z | COMPLETED: bounded stable Rust procurement ranking and single view/target derivation. | Claim #757; implementation [#761](https://github.com/danielmartinez-maker/Civic-Foundry/pull/761) merged `0308079f983607cc43084163e28a5f4e9ac067a4`. Exact `a0ceaea925d3fb4441679a1c461c9b0d6c4d8014` hosted CI [51547052194](https://github.com/danielmartinez-maker/Civic-Foundry/actions/runs/51547052194) and Windows [51547052143](https://github.com/danielmartinez-maker/Civic-Foundry/actions/runs/51547052143) passed. Final eight-package composite local: Node 69 passed, Rust 412 passed, 0 failed, 6 configured skips, plus replay example 6/6 passed, formatting/Clippy/assets and all played/futures passed; production WASM build, browser recovery and procurement binding passed at 1600×1000 and 1024×650. Actual main matches tested runtime byte-for-byte. 20,000-candidate ranking 9.847→1.364ms median first run (5.7–8.2× repeats; ranking only). No save or simulation change. |
| UX-04 | 56372 | Grok | 2026-12-24T21:33:03Z | 2026-12-24T22:05:21Z | COMPLETED: search for occupied homes, streets, service districts, transit lines and people. Results of edits in the news remain AVAILABLE. | [#801](https://github.com/danielmartinez-maker/Civic-Foundry/pull/801) claim; [#803](https://github.com/danielmartinez-maker/Civic-Foundry/pull/803) merged `b085776b`. Search and resident tests passed; clippy, rustfmt and the wasm check passed locally; hosted CI green on `a7a316f4` (acceptance, package, rust). Nothing is saved. |
| UX-04 | 70875 | Grok | 2026-12-24T22:44:51Z | 2026-12-24T23:38:34Z | COMPLETED: the last 20 messages after an edit or a save, such as "City saved", in the news. Land parcel layers in search remain AVAILABLE. | [#805](https://github.com/danielmartinez-maker/Civic-Foundry/pull/805) claim; [#808](https://github.com/danielmartinez-maker/Civic-Foundry/pull/808) merged `bffaa87f`. `news::tests` passed; hosted CI green on `16841842` (acceptance, package, rust). Nothing is saved. |
| UX-04 | 31771 | Grok | 2026-12-24T23:53:37Z | 2026-12-25T01:21:32Z | COMPLETED: search finds the land parcel layers Cadastre, Zoning envelope and Redevelopment and shows that layer. | [#811](https://github.com/danielmartinez-maker/Civic-Foundry/pull/811) claim; [#816](https://github.com/danielmartinez-maker/Civic-Foundry/pull/816) merged `e73edf32`. `search::tests` and `news::tests` passed; clippy, rustfmt and the wasm check passed locally; hosted CI green on `baf3b73a` (acceptance, package, rust). Nothing is saved. |
| GFX-02 | 53462 | Zonko-Rust-FrameAudit | 2026-12-25T05:05:09Z | 2026-12-25T06:12:08Z | COMPLETED: bounded order-preserving flat WebGL2 atlas batching, original-shader software fallback and per-device GPU calibration. Broader instancing and hardware FPS/VRAM verification remain AVAILABLE. | Claim [#827](https://github.com/danielmartinez-maker/Civic-Foundry/pull/827); implementation [#828](https://github.com/danielmartinez-maker/Civic-Foundry/pull/828) merged `d39f3bd4c0089705bf50b13f4fe5c703446f70a4`. Exact hosted [CI 51734890079](https://github.com/danielmartinez-maker/Civic-Foundry/actions/runs/51734890079) and [Windows 51734890097](https://github.com/danielmartinez-maker/Civic-Foundry/actions/runs/51734890097) green; preview/head/main trees identical. Local exact npm run verify: 549 Rust + 69 Node, zero failures, 6 manual ignored, fmt/Clippy/assets/WASM pass. Real Chromium RED 218→218; exact forced 226→7 and 222→7, software 226→226, restoration and save conservation. 5,000-resident overview forced 741→9 / 515→6 draws with unchanged vertices; nine map crops max channel difference 1/255. Forced software pacing regression avoided by automatic fallback; no hardware or total FPS multiplier claimed. No save, simulation, dependency or asset change. [Evidence](GFX02_ATLAS_BATCHING.md). |
