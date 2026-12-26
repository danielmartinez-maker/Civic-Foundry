# Social mobility

Households have low, middle or high incomes. Each month, a few rise to the next group or fall to the one below. They keep their home, their savings and their debts.

**What lets households rise.** At best, 6% of the households with low incomes rise in a year, and 3% of those with middle incomes. That needs all of these:

| Part                                                   | Counts for |
| ------------------------------------------------------ | ---------- |
| People who rise anyway                                 | 25%        |
| Good schools with a seat for every pupil               | 35%        |
| Workers who learned at [the college](EDU02_COLLEGE.md) | 20%        |
| Jobs and other places within reach                     | 20%        |

The share of the workforce with work multiplies all of it: where half have no work, half as many rise.

**What holds them back.** Debts. With debts of three months of income or more, only a fifth as many rise, and with smaller ones the effect is smaller. Nobody rises in [homes of the city](SOC05_PUBLIC_HOMES.md), as these are only for low incomes. Seniors live on pensions and stay in their group.

**What makes them fall.** At worst, 8% of those with middle or high incomes fall in a year. Missing work counts for 60% of that, debts for 25%, and 15% is bad luck that always happens. Savings for three months of income catch half of those who would fall.

**What it changes.** Everything that depends on incomes follows: what homes people can pay, their rent arrears, who is [poor](SOC01_POVERTY.md) and who is under [stress](SOC04_STRESS.md). In a sample town with a third of the workers without work, the middle shrinks slowly.

**What players see.** The Housing panel has a part called Social Mobility. It says how many households rose and fell this year and last year, what people find in the city, and the two things that would help the most. For these, nothing else changes in the calculation.

**Who owns it.** The rules are in `engine/prism/city/src/mobility.rs`. `Households` picks who moves, `Residents` counts them in their new group, and `Mobility` keeps the numbers of two years. No random numbers are needed, as groups have fractions of households. See [the save format](SAVE_FORMAT.md#mobility).

**Existing cities.** The rule is for all cities, so older ones develop a little differently from now on.

**Not there yet.** What children become depending on their parents, moves of single people, and people who leave the city because of stress.
