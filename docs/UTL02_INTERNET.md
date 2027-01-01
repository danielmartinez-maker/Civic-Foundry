# Fast internet

The city can build a network for fast internet. Players choose that in the City panel.

**Growth.** Each month, 4% of the residents get it, until 95% have it after two years. Connecting one costs $45. The network then costs $0.40 a month for each resident who has it. If the city stops, nobody loses it, but the network still costs as much.

**Work at home.** People who work in an [office](ECO08_OFFICES.md) and have it stay at home on 2 of 5 days. Not all do so on the same days. So fewer cars and passengers are on their way to big offices. Work in shops, factories and for the city needs people who are there.

**Offices.** They earn up to 10% more, by the share of residents who have it. So a city without offices gets little from it.

**What players see.** The City panel says how many have it, what offices earn more, and what the network and its growth cost. Before the first choice, it says what to expect.

**Who owns it.** `Internet` in `engine/prism/city/src/city/internet.rs` has the share and the choice. `City::leaving_homes` asks it who stays at home, and firms get what they earn more with what they know of the city.

**Saves.** The optional field [`internet`](SAVE_FORMAT.md#internet). Older cities have none.

**Not there yet.** Masts and cables with a place, districts without it, networks that are too busy, and networks that fail. Pipes and wires are not drawn either. People who stay at home do not change where they shop. The numbers are first guesses.
