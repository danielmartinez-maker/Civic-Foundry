//! Transit in saves.

use crate::Invalid;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use prism_domain::js_math::MAX_SAFE_INTEGER;
use prism_domain::transit::{
    Direction, LineLedger, LineSchedule, SavedArrival, SavedCohort, SavedDepot, SavedFleet,
    SavedLedger, SavedLedgers, SavedLeg, SavedLine, SavedLines, SavedPassengers, SavedPlatform,
    SavedRun, SavedSchedule, SavedStop, SavedTransit, SavedTransitDuty, SavedTransitVehicle,
    SavedTransitVehicles, SavedUnit, SavedUnitState, StopKind, TransitMode,
};
use prism_world::drainage::Grid;

use super::fleet::{CONTRACT_UNITS, UNSAFE};
use super::passengers::SPLIT;
use super::{
    Cohort, Depot, Duty, Fleet, Leg, Line, Platform, Queue, Queues, Stop, Transit, Unit, UnitState,
    Vehicle, allowed_fare, allowed_headway, are_distinct, modes, valid_connection_hold,
};
use crate::economy::names::{LineNumber, Number, StopNumber, VehicleNumber};
use crate::network::Network;

const DEPOT: &str = "transit-depot:";
const UNIT: &str = "transit-unit:";
const CONTRACTOR: &str = "depot:regional";

/// The land that stops and depots stand on.
pub(crate) struct Land<'a> {
    pub grid: &'a Grid,
    pub network: &'a Network,
    pub tick: u64,
    /// Cells where something can be built.
    pub is_buildable: &'a dyn Fn(usize) -> bool,
    /// Cells with a zone, or anything besides roads and transit.
    pub is_taken: &'a dyn Fn(usize) -> bool,
}

impl Land<'_> {
    fn open_cell(&self, x: f64, y: f64) -> Option<usize> {
        let cell = self.grid.cell_at(x, y)?;
        let is_open = (self.is_buildable)(cell) && self.network.junction_at(cell).is_none();
        is_open.then_some(cell)
    }

    fn position(&self, cell: usize) -> [f64; 2] {
        [cell % self.grid.width, cell / self.grid.width].map(|place| place as f64)
    }
}

/// What a vehicle is made of, and when it left.
struct Run {
    unit: u64,
    slot_tick: u64,
    departed_tick: u64,
}

impl Transit {
    pub(crate) fn load(saved: SavedTransit, land: &Land) -> Result<Self, Invalid> {
        Self::read(saved, land).ok_or(Invalid("transit"))
    }

    fn read(saved: SavedTransit, land: &Land) -> Option<Self> {
        let network = saved.network;
        let stops = read_stops(&network, land)?;
        let tunnels = read_tunnels(&network, &stops)?;
        let has_tunnels = tunnels.is_some();
        let mut lines = read_lines(network.lines, network.next_line_id, &stops)?;
        read_ledgers(saved.operations, &mut lines)?;
        let (fleet, mut runs) = match saved.fleet {
            Some(fleet) => {
                read_schedules(&fleet.schedules, &mut lines)?;
                read_arrivals(&fleet.last_arrivals, &mut lines)?;
                let is_free = |cell| {
                    !(land.is_taken)(cell) && stops.values().all(|stop: &Stop| stop.cell != cell)
                };
                let depots = read_depots(&fleet, land, is_free)?;
                let units = read_units(&fleet, &depots, &lines)?;
                let runs = read_runs(&fleet.runs, &units)?;
                let fleet = Fleet {
                    depots,
                    units,
                    contract_capacity: fleet.contract_capacity,
                    next_depot: fleet.next_depot_id,
                    next_unit: fleet.next_unit_id,
                };
                (fleet, runs)
            }
            None => lend_fleet(&lines, &saved.vehicles.vehicles)?,
        };
        let mut transit = Self {
            revision: network.revision.floor().max(0.0) as u64,
            integrated_fares: network.integrated_fares.unwrap_or(false),
            stops,
            lines,
            vehicles: BTreeMap::new(),
            queues: Queues {
                list: Vec::new(),
                next_split: saved.passengers.next_split_id,
            },
            fleet,
            next_stop: network.next_stop_id,
            next_line: network.next_line_id,
            next_vehicle: saved.vehicles.next_vehicle_id,
            tunnels: tunnels.unwrap_or_default(),
        };
        if !has_tunnels {
            transit.dig_all();
        }
        for vehicle in saved.vehicles.vehicles {
            let number = given(VehicleNumber::read(&vehicle.id), transit.next_vehicle)?;
            let run = runs.remove(&number)?;
            let vehicle = transit.read_vehicle(vehicle, run, land)?;
            transit.vehicles.insert(number, vehicle);
        }
        for queue in saved.passengers.queues {
            let queue = transit.read_queue(queue, land)?;
            transit.queues.list.extend(queue);
        }
        let riders = transit.vehicles.values().flat_map(|it| &it.onboard);
        let waiting = transit.queues.list.iter().flat_map(|it| &it.cohorts);
        let mut names = HashSet::new();
        let is_valid = runs.is_empty()
            && is_counter(transit.next_stop)
            && is_counter(transit.next_line)
            && is_counter(transit.next_vehicle)
            && is_counter(transit.queues.next_split)
            && riders
                .chain(waiting)
                .all(|cohort| names.insert(&cohort.name));
        is_valid.then_some(transit)
    }

