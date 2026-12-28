//! Loans of firms that the city vouches for, as saves have them: `loanGuarantees`, absent
//! if it vouches for none.

use serde::{Deserialize, Serialize};

/// Whether the firms exist is not checked here.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedLoanGuarantees {
    /// Whether the city vouches for the loans of new firms.
    pub is_offered: bool,
    /// In the order of the numbers of the firms.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub loans: Vec<SavedLoanGuarantee>,
    /// What banks ask for loans of firms that failed since the last end of a month.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub owed: f64,
    /// What the city paid banks so far.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub paid: f64,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedLoanGuarantee {
    /// The number in the name of the firm.
    pub firm: u64,
    /// How many eighths of its first loan the city still vouches for.
    pub parts: u32,
}

#[expect(
    clippy::trivially_copy_pass_by_ref,
    reason = "Serde passes a reference."
)]
fn is_zero(number: &f64) -> bool {
    *number == 0.0
}
