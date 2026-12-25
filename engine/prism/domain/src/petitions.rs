//! What residents ask of the mayor, as saves have it: `petitions`, absent if none of its
//! parts is there.

use serde::{Deserialize, Serialize};

use crate::elections::Concern;

/// The numbers are not checked here.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedPetition {
    /// The service district, from 1.
    pub district: u32,
    pub about: Concern,
    pub signed: u64,
    /// How satisfied residents there have to be, from 0 to 1.
    pub target: f64,
    /// The tick by when the mayor has to answer, or has to be done.
    pub until: u64,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub is_promised: bool,
}

/// How a petition ended.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Ending {
    /// The mayor promised it and did it in time.
    Kept,
    Declined,
    /// The mayor did not answer.
    Ignored,
    /// The mayor promised it and did not do it in time.
    Broken,
}

/// Something that residents remember until the next election.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct SavedMemory {
    /// From 1.
    pub district: u32,
    pub about: Concern,
    pub tick: u64,
    pub ending: Ending,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
pub struct SavedPetitions {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub open: Option<SavedPetition>,
    /// Oldest first.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub remembered: Vec<SavedMemory>,
}
