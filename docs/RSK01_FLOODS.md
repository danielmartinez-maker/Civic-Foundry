# Floods

In up to two of five years, rivers and lakes rise in spring and stay high for 50 to 80 ticks. A new city has its first year to get ready. The sea does not rise, so on maps without a river or lake there are no floods.

**Where the water gets.** The water rises to between 3.5 and 5 meters above its bed. River banks in the valley are about 3 meters high. From the bank, it spreads over all ground that is lower, and gets 0.25 meters lower with each tile. A ridge or raised ground keeps dry what is behind it, unless the water finds a way around. It takes two rounds of 10 ticks to rise, and two to fall.

On the map of the valley, which has 8,640 tiles, a mild flood covers about 380 of them and 5 tiles of the road, and the worst about 1,680 and 18.

**What water does** where it is deeper than 20 centimeters, and to buildings also where it is less:

| What                           | Effect                                                                                                        |
| ------------------------------ | ------------------------------------------------------------------------------------------------------------- |
| Streets                        | closed to all, also to buses and responders, until the water is lower                                         |
| Power stations, water plants   | stop, and the crew needs up to 60 ticks once the water is gone. A hired crew cannot start sooner than that    |
| Other buildings, in each round | lose up to 0.5% of the condition of their structure, 2.5% of that of their systems and 1.5% of their exterior |
| Parks, in each round           | lose up to 6% of their condition, see [Parks that wear](PUB01_PARK_WEAR.md)                                   |

Buildings lose the most from a meter of water on. In the longest flood that is up to about 12 points of their condition, which the renewal of buildings then has to make up for.

**What players can do.** They know of a flood 60 ticks before it comes.

- **Build higher up.** The map layer Flood risk, under Services, shows how deep the worst flood puts each tile under water. The Inspector says it, too.
- **Raise the ground** with earthworks, where nothing stands yet. That costs about $3,600 for each tile and meter. A closed row of raised tiles works as a dike.
- **Barriers.** In the City panel, players can have crews put up barriers in this and all later floods. They hold back a meter of water, so in the valley only floods of more than 4 meters still get over the banks. That costs $200 and $1 for each tile of the banks in every round, about $450 in the valley, and nothing while there is no flood. The city pays with its services at the end of the month.

- **Insurance.** Insurers can repair what a flood damaged; see [Flood insurance](RSK03_FLOOD_INSURANCE.md).
- **Rebuilding.** Crews of the city can repair the rest, and make it stronger; see [Rebuilding after disasters](RSK04_RECONSTRUCTION.md).

**What players see.** The water covers the land on both maps, darker at night like everything else, with buildings and trees standing in it. The City panel tells of the flood, and how many street tiles and buildings are in deep water, now and in the worst flood. City news and messages tell of floods that come or last. A station under water says that crews wait.

**No flood in a drought.** If a drought of the same year begins before a flood would be over, the flood does not come.

**Who owns it.** `Flood` in `engine/prism/city/src/floods.rs` works out floods from the seed of the map and the year, and `depths` the water on land from the ground, so nothing about them is saved, and forecasts are always right. `Obstructions` owns closed streets, `Health` in `breakdowns.rs` the state of stations and plants, and `Lifecycle` the condition of buildings. `FloodBarriers` owns whether barriers are put up and what is owed for them; see [the save format](SAVE_FORMAT.md).

**Not there yet.** People who are hurt or leave their homes, evacuation routes, damage to roads, storm surges on the coast, rain that floods streets away from rivers, barriers for a part of the city only, and dikes as something to build.
