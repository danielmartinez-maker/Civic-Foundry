//! Crews that clean dirty ground, as saves have them: `groundCleaning`, absent if the city
//! never paid any.

use serde::{Deserialize, Serialize};

/// The number is not checked here.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedGroundCleaning {
    pub are_paid: bool,
    /// How much was clean after the last month that was dirty before, in cells that are as dirty
    /// as they can be.
    #[serde(default)]
    pub cleaned: f64,
}
