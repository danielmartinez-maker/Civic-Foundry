# Loans of new firms

A city can vouch for the debts of new firms. Banks lend those firms more, so that more of them get over a bad start, but the city pays the bank if one fails anyway. The choice is in the Budget panel, below the subsidies.

**Why.** Banks lend a firm only as much as six payrolls and its goods are worth. Most firms that fail reach this limit in their first years.

**Which firms.** Each firm that opens while the city vouches, and those that have not settled their books yet. If the city stops, it still vouches for those from before.

**How much.** At first $20 for each job that is usual in the trade: $160 for a shop, $280 for a factory. This gets smaller by an eighth each time the books of the firm are settled, every five months. A firm that still owes too much then fails.

**What it can cost.** If a firm closes because it lost money, banks take its cash first. The city pays the rest of the debts, up to what it vouched for, at the end of the month. If its building is gone, the city pays nothing.

**What it does.** In the living city that tests use, 28 firms fail in 16 settlements instead of 47.

**What players see.** For how many firms the city vouches, what it would pay if all of them failed now, and what it has paid so far.

**Who owns it.** `LoanGuarantees` in `engine/prism/city/src/loan_guarantees.rs` owns the choice, the firms it covers and the bill. The ledger of `Economy` still owns the money and debts of firms, and books what the city pays to the banks.

**In saves.** `loanGuarantees`; see [the save format](SAVE_FORMAT.md#loan-guarantees).

**Not there yet.** A budget or a limit for guarantees, a choice of trades, loans for firms that want to grow, and insurance of firms. The numbers are first guesses.
