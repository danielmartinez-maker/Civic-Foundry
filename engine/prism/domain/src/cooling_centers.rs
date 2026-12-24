//! Public buildings that take people in from the heat, as saves have it:
//! `coolingCenters`, absent if they never opened.

use serde::{Deserialize, Serialize};

/// The numbers are not checked here.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedCoolingCenters {
    /// Whether they open in heat waves.
    pub open: bool,
    /// What they cost since the treasury last paid.
    pub owed: f64,
}
