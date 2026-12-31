//! Rules for evictions, as saves have them: `evictions`, absent if owners cannot evict
//! anyone.

use serde::{Deserialize, Serialize};

/// When owners can go to court about a household that does not pay its rent.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Rule {
    /// Once it owes three months of rent.
    ThreeMonths,
    /// Once it owes six.
    SixMonths,
}

/// The numbers are not checked here.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedEvictions {
    pub rule: Rule,
    /// The first tick at which courts can decide.
    pub from: u64,
    /// How many people lost their home in the last month.
    #[serde(default, skip_serializing_if = "is_nobody")]
    pub evicted: f64,
}

fn is_nobody(people: &f64) -> bool {
    *people == 0.0
}
