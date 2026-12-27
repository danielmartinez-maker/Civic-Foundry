//! Ramps and lifts, as saves have them: `stepFree`, absent if there are none and the city
//! builds none.

use serde::{Deserialize, Serialize};

/// The number is not checked here.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedStepFree {
    /// Whether the city builds and maintains them.
    pub is_built: bool,
    /// The share of streets, stops and public buildings that have them, from 0 to 1.
    pub done: f64,
}
