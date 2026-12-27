//! What a city is known for, as saves have it: `specialties`, absent as long as it is known
//! for nothing and promotes no trade.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::economy::Sector;

/// Nothing is checked here.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
pub struct SavedSpecialties {
    /// How well a city knows a trade, up to 1. Trades with 0 are left out.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub known: BTreeMap<Sector, f64>,
    /// The trade that the city promotes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub promoted: Option<Sector>,
}
