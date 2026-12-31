# ADR 0007: Ticks on a Thread That Shares Memory

- Status: Accepted
- Date: 2026-12-26
- Supersedes: nothing

## Context

A tick of a large city takes longer than a frame, and one at the end of a month more than a second. Ticks ran on the page, so the picture stood still for that long. A save of a large city has more than 30 MB, so a thread without shared memory would spend more time on sending cities than on ticks.

## Decision

- Ticks run on one thread, a Web Worker, that shares the memory of the game with the page. The page shows a city that the thread never changes: it makes a copy, plays the ticks that are due and hands the result over, and the page swaps it in with the next frame. `web/src/ticks.rs` is the only place that knows the thread, and `game/src/pace.rs` decides when ticks are due, without a browser.
- The rules do not change. Edits apply to the city on show at once. Then what the thread is doing is thrown away, and its ticks are played again. After one lost job the next has only one tick, and after two in a row a tick runs on the page, so that time goes on however often the player builds. The same edits at the same ticks give the same save.
- Shared memory needs a standard library that is built with atomics. Rust only offers that as an experiment (`-Z build-std`). `scripts/build.mjs` turns it on for the pinned stable compiler with `RUSTC_BOOTSTRAP=1`. The owner approved this. Everything else still builds without experiments.
- The build has two modules: `dist/game/` as before, and `dist/game/threads/`. `web/start.js` takes the second where memory can be shared, and the first one otherwise or if the second does not start.
- Browsers share memory only on pages with two headers, `Cross-Origin-Opener-Policy: same-origin` and `Cross-Origin-Embedder-Policy: require-corp`. `npm run dev` sends them with `scripts/serve.mjs`. The Windows app opens its page from a file, where headers do not exist, so it has the Chromium switch `SharedArrayBuffer`. A scheme of its own would also work, but cities are kept under the address of the page and players would lose them.
- The module with threads has a small allocator of its own, `web/src/memory.rs`. The one of the standard library lets in one thread at a time, and ticks and pictures both ask for many small pieces. Now each thread keeps free pieces and changes them in batches.
- `unsafe` code for threads is only in these two files, and in `web/src/crew.rs` for those who help the thread.

## Consequences

- Whoever hosts the game should send the two headers. Without them it plays as before.
- The download has two modules, of which a player gets one. The build compiles both, so it takes longer, and needs the `rust-src` component.
- A new Rust version can break the experiment. Then the build fails, not the game. Taking the second module out of `scripts/build.mjs` and `start.js` brings back what was before.
- Code on the page that changes the city gets it through `Shown`, which counts the change. Code that only reads must take `&City`, or it makes the work of the thread useless.
- Browsers refuse shared memory in some calls, such as `copyToChannel` for sound. Such data must be copied to memory of its own first.
- If the thread fails, the game pauses with a message. The city can be saved and played on, on the page.
- The page must not end a thread that is playing a tick. If it had a lock on the memory, the page would wait forever.
- The length of a tick only holds up the city now, not the picture. Since [ADR 0010](0010-entity-component-system.md), other Web Workers do parts of a tick, see `web/src/crew.rs`. They start with the same script and wait in the shared memory. If one fails, that tick fails like any other. When the page lets the thread go, they end by themselves, for the same reason that it must not end a thread that is playing.
