//! Who travels and how, as saves have it: `tripGeneration`, `crossings` and parts of
//! `transit.mobility`.

use serde::{Deserialize, Serialize};

use crate::compat::city_save::SavedPurpose;

/// The chosen cost of those who found no way to travel.
const NO_COST: f64 = -1.0;

/// The numbers are not checked here.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedTravel {
    pub trip_generation: SavedTripGeneration,
    #[serde(flatten)]
    pub choices: SavedChoices,
    /// Absent from saves older than V30.
    pub crossings: Option<Vec<SavedCrossing>>,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedTripGeneration {
    pub rng_state: u32,
    pub next_trip_id: u64,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedChoices {
    /// The last ones, oldest first.
    pub decisions: Vec<SavedDecision>,
    pub crowding_penalty_ticks: f64,
    /// What the city has paid and got for transit so far.
    pub fiscal_operating_cursor: f64,
    pub fiscal_fare_cursor: f64,
}

/// How people on a trip travel.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedDecision {
    pub mode: TravelMode,
    pub traveler_weight: f64,
    pub purpose: SavedPurpose,
    #[serde(with = "cost", default = "cost::infinite")]
    pub chosen_cost: f64,
    pub expected_wait_ticks: f64,
}

/// In the order in which choices are noted.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum TravelMode {
    Car,
    Transit,
    Walk,
    Cycle,
    Unmet,
}

/// When people on foot or by bicycle cross a street.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct SavedCrossing {
    pub node: String,
    pub start: u64,
    pub end: u64,
}

mod cost {
    use serde::{Deserialize, Deserializer, Serializer};

    use super::NO_COST;

    pub fn infinite() -> f64 {
        f64::INFINITY
    }

    pub fn serialize<S: Serializer>(cost: &f64, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_f64(if cost.is_finite() { *cost } else { NO_COST })
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<f64, D::Error> {
        let cost = Option::deserialize(deserializer)?;
        Ok(cost
            .filter(|&cost| cost != NO_COST)
            .unwrap_or(f64::INFINITY))
    }
}
