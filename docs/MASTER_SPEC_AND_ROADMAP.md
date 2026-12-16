Warning: truncated output (original token count: 90740)
Total output lines: 2385

# Civic Foundry — Canonical Product Specification and Delivery Roadmap

Revision: 2026-12-16. This document is the canonical **product scope, work selection and claim register**. Technical authority remains accepted code, fresh verification, architecture and save contracts. This is a target specification, not a statement that every described feature exists.

## 1. Product contract

Civic Foundry is a deterministic, systems-heavy city, metropolitan and regional simulator. The player governs a living city through infrastructure, regulation, budgets, political institutions and investment. Private households, people, firms and developers respond to incentives and physical constraints rather than spawning because a score crosses a threshold. The game must support both readable sandbox play and consequential long-horizon governance.

Core loop: observe → diagnose → plan → preview → commit typed command → operate → inspect consequences → adapt. Time scales range from vehicle movement to decades of urban change. No universal perfect-city score; scenarios use explicit fiscal, accessibility, housing, environmental and social objectives. Every measurable outcome has a causal trace. The model must distinguish fictional individual state, weighted/aggregate distant populations and presentation-only detail.

### Non-negotiable architecture

- One authoritative owner per fact; typed commands and immutable read models. No renderer-driven outcomes, duplicate authoritative ledgers or accidental compatibility cutovers.
- Deterministic stable ordering, integer cents and conserved integer/weighted physical quantities as appropriate; seeded simulation RNG, never wall-clock inputs. Claim PIN randomness is **repository coordination only**, not simulation RNG.
- Explicit units, cadence, spatial scope, boundary flows, rounding and missing-data rules. Each new state owner participates in transaction checkpoints, invariant checks and save migration. Do not reinterpret existing save versions.
- Keep existing playable systems working until the replacement passes parity and acceptance. Preserve frozen compatibility oracles. Follow AGENTS.md, architecture and tooling guards; no new dependencies or TypeScript files unless explicitly authorized.
- UI and graphics consume authoritative snapshots; expose bottlenecks, cause, magnitude, time and affected entities. Provide clear errors, keyboard access, redundant visual encodings and adjustable motion.
- Native Prism authority transfers require an explicit reviewed decision; native hashes or mirrors alone are not proof of cutover.

## 2. Status and evidence policy

The baseline below is a documentation-derived snapshot, not a fresh execution of tests. Read current main, `src/save/save.ts`, current PRs and actual source before selecting work. On the audited README the head envelope was V27 (wastewater); never use that number as a new save reservation without checking code. 0A/1R/2R and desktop GPU are documented implemented; 3R/4R/7R and six 6R slices await acceptance; 5R/8/9 are incomplete; P1 is derived only. Later phases are targets. Existing historical plans can use obsolete numbering; map by behavior and authority, never by number alone.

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

