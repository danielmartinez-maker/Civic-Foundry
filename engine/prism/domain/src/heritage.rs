//! Protected buildings, as saves have them: `heritage`, absent if there are none and the
//! city owes nothing for them.

use serde::{Deserialize, Serialize};

/// The numbers are not checked here.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
pub struct SavedHeritage {
    /// Where the buildings are. The buildings themselves are saved with all others.
    pub buildings: Vec<SavedProtection>,
    /// Dollars for repairs that the city has not paid yet.
    pub owed: f64,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
pub struct SavedProtection {
    pub x: f64,
    pub y: f64,
    /// The tick at which it began.
    pub since: u64,
    /// The tick at which it ends, if players chose that.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ends: Option<u64>,
}
