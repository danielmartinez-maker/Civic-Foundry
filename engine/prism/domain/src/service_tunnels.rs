//! Tunnels for crews below power stations and water plants, as saves have them:
//! `serviceTunnels`, absent if there never were any.

use serde::{Deserialize, Serialize};

/// The share is not checked here.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedServiceTunnels {
    /// Whether the city digs them and looks after them.
    pub are_kept: bool,
    /// How much of them is ready.
    pub dug: f64,
}
