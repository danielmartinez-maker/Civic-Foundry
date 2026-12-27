//! Counselors for people under stress, as saves have them: `counselors`, absent if the
//! city does not pay any and owes nothing for them.

use serde::{Deserialize, Serialize};

/// The numbers are not checked here.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedCounselors {
    /// Whether the city pays them.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub paid: bool,
    /// What they cost since the treasury last paid.
    #[serde(default, skip_serializing_if = "is_nothing")]
    pub owed: f64,
}

fn is_nothing(dollars: &f64) -> bool {
    *dollars == 0.0
}
