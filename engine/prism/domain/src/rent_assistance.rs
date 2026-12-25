//! What the city pays of the rent of households with low incomes, as saves have it:
//! `rentAssistance`, absent if there is none and nothing is owed.

use serde::{Deserialize, Serialize};

/// How much of what a rent is too high the city pays.
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Help {
    #[default]
    None,
    Half,
    Full,
}

/// The number is not checked here.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedRentAssistance {
    pub help: Help,
    /// What households got and the treasury has not paid yet.
    pub owed: f64,
}
