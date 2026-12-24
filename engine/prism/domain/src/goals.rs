//! Goals of a city, as saves have them: `goals`, absent if none is reached or under way.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Goal {
    Village,
    Town,
    City,
    Metropolis,
    Budget,
    Work,
    Services,
    Health,
    Parks,
    Approval,
}

/// The numbers are not checked here.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedGoals {
    pub reached: Vec<SavedReached>,
    pub under_way: Vec<SavedUnderWay>,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Serialize)]
pub struct SavedReached {
    pub goal: Goal,
    pub tick: u64,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Serialize)]
pub struct SavedUnderWay {
    pub goal: Goal,
    /// How many months in a row the city was good enough.
    pub months: u32,
}
