# Seasons for visitors

More people travel in summer than in winter, so hotels are not equally full all year.

| Season | Visitors who want to come | With a winter market |
| ------ | ------------------------- | -------------------- |
| Winter | 65% of an average season  | 110%                 |
| Spring | 100%                      | 100%                 |
| Summer | 135%                      | 135%                 |
| Autumn | 100%                      | 100%                 |

Over a whole year, as many want to come as before there were seasons.

**The winter market.** The city can hold one each winter. It costs $1,200 in each of the 3 months of winter, with the monthly settlement, and nothing in the rest of the year.

**What follows.** Hotels have fewer guests in winter, and so shops sell less and the room tax brings less. In summer, a city with few hotels loses visitors who find no room.

**What players see.** The Budget panel, under the room tax, shows how many want to come each week in each season with the city of now, and what the market costs and brings.

**Who owns it.** `engine/prism/city/src/seasons.rs` has the numbers. `City` keeps whether the market is held, and `Interest` in `hotels.rs` counts visitors as before.

**Saves.** The optional field [`winterMarket`](SAVE_FORMAT.md#winter-market).

## Hotel room prices

In Budget, set **Hotel room prices** to **Winter discount, summer premium**. The fixed rate is $100 per guest per week. The seasonal policy quotes $80 in winter, $120 in summer and $100 during spring and autumn. These are private room prices before the separately chosen city tax. The city does not earn the room charge.

The simulation uses one demand model for the four seasonal previews and the booking round. Before rounding whole guests, a 20% discount increases that season’s prospective arrivals by 20%, and a 20% premium reduces them by 20%. The existing seasonal pattern, winter market, demand from attractions, room tax, accessible hotels and available beds still apply. For example, a winter market raises the interest factor to 1.10; the winter discount multiplies that by 1.20. A stranded hotel still gets no arrivals. Previously admitted guests are not displaced when rates change. Taxes still accrue only on actual occupied beds and settle once, independently of the room charge.

The hotel owner saves the policy as an optional boolean. Turning it off restores ordinary demand and the original save shape. There is no separate private hotel cash ledger or new city subsidy.

**Not there yet.** Conventions, and what stadiums and festivals earn by season.
