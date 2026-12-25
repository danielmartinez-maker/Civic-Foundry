//! Barriers against floods, as saves have them: `floodBarriers`, absent if there never were
//! any.

use serde::{Deserialize, Serialize};

/// The numbers are not checked here.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedFloodBarriers {
    /// Whether crews put them up in floods.
    pub on_call: bool,
    /// What they cost since the treasury last paid.
    pub owed: f64,
}
