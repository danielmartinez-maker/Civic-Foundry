# Profit tax

In the Budget panel, players can take a share of the profits of firms, from 5% to 30%. Without a choice there is no such tax.

**Who pays.** Firms settle their books every 250 ticks, or five months, and then pay that share of [their profit](SIMULATION.md#profits-of-firms). Those with a loss pay nothing. The tax on sales, which follows from the tax rates of the zones, is a cost before that and stays as it is.

**New firms.** Players can spare them. Then a firm pays nothing for its first two settlements, about ten months.

**Losses.** Players can let losses lower the tax on later profits. From then on, each firm keeps its losses, and only pays for a profit once it has made up for them. New firms that are spared keep their losses until they have to pay. Losses from before the rule do not count, and when players end the rule or the tax, firms lose what they kept by their next settlement. So firms that had a bad year recover with more cash, and the city gets less for a while. Losses are lost when a firm closes.

**What it costs the city.**

- The money leaves the accounts of the firms. Those with less cash pay their debts later, and grow later.
- The health of a firm rises with its profit after tax. So firms that pay recover more slowly from bad times.
- Fewer people start a firm: at 30%, a chance of success has to be 10 points better than without the tax. If new firms are spared, it is half of that, and if losses count, it is 80% of it.

The tax never turns a profit into a loss.

**What it brings.** The treasury gets the money at the end of the same month, so it comes every fifth month. That is little: in the main test city, 10% brought $197 in 5,000 ticks and 30% brought $744, while the other taxes brought $80,000. Shops earn some money, but few factories and warehouses do. Lenders do not count it as income when they decide how much a city can owe, as it is not there each month.

**What players see.** The Budget panel says how many firms pay, how much that is if the next books are like the last, when that is, how much came in so far, and which losses could still lower later tax. Without a tax it says what 10% would bring. The Inspector shows what a firm paid and which losses it has left, and the Economy drawer the sum.

The opposite are [subsidies](ECO04_SUBSIDIES.md).

**Who owns it.** `ProfitTax` in `engine/prism/city/src/profit_tax.rs` owns the rate, the reliefs and what the treasury has not got yet. Each firm's account has its losses. `Ledger` moves the money and has the sum, and `Treasury` gets it with the other income. See [the save format](SAVE_FORMAT.md).

**Not there yet.** Other rates for single trades or firms, a tax on wages, firms that hide profits or move away because of the tax, and competition with other cities.
