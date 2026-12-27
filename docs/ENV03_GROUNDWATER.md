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

**Saves.** The optional field [`groundwater`](SAVE_FORMAT.md#groundwater), absent if the ground is full and nobody pumps.

**Not there yet.** Levels that differ from place to place, ground that sinks, plants that dry out, and forests that are cut into pieces. The wells of plants without a lake, river or stream nearby still depend only on droughts. The numbers are first guesses.
