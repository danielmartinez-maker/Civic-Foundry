//! The flu, as saves have it: `flu`, absent if nobody is ill, immune or vaccinated.

use serde::{Deserialize, Serialize};

/// What is closed while many are ill.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Distance {
    #[default]
    None,
    Schools,
    /// Schools, and a part of the workers stay at home.
    SchoolsAndWork,
}

impl Distance {
    fn is_none(&self) -> bool {
        *self == Self::None
    }
}

fn is_false(value: &bool) -> bool {
    !value
}

/// The numbers are not checked here.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedFlu {
    /// Whether the city offers vaccinations.
    pub vaccinating: bool,
    /// Absent if nothing closes.
    #[serde(default, skip_serializing_if = "Distance::is_none")]
    pub distance: Distance,
    /// Whether a laboratory looks for the flu. Absent if not.
    #[serde(default, skip_serializing_if = "is_false")]
    pub laboratory: bool,
    /// Whether the cities of the region warn each other. Absent if not.
    #[serde(default, skip_serializing_if = "is_false")]
    pub agreement: bool,
    /// Whether few people may be in shops and parks while many are ill. Absent if not.
    #[serde(default, skip_serializing_if = "is_false")]
    pub fewer_guests: bool,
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
