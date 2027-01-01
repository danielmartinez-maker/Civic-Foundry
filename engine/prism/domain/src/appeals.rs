//! What firms ask of the mayor, as saves have it: `appeals`, absent if none of its parts
//! is there.

use serde::{Deserialize, Serialize};

use crate::petitions::Ending;

/// What firms can ask for.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Wish {
    /// A lower share of their profits for the city.
    ProfitTax,
    /// Lower taxes on shops and industry.
    PropertyTax,
    /// Enough power and water.
    Utilities,
    /// Deliveries that are not late.
    Freight,
}

/// How many ticks late deliveries came, and how many there were, from the founding of a city to
/// the end of a month.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Serialize)]
pub struct SavedFreight {
    pub delay: f64,
    pub deliveries: u64,
}

/// The numbers are not checked here.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedAppeal {
    pub wish: Wish,
    /// How many firms signed.
    pub firms: u32,
    /// What the tax may be at most, how much power or water may be missing, or how late
    /// deliveries may come as a share of a month, from 0 to 1.
    pub target: f64,
    /// The tick by when the mayor has to answer, or has to be done.
    pub until: u64,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub is_promised: bool,
    /// One paid written continuance on an unanswered appeal; absent for older files.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub continued: bool,
}

/// An answer that firms remember for a year.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
pub struct SavedAnswer {
    pub wish: Wish,
    pub tick: u64,
    pub ending: Ending,
    /// How much residents missed when firms got lower taxes, from 0 to 1. Absent if it was
    /// nothing or they did not.
    #[serde(default, skip_serializing_if = "is_nothing")]
    pub envy: f64,
}

fn is_nothing(value: &f64) -> bool {
    *value == 0.0
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
pub struct SavedAppeals {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub open: Option<SavedAppeal>,
    /// Oldest first.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub remembered: Vec<SavedAnswer>,
    /// The deliveries until each of the last ends of months, oldest first. Absent without any.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub freight: Vec<SavedFreight>,
}
