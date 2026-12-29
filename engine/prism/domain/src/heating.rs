//! Heating plants and cold buildings, as saves have them: `heating`, absent if there are none.

use serde::{Deserialize, Serialize};

/// The numbers are not checked here.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedHeating {
    /// Row by row. Absent if there are none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub plants: Vec<SavedHeatPlant>,
    /// Buildings that were cold when power was last shared out, row by row. Absent if there
    /// were none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cold: Vec<SavedCold>,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
pub struct SavedHeatPlant {
    pub x: f64,
    pub y: f64,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
pub struct SavedCold {
    pub x: usize,
    pub y: usize,
    /// Above 0, and 1 where it cannot be colder.
    pub cold: f64,
}
