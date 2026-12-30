# Bargaining with the region

When the region offers a [grant](GOV03_GRANTS.md), the mayor can ask for another offer before accepting. The region changes each offer once.

| The mayor asks for | The money | What the city has to reach                   | Time      |
| ------------------ | --------- | -------------------------------------------- | --------- |
| Nothing            | 100%      | The first target                             | 1 year    |
| More money         | 130%      | Half as far again as from now to that target | 1 year    |
| More time          | 80%       | The first target                             | 1.5 years |

**The rules.** Players read both other offers before they ask, and the region always keeps to them. The new target is a whole percent, at least one point more than the first, and 99% at most. The amount is in whole thousands. The offer stands for as long as before.

**When the region says no.** It gives no more money to a city that failed with its last grant. Such a city can still ask for time.

**What players see.** The City panel, under Grants from the region, has both offers and a button for each.

**Who owns it.** `Grants` in `engine/prism/city/src/grants.rs`.

**Saves.** The optional field [`asked`](SAVE_FORMAT.md#bargaining) in an offer or an accepted grant.

**Elsewhere.** [Two-term mayoral charter](POL07_TERM_LIMITS.md).

**Not there yet.** Votes in a regional council, and bargaining about loans or climate agreements. The numbers are first guesses.
