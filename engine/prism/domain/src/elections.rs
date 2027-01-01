//! Past elections, as saves have them: `elections`, oldest first. And `campaign`, the one
//! before the next election. `opponent` stands against the mayor in it, and `councilLeader`
//! won the last one.

use serde::{Deserialize, Serialize};

use crate::compat::city_save::ByZone;

/// The numbers are not checked here.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedElection {
    pub tick: u64,
    /// Adults who could vote.
    pub eligible: u64,
    pub votes_for: u64,
    pub votes_against: u64,
    /// An ineligible incumbent sits out. Totals compare the continuity candidate and challenger.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub open_seat: bool,
    /// The highest tax rates that the council allows after a defeat. Absent after a win.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tax_limit: Option<ByZone>,
}

/// What people judge a city by.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Concern {
    Work,
    Homes,
    Safety,
    Health,
    Schools,
    Waste,
    Supply,
    Travel,
    Parks,
    Taxes,
}

/// The mayor's campaign for the next election.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
pub struct SavedCampaign {
    /// When it began. Not checked here.
    pub tick: u64,
    pub topic: Concern,
}

/// Somebody who stands against the mayor in the next election, or leads the council since
/// the last one.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedOpponent {
    /// When that began. Not checked here.
    pub tick: u64,
    pub topic: Concern,
    /// How satisfied residents were with the topic then. Not checked here.
    pub satisfaction: f64,
    /// Whether the city got better at it since then.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub is_answered: bool,
}

/// The resident bond-question poll taken when elected councillors voted.
/// Seat counts and the outcome are derived from the last election and this poll.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SavedCouncilBondVote {
    pub tick: u64,
    pub eligible: u64,
    pub yes: u64,
    pub no: u64,
}
