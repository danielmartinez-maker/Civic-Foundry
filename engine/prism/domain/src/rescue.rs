//! Cities that cannot pay their bills, as saves have them: `rescue`, absent if a city paid
//! all of the last ones, owes the region nothing and always paid its bonds.

use serde::{Deserialize, Serialize};

/// The numbers are not checked here.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedRescue {
    /// How many settlements in a row the city could not pay in full.
    pub short_months: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub loan: Option<SavedRescueLoan>,
    /// The tick at which the city last did not pay its bonds back.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub defaulted: Option<u64>,
}

/// What the region wants until it has its money back.
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Condition {
    /// Higher taxes.
    #[default]
    Taxes,
    /// Less money for services.
    Services,
}

impl Condition {
    fn is_taxes(&self) -> bool {
        *self == Self::Taxes
    }
}

/// Money from the region.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedRescueLoan {
    /// All that the city got, in dollars.
    pub granted: f64,
    pub owed: f64,
    /// The tick at which the city got money the last time.
    pub since: u64,
    /// Absent for higher taxes.
    #[serde(default, skip_serializing_if = "Condition::is_taxes")]
    pub condition: Condition,
}
