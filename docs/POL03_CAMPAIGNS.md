# Election campaigns

In the last six months before an [election](POL02_ELECTIONS.md), which is 300 ticks, the mayor can pay for one campaign. It is about one of the ten things that residents judge the city by, such as parks or taxes, and lasts until the election.

**What it does.** Everybody then cares twice as much about that topic when they vote. Where the city does better at it than otherwise, more people vote for the mayor. Where it does worse, more vote against. So a campaign helps only with what the city does well. It cannot make up for much: it changes how people weigh what they know, and not what they know.

It changes votes, not minds. The approval of the city, the map layer for it and the main concern stay the same. Adults without a home vote as before.

**What it costs.** $40 for each adult in the city, rounded up to whole hundreds, at once. The price goes by the day on which it starts. Nobody gets the money back.

**There is no campaign** if

- the election is more than six months away,
- there is one already for this election,
- fewer than 100 adults live in the city, because then nobody votes,
- nobody can judge the city by the topic yet, or
- the city does not have the money.

Then nothing changes, and the City panel says why. The council that watches the money after a defeat allows campaigns.

**What players see.** The City panel has a list of topics. For the chosen one, it shows the price, and how the election would end today with the campaign and without it.

**Who owns it.** `Elections` in `engine/prism/city/src/elections.rs` owns the campaign, next to the results. `Treasury` pays for it. `engine/prism/city/src/opinion.rs` weighs the topic. There is no chance in it.

**Saves.** One optional field, without a new format. See [the save format](SAVE_FORMAT.md). A city without a campaign develops as before.

**Not there yet.** [Opponents](POL02_OPPONENTS.md) talk about one topic, but pay for no campaign. There are no parties or council votes, and no campaigns in single districts.
