# Cities without money

A city that cannot pay its bills has two ways out. Both have a price.

**The emergency.** Each month the city pays for services first, and then its bonds. If it cannot pay all of that for 3 months in a row, it is in a financial emergency. An alert says so, and the Budget panel shows what players can do under **Help from the region**. Before that, the panel says for how many months the money lasts if the city loses some each month.

**Money from the region.** The region lends as much as six months of what is missing now, and at least $25,000 and at most $1,000,000. There is no interest. Until the city has paid it all back, the region wants one of two things, which players choose when they take the money:

- **Higher taxes.** Taxes for homes, shops and industry are at least 12%. Lower ones go up at once. If the council allows less after a lost election, the limit of the council counts.
- **Savings on services.** No department gets more than 75% of its usual budget, also not in a policy area with more money for services. Higher budgets go down at once. Taxes stay as they are. So residents keep their money, but wait longer for help.

With both:

- The city cannot borrow with bonds.
- After each month without a loss, the region takes a quarter of all cash above two months of bills. Players can also pay everything back at once.

If the region helps again later, the new choice replaces the old one. The region helps again only after a year, and never lends more than 18 months of bills, or $50,000 to a small city. So its money buys time, and players still have to raise taxes or close something. In a sample town that kept its low taxes, the first $25,000 lasted for a year and a half.

**Refusing to pay.** The city can also decide not to pay half of all its bonds back. The rest stays, with lower payments. Then nobody lends to the city for 4 years, and about 1 in 10 voters turns against the mayor for 2 years. It is not possible again before lenders are back. A city can do both.

**What players see.** The Budget panel says what each way costs before players choose, and how much the city still owes. The cash statement counts the money as borrowing. Search finds it with words like "bankrupt".

**Who owns it.** `Rescue` in `engine/prism/city/src/rescue.rs` has the months, the debt to the region and the last default. The bonds stay with `Bonds`, the cash with `Treasury` and the rates with `Taxes`. See [the save format](SAVE_FORMAT.md#rescue).

**Not there yet.** Other terms, such as a later date or a smaller part of the cash, a region that closes services by itself, and lending between banks.
