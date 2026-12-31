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

**Not there yet.** Prices of rooms that change by season, conventions, and what stadiums and festivals earn by season.
