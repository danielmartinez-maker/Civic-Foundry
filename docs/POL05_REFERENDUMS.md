# Referendums

After a lost [election](POL02_ELECTIONS.md), the council allows no higher taxes and no new bonds until the next one. The mayor can then ask the voters.

**The questions.** The mayor asks for one of these at a time:

- **Taxes up to 2, 5 or 10 points higher.** A yes raises the limit of each of the three tax rates by that much, but never above 25%. The rates themselves stay as they are until the player changes them.
- **New bonds.** A yes lets the city borrow again, on the usual terms.

A yes lasts until the next election. After a yes or a no, the mayor cannot ask about the same thing again before then, whatever the number of points.

**The day.** The vote is at the first end of a month that is at least three months, or 150 ticks, after the call. It must be before the next election.

**The price.** $25 for each adult in the city, rounded up to whole hundreds, at once. Nobody gets the money back.

**Who votes yes.** Who votes at all is as in elections. Of each group of households, the share that says yes comes from

- **trust**: the share that approves of the city, as [public opinion](POL01_PUBLIC_OPINION.md) works it out, with what became of their [petitions](POL04_PETITIONS.md),
- **need**: more say yes if they miss services that money could improve. These are safety, healthcare, schools, waste collection, power and water, getting around, and parks. Each part of what they care about that is such a service and that they do without adds three quarters of itself,
- **burden**: 3% fewer of all say yes for each point of higher taxes, and 10% fewer for bonds.

So of two people who are as unhappy, the one who misses a park says yes sooner than the one whose rent is too high. Even so, serving people well wins more votes than serving them badly. Adults without a home say no, but those with a bed in [a shelter](SOC02_SHELTERS.md) do not vote.

**A campaign for a yes.** Until the vote, the mayor can speak for a yes, once, for $15 for each adult, rounded up to whole hundreds. Then 6 more in 100 of those who vote say yes. But if residents say no anyway, 3 in 100 voters turn against the mayor until the next election. What people think of the city does not change.

The question needs more yes than no. A tie is a no. If fewer than 100 adults live in the city on the day, nobody votes and nothing changes.

**What players see.** The City panel shows what each question costs, when the vote would be and how it would end today, or why there can be none. After the vote it shows the result. The news tells of it for a month. What the council allows, in the City panel, takes the answers into account.

**Who owns it.** `Elections` owns `Referendums`, in `engine/prism/city/src/referendums.rs`. `Treasury` pays. There is no chance in it: the same city always votes the same way.

**Saves.** One optional field, without a new format. See [the save format](SAVE_FORMAT.md#referendums). A city whose mayor never asks develops as before.

**Not there yet.** There are no votes that residents start, no votes about single buildings or streets, and nobody speaks for a no.
