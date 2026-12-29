# Pipes, sewers and dirty ground

Water pipes and sewers lie along the streets, as [power lines](UTL11_POWER_LINES.md) do. They carry only so much, and what does not fit has a consequence at that place.

## What changes for players

- **Pipes and sewers have a capacity.** Buildings behind a full pipe get less water although plants have enough. A wider street, a second way or a plant nearby helps.
- **Sewage that no plant takes soaks into the ground.** That happens if sewers are full, or if plants are broken or too few. In floods, sewage comes up from the sewers.
- **Dirty ground harms.** People there fall ill more often, are under more stress and pay less for homes. Water plants that take water from a dirty place can clean less of it.
- **It runs downhill.** Rain takes some to the next cell each month, and in the end into rivers and lakes. Ground gets clean in some years, running water in some months.
- **The game says where.** Services have the views "Water pipes" and "Dirty ground", and the inspectors of buildings and land say it.

## Rules

| Street    | Units of water, and of sewage         |
| --------- | ------------------------------------- |
| Local     | 300, as much as two water plants make |
| Collector | 750                                   |
| Arterial  | 2,000                                 |

- When there is too little water, all buildings of a connected street lose the same share, as before. Then pipes limit what gets there, and those near a plant are served first. What does not fit stays in the tanks.
- Water that comes from another group of streets, for buildings beside both, does not count for pipes.
- 1,000 units of sewage make a cell as dirty as it can be. Each pass of a flood brings up three times what a building sends.
- 4% of the dirt fades in a month, and 40% in water. A tenth of the rest runs downhill.
- The dirtiest ground harms people as much as air that is 60% as bad as the worst. A plant makes 70% less water from the dirtiest place, and looks for a cleaner one nearby.

## Saves

`soil` is new and optional: the dirty cells, row by row. It is absent if all ground is clean, and old saves have clean ground. The format stays 2. Cells off the map, twice, out of order or with dirt that cannot be are refused.

## Where it is

`engine/prism/city/src/lines.rs` has the capacities and the flow, `water.rs` and `sewage.rs` use it, and `soil.rs` owns the dirt.
