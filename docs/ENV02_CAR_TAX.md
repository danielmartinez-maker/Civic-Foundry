# Tax on cars

The city can take a tax from people who have a car: $10 or $25 a month for each. Players choose that in the City panel.

**Who has a car.** Of people with low incomes 55%, of those with middle incomes 85%, and of those with high incomes 95%. Families have one more often, and old people less often. Who cannot walk far always has one.

**What it changes.** Some people give their car up. For each dollar of the tax, those with low incomes give up 0.8% of their cars, those with middle incomes 0.4%, and those with high incomes 0.2%. They go by bus, by bicycle or on foot, so there is less traffic, less [dirt in the air](ENV02_AIR.md) and less noise. But without a bus, they may not reach shops and work. If the tax ends, they buy a car again.

**What it brings.** Households pay it each month from what they earn, so they save less, or borrow. Nobody knows which single household has a car, so each pays as much as households like it do on average. The treasury gets each cent in the same month, as **Car tax**.

**What players see.** The City panel says how many cars people have, and what each tax brings and how many cars it leaves. The People panel says what all households paid, and the Inspector what one pays.

**Who owns it.** `CarTax` in `engine/prism/city/src/city/car_tax.rs` has the rate and what came in. `car_shares` in `engine/prism/city/src/travel/demand.rs` says who has a car, for the tax and for journeys.

**Saves.** The optional field [`carTax`](SAVE_FORMAT.md#car-tax). Older cities have none.

**Not there yet.** Lower rates for electric cars, taxes on delivery vans, and how voters like it. The numbers are first guesses.