    fn read_vehicle(&self, saved: SavedTransitVehicle, run: Run, land: &Land) -> Option<Vehicle> {
        let line = given(LineNumber::read(&saved.line_id), self.next_line)?;
        let mut route = land.network.route_cells(&saved.road_edge_ids)?;
        // Past the last street, it arrives.
        if saved.current_road_edge_index > saved.road_edge_ids.len() {
            return None;
        }
        let duty = match saved.state {
            SavedTransitDuty::Dwell => {
                route.clear();
                Duty::Stopped {
                    is_serviced: saved.stop_serviced,
                    wait: saved.dwell_remaining_ticks,
                }
            }
            SavedTransitDuty::Moving if modes::mode(saved.mode).load == 0.0 => {
                Duty::Tunnel(saved.dedicated_remaining_ticks)
            }
            SavedTransitDuty::Moving => Duty::Driving {
                route,
                step: saved.current_road_edge_index,
                progress: saved.edge_progress_ticks,
            },
        };
        let onboard = saved.onboard.into_iter();
        let onboard: Option<Vec<_>> = onboard
            .map(|cohort| self.read_cohort(cohort, land.network, land.tick))
            .collect();
        let vehicle = Vehicle {
            line,
            direction: saved.direction_key,
            stop: saved.stop_index,
            duty,
            capacity: saved.capacity,
            onboard: onboard?,
            delay: saved.delay_ticks,
            in_service: saved.in_service_ticks,
            started_tick: saved.run_started_tick,
            has_departed: saved.has_departed_origin,
            unit: run.unit,
            slot_tick: run.slot_tick,
            departed_tick: run.departed_tick,
        };
        let unit = &self.fleet.units[&run.unit];
        let stops = &self.lines.get(&line)?.stops;
        let has_next = || vehicle.next_stop().is_some_and(|next| next < stops.len());
        let is_valid = unit.line == line
            && unit.mode == saved.mode
            && vehicle.stop < stops.len()
            && (matches!(vehicle.duty, Duty::Stopped { .. }) || has_next())
            && vehicle.capacity > 0
            && is_amount(vehicle.delay)
            && vehicle.onboard.iter().all(|cohort| cohort.leg.line == line);
        is_valid.then_some(vehicle)
    }

    /// `Some(None)` if nobody is there.
    fn read_queue(&self, saved: SavedPlatform, land: &Land) -> Option<Option<Queue>> {
        let platform = Platform {
            stop: given(StopNumber::read(&saved.stop_id), self.next_stop)?,
            line: given(LineNumber::read(&saved.line_id), self.next_line)?,
            direction: saved.direction_key,
        };
        let is_there = self.stops.contains_key(&platform.stop)
            && self.lines.contains_key(&platform.line)
            && self.queues.list.iter().all(|it| it.platform != platform);
        let cohorts = saved.cohorts.into_iter();
        let cohorts: Option<Vec<_>> = cohorts
            .map(|cohort| self.read_cohort(cohort, land.network, land.tick))
            .collect();
        let mut cohorts = cohorts?;
        let is_valid = is_there
            && cohorts
                .iter()
                .all(|cohort| Platform::of(&cohort.leg) == platform);
        for cohort in &mut cohorts {
            cohort.paid = None;
        }
        cohorts.sort_by(|a, b| a.order().cmp(&b.order()));
        let queue = Queue { platform, cohorts };
        is_valid.then(|| (!queue.cohorts.is_empty()).then_some(queue))
    }

