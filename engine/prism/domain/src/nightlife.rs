//! Until when shops and bars may be open, as saves have it: `openingHours`, absent if it
//! is as usual.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum OpeningHours {
    /// Until the evening.
    #[default]
    Usual,
    /// Until midnight.
    Late,
    AllNight,
}

impl OpeningHours {
    pub fn is_usual(&self) -> bool {
        *self == Self::Usual
    }
}
