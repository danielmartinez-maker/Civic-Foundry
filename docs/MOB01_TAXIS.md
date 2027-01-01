# Taxis

Players choose in the City panel how many taxis the city licenses: none, a few or many. Without licenses there are none, as before.

**Who takes one.** Everybody can, and people choose as they do between walking, cycling, transit and their own car: by time and money. A ride costs $1, and $0.10 more for each cell. People wait 16 ticks if there are few taxis and 6 if there are many. So mostly those without a car take one, and those who find no place to park at the end of the way. For people with low incomes, each dollar counts more.

**What they do to the city.** Fewer people stay at home because they have no way to go. But taxis take the same streets as cars, and wait in the same jams. They pay [tolls](TRN05_BUSY_TOLLS.md), which passengers pay in turn. Some passengers would have taken a bus or train, so transit earns less. At the end, a taxi drives on, so it needs no place to park.

**What players see.** The City panel says what a ride costs, and how many people took a taxi last month. In reports on travel, people in taxis count as people in cars.

**What it costs.** The city pays nothing and earns nothing. Passengers pay the drivers.

**Who owns it.** `Taxis` in `engine/prism/city/src/city/taxis.rs` has the licenses and counts rides. `Travel` decides who takes a taxi, and puts passengers into cars together with the drivers of the same trip.

**Saves.** The optional field [`taxis`](SAVE_FORMAT.md#taxis). Older cities have none.

**Not there yet.** Taxis on their way without a passenger, ranks, rides that strangers share, and more waiting when many people want one at once. Trolleybuses are not there either. The numbers are first guesses.