    /// Reads people who travel, if all they refer to is there.
    pub fn read_cohort(&self, saved: SavedCohort, network: &Network, tick: u64) -> Option<Cohort> {
        let read_leg = |saved: &SavedLeg| {
            let leg = Leg {
                line: given(LineNumber::read(&saved.line_id), self.next_line)?,
                direction: saved.direction_key,
                boarding: given(StopNumber::read(&saved.boarding_stop_id), self.next_stop)?,
                alighting: given(StopNumber::read(&saved.alighting_stop_id), self.next_stop)?,
            };
            self.has_leg(&leg).then_some(leg)
        };
        let transfers: Option<_> = saved.transfer_legs.iter().map(read_leg).collect();
        let is_split = saved.id.starts_with(SPLIT);
        let is_valid = !saved.id.is_empty()
            && !saved.person_trip_id.is_empty()
            && (!is_split || read_number(SPLIT, &saved.id, self.queues.next_split).is_some())
            && saved.traveler_weight.is_finite()
            && saved.traveler_weight > 0.0
            && saved.enqueued_tick <= MAX_SAFE_INTEGER as u64
            && saved.paid_fare.is_none_or(is_amount)
            && saved.transfer_since.is_none_or(|since| {
                self.integrated_fares && since <= tick && since <= saved.enqueued_tick
            });
        let cohort = Cohort {
            leg: read_leg(&saved.leg)?,
            transfers: transfers?,
            destination: network.node_cell(&saved.destination_road_node_id)?,
            name: saved.id,
            trip: saved.person_trip_id,
            weight: saved.traveler_weight,
            waiting_since: saved.enqueued_tick,
            paid: saved.paid_fare,
            transfer_since: saved.transfer_since,
        };
        is_valid.then_some(cohort)
    }

    pub(crate) fn saved(&self, land: &Land) -> SavedTransit {
        let mut queues: Vec<_> = self.queues.list.iter().collect();
        queues.sort_by_cached_key(|queue| queue.platform.name());
        let queues = queues.into_iter().map(|queue| SavedPlatform {
            stop_id: stop_id(queue.platform.stop),
            line_id: line_id(queue.platform.line),
            direction_key: queue.platform.direction,
            cohorts: save_cohorts(&queue.cohorts, land.network),
        });
        let vehicles = self.vehicles.iter();
        let vehicles = vehicles.map(|(&number, it)| self.save_vehicle(number, it, land.network));
        let ledgers = self.lines.iter().map(|(&number, line)| SavedLedger {
            line_id: line_id(number),
            ledger: line.ledger.clone(),
        });
        SavedTransit {
            network: self.save_network(land),
            passengers: SavedPassengers {
                next_split_id: self.queues.next_split,
                queues: queues.collect(),
            },
            vehicles: SavedTransitVehicles {
                next_vehicle_id: self.next_vehicle,
                vehicles: vehicles.collect(),
            },
            operations: SavedLedgers {
                lines: ledgers.collect(),
            },
            fleet: Some(self.save_fleet(land)),
        }
    }

    fn save_network(&self, land: &Land) -> SavedLines {
        let stops = self.stops.iter().map(|(&number, stop)| {
            let [x, y] = land.position(stop.cell);
            SavedStop {
                id: stop_id(number),
                kind: stop.kind,
                x,
                y,
                interior_access: stop.interior_access,
            }
        });
        let lines = self.lines.iter().map(|(&number, line)| SavedLine {
            id: line_id(number),
            name: line.name.clone(),
            mode: line.mode,
            stop_ids: line.stops.iter().copied().map(stop_id).collect(),
            headway_ticks: line.headway as f64,
            fare: line.fare,
            enabled: line.is_enabled,
            connection_hold_ticks: line.connection_hold_ticks,
        });
        let has_metro = (self.stops.values()).any(|it| it.kind == StopKind::MetroStation);
        let tunnels = self.tunnels.iter().map(|pair| pair.map(stop_id));
        SavedLines {
            tunnels: has_metro.then(|| tunnels.collect()),
            revision: self.revision as f64,
            integrated_fares: self.integrated_fares.then_some(true),
            next_stop_id: self.next_stop,
            next_line_id: self.next_line,
            stops: stops.collect(),
            lines: lines.collect(),
        }
    }

