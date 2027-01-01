//! Money for culture and what grows from it, as saves have them: `culture`, absent if there
//! is neither.

use serde::{Deserialize, Serialize};

/// How much the city pays for.
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Funding {
    #[default]
    None,
    Some,
    Generous,
}

impl Funding {
    fn is_none(&self) -> bool {
        *self == Self::None
    }
}

/// When a city holds its month of culture each year.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum CultureMonth {
    Spring,
    Summer,
    Autumn,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
pub struct SavedTraditions {
    /// The first district is 1. Not checked here.
    pub district: u32,
    /// Above 0 and up to 1. Not checked here.
    pub strength: f64,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedCulture {
    #[serde(default, skip_serializing_if = "Funding::is_none")]
    pub funding: Funding,
    /// By district.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub traditions: Vec<SavedTraditions>,
    /// Absent if there is none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub month: Option<CultureMonth>,
}
