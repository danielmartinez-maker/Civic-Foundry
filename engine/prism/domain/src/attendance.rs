//! Who goes to school and what the city does for that, as saves have it: `attendance`,
//! absent until the end of the first month with pupils, and without meals.

use serde::{Deserialize, Serialize};

/// The numbers are not checked here.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedAttendance {
    /// Whether the city pays for meals at schools.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub meals: bool,
    /// The share of the pupils who were at school on a usual day of the last month.
    pub present: f64,
    /// What meals cost since the treasury last paid.
    pub owed: f64,
}
