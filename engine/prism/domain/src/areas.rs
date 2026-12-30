//! Areas with rules of their own, as saves have them: `areas`, absent if players drew none.

use serde::{Deserialize, Serialize};

/// How large buildings can be at most in an area.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Limit {
    /// Houses and small shops.
    Small,
    /// Rows of houses and blocks.
    Medium,
}

/// What an area does differently from the rest of the city.
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AreaRules {
    /// How much more taxes are than elsewhere, in percent. Below zero if they are lower.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub taxes: i32,
    /// Absent if buildings can be as large as elsewhere.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<Limit>,
}

fn is_zero(number: &i32) -> bool {
    *number == 0
}

/// The number, the rules and the cells are not checked here.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedArea {
    pub number: u32,
    #[serde(flatten)]
    pub rules: AreaRules,
    /// Counted row by row, in order.
    pub cells: Vec<usize>,
}
