//! Childcare centers, as saves have them: `childcare`, absent if there are none.

use serde::{Deserialize, Serialize};

/// The numbers are not checked here.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
pub struct SavedChildcare {
    pub x: f64,
    pub y: f64,
    pub places: u32,
}
