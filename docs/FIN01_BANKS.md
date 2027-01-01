# Banks

The Economy panel says what everyone in the city has in the bank and what they owe it:

| Who                   | What they have         | What they owe                                          |
| --------------------- | ---------------------- | ------------------------------------------------------ |
| Households            | Their savings          | What they borrowed when their income was too low       |
| Buyers of homes       | Counted with households | What is left of their mortgages                       |
| Owners and developers | Cash from rents and sales | Loans for land, buildings and construction          |
| Firms                 | Their cash             | What they borrowed when they lost money, or to move    |

What banks lent beyond what people in the city brought them comes from outside the city. If people brought more, the rest is kept outside.

**The risk of loans.** A firm that closes repays what it can. The rest is lost to the banks. At each settlement, every 5 months, banks look at how much of all that a sector owed in the 5 months before the last settlement was never repaid, and ask all firms in it for more:

```text
interest = 2% × (1 + 2 × share never repaid in the sector + share never repaid in all sectors)
```

So firms pay from 2% of their debt at each settlement to 8%, if nobody anywhere repaid anything. Sectors that repay their loans again pay 2% again after the next settlement. More interest means more debt, and a firm with too much debt [closes](ECO08_SECTORS.md).

**When one falls, others stumble.** The last part of the formula is for everyone: what banks lose in one sector makes loans dearer in all. A wave of closures among factories also costs the shops. That is why the panel warns early. **Loans at risk** counts the firms that owe more than 80% of what banks let them owe. It says what banks would lose if all of them closed now, after they paid with the cash that they have, and what each firm in the city would then pay for its loans at least.

**What savings earn.** Banks pay households 1% a year for what they saved, in parts each month. If banks lost some of all that firms owed, they pay less, and nothing at all once they lost 20% of it. The books of households show what came in, and the banks pay it.

**What players can do with it.** The panel lists the sectors where loans cost more, those with the most risk first. Fewer firms have to close where there are workers, goods, good services and lower taxes, and [subsidies](ECO04_SUBSIDIES.md) help firms with losses. Then loans become cheaper for all others in the sector too.

**Who owns it.** Nobody keeps books for the banks. `City::banks` adds up the accounts of firms, owners, mortgages and households. `engine/prism/city/src/economy/banks.rs` says what loans cost and which are at risk, from the [books of the sectors](ECO08_SECTORS.md). The city's own bonds are [elsewhere](GOV02_REFINANCING.md).

**Saves.** The last month of the household books has what savings earned, as [`interest`](SAVE_FORMAT.md#car-tax). All else follows from what is saved already.

**Not there yet.** Banks cannot fail and lend to everyone within their limits. Money of firms and owners earns no interest, and the risk of mortgages does not change their price. The numbers are first guesses.
