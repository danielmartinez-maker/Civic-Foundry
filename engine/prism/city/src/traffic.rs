//! Cars on their way.

use std::collections::{HashMap, HashSet, VecDeque};
use std::hash::{BuildHasher, BuildHasherDefault};
use std::sync::{Arc, OnceLock};

use prism_domain::cadastre::id_order::compare_ids;
use prism_domain::compat::city_save::{
    SavedOutcome, SavedPurpose, SavedTraffic, SavedVehicle, SavedVehicleStatus,
};
use prism_domain::js_math::MAX_SAFE_INTEGER;

use crate::congestion::{Congestion, TrafficReport};
use crate::ecs::{Quick, Shared, Workers};
use crate::junctions::{Junctions, Queued};
use crate::levels::Levels;
use crate::network::Network;
use crate::obstructions::Effect;
use crate::planner::{Mover, Plan, Planner, STREETS_FORESEEN, Start};
use crate::records::given_number;

const TOLERANCE: f64 = 1e-9;
const RECENT_OUTCOMES: usize = 128;
/// Vehicles wait their turn where more streets than this leave.
pub(crate) const STREETS_WITHOUT_QUEUE: usize = 2;
/// Each driver only looks for a better way every so many times that some do.
const LOOKS_PER_TURN: u64 = 30;
const EPOCH_TICKS: u64 = 10;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Purpose {
    Commute,
    Shopping,
}

impl Purpose {
    /// How long a car stays parked. Commuters are gone when they come the next time.
    pub(crate) fn parking_ticks(self) -> u64 {
        match self {
            Self::Commute => 60,
            Self::Shopping => 25,
        }
    }

    /// A place that is this far away, with the time at junctions, is as good as out of reach.
    pub(crate) fn longest_ticks(self) -> f64 {
        match self {
            Self::Commute => 360.0,
            Self::Shopping => 270.0,
        }
    }

    /// Nobody leaves home if every way takes this long. A bad way to work is no reason to give
    /// up a job at once, while shopping can wait.
    pub(crate) fn most_ticks(self) -> f64 {
        match self {
            Self::Commute => 720.0,
            Self::Shopping => 405.0,
        }
    }
}

impl From<SavedPurpose> for Purpose {
    fn from(saved: SavedPurpose) -> Self {
        match saved {
            SavedPurpose::Commute => Self::Commute,
            SavedPurpose::Shopping => Self::Shopping,
        }
    }
}

impl From<Purpose> for SavedPurpose {
    fn from(purpose: Purpose) -> Self {
        match purpose {
            Purpose::Commute => Self::Commute,
            Purpose::Shopping => Self::Shopping,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Trip {
    pub id: String,
    pub purpose: Purpose,
    /// How many travelers it stands for.
    pub weight: f64,
    /// The names of the buildings.
    pub origin: String,
    pub destination: String,
}

/// A car on its way, to show it on the map.
#[derive(Clone, Copy, Debug)]
pub(crate) struct CarView<'a> {
    pub id: &'a str,
    pub way: usize,
    /// Ticks on this carriageway.
    pub progress: f64,
    pub is_queued: bool,
}

#[derive(Clone, Debug, PartialEq)]
struct Vehicle {
    // Copies of the city share what stays the same on the way.
    id: Arc<str>,
    /// The number in there.
    number: u64,
    trip: Shared<Trip>,
    /// That of the trip. Every tick asks for it, and here it is next to the rest.
    weight: f64,
    /// See `mark_of`.
    origin: u64,
    /// Next to each other. Vehicles are always on their way from one to the next.
    cells: Shared<Vec<usize>>,
    /// The position in `cells` that it left last.
    at: usize,
    /// The carriageway it is on, or `GONE`. It follows from `cells`, but many ask for it.
    on: usize,
    /// Ticks since then.
    progress: f64,
    departed: u64,
    delay: u64,
    free_flow_ticks: f64,
    is_queued: bool,
}

/// Tells nearly all names of buildings apart, and is much faster to compare.
fn mark_of(building: &str) -> u64 {
    BuildHasherDefault::<Quick>::default().hash_one(building)
}

/// The carriageway of a vehicle whose street is gone.
const GONE: usize = usize::MAX;

impl Vehicle {
    fn way(&self, network: &Network) -> usize {
        debug_assert_eq!(self.on, way(network, &self.cells[self.at..]));
        self.on
    }

    /// The same, or `None` if its street is gone.
    fn way_if_there(&self) -> Option<usize> {
        Some(self.on).filter(|&on| on != GONE)
    }

    /// Finds out its carriageway in a network with other numbers.
    fn follow_network(&mut self, network: &Network) {
        let way = network.way_through([self.from(), self.through()]);
        self.on = way.unwrap_or(GONE);
    }

    /// The carriageways after the one it is on.
    fn ahead(&self, network: &Network) -> Vec<usize> {
        self.streets_ahead(network).collect()
    }

    fn streets_ahead(&self, network: &Network) -> impl Iterator<Item = usize> {
        let cells = self.cells[self.at + 1..].windows(2);
        cells.map(|cells| way(network, cells))
    }

    /// Whether its way soon leads to a junction where cars are foreseen. For cities that
    /// know flows.
    fn is_foreseen(&self, planner: &Planner, network: &Network) -> bool {
        let soon = self.cells[self.at..].iter().take(STREETS_FORESEEN + 2);
        let mut junctions = soon.filter_map(|&cell| network.junction_at(cell));
        junctions.any(|junction| planner.is_watched(junction))
    }

    /// Goes another way after the street it is on.
    fn turn_off(&mut self, network: &Network, ways: &[usize]) {
        self.cells.truncate(self.at + 2);
        let ends = ways.iter().map(|&way| network.ends_of(way)[1]);
        self.cells.extend(ends);
    }

    /// The cell it left last.
    fn from(&self) -> usize {
        self.cells[self.at]
    }

    /// The cell it goes to.
    fn through(&self) -> usize {
        self.cells[self.at + 1]
    }

    /// `way` is the next carriageway.
    fn move_on(&mut self, way: usize) {
        self.at += 1;
        self.on = way;
        self.progress = 0.0;
        self.is_queued = false;
    }

    fn arrive(self, tick: u64) -> Outcome {
        let ticks = f64::max(self.free_flow_ticks, self.ticks_until(tick));
        self.end(true, ticks)
    }

    fn fail(self, tick: u64) -> Outcome {
        let ticks = f64::max(1.0, self.ticks_until(tick));
        self.end(false, ticks)
    }

    fn ticks_until(&self, tick: u64) -> f64 {
        tick as f64 - self.departed as f64 + 1.0
    }

    fn end(self, success: bool, actual_ticks: f64) -> Outcome {
        Outcome {
            trip: self.trip.id.clone(),
            purpose: self.trip.purpose,
            weight: self.trip.weight,
            success,
            free_flow_ticks: self.free_flow_ticks,
            actual_ticks,
        }
    }
}

/// How a trip ended.
#[derive(Clone, Debug, PartialEq)]
pub struct Outcome {
    pub trip: String,
    pub purpose: Purpose,
    pub weight: f64,
    pub success: bool,
    pub free_flow_ticks: f64,
    pub actual_ticks: f64,
}

impl Outcome {
    pub(crate) fn weighted_ticks(&self) -> f64 {
        self.actual_ticks * self.weight
    }
}

/// A saved vehicle is not on a street, turns back, or shares its name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvalidTraffic;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TripRefusal {
    /// The carriageways do not follow each other, or turn back.
    BrokenRoute,
    NoNamesLeft,
}

/// What is on the streets besides cars, during a step.
pub struct Surroundings<'a> {
    /// Travelers in vehicles that the city does not know of, by carriageway.
    pub loads: &'a [f64],
    /// What obstructions do to each carriageway.
    pub effects: &'a [Effect],
    /// Junctions where pedestrians cross.
    pub crossings: &'a HashSet<usize>,
    /// See `Tolls::prices`.
    pub tolls: &'a [f64],
}

