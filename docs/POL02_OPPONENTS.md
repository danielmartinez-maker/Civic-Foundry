# Opponents in elections

In the last six months before an [election](POL02_ELECTIONS.md), somebody stands against the mayor.

**What they talk about.** At the end of a month, the opponent picks what costs the mayor the most votes if people think about it: something that many care about and that is worse than the rest of the city, such as homes or parks. Until the election, everybody weighs that topic one and a half times as much when they vote. That changes votes and not minds, like the mayor's own [campaign](POL03_CAMPAIGNS.md): the approval stays the same.

Nobody stands in a city with fewer than 100 adults, or where nothing is much worse than the rest.

**What the mayor can do.** Get better at it. Once 5 more in 100 are satisfied with the topic than when the opponent began, at the end of any month, nobody listens to the opponent any more. That stays so, even if it gets worse again. A campaign about something that the city does well also helps.

**After a defeat,** the opponent leads the council. It watches the money as after any defeat: no higher taxes and no new bonds until the next election. But if 10 more in 100 are satisfied with its topic than on election day, at the end of any month, the council is content and lifts both at once. So a mayor who lost can work for it, or ask voters in a [referendum](POL05_REFERENDUMS.md).

If satisfaction is so high that there is less room than that, half of what is missing is enough.

**What players see.** The City panel names the opponent, what they call for, how satisfied residents are with it, from which number on nobody listens, and what helps. It also says how the election would end if nobody stood against the mayor. After a defeat it says the same about the council. A message comes when somebody stands, and the newspapers write about it. The names are made up and follow from the map and the day of the election.

**Who owns it.** `Elections` in `engine/prism/city/src/elections.rs` owns who stands and who leads the council. The rules are in `engine/prism/city/src/opponents.rs`, and `opinion.rs` weighs the topic. There is no chance in who stands for what.

**Saves.** Two optional fields, without a new format. See [the save format](SAVE_FORMAT.md#opponents). In an older city, the first opponent stands at the end of the next month within six months of an election, and a council from before stays until the next election.

**Not there yet.** Parties, coalitions, several opponents, votes in the council, and opponents who spend money.
