//! Dirt in the air, as saves have it: `air`, absent if all air is clean.

use serde::{Deserialize, Serialize};

/// What is in the air from each kind of source. The numbers are not checked here.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq, Serialize)]
pub struct SavedAir {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub factories: Vec<SavedDirtyCells>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub stations: Vec<SavedDirtyCells>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub traffic: Vec<SavedDirtyCells>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub waste: Vec<SavedDirtyCells>,
    /// What came and where dirt went in the last round.
    pub went: SavedDirtFlows,
}

/// Dirty cells next to each other in one row.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
pub struct SavedDirtyCells {
    /// The first one.
    pub x: usize,
    pub y: usize,
    /// In parts of 1/262144, each above 0.
    pub dirt: Vec<u64>,
}

/// In parts of 1/262144.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq, Serialize)]
pub struct SavedDirtFlows {
    pub came: u64,
    pub fell: u64,
    pub washed: u64,
    pub taken: u64,
    pub left: u64,
}
