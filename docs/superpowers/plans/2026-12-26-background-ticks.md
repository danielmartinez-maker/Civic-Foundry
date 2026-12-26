# Background Ticks Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Play the city's ticks on a thread that shares memory with the page, so that a big city runs without holding up the picture.

**Architecture:** `Pace` in `prism-game` decides when ticks are played, how many and where, without a browser. `ticks.rs` in `prism-web` holds the city on show as an `Arc<City>`, the job and the worker. The build makes a threaded module and today's, and `start.js` picks one.

**Tech Stack:** Rust 1.98.0, wasm-bindgen 0.2.130, web-sys, Node 22, Electron 44, Playwright.

**Spec:** [`docs/superpowers/specs/2026-12-26-background-ticks-design.md`](../specs/2026-12-26-background-ticks-design.md)

## Global Constraints

- Claim PRF-03, PIN 33895, branch `feature/prf-03-33895-background-ticks`. No other roadmap rows.
- No new crates or npm packages. `RUSTC_BOOTSTRAP=1` and `-Z build-std=panic_abort,std` only for the threaded module.
- `unsafe` for threads only in `engine/prism/web/src/ticks.rs`, each use with a `SAFETY` comment.
- Same city, edits and ticks give the same save, to the byte. No new save format.
- A job may work for 100 ms, or as long as the last frame if that was longer, and plays at least one tick.
- At most four times the speed in ticks can be due, so 16 at the most.
- After one job thrown away the next has one tick; after two in a row a tick runs on the page.
- Without shared memory the page behaves as today.
- Medians of five runs, at normal speed: at least 1.8 times today's frames, no gap over 150 ms; everywhere at least 95% of today's ticks. If one is missed, stop and ask the owner before merging.

## Review Focus

- A player pauses while a job is under way: the tick must stay where it was (Task 4).
- A player loads another city while a job is under way: the old city must not come back (Task 4).
- A player builds without a break: time must still pass (Tasks 1 and 4).
- The worker's script is missing or breaks: the game must start and the city must stay savable (Task 4).
- A big save is packed, downloaded and opened with the threaded module: it must come back whole (Task 5).

## Files

| File | Responsibility |
| --- | --- |
| `engine/prism/game/src/pace.rs` (new) | When ticks are due, sent, thrown away or played on the page; the clock of the picture |
| `engine/prism/web/src/ticks.rs` (new) | `Shown`, the job and the worker |
| `engine/prism/web/ticks.js` (new) | Starts the module on the thread |
| `engine/prism/web/src/app.rs`, `city.rs`, `hooks.rs`, `solid.rs`, `lib.rs` | Use them |
| `engine/prism/web/start.js`, `scripts/build.mjs`, `engine/prism/rust-toolchain.toml` | Two modules and the choice |
| `engine/prism/web/src/sound.rs`, `storage.rs` | Copies where browsers refuse shared memory |
| `desktop/main.mjs`, `scripts/serve.mjs` (new) | Allow shared memory |
| `tests/smoke/rust_game.py`, `rust_ticks_smoke.py` (new), `rust_ticks_pace.py` (new) | Isolated page, behavior, speed |

### Task 1: The rules of time

**Files:** Create `engine/prism/game/src/pace.rs`; modify `engine/prism/game/src/lib.rs`.

**Interfaces:** Produces, in `prism_game::pace`:

- `Order { ticks: u32, limit_ms: f64 }`, `enum Turn { Wait, Send(Order), Here }`
- `Pace::pass(&mut self, passed_ms: f64, speed: f64)`: time goes by
- `Pace::next(&mut self, thread: Thread, last_frame_ms: f64) -> Turn`, with `enum Thread { None, Busy, Free }`; takes what it hands out off what is due, one tick for `Here`
- `Pace::landed(&mut self, sent: u32, played: u32)`, `Pace::refused(&mut self, sent: u32, was_edited: bool)`, `Pace::restart(&mut self)`
- `Pace::share(&self) -> f64`: how much of a tick the picture is past the city, 0 to 1

- [ ] **Step 1: Failing tests** in the same file: `normal_speed_is_ten_ticks_a_second`; `at_most_four_times_the_speed_is_due` (1 → 4, 4 → 16); `a_busy_thread_gets_nothing`; `a_job_gets_all_that_is_due`; `a_long_frame_gives_a_long_limit` (16 → 100, 700 → 700); `what_was_not_played_is_due_again`; `after_an_edit_the_next_job_has_one_tick`; `after_two_edits_the_page_plays_one_tick_and_then_the_thread_again`; `a_pause_does_not_count_as_an_edit`; `the_clock_of_the_picture_never_runs_backwards` (tick + share over begin, land and refusal); `without_a_thread_the_page_plays_all_that_is_due`.
- [ ] **Step 2:** `cargo test -p prism-game pace` fails to compile.
- [ ] **Step 3:** Implement. Without a thread nothing is capped but the 250 ms per frame of today, and `share` is what is due.
- [ ] **Step 4:** The tests pass. **Step 5:** Commit.

### Task 2: Reading the homes does not change the city

**Files:** Modify `engine/prism/city/src/city/property.rs`, `game/src/inspect/{mod,building,homes}.rs`, `game/src/panels/housing.rs`, and callers in `web/src/{inspector,housing}.rs`.

**Interfaces:** Produces `City::homes(&self) -> Cow<'_, [Units]>`: those remembered for this tick, or counted now. `inspect::cell(&City, usize)`, `housing::html(&City)`. `City::units(&mut self)` stays for the city's own ticks.

- [ ] **Step 1: Failing test** in `property.rs`, `homes_are_the_same_whether_the_city_remembers_them`: a played city gives the same list from `homes()` before and after `units()`, also after the next tick.
- [ ] **Step 2:** It fails to compile. **Step 3:** Implement and let callers pass `&City`.
- [ ] **Step 4:** `cargo test -p prism-city homes` and `cargo test -p prism-game` pass. **Step 5:** Commit.

