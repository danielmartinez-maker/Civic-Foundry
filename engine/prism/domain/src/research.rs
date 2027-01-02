//! Research at the college, as saves have it: `research`, absent if nobody ever did any.

use serde::{Deserialize, Serialize};

/// How much the city pays for.
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Effort {
    #[default]
    None,
    /// A few researchers.
    Small,
    Large,
    /// As much as the college has room for.
    Leading,
}

impl Effort {
    fn is_none(&self) -> bool {
        *self == Self::None
    }
}

/// Historical anonymous case review; never a reference to a living facility or patient.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ClinicalStudy {
    pub tick: u64,
    pub cases: u64,
}

/// Historical private research payment; no live firm reference is retained.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PrivateContract {
    pub tick: u64,
    pub staff: u32,
    pub fee_cents: i64,
}

/// The numbers are not checked here.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedResearch {
    #[serde(default, skip_serializing_if = "Effort::is_none")]
    pub effort: Effort,
    /// From 0 to 1.
    pub knowledge: f64,
    /// Filing ticks, in milestone order. No records are saved at the default.
    #[serde(default, skip_serializing_if = "no_patents")]
    pub patents: [Option<u64>; 3],
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "crate::compat::city_save::not_null"
    )]
    pub clinical_study: Option<ClinicalStudy>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "crate::compat::city_save::not_null"
    )]
    pub private_contract: Option<PrivateContract>,
}

fn no_patents(patents: &[Option<u64>; 3]) -> bool {
    patents.iter().all(Option::is_none)
}
