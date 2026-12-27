//! What the city takes from factories for dirty air, as saves have it: `emissionTax`,
//! absent if there is no such tax and all is handed over.

use serde::{Deserialize, Serialize};

/// How much factories pay.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum EmissionRate {
    #[default]
    None,
    Low,
    Medium,
    High,
}

/// The number is not checked here.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedEmissionTax {
    pub rate: EmissionRate,
    /// What the treasury has not got yet, in dollars.
    pub collected: f64,
}
