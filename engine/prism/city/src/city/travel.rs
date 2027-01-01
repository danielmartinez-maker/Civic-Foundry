//! How people get around in the city.

use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::sync::Arc;

use prism_domain::economy::FirmKind;
use prism_domain::travel::SavedTravel;

use super::{City, Streets, used_lots};
use crate::coverage::{SchoolAccess, Served, schooling};
use crate::economy::names::FirmNumber;
use crate::economy::names::Place;
use crate::homes::Address;
use crate::levels::Level;
use crate::network::Network;
use crate::people::Job;
use crate::planner::Planner;
use crate::school_runs::SchoolRun;
use crate::service_demand::Site;
use crate::services::{Department, ServiceKind};
use crate::travel::{
    Demand, Gathering, Home, Leaving, Places, Scene, StreetJourney, Travel, TravelReport,
    calm_groups,
};
use crate::zones::ZoneKind;

/// How often some of those who drive cars look for a better way, which is when others leave.
const TICKS_PER_LOOK: u64 = 2;
/// The same for trucks and crews, who all look then.
const TICKS_PER_FLEET_LOOK: u64 = 20;
const FLEET_LOOKS_AT: u64 = 5;

/// What `calm_groups` found, and for which streets.
#[derive(Clone, Debug)]
pub(super) struct CalmGroups {
    network: Arc<Network>,
    closed: Vec<usize>,
    groups: Arc<[usize]>,
}

/// Those from one home who are in a car.
#[derive(Default)]
struct Away<'a> {
    people: f64,
    /// By the building where they go.
    to: HashMap<&'a str, f64>,
}

impl City {
    /// Moves the clock to a tick, then runs transit, and lets those travel who leave now.
    /// Some of those who drive look for a better way then.
    pub fn step_travel(&mut self, tick: u64) {
        self.step_transit(tick);
        self.travel.advance(tick);
        if let Some(leaving) = Travel::leaving(tick) {
            self.send_travelers(leaving);
        }
        self.travel_report = self.travel.report(&self.transit, |_| true);
    }

    /// See `calm_groups`. They only change with streets and which of them are closed.
    fn calm_groups(
        known: &mut Option<CalmGroups>,
        network: &Arc<Network>,
        car_costs: &[f64],
    ) -> Arc<[usize]> {
        let closed = car_costs.iter().enumerate().filter(|it| !it.1.is_finite());
        let closed: Vec<_> = closed.map(|it| it.0).collect();
        let is_known = |it: &&CalmGroups| Arc::ptr_eq(&it.network, network) && it.closed == closed;
        if let Some(known) = known.as_ref().filter(is_known) {
            return known.groups.clone();
        }
        let groups: Arc<[usize]> = calm_groups(network, car_costs).into();
        *known = Some(CalmGroups {
            network: network.clone(),
            closed,
            groups: groups.clone(),
        });
        groups
    }

