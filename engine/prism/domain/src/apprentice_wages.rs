//! Higher wages for apprentices, as saves have them: `apprenticeWages`, absent if the city adds
//! nothing.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedApprenticeWages {
    pub are_raised: bool,
}
