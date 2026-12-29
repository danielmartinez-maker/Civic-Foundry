//! Residents as persons in households, as the game saves them since format 2.

use serde::{Deserialize, Serialize};

use crate::households::{Band, LifeEvents, Relocations, Tenure};

/// Everyone in the city.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedResidents {
    /// In the order of their numbers.
    pub households: Vec<SavedHousehold>,
    /// Numbers are never used again.
    pub next_household: u32,
    pub next_person: u32,
    /// People who are still to come, or to go if it is below zero, because households only
    /// move as a whole.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub flow: i64,
    /// Households that ever moved to the city.
    pub formed_households: u64,
    pub relocations: Relocations,
    pub events: LifeEvents,
    /// The tick of the last month of births and deaths. -1 before the first time.
    pub last_month_tick: i64,
    /// The tick when households last got and spent money. -1 before the first time.
    pub last_settled_tick: i64,
}

/// People who live together. Money is in cents.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedHousehold {
    #[serde(rename = "id")]
    pub number: u32,
    pub band: Band,
    /// Whether they rent or own their home, or would like to if they have none.
    pub tenure: Tenure,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub building_id: Option<String>,
    /// Only for those without a home.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lost: Option<SavedLoss>,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub savings: i64,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub debt: i64,
    pub people: Vec<SavedPerson>,
}

/// The home that a household lost.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedLoss {
    pub building_id: String,
    /// Whether they did not pay their rent there.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub evicted: bool,
}

/// A list in saves, because there are so many of them: number, tick of birth, education,
/// health, what they do, and since when.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedPerson(
    pub u32,
    pub i64,
    pub Education,
    /// From 0 to 100.
    pub u8,
    pub SavedOccupation,
    /// The tick when they began to work there, or to look for work.
    pub u64,
);

/// The highest that somebody finished.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Education {
    Basic,
    Secondary,
    Tertiary,
}

/// What somebody does all day. Who is too young or old to work does nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SavedOccupation {
    None,
    /// At a university, not at school.
    Studies,
    /// For the city.
    City,
    /// For the firm with this number.
    #[serde(untagged)]
    Firm(u64),
}

fn is_zero(value: &i64) -> bool {
    *value == 0
}
