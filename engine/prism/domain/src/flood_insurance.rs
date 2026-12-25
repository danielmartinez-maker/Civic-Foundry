//! Insurance against floods, as saves have it: `floodInsurance`, absent if there never was
//! any.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// How much of the damage an insurer repairs.
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Cover {
    #[default]
    None,
    Half,
    Full,
}

/// The numbers are not checked here.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedFloodInsurance {
    pub in_force: Cover,
    /// More cover, and the tick from which it counts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub coming: Option<SavedComingCover>,
    /// Whether it ended because the city did not pay its bills.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub lapsed: bool,
    /// What insurers still have to repair, in points of the condition of the structure,
    /// the systems and the exterior. By building.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub damage: BTreeMap<String, [f64; 3]>,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedComingCover {
    pub cover: Cover,
    pub tick: u64,
}
