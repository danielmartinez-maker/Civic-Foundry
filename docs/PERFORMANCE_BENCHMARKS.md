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

On 2026-12-28, on another machine of the same kind, before and after the first part of PRF-07. Milliseconds as above, and the median of the usual tick, which is neither a round nor a month. Before was measured once, and after twice:

| 81 × 81 cells, 10,000 people | Tick | Round | Month | 500 ticks |
| --- | --- | --- | --- | --- |
| Before | 6.08 / 238.40 | 56.50 / 65.47 | 658.51 / 746.62 | 14.85 s |
| After | 3.69 / 224.09 | 52.13 / 57.06 | 597.95 / 702.57 | 12.79 s |
| After, again | 3.40 / 217.97 | 50.01 / 58.75 | 621.78 / 699.32 | 12.51 s |

Each tick had looked up where every parked car stands, only to let a few leave, and had put the names of all open calls in order. `pace` now also lists how long each system takes. Of the 500 ticks after, drivers who look for a better way take about 32%, needs for services 14% and journeys 12%.

Two things were tried and left out:

- **Leaving out streets that are too far from the end on empty roads.** It did not help, because in full streets the limit of a search is far above that.
- **Fifteen small looks for better ways instead of three large ones.** The largest of these ticks fell from about 220 to 90 ms, but 500 ticks took 18.3 instead of about 13 s, as each look first has to foresee where all cars go. Ticks run on a thread of their own, so the time of all ticks matters more here.

Later that day, homes stopped sending out all travelers in the same tick. A tenth of them leave every ten ticks, together with the drivers who look for a better way, so that where all cars go is foreseen once for both. Two runs each, one after the other:

| 81 × 81 cells, 10,000 people | Tick | Round | Month | 500 ticks |
| --- | --- | --- | --- | --- |
| Before | 2.82 / 193.71 | 39.50 / 43.39 | 526.92 / 624.89 | 10.76 s |
| Before, again | 2.76 / 194.67 | 38.74 / 43.66 | 534.99 / 613.96 | 10.76 s |
| After | 3.07 / 143.85 | 38.91 / 44.36 | 338.97 / 376.77 | 12.23 s |
| After, again | 2.88 / 143.90 | 39.21 / 43.70 | 341.04 / 373.85 | 12.14 s |

The long ticks are shorter, but all together take 13% longer, as where cars go is foreseen 11 times in 100 ticks and not 6 times. What is left of a month is mostly the economy, with about 105 ms every other month, and a dozen systems with 15 to 30 ms each.

The metropolis has no row: with 40,000 people it takes too long to measure in passing. Older results
were for cities without people, so they cannot be compared.
