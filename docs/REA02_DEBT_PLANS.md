# Plans to pay debts back

Households that lack money for a month borrow it. Renters with large debts can [lose their home](REA02_EVICTIONS.md), and owners can go bankrupt. The city can offer them plans to pay their debts back. Players choose that in the City panel.

**What it changes.** For each dollar that a household pays back from what is left of its month, the city adds another one, up to $60 a month for each household. Debts end up to twice as fast, so fewer households are behind with the rent when a court decides. Those who have nothing left at the end of the month pay nothing back, and get nothing: they need [cheaper rent](SOC05_RENT_ASSISTANCE.md) or work.

**What it costs.** What the city adds, with the bills of the next month. It is part of the services in the budget. If the city stops, it still pays for what it added before.

**What players see.** The City panel says how many households owe how much, and what the city added last month. The People panel has that in the money of households.

**Who owns it.** `DebtAdvice` in `engine/prism/city/src/city/debt_advice.rs` has the choice and what the city owes. `Households` still owns all savings and debts, and their books have the payments as money from the city.

**Saves.** The optional field [`debtAdvice`](SAVE_FORMAT.md#debt-advice), and `debtHelp` in the month of the household books. Older cities offer nothing.

**Not there yet.** Commercial leases, courts as buildings, and banks that evict owners who only miss payments. The numbers are first guesses.
