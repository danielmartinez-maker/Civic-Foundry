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
