# Land Renderer Implementation Plan

> **On hold.** This plan is for raised land under flat pictures. The [design](../specs/2026-12-23-maps-and-terrain-design.md) now proposes real 3D. If the owner approves that, a new plan takes the place of this one.

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Draw land with real relief, blended ground and living water, with a renderer that is ready for maps of 1024 × 1024 cells.

**Architecture:** `prism-game` keeps deciding what is seen, without any graphics calls. It gives land as chunks and objects as instances, each with a version, and `prism-web` keeps both on the graphics card and sends again only what has a new version. All heights come from one type, `Relief`. Land writes depth, and everything else only tests against it.

**Tech Stack:** Rust 1.98, WebAssembly, WebGL 2 through `web-sys`, Playwright smokes in Python.

**Spec:** [Maps, terrain and natural resources](../specs/2026-12-23-maps-and-terrain-design.md), stage 1. Mountain Valley is built separately under `MOD-01`.

**Blocked until:** the ART-01 claim (38931) releases `engine/prism/game/src/scene/`, `engine/prism/web/src/{app,gl,hooks}.rs` and the ground art. Before Task 1, read what that work changed (beaches, rock, day and night) and correct the file names here. Then claim `GFX-01`, `GFX-02`, `GFX-05` and `ART-03`, one PIN each.

## Global Constraints

- Presentation only: no change to the simulation, saves or dependencies.
- `Show::default()` stays flat for as long as it is compared with the reference. Relief is for `Show::rich()`.
- Nothing seen depends on chance or on wall-clock time, apart from how far a movement is.
- `RISE = 39.2` pixels per cell upward at zoom 1; exaggeration `2.5`, never below `1.0`; at most `640` pixels from lowest to highest; at most `5 %` of cells hidden in any view; `160` pixels for old saves without meters.
- Players who want less motion, and paused games, see still water and no moving cloud shadows.
- No visible grid on open ground. Clicks, tools and layers work as before.
- Each task ends with pictures of the populated city, and of Mountain Valley once it is merged, for the owner.
- Gate per task: `npm run prism:check`, `npm run verify:fast`, `npm run build`, `npm run test:smoke:portable`.

## Files

| File in `engine/prism/` | Responsibility |
| --- | --- |
| `game/src/scene/relief.rs` (new) | Heights at corners, pads, water levels, exaggeration, lift, picking |
| `game/src/scene/land.rs` (new) | Land chunks: triangles, levels of detail, sides of pads and of the map |
| `game/src/scene/soil.rs` (new) | Which materials a place has |
| `game/src/scene/water.rs` (new) | Shoreline, depth and flow |
| `game/src/scene/ground.rs` | Only the flat ground of `Show::default()` |
| `game/src/scene/show.rs`, `mesh.rs` | Objects as instances, with versions |
| `web/src/gl.rs` → `web/src/gl/{mod,land,sprites,shapes}.rs` | One small program each for land with water, sprites and plain shapes |
| `web/src/shaders/*.glsl` (new) | Shaders, read with `include_str!` |
| `web/src/minimap.rs` (new) | The small map |
| `art/src/ground.rs` | Paints materials that repeat without seams |

## Review Focus

- A click on a slope that hides another cell picks the cell in front, not the hidden one. (Task 2)
- Shaping land under a selected cell or beside a building moves both at once, and only there. (Task 4)
- A map without water, or all of one height, has no division by zero and looks flat. (Task 2)
- After the graphics card loses its memory, all land and objects come back. (Task 1)
- A save from before generated ground, and an imported map of 8 × 8 cells, open and can be clicked. (Task 2)

### Task 1: The new renderer with today's look

**Files:** Modify `game/src/scene/{mesh,show}.rs`, `web/src/app.rs`; split `web/src/gl.rs`; test in `mesh.rs`, `tests/smoke/rust_map_smoke.py`.

**Interfaces — produces:**

```rust
/// One picture. Drawn as an instance of a square. 48 bytes or fewer.
#[repr(C)] pub struct Instance { at: [f32; 2], corner: [u16; 2], size: [u16; 2], anchor: [i16; 2],
    scale: [f32; 2], depth: f32, tint: [u8; 4], dyes: [u8; 4], cut: [f32; 2] }
/// A part of a frame that stays the same as long as `version` does.
pub struct Batch<'a> { pub key: BatchKey, pub version: u64, pub sheet: Sheet, pub instances: &'a [Instance] }
pub enum BatchKey { Chunk(Layer, u32), Moving(Layer) }
impl Show { pub fn batches(&self) -> Vec<Batch<'_>>; }
```

