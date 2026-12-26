# Shelters

People can lose their home, for instance if the building is torn down or replaced. Those who find no other home leave the city when the month ends, unless they have a bed in a shelter.

Pick the Shelter tool (Z) and build one on a free cell beside a road for $25,000. A new shelter has 20 beds. Click it with Inspect to choose how many it has. A city can have any number of shelters.

| Beds | Staff | Cost each month |
| ---: | ----: | --------------: |
|   20 |     2 |            $150 |
|   40 |     3 |            $250 |
|   80 |     5 |            $450 |

**Who stays.** Each month, as many people without a home can stay as there are beds in all shelters. The others leave. Beds do not belong to a neighborhood: it does not matter where the shelter is. Those who stay are residents like everyone else, and move into the next home that is free and that they can afford.

**Nobody comes for a bed.** People move to a city for homes only. While residents are waiting in shelters for a home, newcomers do not take their places.

**What they think.** Adults without a home do not approve of the city, with a bed or without. Those without a bed vote against the mayor, and against what the mayor asks in a referendum. Those with a bed do not vote.

**What it costs.** Every bed costs money, used or not. The cost is part of the bill for services. If the city pays only a part of its bills, only that part of the beds is open, rounded down. Those who work in a shelter are residents, as in other public buildings, so they are missing elsewhere.

**What players see.** The Inspector shows the beds, the staff, the cost, how many people in the city have no home and how many of them have a bed. Under “Unplaced residents”, the City panel shows the same for all shelters, or warns that those without a home will leave if there are no beds. The Budget names the cost of all shelters.

**Whether it helps.** In a full sample town of 200, one apartment building with 10 residents was torn down. Without a shelter, 190 people were left after a month. With one, all 200 stayed. They were still waiting for a home more than 2,000 ticks later, because nobody built one. A shelter keeps people, but it does not replace homes.

**What can go wrong.** Without money, on a taken cell or away from roads, nothing is built and nothing is paid. When a shelter is torn down or gets fewer beds, those who lose their bed leave at the end of the month.

**Who owns it.** `Shelters` in `engine/prism/city/src/shelters.rs` owns where shelters are and how many beds they have. Who has no home is known by `Residents`, as before. Who sleeps in a shelter is worked out from both in `city/src/city/shelters.rs`, and never saved.

**Its picture.** A shelter looks like a hotel. It has no model of its own yet.

**Saves.** An optional field, without a new format. See [the save format](SAVE_FORMAT.md#shelters).

**Not there yet.** Nobody loses their home because they cannot pay for it. People do not travel to shelters, and life there changes neither their health nor their work. Segregation is not part of this.
