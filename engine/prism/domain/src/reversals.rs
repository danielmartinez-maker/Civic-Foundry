//! Rules of the city that the mayor changed, as saves have them: `reversals`, absent as
//! long as all rules are as in a new city.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// Rules that people talk about.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Rule {
    MinimumWage,
    RentLimit,
    RentAssistance,
    Sentence,
    Filters,
    EmissionTax,
    ProfitTax,
    Subsidies,
    Meals,
    Vaccinations,
    Inspections,
    Auditors,
    Books,
    Pensions,
}

/// Rules are numbers, and 0 is what a new city has.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedReversals {
    /// The rules at the end of the last month that were not 0.
    pub known: BTreeMap<Rule, u16>,
    /// The changes of the last year, the oldest first.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub changes: Vec<SavedChange>,
}

/// A rule that was another one at the end of a month than at the end of the last.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedChange {
    /// The end of the month.
    pub tick: u64,
    pub rule: Rule,
    /// What it was before.
    pub from: u16,
    /// Whether it is what it was less than a year ago.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub reversal: bool,
    /// Whether a new council took the rule back, and not the mayor.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub by_council: bool,
}
