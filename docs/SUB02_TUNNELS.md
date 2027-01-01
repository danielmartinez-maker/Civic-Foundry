# Tunnels and stations of the metro

**Stations** are stops below a street. Each costs money when it is built and has its own limit for how many people can board at once; see [Platform boarding](MOB07_PLATFORM_BOARDING.md). Their [lifts](MOB09_STATION_INTERIOR.md) decide who can use them.

**Tunnels** lead from one station to the next. No train runs on a line until all of them are dug. **Dig tunnels** in the Transit panel digs what a line lacks and the city pays at once. Lines that share two neighboring stations share the tunnel. Tunnels stay when a line or a station in the middle goes away, and trains pass where the station was.

**What digging costs.** A tunnel leads east or west first, and then north or south. Each cell costs $400, and more where the ground is hard:

| Ground                                  | More |
| --------------------------------------- | ---- |
| Rock less than 6 m below the surface    | 50%  |
| Water less than 1.5 m below the surface | 25%  |
| Below a lake, a river or the sea        | 150% |

Rock and water add up. Before players dig, the Transit panel says what the tunnels cost and how many cells go through rock, through wet ground or below water. A line around a lake can be cheaper than one below it. The Inspector has the depth of rock and water for each cell.

**What can go wrong.** A city without enough money digs nothing and pays nothing. A station where a line ends cannot be torn down while a line needs it.

**Who owns it.** `Transit` has the stations and the tunnels. `Ground` in `engine/prism/city/src/digging.rs` reads the ground and works out the price; it keeps nothing.

**Saves.** `transit.network.tunnels` has the pairs of stations, as before. What was dug stays and costs nothing again.

**Checks.** `cargo test -p prism-city --lib digging` checks the price by ground, direction and corner. `metro_without_track_carries_nobody`, `a_poor_city_digs_nothing` and `tunnels_in_saves_lead_between_stations` check lines, money and saves.

**Not there yet.** Tunnels at different depths, pipes and basements in the way, damage to buildings above, upkeep, and tunnels that take time to dig. The numbers are first guesses.
