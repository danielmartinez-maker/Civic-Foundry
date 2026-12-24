# Real 3D: Foundation Plan

**Goal:** A page of its own draws the city of a player in real time and in 3D, with a free camera.

**Spec:** stage 1, step 1 of "A real 3D city on real land", approved by the owner on 2026-12-23. The
document is on the branch `claude/serene-wright-tbgo0q`. Claim: `GFX-01`, PIN 94460.

**Architecture:** `prism-models` turns the models of `prism-art` into triangles while the game runs.
`prism-view` decides where they stand, where the camera is and what it sees, without a graphics card,
and `Painter` draws that with `wgpu`. The map that players have now does not change.

**Decided while planning:** no file with models ships. Making all 692 took 0.9 s in a native release
build, and a city needs only some of them. A file would have had about 200 MB.

## Constraints

- New libraries: `wgpu` 31 and `glam` 0.34 only.
- Nothing here changes the city, a save or `game/tests/futures.txt`.
- ART-01 (38931) held `engine/prism/art`, `game/src/scene`, `web/src/{app,gl,hooks}.rs` and
  `scripts/build.mjs`. The one file needed there, `art/src/lib.rs`, waited until it was released.
- 1 is a cell. `x` runs east, `y` north and `z` up, so `y` is minus the row of the map.

## Tasks

- [x] **1. Models** (`models/src/lib.rs`). `Shelf::new(&Catalog)`, `find(Picture)` and `mesh(id)` with
  four levels. Tests: every picture of a building, plant, vehicle and site has a model; every level
  keeps the size of its model; each level has fewer triangles; nothing is cut off.
- [x] **2. Land** (`view/src/land.rs`). `Land::of(&City, exaggeration)`, `height`, `hit`. Tests: cells
  keep their height; built cells are level; what `hit` finds lies on the land.
- [x] **3. Camera** (`view/src/camera.rs`). Tests: starts like the map of today; what is under the
  pointer stays there while zooming and dragging; never under the land; limits of tilt.
- [x] **4. City** (`view/src/stage.rs`). Every building with the design, dyes and side that the flat
  map shows. Tests compare with `Stand`; making it changes nothing in the city.
- [x] **5. What to draw** (`view/src/lists.rs`). Tests: what is in view is never left out; far things
  are simpler; the same input gives the same lists.
- [x] **6. Painter and page** (`view/src/{painter,sun,page}.rs`, `shader.wgsl`, `page.html`,
  `scripts/build-view.mjs`). `tests/smoke/rust_view_smoke.py` opens a city, reads pictures and checks
  that a click finds the cell that is seen there.
- [x] **7.** ADR 0006, `docs/PRISM_RUST.md`, `docs/TEST_MATRIX.md`, and a pull request.

## Review focus

- A save with another map size than 120 × 72, also one that does not divide by 8.
- A machine without WebGPU: the page says so and names what helps.
- Pointer above the horizon: nothing is picked, and zooming still works.
- The city changes while it is shown: only what is new is built.
- Land without water, and land that is all flat.
