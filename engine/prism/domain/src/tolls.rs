//! Road tolls as saves have them: `transportation3R.tolls`, absent if there never were any.

use serde::{Deserialize, Serialize};

/// The cells and numbers are not checked here.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedTolls {
    /// The road cells where cars pay, as `x,y`, row by row.
    pub points: Vec<String>,
    /// What each traveler in a car pays there.
    pub rate: f64,
    /// What the treasury has not got yet.
    pub collected: f64,
    /// Whether the price follows traffic. Absent if it is always the same.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub follows_traffic: bool,
}
