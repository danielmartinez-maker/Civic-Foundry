//! Where cars park and trucks unload.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Arc;

use prism_domain::buildings::Use;
use prism_domain::cadastre::id_order::id_key;
use prism_domain::js_math::{self, MAX_SAFE_INTEGER};
use prism_domain::parking::{
    CurbRule, SavedCurbRule, SavedFacility, SavedParking, SavedReservation,
};
use prism_world::drainage::Grid;

use crate::Invalid;
use crate::building_types::{Definition, Intensity};
use crate::economy::names::{Place, RANK_BITS};
use crate::economy::trucks::Bay;
use crate::ecs::Lookup;
use crate::ecs::Workers;
use crate::lots::{lot_cell, lot_id};
use crate::records::given_number;
use crate::roads::RoadKind;
use crate::zones::ZoneKind;

/// How long a truck stays at a bay.
const UNLOADING_TICKS: u64 = 12;
const HIGHEST_METER_RATE: f64 = 4.0;
/// How often reservations of cars that are gone are dropped.
const TICKS_PER_SWEEP: u64 = 100;
/// How often places to park follow the buildings.
const TICKS_PER_SURVEY: u64 = 20;
/// Not in a round, as much happens then.
const SURVEY_AT: u64 = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Kind {
    /// With a rule if the building has kerbs with different ones.
    Curb(Option<CurbRule>),
    Garage,
    Lot,
}

/// Where a facility is, in the order of names.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct Spot {
    /// The building.
    place: Place,
    kind: Kind,
}

impl Spot {
    /// The higher, the later in this order.
    fn rank(&self) -> u64 {
        let (first, rule) = match self.kind {
            Kind::Curb(None) => (0, 0),
            Kind::Curb(Some(rule)) => (0, 1 + rule as u64),
            Kind::Garage => (1, 0),
            Kind::Lot => (2, 0),
        };
        (first << (2 * RANK_BITS) | self.place.rank()) << 8 | rule
    }
}

impl Ord for Spot {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.rank().cmp(&other.rank())
    }
}

impl PartialOrd for Spot {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Facility {
    capacity: u64,
    /// Not if it is gone, and only those who are there may stay.
    is_legal: bool,
    price: f64,
    /// How long it takes to find a place if it is empty.
    search_ticks: f64,
    rule: CurbRule,
}

impl Facility {
    fn is_for_cars(&self) -> bool {
        self.is_legal && !matches!(self.rule, CurbRule::NoParking | CurbRule::Loading)
    }
}

/// Kerbs, garages and lots.
const KINDS: usize = 3;
/// How many buildings are one part of the work.
const BUILDINGS_AT_ONCE: usize = 1_024;

/// Copies share what stays the same between surveys.
#[derive(Clone, Debug, Default, PartialEq)]
struct Facilities {
    /// In the order of their names.
    all: Arc<Vec<(Spot, Facility)>>,
    /// How many places are taken in each, in the same order.
    occupied: Vec<u64>,
}

impl Facilities {
    fn position(&self, spot: &Spot) -> Option<usize> {
        self.all.binary_search_by(|it| it.0.cmp(spot)).ok()
    }

    fn get(&self, spot: &Spot) -> Option<Found> {
        Some(self.found(self.position(spot)?))
    }

    fn found(&self, at: usize) -> Found {
        let (spot, facility) = self.all[at];
        Found {
            spot,
            facility,
            occupied: self.occupied[at],
        }
    }

    /// In the order of their names.
    fn iter(&self) -> impl Iterator<Item = Found> {
        (0..self.all.len()).map(|at| self.found(at))
    }

    /// Those at a building, in the order of their names.
    fn at(&self, place: Place) -> impl Iterator<Item = Found> {
        let spot = |kind| Spot { place, kind };
        let first = spot(Kind::Curb(None));
        let first = self.all.partition_point(|it| it.0 < first);
        let is_curb = move |it: &Spot| it.place == place && matches!(it.kind, Kind::Curb(_));
        let curbs = (first..self.all.len()).take_while(move |&at| is_curb(&self.all[at].0));
        let others = [Kind::Garage, Kind::Lot].map(spot);
        let others = others.into_iter().filter_map(|it| self.position(&it));
        curbs.chain(others).map(|at| self.found(at))
    }

