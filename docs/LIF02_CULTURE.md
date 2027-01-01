# Culture and traditions

Clubs, choirs and theater groups bring the people of a district together. The city can give them money, and over the years traditions grow.

| Money    | Each month, per resident | Traditions after many years |
| -------- | ------------------------ | --------------------------- |
| None     | $0                       | none                        |
| Some     | $0.50                    | 55%                         |
| Generous | $1.20                    | 100%                        |

**How they grow.** Each month, the traditions of every district where people live come 4% closer to what the money can bring. That is about two fifths of the way in a year. Without money they fade as slowly, and also where nobody lives any more.

**A month of culture.** Once a year, the city can hold a month with concerts, plays and open studios, in spring, summer or autumn. It begins 50 ticks after the season. It costs $2 for each resident, also without other money for culture. At its end, the traditions of each district where people live are 3% stronger. While it goes on, it is worth as much to visitors as 10 shops, and as 25 in a city with the strongest traditions. In spring and autumn it fills rooms that would stay empty. In summer more people come anyway, if there are rooms. Once it has begun, it cannot be called off.

**What they change.** Where traditions are strongest, they take away 10% of what [weighs on people](SOC04_STRESS.md), on top of parks, libraries and [counselors](HLT05_COUNSELORS.md). And more visitors want to come: the strongest traditions in all districts are worth as much to them as 12 shops.

**What players see.** The City panel has the choice, what it costs, how much less weighs on people, and how strong traditions are in each district.

**Who owns it.** `Culture` in `engine/prism/city/src/culture.rs` owns the funding and the traditions of districts. Stress and visitors read them.

**Saves.** The optional field [`culture`](SAVE_FORMAT.md#culture).

**Not there yet.** Buildings for culture, and traditions of single groups. The prices and effects are first guesses.
