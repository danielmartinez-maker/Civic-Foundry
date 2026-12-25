//! Lines, stops, vehicles, passengers and depots of public transport, from
//! `src/simulation/transit/`.
//!
//! Lines are never removed, and neither are stops: they only leave lines.

mod fleet;
pub mod modes;
pub(crate) mod passengers;
mod performance;
mod rerouting;
pub(crate) mod saves;
mod vehicles;

use std::collections::{BTreeMap, HashSet};

use prism_domain::js_math::{MAX_SAFE_INTEGER, round};
use prism_domain::transit::{Direction, LineLedger, LineSchedule, StopKind, TransitMode};
use prism_world::js_math::clamp;

use self::rerouting::StopChange;
use crate::coverage::Streets;
use crate::economy::names::Number;
use crate::network::Network;

pub use fleet::{Depot, Fleet, FleetReport, Unit, UnitState};
pub use passengers::{Cohort, Leg, Platform, Queue, Queues};
pub use vehicles::{Duty, Vehicle};

const HEADWAYS: [f64; 2] = [20.0, 600.0];
const FARES: [f64; 2] = [0.0, 20.0];

/// Saved lines, vehicles, passengers or depots that refer to something which is not
/// there, share a name, or have impossible numbers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvalidTransit;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stop {
    pub kind: StopKind,
    pub cell: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub name: String,
    pub mode: TransitMode,
    /// All different.
    pub stops: Vec<Number>,
    /// Ticks between departures.
    pub headway: u64,
    pub fare: f64,
    /// Only with at least two stops.
    pub is_enabled: bool,
    pub ledger: LineLedger,
    pub schedule: LineSchedule,
    /// When vehicles last arrived, by their direction and the position of the stop.
    pub last_arrivals: BTreeMap<(Direction, Number), u64>,
}

impl Line {
    pub(crate) fn is_running(&self) -> bool {
        self.is_enabled && self.stops.len() >= 2
    }
}

/// Why a line cannot go by some stops.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StopsRefusal {
    NoLine,
    TooFew,
    Twice,
    NoStop,
    /// A metro line at a stop on the street, or the other way around.
    WrongKind,
}

/// Everything is in the order of the game's names.
#[derive(Clone, Debug, PartialEq)]
pub struct Transit {
    /// Rises when lines or stops change.
    revision: u64,
    stops: BTreeMap<Number, Stop>,
    lines: BTreeMap<Number, Line>,
    vehicles: BTreeMap<Number, Vehicle>,
    queues: Queues,
    fleet: Fleet,
    next_stop: u64,
    next_line: u64,
    next_vehicle: u64,
}

impl Transit {
    pub fn stops(&self) -> &BTreeMap<Number, Stop> {
        &self.stops
    }

    pub fn lines(&self) -> &BTreeMap<Number, Line> {
        &self.lines
    }

    pub fn vehicles(&self) -> &BTreeMap<Number, Vehicle> {
        &self.vehicles
    }

    pub fn queues(&self) -> &Queues {
        &self.queues
    }

    pub fn fleet(&self) -> &Fleet {
        &self.fleet
    }

    pub(crate) fn fleet_mut(&mut self) -> &mut Fleet {
        &mut self.fleet
    }

    /// Whether a stop or depot is on a cell.
    pub fn is_at(&self, cell: usize) -> bool {
        self.stops.values().any(|stop| stop.cell == cell)
            || self.fleet.depots().values().any(|it| it.cell == cell)
    }

    pub(crate) fn has_stop_names_left(&self) -> bool {
        self.next_stop < MAX_SAFE_INTEGER as u64
    }

    pub(crate) fn add_stop(&mut self, kind: StopKind, cell: usize) {
        self.stops
            .insert(Number(self.next_stop), Stop { kind, cell });
        self.next_stop += 1;
        self.revision += 1;
    }

    /// Makes a line without stops and returns its number, unless there are none left.
    pub fn create_line(&mut self, mode: TransitMode, name: &str) -> Option<Number> {
        if self.next_line >= MAX_SAFE_INTEGER as u64 {
            return None;
        }
        let number = Number(self.next_line);
        self.next_line += 1;
        let definition = modes::mode(mode);
        let name = trim(name);
        let name = if name.is_empty() {
            format!("{} {}", definition.label, number.0)
        } else {
            name.to_owned()
        };
        let line = Line {
            name,
            mode,
            stops: Vec::new(),
            headway: definition.headway,
            fare: definition.fare,
            is_enabled: false,
            ledger: LineLedger::default(),
            schedule: LineSchedule::default(),
            last_arrivals: BTreeMap::new(),
        };
        self.lines.insert(number, line);
        self.revision += 1;
        Some(number)
    }

