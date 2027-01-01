//! Taxis, as saves have them: `taxis`, absent if the city licenses none.

use serde::{Deserialize, Serialize};

/// How many taxis the city licenses.
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Licenses {
    #[default]
    None,
    Few,
    Many,
}

/// The numbers are not checked here.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedTaxis {
    pub licenses: Licenses,
    /// People who took one in this month so far, and in the last one.
    #[serde(default)]
    pub rides: f64,
    #[serde(default)]
    pub last_rides: f64,
}