    fn occupied_mut(&mut self, spot: &Spot) -> Option<&mut u64> {
        let at = self.position(spot)?;
        self.occupied.get_mut(at)
    }
}

/// With how many places are taken in each. No two are in the same spot.
impl From<Vec<(Spot, Facility, u64)>> for Facilities {
    fn from(mut all: Vec<(Spot, Facility, u64)>) -> Self {
        // Nearly always they are already.
        if !all.is_sorted_by_key(|it| it.0.rank()) {
            all.sort_by_key(|it| it.0.rank());
        }
        Self {
            occupied: all.iter().map(|it| it.2).collect(),
            all: Arc::new(all.into_iter().map(|it| (it.0, it.1)).collect()),
        }
    }
}

/// A facility as it is now.
#[derive(Clone, Copy, Debug)]
struct Found {
    spot: Spot,
    facility: Facility,
    occupied: u64,
}

impl Found {
    fn has_room(&self) -> bool {
        self.occupied < self.facility.capacity
    }
}

/// Who has a place. Names that the game made take no memory of their own, as big cities have
/// tens of thousands of them.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
enum Vehicle {
    /// The cars of a trip. Those that park elsewhere than the first are other parts.
    Cars {
        trip: u64,
        part: u32,
    },
    Truck(u64),
    /// Only old saves have others.
    Other(Arc<str>),
}

impl Vehicle {
    fn cars(trip: &str, part: u32) -> Self {
        match number(TRIP, trip) {
            Some(trip) => Self::Cars { trip, part },
            None if part == 0 => Self::Other(format!("{CAR}{trip}").into()),
            None => Self::Other(format!("{CAR}{trip}{PART}{part}").into()),
        }
    }

    fn read(name: &str) -> Self {
        if let Some(number) = number(TRUCK, name) {
            return Self::Truck(number);
        }
        let known = name.strip_prefix(CAR).and_then(|trip| {
            let (trip, part) = match trip.split_once(PART) {
                Some((trip, part)) => (trip, number("", part)?.try_into().ok()?),
                None => (trip, 0),
            };
            let trip = number(TRIP, trip)?;
            Some(Self::Cars { trip, part })
        });
        known.unwrap_or_else(|| Self::Other(name.into()))
    }

    fn name(&self) -> String {
        match self {
            Self::Cars { trip, part: 0 } => format!("{CAR}{TRIP}{trip}"),
            Self::Cars { trip, part } => format!("{CAR}{TRIP}{trip}{PART}{part}"),
            Self::Truck(number) => format!("{TRUCK}{number}"),
            Self::Other(name) => name.to_string(),
        }
    }

