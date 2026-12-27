//! Public hearings before private building, as saves have them: `hearings`, absent if the
//! city holds none and owes nothing for them.

use serde::{Deserialize, Serialize};

/// The numbers are not checked here.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedHearings {
    /// The tick since which the city asks the neighbors, if it does.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub since: Option<u64>,
    /// What they cost since the treasury last paid.
    #[serde(default, skip_serializing_if = "is_nothing")]
    pub owed: f64,
}

fn is_nothing(dollars: &f64) -> bool {
    *dollars == 0.0
}
