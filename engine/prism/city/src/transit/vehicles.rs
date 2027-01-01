//! Transit vehicles on their runs. A run goes to the end of the line and back.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use prism_domain::js_math::MAX_SAFE_INTEGER;
use prism_domain::transit::{Direction, TransitMode};
use prism_world::drainage::Grid;

use super::passengers::{Cohort, Platform, name_order, weight};
use super::rerouting::StopChange;
use super::{Transit, modes};
use crate::coverage::Streets;
use crate::economy::names::{LineNumber, Number, StopNumber, VehicleNumber};
use crate::network::Network;
use crate::roads::RoadKind;
use crate::routes::{Board, Route};

const TOLERANCE: f64 = 1e-9;
/// Vehicles that arrive no later than this are on time.
const PUNCTUAL: f64 = 5.0;
/// The longest that one waits to keep its distance to the one ahead.
const LONGEST_HOLD: f64 = 12.0;
/// The share of congestion that BRT and trams are stuck in along a collector, where their own
/// lanes end at each junction. Arterials have room for lanes of their own all the way, and
/// local streets for none.
const PARTLY_FREE: f64 = 0.35;
const METRO_TICKS_PER_CELL: usize = 5;
const SHORTEST_METRO_RIDE: usize = 10;

/// Tick-local snapshot of compatible in-flight metro feeders at receiving platforms.
/// Entries are consumed only when a receiver really allocates extra dwell. This
/// avoids holding two simultaneous trains for the same feeder.
type ConnectionKey = (LineNumber, StopNumber, Direction);
struct Connections(BTreeMap<ConnectionKey, BTreeSet<u64>>);