    /// Sends a line by these stops. Vehicles and passengers follow, as part of the
    /// tick after this one.
    pub fn set_stops(
        &mut self,
        number: Number,
        stops: &[Number],
        tick: u64,
    ) -> Result<(), StopsRefusal> {
        let line = self.lines.get_mut(&number).ok_or(StopsRefusal::NoLine)?;
        if stops.len() < 2 {
            return Err(StopsRefusal::TooFew);
        }
        if !are_distinct(stops) {
            return Err(StopsRefusal::Twice);
        }
        for stop in stops {
            let stop = self.stops.get(stop).ok_or(StopsRefusal::NoStop)?;
            if stop.kind != modes::mode(line.mode).stop {
                return Err(StopsRefusal::WrongKind);
            }
        }
        if line.stops == stops {
            return Ok(());
        }
        let before = std::mem::replace(&mut line.stops, stops.to_vec());
        self.revision += 1;
        let change = StopChange {
            line: number,
            before: &before,
            after: stops,
        };
        self.follow_stops(&change, tick + 1);
        Ok(())
    }

    /// Returns the ticks between departures that are possible.
    pub fn set_headway(&mut self, line: Number, ticks: f64) -> Option<u64> {
        let line = self.lines.get_mut(&line)?;
        let headway = allowed_headway(ticks);
        self.revision += u64::from(line.headway != headway);
        line.headway = headway;
        Some(headway)
    }

    /// Returns the fare that is possible, in full cents.
    pub fn set_fare(&mut self, line: Number, fare: f64) -> Option<f64> {
        let line = self.lines.get_mut(&line)?;
        let fare = allowed_fare(fare);
        self.revision += u64::from(line.fare != fare);
        line.fare = fare;
        Some(fare)
    }

    pub fn set_fleet_limit(&mut self, line: Number, count: f64) -> Option<u64> {
        let line = self.lines.get_mut(&line)?;
        let count = if count.is_finite() { count } else { 0.0 };
        line.ledger.fleet_limit = count as u64;
        Some(line.ledger.fleet_limit)
    }

    /// Starts or stops a line, and returns whether it runs then. It needs two stops.
    pub fn set_enabled(&mut self, line: Number, is_enabled: bool, tick: u64) -> Option<bool> {
        let line = self.lines.get_mut(&line)?;
        let is_enabled = is_enabled && line.stops.len() >= 2;
        if line.is_enabled != is_enabled {
            line.is_enabled = is_enabled;
            self.revision += 1;
            line.schedule.pending_slots.clear();
            if is_enabled {
                line.ledger.next_dispatch_tick = tick + 1;
            }
        }
        Some(is_enabled)
    }

    /// Lets people wait at a stop. Returns whether they, the stops and lines exist.
    pub fn queue(&mut self, cohort: Cohort) -> bool {
        let rides = [&cohort.leg].into_iter().chain(&cohort.transfers);
        let is_valid = rides.into_iter().all(|leg| self.has_leg(leg))
            && cohort.weight.is_finite()
            && cohort.weight > 0.0;
        if is_valid {
            self.queues.add(cohort);
        }
        is_valid
    }

    fn has_leg(&self, leg: &Leg) -> bool {
        self.lines.contains_key(&leg.line)
            && self.stops.contains_key(&leg.boarding)
            && self.stops.contains_key(&leg.alighting)
    }

    /// Runs all lines for a tick.
    pub(crate) fn step(&mut self, streets: &Streets, tick: u64) {
        self.fleet.prepare(&mut self.lines);
        let numbers: Vec<_> = self.lines.keys().copied().collect();
        for number in numbers {
            if self.lines[&number].is_enabled {
                self.dispatch(number, tick);
            }
        }
        self.charge_vehicles();
        self.drive(streets, tick);
    }

    /// How many vehicles are on a line.
    pub fn vehicles_on(&self, line: Number) -> usize {
        let vehicles = self.vehicles.values();
        vehicles.filter(|vehicle| vehicle.line == line).count()
    }

    /// How much the vehicles of a kind add to the traffic on all streets.
    pub(crate) fn load_of(&self, mode: TransitMode, network: &Network) -> f64 {
        let vehicles = self.vehicles.values();
        let of_mode = vehicles.filter(|it| self.lines[&it.line].mode == mode);
        let driving = of_mode.filter(|it| it.way(network).is_some());
        driving.count() as f64 * modes::mode(mode).load
    }

    /// How much vehicles add to the traffic on each carriageway.
    pub fn loads(&self, network: &Network) -> Vec<f64> {
        let mut loads = vec![0.0; network.carriageways().len()];
        for vehicle in self.vehicles.values() {
            if let Some(way) = vehicle.way(network) {
                loads[way] += modes::mode(self.lines[&vehicle.line].mode).load;
            }
        }
        loads
    }
}

fn are_distinct(stops: &[Number]) -> bool {
    let mut seen = HashSet::new();
    stops.iter().all(|stop| seen.insert(stop))
}

fn within(value: f64, limits: [f64; 2]) -> f64 {
    let value = if value.is_finite() { value } else { limits[0] };
    clamp(value, limits[0], limits[1])
}

fn allowed_headway(ticks: f64) -> u64 {
    round(within(ticks, HEADWAYS)) as u64
}

fn allowed_fare(fare: f64) -> f64 {
    round(within(fare, FARES) * 100.0) / 100.0
}

/// As JavaScript does.
fn trim(text: &str) -> &str {
    text.trim_matches(|c: char| c == '\u{feff}' || c.is_whitespace() && c != '\u{85}')
}
