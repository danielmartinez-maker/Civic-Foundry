//! What the city pays to firms, as saves have it: `subsidies`, absent if there are none
//! and all is paid.

use serde::{Deserialize, Serialize};

/// Which firms get money.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Trade {
    #[default]
    All,
    Shops,
    Warehouses,
    Factories,
}

/// The numbers are not checked here.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedSubsidies {
    /// Share of the wages, from 0.
    pub share: f64,
    pub trade: Trade,
    /// What firms got and the treasury has not paid yet.
    pub owed: f64,
}
