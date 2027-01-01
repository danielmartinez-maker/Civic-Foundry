//! Festivals in parks, as saves have them: `festivals`, absent if there never was one.

use serde::{Deserialize, Serialize};

/// The numbers are not checked here.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
pub struct SavedFestival {
    /// The park.
    pub x: f64,
    pub y: f64,
    /// When it is.
    pub tick: u64,
    /// Dollars for a ticket.
    pub price: u32,
}

/// The numbers are not checked here.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct SavedPastFestival {
    pub tick: u64,
    pub people: u32,
    pub price: u32,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Serialize)]
pub struct SavedFestivals {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub planned: Option<SavedFestival>,
    /// The latest one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last: Option<SavedPastFestival>,
    /// The next one of those that are held again each year, if it is not planned yet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub yearly: Option<SavedFestival>,
}
