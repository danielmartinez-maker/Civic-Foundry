# The name of a district

People talk about where they live. A district with good schools, doctors, parks and safe, clean streets gets a good name. It takes years to earn and years to lose.

**What it follows.** Each month, the city compares how satisfied residents of a district are with safety, health, schools, parks and waste with the average of the whole city. If they are 25 points more satisfied, the district deserves the best name; with 25 points less, the worst. The name goes 5% of the way there each month. The cost of homes and the incomes of residents do not count, so nobody gives a district a bad name for being poor.

**What it does.** Land and homes in a district with a good name are worth more, and people who look for a home prefer it. Owners earn more, and developers build there. But rents rise too, and households with low incomes may have to leave. Where the name is bad, homes stay cheap even after the city has built a school or a park, until people hear of it.

**What players see.**

- The City panel lists all districts where people live, and whether their names rise or fall.
- The Inspector says what name the district of a home has.
- The map layer **Housing → Names of districts** shows them all.

**Small cities.** Without a second district where people live, there is nothing to compare. A district where nobody lives is slowly forgotten.

**Who owns it.** `Reputations` in `engine/prism/city/src/reputation.rs` owns the names. What residents think stays with public opinion, and prices with the market for land and homes. See [the save format](SAVE_FORMAT.md#reputations).

**Not there yet.** Districts with rules for architecture, player-given names for streets or single places, and campaigns that improve a name. The numbers are first guesses.

## Street names

The [street directory](UX04_SEARCH.md#street-directory) now gives built road stretches and corners stable grid names. Naming individual buildings, player-written renames, district architecture rules and reputation campaigns remain outside this slice.
