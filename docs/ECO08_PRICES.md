# Prices, wages and the money of households

## What changes for players

- **Goods get dearer when firms lack them**, and cheaper when nobody needs what is there. People buy less when shops are dear.
- **The region has prices of its own.** They rise when the city buys much of something, and fall when it sends much.
- **Wages rise for skills that firms cannot find.** Firms pay them and people earn them, so a city that lacks workers has costlier firms and richer people. The minimum wage is a floor under them.
- **Owners can go bankrupt.** Who owes more than a year of the usual income loses their home to the bank and looks for one to rent. Renters who fall behind can be evicted, as before.
- The Economy panel shows prices and wages compared to usual. The Households panel shows what everyone got and paid last month.

## Rules

- Prices and wages move once a month, right after firms work, by a part of the way to the level that fits.

| | Lowest | Highest | Follows |
| --- | --- | --- | --- |
| Goods in the city | 70% | 140% | what firms have, compared to 60% of what they would like to have |
| Goods in the region | 75% | 125% | what the city bought less what it sent, up to 500 units a month |
| Work, by skill | 92% | 130% | open jobs less people without work who could come |

- Each good and each skill has its own. A firm pays by the skills that its trade needs.
- People without work who cannot get to any workplace do not make wages fall. So wages can rise in a city with bad streets and many people without work.
- **Every payment has two sides.** Households, employers, funds, the city, landlords, banks, shops and other towns each have an account in cents, and all of them add up to zero. The account of households is always what everyone has less what they owe.
- Landlords get exactly what renters pay, and what the city and the country add for low incomes. Before, they got what homes asked for, also when a limit on rents was lower.
- People bring money from other towns and take it along when they leave. Who dies alone leaves it to relatives elsewhere.
- When owners go bankrupt, the bank loses what they owed.

Firms and landlords still count in units of their own, much smaller than those of households, so what employers pay in one account is not what firms book in another.

## Saves

`economy.markets` has the prices and wages, and `residents.books` the accounts and the last month. Both are optional and absent if they say nothing new, and the format stays 2. Loading refuses prices outside the limits, accounts that do not add up to zero, and accounts that differ from what households have.

## Where it is

`Markets` in `engine/prism/city/src/economy/markets.rs` owns prices and wages. `Books` in `city/src/household_books.rs`, a part of `Households`, owns the accounts. `Incomes` tells people and firms what work costs.
