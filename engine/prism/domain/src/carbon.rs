//! What the city emits and does about it, as saves have it: `carbon`, absent in a city
//! where nobody drove yet and that has no policy.

use serde::{Deserialize, Serialize};

/// The numbers are not checked here.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedCarbon {
    /// Traffic since the last settlement: vehicles on the road, added up each tick.
    pub traffic: f64,
    /// Which share of the power is clean. Absent if none.
    #[serde(default, skip_serializing_if = "is_nothing")]
    pub clean_share: f64,
    /// When the city joined the climate agreement. Absent if it did not.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub joined: Option<u64>,
    /// Absent before the first settlement.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_month: Option<SavedFootprint>,
    /// Whether the region buys power from wind and sun that nobody needs. Absent if not.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub sells_power: bool,
    /// Units of power that the region has not paid for yet. Absent if there are none.
    #[serde(default, skip_serializing_if = "is_nothing")]
    pub sold: f64,
}

/// Tonnes in a month.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Serialize)]
pub struct SavedFootprint {
    pub power: f64,
    pub driving: f64,
    /// Of heating plants. Absent if there is nothing.
    #[serde(default, skip_serializing_if = "is_nothing")]
    pub heating: f64,
}

fn is_nothing(value: &f64) -> bool {
    *value == 0.0
}