    fn save_vehicle(
        &self,
        number: VehicleNumber,
        vehicle: &Vehicle,
        network: &Network,
    ) -> SavedTransitVehicle {
        let mut saved = SavedTransitVehicle {
            id: vehicle_id(number),
            line_id: line_id(vehicle.line),
            mode: self.lines[&vehicle.line].mode,
            direction_key: vehicle.direction,
            stop_index: vehicle.stop,
            state: SavedTransitDuty::Moving,
            capacity: vehicle.capacity,
            onboard: save_cohorts(&vehicle.onboard, network),
            dwell_remaining_ticks: 0,
            stop_serviced: false,
            road_edge_ids: Vec::new(),
            current_road_edge_index: 0,
            edge_progress_ticks: 0,
            dedicated_remaining_ticks: 0,
            delay_ticks: vehicle.delay,
            in_service_ticks: vehicle.in_service,
            run_started_tick: vehicle.started_tick,
            has_departed_origin: vehicle.has_departed,
        };
        match &vehicle.duty {
            &Duty::Stopped { is_serviced, wait } => {
                saved.state = SavedTransitDuty::Dwell;
                saved.stop_serviced = is_serviced;
                saved.dwell_remaining_ticks = wait;
            }
            &Duty::Tunnel(ticks) => saved.dedicated_remaining_ticks = ticks,
            Duty::Driving {
                route,
                step,
                progress,
            } => {
                saved.road_edge_ids = network.edge_names(route);
                saved.current_road_edge_index = *step;
                saved.edge_progress_ticks = *progress;
            }
        }
        saved
    }

    fn save_fleet(&self, land: &Land) -> SavedFleet {
        let fleet = &self.fleet;
        let depots = fleet.depots.iter().map(|(&number, depot)| {
            let [x, y] = land.position(depot.cell);
            SavedDepot {
                id: depot_id(Some(number)),
                kind: depot.kind,
                x,
                y,
            }
        });
        let runs = self.vehicles.iter().map(|(&number, vehicle)| SavedRun {
            vehicle_id: vehicle_id(number),
            unit_id: unit_id(vehicle.unit),
            line_id: line_id(vehicle.line),
            slot_tick: vehicle.slot_tick,
            departed_tick: vehicle.departed_tick,
        });
        let schedules = self.lines.iter().map(|(&number, line)| SavedSchedule {
            line_id: line_id(number),
            schedule: line.schedule.clone(),
        });
        let arrivals = self.lines.iter().flat_map(|(&number, line)| {
            let arrivals = line.last_arrivals.iter();
            arrivals.map(move |(&(direction, stop), &tick)| SavedArrival {
                key: format!(
                    "{}|{}|{}",
                    line_id(number),
                    direction_name(direction),
                    stop.0
                ),
                tick,
            })
        });
        SavedFleet {
            contract_capacity: fleet.contract_capacity,
            next_depot_id: fleet.next_depot,
            next_unit_id: fleet.next_unit,
            depots: depots.collect(),
            units: fleet.units.iter().map(save_unit).collect(),
            runs: runs.collect(),
            schedules: schedules.collect(),
            last_arrivals: arrivals.collect(),
        }
    }
}

impl Platform {
    /// The game's name, which decides the order of queues.
    pub(super) fn name(&self) -> String {
        let direction = direction_name(self.direction);
        format!("{}|{}|{direction}", stop_id(self.stop), line_id(self.line))
    }
}

fn read_stops(saved: &SavedLines, land: &Land) -> Option<BTreeMap<StopNumber, Stop>> {
    let mut stops = BTreeMap::new();
    let mut cells = HashSet::new();
    for stop in &saved.stops {
        let number = given(StopNumber::read(&stop.id), saved.next_stop_id)?;
        let cell = land.open_cell(stop.x, stop.y)?;
        let mut sides = land.grid.sides(cell);
        let is_beside_road = sides.any(|side| land.network.junction_at(side).is_some());
        let kind = stop.kind;
        if !is_beside_road || (kind != StopKind::MetroStation && stop.interior_access.is_some()) {
            return None;
        }
        let runtime = Stop {
            kind,
            cell,
            interior_access: stop.interior_access,
        };
        if stops.insert(number, runtime).is_some() || !cells.insert(cell) {
            return None;
        }
    }
    Some(stops)
}

