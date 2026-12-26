//! Shelters for people without a home, as saves have them: `shelters`, absent if there are
//! none.

use serde::{Deserialize, Serialize};

/// The numbers are not checked here.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
pub struct SavedShelter {
    pub x: f64,
    pub y: f64,
    pub beds: u32,
}
