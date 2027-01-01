# Mayors who change their mind

Voters want to know what the mayor stands for. Who brings in a rule and takes it back soon after loses votes.

**What counts.** At the end of each month, the city looks at these rules: the minimum wage, the limit on rents, rent assistance, sentences, filters for factories, the taxes on emissions and on profits, subsidies for firms, free school meals, vaccinations, inspections, auditors, public books and pensions of city staff. If one of them is again what it was less than a year ago, the mayor changed course.

**What it costs.** Each time costs 2 of 100 votes in an election, and never more than 10 in all. People forget it after a year.

**A new council.** If the mayor loses an election, the new council takes back the newest of these rules that the mayor brought in during the last year, and that there still is. A rule that only changed, such as a higher minimum wage, is not new. The council likes auditors and public books, and leaves them alone. This costs the mayor no more votes, but bringing the rule back as it was within a year does. In the six months before an election, the City panel says which rule is at stake.

**What does not count.**

- What is tried and taken back within the same month.
- A new course: from a tenth to a fifth to three tenths, for example.
- Taking back a rule after more than a year.
- Rates of the usual taxes, prices and budgets, which change all the time, and rules during [the flu](HLT03_FLU.md).

**What players see.** The City panel says under City hall what they turned around, what it costs in votes and when it is forgotten. A message comes at the end of the month, also if a council took a rule back, and a newspaper writes about it.

**Older cities.** The game does not know what they did before, so they start with a clear course.

**Who owns it.** `Reversals` in `engine/prism/city/src/reversals.rs` owns the rules of the last month as numbers and the changes of a year. Each rule itself stays with its own system. See [the save format](SAVE_FORMAT.md#reversals).

**Not there yet.** Councils that take back more than one rule, or bring in rules of their own.