impl Surroundings<'_> {
    fn closed_to_cars(&self, way: usize) -> bool {
        let effect = self.effects[way];
        effect.is_closed() || effect.has_no_lanes
    }

    /// What a vehicle pays when it leaves a carriageway.
    fn toll(&self, way: usize, vehicle: &Vehicle) -> f64 {
        self.tolls
            .get(way)
            .map_or(0.0, |toll| toll * vehicle.weight)
    }
}

/// The carriageway and the weight of each vehicle, in their order. Many ask for them in the
/// same tick. Every change of vehicles forgets them, and copies need not be alike in having them.
#[derive(Clone, Debug, Default)]
struct Ways(OnceLock<Arc<[(usize, f64)]>>);

impl PartialEq for Ways {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

/// Positions in the network are those of the one that `repair` saw last.
#[derive(Clone, Debug, PartialEq)]
pub struct Traffic {
    /// In the order of their names, in which weights have to be added up.
    vehicles: Vec<Vehicle>,
    /// Those who set off together, see `set_off`.
    ready: Vec<Vehicle>,
    /// The last ones, oldest first.
    outcomes: VecDeque<Outcome>,
    next_number: u64,
    completed: u64,
    failed: u64,
    /// Rises when routes should be looked for again.
    epoch: u64,
    /// One per carriageway.
    streets: Vec<Congestion>,
    ways: Ways,
}

impl Traffic {
    pub fn load(saved: SavedTraffic, network: &Network) -> Result<Self, InvalidTraffic> {
        let limit = MAX_SAFE_INTEGER as u64;
        if !(1..=limit).contains(&saved.next_vehicle_id) {
            return Err(InvalidTraffic);
        }
        let mut traffic = Self {
            ready: Vec::new(),
            vehicles: Vec::with_capacity(saved.vehicles.len()),
            outcomes: saved.outcomes.into_iter().map(load_outcome).collect(),
            next_number: saved.next_vehicle_id,
            completed: whole(saved.completed_trips),
            failed: whole(saved.failed_trips),
            epoch: whole(saved.congestion_epoch),
            streets: Vec::new(),
            ways: Ways::default(),
        };
        let mut names = HashSet::new();
        for saved in saved.vehicles {
            let is_new = names.insert(saved.id.clone());
            let number = given_number("vehicle:", &saved.id);
            if !is_new || number.is_some_and(|number| number >= traffic.next_number as f64) {
                return Err(InvalidTraffic);
            }
            let vehicle = load_vehicle(saved, network)?;
            traffic.vehicles.push(vehicle);
        }
        traffic.vehicles.sort_by(|a, b| compare_ids(&a.id, &b.id));
        traffic.refresh(network, &[]);
        Ok(traffic)
    }

    /// As a save's `traffic`, with vehicles in the order of their names.
    pub fn saved(&self, network: &Network) -> SavedTraffic {
        SavedTraffic {
            vehicles: self
                .vehicles
                .iter()
                .map(|vehicle| save_vehicle(vehicle, network))
                .collect(),
            outcomes: self.outcomes.iter().map(save_outcome).collect(),
            next_vehicle_id: self.next_number,
            completed_trips: self.completed as f64,
            failed_trips: self.failed as f64,
            congestion_epoch: self.epoch as f64,
        }
    }

    /// Sends a trip along carriageways. Nobody goes if it stands for nobody, and
    /// without a route it has already arrived.
    pub fn submit(
        &mut self,
        network: &Network,
        trip: Trip,
        route: &[usize],
        tick: u64,
    ) -> Result<(), TripRefusal> {
        let sent = self.prepare(network, trip, route, tick);
        self.set_off();
        sent
    }

    /// Lets everybody set off who got ready. To put many in line at once is much faster than one
    /// after the other.
    pub(crate) fn set_off(&mut self) {
        if self.ready.is_empty() {
            return;
        }
        let mut ready = std::mem::take(&mut self.ready);
        ready.sort_by(|a, b| compare_ids(&a.id, &b.id));
        let mut all = Vec::with_capacity(self.vehicles.len() + ready.len());
        let mut line = std::mem::take(&mut self.vehicles);
        // From the last one on, so that those before keep their places until they move.
        let mut parts = Vec::with_capacity(ready.len());
        for vehicle in ready.into_iter().rev() {
            let place = line.partition_point(|other| compare_ids(&other.id, &vehicle.id).is_lt());
            parts.push((vehicle, line.split_off(place)));
        }
        all.append(&mut line);
        for (vehicle, mut after) in parts.into_iter().rev() {
            all.push(vehicle);
            all.append(&mut after);
        }
        self.vehicles = all;
    }

