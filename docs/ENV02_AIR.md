# Air pollution

Factories, gas power stations, cars and trucks, and waste depots make the air dirty. The wind carries it, and trees and parks take some of it out.

**What makes it dirty.** Each source counts at the place where it is:

| Source                                   | Counts  |
| ---------------------------------------- | ------- |
| A worker in a factory                    | 1       |
| A unit of power from a gas station       | 0.6     |
| A car or truck that is on the road       | 1       |
| A waste depot                            | 40      |
| Power from wind and sun, buses and trams | nothing |

**Where it goes.** Dirt spreads over about 9 tiles in all directions, and the wind moves all of it by 3 tiles. The wind of a season, 150 ticks, comes from one direction, which follows from the seed of the map. Trees and parks all around take 40% out of the air. What is left gives a number from 0, clean, to 100. From 15 on the air does harm, from 40 on it is bad, and above 75 it does not get worse for people.

**What it does.**

- **People are ill more often.** In the worst air, residents need doctors three times as often as in clean air.
- **They are less happy.** They count healthcare as half as good in the worst air, and dirty air is one of the things that put households under stress.
- **Builders pay less for the place.** The neighborhood counts as worse, so land is worth less.

**What players can do.**

- Build homes upwind of factories and gas stations, and keep trees or parks between them.
- Rebuild gas stations for wind or sun, see [Wind and solar parks](ENV06_WIND_SUN.md), and let people walk or ride instead of drive.
- Tax what factories emit, so that some buy filters by themselves; see [A tax on emissions](ENV02_EMISSION_TAX.md).
- Make all factories use filters, in the City panel under Air. They take away 60% of what factories emit. Factories pay for them with each worker, half as much again as for power and water, so some earn too little.

**What players see.** The City panel says how good the air at home is, how many residents live in bad air, what makes it dirty and where the wind comes from. The map layer "Dirty air", under Services, shows it for all land. The Inspector tells of the air in each place with its two main sources. A message comes when a fifth of the residents live in bad air.

**An example.** The sample town has an index of 12 to 26 at home over its first two years, and at times 20 of its 178 residents are in bad air. Gas stations do the most harm there, before traffic.

**Who owns it.** Nothing stores the air. `City::air` in `engine/prism/city/src/city/air.rs` works it out from the firms, the power stations, the vehicles on the road, the depots, the trees and the parks each time that anyone asks. Only the rule for factories is saved, see [the save format](SAVE_FORMAT.md#factory-filters).

**Not there yet.** Dirty water and soil, noise in decibels, exhaust of buses, chimneys that smoke more, and air that slows down plants.
