//! Empty land that the city leases to farmers, as saves have it: `fields`, absent if there never
//! were any or the soil is as good again as it was.

use serde::{Deserialize, Serialize};

/// What grows there.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Crops {
    /// Nobody leases any.
    #[default]
    None,
    /// The same every year.
    Grain,
    /// Something else every year.
    Rotation,
}

/// The numbers are not checked here.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedFields {
    pub crops: Crops,
    /// How much grows, compared with land that had time to recover.
    pub fertility: f64,
    /// Whether they get water in droughts.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub are_watered: bool,
    /// What the city got for the last month, in dollars.
    #[serde(default)]
    pub earned: f64,
}