    /// Like `submit`, but nobody sets off before `set_off`.
    pub(crate) fn prepare(
        &mut self,
        network: &Network,
        trip: Trip,
        route: &[usize],
        tick: u64,
    ) -> Result<(), TripRefusal> {
        self.ways = Ways::default();
        // Also if it is not a number, unlike the game.
        if trip.weight.is_nan() || trip.weight <= 0.0 {
            return Ok(());
        }
        let Some(&first) = route.first() else {
            self.completed += 1;
            self.record(Outcome {
                trip: trip.id,
                purpose: trip.purpose,
                weight: trip.weight,
                success: true,
                free_flow_ticks: 0.0,
                actual_ticks: 0.0,
            });
            return Ok(());
        };
        let ways = network.carriageways();
        let follows = |pair: &[usize]| ways[pair[0]].to == ways[pair[1]].from;
        let cells: Vec<_> = std::iter::once(ways[first].from)
            .chain(route.iter().map(|&way| ways[way].to))
            .map(|junction| network.junctions()[junction].cell)
            .collect();
        if !route.windows(2).all(follows) {
            return Err(TripRefusal::BrokenRoute);
        }
        if self.next_number >= MAX_SAFE_INTEGER as u64 {
            return Err(TripRefusal::NoNamesLeft);
        }
        let number = self.next_number;
        self.next_number += 1;
        let vehicle = Vehicle {
            id: format!("vehicle:{number}").into(),
            number,
            weight: trip.weight,
            origin: mark_of(&trip.origin),
            trip: trip.into(),
            cells: cells.into(),
            at: 0,
            on: first,
            progress: 0.0,
            departed: tick,
            delay: 0,
            free_flow_ticks: route.iter().fold(0.0, |sum, &way| {
                sum + network.road_kind(way).free_flow_ticks()
            }),
            is_queued: false,
        };
        self.ready.push(vehicle);
        Ok(())
    }

    /// Moves everybody on by a tick. Returns the tolls that they paid.
    pub fn step(
        &mut self,
        network: &Network,
        junctions: &mut Junctions,
        tick: u64,
        around: &Surroundings,
    ) -> f64 {
        self.step_with(&Workers::default(), network, junctions, tick, around)
    }

    /// The same with the help of several cores.
    pub(crate) fn step_with(
        &mut self,
        cores: &Workers,
        network: &Network,
        junctions: &mut Junctions,
        tick: u64,
        around: &Surroundings,
    ) -> f64 {
        self.ways = Ways::default();
        self.fail_lost(cores, junctions, tick);
        let has_closed = (0..around.effects.len()).any(|way| around.closed_to_cars(way));
        for vehicle in &mut self.vehicles {
            if vehicle.is_queued {
                // A closure may have begun since this vehicle joined the queue.
                // Withdraw its turn request before the junction can release it.
                // It waits on its current carriageway and may divert or rejoin
                // the queue when a way opens.
                let is_closed =
                    || around.closed_to_cars(way(network, &vehicle.cells[vehicle.at + 1..]));
                if has_closed && is_closed() {
                    junctions.remove(&vehicle.id);
                    vehicle.is_queued = false;
                }
            }
            vehicle.delay += u64::from(vehicle.is_queued);
        }
        let mut tolls = self.pass_junctions(network, junctions, tick, around);
        self.refresh(network, around.loads);
        if tick.is_multiple_of(EPOCH_TICKS) {
            self.epoch += 1;
        }

        let mut arrived = Vec::new();
        for (index, vehicle) in self.vehicles.iter_mut().enumerate() {
            if vehicle.is_queued {
                continue;
            }
            let way = vehicle.way(network);
            let to = network.carriageways()[way].to;
            let ticks = self.streets[way].ticks;
            // Those already past the middle clear the junction.
            let middle = ticks / 2.0;
            if around.crossings.contains(&to)
                && vehicle.progress < middle
                && vehicle.progress + 1.0 >= middle
            {
                vehicle.delay += 1;
                continue;
            }
            vehicle.progress += 1.0;
            if vehicle.progress + TOLERANCE < ticks {
                continue;
            }
            let Some(&next) = vehicle.cells.get(vehicle.at + 2) else {
                tolls += around.toll(way, vehicle);
                arrived.push(index);
                continue;
            };
            let next_way = network
                .way_through([vehicle.through(), next])
                .expect("the route follows existing streets");
            if around.closed_to_cars(next_way) || junctions.is_full(next_way) {
                // Do not cross into a closed street or pay the exit toll yet.
                vehicle.progress = ticks;
                vehicle.delay += 1;
                continue;
            }
            if network.leaving(to).len() <= STREETS_WITHOUT_QUEUE {
                tolls += around.toll(way, vehicle);
                junctions.enter(next_way, vehicle.weight);
                vehicle.move_on(next_way);
                continue;
            }
            vehicle.is_queued = true;
            vehicle.progress = ticks;
            let from = vehicle.cells[vehicle.at];
            let through = vehicle.cells[vehicle.at + 1];
            junctions.enqueue(
                [from, through, next],
                Queued {
                    vehicle: vehicle.id.to_string(),
                    weight: vehicle.weight,
                    since: tick,
                    is_emergency: false,
                },
            );
        }
        for vehicle in self.take(arrived) {
            self.completed += 1;
            self.record(vehicle.arrive(tick));
        }
        tolls
    }

    /// Ends trips that wait at a junction which does not know them.
    fn fail_lost(&mut self, cores: &Workers, junctions: &Junctions, tick: u64) {
        let is_lost = cores.each(&self.vehicles, |vehicle| {
            vehicle.is_queued && !junctions.holds(&vehicle.id)
        });
        let lost = (0..is_lost.len()).filter(|&at| is_lost[at]).collect();
        for vehicle in self.take(lost) {
            self.fail(vehicle, tick);
        }
    }

    /// Returns the tolls that those who pass paid.
    fn pass_junctions(
        &mut self,
        network: &Network,
        junctions: &mut Junctions,
        tick: u64,
        around: &Surroundings,
    ) -> f64 {
        let mut tolls = 0.0;
        for junction in junctions.busy(network) {
            let open_share = |way: usize| around.effects[way].open_share;
            let released = junctions.step(network, junction, tick, open_share);
            let released: Vec<_> = released.into_iter().map(String::from).collect();
            for name in released {
                // Other kinds of vehicles are not known here.
                let Ok(index) = self
                    .vehicles
                    .binary_search_by(|vehicle| compare_ids(&vehicle.id, &name))
                else {
                    continue;
                };
                let vehicle = &mut self.vehicles[index];
                if vehicle.is_queued {
                    tolls += around.toll(vehicle.way(network), vehicle);
                    let next = way(network, &vehicle.cells[vehicle.at + 1..]);
                    vehicle.move_on(next);
                    junctions.enter(next, vehicle.weight);
                    junctions.remove(&name);
                }
            }
        }
        tolls
    }

