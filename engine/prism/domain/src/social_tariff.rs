//! What households with low incomes pay for water and sewage, as saves have it:
//! `socialTariff`, absent if they pay as much as others.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum SocialTariff {
    /// The price of all homes.
    #[default]
    Full,
    Half,
    Free,
}

impl SocialTariff {
    pub fn is_full(&self) -> bool {
        *self == Self::Full
    }

    /// What they pay for each dollar that others pay.
    pub fn share(self) -> f64 {
        match self {
            Self::Full => 1.0,
            Self::Half => 0.5,
            Self::Free => 0.0,
        }
    }
}
