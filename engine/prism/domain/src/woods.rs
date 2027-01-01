//! The forests on the land of a city, as saves have them: `woods`, absent if nobody cuts wood and
//! all has grown back.

use serde::{Deserialize, Serialize};

/// How much wood is cut.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Cutting {
    #[default]
    None,
    Careful,
    Heavy,
}

/// The numbers are not checked here.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedWoods {
    pub cutting: Cutting,
    /// The share of the trees that stand.
    pub stock: f64,
    /// What the city got for the last month, in dollars.
    #[serde(default)]
    pub earned: f64,
}