/// `None` if there are tunnels that cannot be.
fn read_tunnels(
    saved: &SavedLines,
    stops: &BTreeMap<StopNumber, Stop>,
) -> Option<Option<BTreeSet<[StopNumber; 2]>>> {
    let Some(saved) = &saved.tunnels else {
        return Some(None);
    };
    let mut tunnels = BTreeSet::new();
    for [from, to] in saved {
        let [from, to] = [StopNumber::read(from)?, StopNumber::read(to)?];
        let is_station = |stop| {
            let stop = stops.get(&stop);
            stop.is_some_and(|it: &Stop| it.kind == StopKind::MetroStation)
        };
        let is_valid = from < to && is_station(from) && is_station(to);
        if !is_valid || !tunnels.insert([from, to]) {
            return None;
        }
    }
    Some(Some(tunnels))
}

fn read_lines(
    saved: Vec<SavedLine>,
    next: u64,
    known: &BTreeMap<StopNumber, Stop>,
) -> Option<BTreeMap<LineNumber, Line>> {
    let mut lines = BTreeMap::new();
    for saved in saved {
        let number = given(LineNumber::read(&saved.id), next)?;
        let kind = modes::mode(saved.mode).stop;
        let stops = saved.stop_ids.iter().map(|id| {
            let number = StopNumber::read(id)?;
            known.get(&number).filter(|stop| stop.kind == kind)?;
            Some(number)
        });
        let stops: Vec<_> = stops.collect::<Option<_>>()?;
        let is_distinct = are_distinct(&stops);
        if !valid_connection_hold(saved.mode, saved.connection_hold_ticks) {
            return None;
        }
        let line = Line {
            name: saved.name,
            mode: saved.mode,
            headway: allowed_headway(saved.headway_ticks),
            fare: allowed_fare(saved.fare),
            is_enabled: saved.enabled && stops.len() >= 2,
            connection_hold_ticks: saved.connection_hold_ticks,
            stops,
            ledger: LineLedger::default(),
            schedule: LineSchedule::default(),
            last_arrivals: BTreeMap::new(),
        };
        if !is_distinct || lines.insert(number, line).is_some() {
            return None;
        }
    }
    Some(lines)
}

/// The lines that have a ledger. New lines get one when the city runs.
pub(crate) fn lines_with_ledgers(saved: &SavedLedgers) -> HashSet<LineNumber> {
    let lines = saved.lines.iter();
    lines
        .filter_map(|ledger| LineNumber::read(&ledger.line_id))
        .collect()
}

fn read_ledgers(saved: SavedLedgers, lines: &mut BTreeMap<LineNumber, Line>) -> Option<()> {
    let mut seen = HashSet::new();
    for SavedLedger { line_id, ledger } in saved.lines {
        let number = LineNumber::read(&line_id)?;
        let amounts = [
            ledger.boardings,
            ledger.completed_passenger_weight,
            ledger.fare_revenue,
            ledger.delay_ticks,
            ledger.operating_cost,
        ];
        lines.get_mut(&number)?.ledger = ledger;
        if !amounts.into_iter().all(is_amount) || !seen.insert(number) {
            return None;
        }
    }
    Some(())
}

fn read_schedules(saved: &[SavedSchedule], lines: &mut BTreeMap<LineNumber, Line>) -> Option<()> {
    let mut seen = HashSet::new();
    for SavedSchedule { line_id, schedule } in saved {
        let number = LineNumber::read(line_id)?;
        let line = lines.get_mut(&number)?;
        let is_valid = (schedule.connection_hold_ticks == 0 || line.mode == TransitMode::Metro)
            && schedule.on_time_arrivals <= schedule.arrivals
            && schedule.bunched_arrivals <= schedule.arrivals
            && schedule.missed_slots <= schedule.scheduled_runs
            && schedule.connection_hold_ticks <= schedule.hold_ticks
            && is_amount(schedule.arrival_lateness_ticks)
            && is_amount(schedule.left_behind_weight)
            && seen.insert(number);
        line.schedule = schedule.clone();
        if !is_valid {
            return None;
        }
    }
    Some(())
}

