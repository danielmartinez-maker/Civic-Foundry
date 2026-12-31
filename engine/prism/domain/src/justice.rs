//! What follows for people whom the police caught, as saves have it: `justice`, absent as
//! long as everyone gets away with a warning.

use serde::{Deserialize, Serialize};

/// What the city does with those who are caught from now on.
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Sentence {
    #[default]
    Warning,
    Prison,
    Training,
}

/// Staffing for criminal hearings. Direct retains immediate sentencing for new referrals.
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Bench {
    #[default]
    Direct,
    One,
    Two,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SavedCourt {
    pub bench: Bench,
    /// Open police referrals in half-person units, prison first and training second.
    pub waiting: [u16; 2],
}
impl SavedCourt {
    fn unused(&self) -> bool {
        *self == Self::default()
    }
}

/// Numbers of people, and dollars. They are not checked here.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedJustice {
    pub sentence: Sentence,
    #[serde(default, skip_serializing_if = "SavedCourt::unused")]
    pub court: SavedCourt,
    /// In prison now.
    pub held: f64,
    /// At work and in training now.
    pub trained: f64,
    /// Those who found a better life after training.
    pub settled: f64,
    /// Those who came out of prison worse than before.
    pub bitter: f64,
    /// What prison and training cost since the treasury last paid.
    pub owed: f64,
}
