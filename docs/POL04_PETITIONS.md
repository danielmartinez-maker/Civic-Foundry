# Petitions

Residents of a [service district](POL01_PUBLIC_OPINION.md) who miss something can ask the mayor for it. The City panel shows what they want, how many signed and what each answer would do to the votes in the next [election](POL02_ELECTIONS.md).

**When they ask.** Every 200 ticks, which is four months, if no other petition is open. Residents ask for something that satisfies them less than 40% and that the city can change: safety, healthcare, schools, waste collection, power and water, getting around, parks, or taxes and charges. Jobs and what homes cost are up to others. The petition comes from the district with the greatest trouble, which is the number of adults, times how much they care, times how much is missing. Half of the dissatisfied sign. Fewer than five signatures do not make a petition. Nobody asks for the same twice before an election.

**What they want.** To be satisfied with it at a certain share: 20 points more than now, rounded up to steps of 5%, and at least 50%.

**What the mayor can do.** The mayor has 100 ticks to promise it or to decline. After a promise, there are 400 ticks until the end of that month to do it. A promise is kept as soon as those residents are satisfied enough at the end of a month. It does not matter how that happened.

**What it changes.** How a petition ended changes how many in that district vote for the mayor, until the next election is over:

| How it ended          | Votes in the district |
| --------------------- | --------------------: |
| The promise is kept   |         6 points more |
| The mayor declined    |         1 point fewer |
| Nobody answered       |        3 points fewer |
| The promise is broken |        8 points fewer |

All petitions of a term together change at most 15 points. They change votes and not minds: the approval of the city, its map layer and the main concern stay the same.

**What players see.** The City panel says what is asked, how satisfied those residents are now and what helps, and lists the votes in the whole city after each way in which it can end. The News names a petition until it is answered, and a message says how it ended. Players can mute this kind of news.

**What can go wrong.** If nobody lives in the district any more, its petition ends without consequences. In a city with fewer than 100 adults nobody votes, so petitions change nothing there.

**Who owns it.** `Petitions` in `engine/prism/city/src/petitions.rs` owns the open petition and what residents remember. `city/src/city/opinion.rs` tells how satisfied they are and counts their votes. There is no chance in it.

**Saves.** One optional field, without a new format. See [the save format](SAVE_FORMAT.md#petitions). In a city from an older save, the first petition can come at the next multiple of 200 ticks.

**Not there yet.** There is no lobbying. A broken promise can bring people onto the streets, see [Protests](POL05_PROTESTS.md). Firms do not ask for anything, there is only one petition at a time, and residents without a home do not sign.
