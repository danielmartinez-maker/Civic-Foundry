# Festivals in parks

The mayor can hold a festival in any park. Click a park with Inspect to plan one: choose a date and what a ticket costs. The city prepares one festival at a time.

| Park         | Room for | Costs the city |
| ------------ | -------: | -------------: |
| Pocket park  |      120 |           $740 |
| Playground   |      240 |           $980 |
| Sports court |      420 |         $1,340 |

**Dates.** People travel every 100 ticks, so festivals are at those times. The mayor chooses from the next three that leave at least 100 ticks to prepare. A month has 50.

**Who comes.** If it is free, 40% of the residents and 80% of the guests of hotels want to come. Each dollar that a ticket costs keeps away 4% of them, so $5 keeps away a fifth and $20 leaves a fifth. The choices are free, $5, $10 and $20. If more want to come than there is room for, all places send fewer by the same share. Nobody comes from a home or hotel that no street joins to the park.

**How they get there.** They walk, cycle, take transit or drive, whatever costs them the least time and money, and fill streets, buses and parking places like everyone else. Those who find no way that is worth it stay at home and buy no ticket. Whoever sets off pays, and the city gets the money at once. Reports about how residents travel leave these trips out.

**Hotels.** In the 50 ticks before a festival, more visitors want to come to the city. Every 20 places are worth as much as one open shop, so a full playground is worth 12.

**Each year.** A festival that is planned can be held again each year, on the same date and for the same price. The city pays for the next one 100 ticks before it. If it cannot pay then, or prepares another festival, there is none that year, but the next year it tries again. Players can end this at any time, and plan other festivals in between.

**Calling it off.** Until it is held, the mayor can call a festival off. Half of what it cost comes back. One that is held each year comes back the next year.

**What players see.** The Inspector shows the cost, the dates, and for each price how many people want to come today and what they would pay. After that it shows when the festival is, and at the end how many came. A message tells how it went. The cash statement counts the cost and the tickets as recurring operations. Those on their way to a festival have that as their purpose when the map follows them, and the Inspector of a hotel names a festival that is near.

**What can go wrong.** A plan that is refused costs nothing. If the park is bulldozed, the festival is off and the money is gone. If streets are cut off or crowded, fewer people come than expected.

**Who owns it.** `engine/prism/city/src/festivals.rs` owns what is planned and how the last festival went. `city/src/city/festivals.rs` works out who wants to come and pays or takes the money. `Travel` sends them on their way with everyone else and tells how many find one.

**Saves.** An optional field, without a new format. See [the save format](SAVE_FORMAT.md#festivals).

**Not there yet.** People buy tickets when they set off, not when they arrive, and nobody sees them in the park. There are no conventions or other venues, no seasons, no refunds for visitors, and a festival does not change what residents think of the mayor.
