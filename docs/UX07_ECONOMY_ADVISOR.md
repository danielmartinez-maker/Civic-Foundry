# Economy advisor — UX-07 / PIN 22361

> The scripts and tests named here belonged to the TypeScript game, which is [retired](adr/0005-retire-typescript.md). They are in commit `0926cf72`.

The Economy drawer now begins with a briefing instead of requiring players to interpret the full economic ledger unaided. Each of up to three priorities shows a current observation, the figures behind it, a practical next step and an outcome to watch. The detailed indicators remain directly below the briefing.

An empty city gets a first-neighborhood checklist. Forming firms get time-to-open guidance; premises in a known re-letting hold show the actual earliest application tick. For established cities, input supply and distressed businesses precede labor concerns, followed by qualified workers outside commuting range, missing skills, too few jobs and general hiring. A neutral fallback suggests careful expansion without asserting that every city system is healthy.

Advice reads the existing economy and optional skilled-labor snapshots. It never issues commands, changes taxes, grants money, creates workers, invents a route diagnosis or guarantees recovery. The commuting message describes the existing 40-cell labor rule, not a transit route estimate. Skills and distance are diagnosed only when the labor owner supplies those classifications. Detailed labor views rebuild after loading; until the next update, the briefing explicitly reports their absence.

Production and regular hiring checks run every 50 simulation ticks; business reviews run every 250. These values come from the existing tuning table. Paused cities need time to run before new settlement results appear. The observations are a guide to investigation, not a citywide score or a diagnosis of utilities, housing affordability or every other system.

The cards use the existing municipal palette, redundant priority labels and numbering, semantic headings and definition lists. They have no extra controls that could lose keyboard focus when the existing panel refreshes. The panel fits the existing scrolling drawer at compact sizes.

Claim: [#613](https://github.com/danielmartinez-maker/Civic-Foundry/pull/613), merged at `74eb91b1489ae8b1d01312eb9f039a7a332dd68b`. Scope is separate from the active GAM-01 populated-city work. No save schema, authoritative state, dependency or TypeScript file count changes.

Validation on the combined populated-city runtime: focused economy presentation suite **15 passed, 0 failed**; required `npm run verify:fast` **1,609 passed, 0 failed, 5 configured skips**, including formatting, lint (existing warnings only), policy, architecture, both typechecks and asset policy. Production build passed. The advisor Chromium smoke passed at **1600?1000**, **1024?650** and **800?600**, including read-only overlays, natural business formation and exact save/load/continue. The existing workspace smoke passed, including the populated-city menu and traveler finder. A first local gate run used the WindowsApps Python alias and failed asset/build subprocesses; the final passing gate used the existing Python environment on the command PATH. No tooling or dependencies were added.

Independent review reproduced two issues: advice referenced closure/distress fields absent from the live Inspector, and zero-worker cities could lose the housing step behind the three-card cap. Both were corrected with observed failing-then-passing regressions. Advice now refers to the visible Latest economic closure row and live firm financial metrics, and leaves skill/distance classification aside when no workforce exists.

Implementation: [#617](https://github.com/danielmartinez-maker/Civic-Foundry/pull/617). Desktop packaging and screen-reader behavior were not tested locally; the production browser and WebGL runtime were exercised. Other tutorial systems and localization remain outside this bounded slice.

Merged [#617](https://github.com/danielmartinez-maker/Civic-Foundry/pull/617) at `6178b3207d7422a8244f2adad3cc4668f254f7f2`. After fetching main, all ten non-register implementation/documentation blobs matched the verified branch, the accepted task/PIN was intact, and the focused suite passed again: 15 passed, 0 failed. The separate completion record retains PIN 22361 in append-only claim history while leaving the broader tutorial/localization task available.
