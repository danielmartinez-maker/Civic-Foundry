//! Residents who march against the mayor, as saves have it: `protests`, absent if none of
//! its parts is there.

use serde::{Deserialize, Serialize};

use crate::elections::Concern;

/// How a march or what came of it ended.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Outcome {
    /// The mayor did nothing until everyone went home.
    Waited,
    /// The police cleared the street.
    Cleared,
    /// The mayor talked with them, and they are happier since then.
    Kept,
    /// The mayor talked with them, and nothing got better.
    Broken,
}

/// The numbers are not checked here.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedMood {
    /// The service district, from 1.
    pub district: u32,
    /// How many months in a row most have been against the mayor.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub months: u32,
    /// Nobody there marches again before this tick.
    #[serde(default, skip_serializing_if = "is_never")]
    pub calm_until: u64,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
pub struct SavedMarch {
    /// From 1.
    pub district: u32,
    pub about: Concern,
    pub people: u64,
    /// The share of adults there who approved of the city when it began, from 0 to 1.
    pub approval: f64,
    /// The tick when they go home.
    pub until: u64,
}

/// What the mayor told people after a march.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
pub struct SavedTalks {
    /// From 1.
    pub district: u32,
    /// The share of adults who have to approve of the city, from 0 to 1.
    pub target: f64,
    pub until: u64,
}

/// Something that residents remember until the next election.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct SavedOutcome {
    /// From 1.
    pub district: u32,
    pub tick: u64,
    pub outcome: Outcome,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
pub struct SavedProtests {
    /// By district.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub moods: Vec<SavedMood>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub march: Option<SavedMarch>,
    /// By district.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub talks: Vec<SavedTalks>,
    /// Oldest first.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub remembered: Vec<SavedOutcome>,
}

fn is_zero(months: &u32) -> bool {
    *months == 0
}

fn is_never(tick: &u64) -> bool {
    *tick == 0
}
