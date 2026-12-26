# PRF-03: ticks on a background thread

The rules, saves and the picture are as before, but the picture no longer waits for the simulation. [ADR 0007](adr/0007-background-ticks.md) has the decision, and `docs/superpowers/specs/2026-12-26-background-ticks-design.md` the design.

## Measurements

Medians of five runs of ten seconds each (six for the town), by turns with ticks on the page and on the thread, with the same build in Chromium on a shared four-core cloud machine without other work, at 1600 × 1000. Draw calls did nothing, so that the emulated graphics card did not count. This is not the frame rate of a real card.

| City                   | Ticks on  | Frames a second | Longest gap | Ticks a second |
| ---------------------- | --------- | --------------- | ----------- | -------------- |
| 10,000 people          | page      | 18.2            | 1,233 ms    | 9.0            |
|                        | thread    | 39.8            | 83 ms       | 9.5            |
| 10,000 people, speed 4 | page      | 1.7             | 1,717 ms    | 18.9           |
|                        | thread    | 42.1            | 83 ms       | 18.7           |
| 2,000 people           | page      | 59.2            | 50 ms       | 10.1           |
|                        | thread    | 59.8            | 33 ms       | 10.1           |
| 2,000 people, speed 4  | page      | 54.4            | 100 ms      | 40.4           |
|                        | thread    | 59.2            | 33 ms       | 40.2           |

The city cannot keep up with speed 4 on this machine, where 40 ticks a second would be due. With emulated graphics, which stand for a very slow card, the large city at normal speed drew 1.2 frames a second on the page and 1.3 with the thread, and had 3.4 and 3.8 ticks. There the drawing is what takes the time.

To measure again:

```bash
cd engine/prism && cargo run --release --example pace -- 2 /tmp/cities
```

```bash
python tests/smoke/rust_ticks_pace.py /tmp/cities/city-10000.json --speed 4
```

The folder must exist.

## What cost speed

With the allocator of the standard library, a tick took 77 ms on average while the page drew and 50 ms otherwise, and the city got only 55% of its ticks at speed 4. Both threads waited for the same lock. `web/src/memory.rs` cures that.
What is left on the page is the picture. How fast it is on a real graphics card has not been measured.

## Verification

- `tests/smoke/rust_ticks_smoke.py`: three cities are played with the thread, with edits, undo and pauses at different moments, and once more tick by tick on the page. The saves are equal, with jobs thrown away and jobs of several ticks. Also pausing, opening a city and building without a break while a job is under way, a thread that is missing, fails or never answers, a browser that cannot share memory, and memory that stays the same after twelve cities.
- The other smokes now run with the thread too, as the Windows app does.
- `prism-game` tests `pace.rs` without a browser. `prism-city` tests that a copy of a city plays the same on another thread. `prism-web` tests the allocator with four threads. Miri also found nothing wrong with it in shorter versions of these tests, run by hand.
- `npm run test:desktop:smoke` and the Windows workflow fail if the app has no thread.