fn read_arrivals(saved: &[SavedArrival], lines: &mut BTreeMap<LineNumber, Line>) -> Option<()> {
    for SavedArrival { key, tick } in saved {
        let (line, place) = key.split_once('|')?;
        let (direction, stop) = place.split_once('|')?;
        let mut directions = [Direction::Forward, Direction::Reverse].into_iter();
        let direction = directions.find(|&it| direction_name(it) == direction)?;
        let position: u64 = stop.parse().ok()?;
        let is_same = position.to_string() == stop;
        let line = lines.get_mut(&LineNumber::read(line)?)?;
        let at = (direction, Number(position));
        if !is_same || line.last_arrivals.insert(at, *tick).is_some() {
            return None;
        }
    }
    Some(())
}

fn read_depots(
    saved: &SavedFleet,
    land: &Land,
    is_free: impl Fn(usize) -> bool,
) -> Option<BTreeMap<u64, Depot>> {
    let mut depots = BTreeMap::new();
    let mut cells = HashSet::new();
    for depot in &saved.depots {
        let number = read_number(DEPOT, &depot.id, saved.next_depot_id)?;
        let cell = land.open_cell(depot.x, depot.y)?;
        let kind = depot.kind;
        let is_new = depots.insert(number, Depot { kind, cell }).is_none() && cells.insert(cell);
        if !is_new || !is_free(cell) {
            return None;
        }
    }
    is_counter(saved.next_depot_id).then_some(depots)
}

fn read_units(
    saved: &SavedFleet,
    depots: &BTreeMap<u64, Depot>,
    lines: &BTreeMap<LineNumber, Line>,
) -> Option<BTreeMap<u64, Unit>> {
    let mut units = BTreeMap::new();
    for unit in &saved.units {
        let number = read_number(UNIT, &unit.id, saved.next_unit_id)?;
        let depot = match unit.depot_id.as_str() {
            CONTRACTOR => None,
            id => Some(Number::read(DEPOT, id)?.0),
        };
        let line = LineNumber::read(&unit.line_id)?;
        let state = match (unit.state, &unit.vehicle_id) {
            (SavedUnitState::Ready, None) => UnitState::Ready,
            (SavedUnitState::InService, Some(vehicle)) => {
                UnitState::InService(VehicleNumber::read(vehicle)?)
            }
            (SavedUnitState::AwaitingBay, None) => UnitState::AwaitingBay,
            (SavedUnitState::Maintenance, None) => UnitState::Maintenance,
            _ => return None,
        };
        let is_safe = state != UnitState::Ready || unit.condition >= UNSAFE;
        let is_valid = depot.is_none_or(|depot| depots.contains_key(&depot))
            && lines.get(&line)?.mode == unit.mode
            && (0.0..=100.0).contains(&unit.condition)
            && is_safe;
        let unit = Unit {
            depot,
            line,
            mode: unit.mode,
            condition: unit.condition,
            state,
            remaining: unit.remaining_ticks,
            service_start: unit.service_start_tick,
        };
        if !is_valid || units.insert(number, unit).is_some() {
            return None;
        }
    }
    is_counter(saved.next_unit_id).then_some(units)
}

/// Every unit in service has a run, and the other way around.
fn read_runs(
    saved: &[SavedRun],
    units: &BTreeMap<u64, Unit>,
) -> Option<HashMap<VehicleNumber, Run>> {
    let mut runs = HashMap::new();
    for saved in saved {
        let vehicle = VehicleNumber::read(&saved.vehicle_id)?;
        let unit = Number::read(UNIT, &saved.unit_id)?.0;
        let known = units.get(&unit)?;
        let is_valid = known.state == UnitState::InService(vehicle)
            && line_id(known.line) == saved.line_id
            && saved.departed_tick >= saved.slot_tick;
        let run = Run {
            unit,
            slot_tick: saved.slot_tick,
            departed_tick: saved.departed_tick,
        };
        if !is_valid || runs.insert(vehicle, run).is_some() {
            return None;
        }
    }
    let is_busy = |unit: &&Unit| matches!(unit.state, UnitState::InService(_));
    (units.values().filter(is_busy).count() == runs.len()).then_some(runs)
}

