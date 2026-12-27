//! What firms have to pay at least, as saves have it: `minimumWage`, absent if they can pay
//! what they want.

use serde::{Deserialize, Serialize};

/// How much more people with low incomes earn with their work than without the rule.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum MinimumWage {
    TenPercent,
    TwentyPercent,
    ThirtyPercent,
}
