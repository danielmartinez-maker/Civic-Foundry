# Economy advisor — UX-07 / 22361

Give players a readable next step before the Economy drawer's detailed ledger. The city already simulates businesses, labor, freight and economic closures; players currently receive a long table without an explanation of what to do with it.

The existing `EconomyPanel` will derive at most three priorities from its existing economy and optional skilled-labor snapshots. Each priority states an observed condition, evidence, a practical action using existing game tools, and the outcome to watch. First-business, forming-business and re-letting states explain waiting without prescribing endless zoning. Established cities distinguish input shortage, distressed firms, commuting distance, missing skills, too few jobs and general hiring. A neutral fallback never claims that all city systems are healthy.

Approaches considered: adding more raw statistics leaves the interpretation problem unresolved; a mandatory tutorial interrupts ongoing play; contextual read-only guidance fits the existing drawer and works with both empty and populated starts. This is the implementation choice for the user's requested simulation readability and new-player polish.

Use the existing municipal blue, paper and yellow visual language. Cards have numbered priorities and text labels, fit narrow drawers, and precede rather than replace economic statistics. No simulated outcome, persisted preference, reward, score, guaranteed recovery, new dependency or new TypeScript file is introduced. Advice has no buttons that could issue commands or lose focus when the drawer refreshes.

Evidence must distinguish observations from possible causes. Low input stock is not proof of a disconnected road; job vacancies are not proof of missing skills. The labor model's bounded grid distance must not be presented as a transit-routing constraint. Only a supplied labor snapshot can diagnose its skill and distance classifications.

Acceptance: focused tests cover all states, priority bounds/order, fractional shortages, optional data and immutable inputs; a real core's serialized save remains identical after rendering. Chromium checks the live drawer, keyboard access, narrow layout, natural formation and load continuation. Required verification and build pass before completion. The active GAM-01 populated-city implementation stays with its owner.
