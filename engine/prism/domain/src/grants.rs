//! Grants from the region, as saves have them: `grants`, absent if none of its parts is there.

use serde::{Deserialize, Serialize};

/// What the region pays for.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Project {
    Work,
    Services,
    Health,
    Parks,
}

/// What the mayor asked the region for.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Ask {
    /// More money, for more.
    Money,
    /// More time, for less money.
    Time,
}

/// The numbers are not checked here.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
pub struct SavedGrant {
    pub project: Project,
    /// The share from 0 to 1 that the city has to reach.
    pub target: f64,
    /// All that the region pays.
    pub amount: f64,
    /// The tick when an offer ends, or by when the city has to be done.
    pub until: u64,
    /// Absent if it is the first offer of the region.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub asked: Option<Ask>,
}

/// How the last grant that the mayor accepted ended.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedGrantResult {
    pub project: Project,
    pub tick: u64,
    pub is_done: bool,
}

/// At most one of the first three is there. The numbers are not checked here.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Serialize)]
pub struct SavedGrants {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offer: Option<SavedGrant>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub accepted: Option<SavedGrant>,
    /// Dollars that the city still has to pay back.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owed: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last: Option<SavedGrantResult>,
}
