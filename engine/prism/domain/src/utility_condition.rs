//! How worn power stations and water plants are, as saves have it: `utilityCondition`,
//! which only names those that are not as good as new.

use serde::{Deserialize, Serialize};

/// The numbers and names are not checked here.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedUtilityCondition {
    pub facility_id: String,
    /// In percent.
    pub condition: f64,
    /// When the crew is done. Absent if it is not broken down.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub repaired_tick: Option<u64>,
}
