//! Vehicles that answer calls.

use std::collections::HashSet;

use prism_domain::cadastre::id_order::compare_ids;
use prism_domain::compat::city_save::{SavedDuty, SavedResponder, SavedResponderKind};
use prism_domain::js_math::round;

use crate::calls::{Call, Calls};
use crate::coverage::Streets;
use crate::ecs::Workers;
use crate::field_services::{InvalidFieldServices, Places};
use crate::junctions::{Junctions, Queued};
use crate::network::Network;
use crate::obstructions::Effect;
use crate::planner::{Mover, Planner, Start};
use crate::services::{Department, Services, moved_up};
use crate::traffic::STREETS_WITHOUT_QUEUE;

const TOLERANCE: f64 = 1e-9;
/// How much of a delay is left for vehicles that others make way for.
pub(crate) const EMERGENCY_DELAY: f64 = 0.55;

/// A vehicle, which belongs to a facility.
#[derive(Clone, Debug, PartialEq)]
pub struct Responder {
    pub name: String,
    /// Position in `Services::list`.
    pub facility: usize,
    /// Counts from one at each facility.
    number: u32,
    department: Department,
    pub duty: SavedDuty,
    /// The name of the call that it answers.
    pub call: Option<String>,
    /// Cells next to each other, or none if the call is where the vehicle stands.
    way_out: Vec<usize>,
    way_back: Vec<usize>,
    /// The position on the current way that it left last.
    at: usize,
    /// Ticks since then.
    progress: f64,
    /// In cells per second.
    speed: f64,
    delay: u64,
    /// Cells of the road.
    place: Option<usize>,
    destination: Option<usize>,
    home: Option<usize>,
    is_queued: bool,
    /// Ticks at the scene, or until it is ready again.
    remaining: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Progress {
    Arrived,
    Returning,
    Completed,
    /// There is no way to go on.
    Failed,
}

/// What a vehicle has done for a call.
#[derive(Clone, Debug, PartialEq)]
pub struct Event {
    pub progress: Progress,
    pub facility: usize,
    pub call: String,
}

/// Ways to a call and back, as cells. Both are empty if it is at the door.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Trip {
    pub home: usize,
    pub destination: usize,
    pub way_out: Vec<usize>,
    pub way_back: Vec<usize>,
}

impl Department {
    fn is_emergency(self) -> bool {
        self != Self::Garbage
    }

    /// How long its vehicles take for a carriageway. Infinite if it is closed.
    pub(crate) fn ticks_along(self, streets: Streets, way: usize) -> f64 {
        let free = streets.network.road_kind(way).free_flow_ticks();
        let ticks = f64::max(free, streets.costs[way]);
        if self.is_emergency() {
            free + (ticks - free) * EMERGENCY_DELAY
        } else {
            ticks
        }
    }

    /// The cells along the best way between two others, and none without one.
    fn way(self, streets: Streets, from: Option<usize>, to: Option<usize>) -> Vec<usize> {
        let junction = |cell: Option<usize>| streets.network.junction_at(cell?);
        let (Some(from), Some(to)) = (junction(from), junction(to)) else {
            return Vec::new();
        };
        let cost = |way| self.ticks_along(streets, way);
        let route = streets.network.cheapest_route(from, to, cost);
        route.map_or_else(Vec::new, |route| streets.network.cells_of(&route))
    }
}

/// What the save calls a vehicle of a facility. The first one is number one.
pub(crate) fn vehicle_name(facility: &str, number: u32) -> String {
    format!("service-vehicle:{facility}:{number}")
}

impl Responder {
    fn new(services: &Services, facility: usize, number: u32) -> Self {
        let service = &services.list()[facility];
        Self {
            name: vehicle_name(&service.id, number),
            facility,
            number,
            department: service.definition.department,
            duty: SavedDuty::Unavailable,
            call: None,
            way_out: Vec::new(),
            way_back: Vec::new(),
            at: 0,
            progress: 0.0,
            speed: 0.0,
            delay: 0,
            place: None,
            destination: None,
            home: None,
            is_queued: false,
            remaining: 0,
        }
    }

