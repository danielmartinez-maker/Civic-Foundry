//! The stadium of a city, as saves have it: `stadium`, absent if there is none.

use serde::{Deserialize, Serialize};

/// The numbers are not checked here.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct SavedMatch {
    pub tick: u64,
    pub people: u32,
    /// Of the club, and of those who came to play.
    pub goals: [u8; 2],
}

/// The numbers are not checked here.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct SavedStadium {
    pub x: f64,
    pub y: f64,
    /// Dollars for a ticket.
    pub price: u32,
    /// Original commissioning due tick, present only for opt-in construction.
    #[serde(
        rename = "commissioningUntil",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub commissioning_until: Option<u64>,
    /// The last ones, oldest first.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub matches: Vec<SavedMatch>,
}
