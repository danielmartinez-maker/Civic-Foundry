# Prism in Rust: the flood trial

Status: design approved by the owner, 2026-12-22. Implemented; see the [results](../../PRISM_FLOOD_TRIAL.md).
The owner chose Rust over C++ on 2026-12-22.

## Why

Prism is meant to become an engine that runs the city. Today its C++ mirror
only re-encodes results that TypeScript has already calculated. This trial makes
Prism calculate one real thing, in Rust, and answers two questions: does it
match the game exactly, and is it faster?

## Goals

- Rust calculates a design storm from the same terrain, soil, drainage and
  rainfall as `src/world/hydrology/FloodModel.ts`.
- Every output number is identical, not merely close.
- We measure speed fairly, including the cost of moving data in and out.

## Not in this trial

- No change to gameplay, saves or anything the player sees. TypeScript stays in
  charge of flooding, and the game does not load the Rust code.
- No terrain generation, drainage building or other domains.
- No removal of the C++ mirror, and no authority change.
- No code from the Rust drafts (#106, #158, #159). The trial does not need it.
  Their parcel, map-index and scheduler code can be reviewed when a later step does.

## Approaches

| Approach | For | Against |
| --- | --- | --- |
| **Rust compiled to WebAssembly (chosen)** | One file could run in both the browser build and the Windows app. Its basic arithmetic follows the same IEEE rules as JavaScript. | Data must be copied in. Usually somewhat slower than native code. |
| Rust as a native Node addon | Fastest calculation. | The game window runs sandboxed with Node turned off (`desktop/main.mjs`), so it could not load the addon without weakening that or sending data between processes. It cannot run in the browser build. |
| Rust as a command-line program | Simplest to build. | Proves matching, but says nothing useful about speed in the game. |

The owner chose Rust. WebAssembly is this design's recommendation.

## Design

**Rust library.** A small workspace at `engine/prism/` with one library, `flood`,
and no third-party packages. It is a plain function with no saved state, clock
or randomness.

- In: map width and height, cell size, soil type per cell, whether each cell is
  water, where each cell drains to (or nowhere), channel capacity per cell (or
  none), sealed-surface fraction per cell, rainfall, duration and saturation.
- Out: water depth per cell, plus rainfall, infiltration, retained, overbank,
  exported and balance-error volumes.
- Bad input returns an error code and no result. The storm's name stays on the
  TypeScript side, along with its blank-name check.

**Matching the arithmetic.** The Rust code keeps the TypeScript order of
operations, including the order in which cells are processed. The model uses
only add, subtract, multiply, divide, min and max. Rust's min and max treat
"not a number" and negative zero differently from JavaScript's, so small helpers
must copy the JavaScript behaviour. No fused multiply-add and no parallel code.

**Comparison script.** `scripts/prism/flood-parity.mjs` builds the inputs with
the game's own world code, runs both versions and compares every number with
`Object.is`. A script is used because the repository does not allow new
TypeScript files. A mismatch prints the case, cell and both values.

**Test cases**

- no rain, light rain, heavy rain, zero duration, dry and saturated ground;
- every soil type, open water, channels that overflow, cells draining off the map;
- fully and partly sealed land;
- generated maps for every world preset, with several seeds;
- a 1×1 map, the 120 × 72 starter map and a 400 × 400 map;
- invalid rainfall, duration, saturation and sealing, mismatched sizes and
  drainage loops: both versions must reject them;
- each case run twice with identical results.

**Speed.** Record the median and 95th percentile after warm-up, for the
calculation alone and with copying included. The TypeScript baseline on this
cloud machine, from 20 timed runs on a synthetic sloped map with no open water:

| Map | Median | 95th percentile |
| --- | ---: | ---: |
| 72 × 72 | 1.23 ms | 1.60 ms |
| 140 × 140 | 5.33 ms | 6.06 ms |
| 400 × 400 | 50.31 ms | 54.93 ms |

**Checks.** New commands `npm run prism:test` (Rust tests, lint and the
comparison) and `npm run prism:bench`. They stay out of `verify:fast`, so other
contributors do not need Rust. CI gets one new Linux job, which means editing
`.github/workflows/ci.yml`; approving this design approves that edit.

## Pass or fail

The trial passes if both are true:

1. Every test case matches exactly.
2. With copying included, Rust is at least twice as fast on the 400 × 400 map
   and no slower on the starter map. This bar is a proposal the owner can change.

**If it passes,** the next designs are using Rust flooding in the game, then
moving the 11 encoders to Rust and removing the C++. Each needs its own approval
and the existing authority gates.

**If it matches but is too slow,** report the numbers and reconsider which system
to move; flooding may be too small to benefit.

**If it cannot match,** keep TypeScript, record why, and leave the C++ in place.

Removing the trial means deleting `engine/prism/`, its scripts and its CI job.

## Before building

- Claim ENG-02 (deterministic differential tests) under the roadmap protocol.
- Install Rust's `wasm32-unknown-unknown` target. Pin the Rust version in
  `engine/prism/rust-toolchain.toml`.

## Left to the builder

Module layout, error code values, memory layout across the boundary and the
exact seeds.
