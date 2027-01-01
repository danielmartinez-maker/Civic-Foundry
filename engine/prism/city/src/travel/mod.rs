//! Who travels where and how. People from every home go to work and to shops. They walk,
//! cycle, take transit or drive, whatever costs them the least time and money.

use crate::Invalid;
use std::collections::{BTreeMap, HashSet, VecDeque};

use prism_domain::js_math::MAX_SAFE_INTEGER;
use prism_domain::math;
use prism_domain::travel::{
    SavedChoices, SavedCrossing, SavedDecision, SavedTravel, SavedTripGeneration, TravelMode,
};
use prism_world::drainage::Grid;
use prism_world::js_math::clamp01;
use prism_world::random::SeededRandom;
use prism_world::terrain::Terrain;
use serde::Serialize;

use crate::coverage::Streets;
use crate::economy::names::{LineNumber, TripNumber};
use crate::ecs::Workers;
use crate::homes::Address;
use crate::junctions::Junctions;
use crate::network::{BICYCLE, Network};
use crate::parking::Parking;
use crate::planner::{Mover, Planner, Start, search};
use crate::reached::Reached;
use crate::roads::RoadKind;
use crate::routes::{Board, Route};
use crate::signals::Control;
use crate::traffic::{Purpose, Traffic, Trip};
use crate::transit::Transit;
use crate::transit::passengers::Cohort;
use crate::transit::performance::Performance;
use crate::weather::hash_unit;

use demand::Segment;
pub(crate) use demand::{Demand, USUAL_MONEY_WEIGHT};
pub(crate) use journeys::TransitMap;
use journeys::{CHANGE_TICKS, Journey};
use shops::Pull;

pub(crate) mod demand;
pub mod journeys;
mod shops;

/// People travel this often.
pub(crate) const TICKS_PER_ROUND: u64 = 100;
/// Homes are in so many groups that leave one after the other. All at once, they would take
/// too long for one tick, and fill the streets at the same time.
pub(crate) const GROUPS: usize = 50;
const TICKS_PER_GROUP: u64 = TICKS_PER_ROUND / GROUPS as u64;
/// Not when a round or a month ends, as much else happens then.
const GROUPS_LEAVE_AT: u64 = 1;
/// People who go from one home to one place at the same time share a trip, and so do some who
/// go elsewhere if a home has more than this many trips for a purpose. Who stands for them
/// changes from round to round.
const PEOPLE_PER_TRIP: f64 = 10.0;
const MOST_TRIPS: f64 = 4.0;
/// How many ticks more people hardly mind when they choose how to travel.
const HARDLY_MATTERS: f64 = 12.0;
/// Fewer than this share of those who choose alike are none.
const FEWEST: f64 = 0.05;
/// People like a shop half as much if it is this many cells farther away.
const FARTHER_SHOP: f64 = 8.0;
/// Share of the residents who go shopping in a round.
const SHOPPERS: f64 = 0.25;
/// Decisions and journeys that are remembered.
const MEMORY: usize = 128;

pub const WALK_TICKS: u64 = 18;
pub const CYCLE_TICKS: u64 = 9;
const CYCLE_EFFORT: f64 = 40.0;
const LONGEST_WALK: f64 = 12.0;
/// For those who cannot walk far. They also mind walks, waits and crowds more.
const LONGEST_SHORT_WALK: f64 = 4.0;
const LONGEST_RIDE: usize = 40;
const REDUCED_CROWDING: f64 = 1.5;
const REDUCED_WAITING: f64 = 1.5;
const REDUCED_WALKING: f64 = 2.0;
const REDUCED_CHANGING: f64 = 2.0;
const FUEL_PER_CELL: f64 = 0.05;
/// Ticks that people allow for delays if nothing moves at all.
const MOST_DELAY: f64 = 20.0;
/// Pedestrians look this long before they cross where there is no light.
const LOOK_TICKS: f64 = 3.0;
/// What people on foot dislike, in ticks: a slope of 100 %, a cell along an arterial and one
/// along a street that is full.
const SLOPE_ON_FOOT: f64 = 100.0;
const BESIDE_ARTERIAL: f64 = 3.0;
const BESIDE_TRAFFIC: f64 = 4.0;
/// Those who cycle only mind to go up.
const CLIMB_BY_BICYCLE: f64 = 150.0;
/// No slope is worse than this.
const MOST_SLOPE: f64 = 18.0;
/// Only junctions of at least this many streets have crossings.
const STREETS_WITH_CROSSING: usize = 3;

/// When people cross at a junction, up to but not including the end.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct Crossing {
    cell: usize,
    start: u64,
    end: u64,
}

/// Each only once, in the order in which people planned them.
#[derive(Clone, Debug, Default, PartialEq)]
struct Crossings {
    list: Vec<Crossing>,
    known: HashSet<Crossing>,
}

impl Crossings {
    fn add(&mut self, crossing: Crossing) {
        if self.known.insert(crossing) {
            self.list.push(crossing);
        }
    }

    fn retain(&mut self, is_kept: impl Fn(&Crossing) -> bool) {
        self.list.retain(|crossing| {
            let is_kept = is_kept(crossing);
            if !is_kept {
                self.known.remove(crossing);
            }
            is_kept
        });
    }
}

impl From<Vec<Crossing>> for Crossings {
    fn from(list: Vec<Crossing>) -> Self {
        Self {
            known: list.iter().copied().collect(),
            list,
        }
    }
}

/// Someone's way on foot or by bicycle, to show on the map.
#[derive(Clone, Debug, PartialEq)]
pub struct StreetJourney {
    /// The number of the trip.
    pub trip: u64,
    pub origin: usize,
    pub destination: usize,
    pub purpose: Purpose,
    pub departed: u64,
    pub is_cycling: bool,
    pub weight: f64,
    pub cells: Vec<usize>,
}

/// How people got around lately, and how transit does.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TravelReport {
    pub car_mode_share: f64,
    pub transit_mode_share: f64,
    pub active_mode_share: f64,
    pub unmet_share: f64,
    /// How well people reach where they want to go, from 0 to 1.
    pub person_accessibility: f64,
    pub ridership: f64,
    pub mean_wait_ticks: f64,
    pub reliability: f64,
    pub crowding: f64,
    pub transit_operating_cost: f64,
    pub transit_fare_revenue: f64,
}