    /// Works out how full streets are. `loads` is as in `Surroundings`, or empty.
    pub fn refresh(&mut self, network: &Network, loads: &[f64]) {
        self.ways = Ways::default();
        let mut weights = vec![0.0; network.carriageways().len()];
        for vehicle in &self.vehicles {
            weights[vehicle.way(network)] += vehicle.weight;
        }
        self.streets = weights
            .into_iter()
            .enumerate()
            .map(|(way, weight)| {
                let load = loads.get(way).copied().unwrap_or(0.0);
                Congestion::of(network.road_kind(way), weight + f64::max(0.0, load))
            })
            .collect();
    }

    /// Tells a planner about all cars on their way. Returns where they are and their plans,
    /// in the order of their names, as far as others have to know them.
    pub(crate) fn forecast(&self, planner: &mut Planner, network: &Network) -> Vec<(Start, Plan)> {
        self.forecast_without(planner, network, &[], |_| false)
    }

    /// The plans of cars that are `left_out` are empty, and those for which `is_whole` is true
    /// go on to their end.
    fn forecast_without(
        &self,
        planner: &mut Planner,
        network: &Network,
        left_out: &[usize],
        is_whole: impl Fn(&Vehicle) -> bool,
    ) -> Vec<(Start, Plan)> {
        if planner.knows_flows() {
            return self.see_flows(
                &Workers::default(),
                planner,
                network,
                left_out,
                is_whole,
                |_| true,
            );
        }
        let mut weights = vec![0.0; network.carriageways().len()];
        for vehicle in &self.vehicles {
            if let Some(way) = vehicle.way_if_there() {
                weights[way] += vehicle.weight;
            }
        }
        let starts = self.vehicles.iter().map(|vehicle| {
            let way = vehicle.way_if_there()?;
            if vehicle.is_queued {
                return Some(Start::Along(way, 0.0));
            }
            let ticks = planner.ticks_with(way, weights[way]);
            Some(Start::Along(way, f64::max(0.0, ticks - vehicle.progress)))
        });
        let starts: Vec<_> = starts.collect();
        let vehicles = self.vehicles.iter().zip(starts).enumerate();
        let plans = vehicles.map(|(index, (vehicle, start))| {
            let start = start.unwrap_or(Start::Junction(0));
            if left_out.contains(&index) {
                return (start, Plan::default());
            }
            let weight = vehicle.weight;
            let mover = Mover::car(weight);
            let plan = if is_whole(vehicle) {
                planner.follow(start, &vehicle.ahead(network), mover)
            } else {
                let soon = vehicle.streets_ahead(network).take(STREETS_FORESEEN);
                planner.foresee(start, &soon.collect::<Vec<_>>(), mover)
            };
            planner.add(&plan, weight);
            (start, plan)
        });
        plans.collect()
    }

    /// The same with flows: tells where all cars are now. Plans are worked out once all are
    /// known, and only for cars whose way leads to where someone watches, one after the other.
    /// Those are the only ones that others foresee. Only for cars for which `has_use` is true
    /// does it matter where they are.
    fn see_flows(
        &self,
        cores: &Workers,
        planner: &mut Planner,
        network: &Network,
        left_out: &[usize],
        is_whole: impl Fn(&Vehicle) -> bool,
        has_use: impl Fn(&Vehicle) -> bool,
    ) -> Vec<(Start, Plan)> {
        let ways: Vec<_> = self.vehicles.iter().map(Vehicle::way_if_there).collect();
        let next = cores.each(&self.vehicles, |vehicle| {
            let next = vehicle.is_queued.then(|| vehicle.streets_ahead(network));
            network.turn_between(vehicle.way_if_there()?, next?.next()?)
        });
        for (index, (vehicle, (way, next))) in
            self.vehicles.iter().zip(ways.iter().zip(next)).enumerate()
        {
            let Some(way) = *way else { continue };
            // Those that look for a new way wait for nothing yet.
            let next = next.filter(|_| !left_out.contains(&index));
            planner.see(way, next, vehicle.weight);
        }
        let has_watched = planner.has_watched();
        let plans = self.vehicles.iter().zip(ways).enumerate();
        let plans = plans.map(|(index, (vehicle, way))| {
            let Some(way) = way else {
                return (Start::Junction(0), Plan::default());
            };
            let start = if vehicle.is_queued || !has_watched && !has_use(vehicle) {
                Start::Along(way, 0.0)
            } else {
                let ticks = planner.ticks_with(way, planner.cars_on(way));
                Start::Along(way, f64::max(0.0, ticks - vehicle.progress))
            };
            if !has_watched || left_out.contains(&index) || !vehicle.is_foreseen(planner, network) {
                return (start, Plan::default());
            }
            let weight = vehicle.weight;
            let mover = Mover::car(weight);
            let plan = if is_whole(vehicle) {
                planner.follow(start, &vehicle.ahead(network), mover)
            } else {
                let soon = vehicle.streets_ahead(network).take(STREETS_FORESEEN);
                planner.foresee(start, &soon.collect::<Vec<_>>(), mover)
            };
            planner.announce(&plan, weight);
            (start, plan)
        });
        plans.collect()
    }

