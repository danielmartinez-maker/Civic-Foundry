//! Rebuilding after disasters, as saves have it: `reconstruction`, absent if nothing is
//! damaged, planned or stronger than usual.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

/// Whose buildings crews repair first.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum First {
    Homes,
    Firms,
}

/// The numbers are not checked here.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SavedReconstruction {
    /// Absent if the city repairs nothing.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub first: Option<First>,
    /// Whether what is repaired gets stronger than before.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub stronger: bool,
    /// Whether the region pays a part.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub aided: bool,
    /// What floods took and no insurer repairs, in points of the condition of the
    /// structure, the systems and the exterior. By building.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub damage: BTreeMap<String, [f64; 3]>,
    /// Site-specific approvals to strengthen on repair completion, by building and quoted cap in dollars.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub site_orders: Vec<(String, f64)>,
    /// Buildings that are stronger already.
    #[serde(skip_serializing_if = "BTreeSet::is_empty")]
    pub strengthened: BTreeSet<String>,
    /// What the city owes the crews, in dollars.
    pub owed: f64,
    /// Whether crews also make buildings stronger that nothing damaged.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub prepares: bool,
    /// The tick from which on new buildings have to be stronger. Absent if they do not.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub strict_since: Option<u64>,
    /// Cells of building sites that began under the code of a policy area.
    #[serde(skip_serializing_if = "BTreeSet::is_empty")]
    pub strong_sites: BTreeSet<usize>,
}
