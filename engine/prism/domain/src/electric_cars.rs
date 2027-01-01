//! Electric cars of residents, as saves have them: `electricCars`, absent if there are none and
//! the city pays for no charging points.

use serde::{Deserialize, Serialize};

/// The number is not checked here.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedElectricCars {
    /// Whether the city pays for charging points.
    pub has_points: bool,
    /// The share of private cars that are electric, from 0 to 1.
    #[serde(default)]
    pub share: f64,
}
