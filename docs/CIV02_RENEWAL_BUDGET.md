# Budget for renewals

Buildings and vehicles of the city's services wear down, and so do parks. So far, someone had to inspect each facility and pay for [its renewal](CIV02_CAPITAL_RENEWAL.md). With **Renewals** in the Budget panel, the city does that by itself, for up to $2,000, $5,000, $10,000, $20,000 or $50,000 a month.

At the end of each month, after the bills, the city looks at all buildings at 80% condition or below and all fleets at 70% or below, and [parks](PUB01_PARK_WEAR.md) at 80% or below, and renews the most worn first. It pays the same price as in the Inspector and gets the same: a condition of 100%. What costs more than what is left of the month's budget waits, and the city goes on with the next one.

- **Bills come first.** In a month in which the city could not pay all of its bills, it renews nothing. It never spends more than it has.
- **Nothing is carried on.** What is left over stays in the treasury. So a budget of $5,000 never pays for the engines of a fire station, which cost $10,000. The panel says how many buildings and fleets cost more than the budget of a month. They can still be renewed in the Inspector.
- The panel also says what the last month's money went into, and what it would cost to renew all that is worn. The Budget's cash statement counts it under **Maintenance and renewals**.

**Who owns it.** `RenewalBudget` (`engine/prism/city/src/renewal_budget.rs`) has the limit and what was spent in the last month. `city/src/city/renewal_budget.rs` puts all that is worn in order and then uses the same renewal as the Inspector, so there is one rule for prices, one payment and one way in which vehicles return to service.

**Saves.** `renewalBudget`, left out without a budget. Older saves load without one. See [Save format](SAVE_FORMAT.md#renewal-budget).

**Not there yet.** Delivery times, bids, and budgets by district. Power stations and roads have their own care.
