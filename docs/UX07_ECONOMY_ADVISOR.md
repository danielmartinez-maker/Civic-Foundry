# Economy advisor — UX-07 / PIN 22361

The Economy drawer now begins with a briefing instead of requiring players to interpret the full economic ledger unaided. Each of up to three priorities shows a current observation, the figures behind it, a practical next step and an outcome to watch. The detailed indicators remain directly below the briefing.

An empty city gets a first-neighborhood checklist. Forming firms get time-to-open guidance; premises in a known re-letting hold show the actual earliest application tick. For established cities, input supply and distressed businesses precede labor concerns, followed by qualified workers outside commuting range, missing skills, too few jobs and general hiring. A neutral fallback suggests careful expansion without asserting that every city system is healthy.

Advice reads the existing economy and optional skilled-labor snapshots. It never issues commands, changes taxes, grants money, creates workers, invents a route diagnosis or guarantees recovery. The commuting message describes the existing 40-cell labor rule, not a transit route estimate. Skills and distance are diagnosed only when the labor owner supplies those classifications. Detailed labor views rebuild after loading; until the next update, the briefing explicitly reports their absence.

Production and regular hiring checks run every 50 simulation ticks; business reviews run every 250. These values come from the existing tuning table. Paused cities need time to run before new settlement results appear. The observations are a guide to investigation, not a citywide score or a diagnosis of utilities, housing affordability or every other system.

The cards use the existing municipal palette, redundant priority labels and numbering, semantic headings and definition lists. They have no extra controls that could lose keyboard focus when the existing panel refreshes. The panel fits the existing scrolling drawer at compact sizes.

Claim: [#613](https://github.com/danielmartinez-maker/Civic-Foundry/pull/613), merged at `74eb91b1489ae8b1d01312eb9f039a7a332dd68b`. Scope is separate from the active GAM-01 populated-city work. No save schema, authoritative state, dependency or TypeScript file count changes.

Validation evidence will be recorded after the final verification run and browser walkthrough complete.