impl Connections {
    fn extra(&mut self, platform: Platform, wait: u64, limit: u64) -> u64 {
        let key = (platform.line, platform.stop, platform.direction);
        let extra = self.0.get(&key).and_then(|arrivals| {
            arrivals
                .iter()
                .filter_map(|&eta| eta.checked_sub(wait))
                .filter(|&needed| needed > 0 && needed <= limit)
                .max()
        });
        if let Some(extra) = extra {
            self.0.remove(&key);
            extra
        } else {
            0
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Duty {
    Stopped {
        /// Whether people have got off.
        is_serviced: bool,
        wait: u64,
    },
    /// Along road cells. Empty if it has nowhere to go to get to the next stop.
    Driving {
        route: Vec<usize>,
        /// The step it is on.
        step: usize,
        progress: u64,
    },
    /// Under the ground, for some more ticks.
    Tunnel(u64),
}

const ARRIVED: Duty = Duty::Stopped {
    is_serviced: false,
    wait: 0,
};

#[derive(Clone, Debug, PartialEq)]
pub struct Vehicle {
    pub line: LineNumber,
    pub direction: Direction,
    /// The position of the stop it is at, or comes from.
    pub stop: usize,
    pub duty: Duty,
    pub capacity: u64,
    pub onboard: Vec<Cohort>,
    pub delay: f64,
    pub in_service: u64,
    pub started_tick: u64,
    pub has_departed: bool,
    /// What it is made of.
    pub unit: u64,
    /// When it should have left, and when it did.
    pub slot_tick: u64,
    pub departed_tick: u64,
}

impl Vehicle {
    /// Available weighted seats after accounting for riders already aboard.
    pub(super) fn free_seats(&self) -> f64 {
        (self.capacity as f64 - weight(&self.onboard)).max(0.0)
    }
    /// The position of the stop it goes to, unless it is before the first.
    pub fn next_stop(&self) -> Option<usize> {
        match self.direction {
            Direction::Forward => Some(self.stop + 1),
            Direction::Reverse => self.stop.checked_sub(1),
        }
    }

    /// Takes those out who get off at a stop.
    fn leaving_at(&mut self, stop: StopNumber) -> Vec<Cohort> {
        let leaving = |cohort: &mut Cohort| cohort.leg.alighting == stop;
        self.onboard.extract_if(.., leaving).collect()
    }

    fn arrive(&mut self) {
        self.stop_at(self.next_stop().expect("a moving vehicle has a next stop"));
    }

    fn stop_at(&mut self, stop: usize) {
        self.stop = stop;
        self.duty = ARRIVED;
    }

    /// The carriageway it is on.
    pub(crate) fn way(&self, network: &Network) -> Option<usize> {
        let Duty::Driving { route, step, .. } = &self.duty else {
            return None;
        };
        let cells = route.get(*step..step + 2)?;
        network.way_through([cells[0], cells[1]])
    }
}

/// How long a street takes a transit vehicle.
fn travel_ticks(mode: TransitMode, road: RoadKind, cost: f64) -> f64 {
    let free = road.free_flow_ticks();
    let ticks = f64::max(free, cost);
    let has_lanes = matches!(mode, TransitMode::Brt | TransitMode::Tram);
    // Nobody gets through a closed street.
    if !has_lanes || ticks.is_infinite() {
        return ticks;
    }
    let stuck = match road {
        RoadKind::Local => 1.0,
        RoadKind::Collector => PARTLY_FREE,
        RoadKind::Arterial => 0.0,
    };
    free + (ticks - free) * stuck
}

/// How long a metro takes from one station to the next.
fn metro_ticks(from: usize, to: usize, grid: &Grid) -> u64 {
    let ticks = distance(from, to, grid) * METRO_TICKS_PER_CELL;
    ticks.max(SHORTEST_METRO_RIDE) as u64
}

pub(super) fn distance(a: usize, b: usize, grid: &Grid) -> usize {
    let [a, b] = [a, b].map(|cell| (cell % grid.width, cell / grid.width));
    a.0.abs_diff(b.0) + a.1.abs_diff(b.1)
}

impl Transit {
    /// Sends out what the timetable of a line asks for.
    pub(super) fn dispatch(&mut self, number: LineNumber, tick: u64) {
        let line = self.lines.get_mut(&number).expect("the line is there");
        while tick >= line.ledger.next_dispatch_tick {
            let slot = line.ledger.next_dispatch_tick;
            line.schedule.pending_slots.push_back(slot);
            line.schedule.scheduled_runs += 1;
            line.ledger.next_dispatch_tick += line.headway;
        }
        let on_line = self.vehicles.values().filter(|it| it.line == number);
        let mut active = on_line.count() as u64;
        while let Some(&slot) = line.schedule.pending_slots.front() {
            if tick.saturating_sub(slot) > line.headway {
                line.schedule.pending_slots.pop_front();
                line.schedule.missed_slots += 1;
                line.ledger.missed_runs += 1;
                continue;
            }
            let unit = self.fleet.ready_unit(number);
            let Some(unit) = unit.filter(|_| active < line.ledger.fleet_limit) else {
                line.schedule.unit_short_ticks += 1;
                break;
            };
            line.schedule.pending_slots.pop_front();
            if self.next_vehicle >= MAX_SAFE_INTEGER as u64 {
                line.schedule.missed_slots += 1;
                line.ledger.missed_runs += 1;
                continue;
            }
            let vehicle = VehicleNumber::new(self.next_vehicle);
            self.next_vehicle += 1;
            self.fleet.start(unit, vehicle, tick);
            self.vehicles.insert(
                vehicle,
                Vehicle {
                    line: number,
                    direction: Direction::Forward,
                    stop: 0,
                    duty: ARRIVED,
                    capacity: modes::mode(line.mode).capacity,
                    onboard: Vec::new(),
                    delay: 0.0,
                    in_service: 0,
                    started_tick: tick,
                    has_departed: false,
                    unit,
                    slot_tick: slot,
                    departed_tick: tick,
                },
            );
            active += 1;
            line.ledger.dispatched_runs += 1;
            if tick > slot {
                line.schedule.late_departures += 1;
                line.schedule.departure_lateness_ticks += tick - slot;
            }
        }
    }

    pub(super) fn charge_vehicles(&mut self) {
        for vehicle in self.vehicles.values() {
            let line = self.lines.get_mut(&vehicle.line).expect("it has a line");
            line.ledger.vehicle_ticks += 1;
            line.ledger.operating_cost +=
                modes::mode(line.mode).cost_per_tick * self.fleet.cost_factor(vehicle.unit);
        }
    }

    pub(super) fn drive(&mut self, streets: &Streets, tick: u64) {
        let numbers: Vec<_> = self.vehicles.keys().copied().collect();
        // Everyone gets off first, so that all can change to any vehicle.
        let mut arrived = HashSet::new();
        // Only opt-in receiving arrivals are collected; the default path
        // allocates no extra vector contents and performs no feeder scan.
        let mut receivers = Vec::new();
        for &number in &numbers {
            let vehicle = &self.vehicles[&number];
            let is_closed = matches!(
                vehicle.duty,
                Duty::Stopped {
                    is_serviced: false,
                    ..
                }
            );
            if !is_closed || !self.runs(vehicle.line) {
                continue;
            }
            let vehicle = self.vehicles.remove(&number).expect("it was just there");
            if let Some(vehicle) = self.open_doors(vehicle, tick) {
                if self.lines[&vehicle.line].connection_hold_ticks > 0 {
                    receivers.push(number);
                }
                self.vehicles.insert(number, vehicle);
                arrived.insert(number);
            }
        }
        // Snapshot after all arrivals have alighted and before any movement this tick.
        // No earlier vehicle can make a later receiver see a shorter tunnel ETA.
        let mut connections = self.connections(&receivers);
        // How many more people can board at each stop.
        let mut room = HashMap::new();
        for number in numbers {
            let Some(vehicle) = self.vehicles.remove(&number) else {
                continue;
            };
            let has_arrived = arrived.contains(&number);
            if let Some(vehicle) = self.move_on(
                vehicle,
                has_arrived,
                &mut room,
                streets,
                tick,
                &mut connections,
            ) {
                self.vehicles.insert(number, vehicle);
            }
        }
    }

    /// Snapshot only platforms with a newly arrived receiving metro. With the
    /// default-off setting there is no feeder/occupant scan.
    fn connections(&self, receivers: &[VehicleNumber]) -> Connections {
        let mut targets: BTreeMap<ConnectionKey, BTreeSet<u64>> = BTreeMap::new();
        // Receivers were collected from the sorted vehicle names.
        for number in receivers {
            let receiver = &self.vehicles[number];
            let line = &self.lines[&receiver.line];
            if line.connection_hold_ticks > 0 && line.mode == TransitMode::Metro {
                let key = (receiver.line, line.stops[receiver.stop], receiver.direction);
                targets.entry(key).or_default();
            }
        }
        if targets.is_empty() {
            return Connections(targets);
        }
        for feeder in self.vehicles.values() {
            let Duty::Tunnel(eta) = feeder.duty else {
                continue;
            };
            // No receiving train could legitimately wait this long.
            let latest = modes::mode(TransitMode::Metro).dwell + LONGEST_HOLD as u64 + 20;
            if !self.runs(feeder.line) || eta == 0 || eta > latest {
                continue;
            }
            let from = &self.lines[&feeder.line];
            let Some(stop) = feeder.next_stop().and_then(|at| from.stops.get(at)) else {
                continue;
            };
            for cohort in &feeder.onboard {
                let Some(leg) = cohort.transfers.first() else {
                    continue;
                };
                if cohort.leg.alighting != *stop
                    || leg.boarding != *stop
                    || leg.line == feeder.line
                    || leg.alighting == *stop
                {
                    continue;
                }
                let key = (leg.line, *stop, leg.direction);
                let Some(windows) = targets.get_mut(&key) else {
                    continue;
                };
                if self.connection_leg_is_possible(leg) {
                    windows.insert(eta);
                }
            }
        }
        Connections(targets)
    }

    /// The receiver actually serves this onward stop in the cohort's direction.
    /// A stale or impossible leg cannot make a train wait.
    fn connection_leg_is_possible(&self, leg: &super::Leg) -> bool {
        let Some(line) = self.lines.get(&leg.line) else {
            return false;
        };
        let positions =
            [leg.boarding, leg.alighting].map(|stop| line.stops.iter().position(|&at| at == stop));
        match positions {
            [Some(from), Some(to)] => match leg.direction {
                Direction::Forward => from < to,
                Direction::Reverse => from > to,
            },
            _ => false,
        }
    }

    /// Lets people off. `None` if the run is over.
    fn open_doors(&mut self, mut vehicle: Vehicle, tick: u64) -> Option<Vehicle> {
        let line = &self.lines[&vehicle.line];
        let (stop, last) = (line.stops[vehicle.stop], line.stops.len() - 1);
        let wait = modes::mode(line.mode).dwell;
        let leaving = vehicle.leaving_at(stop);
        self.let_off(vehicle.line, leaving, tick, true);
        match vehicle.direction {
            Direction::Reverse if vehicle.stop == 0 && vehicle.has_departed => {
                self.fleet.release(vehicle.unit, tick);
                return None;
            }
            Direction::Forward if vehicle.stop == last => vehicle.direction = Direction::Reverse,
            Direction::Forward | Direction::Reverse => {}
        }
        vehicle.duty = Duty::Stopped {
            is_serviced: true,
            wait,
        };
        Some(vehicle)
    }

    /// Those who have left a vehicle go on to another line, or have arrived.
    fn let_off(&mut self, line: LineNumber, leaving: Vec<Cohort>, tick: u64, arrived: bool) {
        let line = self.lines.get_mut(&line).expect("the line is there");
        for cohort in leaving {
            let weight = cohort.weight;
            // A forced evacuation or a zero-distance leg is not a successful ride.
            let earns_transfer =
                self.integrated_fares && arrived && cohort.leg.boarding != cohort.leg.alighting;
            match cohort.change(tick) {
                Some(mut cohort) => {
                    if earns_transfer {
                        cohort.transfer_since = Some(tick);
                    }
                    self.queues.add(cohort);
                }
                None => line.ledger.completed_passenger_weight += weight,
            }
        }
    }

    /// `None` if the run has failed.
    fn move_on(
        &mut self,
        mut vehicle: Vehicle,
        has_arrived: bool,
        room: &mut HashMap<StopNumber, f64>,
        streets: &Streets,
        tick: u64,
        connections: &mut Connections,
    ) -> Option<Vehicle> {
        vehicle.in_service += 1;
        let line = &self.lines[&vehicle.line];
        if !self.runs(vehicle.line) {
            self.fail(vehicle, tick);
            return None;
        }
        let mode = line.mode;
        match &mut vehicle.duty {
            Duty::Stopped { .. } => {}
            Duty::Tunnel(ticks) => {
                *ticks = ticks.saturating_sub(1);
                if *ticks == 0 {
                    vehicle.arrive();
                }
                return Some(vehicle);
            }
            Duty::Driving { .. } => {
                let way = vehicle.way(streets.network);
                vehicle.drive_on(mode, way, streets);
                return Some(vehicle);
            }
        }

        let platform = Platform {
            stop: line.stops[vehicle.stop],
            line: vehicle.line,
            direction: vehicle.direction,
        };
        let hold = if has_arrived {
            self.hold(&vehicle, tick)
        } else {
            0
        };
        let kind = self.stops[&platform.stop].kind;
        let room = room
            .entry(platform.stop)
            .or_insert(modes::stop(kind).boardings);
        *room = f64::max(0.0, *room - self.board(&mut vehicle, platform, *room, tick));
        // The existing shared boarding budget and FIFO have already filled
        // current seats. Allocate only the extra time needed beyond ordinary
        // dwell and the existing same-line bunching hold, once on arrival.
        let extra = if let Duty::Stopped { wait, .. } = vehicle.duty
            && has_arrived
            && vehicle.free_seats() > 0.0
        {
            self.connection_hold(platform, wait.saturating_add(hold), connections)
        } else {
            0
        };
        if let Duty::Stopped { wait, .. } = &mut vehicle.duty {
            *wait += hold + extra;
            if *wait > 0 {
                *wait -= 1;
                return Some(vehicle);
            }
        }
        if !self.depart(&mut vehicle, streets) {
            self.fail(vehicle, tick);
            return None;
        }
        let line = self.lines.get_mut(&vehicle.line).expect("it has a line");
        line.schedule.left_behind_weight += self.queues.waiting(platform);
        Some(vehicle)
    }

    fn connection_hold(
        &mut self,
        platform: Platform,
        wait: u64,
        connections: &mut Connections,
    ) -> u64 {
        let line = self
            .lines
            .get_mut(&platform.line)
            .expect("the line is there");
        let limit = line.connection_hold_ticks;
        if limit == 0 {
            return 0;
        }
        let extra = connections.extra(platform, wait, limit);
        line.schedule.hold_ticks = line.schedule.hold_ticks.saturating_add(extra);
        line.schedule.connection_hold_ticks =
            line.schedule.connection_hold_ticks.saturating_add(extra);
        extra
    }

    /// Notes an arrival, and returns how long to wait for the one ahead to get away.
    fn hold(&mut self, vehicle: &Vehicle, tick: u64) -> u64 {
        let line = self.lines.get_mut(&vehicle.line).expect("it has a line");
        let at = (vehicle.direction, Number(vehicle.stop as u64));
        let previous = line.last_arrivals.insert(at, tick);
        let schedule = &mut line.schedule;
        let lateness = vehicle.departed_tick as f64 - vehicle.slot_tick as f64 + vehicle.delay;
        schedule.arrivals += 1;
        schedule.arrival_lateness_ticks += lateness;
        let is_punctual = lateness <= PUNCTUAL;
        if is_punctual {
            schedule.on_time_arrivals += 1;
        }
        let half = line.headway as f64 / 2.0;
        let gap = previous.map(|previous| tick as f64 - previous as f64);
        let Some(gap) = gap.filter(|&gap| gap < half) else {
            return 0;
        };
        schedule.bunched_arrivals += 1;
        if !is_punctual {
            return 0;
        }
        let hold = f64::min(LONGEST_HOLD, (half - gap).ceil()) as u64;
        schedule.hold_ticks += hold;
        hold
    }

    /// Lets people board, and returns how many.
    pub(super) fn board(
        &mut self,
        vehicle: &mut Vehicle,
        platform: Platform,
        room: f64,
        tick: u64,
    ) -> f64 {
        let room = f64::min(room, vehicle.free_seats());
        let boarded = self.queues.board(platform, room);
        let total = weight(&boarded);
        let line = self.lines.get_mut(&vehicle.line).expect("it has a line");
        line.ledger.boardings += total;
        if self.integrated_fares {
            let mut collected = 0.0;
            vehicle.onboard.extend(boarded.into_iter().map(|cohort| {
                let fare = if super::transfer_is_current(cohort.transfer_since, tick) {
                    super::transfer_fare(line.fare)
                } else {
                    line.fare
                };
                let paid = cohort.weight * fare;
                collected += paid;
                Cohort {
                    paid: Some(paid),
                    ..cohort
                }
            }));
            line.ledger.fare_revenue += collected;
        } else {
            // Keep the legacy summation order exactly when the policy is disabled.
            line.ledger.fare_revenue += total * line.fare;
            vehicle
                .onboard
                .extend(boarded.into_iter().map(|cohort| Cohort {
                    paid: Some(cohort.weight * line.fare),
                    ..cohort
                }));
        }
        total
    }

    /// Leaves for the next stop. Returns false if there is no way there.
    fn depart(&mut self, vehicle: &mut Vehicle, streets: &Streets) -> bool {
        let line = &self.lines[&vehicle.line];
        let next = vehicle.next_stop().and_then(|next| line.stops.get(next));
        let Some(next) = next else {
            return false;
        };
        let [from, to] = [&line.stops[vehicle.stop], next].map(|stop| self.stops[stop].cell);
        if line.mode == TransitMode::Metro {
            vehicle.duty = Duty::Tunnel(metro_ticks(from, to, &streets.grid));
        } else {
            let Some(route) = streets.quickest(line.mode, from, to) else {
                return false;
            };
            let free = route.carriageways.iter().fold(0.0, |sum, &way| {
                sum + streets.network.road_kind(way).free_flow_ticks()
            });
            let before = vehicle.delay;
            vehicle.delay += f64::max(0.0, route.cost - free);
            let line = self.lines.get_mut(&vehicle.line).expect("it has a line");
            line.ledger.delay_ticks += vehicle.delay - before;
            let cells = route.junctions.iter();
            let cells = cells.map(|&junction| streets.network.junctions()[junction].cell);
            vehicle.duty = Duty::Driving {
                route: cells.collect(),
                step: 0,
                progress: 0,
            };
        }
        vehicle.has_departed = true;
        true
    }

    /// Takes a vehicle off the road. Its passengers get their money back, and wait
    /// where it is or was last.
    pub(super) fn fail(&mut self, vehicle: Vehicle, tick: u64) {
        let Vehicle {
            line: number,
            direction,
            stop,
            mut onboard,
            unit,
            ..
        } = vehicle;
        let line = self.lines.get_mut(&number).expect("it has a line");
        let ledger = &mut line.ledger;
        let [mut fares, mut boardings] = [0.0; 2];
        for cohort in &onboard {
            if let Some(paid) = cohort.paid {
                fares += paid;
                boardings += cohort.weight;
            }
        }
        ledger.failed_runs += 1;
        ledger.fare_revenue = f64::max(0.0, ledger.fare_revenue - fares);
        ledger.boardings = f64::max(0.0, ledger.boardings - boardings);
        let stop = line.stops[stop.min(line.stops.len() - 1)];
        onboard.sort_by(|a, b| name_order(&a.name).cmp(&name_order(&b.name)));
        for mut cohort in onboard {
            cohort.leg.direction = direction;
            cohort.leg.boarding = stop;
            cohort.waiting_since = tick;
            self.queues.add(cohort);
        }
        self.fleet.release(unit, tick);
    }

    /// Takes vehicles off the road whose street ahead is gone.
    pub(crate) fn follow_roads(&mut self, network: &Network, tick: u64) {
        let is_there = |cells: &[usize]| network.way_through([cells[0], cells[1]]).is_some();
        let numbers: Vec<_> = self.vehicles.keys().copied().collect();
        for number in numbers {
            let vehicle = self.vehicles.get_mut(&number).expect("it is still there");
            let Duty::Driving { route, step, .. } = &mut vehicle.duty else {
                continue;
            };
            if route.windows(2).all(is_there) {
                continue;
            }
            route.drain(..*step);
            *step = 0;
            if route.len() < 2 || !route.windows(2).all(is_there) {
                let vehicle = self.vehicles.remove(&number).expect("it is still there");
                self.fail(vehicle, tick);
            }
        }
    }

    /// Lets vehicles and people follow a change of stops.
    pub(super) fn follow_stops(&mut self, change: &StopChange, tick: u64) {
        let mut numbers: Vec<_> = self.vehicles.keys().copied().collect();
        numbers.sort_by_key(|number| number.get());
        let mut relocated = Vec::new();
        for number in numbers {
            let vehicle = self.vehicles.get_mut(&number).expect("it is still there");
            for cohort in &mut vehicle.onboard {
                change.replan_ride(cohort, vehicle.direction);
            }
            if vehicle.line != change.line {
                continue;
            }
            let was_moving = !matches!(vehicle.duty, Duty::Stopped { .. });
            if !vehicle.follow_stops(change) {
                let mut vehicle = self.vehicles.remove(&number).expect("it is still there");
                let stop = change.after[vehicle.stop.min(change.after.len() - 1)];
                let mut leaving = vehicle.leaving_at(stop);
                leaving.sort_by(|a, b| name_order(&a.name).cmp(&name_order(&b.name)));
                self.let_off(vehicle.line, leaving, tick, false);
                self.fail(vehicle, tick);
            } else if self.integrated_fares && was_moving && vehicle.duty == ARRIVED {
                // The route edit relocated a moving vehicle to a surviving stop.
                // It did not actually reach that stop. Complete the existing forced
                // alight for riders due off here without manufacturing a successful
                // arrival at the next open_doors pass. Others remain onboard.
                let leaving = vehicle.leaving_at(change.after[vehicle.stop]);
                relocated.push((vehicle.line, leaving));
            }
        }
        let stranded = self.queues.replan(|cohort| change.replan_wait(cohort));
        let line = self.lines.get_mut(&change.line).expect("the line is there");
        line.schedule.left_behind_weight += weight(&stranded);
        line.last_arrivals.clear();
        // These rides were already replanned above. Queue them after the old
        // waiting groups have been reviewed, at the edit's next-operational tick.
        // No new field, extra fare, refund, or renewed entitlement is required.
        for (line, leaving) in relocated {
            self.let_off(line, leaving, tick, false);
        }
    }
}

impl Vehicle {
    fn drive_on(&mut self, mode: TransitMode, way: Option<usize>, streets: &Streets) {
        let Duty::Driving {
            route,
            step,
            progress,
        } = &mut self.duty
        else {
            return;
        };
        if let Some(way) = way {
            let road = streets.network.road_kind(way);
            *progress += 1;
            if *progress as f64 + TOLERANCE < travel_ticks(mode, road, streets.costs[way]) {
                return;
            }
            *progress = 0;
            *step += 1;
        }
        if *step + 1 >= route.len() {
            self.arrive();
        }
    }

    /// Finds its place among other stops. Returns false if the stop it is at is gone.
    fn follow_stops(&mut self, change: &StopChange) -> bool {
        let position = |stop: StopNumber| change.after.iter().position(|&other| other == stop);
        let current = change.before[self.stop];
        let here = position(current);
        if matches!(self.duty, Duty::Stopped { .. }) {
            self.stop = here.unwrap_or(self.stop);
            return here.is_some();
        }
        let next = self.next_stop().expect("a moving vehicle has a next stop");
        let next = change.before[next];
        let is_beside = |here: usize, next: usize| match self.direction {
            Direction::Forward => here + 1 == next,
            Direction::Reverse => here == next + 1,
        };
        match (here, position(next)) {
            (Some(here), Some(next)) if is_beside(here, next) => self.stop = here,
            _ => {
                let next = change.exit(self.line, next, self.direction);
                self.stop_at(position(next).expect("the stop is left"));
            }
        }
        true
    }
}

impl Streets<'_> {
    /// How long rides from one stop to others take, if they are possible.
    pub(crate) fn ride_ticks(
        &self,
        mode: TransitMode,
        from: usize,
        to: &[usize],
    ) -> Vec<Option<f64>> {
        if mode == TransitMode::Metro {
            let ticks = to
                .iter()
                .map(|&to| metro_ticks(from, to, &self.grid) as f64);
            return ticks.map(Some).collect();
        }
        let doors: Vec<_> = to.iter().map(|&to| self.doors(to)).collect();
        let ends = self.network.ends(doors.iter().flatten().copied());
        let cost = |way| travel_ticks(mode, self.network.road_kind(way), self.costs[way]);
        let starts = self.doors(from);
        let costs =
            self.network
                .costs_from(&mut Board::default(), &starts, &ends, f64::INFINITY, cost);
        let least = |doors: Vec<usize>| {
            let costs = doors.into_iter().filter_map(|door| costs[door]);
            costs.min_by(f64::total_cmp)
        };
        doors.into_iter().map(least).collect()
    }

    /// The quickest way for a transit vehicle from any road at one cell to any road
    /// at another.
    fn quickest(&self, mode: TransitMode, from: usize, to: usize) -> Option<Route> {
        // Ties go by the names of the junctions, such as `n:10,2`.
        let name = |junction: usize| {
            let cell = self.network.junctions()[junction].cell;
            [cell % self.grid.width, cell / self.grid.width].map(|place| Number(place as u64))
        };
        let names =
            |route: &Route| -> Vec<_> { route.junctions.iter().copied().map(name).collect() };
        let beside = |cell| {
            let roads = self.grid.sides(cell);
            let roads = roads.filter_map(|road| self.network.junction_at(road));
            let mut roads: Vec<_> = roads.collect();
            roads.sort_by_key(|&junction| name(junction));
            roads
        };
        let cost = |way| travel_ticks(mode, self.network.road_kind(way), self.costs[way]);
        let mut best: Option<Route> = None;
        for start in beside(from) {
            for end in beside(to) {
                let Some(route) = self.network.cheapest_route(start, end, cost) else {
                    continue;
                };
                let is_better = best.as_ref().is_none_or(|best| {
                    route.cost < best.cost - TOLERANCE
                        || (route.cost - best.cost).abs() <= TOLERANCE
                            && names(&route) < names(best)
                });
                if is_better {
                    best = Some(route);
                }
            }
        }
        best
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timed_connection_window_is_bounded_directional_and_consumed_once() {
        let line = LineNumber::new(1);
        let stop = StopNumber::new(2);
        let platform = Platform {
            line,
            stop,
            direction: Direction::Forward,
        };
        let key = (line, stop, Direction::Forward);
        let mut windows = Connections(BTreeMap::from([(key, BTreeSet::from([7, 12, 17, 22, 24]))]));
        assert_eq!(
            windows.extra(
                Platform {
                    direction: Direction::Reverse,
                    ..platform
                },
                12,
                10
            ),
            0
        );
        assert_eq!(windows.extra(platform, 12, 4), 0);
        assert_eq!(windows.extra(platform, 12, 10), 10);
        assert_eq!(windows.extra(platform, 12, 10), 0);
    }

    #[test]
    fn integrated_fares_only_renews_a_ticket_after_a_real_normal_ride() {
        use crate::city::City;
        use crate::transit::Leg;
        let city = City::market_street_1954().map_err(|e| e.0).unwrap();
        let mut transit = city.transit().clone();
        let (&line, route) = transit.lines.first_key_value().unwrap();
        let stops = route.stops.clone();
        transit.queues.list.clear();
        transit.set_integrated_fares(true);
        let leg = |from, to| Leg {
            line,
            direction: Direction::Forward,
            boarding: from,
            alighting: to,
        };
        let rider = |name: &str, current: Leg| Cohort {
            name: name.to_owned(),
            trip: name.to_owned(),
            weight: 1.0,
            leg: current,
            transfers: vec![leg(stops[1], stops[2])],
            destination: 0,
            waiting_since: 20,
            paid: Some(2.0),
            transfer_since: Some(20),
        };
        transit.let_off(
            line,
            vec![rider("forced", leg(stops[0], stops[1]))],
            50,
            false,
        );
        transit.let_off(
            line,
            vec![rider("phantom", leg(stops[1], stops[1]))],
            50,
            true,
        );
        transit.let_off(
            line,
            vec![rider("completed", leg(stops[0], stops[1]))],
            50,
            true,
        );
        let queued = &transit.queues.list()[0].cohorts;
        let since = |name| {
            queued
                .iter()
                .find(|c| c.name == name)
                .unwrap()
                .transfer_since
        };
        assert_eq!(since("forced"), Some(20));
        assert_eq!(since("phantom"), Some(20));
        assert_eq!(since("completed"), Some(50));
        assert!(queued.iter().all(|c| c.paid.is_none()));
    }

    #[test]
    fn trams_and_brt_pass_a_jam_where_they_have_lanes() {
        let slow = |mode, road: RoadKind| {
            travel_ticks(mode, road, 100.0) / travel_ticks(mode, road, 0.0) > 1.5
        };
        for mode in [TransitMode::Brt, TransitMode::Tram] {
            assert!(slow(mode, RoadKind::Local));
            assert!(!slow(mode, RoadKind::Arterial));
        }
        assert!(slow(TransitMode::Bus, RoadKind::Arterial));
        let closed = travel_ticks(TransitMode::Tram, RoadKind::Arterial, f64::INFINITY);
        assert!(closed.is_infinite());
    }
}
