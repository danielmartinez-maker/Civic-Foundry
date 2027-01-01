# Clusters of firms

Factories and warehouses of one trade that are near each other learn from each other and share suppliers. The city gets a name for something: steel, cars or food.

**What counts.** The trades are food, building materials, steel, machines, cars, warehouses and wholesale. Shops and hotels live from people nearby, so they form no clusters. Two firms of one trade help each other if they are less than 10 cells apart, and more so the closer they are. Three neighbors next door are as good as any number.

**What it does.**

- **More output:** a firm in the best cluster makes 15% more with the same workers. It needs more goods for that, and sells more.
- **New firms:** founders choose a trade by the workers whom they can find, and now also by the firms nearby. A good cluster also makes it more likely that they open at all. So clusters grow by themselves.
- **Risks:** a city with one large trade has more trucks in one place, and firms that look for the same workers.

**What players see.** The Economy panel lists the largest clusters. The Inspector says what a firm gains from its neighbors, and the map layer **Economy → Clusters** shows all of them.

**What players can do.** Zone industry in one place rather than in many small ones, and keep it when a firm there closes. A new road or park between firms costs distance.

**Who owns it.** Nobody keeps clusters: `engine/prism/city/src/economy/clusters.rs` finds them from the open firms each time. Saves have nothing new.

## College partnerships

Place a college near a cluster, set its research funding in the college Inspector, and select the cluster's trade under **Economy → What the city is known for**. The promotion status shows whether research has started, a staffed cluster is still missing, or the college is working with local firms. It shows how many firms and staffed jobs qualify, all staffed jobs in that trade in the city, and the learning rate.

A firm counts if it is open, staffed, in the promoted sector, less than 10 cells from the college, and less than 10 cells from another qualifying staffed firm. Distances are straight-line between cell centers. Count a firm's jobs once even when several neighbors qualify. Closed, unstaffed, isolated and more distant firms do not contribute to the local share; all staffed jobs in open firms of that sector still count toward its citywide denominator.

During the existing monthly specialties settlement, research increases the gaining trade's learning pace from 2 to at most 3 times normal. The extra pace is the current accumulated research knowledge (0 to 1) multiplied by the fraction of that trade's staffed jobs in the nearby cluster. A college at half knowledge with one quarter of the trade in reach gives a 2.125-times pace. It does not raise the amount the trade can eventually learn, slow ordinary forgetting or add a direct output multiplier. Research continues to use the separate citywide factory benefit. No additional bill, jobs, goods or save fields are created.

Stopping research or shifting the promotion ends this month's partnership eligibility. Removing the campus or losing the cluster also ends eligibility; acquired trade knowledge continues under the same specialties rules. Research spent this month is applied to college knowledge after specialties settle, so the partnership uses knowledge the college already has. Save format 2 still stores only the existing college, research, firms and specialties.

**Not there yet.** Workers who carry know-how from firm to firm, and how clusters lose their lead to competing regions.

### Replay and verification

On the accepted main at `76083fc24d617e38264d605d52ac777b8d036b0d`, recording the 490 checkpoints with `PRISM_RECORD=1 cargo test -p prism-game --test played futures::cities_have_the_futures_that_they_had -- --exact --nocapture` passed all invariants and assertions. Only 134 panel fingerprints across six cities changed (new land 2: 10, businesses: 46, landfills: 7, transit 1: 25, transit 2: 22, worn services: 24). All 490 saves, cell reports, overlays and pictures kept their original fingerprints. A temporary diagnostic calculated the panel hash after removing only the exact two newly introduced inactive-partnership sentences; all 490 restored hashes matched the original. No replay city reached an active partnership. The dedicated city learning test and actual two-viewport package regression cover the active behavior. The diagnostic was removed before committing the regenerated fixture.


After UTL-09 (social tariffs, accepted main `8e6f7be`) added a hundredth choice to the deterministic player's edit table, its baseline replay legitimately changed. Repeating the same 490 checkpoints with the partnership produces 120 changed panel hashes across eight cities and 15 changed save hashes in builders 2; all cell, overlay and picture hashes still exactly match that main. The college partnership is active there at ticks 600 and 660: steel and metals, two staffed firms, 28 local jobs of 70 citywide, displayed rate 2.01× and 2.02× respectively. Recursively comparing all 25 builders 2 save JSONs against the control shows only `specialties.known.steel_metals` differs at ticks 660–1500. At tick 660 it rises from 0.33516736400849895 to 0.33527816944783084; at 1500 the corresponding values are 0.3296682317865067 and 0.32976254410632777.

The unchanged deterministic assertions (including invariants and action coverage) passed against both complete fixtures, 490/490 for candidate and 490/490 for canonical main when only the college partnership returned `None` in a temporary diagnostic. All 474 other checkpoint marks match exactly after stripping just the two inactive status sentences. No production or test diagnostic switch is shipped. This records the intended effect of increased learning under a new replay sequence, rather than replacing the UTL-09 oracle or accepting an unrelated state change.


After HOU-03 (household monthly histories) and TRN-05 (busy-road tolls), canonical main `d760d5e` contains fixture `a0ba0d9e`. Its full 490 checkpoints again matched exactly with only the partnership temporarily disabled. The enabled candidate replay passed all original invariants and edit coverage; independent fingerprint checks on every actual and control save and panel confirm the adjusted fixture `c3a0ff68`. There are 121 changed panel fingerprints across six cities, each exactly one promotion-status sentence; 488 of 490 panels match when only the two inactive suffixes are removed. The active reports are still builders 2 at ticks 600 and 660, with the same local jobs and pace as the UTL-09 control above. Comparing every save recursively finds exactly the same 15 changes from tick 660 onward, solely in `specialties.known.steel_metals`, with the same measured before/after values. All 490 cell, overlay and picture fingerprints remain canonical. The temporary control and capture diagnostics were restored before publishing; no non-IDN replay changes are accepted.


After the service reach and appeal continuance integration plus URB-05 firm relocation (canonical main `cf711fe`, fixture `5608a17c`), the replay control again passed all 490 canonical fingerprints with only the college partnership disabled. The enabled candidate passed all original replay invariants and action coverage. All 490 raw save/panel pairs were compared, with independent checks of each changed text's fingerprints: 121 panel fingerprints, each exactly one promotion-status sentence, 15 save fingerprints, and no cell, overlay or picture changes. The two active reports are still builders 2 at ticks 600 and 660, with two staffed firms and 28 local of 70 citywide jobs. The changed save path is exclusively `specialties.known.steel_metals` at ticks 660–1500. The new baseline values differ from earlier runs because the accepted simulation evolved: at tick 660 the control and partnership values are 0.32463039491586027 and 0.3247429565167076; at 1500 they are 0.31159676585473844 and 0.31170013302650085. The measured combined fixture is `f412b7a1`; the diagnostic switch and capture were removed before publishing. No state from new or existing relocation, appeal and service systems was changed by this integration.


Following FIN-01 sector banking, LOG-02 dispatch ordering and EDU-03 patent disclosure, current canonical main `595d1de` uses fixture `f3c65828`. The same controlled replay again passed 490/490 both with college partnership enabled and with only that partnership temporarily disabled. All 490 raw pairs were compared; every changed save remains solely the 15 `specialties.known.steel_metals` values with the exact same numbers reported above, and the 121 panel changes are promotion-status sentences only. All cell, overlay and picture fingerprints match canonical main. The measured combined fixture is `f4336e44`. The native IDN fixture now passes the actual city tick and default empty patent register to the new research load API, preserving its original knowledge and all assertions; no production research, patent or bank authority is replaced. Diagnostics are removed before publication.
