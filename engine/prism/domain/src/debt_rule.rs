//! The rule on debt of a city, as saves have it: `debtRule`, absent if there never was one or
//! lenders have forgotten it.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedDebtRule {
    pub is_kept: bool,
    /// How many months lenders still remember that the city gave it up.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub doubt: u32,
}

fn is_zero(months: &u32) -> bool {
    *months == 0
}