    pub(crate) fn is_driving(&self) -> bool {
        matches!(self.duty, SavedDuty::Outbound | SavedDuty::Returning)
    }

    /// Whether it drives or works at a scene.
    pub(crate) fn is_out(&self) -> bool {
        self.is_driving() || self.duty == SavedDuty::Servicing
    }

    /// The cells of the street it is on, or that it came along to the scene.
    pub(crate) fn street(&self) -> Option<[usize; 2]> {
        if self.duty == SavedDuty::Servicing {
            self.way_out.last_chunk().copied()
        } else {
            self.step()
        }
    }

    /// The last cell of the road that it reached.
    pub(crate) fn place(&self) -> Option<usize> {
        self.place
    }

    /// Ticks on its street.
    pub(crate) fn progress(&self) -> f64 {
        self.progress
    }

    pub(crate) fn kind(&self) -> Option<SavedResponderKind> {
        kind_of(self.department)
    }

    /// The way it is on.
    fn cells(&self) -> &[usize] {
        if self.duty == SavedDuty::Outbound {
            &self.way_out
        } else {
            &self.way_back
        }
    }

    /// The cells it is between.
    fn step(&self) -> Option<[usize; 2]> {
        let cells = self.cells();
        Some([*cells.get(self.at)?, *cells.get(self.at + 1)?])
    }

    fn weight(&self) -> f64 {
        if self.department.is_emergency() {
            1.0
        } else {
            2.0
        }
    }

    /// Back at home at once, without a call.
    fn reset(&mut self) {
        self.call = None;
        self.way_out.clear();
        self.way_back.clear();
        self.start_way();
        self.speed = 0.0;
        self.duty = SavedDuty::Idle;
        self.place = self.home;
        self.destination = None;
        self.remaining = 0;
        self.is_queued = false;
    }

    fn start_way(&mut self) {
        self.at = 0;
        self.progress = 0.0;
    }

    fn move_on(&mut self) {
        self.at += 1;
        self.progress = 0.0;
    }

    /// Whether it can go on to where it is going. If not, `keep_way` may find another way.
    fn is_way_open(&self, streets: Streets) -> bool {
        if self.duty == SavedDuty::Outbound && self.way_out.is_empty() {
            let is_home = self.home == self.destination && self.place == self.home;
            return is_home && has_junction(streets.network, self.home);
        }
        let ahead = self.cells().get(self.at..).unwrap_or_default();
        ahead.windows(2).all(|cells| {
            let way = streets.network.way_through([cells[0], cells[1]]);
            way.is_some_and(|way| self.department.ticks_along(streets, way).is_finite())
        })
    }

    /// Finds another way if this one is closed. Returns whether there is one.
    fn keep_way(&mut self, streets: Streets) -> bool {
        if self.is_way_open(streets) {
            return true;
        }
        let is_outbound = self.duty == SavedDuty::Outbound;
        if is_outbound && self.way_out.is_empty() {
            return false;
        }
        let end = if is_outbound {
            self.destination
        } else {
            self.home
        };
        let way = self.department.way(streets, self.place, end);
        if way.is_empty() {
            return false;
        }
        if is_outbound {
            self.way_out = way;
        } else {
            self.way_back = way;
        }
        self.start_way();
        self.is_queued = false;
        true
    }
}

fn has_junction(network: &Network, cell: Option<usize>) -> bool {
    cell.is_some_and(|cell| network.junction_at(cell).is_some())
}

/// In the order of their names.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Responders(Vec<Responder>);

impl Responders {
    pub(crate) fn load(
        saved: Vec<SavedResponder>,
        places: &Places,
    ) -> Result<Self, InvalidFieldServices> {
        let mut list = Vec::with_capacity(saved.len());
        let mut found = HashSet::new();
        for saved in saved {
            let vehicle = load_responder(saved, places)?;
            if !found.insert(vehicle.name.clone()) {
                return Err(InvalidFieldServices);
            }
            list.push(vehicle);
        }
        list.sort_by(|a, b| compare_ids(&a.name, &b.name));
        Ok(Self(list))
    }

