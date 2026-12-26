# Elections

Every 24 city months, which is 1,200 ticks, adults vote for or against the mayor. A place with fewer than 100 adults does not vote.

**Who votes for you.** People vote by whether they approve of the city, as [public opinion](POL01_PUBLIC_OPINION.md) works it out on that day, and by what became of their [petitions](POL04_PETITIONS.md). Of each group of households, the share that approves votes for the mayor and the rest against.

**Who votes at all.** Not everybody does:

| Adults           | Usual turnout |
| ---------------- | ------------: |
| Young singles    |           30% |
| Other households |           45% |
| The elderly      |           60% |
| Without a home   |           20% |

Lower incomes vote 5 points less, higher ones 5 points more. Up to 25 points come on top the more a group agrees with itself, for or against. Adults without a home vote against the mayor, but those with a bed in [a shelter](SOC02_SHELTERS.md) do not vote, and none of these additions apply to them.

**A win** needs at least as many votes for the mayor as against. Nothing changes then.

**A defeat** does not end the game. The player stays mayor, but the council watches the money until the next election:

- No tax rate can be above what it was on election day. Players can lower rates and raise them again up to that.
- The city can issue no new bonds. It goes on paying those that it has, and can repay them early.

Voters can lift either of these in a [referendum](POL05_REFERENDUMS.md).

This ends on the next election day, whatever its result: another defeat sets a new limit. It also ends if the city has become too small to vote.

**What players see.** The City panel shows when the next election is, how it would end today, the last five results, and what the council allows. A message tells of a defeat. The Budget panel explains why it refuses a rate or a bond.

**Who owns it.** `engine/prism/city/src/elections.rs` owns the results. Votes are counted in whole people, without any chance: the same city always votes the same way.

**Saves.** One optional field, without a new format. See [the save format](SAVE_FORMAT.md). In a city from an older save, the first election is on the next multiple of 1,200 ticks.

**Not there yet.** There are no parties, coalitions or council votes. Somebody [stands against the mayor](POL02_OPPONENTS.md), and the council can become content before the next election. The mayor can pay for a [campaign](POL03_CAMPAIGNS.md).
