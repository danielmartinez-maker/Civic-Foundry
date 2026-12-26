# Wind and solar parks

Power stations burn gas at first. In the Inspector, players can rebuild one for wind or sun.

| Runs on | Most power | Usual, in winter | Usual, in summer | Each month | To rebuild |
| ------- | ---------- | ---------------- | ---------------- | ---------- | ---------- |
| Gas     | 180        | 180              | 180              | $260       | $8,000     |
| Wind    | 240        | 156              | 84               | $110       | $14,000    |
| Sun     | 240        | 42               | 190              | $70        | $16,000    |

**The weather decides.** The wind changes every 120 ticks and is stronger in winter. The sun is strongest in summer, and clouds take some of it away on wet days. Wind and sun together are steadier than each alone. A city that relies on them needs more stations, or a gas station that helps out.

**Less carbon dioxide.** The city uses power from wind and sun first, and that power emits nothing. If the city buys [clean power](ENV06_CARBON_POLICIES.md), it only pays for the rest. In the climate agreement, fewer emissions bring money.

**What players see.** The form in the Inspector compares the sources before the player pays. A park says what it can give in the weather of today, and in winter and summer. The panel for the carbon footprint says how much of the power is from the city's wind and sun. Wind parks and solar parks have two looks each.

**Rules for rebuilding.** The city needs the money, and a broken station has to be repaired first. A rebuilt station is as good as new and keeps its place, its name and its feeder setting. Like any other, it wears down, needs maintenance and can break.

**Who owns it.** `Utilities` knows what each station runs on. `Skies` in `engine/prism/city/src/renewables.rs` says what a station gives. That follows from the map's seed and the tick, so nothing about the weather is saved. `power::rate` shares the power out, and `Carbon` counts what is not from wind and sun.

**Existing cities.** All their stations run on gas, and nothing changes until a player rebuilds one.

**Saves.** An optional field, without a new format. See [the save format](SAVE_FORMAT.md#energy-source).

**Not there yet.** Batteries, blades that turn, and wind that differs from place to place.