    pub(crate) fn saved(&self, places: &Places) -> Vec<SavedResponder> {
        let list = self.0.iter();
        list.map(|vehicle| save_responder(vehicle, places))
            .collect()
    }

    pub fn list(&self) -> &[Responder] {
        &self.0
    }

    fn position(&self, name: &str) -> Option<usize> {
        self.0
            .binary_search_by(|vehicle| compare_ids(&vehicle.name, name))
            .ok()
    }

    /// Gives all facilities their vehicles, and lets those stand still that nobody
    /// drives.
    pub(crate) fn sync(&mut self, services: &Services) {
        for facility in self.incomplete(services) {
            self.sync_facility(services, facility);
        }
        for vehicle in &mut self.0 {
            let service = &services.list()[vehicle.facility];
            if service.plan().fleet.is_some() {
                vehicle.report_for_duty(service.operation().vehicles_in_service);
            }
        }
    }

    /// Facilities that miss some of their vehicles, or have some that were given away.
    fn incomplete(&self, services: &Services) -> Vec<usize> {
        let fleets = services.list().iter().map(|it| it.plan().fleet);
        let sizes: Vec<_> = fleets.map(|it| it.map(|it| it.size)).collect();
        let none = |size: &Option<u32>| vec![false; size.unwrap_or(0) as usize];
        let mut is_there: Vec<Vec<bool>> = sizes.iter().map(none).collect();
        let mut has_others = vec![false; sizes.len()];
        for vehicle in &self.0 {
            let number = (vehicle.number as usize).wrapping_sub(1);
            match is_there[vehicle.facility].get_mut(number) {
                Some(it) => *it = true,
                None => has_others[vehicle.facility] = sizes[vehicle.facility].is_some(),
            }
        }
        let is_incomplete = |&at: &usize| has_others[at] || is_there[at].contains(&false);
        (0..sizes.len()).filter(is_incomplete).collect()
    }

    pub(crate) fn sync_facility(&mut self, services: &Services, facility: usize) {
        let service = &services.list()[facility];
        let Some(fleet) = service.plan().fleet else {
            return;
        };
        // Those that were given away are at home.
        self.0
            .retain(|it| it.facility != facility || it.number <= fleet.size);
        let has = |number| {
            let mut list = self.0.iter();
            list.any(|vehicle| (vehicle.facility, vehicle.number) == (facility, number))
        };
        let missing: Vec<_> = (1..=fleet.size).filter(|&number| !has(number)).collect();
        for number in missing {
            let vehicle = Responder::new(services, facility, number);
            let place = self
                .0
                .partition_point(|other| compare_ids(&other.name, &vehicle.name).is_lt());
            self.0.insert(place, vehicle);
        }
        let in_service = service.operation().vehicles_in_service;
        for vehicle in &mut self.0 {
            if vehicle.facility == facility {
                vehicle.report_for_duty(in_service);
            }
        }
    }

    /// Whether all vehicles of a facility after the first `kept` are at home and have no call.
    pub(crate) fn are_home_after(&self, facility: usize, kept: u32) -> bool {
        let mut gone = self.0.iter();
        gone.all(|it| {
            let is_home = matches!(it.duty, SavedDuty::Idle | SavedDuty::Unavailable);
            it.facility != facility || it.number <= kept || is_home && it.call.is_none()
        })
    }

    /// Forgets a facility and its vehicles, which must be at home.
    pub(crate) fn forget_facility(&mut self, gone: usize) {
        self.0.retain(|vehicle| vehicle.facility != gone);
        for vehicle in &mut self.0 {
            vehicle.facility = moved_up(vehicle.facility, gone);
        }
    }

