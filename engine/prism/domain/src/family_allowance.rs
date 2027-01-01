//! Money for families with children, as saves have it: `familyAllowance`, absent if there
//! is none and nothing is owed.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Allowance {
    #[default]
    None,
    Small,
    Large,
}

/// Who gets it.
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Families {
    #[default]
    All,
    /// Those with low incomes.
    Poor,
}

/// The number is not checked here.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedFamilyAllowance {
    pub allowance: Allowance,
    /// What families got and the treasury has not paid yet.
    #[serde(default, skip_serializing_if = "is_nothing")]
    pub owed: f64,
    #[serde(default, skip_serializing_if = "are_all")]
    pub families: Families,
}

fn are_all(families: &Families) -> bool {
    *families == Families::All
}

fn is_nothing(dollars: &f64) -> bool {
    *dollars == 0.0
}
