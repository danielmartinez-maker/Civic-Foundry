//! What the city pays to firms, as saves have it: `subsidies`, absent if there are none
//! and all is paid.

use serde::{Deserialize, Serialize};

/// Which firms get money.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Trade {
    #[default]
    All,
    Shops,
    Warehouses,
    Factories,
}

/// How much of a move the city pays, for a firm that loses its building.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum MovingHelp {
    #[default]
    None,
    Half,
    All,
}

fn is_nothing(help: &MovingHelp) -> bool {
    *help == MovingHelp::None
}

/// The numbers are not checked here.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedSubsidies {
    /// Share of the wages, from 0.
    pub share: f64,
    pub trade: Trade,
    /// What firms got and the treasury has not paid yet.
    pub owed: f64,
    /// Absent if firms pay for their moves.
    #[serde(default, skip_serializing_if = "is_nothing")]
    pub moving: MovingHelp,
}
