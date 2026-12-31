//! The city in real time and in 3D. Nothing here changes it.
//!
//! 1 is a cell of the map. `x` runs east, `y` north and `z` up, and the middle of the cell in
//! column 3 and row 5 is at 3 and -5.

pub mod beyond;
pub mod bridges;
pub mod camera;
pub mod grass;
pub mod land;
pub mod lists;
pub mod overlay;
#[cfg(all(target_arch = "wasm32", feature = "page"))]
mod page;
pub mod painter;
pub mod screen;
pub mod stage;
pub mod sun;
pub mod surface;
pub mod traffic;
pub mod view;

use glam::Vec2;

/// Where the middle of a cell or any other place on the map is.
pub fn on_ground(column: f64, row: f64) -> Vec2 {
    Vec2::new(column as f32, -row as f32)
}
