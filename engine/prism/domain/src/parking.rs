//! Parking as saves have it: `transportation3R.parking`.

use serde::{Deserialize, Serialize};

use crate::compat::city_save::not_null;

/// What the kerb is for, in the order of the names.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum CurbRule {
    Loading,
    Metered,
    NoParking,
    None,
    Permit,
    TimeLimited,
}

/// The names and numbers are not checked here.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedParking {
    /// Absent if prices are as usual.
    #[serde(
        default,
        deserialize_with = "not_null",
        skip_serializing_if = "Option::is_none"
    )]
    pub meter_rate_multiplier: Option<f64>,
    /// Absent if there are none.
    #[serde(
        default,
        deserialize_with = "not_null",
        skip_serializing_if = "Option::is_none"
    )]
    pub curb_regulation_overrides: Option<Vec<SavedCurbRule>>,
    pub facilities: Vec<SavedFacility>,
    pub reservations: Vec<SavedReservation>,
}

/// A rule for the kerb along a road cell.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedCurbRule {
    /// The cell as `x,y`.
    pub segment_id: String,
    pub regulation: CurbRule,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedFacility {
    pub id: String,
    /// The building it is for.
    pub destination_id: String,
    pub capacity: u64,
    pub occupied: u64,
    pub legal: bool,
    pub price_per_trip: f64,
    pub base_search_ticks: f64,
    pub curb_regulation: CurbRule,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedReservation {
    pub vehicle_id: String,
    pub facility_id: String,
    /// Absent until the vehicle arrives.
    #[serde(
        default,
        deserialize_with = "not_null",
        skip_serializing_if = "Option::is_none"
    )]
    pub release_tick: Option<u64>,
    /// How many places it takes. Absent if it is one.
    #[serde(default = "one", skip_serializing_if = "is_one")]
    pub spaces: u64,
}

fn one() -> u64 {
    1
}

fn is_one(count: &u64) -> bool {
    *count == 1
}
