//! Fire crews from other towns, as saves have them: `fireAid`, absent if none can come.

use serde::{Deserialize, Serialize};

/// Whether the calls exist is not checked here.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedFireAid {
    /// Whether other towns send crews to new fires.
    pub is_agreed: bool,
    /// The calls for fires that such crews fight now, in order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub calls: Vec<String>,
    /// To how many fires they came since the last end of a month.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub came: u32,
}

#[expect(
    clippy::trivially_copy_pass_by_ref,
    reason = "Serde passes a reference."
)]
fn is_zero(number: &u32) -> bool {
    *number == 0
}