#[cfg(test)]
impl TravelReport {
    /// What is only about residents on everyday trips. Guests of the city fill buses too.
    pub fn of_residents(&self) -> [f64; 5] {
        [
            self.car_mode_share,
            self.transit_mode_share,
            self.active_mode_share,
            self.unmet_share,
            self.person_accessibility,
        ]
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Travel {
    random: SeededRandom,
    /// The number of the next trip.
    next_trip: u64,
    /// The last ones, oldest first.
    decisions: VecDeque<SavedDecision>,
    /// Ticks that crowds cost everyone who takes transit.
    crowding: f64,
    /// What the city has paid and got for transit so far.
    paid: f64,
    earned: f64,
    crossings: Crossings,
    reached: Reached,
    /// Not saved. The last ones, oldest first.
    journeys: VecDeque<StreetJourney>,
    /// People who took a taxi and are not counted yet. Nobody is left between ticks.
    taxi_rides: f64,
}

/// Where people from one place go.
enum To<'a> {
    /// With how many go there.
    These(&'a [(usize, f64)]),
    /// So many go to any shop.
    Shops(&'a Pull, f64),
}

/// Everyone and everything that travelers depend on. They only fill cars, transit
/// and parking places.
pub(crate) struct Scene<'a, 'b> {
    /// With how long carriageways take for everything but cars.
    pub streets: Streets<'a>,
    pub groups: &'a crate::road_groups::RoadGroups,
    /// How long they take for cars.
    pub car_costs: &'a [f64],
    /// See `calm_groups`.
    pub calm: &'a [usize],
    pub cores: &'a Workers,
    /// Knows of all cars on their way.
    pub planner: &'a mut Planner<'b>,
    pub terrain: &'a Terrain,
    pub junctions: &'a Junctions,
    /// Of streets, from 0 to 1.
    pub congestion: f64,
    /// Of transit, from 0 to 1.
    pub reliability: f64,
    pub traffic: &'a mut Traffic,
    pub transit: &'a mut Transit,
    pub parking: &'a mut Parking,
    /// See `Transit::crowds`.
    pub crowds: BTreeMap<LineNumber, f64>,
    /// See `Tolls::prices`.
    pub tolls: &'a [f64],
    pub taxis: Option<TaxiOffer>,
}

/// What people can count on who call a taxi.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct TaxiOffer {
    /// In ticks.
    pub wait: f64,
    pub fare: f64,
    /// How much more each cell costs.
    pub per_cell: f64,
}

/// Where people travel from and to. The lists are in the order of the game's names.
pub(crate) struct Places {
    pub homes: Vec<Home>,
    /// With how many work there.
    pub shops: Vec<(usize, f64)>,
    /// With their guests, by cell.
    pub hotels: Vec<(usize, f64)>,
    /// Events in this round.
    pub events: Vec<Gathering>,
}

/// A building where people live who leave now.
#[derive(Clone, Debug, Default)]
pub(crate) struct Home {
    pub cell: usize,
    pub people: f64,
    /// Where they work, or learn if they go to school, with how many go there. By cell.
    pub work: Vec<(usize, f64)>,
    pub schools: Vec<(usize, f64)>,
}

/// Many people who go to one place.
pub(crate) struct Gathering {
    pub cell: usize,
    /// How many set off from where.
    pub people: Vec<(usize, f64)>,
}

/// Those who set off in the same tick.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Leaving {
    /// Guests of hotels, and all who go to an event.
    Guests,
    /// Residents of the homes in this group.
    Homes(usize),
}

impl Leaving {
    /// Each home is always in the same group, whatever is built elsewhere.
    pub fn has(self, home: usize) -> bool {
        self == Self::Homes(home % GROUPS)
    }
}

/// Why someone travels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Occasion {
    /// Residents who go to work or shopping. Reports are about them only.
    Everyday,
    /// Guests of hotels.
    Visit,
    /// The one at this position.
    Event(usize),
}

#[derive(Clone, Copy, Debug)]
struct PersonTrip {
    number: TripNumber,
    /// The cells of the buildings.
    origin: usize,
    destination: usize,
    weight: f64,
    purpose: Purpose,
    departed: u64,
    occasion: Occasion,
}

impl PersonTrip {
    fn name(&self) -> String {
        format!("trip:{}", self.number.get())
    }

    /// With travelers who all drive.
    fn by_car(&self, weight: f64, map_width: usize) -> Trip {
        let building = |cell| Address::new(cell, map_width).building_id();
        Trip {
            id: self.name(),
            purpose: self.purpose,
            weight,
            origin: building(self.origin),
            destination: building(self.destination),
        }
    }
}

/// How to travel. Among equal costs, people prefer the first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Way {
    Walk,
    Cycle,
    /// By the journey at this position.
    Transit(usize),
    Car,
    Taxi,
    Unmet,
}

