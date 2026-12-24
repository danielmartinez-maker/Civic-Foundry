//! What the city charges for water, as saves have it: `waterCharges`, absent if water
//! always was free.

use serde::{Deserialize, Serialize};

/// The numbers are not checked here.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedWaterCharges {
    /// For each unit that a meter shows.
    pub price: f64,
    /// What the treasury has not got yet.
    pub collected: f64,
}
