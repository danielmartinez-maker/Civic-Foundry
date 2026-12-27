# Rebuilding after disasters

[Floods](RSK01_FLOODS.md) and [earthquakes](RSK01_EARTHQUAKES.md) wear down buildings. [Insurance](RSK03_FLOOD_INSURANCE.md) has to be bought before, and covers only floods. What no insurer covers, the city can have repaired afterwards, and it can rebuild stronger.

In the City panel, under Rebuilding, players choose two things. Both hold for this and all later disasters until they are changed.

- **Rebuilding:** nobody, homes first or firms first.
- **Rebuild as:** before, or stronger.

**What it costs.** Repairs cost $1 for each square meter of floor and each point of the condition that comes back. After a flood of the worst kind, the repairs of a building with 896 square meters cost $3,287. Full insurance of that building costs $18 a month at most, but it has to be bought before the flood. To make a building stronger costs another $5 for each square meter, $4,480 for the same building.

**When the region helps.** If disasters damaged at least a tenth of all buildings, the region pays half of all repairs until everything is repaired. It does not pay for making them stronger.

**How the work goes.** Crews begin at once, but wait while there is a flood. In every 10 ticks they work on 10 buildings at most, and bring back up to one point of the structure, the systems and the exterior of each. The city pays with its services at the end of the month, only for what was done. If it did not pay all its bills of the last month, the crews wait. They also wait for a building that is being renovated. A renovation repairs the damage, too.

**Stronger buildings** lose half as much in floods and earthquakes, and cost half as much to insure. They stay that way until they are gone. Crews can also make buildings stronger that nothing damaged; see [Earthquakes](RSK01_EARTHQUAKES.md). A [building code](RSK03_BUILDING_CODE.md) makes new ones stronger.

**What players see.** The City panel says how many buildings a disaster damaged that nobody insured, what repairs would cost the city, what the region pays, and what the crews do. If the city repairs nothing, a message tells of the damage when no flood is there. The Inspector says of a building that it is damaged and what repairs cost, or that it was made safer.

**Who owns it.** `Reconstruction` in `engine/prism/city/src/reconstruction.rs` owns the choices, the damage that no insurer covers, which buildings are stronger, and what the city owes. `Lifecycle` keeps the condition of buildings, and `FloodInsurance` what insurers repair. See [the save format](SAVE_FORMAT.md#reconstruction).

**Not there yet.** Damage from before this was in the game is not known, so nobody repairs it. Insurance that owners buy, other hazards such as fires, and damage to roads, parks, power stations and water plants.
