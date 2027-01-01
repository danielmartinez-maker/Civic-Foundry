//! What the mayor asked voters since the last election, as saves have it: `referendums`,
//! oldest first.

use serde::{Deserialize, Serialize};

/// What the council forbids after a defeat, and voters can allow again.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Question {
    /// New bonds.
    Bonds,
    /// Tax rates that are up to so many percentage points above the limit of the council.
    Taxes { points: u32 },
}

/// The numbers are not checked here.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedReferendum {
    /// When the mayor called it.
    pub tick: u64,
    pub question: Question,
    /// Whether the mayor spoke for a yes. Absent if not.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub campaign: bool,
    /// Absent until residents have voted.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub result: Option<SavedVote>,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedVote {
    /// Adults who could vote.
    pub eligible: u64,
    pub yes: u64,
    pub no: u64,
}