    fn send_travelers(&mut self, leaving: Leaving) {
        let car_costs = self.car_costs();
        let width = self.world.terrain().grid.width;
        let shops = used_lots(&self.buildings);
        let shops = shops.filter(|it| it.1.definition.zone == ZoneKind::Commercial);
        let mut shops: Vec<_> = shops
            .map(|(cell, it)| (cell, f64::from(it.definition.job_capacity)))
            .collect();
        shops.sort_unstable_by_key(|it| Place::of(it.0, width));
        let is_for_guests = leaving == Leaving::Guests;
        let festival = self.festivals.held(self.tick).filter(|_| is_for_guests);
        let festival = festival.map(|it| Gathering {
            cell: it.cell,
            people: self.festival_goers(it.cell, it.price),
        });
        let game = self.match_at(self.tick).filter(|_| is_for_guests);
        let game = game.map(|it| Gathering {
            cell: it.cell(),
            people: self.match_goers(it.price()),
        });
        let class = self.training.college().filter(|_| is_for_guests);
        let class = class.map(|it| Gathering {
            cell: it.cell,
            people: self.students(it.course, it.places, it.tuition),
        });
        let (has_festival, has_match) = (festival.is_some(), game.is_some());
        let has_class = class.is_some();
        let visits = if is_for_guests {
            self.library_visits()
        } else {
            Vec::new()
        };
        let (wanted, visits): (Vec<_>, Vec<_>) = visits.into_iter().unzip();
        let libraries: Vec<_> = visits.iter().map(|it| it.cell).collect();
        let places = Places {
            homes: self.leaving_homes(leaving),
            shops,
            hotels: self
                .hotels
                .list()
                .map(|(cell, it)| (cell, f64::from(it.guests())))
                .collect(),
            events: {
                let events = festival.into_iter().chain(game).chain(class);
                events.chain(visits).collect()
            },
        };
        let terrain = self.world.terrain();
        let effects = self.obstructions.effects(&self.network, self.tick);
        let others = self.other_loads();
        let junctions = &self.junctions;
        let tolls = self.toll_prices();
        let levels = self.levels();
        let planner = Planner::new(
            &self.network,
            junctions,
            &effects,
            others,
            self.tick,
            &levels,
        );
        let deterrents = self.car_deterrents();
        let mut planner = planner.with_tolls(&deterrents);
        // To foresee where all cars go takes long, so that is done once for those who leave and
        // those who look for a better way. Guests take the streets as they are now, and look
        // again soon.
        // With flows, that is quick enough to do it for guests too.
        if is_for_guests && levels.usual() == Level::Flows {
            self.traffic.forecast(&mut planner, &self.network);
        }
        if !is_for_guests {
            let look = self.tick / TICKS_PER_LOOK;
            self.traffic
                .divert(&mut planner, &self.network, look, &self.cores);
            if self.tick % TICKS_PER_FLEET_LOOK == FLEET_LOOKS_AT {
                self.economy
                    .divert_trucks(&planner, &self.network, junctions);
                let responders = &mut self.field_services.responders;
                responders.divert(&planner, &self.network);
            }
        }
        let kept = crate::car_tax::kept(self.car_tax().rate());
        let calm = Self::calm_groups(&mut self.calm, &self.network, &car_costs);
        let scene = Scene {
            groups: &self.road_groups,
            streets: Streets {
                network: &self.network,
                grid: terrain.grid,
                costs: &self.street_costs,
            },
            car_costs: &car_costs,
            calm: &calm,
            cores: &self.cores,
            planner: &mut planner,
            terrain,
            junctions: &self.junctions,
            congestion: self.traffic_report.congestion_index,
            reliability: self.travel_report.reliability,
            traffic: &mut self.traffic,
            crowds: self.transit.crowds(),
            transit: &mut self.transit,
            parking: &mut self.parking,
            tolls: &tolls,
            taxis: self.features.taxis.offer(),
        };
        let guests = places.hotels.iter().map(|it| it.0);
        let people = places.events.iter().flat_map(|event| &event.people);
        let others: HashSet<_> = guests.chain(people.map(|it| it.0)).collect();
        let cells = self.households.cells().filter(|&cell| leaving.has(cell));
        let demand = Demand::of(&self.households, cells.chain(others), kept);
        let arrived = self
            .travel
            .run((self.tick, leaving), &places, &demand, scene);
        let rides = self.travel.taken_taxis();
        self.features.taxis.note(rides);
        if !is_for_guests {
            return;
        }
        let mut arrived = arrived.into_iter();
        if has_festival {
            self.end_festival(arrived.next().unwrap_or(0.0));
        }
        if has_match {
            self.hold_match(arrived.next().unwrap_or(0.0));
        }
        let students = if has_class { arrived.next() } else { None };
        self.hold_classes(students.unwrap_or(0.0));
        for (cell, wanted) in libraries.into_iter().zip(wanted) {
            self.end_library_visit(cell, wanted, arrived.next().unwrap_or(0.0));
        }
    }