    /// The first vehicle of a facility that can go.
    pub(crate) fn idle_at(&self, facility: usize) -> Option<&str> {
        let mut list = self.0.iter();
        list.find(|vehicle| {
            vehicle.facility == facility
                && vehicle.duty == SavedDuty::Idle
                && vehicle.call.is_none()
        })
        .map(|vehicle| vehicle.name.as_str())
    }

    /// Sends an idle vehicle on its way.
    pub(crate) fn send(&mut self, name: &str, call: String, trip: Trip) {
        let Some(at) = self.position(name) else {
            return;
        };
        let vehicle = &mut self.0[at];
        vehicle.reset();
        vehicle.call = Some(call);
        vehicle.duty = SavedDuty::Outbound;
        vehicle.delay = 0;
        vehicle.place = Some(trip.home);
        vehicle.home = Some(trip.home);
        vehicle.destination = Some(trip.destination);
        vehicle.way_out = trip.way_out;
        vehicle.way_back = trip.way_back;
    }

    /// Sends vehicles home whose calls are gone.
    pub(crate) fn drop_calls(&mut self, calls: &[String], junctions: &mut Junctions) {
        for vehicle in &mut self.0 {
            if vehicle.call.as_ref().is_some_and(|own| calls.contains(own)) {
                junctions.remove(&vehicle.name);
                vehicle.reset();
            }
        }
    }

    /// Calls a vehicle back that drives to a call or is there. It keeps the call
    /// until it is home.
    pub(crate) fn recall(&mut self, name: &str, streets: Streets, junctions: &mut Junctions) {
        let Some(at) = self.position(name) else {
            return;
        };
        let vehicle = &mut self.0[at];
        let is_away = matches!(vehicle.duty, SavedDuty::Outbound | SavedDuty::Servicing);
        if vehicle.call.is_none() || !is_away {
            return;
        }
        junctions.remove(&vehicle.name);
        vehicle.is_queued = false;
        let from = vehicle.place.or(vehicle.destination);
        // At home, and without a way there, this is empty.
        let way = vehicle.department.way(streets, from, vehicle.home);
        if way.is_empty() {
            vehicle.reset();
            return;
        }
        vehicle.duty = SavedDuty::Returning;
        vehicle.way_out.clear();
        vehicle.way_back = way;
        vehicle.start_way();
        vehicle.remaining = 0;
    }

    /// Finds other ways for vehicles that would pass a street which is gone.
    /// Returns the names of calls that cannot be reached any more, whose vehicles
    /// are home at once.
    pub(crate) fn repair(&mut self, streets: Streets, junctions: &mut Junctions) -> Vec<String> {
        let network = streets.network;
        let is_gone = |cells: &[usize]| {
            cells
                .iter()
                .any(|&cell| network.junction_at(cell).is_none())
        };
        let mut unreachable = Vec::new();
        for vehicle in &mut self.0 {
            let is_stranded = vehicle.duty == SavedDuty::Outbound
                && vehicle.way_out.is_empty()
                && vehicle.home == vehicle.destination
                && !has_junction(network, vehicle.home);
            if !is_gone(&vehicle.way_out) && !is_gone(&vehicle.way_back) && !is_stranded {
                continue;
            }
            junctions.remove(&vehicle.name);
            vehicle.is_queued = false;
            let department = vehicle.department;
            let [home, destination] = [vehicle.home, vehicle.destination];
            match vehicle.duty {
                SavedDuty::Servicing => {
                    vehicle.way_out.clear();
                    vehicle.way_back = department.way(streets, destination, home);
                }
                SavedDuty::Outbound => {
                    let from = vehicle.place.or(home);
                    vehicle.way_out = department.way(streets, from, destination);
                    if vehicle.way_out.is_empty() {
                        unreachable.extend(vehicle.call.clone());
                        vehicle.reset();
                        continue;
                    }
                    vehicle.way_back = department.way(streets, destination, home);
                    vehicle.start_way();
                }
                SavedDuty::Returning => {
                    let from = vehicle.place.or(home);
                    vehicle.way_out.clear();
                    vehicle.way_back = department.way(streets, from, home);
                    vehicle.start_way();
                    vehicle.remaining = 0;
                    if vehicle.way_back.is_empty() && home.is_some() {
                        vehicle.place = home;
                    }
                }
                SavedDuty::Idle | SavedDuty::Recovering | SavedDuty::Unavailable => {
                    vehicle.way_out.clear();
                    vehicle.way_back.clear();
                    vehicle.start_way();
                }
            }
        }
        unreachable
    }

