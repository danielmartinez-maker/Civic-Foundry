//! Public transport as saves have it: `transit.network`, most of
//! `transit.mobility`, and `transitFleet`.

use std::collections::VecDeque;

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum TransitMode {
    Bus,
    /// Buses that mostly avoid congestion.
    Brt,
    Tram,
    Metro,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum StopKind {
    SurfaceStop,
    MetroStation,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum DepotKind {
    BusDepot,
    RailYard,
}

/// Which way along the stops of a line.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Direction {
    Forward,
    Reverse,
}

/// Modeled street-to-platform access inside a metro station. Absent means unassessed.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum InteriorAccess {
    StairsOnly,
    LiftOperating,
    LiftOffline,
}

/// The names, numbers and places are not checked here.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedTransit {
    pub network: SavedLines,
    pub passengers: SavedPassengers,
    pub vehicles: SavedTransitVehicles,
    pub operations: SavedLedgers,
    /// Absent from saves older than V12, where a contractor runs everything.
    pub fleet: Option<SavedFleet>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedLines {
    /// Rises with every change.
    pub revision: f64,
    pub next_stop_id: u64,
    pub next_line_id: u64,
    pub stops: Vec<SavedStop>,
    /// Optional citywide connecting-fare policy. Absent means legacy separate fares.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub integrated_fares: Option<bool>,
    pub lines: Vec<SavedLine>,
    /// Between two metro stations each, by their names. Absent without metro stations, and from
    /// saves in which nobody had to dig: there every metro line has its tunnels.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tunnels: Option<Vec<[String; 2]>>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct SavedStop {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: StopKind,
    pub x: f64,
    pub y: f64,
    #[serde(
        default,
        rename = "interiorAccess",
        skip_serializing_if = "Option::is_none"
    )]
    pub interior_access: Option<InteriorAccess>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedLine {
    pub id: String,
    pub name: String,
    pub mode: TransitMode,
    pub stop_ids: Vec<String>,
    pub headway_ticks: f64,
    pub fare: f64,
    pub enabled: bool,
    /// Extra wait allowed for an actual connecting metro rider; zero is legacy.
    #[serde(default, skip_serializing_if = "zero")]
    pub connection_hold_ticks: u64,
}

fn zero(value: &u64) -> bool {
    *value == 0
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedPassengers {
    pub next_split_id: u64,
    pub queues: Vec<SavedPlatform>,
}

/// Who waits at a stop for a line in one direction.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedPlatform {
    pub stop_id: String,
    pub line_id: String,
    pub direction_key: Direction,
    pub cohorts: Vec<SavedCohort>,
}

