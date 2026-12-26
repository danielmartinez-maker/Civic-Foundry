# PRF-03: less repeated work

The page and the ticks do some work once that they did again and again. Rules, saves and futures are as before.

## What was slow

- Every ten ticks the page wrote the panels for the economy, housing and transit, even while they were closed. In a city with 10,000 people that held up a frame for more than 150 ms.
- When people look for homes, each look at a building added up again who lives there.
- A vehicle that left a junction was looked for in all queues of the city.
- The homes with flu were put in order with a tree, in every tick.
- Names with numbers were compared with 128-bit numbers, also when 64 bits are enough.

## What it does now

- `App::show_panel` in `engine/prism/web/src/app.rs` writes only the open panel. `open_panel` calls it too, so a panel is up to date once it opens.
- `Residents` remembers how full the homes of a building are for one round of moves, and forgets it when someone moves in or out. In builds for tests, each remembered sum is compared with a new one.
- `Junctions` knows the turn of each vehicle, and only looks there.
- The homes with flu are in a list with a place for each cell.

## Measurements

Medians of three runs on a shared four-core cloud machine, by turns with the version before and after, for a city with 10,000 people. The page ran for ten seconds in Chromium at 1600 × 1000. Draw calls did nothing, so that the emulated graphics card did not count. This is not the frame rate of a real card.

|                                            | Before   | After    |
| ------------------------------------------ | -------- | -------- |
| Frames a second                            | 33.9     | 42.5     |
| Frames a second, speed 4                   | 37.8     | 45.2     |
| Work for the slowest 1% of frames          | 165.6 ms | 48.5 ms  |
| Work for the slowest 1% of frames, speed 4 | 165.0 ms | 52.1 ms  |
| 120 ticks, native                          | 5,555 ms | 4,891 ms |

With 2,000 people, 2,000 native ticks took 4,363 ms instead of 4,918, in one run each.

## What did not help

Every 20 ticks some drivers look for a better way, which takes about 250 ms in the large city, and the months in which people choose how to travel take 0.7 to 0.9 seconds. Most of both is the search for ways in `planner.rs`. Neither tables that are used again for each search, nor leaving out streets that are too far from the end even without traffic, made it clearly faster. Several threads could.

On the page, `Show::update` takes the most time now. After each tick it compares the whole city and makes all vehicles again.

## Verification

- `check_closed_panels` in `tests/smoke/rust_play_smoke.py`: nothing is written to closed panels in 100 ticks, and once they open they say the same as panels that were open all the time. It fails on the version before.
- Tests in `junctions.rs` and `economy/names.rs` cover vehicles that leave while they wait and once they may go, and names of all lengths.
- The saves of both versions are equal byte for byte after 2,000 ticks with 2,000 people and 120 ticks with 10,000 people.
