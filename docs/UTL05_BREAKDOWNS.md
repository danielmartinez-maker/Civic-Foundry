# Breakdowns of power stations and water plants

Power stations and water plants wear down, and those in a bad condition break down now and then. New ones have a condition of 100%. Landfills do not wear down.

| What | Number |
| --- | --- |
| Checks | every 10 ticks, after power and water flowed |
| Wear from age, in each check | 0.03 points |
| Wear from full use, on top | 0.07 points, less for less use |
| Unpaid bills | up to twice the wear, by the share of its last bills that the city could not pay |
| Condition from which nothing breaks down | 80% |
| Chance of a breakdown in each check | 5% × ((80 − condition) / 80)², so 0.3% at 60% and 0.7% at 50% |
| Repair by the city's own crew | 120 ticks, at no extra cost |
| Repair by a hired crew | about 20 ticks, for $2,250 (power) or $1,500 (water) |
| What a repair adds to the condition | 10 points |
| Overhaul, from 90% down | 10% of a new facility, and 5% for each 10 points worn, rounded up |

**What a breakdown does.** A broken power station gives no power, neither to its own streets nor to others. A broken water plant neither pumps nor treats: what is in its tank still flows, and wastewater waits in its queue until that is full. Other stations and plants on the same streets go on, so a spare one keeps the lights on. The effects on homes, firms and services are those that missing power and water always had.

**What players can do.** The Inspector shows the condition and offers a hired crew or an overhaul. An overhaul makes the facility as good as new at once, but not while a crew is at work. Each overhaul has a fixed part, so doing it often costs more in all, and doing it late risks breakdowns. A city without money still gets its own crew, so it cannot be stuck without power for ever.

**What players see.** A red sign stands over everything that is broken, and an alert says how many there are. Payments are "Maintenance and renewals" in the Budget panel.

**Chance.** Whether something breaks depends on the seed of the map, the name of the facility and the tick. It uses no other random stream, and a save continues in the same way.

**Planned maintenance** of power stations stays [as it was](UTL05_POWER_MAINTENANCE.md). A station on which others rely is not taken out while the one that would replace it is broken.

**Older cities** have no conditions in their saves, so everything in them starts as good as new and wears down from then on.

In the starter town of the tests, which nobody looks after, the first breakdown comes between tick 4,000 and 5,000. By tick 8,000 there were 12, and power or water was short in 810 ticks.

[Wastewater reuse](UTL05_WATER_REUSE.md) is a separate waterworks decision. Crews with a number and a place, and breakdowns of pipes and lines, remain open.
