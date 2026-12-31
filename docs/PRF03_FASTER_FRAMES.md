# PRF-03: faster frames of the flat map

The map worked out many things again for each frame that it knew already. Now it keeps them. The pictures, rules, saves and futures are as before.

## What was slow

- The triangles of the ground, of worn streets and of street lamps were made again for each frame, although they only change with the land and the roads.
- Each circle needed the sine and cosine of each of its corners. At night, there are thousands of circles.
- The clothes of everyone on a journey were chosen, also of those far off the screen.
- At night, the place of each vehicle on the screen was worked out twice, and its direction six times.
- When a crash happened or was cleared away, all buildings, trees and signs of the map were built again. In a city with 10,000 people that is every few ticks.
- After each tick, the name of each vehicle was searched for in a table.

## What it does now

- `Kept` in `engine/prism/game/src/scene/mesh.rs` is a drawing with its triangles. The ground, the worn streets and the lamps (`Post`) are kept until the land or the roads change.
- `ring` remembers the corners of circles by how many there are.
- `Show::passersby` finds out who is on the screen first.
- `Show::cars_on` finds the vehicles near the screen once for all that needs them.
- `Show::change_markers` only takes away and adds the signs that a crash changes. If a roundabout with a tree is among them, all is built again as before, because the tree has a shadow.
- `Garage::park` expects vehicles in the order of the last tick, and only searches for a name where that is wrong.
- `App` uses the room for the triangles of the last frame again.

## Measurements

Medians of three runs on a shared four-core cloud machine, by turns with the version before and after, for a city with 10,000 people. The page ran for eight seconds in Chromium at 1600 × 1000. Draw calls did nothing, so that the emulated graphics card did not count. This is not the frame rate of a real card, and 60 frames a second is the most that this browser shows.

|                                  | Before  | After   |
| -------------------------------- | ------- | ------- |
| Work for a frame, day            | 8.0 ms  | 5.7 ms  |
| Work for a frame, night          | 9.8 ms  | 6.0 ms  |
| Work for a frame, night, speed 4 | 10.2 ms | 6.9 ms  |
| Slowest 1% of frames, day        | 29.5 ms | 18.6 ms |
| Slowest 1% of frames, night      | 32.1 ms | 20.4 ms |
| Slowest 1%, night, speed 4       | 33.4 ms | 22.0 ms |
| Frames a second, day             | 58.6    | 60.1    |
| Frames a second, night           | 55.1    | 59.8    |
| Frames a second, night, speed 4  | 55.2    | 59.9    |

## What did not get faster

After each tick, the city lists all vehicles and the map moves each of them, which now takes most of a frame after a tick. The time in which the graphics card draws was not looked at.

## Verification

- For 1,182 frames of five saved cities by day and night, at five zooms, with turns of the map and with less movement, all corners of all triangles are the same as before, bit for bit.
- `futures.txt`, which has what is drawn on many maps, is unchanged.
- `a_crash_changes_only_the_signs_and_looks_as_if_all_was_built_anew` compares the map after each crash with a new one, and `names_are_only_searched_for_who_comes_out_of_order` counts searches. Both failed before the change.
