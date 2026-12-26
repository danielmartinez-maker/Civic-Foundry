//! Homes that the city owns, as saves have them: `publicHomes`, absent if there are none and
//! no rent is on its way.

use serde::{Deserialize, Serialize};

/// The numbers are not checked here.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
pub struct SavedPublicHomes {
    /// Where the buildings are. The buildings themselves are saved with all others.
    pub buildings: Vec<SavedPlace>,
    /// Rent in dollars that the treasury has not got yet.
    pub collected: f64,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
pub struct SavedPlace {
    pub x: f64,
    pub y: f64,
}