    /// The name of its trip, unless it is a truck.
    fn trip(&self) -> Option<String> {
        let name = match self {
            Self::Cars { trip, .. } => return Some(format!("{TRIP}{trip}")),
            Self::Truck(_) => return None,
            Self::Other(name) => name.strip_prefix(CAR)?,
        };
        Some(name.split(PART).next().unwrap_or(name).to_owned())
    }
}

/// The number in a name that the game made.
fn number(prefix: &str, name: &str) -> Option<u64> {
    given_number(prefix, name)?;
    name[prefix.len()..].parse().ok()
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Reservation {
    spot: Spot,
    /// How many places it takes, as a trip can stand for several cars.
    spaces: u64,
    /// When the vehicle leaves, once it has arrived.
    release_tick: Option<u64>,
}

/// What a driver finds at a building.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Supply {
    pub available: u64,
    /// The lowest.
    pub price: f64,
    pub search_ticks: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CurbRefusal {
    NoRoad,
    /// Nobody parks along arterials.
    Arterial,
}

/// The rate must be from 0 to 4.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvalidMeterRate;

/// How a car trip ended.
pub struct Ended<'a> {
    pub trip: &'a str,
    /// How long the car stays, or `None` if it did not arrive.
    pub dwell_ticks: Option<u64>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Parking {
    facilities: Facilities,
    reservations: Lookup<Vehicle, Reservation>,
    /// Multiplies all prices.
    meter_rate: f64,
    /// What the player chose, by road cell.
    curb_rules: BTreeMap<Place, CurbRule>,
}

impl Parking {
    pub fn load(
        saved: SavedParking,
        grid: &Grid,
        roads: &[Option<RoadKind>],
    ) -> Result<Self, Invalid> {
        let mut parking = Self {
            facilities: Facilities::default(),
            reservations: Lookup::default(),
            meter_rate: 1.0,
            curb_rules: BTreeMap::new(),
        };
        let rate = saved.meter_rate_multiplier.unwrap_or(1.0);
        parking
            .set_meter_rate(rate)
            .map_err(|_| Invalid("parking"))?;
        for rule in saved.curb_regulation_overrides.into_iter().flatten() {
            let cell =
                lot_cell(&format!("lot:{}", rule.segment_id), grid).ok_or(Invalid("parking"))?;
            let place = Place::of(cell, grid.width);
            let is_new = parking.curb_rules.insert(place, rule.regulation).is_none();
            if !is_new || check_curb(roads, cell).is_err() {
                return Err(Invalid("parking"));
            }
        }
        let mut facilities = Vec::new();
        for saved in saved.facilities {
            let (spot, facility) = load_facility(&saved, grid).ok_or(Invalid("parking"))?;
            facilities.push((spot, facility, saved.occupied));
        }
        parking.facilities = facilities.into();
        let known = &parking.facilities.all;
        if !known.is_sorted_by(|a, b| a.0 < b.0) {
            return Err(Invalid("parking"));
        }
        for saved in saved.reservations {
            let spot = read_spot(&saved.facility_id, grid).ok_or(Invalid("parking"))?;
            let is_valid = !saved.vehicle_id.is_empty()
                && (1..=MAX_SAFE_INTEGER as u64).contains(&saved.spaces)
                && parking.facilities.get(&spot).is_some()
                && saved.release_tick.is_none_or(is_count);
            let reservation = Reservation {
                spot,
                spaces: saved.spaces,
                release_tick: saved.release_tick,
            };
            let before = parking
                .reservations
                .insert(Vehicle::read(&saved.vehicle_id), reservation);
            if !is_valid || before.is_some() {
                return Err(Invalid("parking"));
            }
        }
        let fits = |(spot, count): (Spot, u64)| {
            let there = parking.facilities.get(&spot);
            there.is_some_and(|it| count <= it.occupied)
        };
        let mut held = parking.count_held().into_iter();
        held.all(fits).then_some(()).ok_or(Invalid("parking"))?;
        Ok(parking)
    }

    pub fn saved(&self, width: usize) -> SavedParking {
        let vehicles = self.reservations.iter();
        let mut vehicles: Vec<_> = vehicles.map(|(it, held)| (it.name(), held)).collect();
        vehicles.sort_by_cached_key(|(vehicle, _)| id_key(vehicle));
        let rules = self.curb_rules.iter();
        let rules = rules.map(|(place, &regulation)| SavedCurbRule {
            segment_id: lot_id(place.cell(width), width)["lot:".len()..].to_owned(),
            regulation,
        });
        SavedParking {
            meter_rate_multiplier: (self.meter_rate != 1.0).then_some(self.meter_rate),
            curb_regulation_overrides: (!self.curb_rules.is_empty()).then(|| rules.collect()),
            facilities: self
                .facilities
                .iter()
                .map(|it| save_facility(&it, width))
                .collect(),
            reservations: vehicles
                .into_iter()
                .map(|(vehicle, reservation)| SavedReservation {
                    vehicle_id: vehicle,
                    facility_id: spot_id(&reservation.spot, width),
                    release_tick: reservation.release_tick,
                    spaces: reservation.spaces,
                })
                .collect(),
        }
    }

    /// `survey` has to follow, so that prices change.
    pub fn meter_rate(&self) -> f64 {
        self.meter_rate
    }

    pub fn set_meter_rate(&mut self, rate: f64) -> Result<(), InvalidMeterRate> {
        if !(0.0..=HIGHEST_METER_RATE).contains(&rate) {
            return Err(InvalidMeterRate);
        }
        self.meter_rate = rate;
        Ok(())
    }

    /// Sets the rule for the kerb along a road, or goes back to that of the buildings.
    /// `survey` has to follow.
    /// What the player chose for the kerb of a road cell.
    pub fn chosen_rule(&self, cell: usize, width: usize) -> Option<CurbRule> {
        self.curb_rules.get(&Place::of(cell, width)).copied()
    }

    pub fn set_curb_rule(
        &mut self,
        roads: &[Option<RoadKind>],
        cell: usize,
        width: usize,
        rule: Option<CurbRule>,
    ) -> Result<(), CurbRefusal> {
        check_curb(roads, cell)?;
        let place = Place::of(cell, width);
        match rule {
            Some(rule) => self.curb_rules.insert(place, rule),
            None => self.curb_rules.remove(&place),
        };
        Ok(())
    }

    /// Forgets the rules for kerbs that are gone.
    pub fn follow_roads(&mut self, roads: &[Option<RoadKind>], width: usize) {
        self.curb_rules
            .retain(|place, _| check_curb(roads, place.cell(width)).is_ok());
    }

    /// Lets cars stay or leave after their trips. `on_road` has the trips under way.
    pub fn advance<'a>(
        &mut self,
        tick: u64,
        ended: impl Iterator<Item = Ended<'a>>,
        on_road: impl FnOnce() -> HashSet<&'a str>,
    ) {
        for Ended { trip, dwell_ticks } in ended {
            for vehicle in (0..).map(|part| Vehicle::cars(trip, part)) {
                let Some(reservation) = self.reservations.get_mut(&vehicle) else {
                    break;
                };
                if reservation.release_tick.is_none() {
                    // Those who do not arrive leave their places at once.
                    reservation.release_tick = Some(tick + dwell_ticks.unwrap_or(0));
                }
            }
        }
        self.release_where(|_, reservation| reservation.release_tick.is_some_and(|at| at <= tick));
        if tick.is_multiple_of(TICKS_PER_SWEEP) {
            let on_road = on_road();
            self.release_where(|vehicle, reservation| {
                let is_gone = |trip: String| !on_road.contains(&*trip);
                reservation.release_tick.is_none() && vehicle.trip().is_some_and(is_gone)
            });
        }
    }

    /// The share of all places that are taken. Places that are gone do not count.
    pub fn occupancy(&self) -> f64 {
        let legal = || self.facilities.iter().filter(|it| it.facility.is_legal);
        let places: u64 = legal().map(|it| it.facility.capacity).sum();
        let taken: u64 = legal().map(|it| it.occupied).sum();
        if places == 0 {
            0.0
        } else {
            taken as f64 / places as f64
        }
    }

    pub fn is_survey_due(tick: u64) -> bool {
        tick % TICKS_PER_SURVEY == SURVEY_AT
    }

    /// Finds out which facilities the buildings in use have. `curbs` tells which roads beside a
    /// cell have kerbs, by cell.
    pub fn survey(
        &mut self,
        workers: &Workers,
        buildings: &[(usize, &Definition)],
        curbs: impl Fn(usize) -> [Option<usize>; 4] + Sync,
        width: usize,
    ) {
        // The order of the buildings decides that of the facilities of each kind, so only they have
        // to be sorted.
        let place = |at: usize| (Place::of(buildings[at].0, width).rank(), at);
        let mut order: Vec<_> = (0..buildings.len()).map(place).collect();
        order.sort_unstable();
        let parts: Vec<_> = order.chunks(BUILDINGS_AT_ONCE).collect();
        let part = |(): &mut (), part: usize| {
            let mut found = <[Vec<(Spot, Facility)>; KINDS]>::default();
            for &(_, at) in parts[part] {
                let (cell, definition) = buildings[at];
                self.add_places(cell, definition, curbs(cell), width, &mut found);
            }
            found
        };
        let mut parts = workers.map(parts.len(), || (), part);
        let count = parts.iter().flatten().map(Vec::len).sum();
        let mut facilities = Vec::with_capacity(count);
        for kind in 0..KINDS {
            for part in &mut parts {
                facilities.append(&mut part[kind]);
            }
        }

        let mut occupied = vec![0; facilities.len()];
        let mut gone = Vec::new();
        let mut next = 0;
        for (spot, count) in self.held() {
            let rank = spot.rank();
            while facilities.get(next).is_some_and(|it| it.0.rank() < rank) {
                next += 1;
            }
            match facilities.get_mut(next).filter(|it| it.0 == spot) {
                Some((_, facility)) => {
                    facility.capacity = facility.capacity.max(count);
                    occupied[next] = count;
                }
                None => gone.push((spot, count)),
            }
        }
        if gone.is_empty() {
            self.facilities = Facilities {
                all: Arc::new(facilities),
                occupied,
            };
            return;
        }
        let facilities = facilities.into_iter().zip(occupied);
        let mut facilities: Vec<_> = facilities
            .map(|((spot, facility), occupied)| (spot, facility, occupied))
            .collect();
        for (spot, count) in gone {
            // Whoever holds a place holds one of a facility that is known.
            if let Some(Found { facility, .. }) = self.facilities.get(&spot) {
                let gone = Facility {
                    capacity: count,
                    is_legal: false,
                    ..facility
                };
                facilities.push((spot, gone, count));
            }
        }
        self.facilities = facilities.into();
    }

    /// What there is at a building, or `None` if it has no places at all.
    pub fn supply(&self, cell: usize, width: usize) -> Option<Supply> {
        let place = Place::of(cell, width);
        let mut all = self.facilities.at(place).peekable();
        all.peek()?;
        let legal: Vec<_> = all.filter(|it| it.facility.is_for_cars()).collect();
        let capacity: u64 = legal.iter().map(|it| it.facility.capacity).sum();
        let occupied: u64 = legal.iter().map(|it| it.occupied).sum();
        let prices = legal.iter().filter(|it| it.has_room());
        let prices = prices.map(|it| it.facility.price);
        let (mut search_ticks, mut full) = (0.0, 1.0);
        if capacity > 0 {
            let total = legal.iter().map(|it| &it.facility);
            let total = total.fold(0.0, |sum, it| sum + it.search_ticks * it.capacity as f64);
            search_ticks = total / capacity as f64;
            full = occupied as f64 / capacity as f64;
        }
        Some(Supply {
            available: capacity.saturating_sub(occupied),
            price: prices.reduce(f64::min).unwrap_or(0.0),
            search_ticks: search_ticks * (1.0 + full * 2.0),
        })
    }

    /// How many cars can still park at a building. `None` if there are no limits, as at
    /// buildings without places.
    pub fn room(&self, cell: usize, width: usize) -> Option<u64> {
        self.supply(cell, width).map(|it| it.available)
    }

    /// Keeps the cheapest places at a building for so many cars on this trip. Returns false if
    /// there are too few. Buildings without places have no limits.
    pub fn reserve(&mut self, cell: usize, width: usize, trip: &str, count: u64) -> bool {
        if self.reservations.contains_key(&Vehicle::cars(trip, 0)) {
            return true;
        }
        let Some(room) = self.room(cell, width) else {
            return true;
        };
        if room < count {
            return false;
        }
        let free = self.facilities.at(Place::of(cell, width));
        let free = free.filter(|it| it.facility.is_for_cars() && it.has_room());
        let mut free: Vec<_> = free.collect();
        // Those that tie stay in the order of their names.
        free.sort_by(|a, b| {
            let (a, b) = (&a.facility, &b.facility);
            let by_price = a.price.total_cmp(&b.price);
            by_price.then(a.search_ticks.total_cmp(&b.search_ticks))
        });
        let mut left = count;
        for (part, it) in (0..).zip(free) {
            let taken = left.min(it.facility.capacity - it.occupied);
            if taken > 0 {
                self.take(Vehicle::cars(trip, part), it.spot, taken, None);
            }
            left -= taken;
        }
        true
    }

    /// Lets a truck unload at a building, if a bay is free.
    pub fn unload(&mut self, cell: usize, width: usize, truck: &str, tick: u64) -> Bay {
        let truck = Vehicle::read(truck);
        if self.reservations.contains_key(&truck) {
            return Bay::Free;
        }
        let is_bay = |it: &Facility| it.is_legal && it.rule == CurbRule::Loading;
        let bays = self.facilities.at(Place::of(cell, width));
        let bays: Vec<_> = bays.filter(|it| is_bay(&it.facility)).collect();
        if bays.is_empty() {
            return Bay::None;
        }
        let Some(&Found { spot, .. }) = bays.iter().find(|it| it.has_room()) else {
            return Bay::Full;
        };
        self.take(truck, spot, 1, Some(tick + UNLOADING_TICKS));
        Bay::Free
    }

    fn take(&mut self, vehicle: Vehicle, spot: Spot, spaces: u64, release_tick: Option<u64>) {
        if let Some(occupied) = self.facilities.occupied_mut(&spot) {
            *occupied += spaces;
            let reservation = Reservation {
                spot,
                spaces,
                release_tick,
            };
            self.reservations.insert(vehicle, reservation);
        }
    }

    fn release_where(&mut self, is_leaving: impl Fn(&Vehicle, &Reservation) -> bool) {
        let facilities = &mut self.facilities;
        self.reservations.retain(|vehicle, reservation| {
            let leaves = is_leaving(vehicle, reservation);
            // Most stay, and to look up where takes long.
            if leaves && let Some(occupied) = facilities.occupied_mut(&reservation.spot) {
                *occupied -= reservation.spaces;
            }
            !leaves
        });
    }

    /// How many vehicles have a place where.
    /// How many spaces vehicles hold at each facility, in the order of these.
    fn held(&self) -> Vec<(Spot, u64)> {
        let known = self.facilities.all.iter().zip(&self.facilities.occupied);
        let held = self.reservations.values();
        let held = held.map(|it| u128::from(it.spaces)).sum::<u128>();
        let occupied = self.facilities.occupied.iter().copied();
        // Nowhere are more held than are occupied, but it can be less in a city just loaded.
        if held == occupied.map(u128::from).sum::<u128>() {
            let taken = known.filter(|(_, occupied)| **occupied > 0);
            return taken
                .map(|((spot, _), &occupied)| (*spot, occupied))
                .collect();
        }
        self.count_held()
    }

    /// The same from the vehicles.
    fn count_held(&self) -> Vec<(Spot, u64)> {
        let mut held: HashMap<Spot, u64> = HashMap::new();
        for reservation in self.reservations.values() {
            let count = held.entry(reservation.spot).or_default();
            *count = count.saturating_add(reservation.spaces);
        }
        let mut held: Vec<_> = held.into_iter().collect();
        held.sort_unstable_by_key(|it| it.0.rank());
        held
    }

    /// The places that a building should have.
    /// Adds the facilities of a building to those of their kind: kerbs, garages and lots, in the
    /// order of their names.
    fn add_places(
        &self,
        cell: usize,
        definition: &Definition,
        curbs: [Option<usize>; 4],
        width: usize,
        to: &mut [Vec<(Spot, Facility)>; KINDS],
    ) {
        let place = Place::of(cell, width);
        let usual = usual_rule(definition);
        let mut rules = curbs.map(|cell| {
            let chosen = self.curb_rules.get(&Place::of(cell?, width));
            Some(*chosen.unwrap_or(&usual))
        });
        // Those of the same kind together, and no kerb first.
        rules.sort_unstable();
        let is_mixed = rules.iter().flatten().any(|it| Some(*it) != rules[3]);
        for cells in rules.chunk_by(|a, b| a == b) {
            let (Some(rule), cells) = (cells[0], cells.len() as u64) else {
                continue;
            };
            let kind = Kind::Curb(is_mixed.then_some(rule));
            let price = curb_price(rule, definition.intensity) * self.meter_rate;
            to[0].push((Spot { place, kind }, facility(cells * 2, price, 6.0, rule)));
        }

        let (kind, share, price, search_ticks) = match definition.intensity {
            Intensity::Low => (Kind::Lot, 0.6, 1.0, 1.0),
            Intensity::Medium => (Kind::Lot, 0.3, 1.0, 2.0),
            Intensity::High => (Kind::Garage, 0.12, 4.0, 1.0),
        };
        let people =
            f64::from(definition.resident_capacity) * 0.5 + f64::from(definition.job_capacity);
        let capacity = js_math::round(people * share) as u64;
        if capacity > 0 {
            let price = price * self.meter_rate;
            let facility = facility(capacity, price, search_ticks, CurbRule::None);
            let all = &mut to[if kind == Kind::Garage { 1 } else { 2 }];
            all.push((Spot { place, kind }, facility));
        }
    }
}

fn facility(capacity: u64, price: f64, search_ticks: f64, rule: CurbRule) -> Facility {
    Facility {
        capacity,
        is_legal: true,
        price,
        search_ticks,
        rule,
    }
}

const CAR: &str = "trip:";
const PART: char = '+';
/// Before the numbers of trips and trucks.
const TRIP: &str = "trip:";
const TRUCK: &str = "freight-vehicle:";

fn check_curb(roads: &[Option<RoadKind>], cell: usize) -> Result<(), CurbRefusal> {
    match roads[cell] {
        None => Err(CurbRefusal::NoRoad),
        Some(RoadKind::Arterial) => Err(CurbRefusal::Arterial),
        Some(_) => Ok(()),
    }
}

/// The rule for the kerb in front of a building unless the player chose another.
fn usual_rule(definition: &Definition) -> CurbRule {
    let is_low = definition.intensity == Intensity::Low;
    match definition.zone {
        ZoneKind::Commercial if !is_low || definition.typology.primary_use == Use::Retail => {
            CurbRule::Metered
        }
        ZoneKind::Industrial => CurbRule::TimeLimited,
        ZoneKind::Residential if definition.intensity == Intensity::High => CurbRule::Permit,
        ZoneKind::Residential | ZoneKind::Commercial => CurbRule::None,
    }
}

fn curb_price(rule: CurbRule, intensity: Intensity) -> f64 {
    match rule {
        CurbRule::Metered if intensity == Intensity::High => 3.0,
        CurbRule::Metered => 1.5,
        CurbRule::Permit => 0.5,
        CurbRule::Loading | CurbRule::NoParking | CurbRule::None | CurbRule::TimeLimited => 0.0,
    }
}

fn rule_name(rule: CurbRule) -> &'static str {
    match rule {
        CurbRule::Loading => "loading",
        CurbRule::Metered => "metered",
        CurbRule::NoParking => "no-parking",
        CurbRule::None => "none",
        CurbRule::Permit => "permit",
        CurbRule::TimeLimited => "time-limited",
    }
}

