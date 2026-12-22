//! Design-storm flooding, ported from `src/world/hydrology/FloodModel.ts`.
//!
//! TypeScript remains authoritative. Results must match it bit for bit, so
//! this code keeps its order of floating-point operations.

mod abi;
pub mod js_math;
pub mod model;
pub mod soil;
