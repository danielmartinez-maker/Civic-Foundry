# PRF-03: the page reads the city only when it changed

A presentation-only change to the page in Rust. The simulation, saves, art and the map are as before.

## What was slow

With every frame, up to 60 times a second and more on faster screens, the page worked out all trouble in the city twice (`tell_of_trouble` and `show_news`), and also the numbers in the bar, the traffic and toll texts, goals and the offers to undo. For that it counted the ill in every home and sorted all open calls by name, twice each. A city only changes with a tick, ten times a second at normal speed, or with an edit, so nearly all of this gave what was there already. It also happened while the game was paused.

## What it does now

`App::read_city` in `engine/prism/web/src/app.rs` does this work once for each pair of tick and edit. The map and autosave go by the same pair. Whoever changes the city from the page must call `App::edited`, as before, or the page does not show it until the next tick. `alerts` runs once, and the news and the messages share what it found. Messages still wait with each frame until the last one is gone, and the budget panel still follows its own fields.

`window.__civicApp.state()` tells how often the page read the city, as `readings`.

## Measurements

Milliseconds of the main thread for each frame, mean, in Chromium on a shared four-core cloud machine at 1600 × 1000, for cities that were built as those of `cargo run --release -p prism-game --example pace` at tick 300. Draw calls were replaced by nothing, so that the emulated graphics card did not count. This is not the frame rate of a real card.

| City                  | Paused | Moving the map | Running |
| --------------------- | ------ | -------------- | ------- |
| 2,000 people, before  | 2.64   | 5.89           | 9.96    |
| 2,000 people, after   | 0.22   | 5.88           | 10.15   |
| 10,000 people, before | 11.08  | 23.50          | 71.73   |
| 10,000 people, after  | 0.38   | 12.27          | 64.12   |

Frames a second in the larger city went from 34.6 to 47.8 while the map moved and from 12.7 to 14.2 while it ran, and stayed at the 60 of the screen while it was paused.

The means for moving the map understate the gain, as more of the frames drew the map: 285 instead of 193 in six seconds in the smaller city, and 221 instead of 169 in the larger one.

## What is left

While a large city runs, more than half of the time goes to `City::step`, which holds up the page. No single part of it stands out. Frames there only get much faster if ticks run in a worker, which they do since [PRF-03: ticks on a background thread](PRF03_BACKGROUND_TICKS.md).

## Verification

`check_readings` in `tests/smoke/rust_play_smoke.py`: no readings in 30 frames of a paused city, and exactly one after an edit, after a tick and after another city was opened at the same tick, with the new numbers in the bar. It fails on the version before.