### Task 3: Two modules and the choice between them

**Files:** Modify `scripts/build.mjs`, `engine/prism/rust-toolchain.toml` (component `rust-src`), `engine/prism/web/start.js`, `engine/prism/web/Cargo.toml` (web-sys features `MessageEvent`, `Worker`, `WorkerOptions`, `WorkerType`); create `engine/prism/web/ticks.js`; test `tests/build_script.test.mjs`.

**Interfaces:** Produces `dist/game/` with today's `prism_web.js`, and `dist/game/threads/` with the threaded one; both with `prism_web_bg.wasm`. `ticks.js` gets `[module, memory]`, answers `"ready"`, and then passes each number it gets to the export `play`.

- [ ] **Step 1: Failing test:** the build runs `cargo build` twice, with target folders `engine/prism/target` and `engine/prism/target/threads`; only the second has `RUSTC_BOOTSTRAP=1` and `-Z build-std=panic_abort,std`; `dist/game/ticks.js` exists. The flags go through `--config` for the one target, so that they do not change build scripts and hold on Windows.
- [ ] **Step 2:** `node --test tests/build_script.test.mjs` fails. **Step 3:** Implement; the two compilations run after each other, since they share the machine.
- [ ] **Step 4:** `start.js` makes `new WebAssembly.Memory({ initial, maximum: 65536, shared: true })` itself and falls back to today's module when `SharedArrayBuffer` is missing or anything about the threaded one fails before the game starts. `initial` comes from the module's own import.
- [ ] **Step 5:** `npm test` passes, and `npm run build` makes both. **Step 6:** Commit.

### Task 4: Ticks on the thread

**Files:** Create `engine/prism/web/src/ticks.rs`, `tests/smoke/rust_ticks_smoke.py`; modify `app.rs`, `city.rs`, `hooks.rs`, `solid.rs`, `lib.rs`, `tests/smoke/rust_game.py`, `package.json`.

**Interfaces:**

- Consumes `Pace` and its types, `City::homes`, `ticks.js`.
- Produces `Shown` (`Deref`/`DerefMut` to `City`; `DerefMut` counts a change), `Shown::replace(City)`, `Shown::set_speed(f64)` (does not count), `Ticker::start() -> Option<Ticker>`, `Ticker::thread(&self) -> Thread`, `Ticker::begin(&mut self, &Shown, Order)`, `Ticker::take(&mut self, &mut Shown, is_running: bool) -> Option<Landing>` with `enum Landing { Played { sent, played }, Refused { sent, was_edited }, Failed(String) }`. `state()` gets `"threads"`, `"jobs"`, `"thrownAway"`, `"longestJob"` (in ticks).
- `open_game(..., has_threads=True)`: an isolated page on `CARD_ORIGIN`.

- [ ] **Step 1: Failing smoke** `rust_ticks_smoke.py`, with checks `check_same_results`, `check_pause`, `check_load`, `check_building_without_a_break` (an edit every 100 ms for 10 s), `check_broken_thread` (`ticks.js` answers 404, and one that throws in the middle), `check_without_threads`.
- [ ] **Step 2:** It fails, as `threads` is missing. **Step 3:** Implement. The panic hook writes only to the console on the thread.
- [ ] **Step 4:** The smoke passes. **Step 5:** Commit.

### Task 5: What browsers refuse to take from shared memory

**Files:** Modify `web/src/sound.rs`, `web/src/storage.rs`, and others that the tests find; test `rust_ticks_smoke.py`.

- [ ] **Step 1: Failing checks:** `check_sounds` (`isPlaying` after a click with sound on, no errors), `check_saves` (packed save, slot, download and opening that file give the same city; the packed save starts with `civic-gzip:`).
- [ ] **Step 2:** They fail. **Step 3:** Copy into `Float32Array`/`Uint8Array` made by the browser. **Step 4:** They pass. **Step 5:** Commit.

### Task 6: Speed

**Files:** Create `tests/smoke/rust_ticks_pace.py`; a way to make the cities in `engine/prism/game/examples/`.

- [ ] **Step 1:** Measure today's module and the threaded one in turns, five runs each, at speeds 1 and 4 and with slow graphics.
- [ ] **Step 2:** Compare the medians with the constraints. If one is missed, tune within the spec, or stop and ask the owner. **Step 3:** Commit.

### Task 7: Where the game runs

**Files:** Modify `desktop/main.mjs`, `package.json`, `README.md`; create `scripts/serve.mjs`, `tests/serve.test.mjs`; modify `tests/desktop_host.test.mjs`.

- [ ] **Step 1: Failing tests:** the server sends both headers and the type of `.wasm`, answers `/` with `index.html`, and refuses paths outside its folder; the desktop shell enables `SharedArrayBuffer`, and its smoke fails when `threads` is not true.
- [ ] **Step 2:** They fail. **Step 3:** Implement; the server listens on port 5173 of this machine only. **Step 4:** `npm test` and the desktop smoke in Electron pass. **Step 5:** Commit.

### Task 8: All smokes, documents and the PR

- [ ] **Step 1:** The existing smokes open the threaded module by default; `check_without_threads` covers starting, playing, editing, saving and loading with today's.
- [ ] **Step 2:** `docs/adr/0007-background-ticks.md`, `docs/PRF03_BACKGROUND_TICKS.md` with the measurements, `docs/ARCHITECTURE.md`, `README.md`, the register row to `REVIEW`.
- [ ] **Step 3:** `npm run verify`, all smokes, a fresh review of the whole branch, and the PR. Merge when CI is green and Task 6 met its targets.