    /// The homes of a group, with where their residents work and learn.
    pub(super) fn leaving_homes(&self, leaving: Leaving) -> Vec<Home> {
        let mut homes: BTreeMap<usize, Home> = BTreeMap::new();
        if leaving == Leaving::Guests {
            return Vec::new();
        }
        let offices = self.offices();
        let mut work: BTreeMap<(usize, usize), f64> = BTreeMap::new();
        for cell in self.households.cells().filter(|&cell| leaving.has(cell)) {
            let people = self.households.people_at(cell);
            let home = Home {
                cell,
                people,
                ..Home::default()
            };
            homes.insert(cell, home);
            for &(person, job) in self.households.jobs_at(cell) {
                let at = match job {
                    Job::Firm(number) => {
                        let firm = self.economy.firm(FirmNumber::new(number));
                        let firm = firm.filter(|it| {
                            it.kind != FirmKind::Office
                                || !self.internet().works_at_home(u64::from(person), self.tick)
                        });
                        firm.map(|firm| firm.cell)
                    }
                    // The city does not say who works where, but nobody changes places.
                    Job::City if !offices.is_empty() => {
                        Some(offices[person as usize % offices.len()])
                    }
                    Job::City => None,
                };
                if let Some(at) = at {
                    *work.entry((cell, at)).or_default() += 1.0;
                }
            }
        }
        // Nobody is in two places: those who are still in a car from last time stay out.
        // Workers leave as whole people, so that no car has a part of somebody in it. How many
        // pupils go to school is a share.
        let width = self.world.terrain().grid.width;
        // By home, how many are away, and where they go.
        let names = homes.keys();
        let names = names.map(|&cell| (cell, Address::new(cell, width).building_id()));
        let names: BTreeMap<_, _> = names.collect();
        let away = names.values().map(|name| (name.as_str(), Away::default()));
        let mut away: HashMap<&str, Away> = away.collect();
        for trip in self.traffic.trips_from(names.values()) {
            if let Some(away) = away.get_mut(trip.origin.as_str()) {
                away.people += trip.weight;
                *away.to.entry(&trip.destination).or_default() += trip.weight;
            }
        }
        // How many of each home could still go to work or school.
        let mut there = HashMap::new();
        for home in homes.values_mut() {
            let away = &away[names[&home.cell].as_str()];
            home.people = f64::max(0.0, home.people - away.people);
            there.insert(home.cell, (away, home.people));
        }
        // Takes those who go somewhere now, of all who go there.
        let mut take = |home: usize, at: usize, all: f64, are_whole: bool| {
            let Some((away, there)) = there.get_mut(&home) else {
                return 0.0;
            };
            let name = Address::new(at, width).building_id();
            let on_way = away.to.get(name.as_str()).copied().unwrap_or(0.0);
            let people = all - on_way;
            let people = people.min(*there).max(0.0);
            let people = if are_whole { people.round() } else { people };
            *there = f64::max(0.0, *there - people);
            people
        };
        for ((cell, at), people) in work {
            let people = take(cell, at, people, true);
            if let Some(home) = homes.get_mut(&cell)
                && people > 0.0
            {
                home.work.push((at, people));
            }
        }
        for (cell, school, pupils) in self.school_runs(|cell| leaving.has(cell)) {
            let pupils = take(cell, school, pupils, false);
            if let Some(home) = homes.get_mut(&cell)
                && pupils > 0.0
            {
                home.schools.push((school, pupils));
            }
        }
        homes.into_values().collect()
    }

    /// The cells where people work for the city, one for each place.
    fn offices(&self) -> Vec<usize> {
        let services = self.services.list().iter();
        let services = services.map(|it| (it.cell, it.upkeep.resident_staff));
        let libraries = self.libraries.list();
        let libraries = libraries.map(|(cell, it)| (cell, it.hours.opening().staff));
        let shelters = self.shelters.list();
        let shelters = shelters.map(|(cell, beds)| (cell, crate::shelters::staff(beds)));
        let funerals = self.funerals.list();
        let funerals = funerals.map(|(cell, it)| (cell, it.kind.definition().staff));
        let all = services.chain(libraries).chain(shelters).chain(funerals);
        all.flat_map(|(cell, staff)| std::iter::repeat_n(cell, staff as usize))
            .collect()
    }

