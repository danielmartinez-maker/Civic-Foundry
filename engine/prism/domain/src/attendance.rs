//! Who goes to school and what the city does for that, as saves have it: `attendance`,
//! absent until the end of the first month with pupils, and without meals and buses.

use serde::{Deserialize, Serialize};

/// The numbers are not checked here.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedAttendance {
    /// Whether the city pays for meals at schools.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub meals: bool,
    /// Whether the city runs school buses.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub buses: bool,
    /// Whether the city offers catch-up lessons.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub catch_up: bool,
    /// Whether actual high-school seat-equivalent preparation is tracked.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub preparation: bool,
    /// Share of a month of lessons actually recovered per enrolled pupil.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub recovered: f64,
    /// The share of the pupils who were at school on a usual day of the last month.
    pub present: f64,
    /// What meals and buses cost since the treasury last paid.
    pub owed: f64,
}

fn is_zero(value: &f64) -> bool {
    *value == 0.0
}
