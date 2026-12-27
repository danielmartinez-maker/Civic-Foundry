//! Groups of neighbors, as saves have them: `community`, absent if the city never helped any
//! or all have ended.

use serde::{Deserialize, Serialize};

/// What the city gives them.
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Support {
    #[default]
    None,
    Rooms,
    Staff,
}

impl Support {
    fn is_none(&self) -> bool {
        *self == Self::None
    }
}

/// The numbers are not checked here.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Serialize)]
pub struct SavedCommunity {
    #[serde(default, skip_serializing_if = "Support::is_none")]
    pub support: Support,
    /// The share of residents who are in a group, from 0 to 1.
    pub members: f64,
}
