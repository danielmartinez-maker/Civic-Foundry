//! Family doctors, as saves have them: `familyDoctors`, absent if nobody has one and the
//! city hires none and specialist referrals are off.

use serde::{Deserialize, Serialize};

/// The number is not checked here.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedFamilyDoctors {
    /// Whether the city pays for them.
    pub are_paid: bool,
    /// The share of residents who have one, from 0 to 1.
    pub share: f64,
    /// Whether enrolled patients may be referred straight to a hospital.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub specialist_referrals: bool,
}
