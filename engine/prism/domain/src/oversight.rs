//! Fraud in city hall, as saves have it: `oversight`, absent if there never was any and the
//! city never paid auditors.

use serde::{Deserialize, Serialize};

/// An official who keeps a part of what the city pays. Nobody knows yet.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
pub struct SavedFraud {
    pub since: u64,
    /// The money that is gone.
    pub taken: f64,
}

/// A fraud that newspapers wrote about, until it is clear what happened.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
pub struct SavedScandal {
    pub since: u64,
    pub taken: f64,
    /// Whether the mayor said that nothing happened.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub denied: bool,
}

/// How a fraud ended.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum End {
    /// Auditors found it before newspapers did.
    Audited,
    /// The mayor admitted it.
    Admitted,
    /// Reporters found a proof.
    Proven,
    /// Nobody found a proof.
    Forgotten,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
pub struct SavedEnd {
    pub tick: u64,
    pub end: End,
    /// The money that the city got back.
    #[serde(default, skip_serializing_if = "is_nothing")]
    pub returned: f64,
    /// What those who took it still have, if the city knows them and did not go to court.
    #[serde(default, skip_serializing_if = "is_nothing")]
    pub missing: f64,
}

/// The city is in court against those who took money.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
pub struct SavedTrial {
    pub since: u64,
    /// What it wants back.
    pub claim: f64,
}

/// How a trial ended.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
pub struct SavedJudgment {
    pub tick: u64,
    /// The money that the city got back. Nothing if it lost.
    #[serde(default, skip_serializing_if = "is_nothing")]
    pub returned: f64,
}

/// The numbers are not checked here.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SavedOversight {
    /// Whether the city pays auditors.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub auditors: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fraud: Option<SavedFraud>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub scandal: Option<SavedScandal>,
    /// How the last one ended.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last: Option<SavedEnd>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub trial: Option<SavedTrial>,
    /// How the last trial ended.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub judgment: Option<SavedJudgment>,
    /// The share of voters who turned against the mayor for it.
    #[serde(skip_serializing_if = "is_nothing")]
    pub distrust: f64,
}

fn is_nothing(value: &f64) -> bool {
    *value == 0.0
}