impl Way {
    fn mode(self) -> TravelMode {
        match self {
            Self::Walk => TravelMode::Walk,
            Self::Cycle => TravelMode::Cycle,
            Self::Transit(_) => TravelMode::Transit,
            // To others on the street, it is a car.
            Self::Car | Self::Taxi => TravelMode::Car,
            Self::Unmet => TravelMode::Unmet,
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct Choice {
    way: Way,
    cost: f64,
    wait: f64,
}

/// A way on foot or by bicycle.
struct Stroll {
    /// How far it is at least. What people are ready to go depends on this.
    cells: f64,
    /// The cells of the best way, which may be a little longer.
    way: Vec<usize>,
    /// How long it takes without waits. These decide where people go, but not whether.
    ticks: f64,
}

/// All ways for a trip.
struct Ways {
    walk: Option<Stroll>,
    cycle: Option<Stroll>,
    /// For taxis too.
    car: Option<Route>,
    /// Whether there is a place to park at the end.
    can_park: bool,
    /// The best journey, and if some people cannot use that, the best for them.
    transit: Vec<Journey>,
    /// The position of the journey for those who cannot walk far.
    gentle: Option<usize>,
    /// The road cell where they lead.
    end: usize,
}

impl Ways {
    /// Decides who goes which way, takes their places and lets them go. Nobody
    /// drives without a parking place, which a taxi does not need. Returns each choice with how
    /// many made it, and how many took a taxi.
    fn settle(
        &self,
        trip: &PersonTrip,
        choices: &[Vec<Choice>],
        weights: &[f64],
        scene: &mut Scene,
    ) -> (Vec<(Choice, f64)>, f64) {
        // The game also plans journeys without a ride, but nobody can take them.
        let can_ride = |at: usize| !self.transit[at].rides.is_empty();
        let choose = |driving: f64| -> Vec<_> {
            let of = |choices: &[Choice], can_drive: bool, people: f64| {
                let possible = choices.iter().copied().filter(|choice| match choice.way {
                    Way::Car => can_drive,
                    Way::Transit(at) => can_ride(at),
                    Way::Walk | Way::Cycle | Way::Taxi | Way::Unmet => true,
                });
                split(possible.collect(), people)
            };
            let all = choices.iter().zip(weights);
            all.flat_map(|(choices, &weight)| {
                let mut picks = of(choices, true, weight * driving);
                if driving < 1.0 {
                    picks.extend(of(choices, false, weight * (1.0 - driving)));
                }
                picks
            })
            .collect()
        };
        let travelers = |picks: &[(Choice, f64)], way: Way| {
            let picks = picks.iter().filter(|(pick, _)| pick.way == way);
            picks.fold(0.0, |sum, (_, weight)| sum + weight)
        };
        let width = scene.streets.grid.width;
        let mut picks = choose(1.0);
        let mut drivers = travelers(&picks, Way::Car);
        let room = scene.parking.room(trip.destination, width);
        if let Some(room) = room.filter(|&room| drivers > room as f64) {
            // As many drive as can park, and the others go some other way.
            picks = choose(room as f64 / drivers);
            drivers = travelers(&picks, Way::Car);
        }
        let drivers = whole(drivers, trip.number.get(), "drivers");
        let passengers = travelers(&picks, Way::Taxi);
        let passengers = whole(passengers, trip.number.get(), "passengers");
        let cars = (drivers as u64).min(room.unwrap_or(u64::MAX));
        if cars > 0 {
            let name = trip.name();
            scene.parking.reserve(trip.destination, width, &name, cars);
        }
        let journeys = 0..self.transit.len();
        let mut riders: Vec<_> = journeys
            .map(|at| (at, travelers(&picks, Way::Transit(at))))
            .filter(|&(_, weight)| weight > 0.0)
            .collect();
        // The journey of the first segment comes first.
        let first = |at: usize| {
            let mut picks = picks.iter();
            picks.position(|&(pick, weight)| pick.way == Way::Transit(at) && weight > 0.0)
        };
        riders.sort_by_key(|&(at, _)| first(at));
        for (kind, (at, weight)) in ["", "-alt"].into_iter().zip(riders) {
            let person = format!("person-{}", trip.name());
            let mut rides = self.transit[at].rides.iter().copied();
            scene.transit.queue(Cohort {
                name: format!("transit-passenger{kind}:{person}"),
                trip: person,
                weight,
                leg: rides.next().expect("only journeys with a ride are chosen"),
                transfers: rides.collect(),
                destination: self.end,
                waiting_since: trip.departed,
                paid: None,
                transfer_since: None,
            });
        }
        if let Some(route) = self.car.as_ref().filter(|_| drivers + passengers > 0.0) {
            let drivers = drivers + passengers;
            let start = Start::Junction(route.junctions[0]);
            let mover = Mover::car(drivers);
            let plan = scene.planner.follow(start, &route.carriageways, mover);
            scene.planner.add(&plan, drivers);
            let trip_by_car = trip.by_car(drivers, width);
            // The game stops here when it runs out of names. This city goes on
            // without the car.
            let _ = scene.traffic.prepare(
                scene.streets.network,
                trip_by_car,
                &route.carriageways,
                trip.departed,
            );
        }
        (picks, passengers)
    }
}

fn is_met(decision: &SavedDecision) -> bool {
    decision.mode != TravelMode::Unmet && decision.chosen_cost.is_finite()
}

/// How good a journey is, from 0, if there is no way, to 1.
fn quality(decision: &SavedDecision) -> f64 {
    if !is_met(decision) {
        return 0.0;
    }
    let longest = Purpose::from(decision.purpose).longest_ticks();
    clamp01(1.0 - decision.chosen_cost / longest)
}

/// Along streets in a grid without gaps.
fn cells_between(grid: Grid, a: usize, b: usize) -> usize {
    (a % grid.width).abs_diff(b % grid.width) + (a / grid.width).abs_diff(b / grid.width)
}

/// How many people really get into a car if so many would on average. No car has a part of
/// somebody in it. The number of the trip decides, so that it is the same every time.
fn whole(people: f64, trip: u64, who: &str) -> f64 {
    let is_one_more = hash_unit(0, trip, who) < people.fract();
    people.floor() + f64::from(u8::from(is_one_more))
}

/// Splits people who mind the same things between their choices, the best of which is first.
/// Nearly all take the best if the others are much worse, and as many take each if they are
/// as good.
fn split(choices: Vec<Choice>, people: f64) -> Vec<(Choice, f64)> {
    let Some(best) = choices.first().map(|it| it.cost) else {
        let nowhere = Choice {
            way: Way::Unmet,
            cost: f64::INFINITY,
            wait: 0.0,
        };
        return vec![(nowhere, people)];
    };
    let liking = |it: &Choice| math::exp((best - it.cost) / HARDLY_MATTERS);
    let all = choices.iter().fold(0.0, |sum, it| sum + liking(it));
    let mut picks: Vec<_> = choices
        .into_iter()
        .map(|it| (it, liking(&it) / all))
        .filter(|it| it.1 >= FEWEST)
        .collect();
    let left = picks.iter().fold(0.0, |sum, it| sum + it.1);
    for pick in &mut picks {
        pick.1 *= people / left;
    }
    picks
}

/// How many trips stand for so many people.
fn trips_for(people: f64) -> f64 {
    (people / PEOPLE_PER_TRIP).ceil().clamp(1.0, MOST_TRIPS)
}

/// Puts people who go to these places into a few trips. If there are too many places, some
/// stand for the others; `luck` from 0 to 1 decides who. All places are as likely as people go
/// there.
fn bundles(places: &[(usize, f64)], luck: f64) -> Vec<(usize, f64)> {
    let all = places.iter().fold(0.0, |sum, it| sum + it.1);
    let count = trips_for(all);
    if places.len() as f64 <= count {
        return places.iter().copied().filter(|it| it.1 > 0.0).collect();
    }
    let each = all / count;
    let mut trips: Vec<(usize, f64)> = Vec::new();
    let mut next = luck * each;
    let mut passed = 0.0;
    for &(place, people) in places {
        passed += people;
        while next < passed {
            next += each;
            match trips.last_mut() {
                Some(last) if last.0 == place => last.1 += each,
                _ => trips.push((place, each)),
            }
        }
    }
    trips
}

impl Travel {
    pub(crate) fn load(
        saved: SavedTravel,
        reached: Reached,
        network: &Network,
        tick: u64,
    ) -> Result<Self, Invalid> {
        let SavedTripGeneration {
            rng_state,
            next_trip_id,
        } = saved.trip_generation;
        let choices = saved.choices;
        let is_amount = |value: f64| value.is_finite() && value >= 0.0;
        let is_valid = (1..=MAX_SAFE_INTEGER as u64).contains(&next_trip_id)
            && is_amount(choices.crowding_penalty_ticks)
            && is_amount(choices.fiscal_operating_cursor)
            && is_amount(choices.fiscal_fare_cursor);
        let mut seen = HashSet::new();
        let crossings = saved.crossings.unwrap_or_default().into_iter();
        let crossings = crossings.map(|SavedCrossing { node, start, end }| {
            let cell = network.node_cell(&node)?;
            let is_valid = has_crossing(network, cell)
                && end <= MAX_SAFE_INTEGER as u64
                && end > tick
                && [WALK_TICKS, CYCLE_TICKS].contains(&end.checked_sub(start)?)
                && seen.insert((cell, start, end));
            is_valid.then_some(Crossing { cell, start, end })
        });
        let crossings: Option<Vec<_>> = crossings.collect();
        let travel = Self {
            random: SeededRandom::new(rng_state),
            next_trip: next_trip_id,
            decisions: choices.decisions.into(),
            crowding: choices.crowding_penalty_ticks,
            paid: choices.fiscal_operating_cursor,
            earned: choices.fiscal_fare_cursor,
            crossings: crossings.ok_or(Invalid("travel"))?.into(),
            reached,
            journeys: VecDeque::new(),
            taxi_rides: 0.0,
        };
        is_valid.then_some(travel).ok_or(Invalid("travel"))
    }

    pub(crate) fn saved(&self, network: &Network) -> SavedTravel {
        let crossings = self.crossings.list.iter().map(|crossing| SavedCrossing {
            node: network.node_name(crossing.cell),
            start: crossing.start,
            end: crossing.end,
        });
        SavedTravel {
            trip_generation: SavedTripGeneration {
                rng_state: self.random.state(),
                next_trip_id: self.next_trip,
            },
            choices: SavedChoices {
                decisions: self.decisions.iter().copied().collect(),
                crowding_penalty_ticks: self.crowding,
                fiscal_operating_cursor: self.paid,
                fiscal_fare_cursor: self.earned,
            },
            crossings: Some(crossings.collect()),
        }
    }

    /// How well journeys from and to each part of the city went.
    pub fn reached(&self) -> &Reached {
        &self.reached
    }

    #[cfg(test)]
    pub(crate) fn reached_mut(&mut self) -> &mut Reached {
        &mut self.reached
    }

    #[cfg(test)]
    pub(crate) fn forget_decisions(&mut self) {
        self.decisions.clear();
    }

    /// How many people took a taxi since this was last asked.
    pub(crate) fn taken_taxis(&mut self) -> f64 {
        std::mem::take(&mut self.taxi_rides)
    }

    pub fn journeys(&self) -> &VecDeque<StreetJourney> {
        &self.journeys
    }

    /// The cells where people cross now.
    pub fn crossings(&self, tick: u64) -> impl Iterator<Item = usize> {
        let crossings = self.crossings.list.iter();
        crossings
            .filter(move |crossing| crossing.start <= tick && tick < crossing.end)
            .map(|crossing| crossing.cell)
    }

    /// Forgets crossings where fewer streets meet now.
    pub(crate) fn follow_roads(&mut self, network: &Network) {
        self.crossings
            .retain(|crossing| has_crossing(network, crossing.cell));
    }

    /// What transit cost and earned since this was last asked. Fares that were paid
    /// back are taken off the next ones.
    pub(crate) fn settle_transit(&mut self, transit: &Transit) -> [f64; 2] {
        let now = transit.performance(|_| true);
        let cost = f64::max(0.0, now.cost - self.paid);
        self.paid = now.cost;
        let fares = f64::max(0.0, now.fares - self.earned);
        if fares > 0.0 {
            self.earned = now.fares;
        }
        [cost, fares]
    }

    /// Forgets lines that are gone. `before` is what all lines did until then, and has been
    /// settled.
    pub(crate) fn forget_transit(&mut self, before: &Performance, transit: &Transit) {
        let owed = f64::max(0.0, self.earned - before.fares);
        let now = transit.performance(|_| true);
        self.paid = now.cost;
        self.earned = now.fares + owed;
    }

    pub(crate) fn fares_credited(&self) -> f64 {
        self.earned
    }

    /// Only counts some of the transit lines.
    pub(crate) fn report(
        &self,
        transit: &Transit,
        is_counted: impl Fn(LineNumber) -> bool,
    ) -> TravelReport {
        let total = |value: &dyn Fn(&SavedDecision) -> f64| {
            let decisions = self.decisions.iter();
            decisions.fold(0.0, |sum, decision| sum + value(decision))
        };
        // Leaving a sum as it is and adding zero are the same.
        let weight = |decision: &SavedDecision, is_counted: bool| {
            if is_counted {
                decision.traveler_weight
            } else {
                0.0
            }
        };
        let everyone = total(&|it| it.traveler_weight);
        let by = |mode| total(&|it| weight(it, it.mode == mode));
        let share = |travelers: f64| {
            if everyone <= 0.0 {
                0.0
            } else {
                travelers / everyone
            }
        };
        let reached = total(&|it| quality(it) * it.traveler_weight);
        let riders = by(TravelMode::Transit);
        let waits =
            total(&|it| it.expected_wait_ticks * weight(it, it.mode == TravelMode::Transit));
        let wait = if riders <= 0.0 { 0.0 } else { waits / riders };
        let performance = transit.performance(is_counted);
        TravelReport {
            car_mode_share: share(by(TravelMode::Car)),
            transit_mode_share: share(riders),
            active_mode_share: share(by(TravelMode::Walk) + by(TravelMode::Cycle)),
            unmet_share: share(by(TravelMode::Unmet)),
            person_accessibility: if everyone <= 0.0 {
                1.0
            } else if total(&|it| weight(it, is_met(it))) <= 0.0 {
                0.0
            } else {
                reached / everyone
            },
            ridership: performance.arrivals,
            mean_wait_ticks: wait + transit.pressure(),
            reliability: performance.reliability,
            crowding: performance.crowding,
            transit_operating_cost: performance.cost,
            transit_fare_revenue: performance.fares,
        }
    }

    /// Who leaves in a tick, if someone does.
    pub(crate) fn leaving(tick: u64) -> Option<Leaving> {
        let at = tick % TICKS_PER_ROUND;
        if at == 0 {
            return Some(Leaving::Guests);
        }
        let is_due = at % TICKS_PER_GROUP == GROUPS_LEAVE_AT;
        is_due.then_some(Leaving::Homes((at / TICKS_PER_GROUP) as usize))
    }

    /// Forgets those who have crossed.
    pub(crate) fn advance(&mut self, tick: u64) {
        self.crossings.retain(|crossing| crossing.end > tick);
    }

    /// Sends out everyone who travels in a round. Returns for each event how many of those
    /// who go there find a way.
    pub(crate) fn run(
        &mut self,
        (tick, leaving): (u64, Leaving),
        places: &Places,
        demand: &Demand,
        mut scene: Scene,
    ) -> Vec<f64> {
        if leaving == Leaving::Guests {
            self.reached.fade();
        }
        let mut arrived = vec![0.0; places.events.len()];
        let knows_flows = scene.planner.knows_flows();
        let grid = scene.streets.grid;
        let trips = self.trips((tick, leaving), places, demand, (grid, knows_flows));
        if trips.is_empty() {
            return arrived;
        }
        // Without stops there is no journey, and a map of all junctions takes long.
        let map = (!scene.transit.stops().is_empty()).then(|| {
            let (transit, streets, terrain) = (&*scene.transit, &scene.streets, scene.terrain);
            let map = TransitMap::of(scene.cores, transit, streets, terrain);
            map.with_walks(scene.cores, transit, streets, terrain)
        });
        // Those who set off are in the way of others, so they choose one after another. What does
        // not depend on traffic can be found out for all at once. With flows, nobody knows what
        // the others of this tick choose, so that is so for their ways too.
        let around = Around::of(&scene);
        let prospects = scene.cores.map(trips.len(), Board::default, |board, at| {
            let mut prospect = Prospect::of(&trips[at], demand, map.as_ref(), &around, board);
            if knows_flows {
                prospect.ways = prospect.find_ways(&trips[at], &scene);
            }
            prospect
        });
        for (trip, prospect) in trips.into_iter().zip(prospects) {
            let count = self.travel(trip, prospect, &mut scene);
            if let Occasion::Event(event) = trip.occasion {
                arrived[event] += count;
            }
        }
        scene.traffic.set_off();
        arrived
    }

    /// The trips of everyone who leaves now, in the order of their names. Residents go where
    /// they work or learn, and to shops that are near or large.
    fn trips(
        &mut self,
        (tick, leaving): (u64, Leaving),
        places: &Places,
        demand: &Demand,
        (grid, knows_flows): (Grid, bool),
    ) -> Vec<PersonTrip> {
        let mut trips = Vec::new();
        let mut add = |this: &mut Self, origin, to: &To, purpose, occasion| {
            let luck = this.random.next_f64();
            let to = match *to {
                To::These(places) => bundles(places, luck),
                To::Shops(pull, people) => pull.trips(origin, people, luck),
            };
            for (destination, weight) in to {
                // The game stops here when it runs out of numbers.
                if this.next_trip >= MAX_SAFE_INTEGER as u64 {
                    return;
                }
                trips.push(PersonTrip {
                    number: TripNumber::new(this.next_trip),
                    origin,
                    destination,
                    weight,
                    purpose,
                    departed: tick,
                    occasion,
                });
                this.next_trip += 1;
            }
        };
        // By how many cells away they are.
        let farthest = grid.width + grid.height;
        let nearness = (0..farthest).map(|cells| math::pow(0.5, cells as f64 / FARTHER_SHOP));
        let nearness: Vec<_> = nearness.collect();
        let shops = |from: usize, people: f64| {
            let liking = places
                .shops
                .iter()
                .map(|&(shop, size)| (shop, size * nearness[cells_between(grid, from, shop)]));
            let mut liking: Vec<_> = liking.collect();
            let all = liking.iter().fold(0.0, |sum, it| sum + it.1);
            for it in &mut liking {
                it.1 *= if all > 0.0 { people / all } else { 0.0 };
            }
            liking
        };
        let pull = knows_flows.then(|| Pull::of(grid, &places.shops));
        let add_shoppers = |add: &mut dyn FnMut(&mut Self, usize, &To, Purpose, Occasion),
                            this: &mut Self,
                            from,
                            people,
                            occasion| {
            let liked;
            let to = if let Some(pull) = &pull {
                To::Shops(pull, people)
            } else {
                liked = shops(from, people);
                To::These(&liked)
            };
            add(this, from, &to, Purpose::Shopping, occasion);
        };
        for home in &places.homes {
            let everyday = Occasion::Everyday;
            for places in [&home.work, &home.schools] {
                if !places.is_empty() {
                    let to = To::These(places);
                    add(self, home.cell, &to, Purpose::Commute, everyday);
                }
            }
            let shoppers = home.people * SHOPPERS * demand.shopping(home.cell);
            if !places.shops.is_empty() && shoppers > 0.0 {
                add_shoppers(&mut add, self, home.cell, shoppers, everyday);
            }
        }
        if leaving == Leaving::Guests && !places.shops.is_empty() {
            for &(hotel, guests) in &places.hotels {
                if guests > 0.0 {
                    add_shoppers(&mut add, self, hotel, guests, Occasion::Visit);
                }
            }
        }
        for (at, event) in places.events.iter().enumerate() {
            for &(origin, weight) in &event.people {
                if weight <= 0.0 || self.next_trip >= MAX_SAFE_INTEGER as u64 {
                    continue;
                }
                trips.push(PersonTrip {
                    number: TripNumber::new(self.next_trip),
                    origin,
                    destination: event.cell,
                    weight,
                    purpose: Purpose::Shopping,
                    departed: tick,
                    occasion: Occasion::Event(at),
                });
                self.next_trip += 1;
            }
        }
        trips.sort_by_key(|trip| trip.number);
        trips
    }

    /// Returns how many of them find a way.
    fn travel(&mut self, trip: PersonTrip, mut prospect: Prospect, scene: &mut Scene) -> f64 {
        let mut decide = |mode, cost| {
            self.note(
                &trip,
                SavedDecision {
                    mode,
                    traveler_weight: trip.weight,
                    purpose: trip.purpose.into(),
                    chosen_cost: cost,
                    expected_wait_ticks: 0.0,
                },
            );
        };
        let Some([start, end]) = prospect.ends else {
            decide(TravelMode::Unmet, f64::INFINITY);
            return 0.0;
        };
        if start == end {
            decide(TravelMode::Walk, 0.0);
            return trip.weight;
        }

        let ways = prospect.ways.take();
        let Some(ways) = ways.or_else(|| prospect.find_ways(&trip, scene)) else {
            return 0.0;
        };
        let Prospect {
            segments, weights, ..
        } = prospect;
        let choices = self.choices(&trip, &segments, &ways, scene);
        let (picks, passengers) = ways.settle(&trip, &choices, &weights, scene);
        self.taxi_rides += passengers;

        let network = scene.streets.network;
        let mut arrived = 0.0;
        for mode in [
            TravelMode::Car,
            TravelMode::Transit,
            TravelMode::Walk,
            TravelMode::Cycle,
            TravelMode::Unmet,
        ] {
            let picks = || picks.iter().filter(|(pick, _)| pick.way.mode() == mode);
            let weight = picks().fold(0.0, |sum, (_, weight)| sum + weight);
            if weight <= 0.0 {
                continue;
            }
            if mode != TravelMode::Unmet {
                arrived += weight;
            }
            let route = match mode {
                TravelMode::Walk => ways.walk.as_ref(),
                TravelMode::Cycle => ways.cycle.as_ref(),
                TravelMode::Car | TravelMode::Transit | TravelMode::Unmet => None,
            };
            if let Some(route) = route {
                let journey = StreetJourney {
                    trip: trip.number.get(),
                    origin: trip.origin,
                    destination: trip.destination,
                    purpose: trip.purpose,
                    departed: trip.departed,
                    is_cycling: mode == TravelMode::Cycle,
                    weight,
                    cells: route.way.clone(),
                };
                self.plan_crossings(&journey, network, scene.junctions);
                self.journeys.push_back(journey);
                if self.journeys.len() > MEMORY {
                    self.journeys.pop_front();
                }
            }
            let average = |value: fn(&Choice) -> f64| {
                picks().fold(0.0, |sum, (pick, weight)| sum + value(pick) * weight) / weight
            };
            self.note(
                &trip,
                SavedDecision {
                    mode,
                    traveler_weight: weight,
                    purpose: trip.purpose.into(),
                    chosen_cost: if mode == TravelMode::Unmet {
                        f64::INFINITY
                    } else {
                        average(|pick| pick.cost)
                    },
                    expected_wait_ticks: average(|pick| pick.wait),
                },
            );
        }
        arrived
    }

    fn note(&mut self, trip: &PersonTrip, decision: SavedDecision) {
        if trip.occasion != Occasion::Everyday {
            return;
        }
        let cells = [trip.origin, trip.destination];
        (self.reached).note(cells, decision.traveler_weight, quality(&decision));
        self.decisions.push_back(decision);
        while self.decisions.len() > MEMORY {
            self.decisions.pop_front();
        }
    }

    /// For each segment, what it could do, best first.
    fn choices(
        &self,
        trip: &PersonTrip,
        segments: &[Segment],
        ways: &Ways,
        scene: &Scene,
    ) -> Vec<Vec<Choice>> {
        let width = scene.streets.grid.width;
        let supply = scene.parking.supply(trip.destination, width);
        let walk = |segment: &Segment| {
            let Stroll { cells, ticks, .. } = *ways.walk.as_ref()?;
            let longest = if segment.is_reduced {
                LONGEST_SHORT_WALK
            } else {
                LONGEST_WALK
            };
            (cells <= longest).then_some((Way::Walk, ticks, 0.0))
        };
        let cycle = |segment: &Segment| {
            let Stroll { cells, ticks, .. } = *ways.cycle.as_ref()?;
            let can_cycle = !segment.is_reduced && cells <= LONGEST_RIDE as f64;
            can_cycle.then_some((Way::Cycle, ticks + CYCLE_EFFORT, 0.0))
        };
        let transit = |segment: &Segment| {
            let at = if segment.is_reduced { ways.gentle? } else { 0 };
            let journey = ways.transit.get(at)?;
            let mind = |factor| if segment.is_reduced { factor } else { 1.0 };
            let changes = journey.rides.len().saturating_sub(1) as f64;
            let cost = journey.riding
                + journey.waiting * mind(REDUCED_WAITING)
                + journey.walking * mind(REDUCED_WALKING)
                + changes * (CHANGE_TICKS * mind(REDUCED_CHANGING))
                + (1.0 - scene.reliability) * MOST_DELAY
                + journey.fare * segment.money_weight;
            let crowds = journey
                .rides
                .iter()
                .filter_map(|it| scene.crowds.get(&it.line));
            let crowding = crowds.fold(self.crowding, |sum, it| sum + it);
            let cost = cost + crowding * mind(REDUCED_CROWDING);
            Some((Way::Transit(at), cost, journey.waiting))
        };
        let car = |segment: &Segment| {
            let can_drive = segment.has_car && ways.can_park;
            let route = ways.car.as_ref().filter(|_| can_drive)?;
            let [search, price] = supply.map_or([0.0; 2], |it| [it.search_ticks, it.price]);
            let fuel = route.carriageways.len() as f64 * FUEL_PER_CELL;
            let tolls = route.carriageways.iter();
            let tolls = tolls.filter_map(|&way| scene.tolls.get(way));
            let tolls: f64 = tolls.sum();
            let cost = route.cost
                + scene.congestion * MOST_DELAY
                + search
                + (price + fuel + tolls) * segment.money_weight;
            Some((Way::Car, cost, 0.0))
        };
        let taxi = |segment: &Segment| {
            let (route, offer) = ways.car.as_ref().zip(scene.taxis)?;
            let ways = route.carriageways.iter();
            let tolls: f64 = ways.clone().filter_map(|&way| scene.tolls.get(way)).sum();
            let fare = offer.fare + offer.per_cell * ways.len() as f64 + tolls;
            let cost = route.cost
                + scene.congestion * MOST_DELAY
                + offer.wait
                + fare * segment.money_weight;
            Some((Way::Taxi, cost, offer.wait))
        };
        let most = trip.purpose.most_ticks();
        let choices = segments.iter().map(|segment| {
            let all = [
                walk(segment),
                cycle(segment),
                transit(segment),
                car(segment),
                taxi(segment),
            ];
            let mut choices: Vec<_> = all
                .into_iter()
                .flatten()
                .map(|(way, cost, wait)| Choice { way, cost, wait })
                .collect();
            // Nobody leaves for what is too far away.
            choices.retain(|it| it.cost < most);
            choices.sort_by(|a, b| a.cost.total_cmp(&b.cost).then(a.way.cmp(&b.way)));
            choices
        });
        choices.collect()
    }

    /// Notes when people on their way cross at junctions, so that cars wait.
    fn plan_crossings(
        &mut self,
        journey: &StreetJourney,
        network: &Network,
        junctions: &Junctions,
    ) {
        let step = if journey.is_cycling {
            CYCLE_TICKS
        } else {
            WALK_TICKS
        };
        let mut at = journey.departed as f64 + step as f64 / 2.0;
        for cells in journey.cells.windows(3) {
            let [before, cell, _] = cells[..] else {
                continue;
            };
            if has_crossing(network, cell) {
                let junction = network.junction_at(cell).expect("it is on a street");
                let is_horizontal = before.abs_diff(cell) == 1;
                at += kerb_wait(network, junctions, junction, is_horizontal, at);
                let start = at.ceil() as u64;
                let crossing = Crossing {
                    cell,
                    start,
                    end: start + step,
                };
                self.crossings.add(crossing);
            }
            at += step as f64;
        }
    }
}

fn has_crossing(network: &Network, cell: usize) -> bool {
    let junction = network.junction_at(cell);
    junction.is_some_and(|junction| network.leaving(junction).len() >= STREETS_WITH_CROSSING)
}

/// Whether people cycle here at all if the way is open.
fn is_calm(network: &Network, way: usize) -> bool {
    let ends = network.carriageways()[way];
    let is_calm = |junction: usize| network.junctions()[junction].kind != RoadKind::Arterial;
    is_calm(ends.from) && is_calm(ends.to)
}

/// A number for each junction. If those of two junctions differ, nobody can cycle from one to
/// the other. `car_costs` tells which carriageways are open.
pub(crate) fn calm_groups(network: &Network, car_costs: &[f64]) -> Vec<usize> {
    fn first_of(groups: &mut [usize], mut junction: usize) -> usize {
        while groups[junction] != junction {
            groups[junction] = groups[groups[junction]];
            junction = groups[junction];
        }
        junction
    }
    let mut groups: Vec<_> = (0..network.junctions().len()).collect();
    for (way, ends) in network.carriageways().iter().enumerate() {
        if car_costs[way].is_finite() && is_calm(network, way) {
            let [from, to] = [ends.from, ends.to].map(|end| first_of(&mut groups, end));
            groups[from.max(to)] = from.min(to);
        }
    }
    for junction in 0..groups.len() {
        groups[junction] = first_of(&mut groups, junction);
    }
    groups
}

/// What a trip needs to know that others who set off do not change.
struct Prospect {
    /// The junctions where it begins and ends.
    ends: Option<[usize; 2]>,
    segments: Vec<Segment>,
    weights: Vec<f64>,
    known: Known,
    /// If they do not depend on what others choose who set off in the same tick.
    ways: Option<Ways>,
}

/// The ways that do not depend on traffic.
#[derive(Default)]
struct Known {
    /// In cells.
    shortest_walk: Option<f64>,
    shortest_ride: Option<f64>,
    /// As in `Ways`.
    transit: Vec<Journey>,
    gentle: Option<usize>,
}

/// The parts of a scene that do not change while people set off.
struct Around<'a> {
    streets: Streets<'a>,
    groups: &'a crate::road_groups::RoadGroups,
    car_costs: &'a [f64],
    calm: &'a [usize],
    transit: &'a Transit,
}

impl<'a> Around<'a> {
    fn of(scene: &'a Scene) -> Self {
        Self {
            streets: scene.streets,
            groups: scene.groups,
            car_costs: scene.car_costs,
            calm: scene.calm,
            transit: scene.transit,
        }
    }
}

impl Prospect {
    fn of(
        trip: &PersonTrip,
        demand: &Demand,
        map: Option<&TransitMap>,
        around: &Around,
        board: &mut Board,
    ) -> Self {
        let doors = [trip.origin, trip.destination].map(|cell| around.streets.doors(cell));
        let network = around.streets.network;
        let ends = network.connect(around.groups, &doors[0], &doors[1]);
        let segments = demand.segments(trip.origin);
        let known = ends.filter(|[start, end]| start != end);
        let known = known.map(|ends| Known::of(ends, &segments, map, around, board));
        Self {
            ends,
            weights: weights(trip.weight, &segments),
            segments,
            known: known.unwrap_or_default(),
            ways: None,
        }
    }

    /// All ways for the trip, once. `None` if it leads nowhere.
    fn find_ways(&mut self, trip: &PersonTrip, scene: &Scene) -> Option<Ways> {
        let ends = self.ends.filter(|[start, end]| start != end)?;
        let known = std::mem::take(&mut self.known);
        let travelers = (&self.segments[..], &self.weights[..]);
        Some(find_ways(trip, ends, travelers, known, scene))
    }
}

impl Known {
    fn of(
        [start, end]: [usize; 2],
        segments: &[Segment],
        map: Option<&TransitMap>,
        around: &Around,
        board: &mut Board,
    ) -> Self {
        let network = around.streets.network;
        let costs = around.streets.costs;
        let mut plan = |avoids_slopes| {
            map.and_then(|it| it.plan(board, around.transit, [start, end], avoids_slopes))
        };
        let best = plan(false);
        let needs_gentle = best.as_ref().is_some_and(|best| best.blocks_step_free)
            && segments.iter().any(|segment| segment.is_reduced);
        let gentle = if needs_gentle { plan(true) } else { None };
        let gentle_at = if needs_gentle {
            gentle.is_some().then_some(1)
        } else {
            Some(0)
        };

        let [from, to] = [start, end].map(|junction| network.position(junction));
        let is_near = from.0.abs_diff(to.0) + from.1.abs_diff(to.1) <= LONGEST_RIDE;
        let can_walk = |way: usize| costs[way].is_finite();
        let can_cycle_on = |way: usize| around.car_costs[way].is_finite() && is_calm(network, way);
        // To search for a way that does not exist takes longest.
        let can_cycle = is_near
            && around.calm[start] == around.calm[end]
            && segments.iter().any(|segment| !segment.is_reduced);
        let shortest_walk = is_near
            .then(|| network.cells_within(board, LONGEST_WALK, start, end, can_walk))
            .flatten();
        let shortest_ride = can_cycle
            .then(|| {
                let limit = LONGEST_RIDE as f64;
                network.cells_with_turns_within(board, limit, [start, end], BICYCLE, can_cycle_on)
            })
            .flatten();
        Self {
            shortest_walk,
            shortest_ride,
            transit: best.into_iter().chain(gentle).collect(),
            gentle: gentle_at,
        }
    }
}

fn find_ways(
    trip: &PersonTrip,
    [start, end]: [usize; 2],
    (segments, weights): (&[Segment], &[f64]),
    known: Known,
    scene: &Scene,
) -> Ways {
    let network = scene.streets.network;
    let costs = scene.streets.costs;
    let supply = scene
        .parking
        .supply(trip.destination, scene.streets.grid.width);
    let can_park = supply.is_none_or(|supply| supply.available > 0);
    let car = if can_park || scene.taxis.is_some() {
        let drivers = segments.iter().zip(weights);
        let drivers = drivers.filter(|(segment, _)| segment.has_car);
        let mover = Mover::car(drivers.fold(0.0, |sum, (_, weight)| sum + weight));
        let from = Start::Junction(start);
        let ways = scene.planner.best_way(from, end, mover);
        ways.map(|carriageways| {
            let ends = carriageways.iter();
            let ends = ends.map(|&way| network.carriageways()[way].to);
            Route {
                junctions: std::iter::once(start).chain(ends).collect(),
                // With the queues at junctions, as far as anybody can foresee them.
                cost: scene.planner.follow(from, &carriageways, mover).ticks,
                carriageways,
            }
        })
    } else {
        None
    };
    let can_walk = |way: usize| costs[way].is_finite();
    let can_cycle_on = |way: usize| scene.car_costs[way].is_finite() && is_calm(network, way);
    let ends = [start, end];
    Ways {
        walk: known
            .shortest_walk
            .and_then(|cells| stroll(scene, trip.departed, ends, cells, false, can_walk)),
        cycle: known
            .shortest_ride
            .and_then(|cells| stroll(scene, trip.departed, ends, cells, true, can_cycle_on)),
        car,
        can_park,
        transit: known.transit,
        gentle: known.gentle,
        end: network.junctions()[end].cell,
    }
}

/// How many ticks longer people would rather walk or cycle than along a cell like this.
/// `bustle` says how full of traffic it is, from 0 to 1.
fn unpleasantness(grade: f64, is_loud: bool, bustle: f64, is_cycling: bool) -> f64 {
    let slope = if is_cycling {
        f64::max(0.0, grade) * CLIMB_BY_BICYCLE
    } else {
        grade.abs() * SLOPE_ON_FOOT
    };
    let loud = if is_loud { BESIDE_ARTERIAL } else { 0.0 };
    f64::min(MOST_SLOPE, slope) + loud + bustle * BESIDE_TRAFFIC
}

/// The best way on foot or by bicycle. It has the least time with all waits at junctions, and
/// people also dislike slopes and traffic. `is_open` tells which carriageways they can take.
fn stroll(
    scene: &Scene,
    departed: u64,
    [start, end]: [usize; 2],
    cells: f64,
    is_cycling: bool,
    is_open: impl Fn(usize) -> bool,
) -> Option<Stroll> {
    let Streets { network, .. } = scene.streets;
    let ticks = if is_cycling { CYCLE_TICKS } else { WALK_TICKS } as f64;
    let dislike = |way: usize, at: f64| {
        let [from, to] = network.ends_of(way);
        let rise = scene.terrain.elevation[to] - scene.terrain.elevation[from];
        let grade = rise / scene.terrain.meters_per_cell;
        let is_loud = network.road_kind(way) == RoadKind::Arterial;
        unpleasantness(grade, is_loud, scene.planner.bustle(way, at), is_cycling)
    };
    // As in `plan_crossings`: people start in the middle of a cell.
    let step = |turn: Option<usize>, way: usize, at: f64| {
        if !is_open(way) {
            return None;
        }
        let Some(turn) = turn else {
            return Some((ticks / 2.0, dislike(way, 0.0)));
        };
        let turn = &network.turns()[turn];
        if is_cycling && turn.permissions() & BICYCLE == 0 {
            return None;
        }
        let junction = network.carriageways()[turn.from].to;
        let is_horizontal = network.is_horizontal(turn.from);
        let now = departed as f64 + at;
        let wait = kerb_wait(network, scene.junctions, junction, is_horizontal, now);
        Some((at + wait + ticks, dislike(way, at)))
    };
    // The first carriageway only takes half as long.
    let (ways, _) = scene.planner.with_notes(|notes| {
        search(
            network,
            (Start::Junction(start), end),
            // They only go half of the first one.
            (ticks, |_| ticks),
            (f64::INFINITY, f64::INFINITY),
            step,
            notes,
        )
    })?;
    let ends = ways.iter().map(|&way| network.ends_of(way)[1]);
    let first = network.junctions()[start].cell;
    Some(Stroll {
        cells,
        ticks: ways.len() as f64 * ticks,
        way: std::iter::once(first).chain(ends).collect(),
    })
}

/// How long people wait before they cross at a junction. It depends on the street that they
/// come along.
fn kerb_wait(
    network: &Network,
    junctions: &Junctions,
    junction: usize,
    is_horizontal: bool,
    at: f64,
) -> f64 {
    let cell = network.junctions()[junction].cell;
    if !has_crossing(network, cell) {
        return 0.0;
    }
    match junctions.control(network, junction) {
        Control::Stop | Control::Roundabout => LOOK_TICKS,
        Control::Signal => junctions.timing(cell).wait_to_cross(is_horizontal, at),
    }
}

/// Divides travelers by their shares. The last segment gets those who are left.
fn weights(travelers: f64, segments: &[Segment]) -> Vec<f64> {
    let total = segments
        .iter()
        .fold(0.0, |sum, segment| sum + segment.share);
    let mut assigned = 0.0;
    let weights = segments.iter().enumerate().map(|(at, segment)| {
        let weight = if at + 1 == segments.len() {
            travelers - assigned
        } else {
            travelers * segment.share / total
        };
        assigned += weight;
        f64::max(0.0, weight)
    });
    weights.collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_home_leaves_once_in_a_round_but_not_all_at_once() {
        let leaving: Vec<_> = (1..=TICKS_PER_ROUND).filter_map(Travel::leaving).collect();
        assert_eq!(leaving.last(), Some(&Leaving::Guests));
        for home in 0..50 {
            let times = leaving.iter().filter(|it| it.has(home)).count();
            assert_eq!(times, 1, "{home}");
        }
        let most = leaving
            .iter()
            .map(|it| (0..50).filter(|&home| it.has(home)).count());
        assert_eq!(most.max(), Some(1));
    }

    #[test]
    fn as_many_people_drive_as_would_on_average() {
        for people in [0.0, 0.1, 0.5, 1.0, 2.3] {
            let trips = 1..=20_000;
            let all: f64 = trips.map(|trip| whole(people, trip, "drivers")).sum();
            assert!((all / 20_000.0 - people).abs() < 0.02, "{people}: {all}");
        }
        assert_eq!(whole(0.4, 7, "drivers"), whole(0.4, 7, "drivers"));
    }

    fn choice(way: Way, cost: f64) -> Choice {
        Choice {
            way,
            cost,
            wait: 0.0,
        }
    }

    #[test]
    fn people_split_between_ways_that_are_about_as_good() {
        let share = |others: f64| {
            let picks = split(
                vec![choice(Way::Walk, 50.0), choice(Way::Car, others)],
                10.0,
            );
            let sum: f64 = picks.iter().map(|it| it.1).sum();
            assert!((sum - 10.0).abs() < 1e-9);
            picks[0].1
        };
        assert_eq!(share(50.0), 5.0);
        assert!(share(55.0) > 5.0 && share(55.0) < share(65.0));
        assert_eq!(share(120.0), 10.0);
        let nowhere = split(Vec::new(), 3.0);
        assert_eq!((nowhere[0].0.way, nowhere[0].1), (Way::Unmet, 3.0));
    }

    #[test]
    fn a_few_stand_for_all_who_go_elsewhere() {
        let all = |trips: &[(usize, f64)]| trips.iter().map(|it| it.1).sum::<f64>();
        // A few people go together.
        assert_eq!(bundles(&[(7, 3.0)], 0.9), [(7, 3.0)]);
        let places: Vec<_> = (0..60).map(|at| (at, f64::from(at as u32 % 3))).collect();
        let mut seen = std::collections::BTreeMap::new();
        for round in 0..1_000 {
            let trips = bundles(&places, (f64::from(round) + 0.5) / 1_000.0);
            assert!(trips.len() <= MOST_TRIPS as usize);
            assert!((all(&trips) - all(&places)).abs() < 1e-9);
            for (place, people) in trips {
                *seen.entry(place).or_insert(0.0) += people / 1_000.0;
            }
        }
        // In the long run, as many go everywhere as should.
        for (place, people) in places {
            let went = seen.get(&place).copied().unwrap_or(0.0);
            assert!((went - people).abs() < 0.1, "{place}: {went} for {people}");
        }
    }

    #[test]
    fn people_avoid_hills_and_busy_streets() {
        let on_foot = |grade, is_loud, bustle| unpleasantness(grade, is_loud, bustle, false);
        assert_eq!(on_foot(0.0, false, 0.0), 0.0);
        assert!(on_foot(0.1, false, 0.0) > on_foot(0.0, true, 0.0));
        assert_eq!(on_foot(-0.1, false, 0.0), on_foot(0.1, false, 0.0));
        assert!(on_foot(0.0, false, 1.0) > on_foot(0.0, false, 0.5));
        // Nobody avoids a hill at any price, and bicycles roll down.
        assert_eq!(on_foot(9.0, false, 0.0), MOST_SLOPE);
        assert_eq!(unpleasantness(-0.1, false, 0.0, true), 0.0);
        assert!(unpleasantness(0.1, false, 0.0, true) > on_foot(0.1, false, 0.0));
    }
}
