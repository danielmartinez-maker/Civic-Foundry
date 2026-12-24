//! Crews that stand by in storms, as saves have it: `stormCrews`, absent if there never
//! were any.

use serde::{Deserialize, Serialize};

/// The numbers are not checked here.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedStormCrews {
    /// Whether they stand by in storms.
    pub on_call: bool,
    /// What they cost since the treasury last paid.
    pub owed: f64,
}
