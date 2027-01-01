//! The network of the city for fast internet, as saves have it: `internet`, absent if there is
//! none and the city builds none.

use serde::{Deserialize, Serialize};

/// The number is not checked here.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedInternet {
    /// Whether the city connects more residents.
    pub is_growing: bool,
    /// The share of residents who have it, from 0 to 1.
    pub share: f64,
}
