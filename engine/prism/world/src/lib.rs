//! Terrain, drainage and flooding.
//!
//! The order of floating-point operations decides the last digits of maps. Changing it
//! changes the maps that players know.

pub mod climate;
pub mod detention;
pub mod drainage;
pub mod earthworks;
pub mod flood;
pub mod geography;
pub mod geometry;
pub mod green;
pub mod hydrology;
pub mod js_math;
pub mod js_number;
pub mod random;
pub mod soil;
pub mod survey;
pub mod terrain;
pub mod terrain_generator;
pub mod world;
