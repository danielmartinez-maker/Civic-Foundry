# A rule on debt

Lenders allow a city to owe a certain amount. With a rule, the city promises to owe no more than half of that, and [bonds](GOV02_BONDS.md) get cheaper. Players choose that in the City panel.

|                                 | Without a rule     | With a rule     | A year after it was given up |
| ------------------------------- | ------------------ | --------------- | ---------------------------- |
| Most debt when the city borrows | What lenders allow | Half of that    | What lenders allow           |
| Rate of new bonds               | As usual           | 0.5 points less | 1 point more                 |

**What it changes.** The lower rate also holds when the city refinances a bond or gets more time for one. Bonds that it has keep their rates.

**When there can be none.** A city that owes more than half already has to pay back bonds first. If its income falls later, it keeps the rule but cannot borrow until it owes less.

**Giving it up.** Players can do that at any time. Lenders remember it for twelve months and ask for more. They do not believe a new promise before that.

**What players see.** The City panel says how much the city could owe with a rule, what that is worth, and how long lenders remember. The Budget panel has the limit that counts now.

**Who owns it.** `DebtRule` in `engine/prism/city/src/city/debt_rule.rs` has the promise and the memory of lenders. `Bonds` still owns all debt, and `CreditHistory` the trust that comes from paid bills.

**Saves.** The optional field [`debtRule`](SAVE_FORMAT.md#debt-rule). Older cities have none.

**Not there yet.** Rules on deficits or on what the city spends, pensions of other residents, and cuts of claims. The numbers are first guesses.
