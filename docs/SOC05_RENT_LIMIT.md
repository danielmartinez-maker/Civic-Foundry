# Limits on rents

Rents follow the market. In a town that grows, they can rise much faster than incomes. In the Housing panel, players choose how much private owners may raise them: by 5% a year, by 2%, or not at all. Every city starts without a limit.

**How it counts.** The limit starts from what each home costs on the day of the rule, and goes up a little each month. If the market asks for less than that, the rent is what the market asks for. A new building starts with the rent of the market, and is limited from then on. If players choose another limit, it starts from what people pay on that day. Without a limit, rents go to what the market pays at once.

**What renters get.** They pay less, so they save more and owe less, and fewer of them are poor. [Rent assistance](SOC05_RENT_ASSISTANCE.md) costs the city less, as it pays for a part of the rent. The limit is for all renters, whatever they earn.

**What it costs.** Owners lose what renters save.

- They repair less, by the same share as they earn less. So buildings wear faster.
- Developers count with 10% less rent for homes if rents may not rise, 8% less at 2% a year, and 5% less at 5%. So fewer homes pay off for them.

**In a sample town** with 20 homes for rent and for sale, the market asked for $1,360 a month after six years. With 5% a year, rents were $1,053, and with no rise $810. Renters owed $1.4 million together without a limit, $0.9 million with 5%, and $0.6 million with no rise. Buildings were 1 point worse after three years, and up to 4 points after four. Many households with low incomes could still not pay, as $810 is more than half of what they earn.

**What stays as it was.** The prices of homes for sale, and the rents of [city homes](SOC05_PUBLIC_HOMES.md), which the city sets itself.

**What players see.** The Housing panel says how many households pay less because of the limit, and how much less. The Inspector says it for each building.

**Who owns it.** `RentLimit` in `engine/prism/city/src/rent_limit.rs` owns the rule and what each home cost when the limit began for it. `Market` applies it to rents. See [the save format](SAVE_FORMAT.md#rent-limit).

**Not there yet.** Limits for some kinds of homes or some parts of the city, help for owners, and owners who sell because of a limit.