    /// Lets cars that lose time go another way if that is clearly better. They look around
    /// one after the other, and know what those before them have chosen.
    ///
    /// Not everyone looks at the same time: in a large city that would take too long for one
    /// tick, and all would choose the same streets. `look` counts the times that some did.
    /// Afterwards the planner knows where all cars go.
    pub(crate) fn divert(
        &mut self,
        planner: &mut Planner,
        network: &Network,
        look: u64,
        cores: &Workers,
    ) {
        self.ways = Ways::default();
        let looks = |vehicle: &Vehicle| {
            !vehicle.is_queued && (vehicle.number + look).is_multiple_of(LOOKS_PER_TURN)
        };
        if planner.knows_flows() {
            let plans = self.see_flows(cores, planner, network, &[], |_| false, looks);
            // Where they go from here changes nothing that others know, unless someone watches
            // there. So the others look at once.
            let (mut looking, mut foreseen) = (Vec::new(), Vec::new());
            for (at, (vehicle, (start, plan))) in self.vehicles.iter().zip(plans).enumerate() {
                if looks(vehicle) && plan == Plan::default() {
                    looking.push((at, start));
                } else if looks(vehicle) {
                    foreseen.push((at, start, plan));
                }
            }
            for (at, start, plan) in foreseen {
                let vehicle = &mut self.vehicles[at];
                let weight = vehicle.weight;
                let mover = Mover::car(weight);
                planner.withdraw(&plan, weight);
                let ways = planner.diversion(start, &vehicle.ahead(network), mover);
                if let Some(ways) = &ways {
                    vehicle.turn_off(network, ways);
                }
                let plan = ways.map_or(plan, |ways| planner.follow(start, &ways, mover));
                planner.announce(&plan, weight);
            }
            let planner = &*planner;
            let ways = cores.each(&looking, |&(at, start)| {
                let vehicle = &self.vehicles[at];
                let mover = Mover::car(vehicle.weight);
                planner.diversion(start, &vehicle.ahead(network), mover)
            });
            for ((at, _), ways) in looking.into_iter().zip(ways) {
                if let Some(ways) = ways {
                    self.vehicles[at].turn_off(network, &ways);
                }
            }
            return;
        }
        let plans = self.forecast_without(planner, network, &[], looks);
        for (vehicle, (start, plan)) in self.vehicles.iter_mut().zip(plans) {
            if !looks(vehicle) || !planner.is_held_up(&plan) {
                continue;
            }
            let weight = vehicle.weight;
            let mover = Mover::car(weight);
            planner.remove(&plan, weight);
            let ways = planner.diversion(start, &vehicle.ahead(network), mover);
            if let Some(ways) = &ways {
                vehicle.turn_off(network, ways);
            }
            let plan = ways.map_or(plan, |ways| planner.follow(start, &ways, mover));
            planner.add(&plan, weight);
        }
    }

    /// Finds other ways for cars that would have to pass a street which is gone, and ends
    /// their trips if there are none. Others forget the part of their way behind them if some
    /// of that is gone. `effects`, `tolls` and `others` are as for a planner.
    pub(crate) fn repair(
        &mut self,
        network: &Network,
        junctions: &mut Junctions,
        (effects, tolls): (&[Effect], &[f64]),
        others: Vec<f64>,
        (tick, levels): (u64, &Levels),
    ) {
        self.ways = Ways::default();
        let is_gone = |&cell: &usize| network.junction_at(cell).is_none();
        let mut stranded = Vec::new();
        for (index, vehicle) in self.vehicles.iter_mut().enumerate() {
            vehicle.follow_network(network);
            let is_stranded = vehicle.cells[vehicle.at..].iter().any(is_gone);
            if vehicle.cells[..vehicle.at].iter().any(is_gone) {
                vehicle.cells.drain(..vehicle.at);
                vehicle.at = 0;
            }
            if is_stranded {
                stranded.push(index);
                junctions.remove(&vehicle.id);
            }
        }
        if stranded.is_empty() {
            return;
        }
        let planner = Planner::new(network, junctions, effects, others, tick, levels);
        let mut planner = planner.with_tolls(tolls);
        let plans = self.forecast_without(&mut planner, network, &stranded, |_| false);
        let mut lost = Vec::new();
        for index in stranded {
            let vehicle = &mut self.vehicles[index];
            let end = vehicle.cells.last().copied();
            let end = end.and_then(|cell| network.junction_at(cell));
            let is_on_street = vehicle.way_if_there().is_some();
            let mover = Mover::car(vehicle.weight);
            let start = plans[index].0;
            let ways = end
                .filter(|_| is_on_street)
                .and_then(|end| planner.best_way(start, end, mover));
            let Some(ways) = ways else {
                lost.push(index);
                continue;
            };
            vehicle.turn_off(network, &ways);
            // It gets to the junction again, to wait for its new turn.
            vehicle.is_queued = false;
            planner.add(&planner.follow(start, &ways, mover), mover.weight);
        }
        for vehicle in self.take(lost) {
            self.fail(vehicle, tick);
        }
    }

    /// Removes the vehicles at these positions, which must rise.
    fn take(&mut self, positions: Vec<usize>) -> Vec<Vehicle> {
        if positions.is_empty() {
            return Vec::new();
        }
        let mut positions = positions.into_iter().peekable();
        let mut index = 0;
        self.vehicles
            .extract_if(.., |_| {
                let is_taken = positions.next_if_eq(&index).is_some();
                index += 1;
                is_taken
            })
            .collect()
    }

    fn fail(&mut self, vehicle: Vehicle, tick: u64) {
        self.failed += 1;
        self.record(vehicle.fail(tick));
    }

    fn record(&mut self, outcome: Outcome) {
        self.outcomes.push_back(outcome);
        while self.outcomes.len() > RECENT_OUTCOMES {
            self.outcomes.pop_front();
        }
    }

    /// How trips ended lately, oldest first.
    pub fn outcomes(&self) -> impl Iterator<Item = &Outcome> {
        self.outcomes.iter()
    }

    /// How many trips got to their end and how many did not, since the city began.
    pub fn finished(&self) -> [u64; 2] {
        [self.completed, self.failed]
    }

    /// The trips of cars that came from one of these buildings, and hardly any others.
    pub(crate) fn trips_from<'a>(
        &self,
        buildings: impl Iterator<Item = &'a String>,
    ) -> impl Iterator<Item = &Trip> {
        let marks: HashSet<_> = buildings.map(|building| mark_of(building)).collect();
        let vehicles = self.vehicles.iter();
        let vehicles = vehicles.filter(move |vehicle| marks.contains(&vehicle.origin));
        vehicles.map(|vehicle| &*vehicle.trip)
    }

    /// The trips under way.
    pub fn trips(&self) -> impl Iterator<Item = &Trip> {
        self.vehicles.iter().map(|vehicle| &*vehicle.trip)
    }

    pub(crate) fn cars<'a>(&'a self, network: &'a Network) -> impl Iterator<Item = CarView<'a>> {
        self.vehicles.iter().map(|vehicle| CarView {
            id: &vehicle.id,
            way: vehicle.way(network),
            progress: vehicle.progress,
            is_queued: vehicle.is_queued,
        })
    }

    /// Keeps what was measured on streets when their numbers change. `before` has the ends
    /// of each until now. New streets are empty.
    pub(crate) fn follow_streets(&mut self, before: &[[usize; 2]], network: &Network) {
        self.ways = Ways::default();
        let known: HashMap<_, _> = before.iter().zip(&self.streets).collect();
        let ways = 0..network.carriageways().len();
        let streets = ways.map(|way| {
            let known = known.get(&network.ends_of(way)).map(|&&street| street);
            known.unwrap_or_else(|| Congestion::of(network.road_kind(way), 0.0))
        });
        self.streets = streets.collect();
        for vehicle in &mut self.vehicles {
            vehicle.follow_network(network);
        }
    }