| KRN-01 | AVAILABLE | - | - | - | - | Stable entity identifiers; save version allocation | - |
| KRN-02 | CLAIMED | 86548 | ChatGPT-GPT-6 | 2026-12-16T16:45:03.436Z | feature/krn-02-86548-bounded-journal-rng-audit | Bounded deterministic event retention and RNG continuity audit; src/simulation/kernel/DomainEventJournal.ts, src/simulation/kernel/RandomStreamRegistry.ts, tests/kernel-command-event.test.ts, tests/kernel-core-integration.test.ts, docs/KRN02_RNG_JOURNAL.md, docs/MASTER_SPEC_AND_ROADMAP.md; no persisted state, save migration, dependencies or new TS files | - |
| KRN-03 | DONE | 64455 | Zonko | 2026-12-16T17:03:40Z | fix/krn-03-64455-atomic-save-rejection | Current-save adversarial corpus and atomic failed-load continuation through existing hydration; own tests/save-v9-adversarial.test.ts and dedicated fixtures/smoke, no save schema change | [#263](https://github.com/danielmartinez-maker/Civic-Foundry/pull/263), merged `fe8f1ed3c4f56802da323445601b96100b5b9ef7`; 9 focused, 1219 verify:fast passed, 1 native-addon skip; build and dedicated Chromium rejection/recovery passed; exact main CI 49854086729 and Windows 49854087388 passed. This closes the claimed save-load verification slice only. |
| KRN-04 | AVAILABLE | - | - | - | - | long-horizon replay; fault recovery | - |
| WLD-01 | AVAILABLE | - | - | - | - | Large regional maps; terrain sculpting | - |
| WLD-02 | AVAILABLE | - | - | - | - | geological resources; realistic watersheds | - |
| WLD-03 | AVAILABLE | - | - | - | - | coastal erosion; geographic import | - |
| WLD-04 | DONE | 18228 | ChatGPT-GPT-6 | 2026-12-16T16:47:04.299Z | feature/wld-04-18228-land-suitability | Read-only land-suitability classification and terrain-based feasibility gating; src/world/terrain/SoilModel.ts, src/world/foundation/WorldFoundation.ts, src/simulation/development/DevelopmentFeasibilitySystem.ts, src/simulation/core/SimulationCoreBase.ts, tests/world-terrain.test.ts, tests/world-cost-integration.test.ts, docs/WLD04_LAND_SUITABILITY.md, roadmap; no persisted state/save version | Merged PR #269 on 2026-12-16 UTC, SHA a7bcb24fc822f94705c61f19186556f9e317de16; Node 24 focused tests 14 passed/0 failed; npm run verify:fast 1220 passed/0 failed/1 skipped; GitHub CI acceptance, native Clang/MSVC, Windows x64 package: passed; no new save version |
| URB-01 | AVAILABLE | - | - | - | - | Local topology reconciliation; automatic site assembly | - |
| URB-02 | AVAILABLE | - | - | - | - | setback/FAR/height/parking controls; easements | - |
| URB-03 | AVAILABLE | - | - | - | - | subdivision; land readjustment | - |
| URB-04 | AVAILABLE | - | - | - | - | historic preservation; lifecycle feedback into rents/taxes | - |
| URB-05 | AVAILABLE | - | - | - | - | nonresidential relocation | - |
| TRN-01 | AVAILABLE | - | - | - | - | Road wear and resurfacing; actual weather coupling | - |
| TRN-02 | AVAILABLE | - | - | - | - | road hierarchy and design speeds; turn restrictions | - |
| TRN-03 | AVAILABLE | - | - | - | - | reversible lanes; roundabouts | - |
| TRN-04 | AVAILABLE | - | - | - | - | dedicated freight lanes; tolls | - |
| TRN-05 | AVAILABLE | - | - | - | - | curb logistics; traffic demand management | - |
| TRN-06 | AVAILABLE | - | - | - | - | construction closures; road safety | - |
| TRN-07 | AVAILABLE | - | - | - | - | accessibility | - |
| CIV-01 | AVAILABLE | - | - | - | - | Civic workers integrated into employment; school enrollment and graduation | - |
| CIV-02 | AVAILABLE | - | - | - | - | service districts; procurement and asset replacement | - |
| CIV-03 | AVAILABLE | - | - | - | - | fire prevention; mutual aid | - |
| CIV-04 | AVAILABLE | - | - | - | - | ambulance triage; recycling markets | - |
| CIV-05 | AVAILABLE | - | - | - | - | hazardous waste; landfill closure and remediation | - |
| MOB-01 | AVAILABLE | - | - | - | - | Taxi and ride-hailing; trolleybus | - |
| MOB-02 | AVAILABLE | - | - | - | - | trams; metro | - |
| MOB-03 | AVAILABLE | - | - | - | - | commuter rail; intercity rail | - |
| MOB-04 | AVAILABLE | - | - | - | - | ferries; cycling networks | - |
| MOB-05 | AVAILABLE | - | - | - | - | step-free stations; integrated fares | - |
| MOB-06 | AVAILABLE | - | - | - | - | timed transfers; depot scheduling | - |
| MOB-07 | AVAILABLE | - | - | - | - | maintenance; platform capacity | - |
| MOB-08 | AVAILABLE | - | - | - | - | intermodal terminals | - |
| ECO-01 | AVAILABLE | - | - | - | - | Expand sector and occupation taxonomy; wage bargaining | - |
| ECO-02 | AVAILABLE | - | - | - | - | productivity and capital equipment; intermediate goods | - |
| ECO-03 | AVAILABLE | - | - | - | - | inventory spoilage; business formation and exit | - |
| ECO-04 | AVAILABLE | - | - | - | - | regional competition; business taxes | - |
| ECO-05 | AVAILABLE | - | - | - | - | unemployment duration; training | - |
| ECO-06 | AVAILABLE | - | - | - | - | inflation and price formation; input substitution | - |
| ECO-07 | AVAILABLE | - | - | - | - | supply shocks | - |
| REA-01 | AVAILABLE | - | - | - | - | Actual schedule delays coupled to construction; lease contracts | - |
| REA-02 | AVAILABLE | - | - | - | - | arrears and eviction with due process; commercial leases | - |
| REA-03 | AVAILABLE | - | - | - | - | refinancing; foreclosures | - |
| REA-04 | AVAILABLE | - | - | - | - | property assessment appeals; institutional ownership | - |
| REA-05 | AVAILABLE | - | - | - | - | vacancies; affordable housing | - |
| REA-06 | AVAILABLE | - | - | - | - | developer competition; redevelopment and displacement | - |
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
| UTL-03 | AVAILABLE | - | - | - | - | pumping; source yield | - |
| UTL-04 | AVAILABLE | - | - | - | - | storage; metering/tariffs | - |
| UTL-05 | AVAILABLE | - | - | - | - | maintenance, crews and failures; reuse | - |
| UTL-06 | AVAILABLE | - | - | - | - | easements; network redundancy | - |
| ENV-01 | AVAILABLE | - | - | - | - | Weather seasons and climate forcing; heat islands | - |
| ENV-02 | AVAILABLE | - | - | - | - | air, water and noise pollution; emissions inventory | - |
| ENV-03 | AVAILABLE | - | - | - | - | groundwater depletion; habitat fragmentation | - |
| ENV-04 | AVAILABLE | - | - | - | - | green corridors; remediation | - |
| ENV-05 | AVAILABLE | - | - | - | - | climate adaptation; environmental impact assessments | - |
| ENV-06 | AVAILABLE | - | - | - | - | carbon policies | - |
| GOV-01 | AVAILABLE | - | - | - | - | Fund accounting; operating/capital budgets | - |
| GOV-02 | AVAILABLE | - | - | - | - | debt service and bond issuance; procurement | - |
| GOV-03 | AVAILABLE | - | - | - | - | grants and transfers; tax bases and collection | - |
| GOV-04 | AVAILABLE | - | - | - | - | pensions; fiscal rules | - |
| GOV-05 | AVAILABLE | - | - | - | - | audits; credit ratings | - |
| GOV-06 | AVAILABLE | - | - | - | - | budget negotiations; municipal default and recovery | - |
| POL-01 | AVAILABLE | - | - | - | - | Districts and constituencies; issue preferences | - |
| POL-02 | AVAILABLE | - | - | - | - | turnout and elections; parties and coalitions | - |
| POL-03 | AVAILABLE | - | - | - | - | council votes; campaigning | - |
| POL-04 | AVAILABLE | - | - | - | - | lobbying; petitions | - |
| POL-05 | AVAILABLE | - | - | - | - | protests; referendums | - |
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
| ANA-02 | AVAILABLE | - | - | - | - | origin-destination matrices; fiscal forecasts | - |
| ANA-03 | DONE | 25959 | Zonko | 2026-12-16T17:53:12Z | feature/ana-03-25959-project-stress-test | Read-only development project appraisal: existing pro forma provenance, break-even and explicit value/cost downside; src/ui/Inspector.ts, tests/development-policy-presentation.test.ts, dedicated doc; no simulation or save changes | Focused tests 4 passed; verify:fast 1250 passed, 0 failed, 1 native-addon skip; production build and real Chromium selected-project read-only smoke passed; no save version change. Merged [#285](https://github.com/danielmartinez-maker/Civic-Foundry/pull/285) at `5951c2e8ec7f1268fa9f2b01b78bc6e92bbbd28d`; CI 49864848649 and Windows packaged smoke 49864848625 passed. |
| ANA-04 | DONE | 43025 | Zonko | 2026-12-16T18:25:42.930Z | feature/ana-04-43025-housing-comparison | Read-only city housing comparison: pin one session baseline and compare live housed/unplaced residents, cost burden and income-band placement using existing housing snapshots and distribution overlays. Own src/ui/LandHousingPanel.ts, src/ui/LandHousingUiController.ts, tests/land-housing-presentation.test.ts, tests/smoke/phase7_land_housing_smoke.py, dedicated docs and this row. No renderer, simulation or save changes. | Focused 13 passed; verify:fast 1253 passed, 0 failed, 1 native-addon skip; production build and phase-seven Chromium smoke passed at 1680×1050 and 1024×650, including keyboard pin/replace/clear, unchanged save, and reset on load. Session-only snapshot; existing distribution overlays unchanged. Merged [#288](https://github.com/danielmartinez-maker/Civic-Foundry/pull/288) at `09570691a6294361b2649b89b20ac317bac10178`; CI 49875990542 and Windows package/smoke 49875990431 passed. |
| ANA-05 | IN_PROGRESS | 37773 | Codex-GPT-6 | 2026-12-16T19:03:53Z | feature/ana-05-37773-parcel-access-alerts | Read-only parcel road-frontage accessibility diagnostics and actionable alerts using existing cadastral and road references; src/ui/ParcelInspector.ts, tests/urban-fabric-presentation.test.ts, dedicated docs and roadmap; no authoritative state or save change | - |
| ANA-06 | AVAILABLE | - | - | - | - | reproducible exports; performance diagnostics | - |
| MOD-01 | AVAILABLE | - | - | - | - | Map and scenario editor; terrain/import tools | - |
| MOD-02 | AVAILABLE | - | - | - | - | scripted objectives; historical starts | - |
| MOD-03 | AVAILABLE | - | - | - | - | replay timeline; sandbox and challenge modes | - |
| MOD-04 | AVAILABLE | - | - | - | - | data-driven assets; validated mod manifests | - |
| MOD-05 | AVAILABLE | - | - | - | - | compatibility and dependency resolution; safe scripting | - |
| MOD-06 | AVAILABLE | - | - | - | - | localization | - |
| LIF-01 | AVAILABLE | - | - | - | - | Restaurants, cafes, nightlife, libraries, museums, cinemas, theaters, religious venues, markets, festivals, clubs, sports, public gatherings; hours, capacity, staffing, prices, trip demand | - |
| LIF-02 | AVAILABLE | - | - | - | - | cultural funding; neighborhood traditions | - |
| ARC-01 | AVAILABLE | - | - | - | - | Regional architectural families; eras and material palettes | - |
| ARC-02 | AVAILABLE | - | - | - | - | procedural facade grammar; rooflines and setbacks | - |
| ARC-03 | AVAILABLE | - | - | - | - | adaptive reuse; landmarks | - |
| ARC-04 | AVAILABLE | - | - | - | - | lot-fit variants; building aging | - |
| ARC-05 | AVAILABLE | - | - | - | - | interiors as occupancy abstractions; modular asset kits | - |
| ARC-06 | AVAILABLE | - | - | - | - | asset metadata and licensing | - |
| INT-01 | AVAILABLE | - | - | - | - | Airports, runways, gates, airline schedules, seaports, berths, container yards, customs, intermodal rail, international passengers, tariffs, exchange-rate scenarios, external demand, trade corridors | - |
| RSK-01 | AVAILABLE | - | - | - | - | Floods, drought, storms, heatwaves, earthquakes, wildfires, industrial incidents, epidemics, blackouts; evacuation routes | - |
| RSK-02 | AVAILABLE | - | - | - | - | shelters; emergency budgets | - |
| RSK-03 | AVAILABLE | - | - | - | - | insurance and recovery; resilience standards | - |
| RSK-04 | AVAILABLE | - | - | - | - | reconstruction | - |
| EDU-01 | AVAILABLE | - | - | - | - | Enrollment and attendance; progression | - |
| EDU-02 | AVAILABLE | - | - | - | - | vocational training; universities | - |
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
| HLT-03 | AVAILABLE | - | - | - | - | chronic illness; epidemics | - |
| HLT-04 | AVAILABLE | - | - | - | - | pharmaceuticals; staffing credentials | - |
| HLT-05 | AVAILABLE | - | - | - | - | insurance/coverage; mental health | - |
| HLT-06 | AVAILABLE | - | - | - | - | public health surveillance | - |
| TOU-01 | AVAILABLE | - | - | - | - | Hotels; visitor cohorts | - |
| TOU-02 | AVAILABLE | - | - | - | - | conventions; stadiums and clubs | - |
| TOU-03 | AVAILABLE | - | - | - | - | event calendars; ticket pricing | - |
| TOU-04 | AVAILABLE | - | - | - | - | venue economics; seasonal peaks | - |
| TOU-05 | AVAILABLE | - | - | - | - | destination accessibility; crowd management | - |
| HIS-01 | AVAILABLE | - | - | - | - | Historical start years; technology availability | - |
| HIS-02 | AVAILABLE | - | - | - | - | infrastructure vintages; changing construction methods | - |
| HIS-03 | AVAILABLE | - | - | - | - | vehicle transitions; demographic regimes | - |
| HIS-04 | AVAILABLE | - | - | - | - | energy transitions; archival city history | - |
| PUB-01 | AVAILABLE | - | - | - | - | Parks, plazas, pedestrian streets, tree canopy, benches, lighting, street vendors, waterfront access, playgrounds, accessibility, maintenance and public-space programming | - |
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
| GFX-01 | AVAILABLE | - | - | - | - | Retained chunks; batching | - |
| GFX-02 | AVAILABLE | - | - | - | - | instancing; texture atlases | - |
| GFX-03 | REVIEW | 53704 | ChatGPT-GPT-6 | 2026-12-16T16:55:43.180Z | feature/gfx-03-53704-precise-culling-lod | Pixel-accurate sprite and terrain culling, deterministic zoom LOD and observable counts; src/rendering/gpu/GpuWorldRenderer.ts, src/rendering/isometric/IsometricCulling.ts, tests/isometric-projection.test.ts, tests/desktop_gpu_runtime.test.ts, docs/ARCHITECTURE.md, docs/MASTER_SPEC_AND_ROADMAP.md; presentation-only, no saves | [PR #271](https://github.com/danielmartinez-maker/Civic-Foundry/pull/271) merged [dbfe72e](https://github.com/danielmartinez-maker/Civic-Foundry/commit/dbfe72ed877da774d97092e5a390f9e9c9f8ca7a) 2026-12-16; refreshed CI acceptance 1231 passed, 1 skipped, MSVC and Clang success; Windows x64 packaging success; quantitative GPU frame-time/VRAM evidence pending |
| GFX-04 | AVAILABLE | - | - | - | - | camera transitions; lighting/shadows | - |
| GFX-05 | AVAILABLE | - | - | - | - | weather and seasons; water rendering | - |
| GFX-06 | AVAILABLE | - | - | - | - | configurable depth of field; analytical overlays | - |
| GFX-07 | AVAILABLE | - | - | - | - | GPU picking; interpolation | - |
| GFX-08 | CLAIMED | 82761 | ChatGPT-GPT-6 | 2026-12-16T16:35:14.715869Z | feature/gfx-08-82761-visual-regression | tests/smoke/isometric_visual_smoke.py, tests/smoke/test_visual_regression.py, docs/GFX08_VISUAL_REGRESSION.md, docs/TEST_MATRIX.md, docs/MASTER_SPEC_AND_ROADMAP.md; presentation-only screenshots and visual parity, no save/state/dependencies/TS files | - |
| ART-01 | AVAILABLE | - | - | - | - | Building variants; vehicle fleets | - |
| ART-02 | AVAILABLE | - | - | - | - | street furniture; flora | - |
| ART-03 | AVAILABLE | - | - | - | - | terrain decals; modular facade kits | - |
| ART-04 | AVAILABLE | - | - | - | - | pedestrians; construction and emergency animations | - |
| ART-05 | AVAILABLE | - | - | - | - | asset metadata; licenses | - |
| ART-06 | DONE | 81221 | ChatGPT-GPT-6 | 2026-12-16T16:32:27.110Z | feature/art-06-81221-automated-atlas-validation | Automated procedural atlas SVG geometry, layout, provenance and metadata validation; tools/render_isometric_atlases.py, src/rendering/assets/AssetManifestValidation.ts, src/rendering/assets/AssetRegistry.ts, tests/isometric-assets.test.ts, tests/asset_policy.test.ts, docs/art/ASSET_BIBLE.md, docs/MASTER_SPEC_AND_ROADMAP.md; no save or simulation changes | Merged [PR #255](https://github.com/danielmartinez-maker/Civic-Foundry/pull/255) on 2026-12-16T17:24:43Z; accepted merge `b0c3605b61aff81e56f078c054352f4f092e3b3f`; [final acceptance + native CI 49855337370](https://github.com/danielmartinez-maker/Civic-Foundry/actions/runs/49855337370) and [Windows package 49855337231](https://github.com/danielmartinez-maker/Civic-Foundry/actions/runs/49855337231): 4/4 jobs green after transient external Clang download retry; npm run verify:fast (1,222 pass, 0 fail, 1 skip), npm run assets:check (8/8), production build, browser/visual smokes, native MSVC and Clang, Windows package smoke; no save or simulation change |
| AUD-01 | AVAILABLE | - | - | - | - | Spatial ambience; traffic, rail, weather, construction and crowd layers | - |
| AUD-02 | AVAILABLE | - | - | - | - | adaptive original music; audio priorities | - |
| AUD-03 | AVAILABLE | - | - | - | - | virtualization; volume groups | - |
| AUD-04 | AVAILABLE | - | - | - | - | subtitles and hearing accessibility | - |
| UX-01 | AVAILABLE | - | - | - | - | Workspace redesign; GIS overlays | - |
| UX-02 | AVAILABLE | - | - | - | - | command previews; undo where safe | - |
| UX-03 | AVAILABLE | - | - | - | - | planning tools; keyboard shortcuts | - |
| UX-04 | AVAILABLE | - | - | - | - | search; notifications | - |
| UX-05 | AVAILABLE | - | - | - | - | accessible contrast and patterns; scaling | - |
| UX-06 | DONE | 52730 | ChatGPT-GPT-6 | 2026-12-16T17:13:08.024Z | feature/ux-06-52730-accessible-motion-tooltips | src/app/GameApp.ts; src/styles.css; tests/desktop_gpu_runtime.test.ts; tests/smoke/phase6_smoke.py; docs/TESTING.md; presentation-only, no save version | Integrated PR #249 on 2026-12-16 at merge 721d99caa91c4b648145b1cc346f9eb3a1b2e810; final implementation 9e6f27f5b6891896093896d9f68f4513eb4babaa; npm run verify:fast passed (1217 pass, 0 fail, 1 skip); https://github.com/danielmartinez-maker/Civic-Foundry/actions/runs/49856230398 acceptance, asset, build, browser and native success; https://github.com/danielmartinez-maker/Civic-Foundry/actions/runs/49856230577 Windows package success; post-merge main CI to be confirmed by integrator |
| UX-07 | AVAILABLE | - | - | - | - | tutorials; localization-ready layouts | - |
| GAM-01 | AVAILABLE | - | - | - | - | Sandbox, campaign, historical scenarios, challenges, mayoral terms, achievement conditions, difficulty presets, onboarding, objective feedback, failure/recovery, save slots, scenario progression | - |
| PRF-01 | REVIEW | 56873 | ChatGPT-GPT-6 | 2026-12-16T16:59:13.690Z | feature/prf-01-56873-benchmark-fixtures | CPU seeded scenario benchmark, camera replay GPU/frame diagnostics; scripts/benchmark-simulation.mjs, tests/kernel-simulation.test.ts, tests/perf/camera_replay.py, tests/perf/README.md, docs/PERFORMANCE_BENCHMARKS.md, roadmap; no save/state changes | https://github.com/danielmartinez-maker/Civic-Foundry/pull/251 |
| PRF-02 | DONE | 81873 | ChatGPT-GPT-6 | 2026-12-16T16:41:42.531Z | feature/prf-02-81873-memory-spatial-budgets | Read-only reproducible memory/save-size and spatial index workload budgets; scripts/perf/memory-save-budgets.mjs, tests/perf-budget.test.mjs, docs/PERFORMANCE_BUDGETS.md, docs/MASTER_SPEC_AND_ROADMAP.md; no state/save changes or TS files | [PR #264](https://github.com/danielmartinez-maker/Civic-Foundry/pull/264), merged `43f1877afaa3c010a8f2fb2721ee91c420a7b7a5` on 2026-12-16T17:00:26Z; `npm run verify:fast` (1215 passed, 0 failed, 1 skipped); focused PRF-02 tests (3 passed, 0 failed); CI acceptance, native-msvc, native-clang-sanitized, package all passed |
| PRF-03 | AVAILABLE | - | - | - | - | incremental recompute; parallel read-only jobs | - |
| PRF-04 | CLAIMED | 89587 | ChatGPT-GPT-6 | 2026-12-16T16:30:57.189Z | feature/prf-04-89587-deterministic-soak | Deterministic reduction invariants and long-horizon replay/soak harness; scripts/repository/deterministic-soak.mjs, tests/kernel-random-invariant-snapshot.test.ts, docs/PRF04_SOAK.md, roadmap; no save or simulation ownership changes | - |
| PRF-05 | AVAILABLE | - | - | - | - | crash recovery; regression dashboards | - |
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

## 4. Detailed work packages

Each item is an independently claimable investigation/implementation slice. Split further if more than one authoritative owner or incompatible migration is needed. Scope and exact implementation plan must be verified on current main; the target is not permission to violate existing rules.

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
- Acceptance: exact fixture for normal operation, boundary/capacity case, failure/removal case, seeded repeatability and integration with adjacent domains; applicable save continuation and performance evidence. Demonstrate domain acceptance: No double title or occupancy; ledgers reconcile; underwriting and permits constrain projects; displacement ac…40740 tokens truncated…, prove no mutation.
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

Baseline: Gated native reference/shadow migration; TypeScript authority remains until approved transfer. Verify against current code and live PRs before implementation.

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