    /// Moves all vehicles on by a tick. `effects` are those of obstructions.
    pub(crate) fn step(
        &mut self,
        streets: Streets,
        junctions: &mut Junctions,
        services: &Services,
        calls: &Calls,
        effects: &[Effect],
        tick: u64,
        cores: &Workers,
    ) -> Vec<Event> {
        let mut events = Vec::new();
        let stuck = cores.change(&mut self.0, |at, vehicle: &mut Responder| {
            vehicle.delay += u64::from(vehicle.is_queued);
            (vehicle.is_driving() && !vehicle.is_way_open(streets)).then_some(at)
        });
        for at in stuck {
            let vehicle = &mut self.0[at];
            let was_queued = vehicle.is_queued;
            if !vehicle.keep_way(streets) {
                events.extend(vehicle.event(Progress::Failed));
                junctions.remove(&vehicle.name);
                vehicle.reset();
            } else if was_queued && !vehicle.is_queued {
                junctions.remove(&vehicle.name);
            }
        }
        self.pass_junctions(streets.network, junctions, effects, tick, cores);

        for vehicle in &mut self.0 {
            match vehicle.duty {
                SavedDuty::Recovering => {
                    vehicle.remaining -= 1;
                    if vehicle.remaining <= 0 {
                        vehicle.remaining = 0;
                        vehicle.duty = SavedDuty::Idle;
                    }
                }
                SavedDuty::Servicing => {
                    vehicle.remaining -= 1;
                    if vehicle.remaining <= 0 && vehicle.call.is_some() {
                        vehicle.duty = SavedDuty::Returning;
                        vehicle.start_way();
                        vehicle.place = vehicle.destination;
                        events.extend(vehicle.event(Progress::Returning));
                    }
                }
                SavedDuty::Outbound | SavedDuty::Returning => {
                    let is_there = !vehicle.is_queued && vehicle.drive(streets, junctions, tick);
                    if is_there {
                        events.extend(vehicle.finish_way(services, calls));
                    }
                }
                _ => {}
            }
        }
        events
    }

    fn pass_junctions(
        &mut self,
        network: &Network,
        junctions: &mut Junctions,
        effects: &[Effect],
        tick: u64,
        cores: &Workers,
    ) {
        let open_share = |way: usize| effects[way].open_share;
        junctions.step_all(network, tick, open_share, cores);
        for vehicle in &mut self.0 {
            if vehicle.is_queued
                && let Some([_, cell]) = vehicle.step()
                && junctions.lets_go(&vehicle.name)
            {
                vehicle.move_on();
                vehicle.place = Some(cell);
                vehicle.is_queued = false;
                junctions.remove(&vehicle.name);
            }
        }
    }

    /// Lets vehicles that lose time go another way if that is clearly better.
    pub(crate) fn divert(&mut self, planner: &Planner, network: &Network) {
        for vehicle in &mut self.0 {
            if !vehicle.is_driving() || vehicle.is_queued {
                continue;
            }
            let way = vehicle.step().and_then(|cells| network.way_through(cells));
            let Some(way) = way else {
                continue;
            };
            let cells = vehicle.cells()[vehicle.at + 1..].windows(2);
            let ahead: Option<Vec<_>> = cells
                .map(|cells| network.way_through([cells[0], cells[1]]))
                .collect();
            let free = network.road_kind(way).free_flow_ticks();
            let start = Start::Along(way, f64::max(0.0, free - vehicle.progress));
            let mover = Mover::responder(vehicle.weight(), vehicle.department.is_emergency());
            let ways = ahead.and_then(|ahead| planner.diversion(start, &ahead, mover));
            let Some(ways) = ways else {
                continue;
            };
            let kept = vehicle.at + 2;
            let cells = if vehicle.duty == SavedDuty::Outbound {
                &mut vehicle.way_out
            } else {
                &mut vehicle.way_back
            };
            cells.truncate(kept);
            cells.extend(ways.iter().map(|&way| network.ends_of(way)[1]));
        }
    }

