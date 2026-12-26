# Ticks on a background thread

Status: approved by the owner, 2026-12-26. PRF-03 is claimed for it with PIN 33895. See the [plan](../plans/2026-12-26-background-ticks.md).

## Why

The city and its picture share one thread. With 10,000 people a tick takes about 42 ms on average and up to a second, and during that time the game does not draw or answer. The owner wants the simulation on a thread of its own, so that the game stays smooth while a big city runs.

## Goals

- No tick holds up a frame, except as described under "Edits".
- The same city, edits and ticks give the same save as today, to the byte.
- Time passes about as fast as today, at every speed and also with slow graphics.
- Where threads cannot share memory, the game plays as it does now.

## Not goals

- Faster ticks, or one tick on several threads.
- Faster drawing. It is what limits the frame rate afterwards, and is work of its own.
- A new save format, new rules, or anything new for players to set.

It has failed if a city can come out differently, if players lose saves, or if time stands still while they build.

## Approaches

| Approach | For | Against |
| --- | --- | --- |
| **A thread with shared memory (chosen by the owner)** | The page hands over a pointer. Panels and the map read the city as they do now. | Needs an experimental build flag, and a setting or headers where the game runs. |
| A worker with its own memory, which sends updates | Stable tools only. | About 250 places read the city directly and would need a copy of it or messages. |
| Ticks in small steps between frames | Works everywhere. | Drawing and ticks still share one thread, and all of the city's code must be able to stop halfway. |

## What the prototype showed

The city of 10,000 for 12 seconds at normal speed, in Chromium with drawing calls to the card left out, on a machine without a graphics card. Two runs each.

| | Today | One tick per job | Up to four per job |
| --- | --- | --- | --- |
| Frames a second | 16-18 | 33-34 | 32-34 |
| Longest gap between frames | 1.2-1.3 s | 0.08 s | 0.08 s |
| Ticks | 103-105 | 76-81 | 98-105 |

- With slow emulated graphics (about 1.3 frames a second) and one run each, today plays 40 ticks, one per job 18, and up to four per job 48. One per job is therefore ruled out.
- Copying the city takes 11 ms and dropping an old one 9, so both belong on the thread.
- Ten edits while each of two cities ran, five of them accepted, gave the same saves as the same edits at the same ticks today. That was with one tick per job.
- Twelve attempts to build in quick succession, all refused by the game, let the big city play only 6 ticks in about 9 seconds, because each began the tick again. "Edits" below is the answer to that, and is not tried yet.
- The threaded build without threads was 3 to 6% slower than today's build.
- The browser refuses shared memory for the samples of sounds, so the prototype could not have played any.
- Electron 44 on Linux runs the thread with one switch, with the game still opened from its file.

Speeds above normal are not measured, and neither is the time limit for jobs below. The builder measures both first, and comes back to the owner if they miss the targets at the end.

## Design

### Who owns the city

The page shows one city. It is an `Arc<City>` with a count of changes. Only one job is under way at any time, so there is no queue. There are at most three cities: the one on show, the one being made and an old one waiting to be dropped. A fourth exists for a moment if the player edits during the 11 ms in which the thread makes its copy, because the page then makes one too and does not wait.

1. When at least one tick is due and no job is under way, the page sends the thread the city, the count of changes, how many ticks are due, and a time limit: 100 ms, or as long as the last frame took if that was longer.
2. The thread drops the old city it was given, copies the one on show, lets go of it, and plays ticks on its copy until all are played or the time is up, but at least one. It says how many it played. Where it stops changes when the page sees a tick, never what the tick does.
3. At the next frame the page compares the count. If nothing changed, the new city takes the place of the old one, which goes back with the next job. Ticks that were not played are due again. Then the page does what follows ticks today (`tell_of_crashes`, `follow_works`).

The speed stays part of the city and of saves. The simulation never reads it, so changing it is not a change that throws a job away. The page gives the new city the speed of the moment. At most four ticks can be due at normal speed and below, and four times the speed above it, so 16 at the most. What is beyond that is dropped, as a frame today never catches up on more than 250 ms.

### What moves in the picture

The picture has a clock of its own between ticks: the time since the city on show last changed by a tick, times the speed, at most one tick. It stands still with the city, and never runs backwards when a job begins, comes back or is thrown away. Today it is the part of a tick that is due, which no longer fits. Vehicles glide after a single tick and jump after several, as they do today; how often each happens is part of the measurements. Gliding over several ticks is not part of this.

### Edits

- An edit applies to the city on show at once, and its reply is the same as today. A job that was under way is thrown away when it comes back, and its ticks are due again.
- After one job thrown away, the next has only one tick.
- After two in a row, the next tick runs on the page, as today. So building without a break can slow time down, but never stop it. A job that is accepted, or a tick on the page, starts the count again.
- Undo, redo, loading and founding a city count as edits. Loading and founding also set the ticks that are due to 0, as today.
- Everything that can change the city counts, also when the game refuses it, because a refused edit has not been proven to leave the city as it was. `ticks.rs` counts whenever the page takes the city to change it, so no edit can be forgotten.
- Reading does not count. Inspecting a cell and opening the housing panel take `&mut City` today, only to remember `City::units` for the tick. They change to `&City`, and count the homes themselves if the city has not remembered them for this tick.

