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
    /// What firms pay for each dollar that homes pay. Absent if it is the same.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub firm_share: Option<f64>,
    /// What each home and firm pays in a month, whatever it uses. Absent if there is none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base_fee: Option<f64>,
}
