//! How many households moved to another income group, as saves have it: `mobility`, absent
//! before the first did.

use serde::{Deserialize, Serialize};

/// Households, which can be fractions. The numbers are not checked here.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedMoves {
    /// To higher incomes.
    pub risen: f64,
    /// To lower ones.
    pub fallen: f64,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedMobility {
    pub this_year: SavedMoves,
    /// Absent in the first year in which anyone could move.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_year: Option<SavedMoves>,
}
