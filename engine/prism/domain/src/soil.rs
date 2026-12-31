//! Ground that sewage soaked into, as saves have it: `soil`, absent if all ground is clean.

use serde::{Deserialize, Serialize};

/// The numbers are not checked here.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedSoil {
    /// Row by row.
    pub cells: Vec<SavedDirt>,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
pub struct SavedDirt {
    pub x: usize,
    pub y: usize,
    /// Above 0, and 1 where it cannot be worse.
    pub dirt: f64,
}
