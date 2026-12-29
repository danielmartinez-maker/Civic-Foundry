# How long ticks may take

`engine/prism/game/tests/pace.rs` fails when ticks of a city become much slower. It runs with all other Rust tests, so in `npm run verify` and in CI.

It builds the smallest city of [the benchmarks](PERFORMANCE_BENCHMARKS.md), with 2,000 people, and plays the same two months five times. Of each tick it keeps the fastest time, as anything else that the machine does can only make a tick slower. Then it checks two things:

| What | Limit | On 2026-12-28 | What it notices |
| --- | --- | --- | --- |
| The longest tick, compared with the average one | 16 | 12.9 | Too much work in the same tick, for which players wait |
| All ticks, compared with arithmetic that never changes | 70 | 45 | Ticks that are slower altogether |

Both are ratios of times from the same run, so they hardly depend on the machine. Three runs in a row differed by about 1%. Both limits were tried: with all work of a month in one tick, the longest was 18.6, and with needless forecasts of traffic, all ticks took 125.

## When it fails

1. Run `cargo run --release -p prism-game --example pace 2` in `engine/prism/`, before and after your change. It lists how long each system takes.
2. Look for work that is done again although nothing changed, or for things that are looked up one by one.
3. If the work is needed, let it happen in a tick with less to do. `City::SYSTEMS` in `city/src/city/tick.rs` says what happens when. Much is only measured in rounds and when a city is loaded, so what reads that has to be in the tick of a round.
4. Raise a limit only if the game is worth the time, and write down why in [the benchmarks](PERFORMANCE_BENCHMARKS.md).

## What it does not notice

- Work that only grows in larger cities. Time those with `pace`.
- How long pictures, saving and loading take.
- How much memory the game needs. `tests/smoke/rust_ticks_smoke.py` watches the memory of the page while cities are opened one after the other.
