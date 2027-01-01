//! Advertising for the city, as saves have it: `advertising`, absent if the city never
//! paid for any or everybody has forgotten it.

use serde::{Deserialize, Serialize};

/// Where the city advertises.
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Reach {
    #[default]
    None,
    Region,
    Country,
}

impl Reach {
    fn is_none(&self) -> bool {
        *self == Self::None
    }
}

/// Who should hear of the city.
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Audience {
    #[default]
    Visitors,
    /// Those who look for a home.
    Residents,
}

impl Audience {
    fn is_usual(&self) -> bool {
        *self == Self::default()
    }
}

/// The numbers are not checked here.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Serialize)]
pub struct SavedAdvertising {
    #[serde(default, skip_serializing_if = "Reach::is_none")]
    pub reach: Reach,
    /// The share of people outside who have heard of the city, from 0 to 1.
    pub heard: f64,
    #[serde(default, skip_serializing_if = "Audience::is_usual")]
    pub audience: Audience,
}
