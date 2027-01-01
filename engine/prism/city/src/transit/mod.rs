//! Lines, stops, vehicles, passengers and depots of public transport, from
//! `src/simulation/transit/`.
//!
//! Numbers of lines and stops that are gone are never given again.

mod capacity;
mod fleet;
pub mod modes;
pub(crate) mod passengers;
pub(crate) mod performance;
mod rerouting;
pub(crate) mod saves;
mod vehicles;

use std::collections::{BTreeMap, BTreeSet, HashSet};

use prism_domain::js_math::{MAX_SAFE_INTEGER, round};
use prism_domain::transit::{
    Direction, InteriorAccess, LineLedger, LineSchedule, StopKind, TransitMode,
};
use prism_world::drainage::Grid;
use prism_world::js_math::clamp;

use self::rerouting::StopChange;
use crate::coverage::Streets;
use crate::economy::names::{LineNumber, Number, StopNumber, VehicleNumber};
use crate::network::Network;

pub use capacity::{BoardingCapacity, BoardingLane};
pub use fleet::{Depot, Fleet, FleetReport, Unit, UnitState};
pub use passengers::{Cohort, Leg, Platform, Queue, Queues};
pub use vehicles::{Duty, Vehicle};

const HEADWAYS: [f64; 2] = [20.0, 600.0];
const FARES: [f64; 2] = [0.0, 20.0];
/// An onward boarding within 30 ticks of actual preceding alighting qualifies.
pub const TRANSFER_FARE_WINDOW: u64 = 30;

/// Half the onward posted fare, rounded to the nearest cent before weighting riders.
pub(crate) fn transfer_fare(fare: f64) -> f64 {
    round(fare * 50.0) / 100.0
}

pub(crate) fn transfer_is_current(since: Option<u64>, tick: u64) -> bool {
    since
        .and_then(|then| tick.checked_sub(then))
        .is_some_and(|wait| wait <= TRANSFER_FARE_WINDOW)
}
/// People wait at least this long, and for two departures.
const LEAST_PATIENCE: u64 = 100;
/// For each cell between two metro stations.
pub const TUNNEL_PRICE: f64 = 400.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stop {
    pub kind: StopKind,
    pub cell: usize,
    pub interior_access: Option<InteriorAccess>,
}

impl Stop {
    /// Interior barriers are distinct from steep street approaches. Unassessed stops
    /// keep legacy routing; that does not certify their access.
    pub(crate) fn interior_blocks_step_free(self) -> bool {
        matches!(
            self.interior_access,
            Some(InteriorAccess::StairsOnly | InteriorAccess::LiftOffline)
        )
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub name: String,
    pub mode: TransitMode,
    /// All different.
    pub stops: Vec<StopNumber>,
    /// Ticks between departures.
    pub headway: u64,
    pub fare: f64,
    /// Only with at least two stops.
    pub is_enabled: bool,
    /// Additional door-open ticks permitted once on arrival for live metro transfers.
    pub connection_hold_ticks: u64,
    pub ledger: LineLedger,
    pub schedule: LineSchedule,
    /// When vehicles last arrived, by their direction and the position of the stop.
    pub last_arrivals: BTreeMap<(Direction, Number), u64>,
}

impl Line {
    pub(crate) fn is_running(&self) -> bool {
        self.is_enabled && self.stops.len() >= 2
    }

