//! What the city takes from people with cars, as saves have it: `carTax`, absent if there is
//! no such tax and all is handed over.

use serde::{Deserialize, Serialize};

/// How much people pay for a car.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum CarRate {
    #[default]
    None,
    Low,
    High,
}

/// The number is not checked here.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedCarTax {
    pub rate: CarRate,
    /// What the treasury has not got yet, in dollars.
    #[serde(default)]
    pub collected: f64,
}
