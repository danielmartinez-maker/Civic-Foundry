//! Newspapers, as saves have them: `press`, absent if there was no issue yet and the city
//! does not publish its books.

use serde::{Deserialize, Serialize};

use crate::elections::Concern;

/// Something that happened in the city.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Event {
    Elected,
    Defeated,
    OpenSeatContinuity,
    OpenSeatChange,
    /// Somebody took money of the city.
    Fraud,
    /// A disaster hurt many people.
    Hurt,
    Earthquake,
    Flood,
    Storm,
    HeatWave,
    Drought,
    Flu,
    Protest,
    /// Somebody stands against the mayor.
    Opponent,
    /// The mayor went back to an old rule.
    Reversal,
    Growth,
    Decline,
}

/// Trouble that reporters find.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Trouble {
    /// The city did not pay all its bills.
    Bills,
    /// Power stations or water plants are worn out.
    Plants,
    /// People sleep on the street.
    Homeless,
    /// Waste is not collected.
    Waste,
}

/// What a paper writes about most. The number is not checked here.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
pub struct SavedLead {
    pub about: Concern,
    /// How satisfied residents were with it, from 0 to 1.
    pub satisfaction: f64,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedReport {
    pub trouble: Trouble,
    /// Whether the city published its books at that time.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub was_public: bool,
}

/// What both papers wrote in a month. The numbers are not checked here.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
pub struct SavedIssue {
    pub tick: u64,
    pub residents: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub courier: Option<SavedLead>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ledger: Option<SavedLead>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub event: Option<Event>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub report: Option<SavedReport>,
}

/// The numbers are not checked here.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedPress {
    /// Oldest first.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub issues: Vec<SavedIssue>,
    /// The tick since which the city publishes its books.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub public_since: Option<u64>,
}
