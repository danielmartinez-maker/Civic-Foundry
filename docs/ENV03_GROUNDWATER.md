# Ground water

Water plants take their water from lakes, rivers and streams. The city can add deep wells to all of them. They work in a [drought](RSK01_DROUGHTS.md) as well as in a wet year, but the ground water can run out.

| Rule                                                  | Value                                        |
| ----------------------------------------------------- | -------------------------------------------- |
| What wells add at each plant beside a road that works | 60 units, 40% of what a plant can make       |
| What they cost at each plant                          | $60 a month                                  |
| What they take at each plant                          | 1% of all ground water a month               |
| What rain brings back                                 | 1% a month, and nothing in the worst drought |

**When it runs low.** Below half of the ground water, wells get less, and nothing from an empty ground. They also take less then, so the level settles where rain brings as much as wells take. One plant can pump for ever. Three plants end with a third of the water at first.

**What players can do.** Wells can stop at any time. The ground then fills up in at most 100 months without a drought, and is ready for the next one.

**What players see.** The City panel, under Water and droughts, shows the ground water, what wells bring and cost, and whether rain keeps up. The water that plants make there counts wells.

**Who owns it.** `Groundwater` in `engine/prism/city/src/groundwater.rs` owns the level and whether there are wells. The plan of the water supply adds what they bring to each plant.

**Saves.** The optional field [`groundwater`](SAVE_FORMAT.md#groundwater), absent if the ground is full, nobody pumps and site rating is off.

## Optional site-rated deep wells (ENV-03, claim 18477)

In City → Water and droughts, set **Deep well site rating** to **Use local depth rating**. This is a modeled site constraint, not a calibrated hydrogeological measurement. Existing terrain groundwater depth gives full rated deep-well output through 3 m, declines linearly to half at 12 m, and stays at half for deeper sites. The existing regional stock already limits the nominal base (60 units at full yield). Each site applies this depth factor and the existing soil cleaning factor, then the water allocator rounds once to whole units. Only connected, working installed plants produce deep-well units. Ordinary wells for plants without mapped water, surface-source limits, tank storage and the drought surface reserve remain unchanged.

There is still one regional Groundwater level. With site rating enabled and wells drilled, monthly depletion uses the same currently eligible clean site-unit output divided by the nominal 60, times 1% of that level's scale. The output already includes the regional level multiplier; it is not multiplied again. The existing monthly recharge (1% in a usual year, less in a drought) and 0–100% bounds remain. The $60 monthly charge per installed water plant with deep wells remains, including sites with no eligible production, just as the standard contract does. Without drilling there is only recharge; the displayed rating can be considered before drilling. City shows the current eligible output and the projected regional stock change; individual plant Inspector retains the actual last-pass output, with modeled depth for context.

Missing/false `groundwater.siteRated` is exactly the standard regional rule. The typed choice is journaled for undo/redo. This slice does not introduce a second stock, local aquifer levels, well-specific fees, real-world groundwater volumes, or subsidence.

**Not there yet.** Levels that differ from place to place, ground that sinks, plants that dry out, and forests that are cut into pieces. The wells of plants without a lake, river or stream nearby still depend only on droughts. The numbers are first guesses.
