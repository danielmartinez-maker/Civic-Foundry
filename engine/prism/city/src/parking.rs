//! Where cars park and trucks unload.

use std::collections::{BTreeMap, HashMap, HashSet};

use prism_domain::buildings::Use;
use prism_domain::cadastre::id_order::id_key;
use prism_domain::js_math::{self, MAX_SAFE_INTEGER};
use prism_domain::parking::{
    CurbRule, SavedCurbRule, SavedFacility, SavedParking, SavedReservation,
};
use prism_world::drainage::Grid;

use crate::building_types::{Definition, Intensity};
use crate::economy::names::Place;
use crate::economy::trucks::Bay;
use crate::lots::{lot_cell, lot_id};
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

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Kind {
    /// With a rule if the building has kerbs with different ones.
    Curb(Option<CurbRule>),
    Garage,
    Lot,
}

/// Where a facility is, in the order of names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Spot {
    /// The building.
    place: Place,
    kind: Kind,
}

impl Spot {
    fn key(&self) -> (u8, Place, Kind) {
        let first = match self.kind {
            Kind::Curb(_) => 0,
            Kind::Garage => 1,
            Kind::Lot => 2,
        };
        (first, self.place, self.kind)
    }
}

impl Ord for Spot {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.key().cmp(&other.key())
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
    occupied: u64,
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

    fn has_room(&self) -> bool {
        self.occupied < self.capacity
    }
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

/// Saved places to park that share a name, are not at a building's cell, or do not
/// fit the vehicles or streets.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvalidParking;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CurbRefusal {
    NoRoad,
    /// Nobody parks along arterials.
    Arterial,
}

/// The rate must be from 0 to 4.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvalidMeterRate;

/// A building in use and the kerbs beside it.
pub struct Destination<'a> {
    pub cell: usize,
    pub definition: &'a Definition,
    /// Those of the roads beside it that have kerbs, by cell.
    pub curbs: Vec<usize>,
}

