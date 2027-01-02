//! Residents as persons in households, as the game saves them since format 2.

use serde::{Deserialize, Serialize};

use crate::households::{Band, HouseholdKind, LifeEvents, Relocations, Tenure};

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
    /// Absent if it says no more than what everyone has.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub books: Option<SavedBooks>,
    /// The last months, the oldest first. Absent before the first one ended.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub months: Vec<SavedHouseholdMonth>,
    /// Whether to record household-type stocks at future month ends.
    #[serde(default, skip_serializing_if = "is_false")]
    pub record_household_kind_history: bool,
}

/// How everyone in the city was at the end of a month, with or without a home. Money is in
/// cents.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedHouseholdMonth {
    /// When it ended.
    pub tick: u64,
    pub people: u32,
    pub households: u32,
    pub employed: u32,
    /// Those who look for work.
    pub unemployed: u32,
    /// What all households got and paid in this month.
    pub income: i64,
    pub spending: i64,
    pub savings: i64,
    pub debt: i64,
    /// Present only if the types were actually recorded at this month's end.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by_kind: Option<Box<[SavedHouseholdKindMonth; 7]>>,
}

/// Observed stocks and labor counts, not household-type income or expenditure flows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedHouseholdKindMonth {
    pub kind: HouseholdKind,
    pub people: u32,
    pub households: u32,
    pub employed: u32,
    pub unemployed: u32,
    pub savings: i64,
    pub debt: i64,
}

/// What households got and paid in a month, in cents.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Month {
    pub wages: i64,
    /// Pensions, grants and help for people without work.
    pub support: i64,
    /// What families got for their children.
    pub allowance: i64,
    pub living: i64,
    /// To landlords.
    pub rent: i64,
    /// To the city, for its own homes.
    pub public_rent: i64,
    /// What owners paid for their homes.
    pub homes: i64,
    /// Debts that nobody will pay back.
    pub written_off: i64,
    /// What landlords got from the city and the country for people with low incomes.
    pub rent_aid: i64,
    pub bankruptcies: u32,
}

impl Month {
    /// Adds what others pay and get.
    pub fn include(&mut self, other: &Self) {
        self.wages += other.wages;
        self.support += other.support;
        self.allowance += other.allowance;
        self.living += other.living;
        self.rent += other.rent;
        self.public_rent += other.public_rent;
        self.homes += other.homes;
        self.written_off += other.written_off;
        self.rent_aid += other.rent_aid;
        self.bankruptcies += other.bankruptcies;
    }
}

/// Where the money of households comes from and goes to, in cents. It is checked where it is
/// loaded.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedBooks {
    /// Households, employers, funds, the city, landlords, banks, shops and other towns.
    /// They add up to zero.
    pub balances: [i64; 8],
    /// The last month.
    pub month: Month,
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
    /// Optional measured school preparation by resident person number.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub preparation: Vec<SavedPreparation>,
}

/// The observed monthly sample and its earned milli-seat-months.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedPreparation {
    pub person: u32,
    pub months: u8,
    pub earned: u16,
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

fn is_false(value: &bool) -> bool {
    !*value
}

fn is_zero(value: &i64) -> bool {
    *value == 0
}