    /// How much vehicles add to the traffic on each carriageway.
    pub fn loads(&self, network: &Network) -> Vec<f64> {
        let mut loads = vec![0.0; network.carriageways().len()];
        for vehicle in self.0.iter().filter(|vehicle| vehicle.is_driving()) {
            let way = vehicle.step().and_then(|cells| network.way_through(cells));
            if let Some(way) = way {
                loads[way] += vehicle.weight();
            }
        }
        loads
    }
}

impl Responder {
    fn event(&self, progress: Progress) -> Option<Event> {
        Some(Event {
            progress,
            facility: self.facility,
            call: self.call.clone()?,
        })
    }

    /// Is ready or stands still, if it has nothing else to do. This many have a crew.
    fn report_for_duty(&mut self, in_service: u32) {
        if self.call.is_none() && self.duty != SavedDuty::Recovering {
            self.duty = if self.number <= in_service {
                SavedDuty::Idle
            } else {
                SavedDuty::Unavailable
            };
        }
    }

    /// Drives for a tick. Returns whether the way ends here.
    fn drive(&mut self, streets: Streets, junctions: &mut Junctions, tick: u64) -> bool {
        let Some(cells) = self.step() else {
            return true;
        };
        let network = streets.network;
        let Some(way) = network.way_through(cells) else {
            return false;
        };
        let ticks = self.department.ticks_along(streets, way);
        self.speed = 1.0 / f64::max(0.1, ticks / 10.0);
        self.progress += 1.0;
        if self.progress + TOLERANCE < ticks {
            return false;
        }
        let [from, through] = cells;
        self.place = Some(through);
        let Some(&next) = self.cells().get(self.at + 2) else {
            return true;
        };
        let to = network.carriageways()[way].to;
        if network.leaving(to).len() <= STREETS_WITHOUT_QUEUE {
            self.move_on();
            return false;
        }
        self.is_queued = true;
        self.progress = ticks;
        junctions.enqueue(
            [from, through, next],
            Queued {
                vehicle: self.name.clone(),
                weight: self.weight(),
                since: tick,
                is_emergency: self.department.is_emergency(),
            },
        );
        false
    }

    /// Starts work at the scene, or is home again.
    fn finish_way(&mut self, services: &Services, calls: &Calls) -> Option<Event> {
        let call = calls.get(self.call.as_ref()?);
        if self.duty == SavedDuty::Outbound {
            self.duty = SavedDuty::Servicing;
            self.start_way();
            self.place = self.destination;
            self.remaining = call.map_or(10, |call| scene_ticks(services, self.facility, call));
            return self.event(Progress::Arrived);
        }
        let event = self.event(Progress::Completed);
        self.reset();
        let recovery = services.list()[self.facility].recovery_ticks();
        if recovery > 0.0 {
            self.duty = SavedDuty::Recovering;
            self.remaining = recovery as i64;
        }
        event
    }
}

/// How long the vehicles of a facility work at the scene of a call.
pub(crate) fn scene_ticks(services: &Services, facility: usize, call: &Call) -> i64 {
    let effectiveness = services.list()[facility].operation().effectiveness;
    let crew = effectiveness.clamp(0.5, 1.25);
    let usual = match call.kind.department() {
        Department::Fire => 16.0,
        Department::Police => 10.0,
        Department::Healthcare => 12.0,
        // Collecting waste takes the same time for every crew.
        Department::Garbage | Department::Education => return 10,
    };
    let ticks = usual * (0.6 + 0.8 * call.severity.clamp(0.0, 1.0)) / crew;
    round(ticks).max(3.0) as i64
}

