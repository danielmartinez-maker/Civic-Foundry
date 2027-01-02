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
    /// Whether players get their tools step by step, as the city grows.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub step_by_step: bool,
    /// What players took for goals. Absent if nothing.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rewards: Vec<SavedReward>,
    /// First successful month-end in the authored Market Street charter; absent otherwise.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub market_street_won_at: Option<u64>,
}

/// What a player can take for a goal that took a year.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Reward {
    /// From the region.
    Money,
    /// The tools of the next step before the city has grown to it.
    Tools,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Serialize)]
pub struct SavedReward {
    pub goal: Goal,
    pub reward: Reward,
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

/// The existing measured population or last monthly recurring balance.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ChallengeMetric {
    Residents,
    RecurringBalance,
}

/// One player-authored challenge, independent of historical and rewarded goals.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SavedChallenge {
    pub metric: ChallengeMetric,
    pub target: u32,
    pub months: u32,
    pub started_at: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub won_at: Option<u64>,
}
