//! The flu, as saves have it: `flu`, absent if nobody is ill, immune or vaccinated.

use serde::{Deserialize, Serialize};

/// The numbers are not checked here.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedFlu {
    /// Whether the city offers vaccinations.
    pub vaccinating: bool,
    /// What they cost since the treasury last paid.
    pub owed: f64,
    /// Residential buildings with anybody who is ill or immune.
    pub buildings: Vec<SavedOutbreak>,
}

/// Shares of those who live in a building.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
pub struct SavedOutbreak {
    pub x: f64,
    pub y: f64,
    pub sick: f64,
    pub immune: f64,
}
