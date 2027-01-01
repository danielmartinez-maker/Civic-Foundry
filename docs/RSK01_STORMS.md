# Storms

About every second year, a storm comes between the middle of autumn and the end of winter. It lasts 20 to 30 ticks. A new city has its first autumn and winter to get ready.

**What a storm does.** It strikes in every tenth tick.

| What                                                                           | In the worst storm                                                               |
| ------------------------------------------------------------------------------ | -------------------------------------------------------------------------------- |
| Chance that it breaks a power station or water plant, each time it strikes     | 25% × the share that is worn, so 12.5% at a condition of 50% and nothing at 100% |
| The same for a whole storm, at most                                            | 7% at a condition of 90%, 33% at 50% and 58% at 0%                               |
| Chance that a tree falls onto a street, each time it strikes                   | 3% for each street                                                               |
| Streets with fallen trees at once                                              | one for each 15 streets and one more, but not more than 8                        |
| What [parks](PUB01_PARK_WEAR.md) lose of their condition, each time it strikes | 4%                                                                               |

Most storms are weaker: from half as strong to the worst. The [usual chance of a breakdown](UTL05_BREAKDOWNS.md) comes on top. A fallen tree closes a street to all until it is cleared, so everyone looks for another way, and responders too.

**What players can do.** They know of a storm 50 ticks before it comes. An overhaul makes a worn station or plant safe, and a spare one keeps the lights on. In the City panel, players can have crews stand by in this and all later storms:

| What                                  | Without   | With crews                   |
| ------------------------------------- | --------- | ---------------------------- |
| Clearing a street                     | 40 ticks  | 10 ticks                     |
| Repairing what breaks down in a storm | 120 ticks | 40 ticks                     |
| Cost, each time the storm strikes     | nothing   | $200, and $2 for each street |

Crews cost nothing while there is no storm. The city pays them with its services at the end of the month.

**What players see.** The City panel tells of the storm, how many streets are blocked, and how likely the worst storm breaks what is most worn. A red sign stands over each fallen tree, and the Inspector says until when the street is closed. For stations and plants, it shows the risk in the worst storm. City news and messages tell of storms that come or last, and lead to fallen trees.

**Who owns it.** `Storm` in `engine/prism/city/src/storms.rs` works out storms from the seed of the map and the year, so nothing about them is saved, and forecasts are always right. `Obstructions` owns the trees on streets, as it does crashes and road works, and `Health` in `breakdowns.rs` the state of stations and plants. `StormCrews` owns whether crews stand by and what is owed for them; see [the save format](SAVE_FORMAT.md).

**In a town that nobody looks after**, seven storms came in 8,000 ticks. Five of them broke one station or plant, and 5 to 8 streets were blocked at once.

**Not there yet.** Rain and wind on the map, trees that players see lying there, damage to homes and firms, and power lines that break.
