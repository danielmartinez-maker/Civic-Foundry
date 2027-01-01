# Wind and solar parks

Power stations burn gas at first. In the Inspector, players can rebuild one for wind or sun.

| Runs on | Most power | Usual, in winter | Usual, in summer | Each month | To rebuild |
| ------- | ---------- | ---------------- | ---------------- | ---------- | ---------- |
| Gas     | 180        | 180              | 180              | $260       | $8,000     |
| Wind    | 240        | 156              | 84               | $110       | $14,000    |
| Sun     | 240        | 42               | 190              | $70        | $16,000    |

**The weather decides.** The wind changes every 120 ticks and is stronger in winter. The sun is strongest in summer, and clouds take some of it away on wet days. Wind and sun together are steadier than each alone. A city that relies on them needs more stations, or a gas station that helps out.

**Less carbon dioxide.** The city uses power from wind and sun first, and that power emits nothing. If the city buys [clean power](ENV06_CARBON_POLICIES.md), it only pays for the rest. In the climate agreement, fewer emissions bring money.

**Batteries.** In the Inspector, players can add a battery to a wind park or solar park for $9,000 and $40 each month. It stores up to 1,500 units of the power from wind and sun that nobody needs, from any park on the same roads. When wind and sun are not enough, it gives up to 120 units at a time, before gas stations have to help. 15% is lost on the way. That fills about one calm period of 120 ticks. A battery only helps a city that sometimes has more wind and sun than it needs. It stays if the park is rebuilt from wind to sun or back, and is gone if the park is rebuilt for gas. While the park is broken or in maintenance, the battery rests.

In the test with six parks in the sample town and no gas, power was short in 17 of 240 rounds with batteries and in 70 without.

**Power for the region.** In **City → Carbon footprint**, players can sell power from wind and sun that nobody needs and no battery stores. The region pays $0.50 for each unit in a round of 10 ticks, so $2.50 a month for a unit that is always left. The money comes with the monthly settlement. Gas stations never run for the region. Batteries fill first, as power in calm weather is worth more to the city than what the region pays.

**What players see.** The form in the Inspector compares the sources before the player pays. A park says what it can give in the weather of today, and in winter and summer. The panel for the carbon footprint says how much of the power is from the city's wind and sun, how full the batteries are, and how much power is lost because nobody needs or stores it. Wind parks and solar parks have two looks each.

**Rules for rebuilding.** The city needs the money, and a broken station has to be repaired first. A rebuilt station is as good as new and keeps its place, its name and its feeder setting. Like any other, it wears down, needs maintenance and can break.

**Who owns it.** `Utilities` knows what each station runs on. `Skies` in `engine/prism/city/src/renewables.rs` says what a station gives. `Utilities` also knows what each battery has stored, and `city/src/batteries.rs` has the limits. That follows from the map's seed and the tick, so nothing about the weather is saved. `power::rate` shares the power out, and `Carbon` counts what is not from wind and sun.

**Existing cities.** All their stations run on gas, and nothing changes until a player rebuilds one.

**Saves.** Two optional fields, without a new format. See [the save format](SAVE_FORMAT.md#energy-source).

**Not there yet.** Batteries at homes or without a park, models for batteries, blades that turn, and wind that differs from place to place.
