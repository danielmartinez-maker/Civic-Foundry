//! Help with debts of households, as saves have it: `debtAdvice`, absent if the city offers
//! none and owes nothing for it.

use serde::{Deserialize, Serialize};

/// The number is not checked here.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedDebtAdvice {
    pub is_offered: bool,
    /// What the treasury has not paid yet, in dollars.
    #[serde(default)]
    pub owed: f64,
}