    /// How full each carriageway was when that was last measured.
    pub fn streets(&self) -> &[Congestion] {
        &self.streets
    }

    /// Which carriageway each car and truck is on, and for how many it stands.
    pub(crate) fn on_the_road(&self, network: &Network) -> impl Iterator<Item = (usize, f64)> {
        let find = || {
            let vehicles = self.vehicles.iter();
            vehicles.map(|it| (it.way(network), it.weight)).collect()
        };
        self.ways.0.get_or_init(find).iter().copied()
    }

    /// Makes each vehicle stand for so many times more.
    #[cfg(test)]
    pub(crate) fn jam(&mut self, times: f64) {
        self.ways = Ways::default();
        for vehicle in &mut self.vehicles {
            vehicle.trip.weight *= times;
            vehicle.weight = vehicle.trip.weight;
        }
    }

    pub fn report(&self, network: &Network) -> TrafficReport {
        let outcomes = self.outcomes.iter();
        TrafficReport::of(network, &self.streets, outcomes, self.vehicles.len())
    }
}

/// The carriageway between the first two cells of a route on streets.
fn way(network: &Network, cells: &[usize]) -> usize {
    network
        .way_through([cells[0], cells[1]])
        .expect("routes follow streets")
}

fn load_vehicle(saved: SavedVehicle, network: &Network) -> Result<Vehicle, InvalidTraffic> {
    let cells = network.route_cells(&saved.edge_ids).ok_or(InvalidTraffic)?;
    let at = saved.current_edge_index;
    if at >= saved.edge_ids.len() {
        return Err(InvalidTraffic);
    }
    let is_queued = saved.status == SavedVehicleStatus::Queued;
    let expected = is_queued.then(|| network.node_name(cells[at + 1]));
    // Nobody queues where the way ends.
    if saved.queued_node_id != expected || is_queued && at + 2 >= cells.len() {
        return Err(InvalidTraffic);
    }
    let on = way(network, &cells[at..]);
    let number = saved.id.rsplit(':').next();
    Ok(Vehicle {
        number: number.and_then(|it| it.parse().ok()).unwrap_or(0),
        weight: saved.traveler_weight,
        origin: mark_of(&saved.origin_building_id),
        id: saved.id.into(),
        trip: Shared::from(Trip {
            id: saved.trip_id,
            purpose: saved.purpose.into(),
            weight: saved.traveler_weight,
            origin: saved.origin_building_id,
            destination: saved.destination_building_id,
        }),
        cells: cells.into(),
        at,
        on,
        progress: saved.edge_progress_ticks,
        departed: saved.departure_tick,
        delay: saved.accumulated_delay_ticks,
        free_flow_ticks: saved.free_flow_ticks,
        is_queued,
    })
}

fn save_vehicle(vehicle: &Vehicle, network: &Network) -> SavedVehicle {
    SavedVehicle {
        id: vehicle.id.to_string(),
        trip_id: vehicle.trip.id.clone(),
        purpose: vehicle.trip.purpose.into(),
        traveler_weight: vehicle.trip.weight,
        origin_building_id: vehicle.trip.origin.clone(),
        destination_building_id: vehicle.trip.destination.clone(),
        edge_ids: network.edge_names(&vehicle.cells),
        current_edge_index: vehicle.at,
        edge_progress_ticks: vehicle.progress,
        departure_tick: vehicle.departed,
        accumulated_delay_ticks: vehicle.delay,
        free_flow_ticks: vehicle.free_flow_ticks,
        status: if vehicle.is_queued {
            SavedVehicleStatus::Queued
        } else {
            SavedVehicleStatus::Moving
        },
        queued_node_id: vehicle
            .is_queued
            .then(|| network.node_name(vehicle.cells[vehicle.at + 1])),
    }
}

fn load_outcome(saved: SavedOutcome) -> Outcome {
    Outcome {
        trip: saved.trip_id,
        purpose: saved.purpose.into(),
        weight: saved.traveler_weight,
        success: saved.success,
        free_flow_ticks: saved.free_flow_ticks,
        actual_ticks: saved.actual_travel_ticks,
    }
}

fn save_outcome(outcome: &Outcome) -> SavedOutcome {
    SavedOutcome {
        trip_id: outcome.trip.clone(),
        purpose: outcome.purpose.into(),
        traveler_weight: outcome.weight,
        success: outcome.success,
        free_flow_ticks: outcome.free_flow_ticks,
        actual_travel_ticks: outcome.actual_ticks,
    }
}

