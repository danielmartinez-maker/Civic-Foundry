# Civic Foundry — Organic Playtest Observations

Date: 2027-01-01 (session started ~01:15 CST)
Build: local clone `~/workspace/civic-screenshots-repo`, head `c82c54d3` (PR #1328 merged 2026-12-31 22:31 CST), production build served locally, headless Chromium 1920×1200.
Method: played only through the real UI — mouse clicks/drags on toolbar, map, panels, speed controls; keyboard for pause/undo/redo/rotate/search. No console commands, no state manipulation, no save editing, no debug hooks. HUD/panels/screenshots were read to decide moves, as a player would.
Severity: **High** = blocks or badly misleads normal play; **Medium** = recurring friction/confusion; **Low** = polish/minor.

## Run summary (Run 1 — organic growth)

- Started "Play populated city": Treasury $326,733, 161 citizens, tick 127, jobs 19/19, 75% unemployment, power 94%.
- Zoned residential/apartments/mixed/commercial/industrial along existing and new roads; built ~90 road cells; placed school, power plant, water plant, fire station, clinic, police, playground, recycling, library, roundabout, toll, metro station, bus depot; created a bus line; answered/attempted petitions; used News/City/Economy/Housing/Budget/Transit/Search panels, overlays, inspector, save/load.
- Growth: tick 1,184 → 218 citizens, $270,235, jobs 85/151, 21% unemp. Tick 2,576 → 256 citizens, $145,667, "Goal reached: Village!" Final tick 5,550 → **279 citizens**, Treasury **$0**, delta −$3,679, jobs 92/92, 37% unemp., waste 1% · 20,356 backlog, News badge 10.
- Population grew only 161 → 279 (+73%) over ~5,400 ticks despite extensive zoning/roads/services, while treasury bled to zero and never recovered. No browser/page errors in either run.

---

## A. First impressions / menu / onboarding

1. **[Medium] No city identity on start.** Menu offers difficulty and scenario buttons but no city name, seed, map size, or starting conditions summary. *Suggestion: show map size/seed/starting treasury/population per scenario, allow naming.*
2. **[Low] "Load saved city" disabled with no explanation** on a fresh profile; a new player doesn't know saves are per-browser. *Suggestion: tooltip "No saved city in this browser yet."*
3. **[Medium] Pause menu has no New Game / scenario switch.** After starting the tutorial, Menu only offers Restart tutorial / Resume city / Load saved city / Plan a bus route / Try a tax comparison / Show all keys — no way back to scenario select (populated/starter/Mountain Valley/Market Street) without reloading the page. Evidence: `run2b-mountain.png`. *Suggestion: add "New city…" with unsaved-changes warning.*
4. **[Low] Tutorial is good but text-only steps.** "First city · 1 of 6 — Explore a block" with Select Inspect/Back/Next/End tutorial is clear, but nothing highlights the target UI element on screen. *Suggestion: pulse/highlight the referenced tool.*
5. **[Medium] Tutorial language note is buried.** "First city tutorial only. El resto del juego está en inglés." only appears in the pause menu; Spanish-speaking players may expect full localization. *Suggestion: surface on main menu.*
6. **[Low] Menu HUD shows a fake city behind it** (Treasury $250,000, Citizens 0, Tick 0) which can be mistaken for a started game. Evidence: `00-menu.png`.

## B. HUD clarity

7. **[High] Treasury delta has no period.** "−$1,633" under treasury never says per month/tick/year, so players can't judge burn rate or runway. At final state delta −$3,679 with $0 treasury gave no "bankrupt in X" warning. *Suggestion: label "/month" and show months of runway when negative.*
8. **[High] Jobs line is confusing.** "19/19 · 75% unemp." reads as full employment and 75% unemployment simultaneously (filled/capacity vs workforce share). Later "85/151 · 21%" then "45/45 · 60%" — capacity collapses look like data errors. *Suggestion: "85 filled / 151 jobs · 21% of workers unemployed" plus workforce count.*
9. **[Medium] R/C/I bars unlabeled beyond letters**, no demand numbers, no tooltip values in HUD text; bars looked full while unemployment was 37–75%. *Suggestion: numeric demand + "why" tooltip.*
10. **[Medium] Utility bars icon-only.** Power/water/waste percentages with tiny icons; waste "100% · 0 backlog" later became "1% · 20356 backlog" — the % meaning flips from coverage to collection rate without label. *Suggestion: label each bar; format backlog with commas and units.*
11. **[Medium] Tick is the only clock.** No date/month/year/season in HUD; events say "in 54 ticks", "within 2 months", "election in 22 months" mixing units. *Suggestion: show Month/Year + season; convert event countdowns to dates.*
12. **[Low] Tick label is partially obscured** by speed-button tooltips ("Speed 4×…" covers "Tick 1,144"). Evidence: `run1b-run-4.png`.
13. **[Low] News badge counts problems but duplicates toast**; clicking toast does nothing — must know to open News panel. *Suggestion: make toast clickable to relevant panel/overlay.*
14. **[Medium] No bankruptcy/insolvency state.** Treasury sat at exactly $0 for ~2,300 ticks with delta −$3,679, waste backlog 20,356, population still growing, no bailout/loan/game-over prompt. *Suggestion: insolvency flow (loan, austerity, rescue) or explicit "treasury floored at $0" explanation.*

## C. Tools, zoning, roads, placement

15. **[High] Zoning drag intuition fails.** Dragging a big rectangle over empty land zoned only cells adjacent to roads (e.g. 2 zoned / 27 skipped; several drags "No changes"), with no preview showing which cells will take. A city-builder player expects area zoning. *Suggestion: live drag preview coloring valid/invalid cells with reason icons.*
16. **[High] Generic failure message.** "No changes. Check roads, water, occupancy, existing zoning or protected parcels." lists five possible causes and identifies none. *Suggestion: per-cell reason ("no road frontage", "no water") in preview/tooltip.*
17. **[Medium] "Skipped N" unexplained.** "Zoned 9 cells. Skipped 11." — skipped why? *Suggestion: breakdown by reason.*
18. **[High] Service/utility placement is trial-and-error.** Fire/police/clinic/parks/hotel repeatedly failed with "road access required" / "cell occupied" / "road occupies cell" / "clear the zone first" across 14 candidate cells each; police/clinic/landfill/parks/hotel all failed in one phase. No ghost preview, no valid-cell highlighting, no coverage radius shown before placing. *Suggestion: placement ghost green/red + coverage overlay + upkeep cost.*
19. **[Medium] Successful placement is silent.** School placed for $16,000 with no confirmation notice (only treasury drop); power $18,000, water $12,000, fire $20,000, clinic $22,000, police $18,000, library $35,000 similarly silent, while roads/zones announce themselves. *Suggestion: "Built Clinic for $22,000 · upkeep $X/mo."*
20. **[Medium] Costs not shown before commitment for many tools.** Toolbar tooltip shows some ("Playground $7,000. Room for 240 residents…", heat plant "$14,000") but upkeep/operating cost is never in the tooltip, which is what bankrupted the city. *Suggestion: build cost + monthly upkeep + capacity in every tooltip.*
21. **[Medium] Road drag geometry surprises.** Horizontal drag produced an L/V shape following isometric axes; diagonal drag failed "cell occupied". No path preview/cost while dragging. *Suggestion: ghost path + live cost + length.*
22. **[Low] Road cost per cell varies silently** (~$40–$52/cell local, more for collector/arterial) with no per-cell rate shown.
23. **[Medium] Transit stop placement nearly impossible to guess.** Three stop attempts failed ("road occupies cell"/"cell occupied") — stops presumably need a specific road-edge cell, but nothing shows valid spots. Yet "Create line" succeeded with existing stops and announced "Created bus line." *Suggestion: highlight valid stop cells along roads.*
24. **[Low] Traffic signal failure is actually clear** ("pick an intersection of three or more roads") — model for other messages. Roundabout ($2,500) and toll ($1,500) placed fine.
25. **[Medium] Bulldoze gives no feedback on some clicks** (center-city click: no notice, no treasury change; elsewhere "nothing to bulldoze"). No confirmation for expensive teardown (inspector showed teardown cost $106,186 for one commercial building). *Suggestion: hover cost/confirmation for occupied buildings.*
26. **[Low] Policy area drag silent in Run 1** but announced in Run 2 ("Policy area 1 of at most 8 has 29 cells now. Choose its rules in the Inspector.") — inconsistent feedback; rules are hidden in Inspector rather than opening directly.
27. **[Medium] 40 icon-only tools.** Bottom bar icons are small, similar (services especially), hotkey letters tiny; category tabs help but "All tools" default is overwhelming. *Suggestion: larger icons, labels on hover delay shorter, remember last category.*

## D. Panels: News / City / Economy / Housing / Budget / Transit / Search

28. **[High] Panels are data dumps, not decisions.** City panel text dump was 826 lines; Budget 393 lines. Goals, petitions, and actions are buried under dozens of policy controls (charter, campaign, council bond, referendum, auditors, petitions, protests, hearings, permits, park lights, street trees, ramps…). *Suggestion: summary-first panel with top 3 problems/actions, details expandable.*
29. **[Medium] News mixes scales.** "25% of residents breathe bad air", "20 public-service calls waiting", newspapers, election projection, and "city books are not public" decision all in one list, all "since tick 112". *Suggestion: group by urgency; show age in months; each item one action button.*
30. **[Medium] Approval numbers disagree.** News: "46% would vote for you today vs 52% without newspapers"; City: approval 45%, election 46%. Close but inconsistent. *Suggestion: single source, label projection vs approval.*
31. **[High] Economy panel starts as a wall of zeros.** Populated city: "0 operating firms, 0 forming, 76 workers", all production/freight/import/export zero, yet 19 jobs filled and care/education employing 13. Advisor text ("Build a neighborhood that can work") doesn't explain the zero-firm state. *Suggestion: explain firm formation cycle/timing up front.*
32. **[High] Firm distress is opaque until collapse.** Later: "14 distressed firms out of 16", groups with "$0.0 cash · $2674 debt · $-254.8 last cycle"; jobs capacity swung 257 → 151 → 45 → 235 → 58 → 206. Player gets petition "16 firms ask for enough power and water" but no clear lever ranking. *Suggestion: firm health summary with top cause + suggested action.*
33. **[Medium] Housing decimals.** "76.0 households · 50.0 children · 11.0 youth · 80.0 adults · 0.0 graduated · 79.0 cars" — fractional people everywhere. *Suggestion: round people counts.*
34. **[Medium] Housing contradictions need explanation.** Vacancy 12% but rental vacancy 0%, ownership vacancy 32%; lower-income "92/72 housed" (more housed than capacity?) with 53% rent burden. *Suggestion: plain-language summary line.*
35. **[Medium] Budget panel overwhelms.** Tax rates, service funding %, profit tax, pensions, subsidies, hotel room tax/seasonal pricing/winter market/advertising, water/sewage charges, wastewater reclaim — no monthly income/expense summary at top. *Suggestion: cash-flow summary first (income by source, expense by department, net).*
36. **[Low] Budget inputs lack aria labels** (visible inputs had no id/aria-label in DOM dump) — accessibility gap for screen readers.
37. **[Medium] Transit panel exposes internals.** Stops listed as "transit-stop:1 · surface_stop (50,35)", "Boardings 1.9", "Waiting 1.1/0.0", fare $3.8 vs cost $15.7 net −$11.8 with no period. *Suggestion: street names, rounded riders, per-month economics.*
38. **[Low] Search is good but silent on no results.** Typing nonsense + Enter did nothing visible; valid search "fire" worked. *Suggestion: "No matches" state.*
39. **[Medium] Petition flow is hard to complete.** Healthcare petition said answer in City panel within 2 months; finding the exact control among hundreds of lines was difficult, and clicking "Promise to improve it" may have hit an election promise instead. Petitions list showed 5 unanswered (parks, waste, safety ×2, healthcare). *Suggestion: petition card with Promise/Decline buttons directly in toast/News.*

## E. Inspector & overlays

40. **[High] Inspector overload.** Clicking grass shows elevation, slope, loam, stratum m³, excavation envelope, groundwater, bedrock, watershed ID, upstream/basin m², drainage outlet, downstream route, basin channels, season/air/wetness, green cover, air pollution, earthworks, journey estimator. The one thing a player wants ("can I build here, why not") is line 3. *Suggestion: summary card first, geology under "Details".*
41. **[Medium] Building inspector misses player questions.** Commercial building showed teardown cost $106,186 prominently, capacity 0 residents/8 jobs, power 100%, season — but not filled jobs, firm name/health, or why vacant. *Suggestion: occupants/firm/status first.*
42. **[Medium] Picking precision.** Clicks aimed at road/utility opened Grass inspector; arterial road inspector appeared after a failed park placement. *Suggestion: click cycling / highlight hovered parcel; show name in cursor tooltip.*
43. **[Low] Road inspector is deep but useful** (capacity, congestion, power line load, pavement, signal cycle, street names "Upper Juniper Street & Ivy Avenue 4") — street names are a delight; surface them on map labels at zoom.
44. **[Medium] Overlay menu mixes settings and data.** Map layers panel contains Light/Sound/Text size/Contrast/Colors plus Traffic/Services/Transit/Economy/Land parcels/Housing overlays; open by default it blocks the right side of the map. *Suggestion: separate Settings from Layers; start collapsed after first city.*
45. **[Low] Overlay legends missing.** Congestion/combined-quality/jobs/routes overlays recolor map without an on-screen legend/scale in screenshots. Evidence: `run1-overlay-*.png`.
46. **[Medium] Service coverage not visualized at decision time.** Healthcare access fell 79% → 14% as city grew; only discoverable via panel text, not a HUD warning. *Suggestion: HUD service indicator or alert when coverage drops sharply.*

## F. Simulation / balance / feedback

47. **[High] Starting city is in crisis without guidance.** Populated start: 75% unemployment, 0% work satisfaction, 0% parks, 20 service calls waiting, delta −$1,633 — presented as a normal start with no "your first 3 moves" guidance. *Suggestion: starter objectives tied to actual deficits.*
48. **[High] Growth is slow and treasury-negative.** Even after zoning ~150 cells, building roads/services/utilities, population +118 over 5,400 ticks while treasury fell $326,733 → $0. Tax income never visibly offset service upkeep. *Suggestion: tune early economy or show projected budget impact before building.*
49. **[High] Jobs capacity whiplash.** 19 → 257 → 151 → 45 → 235 → 58 → 206 → 92 filled/capacity swings with unemployment 75% → 19% → 60% → 21% → 58% → 37%. Firms form/die in waves; player can't tell if actions help. *Suggestion: smooth firm entry/exit; show trend arrows.*
50. **[Medium] Satisfaction zeros are demoralizing/uninformative.** Work 0%, Parks 0% at start; goals "Work for everyone 92% (now 25%)", "Green parks 60% (now 0%)" feel unreachable. *Suggestion: partial credit / nearer milestones.*
51. **[Medium] Events warn in ticks, act in months.** Heat wave "in 54 ticks", flu "in 115 ticks", petition "within 2 months", election "in 22 months" — no common clock. Flu arrived: "18 residents are ill. They need care and cannot work." with no vaccination action button despite earlier warning mentioning vaccinations.
52. **[Medium] Waste collapse is silent until extreme.** Backlog 0 → 10,100 → 20,356, collection 1%, while HUD waste bar was the only signal; no News escalation seen at final check (badge 10). *Suggestion: threshold alerts with suggested fix (landfill/recycling capacity).*
53. **[Low] Crash notice is terse.** "Crash: lanes blocked, responders dispatched" — no location jump. *Suggestion: click-to-locate.*
54. **[Medium] Empty-city disasters.** In Run 2 starter (0 citizens), heat wave, fallen trees blocking 8 streets, severe storm, and regional factory-goods scarcity all fired — events don't scale to city existence. *Suggestion: gate population-dependent events.*
55. **[Low] Goal reached toast is satisfying** ("Goal reached: Village!" at 250 pop) but next goal isn't shown in toast. *Suggestion: "Next: Town at 1,000."*

## G. Camera, controls, performance, polish

56. **[Medium] Camera can get lost.** Connections click panned to map edge; final screenshot is mostly empty grass/void with city off-screen. No "center on city" button. Evidence: `run1d-final.png`. *Suggestion: Home key / center button; minimap.*
57. **[Medium] No minimap.** At zoomed-out scale orientation is hard; outside connections (2) aren't visible without panning. *Suggestion: minimap with city extent + connections.*
58. **[Low] Zoom/rotate/pan work** (wheel, Q/E, right-drag) and key hints bar is helpful, but rotate is in 90° steps with no compass indicator.
59. **[Medium] 3D mode unavailable message is honest** ("3D needs WebGPU, which this browser or graphics card does not offer. The flat map works without it.") but button remains prominent. *Suggestion: disable with tooltip when unsupported.*
60. **[Medium] Screenshot/render hitch at 4×.** Screenshot while running timed out once at 30s (fonts loaded, capture hung); pausing first fixed it. Tick rate at 4× observed ~5–9 ticks/sec in chunks including overhead. *Suggestion: profile frame budget at 4× with panels open.*
61. **[Low] Small viewport HUD overlaps badly** (480×800: treasury/RCI/speed/buttons collide, inspector covers map, toolbar wraps to 3 rows). Evidence: `run2-resize-480x800.png`. *Suggestion: responsive HUD collapse.*
62. **[Low] Text-size/contrast/color options exist** (100–150%, strong contrast, clear colors with stripes) — good accessibility, but buried in Map layers.
63. **[Low] Sound off by default** with volume/kinds controls in Map layers; no first-run prompt.
64. **[Medium] Save feedback minimal.** "City saved at tick 1184." — no slot name, city name, population, or timestamp; Load silently restores. Save slots exist in menu ("Saved cities (0)") but top-bar Save/Load relationship to slots is unclear. *Suggestion: save toast with pop/date; slot list with previews.*
65. **[Low] Deterministic start is a plus for testing** (populated city always tick 127/$326,733/161) but players may want varied starts; seed display would help sharing.

## H. Missing UI (wishlist from play)

66. **[High] Budget forecast / monthly cash-flow summary** (income vs expenses by category, runway).
67. **[High] Placement preview** (ghost, validity, coverage radius, build+upkeep cost) for services/utilities/transit stops.
68. **[High] Zoning preview** with per-cell validity reasons.
69. **[Medium] Alerts inbox with actions** (petition promise/decline, event locate, coverage drop) instead of passive toasts.
70. **[Medium] Minimap + center-on-city + compass.**
71. **[Medium] Date/season clock** and event countdowns in dates.
72. **[Medium] City stats history graphs** (population, treasury, unemployment over time) to judge whether actions worked.
73. **[Low] Undo history list** (what will be undone) — undo/redo worked but blind.
74. **[Low] Building/firm directory** (searchable list of firms/services with health/coverage).

## What worked well

- Zero browser/page errors across both runs, including spam/stress (see BUGS.md).
- Save/load restored exact treasury/population/tick.
- Undo/redo spam handled cleanly with clear "nothing to undo/redo" notices.
- Street names, newspapers, petitions/protests, goals, overlays breadth, search, keyboard shortcuts, accessibility options.
- Notices for roads/zones/policy areas and specific errors (traffic signal) are clear when present.
- Visual style is readable and charming at default zoom; zoned land tinting is visible.

## Evidence screenshots (same folder)

Menu/start: `00-menu.png`, `01-populated-start.png` · Panels: `run1-panel-*.png` · Inspector: `run1-inspect-*.png` · Overlays: `run1-overlay-*.png` · Growth: `run1b-*.png`, `run1c-*.png`, `run1d-*.png` · Stress: `run2-*.png`, `run2b-*.png`. 78 screenshots total.
