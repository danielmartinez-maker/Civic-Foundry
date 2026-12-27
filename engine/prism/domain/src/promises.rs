//! What the mayor promised before an election, as saves have it: `promise`, absent if
//! there is none.

use serde::{Deserialize, Serialize};

use crate::elections::Concern;

/// The numbers are not checked here.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedPromise {
    /// When the mayor gave it.
    pub tick: u64,
    /// What will become better.
    pub topic: Concern,
    /// How satisfied residents were with it then, from 0 to 1.
    pub satisfaction: f64,
    /// Whether they were satisfied enough at the end of the last month.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub is_kept: bool,
}
