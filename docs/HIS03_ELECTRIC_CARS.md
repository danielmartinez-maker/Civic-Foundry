# Electric cars

All private cars burn fuel until the city pays for charging points. Players choose that in the City panel.

**How people switch.** With charging points, 2% of all private cars become electric each month, until 80% of them are after more than three years. Without them, 1% of the cars go back to fuel each month. So a city that stops loses what it gained, but slowly.

**What it costs.** Charging points cost $0.50 a month for each resident, as long as the city pays for them.

**What electric cars do.**

- They do not make the [air](ENV02_AIR.md) dirty where they drive.
- They do not count in the [carbon footprint](ENV06_CARBON_POLICIES.md) of traffic.
- They need power at home. If all cars were electric, homes would need 30% more power for them, so 24% more at most. Gas stations that make this power pollute in their place.

They are as slow in jams as all other cars and take as much room.

**What players see.** The City panel says what share of the cars is electric, how much more power homes need, and what charging points cost. Before the first choice, it says what to expect.

**Who owns it.** `ElectricCars` in `engine/prism/city/src/city/electric_cars.rs` has the choice and the share. Air, carbon and the power that buildings need ask it.

**Saves.** The optional field [`electricCars`](SAVE_FORMAT.md#electric-cars). Older cities have none.

**Not there yet.** Electric buses and trucks, cars with an age, points at certain streets, charging when there is much sun, and quieter streets. How the population changes over an era, which is also part of this item, is missing too. The numbers are first guesses.