### Pausing, menus and saving

- Pausing or opening the menu stops time at once, as today. A job that comes back while time stands still is thrown away and its ticks are due again, without counting towards the two in a row.
- Saves and autosaves take the city on show and never wait for the thread.
- `step` in the test hooks still plays its ticks on the page before it returns, and counts as an edit.

### When something goes wrong

- A tick that returns an error does what it does today: the city stops, the console gets the reason, and the player sees the same message.
- If the thread panics or its worker reports an error, the same happens. The city on show is untouched, so the player can still save it. The hook for panics must not touch the page when it runs on the thread, because there is none.
- Until the thread is ready, and if it never is, ticks run on the page as today. Nothing tells the player; `state()` in the test hooks says whether there is a thread.

### Building

- `scripts/build.mjs` builds `prism-web` with atomics, shared memory and a standard library built with them (`-Z build-std=panic_abort,std`). That needs `RUSTC_BOOTSTRAP=1` for this one command, and `rust-src` in `rust-toolchain.toml`. It has a target folder of its own. Rust stays at the same pinned version. Tests, Clippy and all other crates and commands stay on stable features.
- The build also makes today's module, unchanged and without the flag. `start.js` takes the threaded one if the page can share memory and gets it, and otherwise today's. So nobody loses the game, or speed, to a browser that refuses. The price is about 11 MB more in `dist/` and a longer build.
- Browsers refuse shared memory in some calls. Sounds need a copy first. The builder goes through every place that hands the browser bytes or text (sounds, downloads, packing and unpacking saves, IndexedDB, pictures) and tests each with the threaded module.
- Memory may grow to 4 GiB. If the browser refuses that much, the page takes today's module.
- `unsafe` stays in two new files. `web/src/memory.rs`, which was not in the first design, is an allocator that keeps free memory for each thread: with the one of the standard library both waited for the same lock, and speed 4 got only 55% of its ticks. `web/src/ticks.rs` holds the job, the worker and the city on show. Each use says why it is sound. A small `ticks.js` starts the module on the thread. No new crates.
- CI builds both. The prototype's first build took four minutes on four cores, all crates included, on top of today's.

### Where the game runs

- **Windows app:** `desktop/main.mjs` turns on Chromium's `SharedArrayBuffer` feature. The game still opens from its file. Serving it from an address of its own also works, but the browser would keep saves under the new address and players would lose sight of their cities. The page shows only our own files and refuses to navigate, so what the switch loosens reaches no other site.
- **Browser:** the server must send `Cross-Origin-Opener-Policy: same-origin` and `Cross-Origin-Embedder-Policy: require-corp`, over HTTPS or on localhost. `npm run dev` uses Python's server, which cannot. A small script, `scripts/serve.mjs`, without dependencies, takes its place on the same port. `docs` say what other hosts need.
- Browsers other than Chromium are not tried. They get today's module unless they can share memory. Whether the thread runs well in Firefox and Safari is not promised, and nobody has to try it before the merge.

## How we know it works

Tests come first and fail first.

- **Same results:** a browser smoke plays a city with a thread, with edits, undo and pauses at different moments, notes the tick of each, and repeats them with `step`. The saves must be equal. It runs for the town and the big city and must include jobs thrown away, refused edits and jobs of several ticks. Only the speed setting is made equal before the comparison, as `step` runs while the city is paused. Two Rust tests check that `City` can go to another thread, and that a copy that plays there gives the same save.
- **Rules:** when to begin, how many ticks, when to throw away and when to play on the page are a small type without a browser, with ordinary Rust tests.
- **Building without a break:** an edit every 100 ms for 10 seconds, and time still passes.
- **Pausing:** the tick does not move after a pause.
- **Failure:** a worker that breaks leaves a city that can be saved.
- **Both modules:** the existing smokes run with the threaded module, which players of the Windows app get, on an address that can share memory. Starting, playing, editing, saving and loading are also tested with today's module.
- **Sounds and saves:** with the threaded module, sounds play, and packed saves, downloads and slots come back whole.
- **The clock of the picture** never runs backwards, as an ordinary Rust test.
- **Windows app:** its smoke must report that the thread is running, also for the packaged app.
- **Speed:** the table above again, at speeds 1 and 4 and with slow graphics, today and after, five runs each in turns. The script and a way to make both cities come into the repository, with the machine and build in the report. The medians decide: at normal speed at least 1.8 times the frames of today and no gap over 150 ms while nobody builds; everywhere at least 95% of today's ticks. If one is missed, the PR waits for the owner.

Not covered here: a real graphics card, and macOS or Linux builds of the app.

## Order

1. Claim PRF-03 for this alone, after the owner approves the design.
2. One implementation PR, with an ADR for the thread, the build flag and the switch, and a report of the measurements.
3. A completion record. Faster drawing stays open.

## Left to the builder

Names, the form of messages between page and thread, how the tests pick their edits, and how the build passes its flags, as long as they hold on Windows and Linux.
