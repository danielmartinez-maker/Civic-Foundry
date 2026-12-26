# GFX-02: vehicles on the flat map after a tick

Claim 20750, accepted in #974, as a follow-up to [atlas batches](GFX02_ATLAS_BATCHING.md) (#828). Presentation only: rules, saves, futures, art and shaders are unchanged, and so is the picture.

## What took long

#828 made a frame cheaper to submit on graphics cards that pass its check. The slowest frames were others: those right after a tick. `Show::update` took 15 to 20 ms there in a city with 10,000 residents and about 6,400 vehicles, and 1 to 2 ms between ticks. Most of it went to working out, for each vehicle and with every tick, what never changes about it: its name, how the name sorts, its body, its paint and its lane.

## What changed

- `game/src/scene/garage.rs` keeps that for as long as a vehicle is on the streets. A tick only says where each one is. It is worked out again if the fleet that it belongs to changes, as when a bus gets another line. A vehicle that is gone is forgotten, and its place goes to a new one a tick later at the earliest.
- The garage also ranks vehicles by name, and puts new ones into that order. Vehicles at the same depth are then sorted by a number.
- Cars on the streets lend their names (`OnStreet`) instead of copying them.
- Between ticks, vehicles that cannot be near the screen are skipped before the point on their curve is computed.
- When vehicles get to junctions is kept by cell in a list, not in a hash map.

`Stand::vehicles` still gives the same list to everyone else, and is what tests compare the garage with.

## Measurements

The page of production builds of `main` at `a1acc6a` and of this change, one after the other in the same Chromium with software graphics, at 1600×1000, with ticks on their thread. The cities are those of `cargo run --release --example pace 2`. This is the time of the whole callback of `requestAnimationFrame`, in which a tick had landed, over 15 seconds. Medians of each run, in milliseconds:

| City                                | Before     | After      | Saved        |
| ----------------------------------- | ---------- | ---------- | ------------ |
| 10,000 residents, usual zoom        | 47.4, 47.3 | 29.9, 32.4 | 14.9 to 17.5 |
| 10,000 residents, as far as it goes | 47.0, 48.1 | 32.8, 33.4 | 14.2 to 14.7 |
| 2,000 residents, usual zoom         | 6.5, 7.1   | 5.0, 4.9   | 1.5 to 2.2   |

The first cloud measurement of #828 had a saving of 0.9 ms of submission at 1600×1000, with batching forced. These frames save about 16 times as much with 10,000 residents, on any graphics card, but only after ticks. That compares the milliseconds that were saved: **frames are not 16 times faster**. Frames between ticks took 1.5 ms before and after with 2,000 residents.

What is left of these frames is mostly not the map: taking over the city from the thread, and the panels every ten ticks (about 140 ms at the 90th percentile with 10,000 residents, before and after). Nothing was measured on a real graphics card.

## Verification

- 384 frames of both cities, in this game's art and that of the reference, at two zooms, with turns of the map, skipped ticks and reduced motion: the list of what is drawn and all vertices are identical before and after.
- Tests in `garage.rs` compare known vehicles with new ones over 40 ticks of each saved town, in all four turns, and check places and buses that change their line. Tests in `show/lively.rs` check that a tick does not repeat the work, and that no vehicle on the screen is left out. They fail if looks are worked out with each tick, or if the margin around the screen is taken away.
