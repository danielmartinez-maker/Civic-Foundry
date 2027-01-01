# Programs in parks

The city can offer sports and classes in its [parks](PUB01_PARKS.md). Players choose that in the City panel, for all parks at once.

**What it changes.** All parks are worth 25% more to people who live near, so homes there have a better neighborhood. But visitors [wear the parks down](PUB01_PARK_WEAR.md) 50% faster, so they need to be renewed sooner. Crowded parks gain less, as there is still only so much room.

**What it costs.** $0.15 a month for each visitor that the parks have room for: $18 for a pocket park, $36 for a playground and $63 for a sports court.

**What players see.** The City panel says what programs cost and bring. The Inspector shows the worth and the wear of a park with them.

**Who owns it.** `ParkPrograms` in `engine/prism/city/src/city/park_programs.rs` has the choice. `ParkAccess` works out what parks are worth with it, and `Parks` keeps their wear.

**Saves.** The optional field [`parkPrograms`](SAVE_FORMAT.md#park-programs). Older cities have none.

**Not there yet.** Programs of single parks, seasons for them, fees, and trips to parks. The numbers are first guesses.
