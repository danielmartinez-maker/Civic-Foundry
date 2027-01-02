# Last months of households

The Housing tab shows how all households changed from month to month, below **Households & People**: how many people there are and how many work or look for work, what came in and went out, and what they have saved and owe.

**What players can read.** The panel has the last six months, the newest first. Above them, one line compares the last month with the one a year before, or with the oldest that the city remembers. A city that was just founded shows nothing until its first month ends.

**What counts.** Everyone in the city counts, also those without a home, so there can be more people than in the lines above, which are about homes. Income is wages, pensions, other help and money for children. Spending is the cost of living, rents and the cost of own homes. Charges for water and sewage are not part of it, but they do lower the savings. People who come bring savings along, and those who leave take theirs. So savings can change by more than income less spending.

**Who owns it.** `Months` in `engine/prism/city/src/household_months.rs` is a part of `Households`. The last step of a month writes it down from the households and their books. Nothing in the city depends on it.

**How much is kept.** 24 months, which are two years. The oldest go first.

**Saves.** `residents.months`, absent before the first month ended. Cities from older saves start with an empty list. See [the save format](SAVE_FORMAT.md#household-months).

**Household-type history (HOU-03, PIN 42913).** In Housing, opt into recording each household type. The next ordinary month end records the existing seven actual household types, including households without a home, using their current membership and worker status. Each observation includes counts, employed and looking for work, savings and debt; the categories exactly partition the existing citywide totals. Category flows are not recorded because household books currently aggregate income and spending at city level. No assumption about monthly incomes is made. The panel shows up to six actually observed months, newest first, with expandable descriptions. Earlier unobserved months are not filled in. Turning off recording retains earlier observations until they age out of the same 24-month history.

The existing Months owner collects these optional fields in the existing month-end pass, with no additional per-tick scanning. Each category snapshot is allocated only when the player enables recording, keeping the default history compact. Save format 2 is unchanged: absent setting means off; absent category data means no observation; invalid category order, values and aggregate partitions reject the entire load.

**Not there yet.** Months by districts, category income and spending flows, what households want to buy and where they want to work.
