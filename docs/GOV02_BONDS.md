# Municipal bonds

The city can borrow money at once and pay it back month by month. The panel **Budget → Bonds** shows what the city owes, what a new bond would cost, and a button to repay each bond early.

**What lenders offer.** Bonds run 2, 5 or 10 years. The rate stays as it was on the day of the sale, unless the city asks for a lower one. It is the city's usual interest rate, plus 0.5% for 5 years or 1% for 10 years, plus up to 3% the closer the city gets to its limit.

| Rule                                     | Value                                                                                     |
| ---------------------------------------- | ----------------------------------------------------------------------------------------- |
| Smallest bond                            | $10,000, in whole dollars                                                                 |
| Most that a city can owe when it borrows | $50,000 and 24 months of taxes, fares, tolls and water charges, as in the last settlement, minus half of the [pensions](GOV04_PENSIONS.md) that no money is there for |
| Bonds at once                            | 12                                                                                        |

A city with a [rule on debt](GOV04_DEBT_RULE.md) can owe half of that, and its bonds cost less.

Lenders refuse a city that did not pay all its operating costs or all its debt service in the last settlement.

**What a month costs.** Every settlement charges interest and a part of the debt, in equal payments, so that the last payment is the last of the debt. Operating costs come first. The oldest bond is next in line. What the city cannot pay stays in the debt with its interest, so that later payments rise. After the last month of its term, a bond is due in full until it is paid.

**What missed payments do.** The rating becomes Distressed, the interest rate for the whole city rises, nobody lends to the city, and players get a warning. Services do not get worse, as their bills are paid first.

**Early repayment.** The city can pay all that it owes on a bond at any time, without a fee and without interest for the month that has begun.

**Lower rates.** If lenders ask less than on the day of the sale, the city can lower the rate of a bond for a fee. See [Lower rates for old bonds](GOV02_REFINANCING.md).

**Who owns it.** `Bonds` in `engine/prism/city/src/bonds.rs` owns the debts. Cash only moves through `Treasury`, with a posting for each sale, each month of debt service and each early repayment. The cash statement lists them as bonds and debt service, not as income. The monthly balance in the top bar includes debt service, but not the money from new bonds.

**Saves.** Optional fields, without a new format. See [the save format](SAVE_FORMAT.md#bonds).

**Not there yet.** Procurement, bonds for a certain project, and voters who have to agree. The reserve for transit depots does not count debt service.