    /// How many ticks people wait before they give up.
    fn patience(&self) -> u64 {
        (2 * self.headway).max(LEAST_PATIENCE)
    }
}

/// People who lost a line that they wanted to use.
#[derive(Clone, Debug)]
pub(crate) struct Stranded {
    waiting: Vec<Cohort>,
    /// The vehicle that they are in, and their name.
    riding: Vec<(VehicleNumber, String)>,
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

/// Why a connection-hold setting was refused before modifying the line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConnectionHoldRefusal {
    NoLine,
    InvalidTicks,
    MetroOnly,
}

pub(super) fn valid_connection_hold(mode: TransitMode, ticks: u64) -> bool {
    matches!(ticks, 0 | 5 | 10 | 20) && (ticks == 0 || mode == TransitMode::Metro)
}

/// Everything is in the order of the game's names.
#[derive(Clone, Debug, PartialEq)]
pub struct Transit {
    /// Rises when lines or stops change.
    revision: u64,
    integrated_fares: bool,
    stops: BTreeMap<StopNumber, Stop>,
    lines: BTreeMap<LineNumber, Line>,
    vehicles: BTreeMap<VehicleNumber, Vehicle>,
    queues: Queues,
    fleet: Fleet,
    next_stop: u64,
    next_line: u64,
    next_vehicle: u64,
    /// Between two metro stations each, the one with the lower number first.
    tunnels: BTreeSet<[StopNumber; 2]>,
}

/// What a metro line lacks before it can run.
#[derive(Clone, Debug, PartialEq)]
pub struct MissingTunnels {
    /// Neighbors on the line.
    pub between: Vec<[StopNumber; 2]>,
    pub cells: usize,
    pub cost: f64,
}

/// A tunnel by the stations at its ends.
fn tunnel(ends: &[StopNumber]) -> [StopNumber; 2] {
    let (a, b) = (ends[0], ends[1]);
    if a < b { [a, b] } else { [b, a] }
}

impl Transit {
    pub fn integrated_fares(&self) -> bool {
        self.integrated_fares
    }

    pub(crate) fn set_integrated_fares(&mut self, enabled: bool) {
        if self.integrated_fares == enabled {
            return;
        }
        self.integrated_fares = enabled;
        self.revision += 1;
        if !enabled {
            // Turning the policy off ends outstanding rights; reenabling cannot revive them.
            for cohort in self
                .queues
                .list
                .iter_mut()
                .flat_map(|q| &mut q.cohorts)
                .chain(self.vehicles.values_mut().flat_map(|v| &mut v.onboard))
            {
                cohort.transfer_since = None;
            }
        }
    }

    /// Changes only future arrivals; an already allocated dwell remains bounded.
    pub(crate) fn set_connection_hold(
        &mut self,
        number: LineNumber,
        ticks: u64,
    ) -> Result<(), ConnectionHoldRefusal> {
        use ConnectionHoldRefusal::*;
        let line = self.lines.get_mut(&number).ok_or(NoLine)?;
        if !matches!(ticks, 0 | 5 | 10 | 20) {
            return Err(InvalidTicks);
        }
        if !valid_connection_hold(line.mode, ticks) {
            return Err(MetroOnly);
        }
        line.connection_hold_ticks = ticks;
        Ok(())
    }

    pub fn stops(&self) -> &BTreeMap<StopNumber, Stop> {
        &self.stops
    }

    pub fn lines(&self) -> &BTreeMap<LineNumber, Line> {
        &self.lines
    }

    pub fn vehicles(&self) -> &BTreeMap<VehicleNumber, Vehicle> {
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
        self.stops.insert(
            StopNumber::new(self.next_stop),
            Stop {
                kind,
                cell,
                interior_access: None,
            },
        );
        self.next_stop += 1;
        self.revision += 1;
    }

    /// Only called by the city edit after checking the station, transition and budget.
    pub(crate) fn set_interior_access(&mut self, stop: StopNumber, access: InteriorAccess) {
        self.stops
            .get_mut(&stop)
            .expect("station validated before changing its interior")
            .interior_access = Some(access);
        self.revision += 1;
    }

