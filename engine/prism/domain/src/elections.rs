//! Past elections, as saves have them: `elections`, oldest first.

use serde::{Deserialize, Serialize};

use crate::compat::city_save::ByZone;

/// The numbers are not checked here.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedElection {
    pub tick: u64,
    /// Adults who could vote.
    pub eligible: u64,
    pub votes_for: u64,
    pub votes_against: u64,
    /// The highest tax rates that the council allows after a defeat. Absent after a win.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tax_limit: Option<ByZone>,
}