- [ ] Save pictures of eight places from the commit before, at zoom 0.45, 1 and 2.5.
- [ ] Failing tests: `an_unchanged_city_sends_nothing` (two frames, no new version), `a_moving_car_changes_only_moving_batches`, `a_new_building_changes_only_its_chunk`.
- [ ] Failing smoke `check_context_loss`: lose and restore the context with `WEBGL_lose_context`; the picture is the same as before.
- [ ] Implement batches per chunk of 32 × 32 cells and layer, and instanced drawing with `draw_arrays_instanced`. Order between layers, sheets and rows stays as in `Show::frame`.
- [ ] Compare the saved pictures: at most 0.1 % of pixels differ by more than 8 of 255. Explain any that do.
- [ ] Add `frameCost()` to `window.__civicApp`: the median milliseconds to build and send the last 60 frames. Record before and after. After is at most half of before.
- [ ] Commit.

### Task 2: Heights and picking

**Files:** Create `relief.rs`; modify `camera.rs`, `web/src/{map,layers,hooks}.rs`.

**Interfaces — produces:**

```rust
pub struct Relief { /* corner heights in pixels, per cell pads, water levels */ }
impl Relief {
    pub fn flat(width: usize, height: usize) -> Self;
    /// `scale` is kept from when the city was opened, and `None` works it out.
    pub fn of(city: &City, scale: Option<f64>) -> Self;
    pub fn scale(&self) -> f64;
    /// Pixels upward at zoom 1. On the pad if the cell has one.
    pub fn lift(&self, at: Point) -> f64;
    pub fn corner(&self, x: usize, y: usize) -> f64;
}
/// Used in place of `Lay` wherever something is drawn.
pub struct Terrace<'a> { pub lay: Lay, pub relief: &'a Relief }
impl Terrace<'_> {
    pub fn logical(&self, at: Point) -> Point;
    pub fn corners(&self, x: usize, y: usize) -> [Point; 4];
    pub fn is_hidden(&self, at: Point) -> bool;
}
impl Camera { pub fn pick(&self, screen: Point, terrace: &Terrace) -> Option<(usize, usize)>; }
```

- [ ] Failing tests: `flat_land_is_picked_as_before` (equals `cell_at` for all cells and 4 turns); `every_seen_middle_picks_its_cell` (the populated city, a 600 m ridge and an 8 × 8 map, 4 turns); `the_front_cell_wins`; `scale_keeps_within_640_pixels_and_5_percent_hidden`; `level_land_has_no_height`; `digging_keeps_the_scale`; `a_lake_is_level_and_a_river_stays_below_its_banks`; `old_saves_rise_160_pixels`.
- [ ] Implement. `pick` walks cells from the front to the back along the column of the screen point, from the lowest lift to the highest, and returns the first whose raised diamond, pad side or both contain it.
- [ ] Pads come from cells with a building or facility. Until Task 4, `Show::rich()` uses `Relief::flat`.
- [ ] Commit.

### Task 3: Raised land, streets, zones and layers

**Files:** Create `land.rs`, `web/src/gl/land.rs`, `web/src/shaders/land.{vert,frag}.glsl`; modify `show.rs`, `marks.rs`, `charts.rs`.

**Interfaces — produces:**

```rust
#[repr(C)] pub struct LandVertex { at: [f32; 2], depth: f32, cell: [f32; 2], normal: [i8; 4], light: [u8; 4] }
pub struct LandChunk { pub version: u64, pub bounds: Bounds, pub details: [Range<u32>; 4], pub vertices: Vec<LandVertex>, pub indices: Vec<u32> }
pub struct Land { pub chunks: Vec<LandChunk> }
impl Land { pub fn update(&mut self, city: &City, terrace: &Terrace, changed: &[usize]); }
/// From 0 in front to 1 at the back, for a point in turned cells.
pub fn depth(row: f64, rows: f64) -> f32;
```

- [ ] Failing tests: `edges_of_neighbors_meet` (all chunks and pairs of details), `digging_updates_only_touched_chunks`, `the_same_city_gives_the_same_land`, `streets_lie_on_the_land` (each corner of a road is on `Terrace::logical`).
- [ ] Ask the context for a depth buffer. Land tests and writes depth. Shapes on land use the land's depth with a small bias. Objects test with the depth of their own row and write none.
- [ ] Details have 1, 2, 4 and 8 cells per step, chosen below zoom 0.7, 0.35 and 0.15. Skirts hide gaps.
- [ ] Streets, wear, zones and chart cells are cut at cell edges and draped. Lines on layers are cut every half cell.
- [ ] The map edge shows a cut down to 13 pixels below the lowest land.
- [ ] Commit.

### Task 4: Pads, and everything that stands or moves

