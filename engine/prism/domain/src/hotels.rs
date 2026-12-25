//! Hotels and their guests, as saves have them: `hotels`, absent if there are none and the
//! treasury has all of their tax.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum SavedHotelKind {
    Hotel,
    GrandHotel,
}

/// The numbers are not checked here.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
pub struct SavedHotel {
    pub x: f64,
    pub y: f64,
    pub kind: SavedHotelKind,
    /// Guests by when they came, the latest first.
    pub guests: [u32; 2],
}

/// The numbers are not checked here.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
pub struct SavedHotels {
    pub buildings: Vec<SavedHotel>,
    /// Tax that the treasury has not got yet.
    pub collected: f64,
}
