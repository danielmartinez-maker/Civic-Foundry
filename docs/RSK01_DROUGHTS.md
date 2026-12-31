# Droughts

In about three of ten years it hardly rains for 100 to 200 ticks, from spring or summer on. Water plants then get less water. A new city has its first year to get ready.

**Where plants take their water matters.** Each plant uses the best source within its reach. In the worst drought a source still yields:

| Source                              | What is left |
| ----------------------------------- | ------------ |
| Lake                                | 80%          |
| Well, for plants without any source | 65%          |
| River                               | 55%          |
| Small stream                        | 40%          |

Most droughts are milder: from half as dry to the worst. Plants that share a source also share what is left of it.

**What players can do.** They know of a drought 100 ticks before it comes. They can build more water plants, best at a lake, or make everyone save water in the City panel. Homes and firms then use about a fifth less. Residents do not like that: the supply seems 8% worse to them as long as the rule applies, and the city is a little less attractive. In a drought with too little water, more reaches everyone, which is worth more than that.

The city can also pump [ground water](ENV03_GROUNDWATER.md), which no drought lowers at once.

**What players see.** The City panel shows how much water the plants make of what the city needs, now and in the worst drought. The Inspector shows for each plant where its water comes from and how much of it is left. City news and a message tell of a drought that comes or lasts, and whether the water will do.

**Who owns it.** `Drought` in `engine/prism/city/src/droughts.rs` works out droughts from the seed of the map and the year, so nothing about them is saved, and forecasts are always right. `engine/prism/city/src/water.rs` applies them to the sources. Whether everyone saves water is one optional field; see [the save format](SAVE_FORMAT.md).

**Not there yet.** Rain on the map, plants and soil that dry out, wildfires, and rules for some users only.
