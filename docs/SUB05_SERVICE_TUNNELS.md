# Service tunnels

When a power station or water plant [breaks down](UTL05_BREAKDOWNS.md), its crew first has to dig for the pipes and cables below it. The city can dig tunnels for them, in which crews can walk. Players choose it in the City panel.

| What              | Number                                                                   |
| ----------------- | ------------------------------------------------------------------------ |
| Price             | $45 a month for each power station and water plant                       |
| What is dug       | 10% of the tunnels each month                                            |
| What they save    | Up to half of the time that the city's own crews need: 60 ticks, not 120 |
| If the city stops | 5% of them fall in each month                                            |

The crews that the city keeps ready for [storms](RSK01_STORMS.md) save time as well. Hired crews need about 20 ticks as before, and what floods or earthquakes broke takes as long as before.

**What players see.** The City panel says how much of the tunnels is ready, how long repairs take and what the tunnels cost.

**Who owns it.** `ServiceTunnels` in `engine/prism/city/src/city/service_tunnels.rs` has the choice and how much is dug. `City::check_utilities` asks it how long a repair takes.

**Saves.** The optional field [`serviceTunnels`](SAVE_FORMAT.md#service-tunnels). Older cities have none.

**Not there yet.** Tunnels with a place on the map, and ones below streets. The numbers are first guesses.
