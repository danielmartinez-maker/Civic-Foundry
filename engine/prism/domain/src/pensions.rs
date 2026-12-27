//! Pensions of those who work for the city, as saves have them: `pensions`, absent if the
//! city never promised any.

use serde::{Deserialize, Serialize};

/// How much of what staff earn in a month the city sets aside.
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum SetAside {
    #[default]
    Nothing,
    Half,
    All,
}

/// Amounts are in dollars. They are not checked here.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedPensions {
    /// Whether staff earn pensions now.
    pub promised: bool,
    pub set_aside: SetAside,
    /// What staff have earned and the city still has to pay.
    pub owed: f64,
    pub fund: f64,
}