    /// Which pupils go to which school since that was last measured, if both are still there.
    pub(super) fn known_school_runs(&self) -> Option<Vec<SchoolRun>> {
        self.known_school_runs_from(|_| true)
    }

    /// Only those from homes on cells for which `leaves` is true.
    fn known_school_runs_from(&self, leaves: impl Fn(usize) -> bool) -> Option<Vec<SchoolRun>> {
        let homes = self.buildings.on_lots();
        let schools = self.services.of(Department::Education).into_iter();
        let schools: HashSet<_> = schools.map(|at| self.services.list()[at].cell).collect();
        let runs = self.school_runs.as_ref()?.iter().copied();
        let known = runs.filter(|&(home, school, _)| {
            leaves(home) && homes.contains_key(&home) && schools.contains(&school)
        });
        Some(known.collect())
    }

    /// The same, or who would go where if nobody measured it yet.
    fn school_runs(&self, leaves: impl Fn(usize) -> bool) -> Vec<SchoolRun> {
        if let Some(runs) = self.known_school_runs_from(leaves) {
            return runs;
        }
        let (sites, pupils) = (self.sites(), self.households.pupils());
        let at = |site: &Site| pupils.get(&site.cell).copied().unwrap_or(0.0);
        let wants: Vec<_> = sites.iter().map(at).collect();
        let to_school = self.school_attendance.way_to_school();
        let kind = ServiceKind::ElementarySchool;
        let places = Served::of(&self.cores, &self.streets(), &sites);
        let schools = schooling(
            &self.cores,
            self.streets(),
            &self.services,
            kind,
            &places,
            &wants,
            SchoolAccess::new(to_school, &self.areas),
        );
        let mut runs = schools.runs;
        runs.extend(self.high_schools(&places).runs);
        runs
    }

    /// What transit cost and earned since this was last asked.
    pub fn settle_transit(&mut self) -> [f64; 2] {
        self.travel.settle_transit(&self.transit)
    }

    /// Fares that the treasury got so far.
    pub fn fares_credited(&self) -> f64 {
        self.travel.fares_credited()
    }

    pub fn travel(&self) -> &Travel {
        &self.travel
    }

    /// How people got around when that was last worked out.
    pub fn travel_report(&self) -> &TravelReport {
        &self.travel_report
    }

    /// Who walked or cycled lately, for the map.
    pub fn street_journeys(&self) -> &VecDeque<StreetJourney> {
        self.travel.journeys()
    }

