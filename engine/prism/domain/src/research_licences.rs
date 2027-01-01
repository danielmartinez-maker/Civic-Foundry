//! What firms elsewhere pay for the research of a city, as saves have it: `researchLicences`,
//! absent if the city never sold any.

use serde::{Deserialize, Serialize};

/// The number is not checked here.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedResearchLicences {
    pub are_sold: bool,
    /// What the city got for the last month, in dollars.
    #[serde(default)]
    pub earned: f64,
}
