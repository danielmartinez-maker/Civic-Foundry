//! The radio station of the city, as saves have it: `cityRadio`, absent if there is none.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedCityRadio {
    pub is_on_air: bool,
}