fn kind_of(department: Department) -> Option<SavedResponderKind> {
    match department {
        Department::Fire => Some(SavedResponderKind::FireEngine),
        Department::Police => Some(SavedResponderKind::PatrolCar),
        Department::Healthcare => Some(SavedResponderKind::Ambulance),
        Department::Garbage => Some(SavedResponderKind::GarbageTruck),
        Department::Education => None,
    }
}

fn load_responder(
    saved: SavedResponder,
    places: &Places,
) -> Result<Responder, InvalidFieldServices> {
    let facility = places
        .facility(&saved.facility_id)
        .ok_or(InvalidFieldServices)?;
    let numbers = 1..=places.services.list()[facility].vehicles;
    let mut vehicle = numbers
        .map(|number| Responder::new(places.services, facility, number))
        .find(|vehicle| vehicle.name == saved.id)
        .ok_or(InvalidFieldServices)?;
    let node = |name: Option<String>| match name {
        None => Ok(None),
        Some(name) => places.node(&name).map(Some).ok_or(InvalidFieldServices),
    };
    let way = |edges: &[String]| {
        places
            .network
            .route_cells(edges)
            .ok_or(InvalidFieldServices)
    };
    vehicle.duty = saved.state;
    vehicle.call = saved.current_job_id;
    vehicle.way_out = way(&saved.edge_ids)?;
    vehicle.way_back = way(&saved.return_edge_ids)?;
    vehicle.at = saved.current_edge_index;
    vehicle.progress = saved.edge_progress_ticks;
    vehicle.speed = saved.current_speed;
    vehicle.delay = saved.accumulated_delay_ticks;
    vehicle.place = node(saved.current_node_id)?;
    vehicle.destination = node(saved.destination_node_id)?;
    vehicle.home = node(saved.home_node_id)?;
    vehicle.remaining = saved.service_remaining_ticks;
    vehicle.is_queued = saved.queued_node_id.is_some();
    // Nobody queues who does not drive, or where the way ends.
    let waits_at = vehicle
        .is_driving()
        .then(|| vehicle.step())
        .flatten()
        .filter(|_| vehicle.at + 2 < vehicle.cells().len());
    let is_valid = vehicle.at <= vehicle.cells().len()
        && saved.department == vehicle.department.into()
        && kind_of(vehicle.department) == Some(saved.vehicle_type)
        && saved
            .queued_node_id
            .is_none_or(|name| waits_at.is_some_and(|[_, to]| places.node(&name) == Some(to)));
    if is_valid {
        Ok(vehicle)
    } else {
        Err(InvalidFieldServices)
    }
}

fn save_responder(vehicle: &Responder, places: &Places) -> SavedResponder {
    let node = |cell: Option<usize>| cell.map(|cell| places.network.node_name(cell));
    let waits_at = vehicle.step().filter(|_| vehicle.is_queued);
    SavedResponder {
        id: vehicle.name.clone(),
        facility_id: places.facility_name(vehicle.facility),
        department: vehicle.department.into(),
        vehicle_type: kind_of(vehicle.department).expect("schools have no vehicles"),
        current_job_id: vehicle.call.clone(),
        edge_ids: places.network.edge_names(&vehicle.way_out),
        return_edge_ids: places.network.edge_names(&vehicle.way_back),
        current_edge_index: vehicle.at,
        edge_progress_ticks: vehicle.progress,
        current_speed: vehicle.speed,
        state: vehicle.duty,
        accumulated_delay_ticks: vehicle.delay,
        current_node_id: node(vehicle.place),
        destination_node_id: node(vehicle.destination),
        home_node_id: node(vehicle.home),
        queued_node_id: waits_at.map(|[_, to]| places.network.node_name(to)),
        service_remaining_ticks: vehicle.remaining,
    }
}
