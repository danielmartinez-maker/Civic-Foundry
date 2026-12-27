//! Deadlines for permits, as saves have them: `deadlines`, absent if the city has none and
//! owes nothing for them.

use serde::{Deserialize, Serialize};

/// The numbers are not checked here.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedDeadlines {
    /// Whether the city decides about new projects in half of the time.
    pub are_set: bool,
    /// What that cost since the treasury last paid.
    #[serde(default, skip_serializing_if = "is_nothing")]
    pub owed: f64,
}

fn is_nothing(dollars: &f64) -> bool {
    *dollars == 0.0
}
