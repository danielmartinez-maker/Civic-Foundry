# Pensions of city staff

A city can promise pensions to those who work for it. That saves money at once and costs money for many years.

**The promise.** Under **Budget → Pensions of city staff**, players choose whether staff earn pensions. The base is what utilities, services, transit and parks cost in a month, which is mostly wages.

| What                              | How much                               |
| --------------------------------- | -------------------------------------- |
| Staff work for less               | 5% of the base, each month             |
| Staff earn a claim                | 8% of the base, each month             |
| Those who retired get their money | A 120th of all open claims, each month |
| The fund earns interest           | 0.3% each month                        |

So a promise makes the budget better in the first years. After many years without a fund, pensions cost about 3% of the base more than the promise saves.

**The fund.** The city can set aside nothing, half or all of what staff earn in a month. The fund never gets more than what is missing in it. Those who retired get money from the fund first, and from the budget when it is empty. With all of it set aside, the budget is worse at first, but interest pays for most of the difference later.

**If the promise ends,** wages go back to what they were. The claims stay, and the city still has to pay them.

**If the city cannot pay its bills,** it pays the same share of pensions as of all other bills. It still owes the rest. The fund pays in any case.

**What lenders think.** They count half of what is missing in the fund as debt, as the city has to pay it over many years. So the city can borrow that much less, and [new bonds](GOV02_BONDS.md) cost more, by up to 3 points if it could owe nothing more. Refinancing a bond gets dearer in the same way. Money in the fund makes both better at once. Bonds that the city has already keep their rate.

**What players see.** The text under the choice says how much lower wages are, what staff earn, what the city owes, what the fund has, and what the next month costs. Bringing the promise in and taking it back within a year is [a change of course](POL08_REVERSALS.md).

**Who owns it.** `Pensions` in `engine/prism/city/src/pensions.rs` owns the promise, the claims and the fund. The treasury pays pensions with the operating costs. See [the save format](SAVE_FORMAT.md#pensions).

**Not there yet.** Pensions of other residents, single retired persons, cuts of claims, and rules on how much debt a city may have. The numbers are first guesses.
