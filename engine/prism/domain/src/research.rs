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
}

fn no_patents(patents: &[Option<u64>; 3]) -> bool {
    patents.iter().all(Option::is_none)
}
