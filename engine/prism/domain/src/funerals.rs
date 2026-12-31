//! Cemeteries and crematoriums, and those who wait for a funeral, as saves have them:
//! `funerals`, absent if there are none and nobody died in the last month.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum SavedPlaceOfRest {
    Cemetery,
    Crematorium,
}

/// The numbers are not checked here.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedCemetery {
    pub x: f64,
    pub y: f64,
    pub kind: SavedPlaceOfRest,
    /// How many graves are taken. A crematorium has none.
    pub graves: u32,
    /// How many funerals there were in the last month.
    pub last_month: u32,
}

/// People of one building who died in the same month.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
pub struct SavedWaiting {
    pub x: f64,
    pub y: f64,
    /// When they died.
    pub since: u64,
    pub count: u32,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedFunerals {
    pub places: Vec<SavedCemetery>,
    /// In the order in which they died.
    pub waiting: Vec<SavedWaiting>,
    /// How many were taken to other towns in the last month.
    pub elsewhere: u32,
}
