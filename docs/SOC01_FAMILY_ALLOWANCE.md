# Family allowance

The city can promise families money for each child who lives with them: $60 or $120 a month.

**What it does.** Families spend a part of it as they do with their other income, and have the rest for their home. So they pay off debts and save more, and fewer of them are [poor](SOC01_POVERTY.md). Less worry about money means less [stress](SOC04_STRESS.md) at home, and families with savings [rise](SOC04_MOBILITY.md) more often. It does not change which homes people look for.

**Who gets it.** All families, as at first, or only those with low incomes. The second costs less. Families with middle incomes who are poor because of many children or no work then get nothing, so a few more stay poor than if all got it.

**What it costs.** The city pays a tenth, and the country pays the rest, as with [rent assistance](SOC05_RENT_ASSISTANCE.md). The next settlement pays what families got.

**If the city lacks money.** A city that did not pay all its bills of the last month gives nothing. It goes on when the bills are paid.

**What players see.** The Housing panel, under Family allowance, has both choices, how many children there are and what the city pays. For each other choice it says how many households would be poor today and what the city would pay.

**Who owns it.** `FamilyAllowance` in `engine/prism/city/src/family_allowance.rs` owns the choice and what is owed. `Households` pays it out with the other income of the month.

**Saves.** The optional field [`familyAllowance`](SAVE_FORMAT.md#family-allowance).

**Not there yet.** More children because of it. The amounts and the share of the city are first guesses.
