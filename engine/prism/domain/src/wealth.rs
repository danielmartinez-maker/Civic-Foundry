//! How incomes and savings were spread in earlier years, as saves have it: `wealth`,
//! absent before the end of the first year.

use serde::{Deserialize, Serialize};

/// The numbers are not checked here.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedWealthYear {
    /// The tick at which the year ended.
    pub tick: u64,
    pub households: f64,
    /// How many of them were poor.
    pub poor: f64,
    /// From 0, if all have the same, to 1.
    pub income_gap: f64,
    pub savings_gap: f64,
}
