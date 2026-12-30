//! What vehicles, stops and depots are like.

use prism_domain::transit::{DepotKind, StopKind, TransitMode};
use serde::Deserialize;

use crate::numbers::Numbers;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ModeDefinition {
    pub mode: TransitMode,
    pub label: &'static str,
    /// Ticks between departures on a new line.
    pub headway: u64,
    pub fare: f64,
    pub capacity: u64,
    /// How long it stays at a stop.
    pub dwell: u64,
    pub stop: StopKind,
    pub cost_per_tick: f64,
    /// How much a vehicle adds to the traffic. Zero if it has its own tracks.
    pub load: f64,
}

pub fn mode(mode: TransitMode) -> &'static ModeDefinition {
    &Numbers::get().modes[mode as usize]
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct StopDefinition {
    pub kind: StopKind,
    pub label: &'static str,
    pub cost: f64,
    /// How many people can board in a tick, whatever the number of vehicles.
    pub boardings: f64,
}

pub fn stop(kind: StopKind) -> &'static StopDefinition {
    &Numbers::get().stops[kind as usize]
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DepotDefinition {
    pub kind: DepotKind,
    pub label: &'static str,
    pub modes: Vec<TransitMode>,
    pub storage: usize,
    /// How many units can be maintained at once.
    pub bays: usize,
    pub cost: f64,
}

pub fn depot(kind: DepotKind) -> &'static DepotDefinition {
    &Numbers::get().depots[kind as usize]
}
