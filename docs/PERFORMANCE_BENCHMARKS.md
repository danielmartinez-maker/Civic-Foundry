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

TABLE