/// People who travel together.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedCohort {
    pub id: String,
    pub person_trip_id: String,
    pub traveler_weight: f64,
    #[serde(flatten)]
    pub leg: SavedLeg,
    pub destination_road_node_id: String,
    pub enqueued_tick: u64,
    pub transfer_legs: Vec<SavedLeg>,
    /// What they paid all together for the ride they are on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub paid_fare: Option<f64>,
    /// Tick at which the preceding ride actually ended, for the next connection.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub transfer_since: Option<u64>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedLeg {
    pub line_id: String,
    pub direction_key: Direction,
    pub boarding_stop_id: String,
    pub alighting_stop_id: String,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedTransitVehicles {
    pub next_vehicle_id: u64,
    pub vehicles: Vec<SavedTransitVehicle>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedTransitVehicle {
    pub id: String,
    pub line_id: String,
    pub mode: TransitMode,
    pub direction_key: Direction,
    /// The stop it is at, or comes from.
    pub stop_index: usize,
    pub state: SavedTransitDuty,
    pub capacity: u64,
    pub onboard: Vec<SavedCohort>,
    pub dwell_remaining_ticks: u64,
    pub stop_serviced: bool,
    pub road_edge_ids: Vec<String>,
    pub current_road_edge_index: usize,
    pub edge_progress_ticks: u64,
    pub dedicated_remaining_ticks: u64,
    pub delay_ticks: f64,
    pub in_service_ticks: u64,
    pub run_started_tick: u64,
    pub has_departed_origin: bool,
}

/// The game also knows vehicles out of service, but never has any.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum SavedTransitDuty {
    Dwell,
    Moving,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct SavedLedgers {
    pub lines: Vec<SavedLedger>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedLedger {
    pub line_id: String,
    #[serde(flatten)]
    pub ledger: LineLedger,
}

/// What a line has done and earned so far.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LineLedger {
    /// No more vehicles than this are on the line.
    pub fleet_limit: u64,
    pub next_dispatch_tick: u64,
    pub dispatched_runs: u64,
    pub missed_runs: u64,
    pub failed_runs: u64,
    pub boardings: f64,
    pub completed_passenger_weight: f64,
    pub fare_revenue: f64,
    pub delay_ticks: f64,
    pub vehicle_ticks: u64,
    pub operating_cost: f64,
}

impl Default for LineLedger {
    fn default() -> Self {
        Self {
            fleet_limit: 2,
            next_dispatch_tick: 0,
            dispatched_runs: 0,
            missed_runs: 0,
            failed_runs: 0,
            boardings: 0.0,
            completed_passenger_weight: 0.0,
            fare_revenue: 0.0,
            delay_ticks: 0.0,
            vehicle_ticks: 0,
            operating_cost: 0.0,
        }
    }
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedFleet {
    /// How many units the contractor can lend.
    pub contract_capacity: u64,
    pub next_depot_id: u64,
    pub next_unit_id: u64,
    pub depots: Vec<SavedDepot>,
    pub units: Vec<SavedUnit>,
    pub runs: Vec<SavedRun>,
    pub schedules: Vec<SavedSchedule>,
    pub last_arrivals: Vec<SavedArrival>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct SavedDepot {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: DepotKind,
    pub x: f64,
    pub y: f64,
}

/// The rolling stock behind vehicles on the road.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedUnit {
    pub id: String,
    pub depot_id: String,
    pub line_id: String,
    pub mode: TransitMode,
    pub condition: f64,
    pub state: SavedUnitState,
    pub remaining_ticks: u64,
    #[serde(default)]
    pub vehicle_id: Option<String>,
    pub service_start_tick: u64,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SavedUnitState {
    Ready,
    InService,
    AwaitingBay,
    Maintenance,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedRun {
    pub vehicle_id: String,
    pub unit_id: String,
    pub line_id: String,
    /// When it should have left.
    pub slot_tick: u64,
    pub departed_tick: u64,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedSchedule {
    pub line_id: String,
    #[serde(flatten)]
    pub schedule: LineSchedule,
}

/// How well a line keeps to its timetable.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LineSchedule {
    /// Departures that are still to be made, oldest first.
    pub pending_slots: VecDeque<u64>,
    pub scheduled_runs: u64,
    pub missed_slots: u64,
    pub late_departures: u64,
    pub departure_lateness_ticks: u64,
    pub unit_short_ticks: u64,
    pub arrivals: u64,
    pub on_time_arrivals: u64,
    pub arrival_lateness_ticks: f64,
    pub bunched_arrivals: u64,
    pub hold_ticks: u64,
    /// The part of hold_ticks allocated to timed metro connections.
    #[serde(default, skip_serializing_if = "zero")]
    pub connection_hold_ticks: u64,
    pub left_behind_weight: f64,
    pub unit_shortfall: u64,
}

impl LineSchedule {
    /// From 0 to 1.
    pub fn on_time_share(&self) -> f64 {
        if self.arrivals == 0 {
            return 1.0;
        }
        self.on_time_arrivals as f64 / self.arrivals as f64
    }
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct SavedArrival {
    /// Like `transit-line:1|forward|2`, with the position of the stop.
    pub key: String,
    pub tick: u64,
}
