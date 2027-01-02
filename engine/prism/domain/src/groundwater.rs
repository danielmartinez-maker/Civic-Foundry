//! Ground water, as saves have it: `groundwater`, absent if it is full and nobody pumps it.

use serde::{Deserialize, Serialize};

/// The number is not checked here.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedGroundwater {
    /// Whether water plants have deep wells.
    pub has_wells: bool,
    /// Whether the optional depth-dependent well policy is in use.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub site_rated: bool,
    /// From 0 for none left to 1.
    pub level: f64,
}
