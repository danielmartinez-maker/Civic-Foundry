//! Sirens and drills of the city, as saves have them: `warnings`, absent if there are none and
//! nobody remembers any.

use serde::{Deserialize, Serialize};

/// The number is not checked here.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedWarnings {
    /// Whether the city pays for them.
    pub is_paid: bool,
    /// The share of residents who know what to do, from 0 to 1.
    #[serde(default)]
    pub share: f64,
}
