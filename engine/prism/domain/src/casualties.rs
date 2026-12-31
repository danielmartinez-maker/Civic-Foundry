//! Emergencies of the last disaster, as saves have them: `casualties`, absent if none
//! caused any yet.

use serde::{Deserialize, Serialize};

/// What hurt people.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Disaster {
    Earthquake,
    Storm,
    Flood,
}

/// The names are not checked here.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct SavedCasualties {
    pub cause: Disaster,
    /// When the first emergency was.
    pub since: u64,
    /// The names of the emergencies for people who were hurt, in their order.
    pub hurt: Vec<String>,
    /// The same for fires.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fires: Vec<String>,
}
