//! Illnesses that stay, as saves have them: `longIllness`, absent until the end of the first
//! month with residents, and if the city does not pay for check-ups.

use serde::{Deserialize, Serialize};

/// The numbers are not checked here.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedLongIllness {
    /// Whether the city pays for check-ups.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub checkups: bool,
    /// Whether it pays for medicines.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub medicines: bool,
    /// What they cost since the treasury last paid.
    pub owed: f64,
    /// The share of all work that is not done because of it.
    pub lost_work: f64,
    /// Residential buildings, by month's end.
    pub buildings: Vec<SavedPatients>,
}

/// The share of those who live in a building with such an illness.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
pub struct SavedPatients {
    pub x: f64,
    pub y: f64,
    pub ill: f64,
}
