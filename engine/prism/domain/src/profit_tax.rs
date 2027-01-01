//! What the city takes from the profits of firms, as saves have it: `profitTax`, absent
//! if there is no such tax.

use serde::{Deserialize, Serialize};

/// The numbers are not checked here.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedProfitTax {
    /// Share of the profit, from 0.
    pub rate: f64,
    /// Whether new firms pay nothing at first.
    pub spares_new: bool,
    /// Whether losses lower the tax on later profits. Absent if not.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub offsets_losses: bool,
    /// What the treasury has not got yet.
    pub collected: f64,
}