/// How a car trip ended.
pub struct Ended<'a> {
    pub trip: &'a str,
    /// How long the car stays, or `None` if it did not arrive.
    pub dwell_ticks: Option<u64>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Parking {
    facilities: BTreeMap<Spot, Facility>,
    /// By vehicle.
    reservations: HashMap<String, Reservation>,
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
    ) -> Result<Self, InvalidParking> {
        let mut parking = Self {
            facilities: BTreeMap::new(),
            reservations: HashMap::new(),
            meter_rate: 1.0,
            curb_rules: BTreeMap::new(),
        };
        let rate = saved.meter_rate_multiplier.unwrap_or(1.0);
        parking.set_meter_rate(rate).map_err(|_| InvalidParking)?;
        for rule in saved.curb_regulation_overrides.into_iter().flatten() {
            let cell = lot_cell(&format!("lot:{}", rule.segment_id), grid).ok_or(InvalidParking)?;
            let place = Place::of(cell, grid.width);
            let is_new = parking.curb_rules.insert(place, rule.regulation).is_none();
            if !is_new || check_curb(roads, cell).is_err() {
                return Err(InvalidParking);
            }
        }
        for saved in saved.facilities {
            let (spot, facility) = load_facility(&saved, grid).ok_or(InvalidParking)?;
            if parking.facilities.insert(spot, facility).is_some() {
                return Err(InvalidParking);
            }
        }
        for saved in saved.reservations {
            let spot = read_spot(&saved.facility_id, grid).ok_or(InvalidParking)?;
            let is_valid = !saved.vehicle_id.is_empty()
                && (1..=MAX_SAFE_INTEGER as u64).contains(&saved.spaces)
                && parking.facilities.contains_key(&spot)
                && saved.release_tick.is_none_or(is_count);
            let reservation = Reservation {
                spot,
                spaces: saved.spaces,
                release_tick: saved.release_tick,
            };
            let before = parking.reservations.insert(saved.vehicle_id, reservation);
            if !is_valid || before.is_some() {
                return Err(InvalidParking);
            }
        }
        let held = parking.held();
        let fits = |(spot, &count): (&Spot, &u64)| count <= parking.facilities[spot].occupied;
        held.iter().all(fits).then_some(()).ok_or(InvalidParking)?;
        Ok(parking)
    }

    pub fn saved(&self, width: usize) -> SavedParking {
        let mut vehicles: Vec<_> = self.reservations.iter().collect();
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
                .map(|(spot, facility)| save_facility(spot, facility, width))
                .collect(),
            reservations: vehicles
                .into_iter()
                .map(|(vehicle, reservation)| SavedReservation {
                    vehicle_id: vehicle.clone(),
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
            for vehicle in (0..).map(|part| cars(trip, part)) {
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
                let trip = vehicle.strip_prefix(CAR);
                let trip = trip.map(|it| it.split(PART).next().unwrap_or(it));
                reservation.release_tick.is_none() && trip.is_some_and(|it| !on_road.contains(it))
            });
        }
    }

    /// The share of all places that are taken. Places that are gone do not count.
    pub fn occupancy(&self) -> f64 {
        let legal = || self.facilities.values().filter(|it| it.is_legal);
        let places: u64 = legal().map(|it| it.capacity).sum();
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

    /// Makes the places to park those of these buildings. Where some have parked, they
    /// may stay.
    pub fn survey(&mut self, destinations: &[Destination], width: usize) {
        let mut held = self.held();
        let mut facilities = BTreeMap::new();
        for destination in destinations {
            for (spot, mut facility) in self.places_at(destination, width) {
                facility.occupied = held.remove(&spot).unwrap_or(0);
                facility.capacity = facility.capacity.max(facility.occupied);
                facilities.insert(spot, facility);
            }
        }
        for (spot, count) in held {
            let gone = Facility {
                capacity: count,
                occupied: count,
                is_legal: false,
                ..self.facilities[&spot]
            };
            facilities.insert(spot, gone);
        }
        self.facilities = facilities;
    }

    /// What there is at a building, or `None` if it has no places at all.
    pub fn supply(&self, cell: usize, width: usize) -> Option<Supply> {
        let place = Place::of(cell, width);
        let mut all = self.at(place).peekable();
        all.peek()?;
        let legal: Vec<_> = all
            .map(|(_, it)| it)
            .filter(|it| it.is_for_cars())
            .collect();
        let capacity: u64 = legal.iter().map(|it| it.capacity).sum();
        let occupied: u64 = legal.iter().map(|it| it.occupied).sum();
        let prices = legal.iter().filter(|it| it.has_room()).map(|it| it.price);
        let (mut search_ticks, mut full) = (0.0, 1.0);
        if capacity > 0 {
            let total = legal
                .iter()
                .fold(0.0, |sum, it| sum + it.search_ticks * it.capacity as f64);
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
        if self.reservations.contains_key(&cars(trip, 0)) {
            return true;
        }
        let Some(room) = self.room(cell, width) else {
            return true;
        };
        if room < count {
            return false;
        }
        let free = self.at(Place::of(cell, width));
        let free = free.filter(|(_, it)| it.is_for_cars() && it.has_room());
        let mut free: Vec<_> = free.collect();
        // Those that tie stay in the order of their names.
        free.sort_by(|(_, a), (_, b)| {
            let by_price = a.price.total_cmp(&b.price);
            by_price.then(a.search_ticks.total_cmp(&b.search_ticks))
        });
        let mut left = count;
        for (part, (spot, facility)) in free.into_iter().enumerate() {
            let taken = left.min(facility.capacity - facility.occupied);
            if taken > 0 {
                self.take(cars(trip, part), spot, taken, None);
            }
            left -= taken;
        }
        true
    }

    /// Lets a truck unload at a building, if a bay is free.
    pub fn unload(&mut self, cell: usize, width: usize, truck: &str, tick: u64) -> Bay {
        if self.reservations.contains_key(truck) {
            return Bay::Free;
        }
        let is_bay = |it: &Facility| it.is_legal && it.rule == CurbRule::Loading;
        let bays = self.at(Place::of(cell, width));
        let bays: Vec<_> = bays.filter(|(_, it)| is_bay(it)).collect();
        if bays.is_empty() {
            return Bay::None;
        }
        let Some(&(spot, _)) = bays.iter().find(|(_, it)| it.has_room()) else {
            return Bay::Full;
        };
        self.take(truck.to_owned(), spot, 1, Some(tick + UNLOADING_TICKS));
        Bay::Free
    }

    fn take(&mut self, vehicle: String, spot: Spot, spaces: u64, release_tick: Option<u64>) {
        if let Some(facility) = self.facilities.get_mut(&spot) {
            facility.occupied += spaces;
            let reservation = Reservation {
                spot,
                spaces,
                release_tick,
            };
            self.reservations.insert(vehicle, reservation);
        }
    }

    fn release_where(&mut self, is_leaving: impl Fn(&str, &Reservation) -> bool) {
        let facilities = &mut self.facilities;
        self.reservations.retain(|vehicle, reservation| {
            let leaves = is_leaving(vehicle, reservation);
            // Most stay, and to look up where takes long.
            if leaves && let Some(facility) = facilities.get_mut(&reservation.spot) {
                facility.occupied -= reservation.spaces;
            }
            !leaves
        });
    }

    /// The facilities at a building, in the order of their names.
    fn at(&self, place: Place) -> impl Iterator<Item = (Spot, Facility)> {
        let last = Kind::Curb(Some(CurbRule::TimeLimited));
        let spot = |kind| Spot { place, kind };
        let curbs = self.facilities.range(spot(Kind::Curb(None))..=spot(last));
        let others = [Kind::Garage, Kind::Lot].map(spot);
        let others = others
            .into_iter()
            .filter_map(|spot| self.facilities.get_key_value(&spot));
        curbs.chain(others).map(|(&spot, &it)| (spot, it))
    }

    /// How many vehicles have a place where.
    fn held(&self) -> BTreeMap<Spot, u64> {
        let mut held = BTreeMap::new();
        for reservation in self.reservations.values() {
            let count: &mut u64 = held.entry(reservation.spot).or_default();
            *count = count.saturating_add(reservation.spaces);
        }
        held
    }

    /// The places that a building should have.
    fn places_at(&self, destination: &Destination, width: usize) -> Vec<(Spot, Facility)> {
        let definition = destination.definition;
        let place = Place::of(destination.cell, width);
        let usual = usual_rule(definition);
        let mut by_rule: BTreeMap<CurbRule, u64> = BTreeMap::new();
        for &cell in &destination.curbs {
            let chosen = self.curb_rules.get(&Place::of(cell, width));
            *by_rule.entry(*chosen.unwrap_or(&usual)).or_default() += 1;
        }
        let is_mixed = by_rule.len() > 1;
        let curbs = by_rule.into_iter().map(|(rule, cells)| {
            let kind = Kind::Curb(is_mixed.then_some(rule));
            let price = curb_price(rule, definition.intensity) * self.meter_rate;
            (Spot { place, kind }, facility(cells * 2, price, 6.0, rule))
        });
        let mut places: Vec<_> = curbs.collect();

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
            let off_street = facility(capacity, price, search_ticks, CurbRule::None);
            places.push((Spot { place, kind }, off_street));
        }
        places
    }
}

