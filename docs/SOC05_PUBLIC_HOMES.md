# City homes

The city can build homes itself and own them. They are for people with low incomes, and those without a home come first.

Click a free lot that is zoned for homes with Inspect, choose a building and press Build homes. There is no tool for it. The city can build what the zoning and the ground allow on that lot: houses, row houses or apartments.

|                              |                                                                                    |
| ---------------------------- | ---------------------------------------------------------------------------------- |
| Building                     | The land, the construction, planning and preparing the ground, as for others       |
| Rent for a household a month | What the market asks there, but $500 at most, or $375 or $250 if players want that |
| Upkeep of a home a month     | $450, also if nobody lives there. There is one home for every two or three people  |

**Who can live there.** Only people with low incomes, and only to rent. $500 is less than what they can afford by the rule of the housing market, which is $525. Residents without a home choose before others move, so they come first.

**A lower rent.** In the Housing panel, players choose what a household pays at most: $250, $375 or $500, in all city homes. It counts from when homes get new prices, at the end of the month. Tenants then have more left and are [poor](SOC01_POVERTY.md) less often, but the homes can cost the city more than they earn.

**Nobody comes for them.** Empty city homes do not bring people to the city. But if residents move into them from elsewhere, their old homes are free, and newcomers can take those.

**What it costs and earns.** The city pays for the building at once. It opens when it is finished, as any other. Rents come into the treasury with the settlement after the month they are for. The upkeep is part of the bill for services. The city pays itself no property tax and no development fee. Lenders do not count the rents as income.

**What stays the same.** The buildings need power, water and services, age, and can be flooded, as all others.

**Nobody buys or replaces them.** The homes are not for sale. Developers do not replace the buildings, and landlords do not get the rents. The city can tear them down. Those who live there then need another home, and nothing is paid back.

**What players see.** Before building, the Inspector of a free lot shows what each building costs, the rent and the upkeep. The Inspector of a building shows that the city owns it, who lives there, the rents and the upkeep. The City panel shows the same for all city homes, the Budget names what they cost and earn, and Search finds them as “City homes”.

**Whether it helps.** In a full sample town of 200, a building with 10 residents was torn down, and a shelter took them in. Without city homes, all 10 were still there two years later. With a building for 10 people for $77,341, 6 of them had no home after two months, and nobody after a year. It then earned about $2,600 a month, for $1,800 of upkeep. So it pays for itself, but only after about eight years.

**What can go wrong.** On a lot that is taken, without money, or with a building that is not allowed there, nothing is built and nothing is paid.

**Who owns it.** `PublicHomes` in `engine/prism/city/src/public_homes.rs` owns which buildings belong to the city and the rents on their way. The buildings are with all others in `Buildings`, and those who live there are in `Residents`. Tenants, rents and upkeep are worked out from them in `city/src/city/public_homes.rs`, and never saved.

**Saves.** An optional field, without a new format. See [the save format](SAVE_FORMAT.md#public-homes).

**Incomes stay low.** These homes are only for low incomes, so nobody who lives there [rises](SOC04_MOBILITY.md) to a higher income group.

**Not there yet.** The city cannot buy or sell homes, ask for other rents in single buildings, or choose who moves in.
