//! What the city charges for sewage, as saves have it: `sewageCharges`, absent if sewage
//! always was free.

use serde::{Deserialize, Serialize};

/// The numbers are not checked here.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedSewageCharges {
    /// For each unit that a plant collected.
    pub price: f64,
    /// What the treasury has not got yet.
    pub collected: f64,
    /// What firms pay for each dollar that homes pay. Absent if it is the same.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub firm_share: Option<f64>,
}