/// As the game reads counters: rounded down, and not below zero.
fn whole(value: f64) -> u64 {
    value.floor().max(0.0) as u64
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::areas::{AreaRules, Areas};
    use crate::levels::Level;
    use crate::obstructions::Obstructions;
    use crate::roads::{RoadKind, Roads};
    use prism_world::random::SeededRandom;

    /// A street of cells 0 to 4 with one more road off its middle.
    fn street() -> Network {
        let mut cells = vec![Some(RoadKind::Local); 5];
        cells.extend([None, None, Some(RoadKind::Local), None, None]);
        Network::build(&Roads::from_cells(cells), 5)
    }

    fn send(traffic: &mut Traffic, network: &Network, cells: &[usize]) {
        let route: Vec<_> = cells.windows(2).map(|cells| way(network, cells)).collect();
        let trip = Trip {
            id: "trip:1".into(),
            purpose: Purpose::Commute,
            weight: 1.0,
            origin: "a".into(),
            destination: "b".into(),
        };
        traffic.submit(network, trip, &route, 0).unwrap();
    }

    fn empty(network: &Network) -> Traffic {
        let saved = SavedTraffic {
            vehicles: Vec::new(),
            outcomes: Vec::new(),
            next_vehicle_id: 1,
            completed_trips: 0.0,
            failed_trips: 0.0,
            congestion_epoch: 0.0,
        };
        Traffic::load(saved, network).unwrap()
    }

    fn run(
        traffic: &mut Traffic,
        network: &Network,
        junctions: &mut Junctions,
        crossings: &HashSet<usize>,
    ) {
        let effects = Obstructions::default().effects(network, 0);
        for tick in 1..200 {
            let around = Surroundings {
                loads: &[],
                effects: &effects,
                crossings,
                tolls: &[],
            };
            traffic.step(network, junctions, tick, &around);
        }
    }

    #[test]
    fn congested_link_refuses_inflow_and_queue_spills_back() {
        let network = street();
        let mut traffic = empty(&network);
        let mut junctions = Junctions::default();
        // Cars that stand on the last cells, and others that want to get there.
        let room = RoadKind::Local.room();
        let blocked = way(&network, &[3, 4]);
        let mut effects = Obstructions::default().effects(&network, 0);
        effects[blocked].open_share = 0.0;
        for _ in 0..80 {
            send(&mut traffic, &network, &[0, 1, 2, 3, 4]);
        }
        let on = |traffic: &Traffic, ends: [usize; 2]| {
            traffic.streets()[way(&network, &ends)].weighted_vehicles
        };
        for tick in 1..600 {
            let around = Surroundings {
                loads: &[],
                effects: &effects,
                crossings: &HashSet::new(),
                tolls: &[],
            };
            junctions.see_streets(traffic.streets(), &network, tick);
            traffic.step(&network, &mut junctions, tick, &around);
        }
        assert!(on(&traffic, [2, 3]) >= room);
        assert!(
            on(&traffic, [1, 2]) >= room,
            "it reaches back over the junction"
        );
        assert_eq!(traffic.completed, 0);
        effects[blocked].open_share = 1.0;
        for tick in 600..12_000 {
            let around = Surroundings {
                loads: &[],
                effects: &effects,
                crossings: &HashSet::new(),
                tolls: &[],
            };
            junctions.see_streets(traffic.streets(), &network, tick);
            traffic.step(&network, &mut junctions, tick, &around);
        }
        assert_eq!(traffic.completed, 80, "the queue ends with its reason");
    }

    #[test]
    fn a_ring_of_full_streets_does_not_lock_up() {
        let network = block(&[]);
        let mut traffic = empty(&network);
        let mut junctions = Junctions::default();
        let ring = [0, 1, 2, 3, 4, 9, 14, 13, 12, 11, 10, 5];
        for start in 0..ring.len() {
            let way: Vec<_> = (0..8).map(|at| ring[(start + at) % ring.len()]).collect();
            for _ in 0..25 {
                send(&mut traffic, &network, &way);
            }
        }
        let effects = Obstructions::default().effects(&network, 0);
        for tick in 1..40_000 {
            let around = Surroundings {
                loads: &[],
                effects: &effects,
                crossings: &HashSet::new(),
                tolls: &[],
            };
            junctions.see_streets(traffic.streets(), &network, tick);
            traffic.step(&network, &mut junctions, tick, &around);
        }
        assert_eq!(traffic.vehicles.len(), 0);
    }

    #[test]
    fn a_car_waits_at_the_junction_and_arrives() {
        let network = street();
        let mut traffic = empty(&network);
        let mut junctions = Junctions::default();
        send(&mut traffic, &network, &[0, 1, 2, 3, 4]);
        run(&mut traffic, &network, &mut junctions, &HashSet::new());
        let outcome = &traffic.outcomes[0];
        assert!(outcome.success);
        assert!(outcome.actual_ticks > outcome.free_flow_ticks + 10.0);
        assert_eq!((traffic.completed, traffic.vehicles.len()), (1, 0));
        assert_eq!(junctions, junctions_without_cars(&junctions));
    }

    fn junctions_without_cars(junctions: &Junctions) -> Junctions {
        let mut without = junctions.clone();
        without.remove("vehicle:1");
        without
    }

    #[test]
    fn there_is_no_car_without_a_number() {
        let network = street();
        let mut traffic = empty(&network);
        traffic.next_number = MAX_SAFE_INTEGER as u64 - 1;
        send(&mut traffic, &network, &[0, 1]);
        let trip = Trip::clone(&traffic.vehicles[0].trip);
        let refusal = traffic.submit(&network, trip, &[0], 0);
        assert_eq!(refusal, Err(TripRefusal::NoNamesLeft));
        assert_eq!(traffic.vehicles.len(), 1);
    }

    /// The game loads all of these.
    #[test]
    fn saved_cars_need_a_way_that_makes_sense() {
        let network = street();
        let mut traffic = empty(&network);
        send(&mut traffic, &network, &[0, 1, 2, 3]);
        let saved = traffic.saved(&network);
        let load = |change: fn(&mut SavedVehicle)| {
            let mut saved = saved.clone();
            change(&mut saved.vehicles[0]);
            Traffic::load(saved, &network).map(|_| ())
        };
        assert_eq!(load(|_| {}), Ok(()));
        let has_gap = load(|car| drop(car.edge_ids.remove(1)));
        assert_eq!(has_gap, Err(InvalidTraffic));
        let turns_back = load(|car| {
            car.edge_ids.truncate(1);
            car.edge_ids.push("e:n:1,0>n:0,0".into());
        });
        assert_eq!(turns_back, Err(InvalidTraffic));
        let waits_at_the_end = load(|car| {
            car.current_edge_index = 2;
            car.status = SavedVehicleStatus::Queued;
            car.queued_node_id = Some("n:3,0".into());
        });
        assert_eq!(waits_at_the_end, Err(InvalidTraffic));
    }

    #[test]
    fn cars_stop_before_a_crossing() {
        let network = street();
        let mut traffic = empty(&network);
        send(&mut traffic, &network, &[0, 1]);
        let crossings = HashSet::from([network.junction_at(1).unwrap()]);
        run(
            &mut traffic,
            &network,
            &mut Junctions::default(),
            &crossings,
        );
        assert_eq!(traffic.vehicles.len(), 1);
    }

    #[test]
    fn a_trip_fails_if_its_street_goes() {
        for levels in [Level::Cars, Level::Flows].map(Levels::all) {
            let network = street();
            let mut traffic = empty(&network);
            send(&mut traffic, &network, &[0, 1, 2, 3]);
            send(&mut traffic, &network, &[0, 1]);
            let cells = [0, 1, 2].map(|_| Some(RoadKind::Local));
            let cells = cells.into_iter().chain([None; 7]).collect();
            let network = Network::build(&Roads::from_cells(cells), 5);
            let ways = network.carriageways().len();
            let effects = vec![Effect::NONE; ways];
            let others = vec![0.0; ways];
            traffic.repair(
                &network,
                &mut Junctions::default(),
                (&effects, &[]),
                others,
                (9, &levels),
            );
            assert_eq!((traffic.failed, traffic.vehicles.len()), (1, 1));
            assert_eq!(traffic.outcomes[0].actual_ticks, 10.0);
        }
    }

    #[test]
    fn nobody_gets_lost_when_levels_change() {
        const WIDTH: usize = 12;
        let has_street =
            |cell: usize| (cell % WIDTH).is_multiple_of(3) || (cell / WIDTH).is_multiple_of(3);
        let cells = (0..WIDTH * 10).map(|cell| has_street(cell).then_some(RoadKind::Local));
        let network = Network::build(&Roads::from_cells(cells.collect()), WIDTH);
        let mut traffic = empty(&network);
        let mut junctions = Junctions::default();
        let effects = vec![Effect::NONE; network.carriageways().len()];
        let mut random = SeededRandom::new(5);
        let mut areas = Areas::default();
        let (mut sent, mut turned, mut seen) = (0, 0, HashSet::new());
        for tick in 1..=500 {
            // Someone watches here or there, or nowhere.
            let cells: Vec<_> = (0..30)
                .map(|_| random.next_below(WIDTH as u32 * 10))
                .collect();
            let number = areas.list().keys().next().copied();
            let number = areas.draw(number, &cells).unwrap();
            let rules = AreaRules {
                is_watched: random.next_below(3) > 0,
                ..AreaRules::default()
            };
            areas.set_rules(number, rules).unwrap();
            let people = [1_000.0, 400_000.0, 400_000.0][random.next_below(3)];
            let levels = Levels::of(people, &areas, &network);
            seen.insert((levels.usual() == Level::Cars, levels.has_watched()));
            // Jams come and go.
            let ways = 0..network.carriageways().len();
            let jam = |_| {
                if random.next_below(6) == 0 {
                    120.0
                } else {
                    0.0
                }
            };
            let others: Vec<_> = ways.map(jam).collect();
            let planner = Planner::new(&network, &junctions, &effects, others, tick, &levels);
            let mut planner = planner;
            let before = traffic.vehicles.clone();
            traffic.divert(&mut planner, &network, tick, &Workers::default());
            let ways = before.iter().zip(&*traffic.vehicles);
            turned += ways
                .filter(|(before, now)| before.cells != now.cells)
                .count();
            let [start, end] = [0; 2].map(|_| random.next_below(network.junctions().len() as u32));
            let car = Mover::car(1.0);
            let from = Start::Junction(start);
            if start != end
                && tick % 4 == 0
                && let Some(ways) = planner.best_way(from, end, car)
            {
                planner.add(&planner.follow(from, &ways, car), 1.0);
                let trip = Trip {
                    id: format!("trip:{tick}"),
                    purpose: Purpose::Commute,
                    weight: 1.0,
                    origin: "a".into(),
                    destination: "b".into(),
                };
                traffic.submit(&network, trip, &ways, tick).unwrap();
                sent += 1;
            }
            let around = Surroundings {
                loads: &[],
                effects: &effects,
                crossings: &HashSet::new(),
                tolls: &[],
            };
            traffic.step(&network, &mut junctions, tick, &around);
            let [arrived, failed] = traffic.finished();
            assert_eq!(arrived + failed + traffic.vehicles.len() as u64, sent);
            let weight: f64 = traffic.trips().map(|trip| trip.weight).sum();
            assert_eq!(weight, traffic.vehicles.len() as f64);
        }
        assert_eq!(seen.len(), 3, "all levels were there");
        let arrived = traffic.finished()[0];
        assert!(
            turned > 10 && arrived > 50,
            "{turned} turned, {arrived} arrived"
        );
    }

    /// A block of streets, 5 by 3 cells, with a street down the middle.
    fn block(closed: &[usize]) -> Network {
        let local = Some(RoadKind::Local);
        let mut cells = vec![local; 5];
        cells.extend([local, None, local, None, local]);
        cells.extend([local; 5]);
        for &cell in closed {
            cells[cell] = None;
        }
        Network::build(&Roads::from_cells(cells), 5)
    }

    fn cells_of(traffic: &Traffic) -> &[usize] {
        &traffic.vehicles[0].cells
    }

    #[test]
    fn cars_find_another_way_when_their_street_goes() {
        for levels in [Level::Cars, Level::Flows].map(Levels::all) {
            let network = block(&[]);
            let mut traffic = empty(&network);
            send(&mut traffic, &network, &[0, 1, 2, 3, 4]);
            let network = block(&[3]);
            let ways = network.carriageways().len();
            let effects = vec![Effect::NONE; ways];
            let mut junctions = Junctions::default();
            traffic.repair(
                &network,
                &mut junctions,
                (&effects, &[]),
                vec![0.0; ways],
                (9, &levels),
            );
            assert_eq!(traffic.failed, 0);
            assert_eq!(cells_of(&traffic)[..2], [0, 1]);
            assert_eq!(cells_of(&traffic).last(), Some(&4));
            assert!(!cells_of(&traffic).contains(&3));
            run(&mut traffic, &network, &mut junctions, &HashSet::new());
            assert_eq!((traffic.completed, traffic.failed), (1, 0));
        }
    }

    #[test]
    fn cars_turn_off_before_a_street_that_does_not_move() {
        for levels in [Level::Cars, Level::Flows].map(Levels::all) {
            let network = block(&[]);
            let junctions = Junctions::default();
            let effects = vec![Effect::NONE; network.carriageways().len()];
            let mut traffic = empty(&network);
            send(&mut traffic, &network, &[0, 1, 2, 3, 4]);
            let mut divert = |others: Vec<f64>, look: u64| {
                let mut planner = Planner::new(&network, &junctions, &effects, others, 9, &levels);
                traffic.divert(&mut planner, &network, look, &Workers::default());
                cells_of(&traffic).to_vec()
            };
            let mut others = vec![0.0; network.carriageways().len()];
            assert_eq!(divert(others.clone(), 0), [0, 1, 2, 3, 4]);
            others[network.way_through([2, 3]).unwrap()] = 120.0;
            // One in so many looks is that of this driver.
            let mut looks = (0..LOOKS_PER_TURN).map(|look| divert(others.clone(), look));
            let turned_off = looks.position(|cells| cells != [0, 1, 2, 3, 4]);
            assert_eq!(turned_off.map(|look| look as u64), Some(LOOKS_PER_TURN - 1));
            let cells = divert(others.clone(), 0);
            assert_eq!((cells[1], cells.last()), (1, Some(&4)));
            assert!(!cells.windows(2).any(|cells| cells == [2, 3]));
        }
    }
}
