# Reserve fund

A city can set money aside for bad times, for example when [the region buys less](REG05_SLUMPS.md). The Budget panel has the choice under Reserve fund: no fund, or one that holds the costs of 1, 3 or 6 months. Costs are all bills and the debt service of the last month.

**How it fills.** After the bills of a month are paid, half of what is left over goes into the fund, until it is full. In a month that earns less than it costs, nothing goes into it. The fund earns 2% interest a year. That is less than any bond costs, so it does not pay to borrow money and save it.

**When it helps.** If the city does not have enough money for its bills and bonds, the fund pays what is missing, or all that it has. So services go on, and [lenders](GOV05_CREDIT_HISTORY.md) see no unpaid bill. It does not pay for construction.

**What lenders think.** A fund that pays for 6 months takes 0.5 points off the yearly rate of new bonds, and a smaller one takes off its share of that.

**Getting money back.** With a smaller fund, or none, what is too much comes back at once.

**Who owns it.** `ReserveFund` in `engine/prism/city/src/reserve_fund.rs` owns the size and the balance. Money moves between it and the treasury with a posting each time, and the cash statement has a line for them. Only interest adds to both together.

**In saves.** `reserveFund`; see [the save format](SAVE_FORMAT.md#reserve-fund).

**Not there yet.** Banks with deposits and reserves of their own, a central bank that sets rates, and other places to invest. The numbers are first guesses.
