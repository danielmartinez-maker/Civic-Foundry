//! Trees along streets, as saves have them: `streetTrees`, absent if there are none and
//! the city plants none.

use serde::{Deserialize, Serialize};

/// The number is not checked here.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedStreetTrees {
    /// Whether the city plants them and cares for them.
    pub are_planted: bool,
    /// How far they are, from 0 to 1, where all streets have big trees.
    pub grown: f64,
}