/// Lets the contractor run everything, as in saves that know no depots.
fn lend_fleet(
    lines: &BTreeMap<LineNumber, Line>,
    vehicles: &[SavedTransitVehicle],
) -> Option<(Fleet, HashMap<VehicleNumber, Run>)> {
    let limits = lines.values().map(|line| line.ledger.fleet_limit);
    let wanted = limits.fold(0, u64::saturating_add);
    let mut fleet = Fleet {
        contract_capacity: CONTRACT_UNITS.max(wanted).max(vehicles.len() as u64),
        ..Fleet::default()
    };
    let mut runs = BTreeMap::new();
    for vehicle in vehicles {
        runs.insert(VehicleNumber::read(&vehicle.id)?, vehicle);
    }
    let is_distinct = runs.len() == vehicles.len();
    let runs = runs.into_iter().map(|(number, vehicle)| {
        let line = LineNumber::read(&vehicle.line_id)?;
        let tick = vehicle.run_started_tick;
        let unit = fleet.add_unit(Unit {
            state: UnitState::InService(number),
            service_start: tick,
            ..Unit::new(None, line, lines.get(&line)?.mode)
        });
        let run = Run {
            unit,
            slot_tick: tick,
            departed_tick: tick,
        };
        Some((number, run))
    });
    let runs = runs.collect::<Option<_>>()?;
    is_distinct.then_some((fleet, runs))
}

/// The number in a name that was given before the next one.
fn read_number(prefix: &str, name: &str, next: u64) -> Option<u64> {
    let number = Number::read(prefix, name)?.0;
    (number < next).then_some(number)
}

/// A number that was given before the next one.
fn given<T: Copy + Into<u64>>(number: Option<T>, next: u64) -> Option<T> {
    number.filter(|&number| number.into() < next)
}

fn is_counter(next: u64) -> bool {
    (1..=MAX_SAFE_INTEGER as u64).contains(&next)
}

fn is_amount(value: f64) -> bool {
    value.is_finite() && value >= 0.0
}

fn save_cohorts(cohorts: &[Cohort], network: &Network) -> Vec<SavedCohort> {
    let save_leg = |leg: &Leg| SavedLeg {
        line_id: line_id(leg.line),
        direction_key: leg.direction,
        boarding_stop_id: stop_id(leg.boarding),
        alighting_stop_id: stop_id(leg.alighting),
    };
    let cohorts = cohorts.iter().map(|cohort| SavedCohort {
        id: cohort.name.clone(),
        person_trip_id: cohort.trip.clone(),
        traveler_weight: cohort.weight,
        leg: save_leg(&cohort.leg),
        destination_road_node_id: network.node_name(cohort.destination),
        enqueued_tick: cohort.waiting_since,
        transfer_legs: cohort.transfers.iter().map(save_leg).collect(),
        paid_fare: cohort.paid,
        transfer_since: cohort.transfer_since,
    });
    cohorts.collect()
}

fn save_unit((&number, unit): (&u64, &Unit)) -> SavedUnit {
    let (state, vehicle) = match unit.state {
        UnitState::Ready => (SavedUnitState::Ready, None),
        UnitState::InService(vehicle) => (SavedUnitState::InService, Some(vehicle)),
        UnitState::AwaitingBay => (SavedUnitState::AwaitingBay, None),
        UnitState::Maintenance => (SavedUnitState::Maintenance, None),
    };
    SavedUnit {
        id: unit_id(number),
        depot_id: depot_id(unit.depot),
        line_id: line_id(unit.line),
        mode: unit.mode,
        condition: unit.condition,
        state,
        remaining_ticks: unit.remaining,
        vehicle_id: vehicle.map(vehicle_id),
        service_start_tick: unit.service_start,
    }
}

fn direction_name(direction: Direction) -> &'static str {
    match direction {
        Direction::Forward => "forward",
        Direction::Reverse => "reverse",
    }
}

fn stop_id(number: StopNumber) -> String {
    number.to_string()
}

pub(crate) fn line_id(number: LineNumber) -> String {
    number.to_string()
}

pub(crate) fn vehicle_id(number: VehicleNumber) -> String {
    number.to_string()
}

fn unit_id(number: u64) -> String {
    format!("{UNIT}{number}")
}

fn depot_id(number: Option<u64>) -> String {
    number.map_or_else(
        || CONTRACTOR.to_owned(),
        |number| format!("{DEPOT}{number}"),
    )
}