**Files:** Modify `sprites.rs`, `rides.rs`, `show.rs`, `show/lively.rs`, `works.rs`, `land.rs`, `web/src/layers.rs`.

- [ ] Failing tests: `pads_are_level`, `a_drop_over_8_pixels_has_a_stone_side`, `cars_stay_on_the_street` (the lift of a ride equals that of its street at 10 phases), `digging_beside_a_building_moves_both`, `drawing_changes_nothing_in_the_city` (equal saves before and after 100 frames).
- [ ] Give objects, people, vehicles, lights, cranes, shadows and scenes the lift below them, and turn on relief in `Show::rich()`.
- [ ] A hidden selected cell keeps its outline at 35 % opacity. The housing canvas leaves out hidden cells.
- [ ] Update smokes only where the look was meant to change, and say so in the commit.
- [ ] Commit.

### Task 5: Ground, light and shadows

**Files:** Create `soil.rs`; modify `art/src/ground.rs`, `gl/land.rs`, `land.frag.glsl`.

**Interfaces — produces:**

```rust
pub enum Material { Meadow, Lawn, Scrub, ForestFloor, Wetland, Sand, Gravel, Clay, Peat, Rock, Cliff }
/// The two strongest materials at each corner of the map and the share of the second.
pub fn materials(city: &City) -> Vec<(Material, Material, u8)>;
```

- [ ] Failing tests: `cliffs_start_at_35_percent_and_are_whole_at_60`; `forest_floor_is_where_trees_are`; `each_place_has_a_clear_material` (on Mountain Valley and the starter map, the strongest has over 60 % on at least 70 % of open cells); `at_least_five_materials_show` (the same maps, each on over 1 % of cells); `built_cells_have_lawn`; `soil_does_not_change_the_city`.
- [ ] Patches follow height, slope, distance to water and fixed noise of 6 to 20 cells. Soils and plants averaged over 2 cells shift them by at most a quarter.
- [ ] `art` paints each material as a 512 × 512 picture that repeats. The shader mixes two scales of each and lets the higher grain win where two meet.
- [ ] Shadows of hills: one value per corner from a walk toward the sun, soft over 2 cells, worked out again for changed chunks and those behind them. If day and night has landed, use its sun.
- [ ] Commit.

### Task 6: Water

**Files:** Create `water.rs`, `web/src/shaders/water.glsl`.

**Interfaces — produces:** `pub struct Shore { pub distance: Vec<f32>, pub depth: Vec<u8>, pub flow: Vec<[i8; 2]> }` and `Shore::of(city: &City, relief: &Relief) -> Shore`.

- [ ] Failing tests: `the_shore_stays_within_0_4_cells`, `the_shore_never_reaches_built_land`, `water_deepens_over_6_cells`, `rivers_flow_down`, `still_water_does_not_change_the_frame`.
- [ ] Draw the bed below shallows, glitter, waves on the beach and white water where a river falls over 3 %.
- [ ] Smoke: two frames a second apart differ on water, and do not with less motion or while paused.
- [ ] Commit.

### Task 7: Far zoom, the small map and speed

**Files:** Create `web/src/minimap.rs`; modify `camera.rs`, `show.rs`, `page.html`, `src/workspace.css`, `hooks.rs`; add `tests/smoke/rust_large_map_smoke.py`.

- [ ] Failing tests: `the_whole_map_fits` for 8 × 8 to 1024 × 1024, `far_zoom_draws_blocks`, `looks_fade` (no step in opacity over 0.2 when a look changes).
- [ ] Below zoom 0.3 trees are canopies on the land. Below 0.12 buildings are blocks. From zoom 1.2, stones, tufts, flowers, reeds and driftwood fade in over 0.3.
- [ ] The small map shows land, streets and the view. A click or drag moves there, the arrow keys work, and it has a label for screen readers.
- [ ] The large map smoke opens 1024 × 1024 cells through `openPlain`, adds 100,000 trees and 20,000 building instances through a hook for tests, and checks: a frame at most 4 ms to build and send at zooms 0.05, 0.3 and 1; turning at most 0.5 s; at most 400 MB of buffers and textures, counted by the renderer.
- [ ] Commit.

### Task 8: Evidence

- [ ] Update `docs/PRISM_RUST.md`, `docs/art/ASSET_BIBLE.md`, `docs/TEST_MATRIX.md`, `docs/GLOSSARY.md` if it has such terms, `README.md` and the register rows.
- [ ] Run `npm run verify` and `npm run prism:test`, or what takes its place. Record counts and frame costs.
- [ ] Review of the whole branch by a fresh reviewer. Ask the owner to check smoothness on a laptop.
- [ ] Open the pull requests with the repository's template.
