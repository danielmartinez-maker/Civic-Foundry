//! What homes cost, as saves have it: `homePrices`, from when they were priced last. Without it,
//! they are priced anew.

use serde::{Deserialize, Serialize};

use crate::rent_assistance::Help;

/// The numbers are not checked here.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedHomePrices {
    pub interest_rate: f64,
    pub help: Help,
    /// How much more simple work brings because of the minimum wage.
    pub raise: f64,
    /// What families get each month for each child.
    pub for_child: f64,
    /// Whether only families with low incomes get it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub only_poor: bool,
    /// How much more work of each skill brings than usual, from the simplest.
    pub wages: Vec<f64>,
    pub buildings: Vec<SavedHomePrice>,
}

/// The homes of a building.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedHomePrice {
    pub x: f64,
    pub y: f64,
    /// What the landlord asks for.
    pub rent: f64,
    /// Absent if the city has no limit.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub most_rent: Option<f64>,
    /// What the city asked for at most in a home of its own. Absent if that was the usual rent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub public_rent: Option<f64>,
    pub access: f64,
    pub services: f64,
    pub neighborhood: f64,
    pub utilities: f64,
    /// How well schools and medical help reach it. Absent if that is not known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub schools: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub clinics: Option<f64>,
    /// What parks nearby are worth, and how quiet it is. Absent if that is not known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parks: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quiet: Option<f64>,
}
