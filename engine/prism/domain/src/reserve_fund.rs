//! The reserve fund, as saves have it: `reserveFund`, absent if the city has none.

use serde::{Deserialize, Serialize};

/// The numbers are not checked here.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedReserveFund {
    /// How many months of costs it is meant to hold.
    pub months: u32,
    pub balance: f64,
}
