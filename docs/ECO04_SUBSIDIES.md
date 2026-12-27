# Subsidies for firms

In the Budget panel, the city can pay a part of the wages of firms: 10, 20 or 30%. Players choose who gets it: all firms, shops, wholesale and warehouses, or factories.

**When.** Firms settle their books every 250 ticks, or five months, and get the money then. The treasury pays at the end of the same month.

**What it does.**

- Firms have more money. They pay back their debts sooner, and those with a profit and no empty jobs can grow.
- The health of a firm follows its profit, and the subsidy counts for that. So fewer weak ones close.
- More people start a firm of such a kind: at 30%, a chance of success can be 10 points worse than without it.

A subsidy is income, so firms with a profit pay [the profit tax](ECO04_PROFIT_TAX.md) on it if there is one. Residents earn no more: that is what [the minimum wage](SOC01_MINIMUM_WAGE.md) is for.

**What it costs.** Wages in the books of firms are small numbers, as all their money is, so the amounts are small next to the other costs of a city.

**What players see.** The Budget panel says how many firms get money, how much that is if the next books are like the last, how many of them would lose money without it, and what was paid so far. Without subsidies it says what 20% would cost. The Inspector shows what a firm got, and the Economy drawer the sum.

**Who owns it.** `Subsidies` in `engine/prism/city/src/subsidies.rs` owns the choice and what the treasury has not paid yet. `Ledger` moves the money and has the sum. See [the save format](SAVE_FORMAT.md#subsidies).

**Not there yet.** Contracts with single firms, conditions such as a number of jobs, tax breaks by trade, and competition with other cities.
