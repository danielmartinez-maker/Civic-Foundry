# Tax on wages

The city can take a part of what people who live here earn. Players choose that in the City panel: nothing, 1% or 3%.

**Who pays.** Households, with the rest of their month: the same part of all that they earn from work. Pensions, grants and money for children are free of it. What they pay is missing in their savings, so some get into debt sooner.

**What it changes.** Fewer people move in: 5% fewer with the low rate and 15% fewer with the high one. Firms pay the same wages as before.

**What players see.** The City panel says what each rate would bring with the wages of the last month. The Budget panel has the money among the income, the line about households says what all of them paid, and the Inspector shows it for a household.

**Who owns it.** `WageTax` in `engine/prism/city/src/city/wage_tax.rs` has the rate, and what came in until the next budget. `Households` works out what each pays, and its books have the sum.

**Saves.** The optional field [`wageTax`](SAVE_FORMAT.md#wage-tax). Older cities have no such tax.

**Not there yet.** Rates that rise with incomes, rates for single trades, people who work here but live elsewhere, and firms that hide profits. The numbers are first guesses.
