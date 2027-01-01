# Parks that wear

Parks were as good on their hundredth birthday as on the first day. Now weather and visitors wear them down, and the city can renew them.

- **Wear.** Each month costs every park 1% of its condition. Visitors cost up to 4% more: 2% when as many people come as it has room for, and never more than twice that. So a quiet park lasts for years, and a crowded one needs care soon. A second park nearby also helps the first one.
- **Floods and storms.** In each round of 10 ticks, a park under two meters of water loses another 6%, and less where the water is lower. Winter storms cost all parks up to 4% in a round. So a severe flood can ruin a park beside the river, and the city has to renew it. [Barriers](RSK01_FLOODS.md) keep parks dry, too.
- **Worth.** A park that is worn out is worth 60% less to the homes near it, and in between it loses its share of that. This counts wherever parks count: in rents, in what people think of the city, in their stress and in goals.
- **Renewal.** At 80% condition or below, the Inspector offers to renew the park. The price goes up with the wear, to 60% of what a new one costs. Tearing it down and building another always costs more.
- **By itself.** The [budget for renewals](CIV02_RENEWAL_BUDGET.md) takes worn parks together with worn services, the most worn first. The Budget panel says how many parks are worn and what they would cost.

**Who owns it.** `Parks` (`engine/prism/city/src/parks.rs`) keeps the wear of each park, and `city/src/city/park_wear.rs` has the month and the renewal. `ParkAccess` counts the visitors, as before.

**Saves.** A park in `parks` can have `wear`, from above 0 to 1, left out if it is like new. Parks of older saves load like new. See [Save format](SAVE_FORMAT.md).

**Not there yet.** Trips to parks: visitors are those who live within a walk. Programs in parks, vendors, and crews for their care. The numbers are first guesses.