    /// Makes a line without stops and returns its number, unless there are none left.
    pub fn create_line(&mut self, mode: TransitMode, name: &str) -> Option<LineNumber> {
        if self.next_line >= MAX_SAFE_INTEGER as u64 {
            return None;
        }
        let number = LineNumber::new(self.next_line);
        self.next_line += 1;
        let definition = modes::mode(mode);
        let name = trim(name);
        let name = if name.is_empty() {
            format!("{} {}", definition.label, number.get())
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
            connection_hold_ticks: 0,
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
        number: LineNumber,
        stops: &[StopNumber],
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
        self.pass_through(&before, stops);
        self.revision += 1;
        let change = StopChange {
            line: number,
            before: &before,
            after: stops,
        };
        self.follow_stops(&change, tick + 1);
        Ok(())
    }

    /// The metro line's sections without a tunnel, once each.
    fn sections_without_tunnel(&self, number: LineNumber) -> impl Iterator<Item = [StopNumber; 2]> {
        let line = self.lines.get(&number);
        let line = line.filter(|it| it.mode == TransitMode::Metro);
        let stops = line.map_or(&[][..], |it| &it.stops);
        let sections = stops.windows(2).map(tunnel);
        sections.filter(|it| !self.tunnels.contains(it))
    }

    /// Whether nothing is missing under the ground. Other lines than those of metros need
    /// nothing there.
    pub fn has_tunnels(&self, line: LineNumber) -> bool {
        self.sections_without_tunnel(line).next().is_none()
    }

    /// Whether a line carries people.
    pub(crate) fn runs(&self, number: LineNumber) -> bool {
        self.lines[&number].is_running() && self.has_tunnels(number)
    }

    /// `None` if the line can run.
    pub fn missing_tunnels(&self, line: LineNumber, grid: &Grid) -> Option<MissingTunnels> {
        let between: Vec<_> = self.sections_without_tunnel(line).collect();
        let cells = between.iter().map(|ends| {
            let [a, b] = ends.map(|stop| self.stops[&stop].cell);
            vehicles::distance(a, b, grid)
        });
        let cells = cells.sum();
        (!between.is_empty()).then_some(MissingTunnels {
            between,
            cells,
            cost: cells as f64 * TUNNEL_PRICE,
        })
    }

    /// Digs what a line lacks. It begins to run in the tick after this one, if it is enabled.
    pub(crate) fn dig(&mut self, number: LineNumber, tick: u64) {
        let missing: Vec<_> = self.sections_without_tunnel(number).collect();
        self.tunnels.extend(missing);
        self.revision += 1;
        if let Some(line) = self.lines.get_mut(&number) {
            line.schedule.pending_slots.clear();
            line.ledger.next_dispatch_tick = tick + 1;
        }
    }

    /// Digs all that lines lack.
    fn dig_all(&mut self) {
        let lines = self.lines.keys();
        let missing = lines.flat_map(|&number| self.sections_without_tunnel(number));
        let missing: Vec<_> = missing.collect();
        self.tunnels.extend(missing);
    }

    /// Trains can pass stations at which a line does not stop any more.
    fn pass_through(&mut self, before: &[StopNumber], after: &[StopNumber]) {
        for ends in after.windows(2) {
            let at = |stop| before.iter().position(|&other| other == stop);
            let (Some(a), Some(b)) = (at(ends[0]), at(ends[1])) else {
                continue;
            };
            let passed = &before[a.min(b)..=a.max(b)];
            if passed
                .windows(2)
                .all(|it| self.tunnels.contains(&tunnel(it)))
            {
                self.tunnels.insert(tunnel(ends));
            }
        }
    }

    /// Takes all vehicles of a line off the road, for good. Their passengers get their money
    /// back.
    pub(crate) fn withdraw(&mut self, number: LineNumber, tick: u64) {
        let vehicles = self.vehicles.iter();
        let vehicles = vehicles.filter(|(_, it)| it.line == number);
        for vehicle in vehicles.map(|(&it, _)| it).collect::<Vec<_>>() {
            if let Some(vehicle) = self.vehicles.remove(&vehicle) {
                self.fail(vehicle, tick);
            }
        }
    }

    /// Deletes a line that has no vehicles any more. Returns who waits somewhere and wanted to
    /// use it, and those in other vehicles who wanted to change to it: they ride on without
    /// further plans, and `replan` gives them new ones.
    pub(crate) fn delete_line(&mut self, number: LineNumber) -> Stranded {
        let uses = |leg: &Leg| leg.line == number;
        let waiting =
            (self.queues).replan(|cohort| !uses(&cohort.leg) && !cohort.transfers.iter().any(uses));
        let mut riding = Vec::new();
        for (&vehicle, it) in &mut self.vehicles {
            for cohort in &mut it.onboard {
                if cohort.transfers.iter().any(uses) {
                    cohort.transfers.clear();
                    riding.push((vehicle, cohort.name.clone()));
                }
            }
        }
        self.lines.remove(&number);
        self.fleet.scrap(number);
        self.revision += 1;
        Stranded { waiting, riding }
    }

    /// Gives those who were left without a line a new way, which `plan` finds from a stop to a
    /// road. Returns how many of those who wait find none, and walk.
    pub(crate) fn replan(
        &mut self,
        stranded: Stranded,
        plan: impl Fn(&Self, StopNumber, usize) -> Vec<Leg>,
    ) -> f64 {
        for (vehicle, name) in stranded.riding {
            let cohorts = self.vehicles.get(&vehicle);
            let mut cohorts = cohorts.iter().flat_map(|it| &it.onboard);
            let Some(cohort) = cohorts.find(|it| it.name == name) else {
                continue;
            };
            let legs = plan(self, cohort.leg.alighting, cohort.destination);
            let vehicle = self.vehicles.get_mut(&vehicle);
            let mut cohorts = vehicle.into_iter().flat_map(|it| &mut it.onboard);
            if let Some(cohort) = cohorts.find(|it| it.name == name) {
                cohort.transfers = legs;
            }
        }
        let mut walking = 0.0;
        for cohort in stranded.waiting {
            let mut legs = plan(self, cohort.leg.boarding, cohort.destination).into_iter();
            let Some(leg) = legs.next() else {
                walking += cohort.weight;
                continue;
            };
            let transfers = legs.collect();
            self.queues.add(Cohort {
                leg,
                transfers,
                ..cohort
            });
        }
        walking
    }

    /// The stop at a cell.
    pub fn stop_at(&self, cell: usize) -> Option<StopNumber> {
        let mut stops = self.stops.iter();
        stops.find(|(_, it)| it.cell == cell).map(|(&it, _)| it)
    }

    /// Removes a stop from the map and all lines, which pass it from now on. Returns false, and
    /// does nothing, if a line would have only one left.
    pub(crate) fn remove_stop(&mut self, stop: StopNumber, tick: u64) -> bool {
        let lines = self.lines.iter();
        let lines = lines.filter(|(_, it)| it.stops.contains(&stop));
        let lines: Vec<_> = lines.map(|(&it, line)| (it, line.stops.clone())).collect();
        if lines.iter().any(|(_, stops)| stops.len() <= 2) {
            return false;
        }
        for (line, mut stops) in lines {
            stops.retain(|&it| it != stop);
            if self.set_stops(line, &stops, tick).is_err() {
                return false;
            }
        }
        self.tunnels.retain(|ends| !ends.contains(&stop));
        self.stops.remove(&stop);
        self.revision += 1;
        true
    }

    /// Returns the ticks between departures that are possible.
    pub fn set_headway(&mut self, line: LineNumber, ticks: f64) -> Option<u64> {
        let line = self.lines.get_mut(&line)?;
        let headway = allowed_headway(ticks);
        self.revision += u64::from(line.headway != headway);
        line.headway = headway;
        Some(headway)
    }

    /// Returns the fare that is possible, in full cents.
    pub fn set_fare(&mut self, line: LineNumber, fare: f64) -> Option<f64> {
        let line = self.lines.get_mut(&line)?;
        let fare = allowed_fare(fare);
        self.revision += u64::from(line.fare != fare);
        line.fare = fare;
        Some(fare)
    }

    pub fn set_fleet_limit(&mut self, line: LineNumber, count: f64) -> Option<u64> {
        let line = self.lines.get_mut(&line)?;
        let count = if count.is_finite() { count } else { 0.0 };
        line.ledger.fleet_limit = count as u64;
        Some(line.ledger.fleet_limit)
    }

    /// Starts or stops a line, and returns whether it runs then. It needs two stops.
    pub fn set_enabled(&mut self, line: LineNumber, is_enabled: bool, tick: u64) -> Option<bool> {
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
            && cohort.weight > 0.0
            && cohort
                .transfer_since
                .is_none_or(|since| self.integrated_fares && since <= cohort.waiting_since);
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
            if self.lines[&number].is_enabled && self.has_tunnels(number) {
                self.dispatch(number, tick);
            }
        }
        self.charge_vehicles();
        self.drive(streets, tick);
        let lines = &self.lines;
        (self.queues).give_up(|line| tick.saturating_sub(lines[&line].patience()));
    }

    /// How many vehicles are on a line.
    pub fn vehicles_on(&self, line: LineNumber) -> usize {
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

fn are_distinct(stops: &[StopNumber]) -> bool {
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
