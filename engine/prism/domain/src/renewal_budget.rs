//! What the city may spend on renewals each month, as saves have it: `renewalBudget`, absent
//! if it spends nothing by itself.

use serde::{Deserialize, Serialize};

/// The numbers are not checked here.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedRenewalBudget {
    /// In dollars.
    pub monthly: u32,
    /// In the last month.
    pub spent: f64,
    /// How many buildings and fleets that was for.
    pub renewed: u32,
}