fn facility(capacity: u64, price: f64, search_ticks: f64, rule: CurbRule) -> Facility {
    Facility {
        capacity,
        occupied: 0,
        is_legal: true,
        price,
        search_ticks,
        rule,
    }
}

const CAR: &str = "trip:";
const PART: char = '+';

/// What the cars of a trip are called in reservations. Those that park elsewhere than the
/// first are other parts.
fn cars(trip: &str, part: usize) -> String {
    match part {
        0 => format!("{CAR}{trip}"),
        _ => format!("{CAR}{trip}{PART}{part}"),
    }
}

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
        _ => CurbRule::None,
    }
}

fn curb_price(rule: CurbRule, intensity: Intensity) -> f64 {
    match rule {
        CurbRule::Metered if intensity == Intensity::High => 3.0,
        CurbRule::Metered => 1.5,
        CurbRule::Permit => 0.5,
        _ => 0.0,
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
        occupied: saved.occupied,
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

fn save_facility(spot: &Spot, facility: &Facility, width: usize) -> SavedFacility {
    SavedFacility {
        id: spot_id(spot, width),
        destination_id: building_id(spot, width),
        capacity: facility.capacity,
        occupied: facility.occupied,
        legal: facility.is_legal,
        price_per_trip: facility.price,
        base_search_ticks: facility.search_ticks,
        curb_regulation: facility.rule,
    }
}
