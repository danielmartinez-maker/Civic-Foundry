//! People who left the city because of stress, as saves have them: `leaving`, absent if
//! nobody left in the last year and no building is in danger of it.

use serde::{Deserialize, Serialize};

/// Something that puts households under stress.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Strain {
    /// Little is left after paying for the home.
    Money,
    /// They owe for their home.
    Debt,
    /// Many look for work.
    Work,
    /// It is hard to get around.
    Travel,
    /// Help, doctors or schools are missing.
    Services,
    /// Power or water fail.
    Supply,
    /// Streets nearby are loud.
    Noise,
    /// The air is dirty.
    Air,
}

/// A building in which most households are under stress.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedStrained {
    pub cell: usize,
    /// For how many months in a row.
    pub months: u32,
}

/// People who left in a month.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedLeft {
    pub tick: u64,
    pub people: u32,
    /// What weighed on them most.
    pub cause: Strain,
}

/// The numbers are not checked here.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedLeaving {
    /// Sorted by cell.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub buildings: Vec<SavedStrained>,
    /// The part of a person who will leave next.
    #[serde(default, skip_serializing_if = "is_nobody")]
    pub due: f64,
    /// In the last year, the oldest first.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub left: Vec<SavedLeft>,
    #[serde(default, skip_serializing_if = "is_false")]
    pub stress_relocation: bool,
}

fn is_nobody(people: &f64) -> bool {
    *people == 0.0
}

fn is_false(value: &bool) -> bool {
    !*value
}
