//! Inspections of buildings, as saves have them: `inspections`, absent if there never were
//! any.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// How many inspectors there are.
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Visits {
    #[default]
    None,
    /// They see each building once in two years.
    Few,
    /// They see each building twice a year.
    Many,
}

/// Which buildings are in too bad a condition.
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Strictness {
    /// Only those that are dangerous.
    Lenient,
    #[default]
    Usual,
    Strict,
}

/// What the owner of a building has to do.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
pub struct SavedOrder {
    /// The tick at which it has to be done.
    pub until: u64,
    /// How often the owner paid a fine for it.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub fines: u64,
}

fn is_zero(count: &u64) -> bool {
    *count == 0
}

/// The numbers are not checked here.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SavedInspections {
    pub visits: Visits,
    pub strictness: Strictness,
    /// The building that was seen last.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last: Option<String>,
    /// By building.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub orders: BTreeMap<String, SavedOrder>,
    /// What the city owes the inspectors, in dollars.
    pub owed: f64,
    /// Fines that the treasury has not got yet, in dollars.
    pub collected: f64,
    /// How many buildings owners repaired because of an order, ever.
    pub repaired: u64,
    /// All fines ever, in dollars.
    pub fined: f64,
    /// Whether the city pays for repairs that owners cannot pay.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub helps: bool,
    /// All that the city paid for that, in dollars.
    #[serde(skip_serializing_if = "is_nothing")]
    pub aided: f64,
}

fn is_nothing(dollars: &f64) -> bool {
    *dollars == 0.0
}
