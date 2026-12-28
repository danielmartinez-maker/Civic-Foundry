# How fast the game is

```bash
cd engine/prism && cargo run --release -p prism-game --example pace
```

This builds a town, a city and a metropolis, each on a new map, puts a building on every lot, lets
2,000, 10,000 and 40,000 people move in, runs them for a while and times ticks, pictures, saving
and loading. A number at the end times only that many of the three. Every tenth
tick is a round, and every fiftieth a month. They do more work than other ticks, and the player
waits for them.

Compare only runs on the same machine with nothing else running. The first line of each city says
how it ended. If a change was only meant to make the game faster, that line must stay the same, as
must the futures in `engine/prism/game/tests/futures.txt`.

## Results

Milliseconds, median and largest, as a native program on a shared four-core cloud machine on
2026-12-23. In a browser, the simulation takes longer.

| City | Tick | Round | Month | Picture | Saving | Loading |
| --- | --- | --- | --- | --- | --- | --- |
| 33 × 33 cells, 2,000 people | 0.88 / 9.20 | 5.12 / 5.72 | 39.44 / 46.64 | 2.57 / 3.98 | 19.65 | 35.49 |
| 81 × 81 cells, 10,000 people | 11.14 / 364.80 | 71.42 / 77.72 | 712.73 / 957.12 | 3.08 / 27.49 | 228.03 | 346.88 |

Before the work of that day, the same cities took 3.33, 29.83 and 89.32 ms, and 33.87, 2,148.43 and
3,622.09 ms for the median tick, round and month. A single tick in which developers bought land took
up to a minute in the larger one. The largest tick there is now one in which some of the drivers look
for a better way.

On 2026-12-28, on another machine of the same kind, before and after the first part of PRF-07. Milliseconds as above, and the median of the usual tick, which is neither a round nor a month:

| 81 × 81 cells, 10,000 people | Tick | Round | Month | 500 ticks |
| --- | --- | --- | --- | --- |
| Before | 6.08 / 238.40 | 56.50 / 65.47 | 658.51 / 746.62 | 14.85 s |
| After | 4.82 / 220.69 | 55.92 / 63.49 | 619.03 / 740.84 | 14.16 s |

Each tick had looked up where every parked car stands, only to let a few leave. `pace` now also lists how long each system takes. Of those 500 ticks, drivers who look for a better way take 30%, needs for services 13% and journeys 11%. Most of the first and the last is the search for ways. Leaving out streets that are too far from the end on empty roads was tried and did not help, because in full streets the limit of a search is far above that.

The metropolis has no row: with 40,000 people it takes too long to measure in passing. Older results
were for cities without people, so they cannot be compared.
