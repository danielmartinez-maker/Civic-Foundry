# Incomes, savings and poverty

The Housing panel has a part called Incomes & Poverty. It says how many households are poor, which kinds of households they are, and how incomes and savings are spread. The map shows where poor households live (Layers, Housing, Poor households), and the Inspector counts them in each building.

**Who is poor.** A household is poor if it has less than $300 a month after it paid for its home, and $150 more for each other person who lives there. So a family of four needs $750. Its income is what the city already uses each month: the usual income of its band, less for those without work, and a pension for seniors. The price of its home is what it really pays, with [rent assistance](SOC05_RENT_ASSISTANCE.md) and at the rents of [city homes](SOC05_PUBLIC_HOMES.md). People without a home are not counted. The panel shows them as unplaced residents.

**The gap.** One number says how unequal incomes are, and another does so for savings. It is 0.00 if all households have the same, and 1.00 if one has everything. Economists call it the Gini coefficient. Debts count as no savings.

**What would help.** The panel says how many fewer would be poor today if everyone had work, and how many fewer with full rent assistance. Nothing else changes in this calculation, so rents and the people in the city stay as they are. The panel has the same for a [minimum wage](SOC01_MINIMUM_WAGE.md) and for a [family allowance](SOC01_FAMILY_ALLOWANCE.md).

**Earlier years.** At the end of each year, which has 600 ticks, the city keeps these numbers. The panel compares the last three years. A save has the last ten.

**Poverty changes nothing by itself.** It only measures. What homes cost people counts for what they [think of the city](POL01_PUBLIC_OPINION.md) already.

**Who owns it.** Incomes and savings belong to `Households`, and prices to `Market`. `City::wealth` in `engine/prism/city/src/city/wealth.rs` works everything out from them. Only the earlier years are saved, by `WealthYears` in `engine/prism/city/src/wealth.rs`. See [the save format](SAVE_FORMAT.md#wealth).

**Not there yet.** Incomes that differ within a band, wages of single jobs, and other help than with the rent and for families.
