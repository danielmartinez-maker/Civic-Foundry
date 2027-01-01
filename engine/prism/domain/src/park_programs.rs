//! Sports and classes in parks, as saves have them: `parkPrograms`, absent if the city offers
//! none.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedParkPrograms {
    pub are_offered: bool,
}
