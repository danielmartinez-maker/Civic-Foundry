# Prism flood trial

> The scripts and tests named here belonged to the TypeScript game, which is [retired](adr/0005-retire-typescript.md). They are in commit `0926cf72`.

Rust in `engine/prism/` calculates the same design storm as
`src/world/hydrology/FloodModel.ts`. TypeScript stays in charge: the game does
not load the Rust code. Design:
[the flood trial](superpowers/specs/2026-12-22-prism-rust-flood-trial-design.md).

## Result, 2026-12-22

**It matches exactly.** 606 storms and 3,387,732 output numbers were identical,
bit for bit, and both versions rejected the same 12 bad inputs. The cases cover
all six world presets, every soil, open water, overflowing channels, sealed land,
a 1 × 1 map and a 400 × 400 map. Deliberately changing the rounding, or the order
in which cells drain, makes the comparison fail.

**It is faster, but data conversion takes back most of the gain.** Median of 60
runs on the cloud development machine, Node 22.24.0:

| Map | TypeScript | Rust, from game objects | Rust, from ready arrays | Rust, calculation only |
| --- | ---: | ---: | ---: | ---: |
| Starter, 120 × 72 | 2.72 ms | 2.09 ms (1.3x) | 0.59 ms (4.6x) | 0.36 ms (7.6x) |
| Generated, 400 × 400 | 69.13 ms | 49.08 ms (1.4x) | 14.82 ms (4.7x) | 9.05 ms (7.6x) |
| Mosaic, 400 × 400 | 72.56 ms | 53.76 ms (1.3x) | 18.11 ms (4.0x) | 12.10 ms (6.0x) |

"From game objects" starts with today's `TerrainField` and `HydrologyModel` and
ends with a normal result. "From ready arrays" skips turning those objects into
plain arrays, but still copies data in and out.

**Against the bar.** The design asked for twice the speed on the 400 × 400 map
with copying included. Rust clears that from ready arrays and misses it from
today's game objects. Swapping only the flood calculation into the current game
is therefore not worth doing. Rust pays off once it also holds the terrain and
drainage data, so the world data should move before individual calculations.

This page records the trial. The code has since moved to `engine/prism/world`; see
[Prism in Rust](PRISM_RUST.md) for current status, commands and rules.
