//! Limits on rents, as saves have them: `rentLimit`, absent if owners can ask for what the
//! market pays.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// How much the rent of a home may rise in a year.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Rise {
    None,
    TwoPercent,
    FivePercent,
}

/// The numbers are not checked here.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedRentLimit {
    pub rise: Rise,
    /// By the names of the buildings.
    pub buildings: BTreeMap<String, SavedFirstRent>,
}

/// What a home in a building cost when the limit began for it.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedFirstRent {
    /// Dollars in a month.
    pub rent: f64,
    /// The tick at which it began.
    pub from: u64,
}

/// A municipal rental covenant on one actual building generation.
/// Ceiling and calendar expiry derive from the witnessed offer and term.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedRentCovenant {
    pub slot: u32,
    pub generation: u32,
    pub gross_cents: i64,
    pub months: u8,
    pub signed_tick: u64,
}
