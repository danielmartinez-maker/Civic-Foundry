//! What happened in a city and when, as saves have it: `chronicle`, absent if nothing did.

use serde::{Deserialize, Serialize};

/// Something worth writing down. The order is that in which it is told if it all happens
/// at once.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "camelCase", tag = "what")]
pub enum Happening {
    /// The city had so many residents for the first time.
    Residents {
        people: u32,
    },
    ElectionWon,
    ElectionLost,
    OpenSeatContinuity,
    OpenSeatChange,
    /// Residents voted for what the mayor asked.
    VotePassed,
    VoteFailed,
    Storm,
    Flood,
    Drought,
    Earthquake,
    /// The city could not pay its bills for months.
    Emergency,
    /// It did not pay its bonds back.
    BondsUnpaid,
    // The first of each of these.
    Transit,
    Library,
    Hotel,
    Shelter,
    CityHomes,
    College,
    Stadium,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct SavedEvent {
    pub tick: u64,
    #[serde(flatten)]
    pub happening: Happening,
}

/// Something that a player wrote.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct SavedNote {
    pub tick: u64,
    pub text: String,
}

/// How the city was at the end of a year.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedYear {
    pub tick: u64,
    pub people: u32,
    pub jobs: u32,
    /// In dollars. Below 0 if the city owes more.
    pub cash: f64,
    /// The share of adults who approve of the mayor. Absent if nobody lives there.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub approval: Option<f64>,
}

/// The numbers are not checked here.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedChronicle {
    /// The oldest first.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub events: Vec<SavedEvent>,
    /// The oldest first.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub years: Vec<SavedYear>,
    /// The oldest first, and those of the same tick in the order in which they were written.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub notes: Vec<SavedNote>,
}
