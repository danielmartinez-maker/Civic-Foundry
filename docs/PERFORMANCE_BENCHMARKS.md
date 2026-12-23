# How fast the game is

```bash
cd engine/prism && cargo run --release -p prism-game --example pace
```

This builds a town, a city and a metropolis, each on a new map, lets them grow and times ticks,
pictures, saving and loading. A number at the end times only that many of the three. Every tenth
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
| 33 × 33 cells | 1.50 / 11.99 | 7.34 / 18.35 | 12.50 / 26.83 | 0.82 / 2.59 | 7.02 | 14.56 |
| 81 × 81 cells | 9.89 / 24.21 | 105.39 / 161.59 | 157.33 / 259.10 | 0.88 / 2.32 | 31.23 | 76.73 |
| 161 × 161 cells | 63.91 / 150.65 | 1095.04 / 1370.67 | 1522.08 / 2234.79 | 1.57 / 4.86 | 116.52 | 372.92 |