    /// As a save has it.
    pub fn saved_travel(&self) -> SavedTravel {
        self.travel.saved(&self.network)
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use prism_domain::travel::TravelMode;

    use super::*;
    use crate::network::BICYCLE;
    use crate::roads::RoadKind;
    use crate::routes::Board;
    use crate::traffic::{Purpose, Traffic};

    #[test]
    fn calm_streets_that_are_kept_are_as_if_new() {
        let mut city = City::living().ok().unwrap();
        city.step().unwrap();
        let costs = city.car_costs();
        let mut fewer = costs.clone();
        fewer
            .iter_mut()
            .step_by(9)
            .for_each(|it| *it = f64::INFINITY);
        let mut kept = None;
        let mut before: Option<Arc<[usize]>> = None;
        let mut check = |city: &City, costs: &[f64], is_kept: bool| {
            let calm = City::calm_groups(&mut kept, &city.network, costs);
            assert_eq!(calm[..], calm_groups(&city.network, costs)[..]);
            let is_same = before.as_ref().is_some_and(|it| Arc::ptr_eq(it, &calm));
            assert_eq!(is_same, is_kept);
            before = Some(calm);
        };
        check(&city, &costs, false);
        // It does not matter how slow streets are, only whether they are open.
        let slower: Vec<_> = costs.iter().map(|cost| cost * 2.0).collect();
        check(&city, &slower, true);
        check(&city, &fewer, false);
        check(&city, &costs, false);
        city.network = Arc::new((*city.network).clone());
        check(&city, &costs, false);
    }

    /// All homes, if nobody is on the road yet.
    fn homes(city: &City) -> Vec<Home> {
        let mut city = city.clone();
        let mut no_traffic = city.traffic.saved(&city.network);
        no_traffic.vehicles.clear();
        city.traffic = Traffic::load(no_traffic, &city.network).unwrap();
        let groups = 0..50;
        let groups = groups.flat_map(|group| city.leaving_homes(Leaving::Homes(group)));
        groups.collect()
    }

    #[test]
    fn who_leaves_travels_as_if_all_were_known() {
        let mut city = City::living().ok().unwrap();
        for _ in 0..300 {
            city.step().unwrap();
        }
        let all = Demand::of(&city.households, city.households.cells(), [1.0; 3]);
        let mut compared = 0;
        for leaving in (1..=100).filter_map(Travel::leaving) {
            let cells = city.households.cells().filter(|&cell| leaving.has(cell));
            let some = Demand::of(&city.households, cells, [1.0; 3]);
            let homes = city.households.housed().keys().map(|it| it.address.cell);
            for cell in homes.filter(|&cell| leaving.has(cell)) {
                assert_eq!(some.shopping(cell), all.shopping(cell));
                assert_eq!(some.segments(cell), all.segments(cell));
                compared += 1;
            }
            // Where nobody lives, people are like the city.
            assert_eq!(some.segments(usize::MAX), all.segments(usize::MAX));
        }
        assert!(compared > 10, "{compared}");
    }

    #[test]
    fn people_cycle_only_between_places_that_calm_streets_connect() {
        let mut city = City::living().ok().unwrap();
        city.step().unwrap();
        let network = &city.network;
        let mut costs = city.car_costs();
        // A few streets are closed, one each way.
        costs
            .iter_mut()
            .step_by(9)
            .for_each(|it| *it = f64::INFINITY);
        let calm = calm_groups(network, &costs);
        let is_open = |way: usize| {
            let ends = network.carriageways()[way];
            let is_calm = |at: usize| network.junctions()[at].kind != RoadKind::Arterial;
            costs[way].is_finite() && is_calm(ends.from) && is_calm(ends.to)
        };
        let (mut connected, mut apart) = (0, 0);
        for start in (0..calm.len()).step_by(3) {
            for end in (0..calm.len()).filter(|&end| end != start) {
                let way = network.cells_with_turns_within(
                    &mut Board::default(),
                    1_000.0,
                    [start, end],
                    BICYCLE,
                    is_open,
                );
                connected += usize::from(way.is_some());
                apart += usize::from(calm[start] != calm[end]);
                assert!(way.is_none() || calm[start] == calm[end], "{start} {end}");
            }
        }
        assert!(connected > 100 && apart > 100, "{connected} {apart}");
    }

    #[test]
    fn cars_have_whole_people_in_them() {
        let mut city = City::living().ok().unwrap();
        let mut seen = 0;
        for _ in 0..200 {
            city.step().unwrap();
            for trip in city.traffic.trips() {
                assert!(trip.weight >= 1.0 && trip.weight.fract() == 0.0, "{trip:?}");
                seen += 1;
            }
        }
        assert!(seen > 0);
    }

    #[test]
    fn commute_destination_is_the_assigned_workplace() {
        let mut city = City::living().ok().unwrap();
        let homes = homes(&city);
        let commuters: f64 = homes.iter().flat_map(|it| &it.work).map(|it| it.1).sum();
        let employed = city.economy.employment().employed as f64;
        assert!(commuters > 0.8 * employed && commuters <= employed);
        let mut allowed = BTreeSet::new();
        let offices = city.offices();
        for (home, household) in city.households.at_home() {
            for person in household.members.iter() {
                match person.job {
                    Some(Job::Firm(number)) => {
                        let firm = city.economy.firms().find(|it| it.number.get() == number);
                        allowed.insert((home.address.cell, firm.unwrap().cell));
                    }
                    Some(Job::City) => {
                        allowed.extend(offices.iter().map(|&at| (home.address.cell, at)));
                    }
                    None => {}
                }
            }
        }
        let runs = city.school_runs(|_| true);
        allowed.extend(runs.iter().map(|&(home, school, _)| (home, school)));
        // Until the next month, everyone keeps their job.
        for _ in 0..30 {
            city.step().unwrap();
        }
        let started = city.street_journeys().iter().filter(|it| it.departed > 110);
        let commutes: Vec<_> = started
            .filter(|it| it.purpose == Purpose::Commute)
            .collect();
        assert!(!commutes.is_empty());
        for it in commutes {
            assert!(allowed.contains(&(it.origin, it.destination)), "{it:?}");
        }
    }

    #[test]
    fn the_known_cars_on_the_road_are_those_of_now() {
        let mut city = City::living().ok().unwrap();
        // Copies share what is known, but whoever is loaded has to look.
        let check = |city: &City| {
            let on_road = |city: &City| {
                let traffic = &city.traffic;
                traffic.on_the_road(&city.network).collect::<Vec<_>>()
            };
            let known = on_road(city);
            let saved = city.traffic.saved(&city.network);
            let fresh = Traffic::load(saved, &city.network).unwrap();
            assert!(known == fresh.on_the_road(&city.network).collect::<Vec<_>>());
            known.len()
        };
        let mut most = 0;
        for _ in 0..300 {
            most = most.max(check(&city));
            city.step().unwrap();
        }
        assert!(most > 20, "{most}");
        // Without a street, others have other numbers.
        let streets = city.roads.cells().iter().enumerate();
        let streets: Vec<_> = streets.filter(|it| it.1.is_some()).map(|it| it.0).collect();
        let before = city.network.clone();
        let gone = streets
            .iter()
            .take(40)
            .filter(|&&it| city.clear(it).is_ok());
        assert!(gone.count() > 0);
        assert!(check(&city) > 0);
        city.step().unwrap();
        assert!(city.network != before);
        check(&city);
    }

    #[test]
    fn nobody_leaves_home_who_is_still_on_the_road() {
        let mut city = City::living().ok().unwrap();
        for _ in 0..3_000 {
            city.step().unwrap();
        }
        let on_road: f64 = city.traffic().trips().map(|it| it.weight).sum();
        assert!(on_road > 0.0);
        assert!(on_road <= city.population(), "{on_road} are on the road");
    }

    #[test]
    fn whole_people_leave_and_not_those_who_are_on_their_way_there() {
        let mut city = City::living().ok().unwrap();
        for _ in 0..500 {
            city.step().unwrap();
        }
        let width = city.world.terrain().grid.width;
        let name = |cell| Address::new(cell, width).building_id();
        let mut on_way: BTreeMap<(String, String), f64> = BTreeMap::new();
        for trip in city.traffic.trips() {
            let ends = (trip.origin.clone(), trip.destination.clone());
            *on_way.entry(ends).or_default() += trip.weight;
        }
        assert!(!on_way.is_empty());
        let all: BTreeMap<_, _> = homes(&city).into_iter().map(|it| (it.cell, it)).collect();
        for home in (0..10).flat_map(|group| city.leaving_homes(Leaving::Homes(group))) {
            for &(at, people) in &home.work {
                assert_eq!(people, people.round(), "a part of somebody leaves");
                let work = all[&home.cell].work.iter().find(|it| it.0 == at).unwrap().1;
                let ends = (name(home.cell), name(at));
                let on_way = on_way.get(&ends).copied().unwrap_or(0.0);
                assert!(people + on_way <= work + 0.5, "{people} {on_way} {work}");
            }
        }
    }

    #[test]
    fn fewer_drive_where_parking_is_dear() {
        // Copies of the same city, so that nothing else differs when people next set out.
        let mut city = City::living().ok().unwrap();
        let mut shares = [0.0; 3];
        for _ in 0..10 {
            for _ in 0..100 {
                city.step().unwrap();
            }
            for (sum, rate) in shares.iter_mut().zip([0.0, 1.0, 4.0]) {
                let mut other = city.clone();
                other.set_meter_rate(rate).unwrap();
                for _ in 0..100 {
                    other.step().unwrap();
                }
                *sum += other.travel_report().car_mode_share / 10.0;
            }
        }
        let [free, usual, dear] = shares;
        assert!(free > usual && usual > dear, "{free} {usual} {dear}");
        assert!(dear > 0.0, "some need their cars");
    }

    #[test]
    fn drivers_expect_to_wait_as_long_as_they_do() {
        let mut city = City::living().ok().unwrap();
        let (mut expected, mut drivers) = (0.0, 0.0);
        let (mut took, mut arrived) = (0.0, 0.0);
        for _ in 0..2_000 {
            let before = city.traffic.finished()[0];
            city.travel.forget_decisions();
            city.step().unwrap();
            let decisions = city.saved_travel().choices.decisions.into_iter();
            for it in decisions.filter(|it| it.mode == TravelMode::Car) {
                expected += it.chosen_cost * it.traveler_weight;
                drivers += it.traveler_weight;
            }
            let new = city.traffic.finished()[0] - before;
            let outcomes: Vec<_> = city.traffic.outcomes().collect();
            for it in outcomes.iter().rev().take(new as usize) {
                took += it.weighted_ticks();
                arrived += it.weight;
            }
        }
        assert!(arrived > 100.0);
        let (expected, took) = (expected / drivers, took / arrived);
        assert!((expected / took - 1.0).abs() < 0.2, "{expected} {took}");
    }

    #[test]
    fn people_go_to_work_through_jams_that_keep_shoppers_at_home() {
        let mut city = City::living().ok().unwrap();
        for _ in 0..1_000 {
            city.step().unwrap();
        }
        let decisions = city.saved_travel().choices.decisions;
        assert!(!decisions.is_empty());
        for it in decisions.iter().filter(|it| it.mode != TravelMode::Unmet) {
            let most = Purpose::from(it.purpose).most_ticks();
            assert!(it.chosen_cost < most, "{it:?}");
        }
        for purpose in [Purpose::Commute, Purpose::Shopping] {
            assert!(purpose.most_ticks() > purpose.longest_ticks());
        }
        // Shopping can wait or be done elsewhere, and a job cannot.
        assert!(Purpose::Commute.most_ticks() > 1.5 * Purpose::Shopping.most_ticks());
    }

    #[test]
    fn school_trips_go_to_assigned_schools() {
        let city = City::living().ok().unwrap();
        let schools: Vec<_> = city
            .services
            .of(crate::services::Department::Education)
            .into_iter()
            .map(|at| city.services.list()[at].cell)
            .collect();
        let homes = homes(&city);
        let runs = homes.iter().flat_map(|it| &it.schools);
        let (at, pupils): (Vec<_>, Vec<_>) = runs.copied().unzip();
        assert!(!at.is_empty() && at.iter().all(|it| schools.contains(it)));
        assert!((pupils.iter().sum::<f64>() - city.schooling().enrolled).abs() < 1.0);
    }

    #[test]
    fn a_closed_street_sends_commuters_another_way() {
        let journeys = |city: &mut City| {
            let mut all = Vec::new();
            for _ in 0..200 {
                city.step().unwrap();
                let now = city.tick;
                let journeys = city.street_journeys().iter();
                all.extend(journeys.filter(|it| it.departed == now).cloned());
            }
            all
        };
        let mut open = City::living().ok().unwrap();
        for _ in 0..200 {
            open.step().unwrap();
        }
        let before = journeys(&mut open.clone());
        // The street in the middle of the ways that most people take.
        let mut crowds: BTreeMap<usize, f64> = BTreeMap::new();
        for it in before.iter().filter(|it| it.cells.len() > 4) {
            *crowds.entry(it.cells[it.cells.len() / 2]).or_default() += it.weight;
        }
        let mut crowds: Vec<_> = crowds.into_iter().collect();
        crowds.sort_by(|a, b| b.1.total_cmp(&a.1));
        let is_same = |a: &StreetJourney, b: &StreetJourney| {
            [a.origin, a.destination] == [b.origin, b.destination] && a.purpose == b.purpose
        };
        let is_felt = crowds.iter().any(|&(street, _)| {
            let mut closed = open.clone();
            if closed.tear_down(street).is_err() {
                return false;
            }
            let after = journeys(&mut closed);
            assert!(after.iter().all(|it| !it.cells.contains(&street)));
            let passed = before.iter().filter(|it| it.cells.contains(&street));
            let mut detours = passed.filter_map(|it| {
                let now = after.iter().find(|now| is_same(it, now))?;
                Some((it.cells.len(), now.cells.len()))
            });
            detours.any(|(was, now)| now > was)
        });
        assert!(is_felt, "nobody has a longer way");
    }

    #[test]
    fn riders_follow_fares_waits_and_workplaces() {
        let riders = |change: &dyn Fn(&mut City)| {
            let mut city = City::living().ok().unwrap();
            change(&mut city);
            for _ in 0..1_000 {
                city.step().unwrap();
            }
            let lines = city.transit().lines().values();
            lines.map(|it| it.ledger.boardings).sum::<f64>()
        };
        let service = |headway: f64, fare: f64| {
            move |city: &mut City| {
                let lines: Vec<_> = city.transit().lines().keys().copied().collect();
                for line in lines {
                    let service = crate::city::transit::LineService {
                        headway,
                        fare,
                        fleet: 6.0,
                        is_enabled: true,
                    };
                    city.set_line_service(line, service);
                }
            }
        };
        let usual = riders(&service(30.0, 2.0));
        assert!(usual > 0.0);
        assert!(riders(&service(30.0, 20.0)) < usual, "a dear line");
        assert!(riders(&service(240.0, 2.0)) < usual, "a rare line");
        let without_work = riders(&|city| {
            service(30.0, 2.0)(city);
            city.treasury.credit(100_000_000.0, "Test".into());
            let sites = city.sites();
            let work = sites
                .iter()
                .filter(|it| it.definition.zone != ZoneKind::Residential);
            for cell in work.map(|it| it.cell).collect::<Vec<_>>() {
                city.tear_down(cell).unwrap();
            }
        });
        assert!(without_work < usual, "nowhere to go");
    }

    /// Schools are measured every ten ticks, but homes leave in between.
    #[test]
    fn pupils_go_to_the_same_school_until_schools_are_measured_again() {
        let mut city = City::living().ok().unwrap();
        for _ in 0..10 {
            city.step().unwrap();
        }
        assert!(city.tick.is_multiple_of(10));
        let runs = city.known_school_runs().unwrap();
        assert!(!runs.is_empty());
        for _ in 0..5 {
            city.step().unwrap();
            assert_eq!(city.known_school_runs().as_ref(), Some(&runs));
        }
        let loaded = City::load(&city.save_file().unwrap()).unwrap();
        assert_eq!(loaded.known_school_runs(), Some(runs.clone()));

        // Nobody comes from a home that is gone.
        let home = runs[0].0;
        city.do_tear_down(home).ok().unwrap();
        let left = city.known_school_runs().unwrap();
        assert!(left.len() < runs.len() && left.iter().all(|it| it.0 != home));
        assert!(City::load(&city.save_file().unwrap()).is_ok());
    }

    #[test]
    fn saves_with_school_runs_that_cannot_be_do_not_load() {
        let mut city = City::living().ok().unwrap();
        for _ in 0..10 {
            city.step().unwrap();
        }
        let save = serde_json::to_value(city.saved()).unwrap();
        let load = |change: &dyn Fn(&mut Vec<serde_json::Value>)| {
            let mut save = save.clone();
            change(save["schoolRuns"].as_array_mut().unwrap());
            City::load(&serde_json::to_vec(&save).unwrap()).err()
        };
        assert_eq!(load(&|_| {}), None);
        let wrong = Some(super::super::CityError::Damaged("school runs"));
        assert_eq!(load(&|runs| runs.push(runs[0].clone())), wrong);
        for (field, value) in [
            ("pupils", 0.0),
            ("pupils", -1.0),
            ("x", -1.0),
            ("x", 0.5),
            ("schoolX", 1e9),
            ("schoolY", 0.0),
        ] {
            assert_eq!(
                load(&|runs| runs[0][field] = value.into()),
                wrong,
                "{field}"
            );
        }
    }
}
