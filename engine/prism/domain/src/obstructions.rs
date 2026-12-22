//! What is in the way on streets, as saves have it: `transportation3R.incidents` and
//! `pavementWear`.

use serde::{Deserialize, Serialize};

/// The numbers are not checked here.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedObstructions {
    pub current_tick: u64,
    pub incidents: Vec<Obstruction>,
}

/// Something that slows traffic down on one street, or closes it.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Obstruction {
    pub id: String,
    pub kind: ObstructionKind,
    pub segment_id: String,
    /// Closed to cars and bicycles.
    pub lane_ids: Vec<String>,
    pub start_tick: u64,
    /// From this tick on, it is gone.
    pub end_tick: u64,
    /// How much of the street stays open, from 0 to 1.
    pub capacity_multiplier: f64,
    /// Added to the time it takes to get through.
    pub traversal_penalty_ticks: f64,
    pub required_response: NeededHelp,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ObstructionKind {
    Crash,
    Breakdown,
    Closure,
    Hazard,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum NeededHelp {
    Police,
    Fire,
    Medical,
    RoadService,
    None,
}

/// How worn a street is. The number is not checked here.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedWear {
    pub segment_id: String,
    pub wear_basis_points: u32,
}
