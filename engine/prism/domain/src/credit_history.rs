//! How far lenders trust the city, as saves have it: `creditHistory`, absent as long as
//! they know nothing about it.

use serde::{Deserialize, Serialize};

/// The numbers are not checked here.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedCreditHistory {
    /// From -1 to 1. 0 is a city that nobody knows.
    pub trust: f64,
    /// How many months in a row the city paid all its bills.
    pub paid_months: u32,
}
