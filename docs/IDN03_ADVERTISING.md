# Advertising for the city

The city can pay each month so that people outside hear of it. More of them then want to visit, or to live there.

| Where                | Each month | Who has heard of it after a long time |
| -------------------- | ---------: | ------------------------------------: |
| In the region        |     $1,000 |                                   50% |
| In the whole country |     $2,800 |                                  100% |

**To whom.** Players choose whom it is for: visitors, as at first, or people who look for a home. Only these then come in larger numbers. Those who were not addressed before have heard nothing of the city, so a change starts again from 0%.

**It takes time.** Each month, 8% of the way to that is done, so about 63% of it after a year. Without advertising, people forget as fast.

**What it shows.** Advertising tells what the city is [known for](IDN04_SPECIALTIES.md). If all have heard of a city that is famous for a trade, 30% more visitors want to come. For a city that is known for nothing, it is 6%, and what lies between is in proportion. Only the best-known trade counts.

**New residents.** The same gains count for people who want to move in: up to 30% more in a month for a famous city, and 6% for one that is known for nothing. That only helps if the city has free homes and people like to live there. Nobody comes without a home.

**What follows.** More visitors fill [hotels](TOU01_HOTELS.md), buy in shops and pay room tax. Hotels that are full already get no more.

**What players see.** The Budget panel, below the room tax, has the choice, what is advertised, how many have heard of the city, how many more want to come, and what it costs.

**Who owns it.** `Advertising` in `engine/prism/city/src/advertising.rs`. `Specialties` stays the owner of what the city is known for.

**Saves.** The optional field [`advertising`](SAVE_FORMAT.md#advertising).

**Not there yet.** The cultural identity of residents, single campaigns, and advertising for firms. The prices and effects are first guesses.