const CURB_RULES: [CurbRule; 6] = [
    CurbRule::Loading,
    CurbRule::Metered,
    CurbRule::NoParking,
    CurbRule::None,
    CurbRule::Permit,
    CurbRule::TimeLimited,
];

fn building_id(spot: &Spot, width: usize) -> String {
    format!("building:{}", lot_id(spot.place.cell(width), width))
}

fn spot_id(spot: &Spot, width: usize) -> String {
    let building = building_id(spot, width);
    match spot.kind {
        Kind::Curb(None) => format!("inv:curb:{building}"),
        Kind::Curb(Some(rule)) => format!("inv:curb:{building}#{}", rule_name(rule)),
        Kind::Garage => format!("inv:garage:{building}"),
        Kind::Lot => format!("inv:lot:{building}"),
    }
}

fn read_spot(name: &str, grid: &Grid) -> Option<Spot> {
    let (kind, building) = name.strip_prefix("inv:")?.split_once(':')?;
    let (building, kind) = match (kind, building.split_once('#')) {
        ("curb", None) => (building, Kind::Curb(None)),
        ("curb", Some((building, rule))) => {
            let rule = CURB_RULES.into_iter().find(|&it| rule_name(it) == rule)?;
            (building, Kind::Curb(Some(rule)))
        }
        ("garage", None) => (building, Kind::Garage),
        ("lot", None) => (building, Kind::Lot),
        _ => return None,
    };
    let cell = lot_cell(building.strip_prefix("building:")?, grid)?;
    let place = Place::of(cell, grid.width);
    Some(Spot { place, kind })
}

