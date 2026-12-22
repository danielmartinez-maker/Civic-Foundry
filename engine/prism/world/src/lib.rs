//! Terrain, drainage and flooding, ported from `src/world/`.
//!
//! TypeScript remains authoritative. Results must match it bit for bit, so
//! this code keeps its order of floating-point operations.

mod abi;
pub mod city;
pub mod drainage;
pub mod earthworks;
pub mod flood;
pub mod geography;
pub mod geometry;
pub mod host;
pub mod hydrology;
pub mod js_math;
pub mod js_number;
pub mod random;
pub mod soil;
pub mod terrain;
pub mod terrain_generator;
pub mod world;
