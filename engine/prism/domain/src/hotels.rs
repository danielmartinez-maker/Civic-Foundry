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
    /// What a guest pays each round, in dollars. Absent if it is the usual tax.
    #[serde(default, rename = "roomTax", skip_serializing_if = "Option::is_none")]
    pub room_tax: Option<u32>,
    /// How many percent of their rooms hotels rent out at most. Absent for all.
    #[serde(default, rename = "roomLimit", skip_serializing_if = "Option::is_none")]
    pub room_limit: Option<u32>,
    /// Hotels adjust private room rates by season. Older saves use a fixed price.
    #[serde(
        default,
        rename = "seasonalPricing",
        skip_serializing_if = "std::ops::Not::not"
    )]
    pub seasonal_pricing: bool,
}