fn is_count(number: u64) -> bool {
    number <= MAX_SAFE_INTEGER as u64
}

fn load_facility(saved: &SavedFacility, grid: &Grid) -> Option<(Spot, Facility)> {
    let spot = read_spot(&saved.id, grid)?;
    let is_amount = |amount: f64| amount.is_finite() && amount >= 0.0;
    let is_valid = saved.destination_id == building_id(&spot, grid.width)
        && is_count(saved.capacity)
        && saved.occupied <= saved.capacity
        && is_amount(saved.price_per_trip)
        && is_amount(saved.base_search_ticks);
    let facility = Facility {
        is_legal: saved.legal,
        ..facility(
            saved.capacity,
            saved.price_per_trip,
            saved.base_search_ticks,
            saved.curb_regulation,
        )
    };
    is_valid.then_some((spot, facility))
}

fn save_facility(found: &Found, width: usize) -> SavedFacility {
    let (spot, facility) = (&found.spot, &found.facility);
    SavedFacility {
        id: spot_id(spot, width),
        destination_id: building_id(spot, width),
        capacity: facility.capacity,
        occupied: found.occupied,
        legal: facility.is_legal,
        price_per_trip: facility.price,
        base_search_ticks: facility.search_ticks,
        curb_regulation: facility.rule,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vehicles_keep_their_names() {
        let known = ["trip:trip:7", "trip:trip:7+12", "freight-vehicle:31"];
        for name in known {
            assert!(!matches!(Vehicle::read(name), Vehicle::Other(_)), "{name}");
        }
        let odd = [
            "trip:trip:07",
            "trip:trip:7+0",
            "trip:trip:7+",
            "trip:trip:7+1+2",
            "trip:trip:7+99999999999",
            "trip:commute",
            "trip:commute+2",
            "freight-vehicle:",
            "freight-vehicle:0",
            "a car",
        ];
        for name in known.iter().chain(&odd) {
            assert_eq!(Vehicle::read(name).name(), *name);
        }
        for (trip, part) in [("trip:7", 0), ("trip:7", 3), ("commute", 0), ("commute", 2)] {
            let vehicle = Vehicle::cars(trip, part);
            assert_eq!(Vehicle::read(&vehicle.name()), vehicle);
            assert_eq!(vehicle.trip().as_deref(), Some(trip));
        }
        assert_eq!(Vehicle::Truck(3).trip(), None);
    }

    #[test]
    fn copies_count_their_own_cars() {
        let spot = |x| Spot {
            place: Place::of(x, 9),
            kind: Kind::Lot,
        };
        let lot = facility(4, 1.0, 1.0, CurbRule::None);
        let facilities = vec![(spot(2), lot, 0), (spot(5), lot, 0)];
        let mut first = Parking {
            facilities: facilities.into(),
            reservations: Lookup::default(),
            meter_rate: 1.0,
            curb_rules: BTreeMap::new(),
        };
        assert!(first.reserve(2, 9, "trip:1", 3));
        let mut second = first.clone();
        assert!(!second.reserve(2, 9, "trip:2", 2));
        assert!(second.reserve(5, 9, "trip:2", 2));
        let ended = Ended {
            trip: "trip:1",
            dwell_ticks: None,
        };
        second.advance(7, [ended].into_iter(), HashSet::new);
        let rooms = |parking: &Parking| [2, 5].map(|cell| parking.room(cell, 9));
        assert_eq!(rooms(&first), [Some(1), Some(4)]);
        assert_eq!(rooms(&second), [Some(4), Some(2)]);
        assert!(Arc::ptr_eq(&first.facilities.all, &second.facilities.all));
    }

    #[test]
    fn who_holds_a_place_is_known_after_a_survey() {
        let mut city = crate::city::City::living().ok().unwrap();
        let mut held = 0;
        for _ in 0..120 {
            city.step().unwrap();
            assert_eq!(city.parking().held(), city.parking().count_held());
            held = held.max(city.parking().held().len());
        }
        assert!(held > 0);
        // A save can have more that are taken than vehicles hold. That ends with a survey.
        let mut parking = city.parking().clone();
        let free = parking.facilities.occupied.iter().position(|&it| it == 0);
        parking.facilities.occupied[free.unwrap()] = 1;
        assert_eq!(parking.held(), city.parking().held());
    }
}
