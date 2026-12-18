# WLD-02 geological materials and watersheds (PIN 70512)

Terrain inspection now reads geological-material and drainage surveys from WorldFoundation. Existing terrain and hydrology remain the authorities. The survey adds no tick system, resource stockpile, extraction permission, save field or migration.

The geological view identifies the saved soil material and estimates its in-place upper-stratum volume from tile area and the lesser of soil/bedrock depth. Dry-cut depth also respects groundwater and becomes zero under permanent water. Contamination is disclosed as a material-handling constraint, without claiming that contaminated ground has vanished. These quantities are not proven recoverable reserves; mining, quarries and depletion belong to RES-03. Existing earthworks quotes remain the paid command surface.

The watershed view follows actual D8 receivers to an outlet, identifies the next downstream cell and reports physical route distance. Contributing area uses flow accumulation; basin area uses consistent membership. Channel count and length come from the actual basin reaches in a defined order. WorldFoundation labels the outlet's actual coast, lake, river, map-edge or internal location. Diagonal reaches use their longer physical distance. Inconsistent selected membership or a cyclic/broken route returns an unavailable survey rather than hanging inspection. General hydrology save validation remains a separate contract.

There is no survey cache to invalidate. Terrain publication, transaction rollback and save hydration immediately change or restore the source used by the next query. Survey reads do not advance RNG streams, post events, spend funds or alter saved state. Save V31 is unchanged.

## Fixtures and verification

A flat 30 m tile with 2 m soil, 8 m bedrock depth and 5 m groundwater depth contains 1800 m^3 of upper material and the same dry-cut envelope. A gravel fixture with 4 m soil, 3 m bedrock and 1 m groundwater reports 2700 m^3 in place and 900 m^3 dry; permanent water reports zero dry cut. Contamination remains explicitly visible.

A 7x7 convergent drainage fixture has a 24-cell selected basin (21600 m^2), 14 upstream cells at the selected reach (12600 m^2), two 30 m channel reaches and a 60 m route to the boundary outlet. All basin areas sum to the whole 44100 m^2 map. A separate route contains two diagonal and three cardinal steps. Tests cover reordered reach records, malformed topology, seeded repeatability, sculpt/rollback refresh, survey neutrality, V31 continuation and storm water balance.

The dedicated browser smoke checks both 1600x1000 and 1024x650, state neutrality on inspection, live quantities after paid earthworks and exact V31 reload. Final focused, gate, browser, performance and integration evidence is recorded with the implementation PR and completion history.

Observed local validation: focused world/hydrology/presentation files 49 passed, zero failed and one opt-in performance skip; seven WLD-02 contracts passed after the missing APIs/rows were observed failing. `npm run verify:fast` passed with 1544 tests passed, zero failed and five configured skips, using two-CPU process affinity without changing tests or limits. Production build and the dedicated browser smoke passed at both viewports. The existing WLD-01 smoke also passed at both viewports and on a generated 120x72 region. On a generated 120x72 map, 1000 geological/watershed query pairs took 187.68 ms total, preserved the save exactly and matched after hydration; this is a run measurement, not a portable timing guarantee. Independent review approved with no actionable findings and independently repeated all seven focused contracts.
