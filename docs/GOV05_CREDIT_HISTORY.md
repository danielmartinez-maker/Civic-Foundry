# Credit history

Lenders remember for years how the city paid its bills.

**The rating.** Trust goes from -1 to 1. A new city starts at 0, with the rating BBB.

| Rating | From trust | Without an unpaid bill, a new city gets it after |
| ------ | ---------: | -----------------------------------------------: |
| AAA    |       0.85 |                                        51 months |
| AA     |       0.50 |                                        30 months |
| A      |       0.20 |                                        12 months |
| BBB    |      -0.10 |                                          at once |
| BB     |      -0.40 |                                                  |
| B      |      -0.75 |                                                  |
| C      |      below |                                                  |

- **A month with all bills paid** adds 1/60. A month without any bills changes nothing.
- **A month with an unpaid bill**, for services or for bonds, takes away 0.15. That is as much as nine good months.
- **A [default](GOV06_RESCUE.md)** ruins it: trust falls to -1.

**What it changes.** Only new [bonds](GOV02_BONDS.md). Each of those the city already has keeps its rate.

| Trust | Rate of a new bond | What the city can owe |
| ----: | -----------------: | --------------------: |
|     1 |    1.2 points less |              30% more |
|     0 |                    |                       |
|    -1 |      4 points more |              30% less |

What lies between is in proportion.

**What players see.** The Budget panel, under Bonds, has the rating, how long the city has paid all its bills, when a better rating comes, and what the rating changes.

**Who owns it.** `CreditHistory` in `engine/prism/city/src/credit_history.rs`. `Bonds` reads it when lenders make an offer. The operating credit of the last month in `budget.rs` stays as it was.

**Saves.** The optional field [`creditHistory`](SAVE_FORMAT.md#credit-history).

**Not there yet.** Audits by others, rates that change after a bond was sold, and what the rating means for firms and mortgages. The numbers are first guesses.
