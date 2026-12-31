# How good journeys are, place by place

## What changes for players

- **Each part of the city has its own access.** Prices, rents, what gets built and how stressed people are used to follow one number for the whole city. Now they follow the journeys that begin or end nearby. A jam in the north no longer makes the south poorer.
- **Goods have their own way.** Factories and shops are worth more near the ways out of the city that trucks use, and less behind a jam.
- **People walk to stops.** Up to eight cells, or four for those who cannot walk far. Before, only people with a stop right at their door could ride, so nearly nobody did. In a test city of 11,000 people with ten bus lines, 17% of the trips now go by bus, and trips that fail fall from 43% to 25%.
- **Nobody waits forever.** People give up after two departures, or after 100 ticks if that is longer.
- **A crowded line only puts off its own riders**, not those of all lines.

A parcel in the Inspector shows **Journeys from here** or **Journeys to here**, and **Way out of the city**.

## Rules

- The map is divided into blocks of 8 × 8 cells, as for [nearness](URB06_NEARNESS.md). A journey counts for the block where it begins and the one where it should end. One that fails counts as zero.
- Older journeys count less: 70% of what is known is left after each round of 100 ticks.
- Where few people traveled, the average of the city and how near jobs or people are fill in. Journeys of 20 people weigh as much as that guess.
- The way out of the city is how long trucks take to the nearest gateway, on the streets as they are. A fifth of the blocks is measured every 10 ticks.
- Panels still show one number for the whole city, which also decides how fast the city grows, how many visitors come and how voters rate travel.

## Saves

`reached` is new and optional: for each block, how many people set off or wanted to get there, and how many of them made it. It is absent until someone travels. `nearness.gateways` is also new and optional. The format stays 2. Lists for another map, more arrivals than travelers, and numbers that cannot be make a save invalid.

## Where it is

`engine/prism/city/src/reached.rs` keeps the journeys, which `travel/mod.rs` notes. `nearness.rs` measures the way out, and `city/nearness.rs` puts both together for a lot. `travel/journeys.rs` lets people walk to stops.
