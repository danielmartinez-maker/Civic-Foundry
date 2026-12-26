//! Residents, their homes and their households, as the game saves them.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// How much people earn, in the order the game goes through them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Band {
    Lower,
    Middle,
    Upper,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Tenure {
    Renter,
    Owner,
}

/// In the order of the game's names for them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HouseholdKind {
    Couple,
    Family,
    SeniorCouple,
    SeniorSingle,
    Single,
    SingleParent,
    YoungSingle,
}

/// Where residents live. In saves since V7, though some lack it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SavedHousing {
    pub allocations: Vec<SavedPlacement>,
    pub unplaced: Vec<SavedUnplaced>,
    pub totals: Relocations,
}

/// Residents who live in a building.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedPlacement {
    pub building_id: String,
    pub band: Band,
    pub tenure: Tenure,
    pub residents: f64,
}

/// Residents without a home.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedUnplaced {
    pub band: Band,
    pub tenure_preference: Tenure,
    pub residents: f64,
    /// Whether they lost their home because its building went away.
    pub displaced: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub displaced_from_building_id: Option<String>,
    /// Whether they did not pay their rent there.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub evicted: bool,
}

/// Residents who ever did this, each time they did.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Relocations {
    #[serde(rename = "movedResidents")]
    pub moved: f64,
    #[serde(rename = "displacedResidents")]
    pub displaced: f64,
    #[serde(rename = "rehousedDisplacedResidents")]
    pub rehoused: f64,
    #[serde(rename = "failedSearchResidents")]
    pub failed: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedHouseholds {
    pub cohorts: Vec<SavedCohort>,
    /// Households that ever moved to the city.
    pub formed_households: f64,
    /// -1 before the first time.
    pub last_settled_tick: i64,
    /// What those have who lost their home because of their rent, by how much they earn.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub evicted: BTreeMap<Band, SavedEvicted>,
}

/// People who lost their home because of their rent. Money is in cents for each of them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SavedEvicted {
    pub people: f64,
    pub savings: f64,
    pub debt: f64,
}

/// Households of one kind in a building. Money is in cents for each household.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedCohort {
    pub building_id: String,
    pub band: Band,
    pub tenure: Tenure,
    #[serde(rename = "type")]
    pub kind: HouseholdKind,
    pub households: f64,
    pub savings: f64,
    pub debt: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedLifeCycle {
    /// Part of a birth or death that is still to come.
    pub carried_births: f64,
    pub carried_deaths: f64,
    pub totals: LifeEvents,
    /// -1 before the first time.
    pub last_month_tick: i64,
}

/// How many people ever did this.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LifeEvents {
    pub births: f64,
    pub deaths: f64,
    pub graduations: f64,
    pub came_of_age: f64,
    pub retirements: f64,
    pub left_home: f64,
}
