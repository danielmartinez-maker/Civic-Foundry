//! Public libraries, as saves have them: `libraries`, absent if there are none.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum SavedHours {
    Short,
    Usual,
    Long,
}

/// The numbers are not checked here.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
pub struct SavedLibrary {
    pub x: f64,
    pub y: f64,
    pub hours: SavedHours,
    /// How many wanted to come the last time.
    pub wanted: f64,
    /// How many of them did.
    pub visitors: f64,
}
