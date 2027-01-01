//! Public transport in the city.

use prism_domain::transit::{DepotKind, InteriorAccess, SavedTransit, StopKind, TransitMode};
use serde::{Deserialize, Serialize};

use super::{City, PlaceRefusal};
use crate::economy::names::{LineNumber, StopNumber};
use crate::transit::saves::Land;
use crate::transit::{StopsRefusal, Transit, modes};
use crate::travel::TransitMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlaceDepotRefusal {
    Zoned,
    Place(PlaceRefusal),
    /// Utilities and services could not be paid for once.
    NoReserve,
}

impl From<PlaceRefusal> for PlaceDepotRefusal {
    fn from(refusal: PlaceRefusal) -> Self {
        Self::Place(refusal)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TunnelRefusal {
    /// No such line, or it has all that it needs.
    Nothing,
    InsufficientFunds {
        cost: f64,
    },
}

/// A player action on a single metro station's street-to-platform connection.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum StationInteriorEdit {
    MarkStairs,
    InstallLift,
    InterruptLift,
    RestoreLift,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum StationInteriorRefusal {
    NoStation,
    WrongCondition,
    InsufficientFunds { cost: f64 },
}

/// One-time capital quote. There is no new recurring operating cost.
pub fn station_lift_price() -> f64 {
    modes::stop(StopKind::MetroStation).cost * 0.25
}

/// What utilities and services cost in a round.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reserve {
    pub utilities: f64,
    pub services: f64,
}

impl Reserve {
    pub fn required(&self) -> f64 {
        self.utilities + self.services
    }
}

/// How a line runs.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LineService {
    /// Ticks between departures.
    pub headway: f64,
    pub fare: f64,
    /// Most vehicles, or 0 for as many as it needs.
    pub fleet: f64,
    pub is_enabled: bool,
}

impl City {
    pub fn transit(&self) -> &Transit {
        &self.transit
    }

    /// For tests, which queue passengers by hand. What players change goes through the edits,
    /// or it would be missing in the journal.
    #[doc(hidden)]
    pub fn transit_mut(&mut self) -> &mut Transit {
        &mut self.transit
    }

    pub(super) fn do_set_integrated_fares(&mut self, enabled: bool) {
        self.transit.set_integrated_fares(enabled);
    }

    /// Changes the existing line's future arrival policy through the journal.
    pub(super) fn do_set_connection_hold(
        &mut self,
        line: LineNumber,
        ticks: u64,
    ) -> Result<(), crate::transit::ConnectionHoldRefusal> {
        self.transit.set_connection_hold(line, ticks)
    }

    /// Adds a line without stops, which does not run yet. `None` if there are too many.
    pub(super) fn do_create_line(&mut self, mode: TransitMode, name: &str) -> Option<LineNumber> {
        self.transit.create_line(mode, name)
    }

    /// Changes how a line runs, as far as that is possible.
    pub(super) fn do_set_line_service(&mut self, line: LineNumber, service: LineService) {
        self.transit.set_headway(line, service.headway);
        self.transit.set_fare(line, service.fare);
        self.transit.set_fleet_limit(line, service.fleet);
        self.transit
            .set_enabled(line, service.is_enabled, self.tick);
    }

    /// Changes new route plans only. Riders already admitted to the network retain
    /// their place and current journeys; neither queues nor vehicle assignments are edited here.
    pub(super) fn do_set_station_interior(
        &mut self,
        stop: StopNumber,
        action: StationInteriorEdit,
    ) -> Result<f64, StationInteriorRefusal> {
        use InteriorAccess::{LiftOffline, LiftOperating, StairsOnly};
        use StationInteriorEdit::{InstallLift, InterruptLift, MarkStairs, RestoreLift};
        let station = self
            .transit
            .stops()
            .get(&stop)
            .filter(|it| it.kind == StopKind::MetroStation)
            .ok_or(StationInteriorRefusal::NoStation)?;
        let (access, cost) = match (station.interior_access, action) {
            (None, MarkStairs) => (StairsOnly, 0.0),
            (Some(StairsOnly), InstallLift) => (LiftOperating, station_lift_price()),
            (Some(LiftOperating), InterruptLift) => (LiftOffline, 0.0),
            (Some(LiftOffline), RestoreLift) => (LiftOperating, 0.0),
            _ => return Err(StationInteriorRefusal::WrongCondition),
        };
        if cost > 0.0 {
            self.treasury
                .try_debit(cost, "Metro station lift".into())
                .map_err(|_| StationInteriorRefusal::InsufficientFunds { cost })?;
        }
        self.transit.set_interior_access(stop, access);
        Ok(cost)
    }

    /// Digs the tunnels that a metro line lacks, and pays for them. Returns the cost.
    pub(super) fn do_dig_tunnels(&mut self, line: LineNumber) -> Result<f64, TunnelRefusal> {
        let missing = self.transit.missing_tunnels(line, self.world.terrain());
        let cost = missing.ok_or(TunnelRefusal::Nothing)?.ground.cost();
        self.treasury
            .try_debit(cost, "Metro tunnels".into())
            .map_err(|_| TunnelRefusal::InsufficientFunds { cost })?;
        self.transit.dig(line, self.tick);
        Ok(cost)
    }

    /// Deletes a line. Its passengers get their money back and look for another way from where
    /// they are. Tunnels and stops stay. Returns how many walk now, or `None` if there is no
    /// such line.
    pub(super) fn do_delete_line(&mut self, line: LineNumber) -> Option<f64> {
        if !self.transit.lines().contains_key(&line) {
            return None;
        }
        self.transit.withdraw(line, self.tick);
        // What it cost and earned since the last budget would be forgotten with it.
        let [cost, fares] = self.settle_transit();
        self.treasury.credit(fares, "Fares of a closed line".into());
        let cost = f64::min(cost, self.treasury.balance().max(0.0));
        let paid = (self.treasury).try_debit(cost, "Costs of a closed line".into());
        debug_assert!(paid.is_ok(), "it is not more than there is");
        let before = self.transit.performance(|_| true);
        let stranded = self.transit.delete_line(line);
        self.travel.forget_transit(&before, &self.transit);

        let terrain = self.world.terrain();
        let streets = super::Streets {
            network: &self.network,
            grid: terrain.grid,
            costs: &self.street_costs,
        };
        let map =
            TransitMap::of(&self.cores, &self.transit, &streets, terrain).with_strolls(&streets);
        let walking = self.transit.replan(stranded, |transit, stop, end| {
            let end = streets.network.junction_at(end);
            end.map_or_else(Vec::new, |end| map.rides_from(transit, stop, end))
        });
        self.travel_report = self.travel.report(&self.transit, |_| true);
        Some(walking)
    }

    /// Builds a stop at these coordinates and pays for it.
    pub(super) fn do_place_stop(
        &mut self,
        kind: StopKind,
        x: f64,
        y: f64,
    ) -> Result<(), PlaceRefusal> {
        if !self.transit.has_stop_names_left() {
            return Err(PlaceRefusal::NoNamesLeft);
        }
        let cell = self.free_cell(x, y)?;
        let definition = modes::stop(kind);
        self.treasury
            .try_debit(definition.cost, format!("Build {}", definition.label))
            .map_err(|_| PlaceRefusal::InsufficientFunds)?;
        self.transit.add_stop(kind, cell);
        Ok(())
    }

    /// What the city has to keep when it builds a depot.
    pub fn reserve(&self) -> Reserve {
        Reserve {
            utilities: self.utilities.operating_cost(),
            services: self.services.total_operating_cost(),
        }
    }

    /// Builds a depot at these coordinates and pays for it.
    pub(super) fn do_place_depot(
        &mut self,
        kind: DepotKind,
        x: f64,
        y: f64,
    ) -> Result<(), PlaceDepotRefusal> {
        if !self.transit.fleet().has_names_left() {
            return Err(PlaceRefusal::NoNamesLeft.into());
        }
        let place = self.world.buildable_cell(x, y);
        let is_free_road = |cell: usize| self.roads.cells()[cell].is_none();
        if place.is_some_and(|cell| is_free_road(cell) && self.zones.cells()[cell].is_some()) {
            return Err(PlaceDepotRefusal::Zoned);
        }
        let cell = self.free_cell(x, y)?;
        let definition = modes::depot(kind);
        let cash = self.treasury.balance();
        if cash < definition.cost {
            return Err(PlaceRefusal::InsufficientFunds.into());
        }
        if cash < definition.cost + self.reserve().required() {
            return Err(PlaceDepotRefusal::NoReserve);
        }
        self.treasury
            .try_debit(definition.cost, format!("Build {}", definition.label))
            .map_err(|_| PlaceRefusal::InsufficientFunds)?;
        self.transit.fleet_mut().add_depot(kind, cell);
        Ok(())
    }

    /// Sends a line by these stops. Vehicles and passengers follow.
    pub(super) fn do_set_line_stops(
        &mut self,
        line: LineNumber,
        stops: &[StopNumber],
    ) -> Result<(), StopsRefusal> {
        self.transit.set_stops(line, stops, self.tick)
    }

    /// Moves the clock to a tick, then runs all lines.
    pub fn step_transit(&mut self, tick: u64) {
        self.tick = tick;
        let streets = super::Streets {
            network: &self.network,
            grid: self.world.terrain().grid,
            costs: &self.street_costs,
        };
        self.transit.step(&streets, tick);
    }

    /// As a save has it.
    pub fn saved_transit(&self) -> SavedTransit {
        self.transit.saved(&Land {
            grid: &self.world.terrain().grid,
            network: &self.network,
            tick: self.tick,
            is_buildable: &|_| true,
            is_taken: &|_| false,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::transit::passengers::weight;

    /// The living town with some more stops, far from each other.
    fn town(kind: StopKind, stops: usize) -> (City, Vec<StopNumber>) {
        let mut city = City::living().ok().unwrap();
        city.treasury.credit(1_000_000.0, "Test".into());
        // It has a line already.
        let old = city.transit().stops().len();
        let grid = city.world.terrain().grid;
        let mut places: Vec<usize> = Vec::new();
        for cell in 0..grid.len() {
            let (x, y) = (cell % grid.width, cell / grid.width);
            let is_near =
                |&it: &usize| x.abs_diff(it % grid.width) <= 3 && y.abs_diff(it / grid.width) <= 3;
            if places.len() == stops || places.iter().any(is_near) {
                continue;
            }
            if city.place_stop(kind, x as f64, y as f64).is_ok() {
                places.push(cell);
            }
        }
        assert_eq!(places.len(), stops);
        let known = city.transit().stops().keys().copied();
        let new = known.skip(old).collect();
        (city, new)
    }

    fn line(city: &mut City, mode: TransitMode, stops: &[StopNumber]) -> LineNumber {
        let line = city.create_line(mode, "").unwrap();
        city.set_line_stops(line, stops).unwrap();
        let service = LineService {
            headway: 20.0,
            fare: 2.0,
            fleet: 3.0,
            is_enabled: true,
        };
        city.set_line_service(line, service);
        line
    }

    fn run(city: &mut City, ticks: u64) {
        for _ in 0..ticks {
            city.step().unwrap();
        }
    }

    /// Everyone who waits or rides, and whether all their lines and stops are there.
    fn travelers(city: &City) -> f64 {
        let transit = city.transit();
        let waiting = transit.queues().list().iter().flat_map(|it| &it.cohorts);
        let riding = transit.vehicles().values().flat_map(|it| &it.onboard);
        let mut sum = 0.0;
        for it in waiting.chain(riding) {
            for leg in [&it.leg].into_iter().chain(&it.transfers) {
                let line = &transit.lines()[&leg.line];
                assert!(line.stops.contains(&leg.boarding), "{it:?}");
                assert!(line.stops.contains(&leg.alighting), "{it:?}");
            }
            sum += weight(std::slice::from_ref(it));
        }
        sum
    }

    fn passengers(city: &mut City, line: LineNumber, [from, to]: [StopNumber; 2], people: f64) {
        let end = city.transit().stops()[&to].cell;
        let grid = city.world.terrain().grid;
        let end = grid
            .sides(end)
            .find(|&it| city.network().junction_at(it).is_some());
        let stops = &city.transit().lines()[&line].stops;
        let at = |stop| stops.iter().position(|&it| it == stop).unwrap();
        let direction = if at(from) < at(to) {
            prism_domain::transit::Direction::Forward
        } else {
            prism_domain::transit::Direction::Reverse
        };
        let cohort = crate::transit::Cohort {
            name: format!("test:{}", people as u64),
            trip: "test".into(),
            weight: people,
            leg: crate::transit::Leg {
                line,
                direction,
                boarding: from,
                alighting: to,
            },
            transfers: Vec::new(),
            destination: end.unwrap(),
            waiting_since: city.tick,
            paid: None,
            transfer_since: None,
        };
        assert!(city.transit_mut().queue(cohort));
    }

    #[test]
    fn deleting_a_line_rescues_passengers() {
        let (mut city, stops) = town(StopKind::SurfaceStop, 3);
        let first = line(&mut city, TransitMode::Bus, &stops);
        line(&mut city, TransitMode::Tram, &stops);
        passengers(&mut city, first, [stops[0], stops[2]], 7.0);
        run(&mut city, 3);
        let vehicles = city.transit().vehicles().values();
        let vehicles = vehicles.filter(|it| it.line == first);
        let riding: f64 = vehicles.map(|it| weight(&it.onboard)).sum();
        assert!(riding >= 7.0, "they are in the bus");
        passengers(&mut city, first, [stops[1], stops[2]], 5.0);
        let before = travelers(&city);
        let walking = city.delete_line(first).unwrap();
        assert!(!city.transit().lines().contains_key(&first));
        assert_eq!(city.transit().vehicles_on(first), 0);
        assert!(
            (travelers(&city) + walking - before).abs() < 1e-9,
            "nobody is lost"
        );
        assert!(travelers(&city) > 0.0, "some take the tram");
        assert_eq!(city.delete_line(first), None);

        let loaded = City::load(&city.save_file().unwrap()).ok().unwrap();
        assert_eq!(loaded.saved_transit(), city.saved_transit());
        // Without any line, everyone walks.
        let left = travelers(&city);
        let lines: Vec<_> = city.transit().lines().keys().copied().collect();
        let walking = lines.into_iter().map(|it| city.delete_line(it).unwrap());
        assert!((walking.sum::<f64>() - left).abs() < 1e-9);
        assert_eq!(travelers(&city), 0.0);
        run(&mut city, 200);
        assert_ne!(city.create_line(TransitMode::Bus, ""), Some(first));
    }

    #[test]
    fn a_closed_line_is_paid_for_once() {
        let (mut city, stops) = town(StopKind::SurfaceStop, 3);
        let first = line(&mut city, TransitMode::Bus, &stops);
        line(&mut city, TransitMode::Tram, &stops);
        run(&mut city, 130);
        let cost = |city: &City| city.transit().performance(|_| true).cost;
        let before = cost(&city);
        let cash = city.treasury.balance();
        city.delete_line(first).unwrap();
        assert!(
            city.treasury.balance() < cash,
            "what it cost since the last budget is paid"
        );
        assert!(cost(&city) < before);
        assert_eq!(city.settle_transit(), [0.0, 0.0]);
        let before = cost(&city);
        run(&mut city, 1);
        let [due, _] = city.settle_transit();
        assert!((due - (cost(&city) - before)).abs() < 1e-9);
    }

    #[test]
    fn metro_without_track_carries_nobody() {
        let (mut city, stops) = town(StopKind::MetroStation, 3);
        let metro = line(&mut city, TransitMode::Metro, &stops);
        passengers(&mut city, metro, [stops[0], stops[2]], 7.0);
        run(&mut city, 60);
        assert_eq!(city.transit().vehicles_on(metro), 0);
        let terrain = city.world.terrain();
        let missing = city.transit().missing_tunnels(metro, terrain).unwrap();
        assert_eq!(missing.between.len(), 2);
        let cost = missing.ground.cost();
        assert!(cost >= crate::digging::PRICE * missing.ground.cells as f64);

        let cash = city.treasury.balance();
        assert_eq!(city.dig_tunnels(metro), Ok(cost));
        assert_eq!(city.treasury.balance(), cash - cost);
        assert_eq!(city.dig_tunnels(metro), Err(TunnelRefusal::Nothing));
        run(&mut city, 60);
        assert!(city.transit().vehicles_on(metro) > 0);
        let ledger = &city.transit().lines()[&metro].ledger;
        assert!(ledger.boardings >= 7.0);
        assert_eq!(ledger.missed_runs, 0, "nobody waited for trains before");

        // Trains can pass a station that is gone.
        let cell = city.transit().stops()[&stops[1]].cell;
        assert_eq!(city.tear_down(cell), Ok(super::super::Cleared::Stop));
        assert!(city.transit().has_tunnels(metro));
        assert_eq!(city.transit().lines()[&metro].stops, [stops[0], stops[2]]);
        let cell = city.transit().stops()[&stops[0]].cell;
        let refusal = super::super::ClearRefusal::NeededByLine;
        assert_eq!(city.tear_down(cell), Err(refusal));

        let loaded = City::load(&city.save_file().unwrap()).ok().unwrap();
        assert_eq!(loaded.saved_transit(), city.saved_transit());
    }

    #[test]
    fn nobody_waits_forever() {
        let (mut city, stops) = town(StopKind::SurfaceStop, 3);
        let bus = line(&mut city, TransitMode::Bus, &stops);
        // Many more than fit into all buses.
        passengers(&mut city, bus, [stops[0], stops[2]], 5_000.0);
        let since = city.tick;
        let waiting = |city: &City| {
            let queues = city.transit().queues().list().iter();
            let cohorts = queues.flat_map(|it| &it.cohorts);
            let first = cohorts.filter(|it| it.waiting_since == since && it.leg.line == bus);
            first.map(|it| it.weight).sum::<f64>()
        };
        run(&mut city, 90);
        assert!(waiting(&city) > 4_000.0);
        assert!(city.transit().crowds()[&bus] > 60.0);
        run(&mut city, 20);
        assert_eq!(waiting(&city), 0.0);
    }

    #[test]
    fn a_poor_city_digs_nothing() {
        let (mut city, stops) = town(StopKind::MetroStation, 2);
        let metro = line(&mut city, TransitMode::Metro, &stops);
        let cash = city.treasury.balance();
        city.treasury.try_debit(cash, "Test".into()).unwrap();
        let refusal = city.dig_tunnels(metro);
        assert!(matches!(
            refusal,
            Err(TunnelRefusal::InsufficientFunds { .. })
        ));
        assert!(!city.transit().has_tunnels(metro));
    }

    /// The feeder begins a 20-tick tunnel trip immediately before the receiving
    /// line is enabled. Ordinary metro dwell is twelve ticks, so eight additional
    /// ticks are needed to meet the arriving transfer.
    #[test]
    fn timed_metro_connection_earns_real_boarding_and_is_bounded() {
        // Both stable line-ID orders must produce the same real connection.
        for receiver_first in [false, true] {
            timed_metro_connection_case(receiver_first);
        }
    }

    fn timed_metro_connection_case(receiver_first: bool) {
        use crate::roads::RoadKind;
        use crate::transit::{Cohort, Duty, Leg};
        use prism_domain::transit::Direction;
        use prism_world::{terrain_generator::Preset, world::World};

        let world = World::generate(41167, 40, 24, 30.0, Preset::Plain).unwrap();
        let mut city = City::found(&world, 300_000.0).unwrap();
        let road: Vec<_> = (3..=30).map(|x| (f64::from(x), 9.0)).collect();
        city.build_road(&road, RoadKind::Local).unwrap();
        for x in [5.0, 9.0, 13.0] {
            city.place_stop(StopKind::MetroStation, x, 8.0).unwrap();
        }
        let stops: Vec<_> = city.transit().stops().keys().copied().collect();
        let [a, b, c] = [stops[0], stops[1], stops[2]];
        let (first, second) = if receiver_first {
            let second = line(&mut city, TransitMode::Metro, &[b, c]);
            (line(&mut city, TransitMode::Metro, &[a, b]), second)
        } else {
            let first = line(&mut city, TransitMode::Metro, &[a, b]);
            (first, line(&mut city, TransitMode::Metro, &[b, c]))
        };
        for route in [first, second] {
            city.dig_tunnels(route).unwrap();
        }
        let service = |fare, enabled| LineService {
            headway: 100.0,
            fare,
            fleet: 1.0,
            is_enabled: enabled,
        };
        city.set_line_service(first, service(4.0, true));
        city.set_line_service(second, service(6.0, false));
        city.set_integrated_fares(true);
        let leg = |line, boarding, alighting| Leg {
            line,
            boarding,
            alighting,
            direction: Direction::Forward,
        };
        let target = city.transit().stops()[&c].cell;
        let end = city
            .world
            .terrain()
            .grid
            .sides(target)
            .find(|&cell| city.network().junction_at(cell).is_some())
            .unwrap();
        assert!(city.transit_mut().queue(Cohort {
            name: "held-connection".into(),
            trip: "held-connection".into(),
            weight: 7.0,
            leg: leg(first, a, b),
            transfers: vec![leg(second, b, c)],
            destination: end,
            waiting_since: 0,
            paid: None,
            transfer_since: None,
        }));
        for _ in 0..30 {
            city.step().unwrap();
            if city
                .transit()
                .vehicles()
                .values()
                .any(|v| v.line == first && v.duty == Duty::Tunnel(20) && v.onboard.len() == 1)
            {
                break;
            }
        }
        assert!(
            city.transit()
                .vehicles()
                .values()
                .any(|v| { v.line == first && v.duty == Duty::Tunnel(20) && v.onboard.len() == 1 })
        );
        assert_eq!(city.transit().lines()[&first].ledger.fare_revenue, 28.0);
        let base = city.save_file().unwrap();

        for (cap, extension, boarded) in [(0, 0, 0.0), (5, 0, 0.0), (10, 8, 7.0)] {
            // Use the existing format-2 loader so this test compiles and runs
            // even before the new policy API exists. The old engine silently
            // ignores the proposed field and misses the real connection.
            let mut configured: serde_json::Value = serde_json::from_slice(&base).unwrap();
            if cap > 0 {
                let lines = configured["transit"]["network"]["lines"]
                    .as_array_mut()
                    .unwrap();
                let selected = lines
                    .iter_mut()
                    .find(|line| line["id"] == second.to_string())
                    .unwrap();
                selected["connectionHoldTicks"] = serde_json::json!(cap);
            }
            let mut city = City::load(&serde_json::to_vec(&configured).unwrap()).unwrap();
            city.set_line_service(second, service(6.0, true));
            run(&mut city, 1);
            let schedule = &city.transit().lines()[&second].schedule;
            assert_eq!(
                schedule.hold_ticks, extension,
                "actual hold for selected {cap}-tick cap"
            );
            assert_eq!(schedule.connection_hold_ticks, extension);
            let stopped = city
                .transit()
                .vehicles()
                .values()
                .find(|v| v.line == second)
                .unwrap();
            assert_eq!(
                stopped.duty,
                Duty::Stopped {
                    is_serviced: true,
                    wait: 11 + extension
                }
            );
            let saved = city.save_file().unwrap();
            let mut restored = City::load(&saved).unwrap();
            assert_eq!(restored.save_file().unwrap(), saved);
            run(&mut city, 25);
            run(&mut restored, 25);
            assert_eq!(city.save_file(), restored.save_file());
            let second_line = &city.transit().lines()[&second];
            assert_eq!(second_line.schedule.hold_ticks, extension);
            assert_eq!(second_line.schedule.connection_hold_ticks, extension);
            assert_eq!(second_line.ledger.boardings, boarded);
            assert_eq!(second_line.ledger.fare_revenue, boarded * 3.0);
            assert_eq!(travelers(&city), 7.0, "no riders disappear");
            if extension > 0 {
                // Turning the option off during an allocated dwell never
                // restarts it or fabricates a new wait after save/load.
                let mut switched = City::load(&saved).unwrap();
                switched.set_connection_hold(second, 0).unwrap();
                let changed = switched.save_file().unwrap();
                let mut reopened = City::load(&changed).unwrap();
                run(&mut switched, 25);
                run(&mut reopened, 25);
                assert_eq!(switched.save_file(), reopened.save_file());
                assert_eq!(
                    switched.transit().lines()[&second]
                        .schedule
                        .connection_hold_ticks,
                    8
                );
                assert_eq!(switched.transit().lines()[&second].ledger.boardings, 7.0);
                run(&mut city, 40);
                assert_eq!(
                    city.transit().lines()[&second]
                        .ledger
                        .completed_passenger_weight,
                    7.0
                );
                assert_eq!(travelers(&city), 0.0);
            }
        }

        // A genuine in-flight train with no onward connection does not justify
        // even the maximum extra dwell. The feeder's passengers still alight.
        let mut direct: serde_json::Value = serde_json::from_slice(&base).unwrap();
        let vehicles = direct["transit"]["mobility"]["vehicles"]["vehicles"]
            .as_array_mut()
            .unwrap();
        let feeder = vehicles
            .iter_mut()
            .find(|v| v["lineId"] == first.to_string())
            .unwrap();
        let rider = feeder["onboard"]
            .as_array_mut()
            .unwrap()
            .first_mut()
            .unwrap();
        rider["transferLegs"] = serde_json::json!([]);
        rider["destinationRoadNodeId"] = serde_json::json!("n:9,9");
        let mut city = City::load(&serde_json::to_vec(&direct).unwrap()).unwrap();
        city.set_connection_hold(second, 20).unwrap();
        city.set_line_service(second, service(6.0, true));
        run(&mut city, 26);
        assert_eq!(
            city.transit().lines()[&second]
                .schedule
                .connection_hold_ticks,
            0
        );
        assert_eq!(city.transit().lines()[&second].ledger.boardings, 0.0);
        assert_eq!(
            city.transit().lines()[&first]
                .ledger
                .completed_passenger_weight,
            7.0
        );
        assert_eq!(travelers(&city), 0.0);

        // An inbound run that has been disabled before this tick is not a
        // live feeder even if its last saved duty is still Tunnel.
        let mut cancelled = City::load(&base).unwrap();
        cancelled.set_connection_hold(second, 20).unwrap();
        cancelled.set_line_service(first, service(4.0, false));
        cancelled.set_line_service(second, service(6.0, true));
        run(&mut cancelled, 1);
        assert_eq!(
            cancelled.transit().lines()[&second]
                .schedule
                .connection_hold_ticks,
            0
        );
        assert_eq!(cancelled.transit().lines()[&first].ledger.fare_revenue, 0.0);
        assert_eq!(travelers(&cancelled), 7.0);
    }

    #[test]
    fn timed_metro_connection_refuses_invalid_caps_and_surface_modes() {
        let (mut city, stops) = town(StopKind::SurfaceStop, 2);
        let bus = line(&mut city, TransitMode::Bus, &stops);
        let before = city.save_file().unwrap();
        assert!(city.set_connection_hold(bus, 10).is_err());
        assert!(city.set_connection_hold(bus, 7).is_err());
        assert_eq!(city.save_file().unwrap(), before);
        let (mut city, stops) = town(StopKind::MetroStation, 2);
        let metro = line(&mut city, TransitMode::Metro, &stops);
        let before = city.save_file().unwrap();
        assert!(city.set_connection_hold(metro, 7).is_err());
        assert_eq!(city.save_file().unwrap(), before);
        assert!(city.set_connection_hold(metro, 20).is_ok());
        assert_eq!(city.transit().lines()[&metro].connection_hold_ticks, 20);
        assert!(city.set_connection_hold(metro, 0).is_ok());
        assert_eq!(city.save_file().unwrap(), before);
    }

    #[test]
    fn timed_metro_connection_save_refuses_invalid_caps_and_surface_modes() {
        for (kind, mode, cap) in [
            (StopKind::SurfaceStop, TransitMode::Bus, 10),
            (StopKind::MetroStation, TransitMode::Metro, 7),
        ] {
            let (mut city, stops) = town(kind, 2);
            let number = line(&mut city, mode, &stops);
            let before = city.save_file().unwrap();
            let mut configured: serde_json::Value = serde_json::from_slice(&before).unwrap();
            let lines = configured["transit"]["network"]["lines"]
                .as_array_mut()
                .unwrap();
            let selected = lines
                .iter_mut()
                .find(|line| line["id"] == number.to_string())
                .unwrap();
            selected["connectionHoldTicks"] = serde_json::json!(cap);
            assert_eq!(
                City::load(&serde_json::to_vec(&configured).unwrap()).err(),
                Some(super::super::CityError::Damaged("transit")),
                "invalid {mode:?} connection hold {cap} must not be ignored"
            );
            assert_eq!(city.save_file().unwrap(), before);
        }
    }

    #[test]
    fn timed_metro_connection_save_refuses_impossible_hold_subset() {
        let (mut city, stops) = town(StopKind::MetroStation, 2);
        let number = line(&mut city, TransitMode::Metro, &stops);
        let mut saved: serde_json::Value =
            serde_json::from_slice(&city.save_file().unwrap()).unwrap();
        let schedules = saved["transitFleet"]["schedules"].as_array_mut().unwrap();
        let selected = schedules
            .iter_mut()
            .find(|s| s["lineId"] == number.to_string())
            .unwrap();
        assert_eq!(selected["holdTicks"], 0);
        selected["connectionHoldTicks"] = serde_json::json!(1);
        assert_eq!(
            City::load(&serde_json::to_vec(&saved).unwrap()).err(),
            Some(super::super::CityError::Damaged("transit"))
        );
    }

    #[test]
    fn integrated_fares_connects_real_rides_and_preserves_saved_entitlement() {
        use crate::roads::RoadKind;
        use crate::transit::{Cohort, Leg};
        use prism_domain::transit::Direction;
        use prism_world::{terrain_generator::Preset, world::World};

        let world = World::generate(86389, 40, 24, 30.0, Preset::Plain).unwrap();
        let mut city = City::found(&world, 300_000.0).unwrap();
        let road: Vec<_> = (3..=30).map(|x| (f64::from(x), 9.0)).collect();
        city.build_road(&road, RoadKind::Local).unwrap();
        for x in [5.0, 9.0, 13.0, 17.0] {
            city.place_stop(StopKind::MetroStation, x, 8.0).unwrap();
        }
        let stops: Vec<_> = city.transit().stops().keys().copied().collect();
        let [a, b, c, d] = [stops[0], stops[1], stops[2], stops[3]];
        let first = line(&mut city, TransitMode::Metro, &[a, b]);
        let second = line(&mut city, TransitMode::Metro, &[b, c]);
        let third = line(&mut city, TransitMode::Metro, &[c, d]);
        // Three services at three units each require more than the six regional
        // contract vehicles. Build a genuine rail yard rather than assume infinite
        // fleets. Its eight owned slots plus six contract units support all nine.
        city.place_depot(DepotKind::RailYard, 20.0, 8.0).unwrap();
        for (route, fare) in [(first, 0.0), (second, 6.0), (third, 8.0)] {
            city.dig_tunnels(route).unwrap();
            city.set_line_service(
                route,
                LineService {
                    headway: 20.0,
                    fare,
                    fleet: 3.0,
                    is_enabled: true,
                },
            );
        }
        let full = city.journey_between_stops([a, d], false).unwrap();
        assert_eq!(full.fare, 14.0);
        assert_eq!(full.rides.len(), 3);
        let initial = city.save_file().unwrap();
        let old = City::load(&initial).unwrap();
        assert_eq!(old.save_file().unwrap(), initial);
        city.set_integrated_fares(true);
        let offered = city.journey_between_stops([a, d], false).unwrap();
        assert_eq!(offered.fare, 7.0);
        assert_eq!(offered.rides, full.rides);

        let leg = |line, boarding, alighting| Leg {
            line,
            boarding,
            alighting,
            direction: Direction::Forward,
        };
        let target = city.transit().stops()[&d].cell;
        let end = city
            .world
            .terrain()
            .grid
            .sides(target)
            .find(|&cell| city.network().junction_at(cell).is_some())
            .unwrap();
        assert!(city.transit_mut().queue(Cohort {
            name: "connection-test".into(),
            trip: "test".into(),
            weight: 7.0,
            leg: leg(first, a, b),
            transfers: vec![leg(second, b, c), leg(third, c, d)],
            destination: end,
            waiting_since: 0,
            paid: None,
            transfer_since: None,
        }));
        assert_eq!(travelers(&city), 7.0);
        let mut restored = None;
        for _ in 0..250 {
            city.step().unwrap();
            if restored.is_none()
                && city
                    .transit()
                    .queues()
                    .list()
                    .iter()
                    .flat_map(|q| &q.cohorts)
                    .any(|cohort| cohort.transfer_since.is_some())
            {
                restored = Some(City::load(&city.save_file().unwrap()).unwrap());
            } else if let Some(loaded) = &mut restored {
                loaded.step().unwrap();
            }
        }
        let loaded = restored.expect("saved a real pending transfer entitlement");
        assert_eq!(city.save_file(), loaded.save_file());
        assert_eq!(travelers(&city), 0.0);
        assert_eq!(city.transit().lines()[&first].ledger.fare_revenue, 0.0);
        assert_eq!(city.transit().lines()[&second].ledger.fare_revenue, 21.0);
        for route in [first, second, third] {
            let ledger = &city.transit().lines()[&route].ledger;
            assert!(
                ledger.dispatched_runs > 0,
                "fixture must dispatch every service"
            );
            assert_eq!(
                ledger.boardings, 7.0,
                "each rider boards each real leg once"
            );
        }
        assert_eq!(city.transit().lines()[&third].ledger.fare_revenue, 28.0);
        assert_eq!(
            city.transit().lines()[&third]
                .ledger
                .completed_passenger_weight,
            7.0
        );
    }

    #[test]
    fn integrated_fares_route_restructure_does_not_renew_a_relocated_ride() {
        use crate::roads::RoadKind;
        use crate::transit::{Cohort, Duty, Leg};
        use prism_domain::transit::Direction;
        use prism_world::{terrain_generator::Preset, world::World};

        let world = World::generate(86390, 40, 24, 30.0, Preset::Plain).unwrap();
        let mut city = City::found(&world, 300_000.0).unwrap();
        let road: Vec<_> = (3..=30).map(|x| (f64::from(x), 9.0)).collect();
        city.build_road(&road, RoadKind::Local).unwrap();
        for x in [5.0, 9.0, 13.0, 17.0] {
            city.place_stop(StopKind::MetroStation, x, 8.0).unwrap();
        }
        let stops: Vec<_> = city.transit().stops().keys().copied().collect();
        let [a, b, c, d] = [stops[0], stops[1], stops[2], stops[3]];
        let first = line(&mut city, TransitMode::Metro, &[a, b, c]);
        let second = line(&mut city, TransitMode::Metro, &[c, d]);
        city.dig_tunnels(first).unwrap();
        city.dig_tunnels(second).unwrap();
        let service = |fare, enabled| LineService {
            headway: 20.0,
            fare,
            fleet: 3.0,
            is_enabled: enabled,
        };
        city.set_line_service(first, service(4.0, true));
        city.set_line_service(second, service(6.0, false));
        city.set_integrated_fares(true);
        let leg = |line, boarding, alighting| Leg {
            line,
            boarding,
            alighting,
            direction: Direction::Forward,
        };
        let target = city.transit().stops()[&d].cell;
        let end = city
            .world
            .terrain()
            .grid
            .sides(target)
            .find(|&cell| city.network().junction_at(cell).is_some())
            .unwrap();
        for (name, weight, since) in [("prior", 3.0, Some(0)), ("new", 4.0, None)] {
            assert!(city.transit_mut().queue(Cohort {
                name: name.into(),
                trip: name.into(),
                weight,
                leg: leg(first, a, c),
                transfers: vec![leg(second, c, d)],
                destination: end,
                waiting_since: 0,
                paid: None,
                transfer_since: since,
            }));
        }

        // The first vehicle has genuinely boarded and entered the A-B tunnel but
        // has not got to B. Removing B causes the existing route editor to relocate
        // that in-flight vehicle to C, the first surviving stop ahead.
        for _ in 0..25 {
            city.step().unwrap();
            if city.transit().vehicles().values().any(|v| {
                v.line == first && matches!(v.duty, Duty::Tunnel(_)) && v.onboard.len() == 2
            }) {
                break;
            }
        }
        assert!(city.tick < 25);
        assert!(city.transit().vehicles().values().any(|v| {
            v.line == first && matches!(v.duty, Duty::Tunnel(_)) && v.onboard.len() == 2
        }));
        assert_eq!(travelers(&city), 7.0);
        assert_eq!(city.transit().lines()[&first].ledger.fare_revenue, 22.0);
        city.set_line_stops(first, &[a, c]).unwrap();
        assert_eq!(travelers(&city), 7.0);
        let queued = city
            .transit()
            .queues()
            .list()
            .iter()
            .flat_map(|q| &q.cohorts)
            .collect::<Vec<_>>();
        assert_eq!(queued.len(), 2);
        let prior = queued.iter().find(|q| q.name == "prior").unwrap();
        let new = queued.iter().find(|q| q.name == "new").unwrap();
        assert_eq!(prior.transfer_since, Some(0));
        assert_eq!(new.transfer_since, None);
        assert!(
            queued
                .iter()
                .all(|q| q.leg.line == second && q.paid.is_none())
        );
        assert_eq!(city.transit().lines()[&first].ledger.fare_revenue, 22.0);
        assert_eq!(city.transit().lines()[&second].ledger.fare_revenue, 0.0);

        let after_edit = city.save_file().unwrap();
        let mut loaded = City::load(&after_edit).unwrap();
        assert_eq!(loaded.save_file().unwrap(), after_edit);
        city.set_line_service(second, service(6.0, true));
        loaded.set_line_service(second, service(6.0, true));
        run(&mut city, 80);
        run(&mut loaded, 80);
        assert_eq!(city.save_file(), loaded.save_file());
        assert_eq!(travelers(&city), 0.0);
        assert_eq!(city.transit().lines()[&first].ledger.fare_revenue, 22.0);
        assert_eq!(city.transit().lines()[&second].ledger.fare_revenue, 33.0);
        assert_eq!(
            city.transit().lines()[&second]
                .ledger
                .completed_passenger_weight,
            7.0
        );
    }

    #[test]
    fn integrated_fares_worker_count_preserves_routes_and_live_charges() {
        use crate::ecs::Workers;
        use crate::roads::RoadKind;
        use crate::routes::Board;
        use crate::transit::{Cohort, Leg};
        use prism_domain::transit::Direction;
        use prism_world::{terrain_generator::Preset, world::World};

        let world = World::generate(86391, 40, 24, 30.0, Preset::Plain).unwrap();
        let mut city = City::found(&world, 300_000.0).unwrap();
        let road: Vec<_> = (3..=30).map(|x| (f64::from(x), 9.0)).collect();
        city.build_road(&road, RoadKind::Local).unwrap();
        for x in [5.0, 9.0, 13.0, 17.0] {
            city.place_stop(StopKind::MetroStation, x, 8.0).unwrap();
        }
        let stops: Vec<_> = city.transit().stops().keys().copied().collect();
        let [a, b, c, d] = [stops[0], stops[1], stops[2], stops[3]];
        let first = line(&mut city, TransitMode::Metro, &[a, b, c]);
        let second = line(&mut city, TransitMode::Metro, &[c, d]);
        for (route, fare) in [(first, 4.0), (second, 6.0)] {
            city.dig_tunnels(route).unwrap();
            city.set_line_service(
                route,
                LineService {
                    headway: 20.0,
                    fare,
                    fleet: 3.0,
                    is_enabled: true,
                },
            );
        }
        let cell = |stop| city.transit().stops()[&stop].cell;
        let road_cell = |stop| {
            city.world
                .terrain()
                .grid
                .sides(cell(stop))
                .find(|&side| city.network().junction_at(side).is_some())
                .unwrap()
        };
        let end = road_cell(d);
        let endpoints = [road_cell(a), end].map(|it| city.network().junction_at(it).unwrap());
        let saved = city.save_file().unwrap();
        for enabled in [false, true] {
            let mut serial = City::load(&saved).unwrap();
            let mut parallel = City::load(&saved).unwrap();
            serial.set_integrated_fares(enabled);
            parallel.set_integrated_fares(enabled);
            serial.set_workers(Workers::threads(1));
            parallel.set_workers(Workers::threads(4));

            // Forward and reverse plans exercise the direction index from the
            // ordered parallel ride construction, with and without the fare phase.
            for (from, to, expected) in [
                (a, d, if enabled { 7.0 } else { 10.0 }),
                (d, a, if enabled { 8.0 } else { 10.0 }),
            ] {
                let one = serial.journey_between_stops([from, to], false).unwrap();
                let many = parallel.journey_between_stops([from, to], false).unwrap();
                assert_eq!(one, many);
                assert_eq!(one.rides.len(), 2);
                assert_eq!(one.fare, expected);
                let direction = if from == a {
                    Direction::Forward
                } else {
                    Direction::Reverse
                };
                assert!(one.rides.iter().all(|leg| leg.direction == direction));
            }

            // Compare parallel walking connector assembly as well as direct stops.
            let read = |workers: &Workers| {
                let transit = serial.transit();
                let streets = serial.streets();
                let terrain = serial.world.terrain();
                let map = TransitMap::of(workers, transit, &streets, terrain)
                    .with_walks(workers, transit, &streets, terrain);
                [false, true]
                    .map(|gentle| map.plan(&mut Board::default(), transit, endpoints, gentle))
            };
            assert_eq!(read(&Workers::threads(1)), read(&Workers::threads(4)));

            let leg = |line, boarding, alighting| Leg {
                line,
                boarding,
                alighting,
                direction: Direction::Forward,
            };
            for city in [&mut serial, &mut parallel] {
                assert!(city.transit_mut().queue(Cohort {
                    name: "worker-parity".into(),
                    trip: "worker-trip".into(),
                    weight: 7.0,
                    leg: leg(first, a, c),
                    transfers: vec![leg(second, c, d)],
                    destination: end,
                    waiting_since: 0,
                    paid: None,
                    transfer_since: None,
                }));
                run(city, 150);
                assert_eq!(travelers(city), 0.0);
                assert_eq!(city.transit().lines()[&first].ledger.fare_revenue, 28.0);
                assert_eq!(
                    city.transit().lines()[&second].ledger.fare_revenue,
                    if enabled { 21.0 } else { 42.0 }
                );
                assert_eq!(
                    city.transit().lines()[&second]
                        .ledger
                        .completed_passenger_weight,
                    7.0
                );
            }
            assert_eq!(
                serial.save_file(),
                parallel.save_file(),
                "worker count cannot change fare or city state"
            );
        }
    }

    #[test]
    fn integrated_fares_persists_with_rental_covenant_and_social_tariff() {
        use crate::tariffs::SocialTariff;
        use crate::transit::{Cohort, Leg};
        use prism_domain::transit::Direction;

        let (mut city, stops) = town(StopKind::MetroStation, 3);
        let [a, b, c] = [stops[0], stops[1], stops[2]];
        let first = line(&mut city, TransitMode::Metro, &[a, b]);
        let second = line(&mut city, TransitMode::Metro, &[b, c]);
        city.dig_tunnels(first).unwrap();
        city.dig_tunnels(second).unwrap();
        let service = |fare, enabled| LineService {
            headway: 20.0,
            fare,
            fleet: 3.0,
            is_enabled: enabled,
        };
        city.set_line_service(first, service(4.0, true));
        city.set_line_service(second, service(6.0, false));
        city.set_integrated_fares(true);
        city.set_social_tariff(SocialTariff::Half);

        let leg = |line, boarding, alighting| Leg {
            line,
            boarding,
            alighting,
            direction: Direction::Forward,
        };
        let target = city.transit().stops()[&c].cell;
        let end = city
            .world
            .terrain()
            .grid
            .sides(target)
            .find(|&cell| city.network().junction_at(cell).is_some())
            .unwrap();
        let tick = city.tick;
        assert!(city.transit_mut().queue(Cohort {
            name: "combined-policies".into(),
            trip: "combined-policies".into(),
            weight: 7.0,
            leg: leg(first, a, b),
            transfers: vec![leg(second, b, c)],
            destination: end,
            waiting_since: tick,
            paid: None,
            transfer_since: None,
        }));
        let pending = |city: &City| {
            city.transit()
                .queues()
                .list()
                .iter()
                .flat_map(|q| &q.cohorts)
                .find(|q| q.name == "combined-policies" && q.leg.line == second)
                .and_then(|q| q.transfer_since)
        };
        for _ in 0..250 {
            if pending(&city).is_some() {
                break;
            }
            city.step().unwrap();
        }
        let since = pending(&city).expect("a real completed first ride");
        assert!(city.tick - since <= 30);
        let (cell, quote) = city
            .households()
            .at_home()
            .find_map(|(home, _)| {
                let cell = home.address.cell;
                city.rent_covenant_quote(cell)
                    .ok()
                    .map(|quote| (cell, quote))
            })
            .expect("Living City has an occupied private rental");
        city.apply_rent_covenant(
            cell,
            quote.identity,
            quote.gross_cents,
            quote.first_bill,
            12,
        )
        .unwrap();
        let covenant = city.rent_covenant_at(cell).unwrap();
        let saved = city.save_file().unwrap();
        let mut restored = City::load(&saved).unwrap();
        assert_eq!(restored.save_file().unwrap(), saved);
        assert_eq!(pending(&restored), Some(since));
        assert!(restored.transit().integrated_fares());
        assert_eq!(restored.rent_covenant_at(cell), Some(covenant));
        assert_eq!(restored.social_tariff(), SocialTariff::Half);
        // Changing either unrelated policy cannot revoke or recreate the ticket.
        restored.set_social_tariff(SocialTariff::Free);
        assert_eq!(pending(&restored), Some(since));
        assert_eq!(restored.rent_covenant_at(cell), Some(covenant));
        restored.set_integrated_fares(false);
        assert_eq!(pending(&restored), None);
        assert_eq!(restored.social_tariff(), SocialTariff::Free);
        assert_eq!(restored.rent_covenant_at(cell), Some(covenant));
    }

    #[test]
    fn integrated_fares_never_manufactures_a_zero_distance_ticket() {
        let (mut city, stops) = town(StopKind::MetroStation, 3);
        let [a, b, c] = [stops[0], stops[1], stops[2]];
        let free = line(&mut city, TransitMode::Metro, &[a, b]);
        let direct = line(&mut city, TransitMode::Metro, &[a, c]);
        for (route, fare) in [(free, 0.0), (direct, 20.0)] {
            city.dig_tunnels(route).unwrap();
            city.set_line_service(
                route,
                LineService {
                    headway: 20.0,
                    fare,
                    fleet: 3.0,
                    is_enabled: true,
                },
            );
        }
        city.set_integrated_fares(true);
        let journey = city.journey_between_stops([a, c], false).unwrap();
        assert_eq!(journey.rides.len(), 1);
        assert_eq!(journey.rides[0].line, direct);
        assert_eq!(journey.fare, 20.0);
        assert!(journey.rides.iter().all(|it| it.boarding != it.alighting));
    }

    #[test]
    fn integrated_fares_validates_saved_clock_and_does_not_revive_disabled_tickets() {
        let (mut city, stops) = town(StopKind::SurfaceStop, 2);
        let bus = line(&mut city, TransitMode::Bus, &stops);
        passengers(&mut city, bus, [stops[0], stops[1]], 7.0);
        let plain = city.save_file().unwrap();
        let mut save: serde_json::Value = serde_json::from_slice(&plain).unwrap();
        let queues = save["transit"]["mobility"]["passengers"]["queues"]
            .as_array_mut()
            .unwrap();
        let queue = queues
            .iter_mut()
            .flat_map(|q| q["cohorts"].as_array_mut().unwrap())
            .find(|c| c["id"] == "test:7")
            .unwrap();
        queue["transferSince"] = serde_json::json!(city.tick);
        assert_eq!(
            City::load(&serde_json::to_vec(&save).unwrap()).err(),
            Some(super::super::CityError::Damaged("transit")),
            "off policy cannot hold a live entitlement"
        );
        save["transit"]["network"]["integratedFares"] = serde_json::json!(true);
        let mut restored = City::load(&serde_json::to_vec(&save).unwrap()).unwrap();
        assert!(restored.transit().integrated_fares());
        assert!(
            restored
                .transit()
                .queues()
                .list()
                .iter()
                .flat_map(|q| &q.cohorts)
                .any(|c| c.name == "test:7" && c.transfer_since == Some(city.tick))
        );
        let queues = save["transit"]["mobility"]["passengers"]["queues"]
            .as_array_mut()
            .unwrap();
        let queue = queues
            .iter_mut()
            .flat_map(|q| q["cohorts"].as_array_mut().unwrap())
            .find(|c| c["id"] == "test:7")
            .unwrap();
        queue["transferSince"] = serde_json::json!(city.tick + 1);
        assert_eq!(
            City::load(&serde_json::to_vec(&save).unwrap()).err(),
            Some(super::super::CityError::Damaged("transit"))
        );
        restored.set_integrated_fares(false);
        restored.set_integrated_fares(true);
        assert!(
            restored
                .transit()
                .queues()
                .list()
                .iter()
                .flat_map(|q| &q.cohorts)
                .all(|c| c.transfer_since.is_none())
        );
    }

    #[test]
    fn station_interior_blocks_step_free_boarding_and_alighting_but_not_through_rides() {
        let (mut city, stops) = town(StopKind::MetroStation, 3);
        let metro = line(&mut city, TransitMode::Metro, &stops);
        city.dig_tunnels(metro).unwrap();
        let [a, b, c] = [stops[0], stops[1], stops[2]];
        assert!(city.journey_between_stops([a, b], true).is_some());
        assert!(city.journey_between_stops([b, c], true).is_some());

        for condition in ["stairsOnly", "liftOffline"] {
            let mut save: serde_json::Value =
                serde_json::from_slice(&city.save_file().unwrap()).unwrap();
            let saved_stops = save["transit"]["network"]["stops"].as_array_mut().unwrap();
            let stop = saved_stops
                .iter_mut()
                .find(|stop| stop["id"].as_str() == Some(b.to_string().as_str()))
                .unwrap();
            stop["interiorAccess"] = serde_json::json!(condition);
            let blocked = City::load(&serde_json::to_vec(&save).unwrap())
                .ok()
                .unwrap();
            assert!(blocked.journey_between_stops([a, b], false).is_some());
            assert!(blocked.journey_between_stops([b, c], false).is_some());
            assert!(
                blocked.journey_between_stops([a, b], true).is_none(),
                "{condition} still allows alighting from the platform"
            );
            assert!(
                blocked.journey_between_stops([b, c], true).is_none(),
                "{condition} still allows boarding onto the platform"
            );
            assert!(blocked.journey_between_stops([a, c], true).is_some());
        }
    }

    #[test]
    fn station_interior_routes_around_a_barred_platform_transfer() {
        let (mut city, stops) = town(StopKind::MetroStation, 3);
        let [a, b, c] = [stops[0], stops[1], stops[2]];
        let a_line = line(&mut city, TransitMode::Metro, &[a, b]);
        let c_line = line(&mut city, TransitMode::Metro, &[b, c]);
        city.dig_tunnels(a_line).unwrap();
        city.dig_tunnels(c_line).unwrap();
        assert_eq!(
            city.journey_between_stops([a, c], true)
                .unwrap()
                .rides
                .len(),
            2
        );
        assert_eq!(
            city.set_station_interior(b, StationInteriorEdit::MarkStairs),
            Ok(0.0)
        );
        let inaccessible = city.journey_between_stops([a, c], false).unwrap();
        assert_eq!(inaccessible.rides.len(), 2);
        assert!(inaccessible.blocks_step_free);
        assert!(city.journey_between_stops([a, c], true).is_none());
        city.set_station_interior(b, StationInteriorEdit::InstallLift)
            .unwrap();
        let accessible = city.journey_between_stops([a, c], true).unwrap();
        assert_eq!(accessible.rides, inaccessible.rides);
        assert_eq!(accessible.fare, inaccessible.fare);
        assert!(!accessible.blocks_step_free);
    }

    #[test]
    fn station_interior_lift_edit_validates_and_only_charges_once() {
        use StationInteriorEdit::{InstallLift, InterruptLift, MarkStairs, RestoreLift};
        let (mut city, stops) = town(StopKind::MetroStation, 1);
        let stop = stops[0];
        let cost = station_lift_price();
        let initial = city.save_file().unwrap();
        let initial_entries = city.journal().entries().len();
        assert_eq!(
            city.set_station_interior(stop, InstallLift),
            Err(StationInteriorRefusal::WrongCondition)
        );
        assert_eq!(city.save_file().unwrap(), initial);
        assert_eq!(city.journal().entries().len(), initial_entries);
        assert_eq!(city.set_station_interior(stop, MarkStairs), Ok(0.0));
        let assessed = city.save_file().unwrap();
        let mut poor = City::load(&assessed).unwrap();
        let cash = poor.treasury.balance();
        poor.treasury
            .try_debit(cash, "Test removes funds".into())
            .unwrap();
        let no_funds = poor.save_file().unwrap();
        assert_eq!(
            poor.set_station_interior(stop, InstallLift),
            Err(StationInteriorRefusal::InsufficientFunds { cost })
        );
        assert_eq!(poor.save_file().unwrap(), no_funds);
        assert_eq!(poor.journal().entries().len(), 0);

        let cash = city.treasury.balance();
        let first = city.journal().entries().len();
        assert_eq!(city.set_station_interior(stop, InstallLift), Ok(cost));
        assert_eq!(city.treasury.balance(), cash - cost);
        let installed = city.save_file().unwrap();
        assert_eq!(
            city.set_station_interior(stop, InstallLift),
            Err(StationInteriorRefusal::WrongCondition)
        );
        assert_eq!(city.save_file().unwrap(), installed);
        assert_eq!(city.set_station_interior(stop, InterruptLift), Ok(0.0));
        assert_eq!(city.set_station_interior(stop, RestoreLift), Ok(0.0));
        assert_eq!(city.treasury.balance(), cash - cost);
        let mut replay = City::load(&assessed).unwrap();
        assert_eq!(city.journal().entries()[first..].len(), 3);
        for entry in &city.journal().entries()[first..] {
            assert!(replay.redo(&entry.edit));
        }
        assert_eq!(replay.save_file(), city.save_file());
    }

    #[test]
    fn station_interior_outage_keeps_previously_queued_passengers_through_reload() {
        use crate::roads::RoadKind;
        use StationInteriorEdit::{InstallLift, InterruptLift, MarkStairs};
        use prism_world::{terrain_generator::Preset, world::World};

        // Use a genuinely empty city and a short, straight metro route. The living
        // town includes real riders already and creates new trips during these ticks,
        // so its total passenger weight cannot represent just our seven test riders.
        let world = World::generate(82913, 40, 24, 30.0, Preset::Plain).unwrap();
        let mut city = City::found(&world, 200_000.0).unwrap();
        let road: Vec<_> = (3..=30).map(|x| (f64::from(x), 9.0)).collect();
        city.build_road(&road, RoadKind::Local).unwrap();
        for x in [5.0, 15.0] {
            city.place_stop(StopKind::MetroStation, x, 8.0).unwrap();
        }
        let stops: Vec<_> = city.transit().stops().keys().copied().collect();
        let [a, b] = [stops[0], stops[1]];
        assert_eq!(travelers(&city), 0.0);
        let metro = line(&mut city, TransitMode::Metro, &stops);
        city.dig_tunnels(metro).unwrap();
        city.set_station_interior(a, MarkStairs).unwrap();
        city.set_station_interior(a, InstallLift).unwrap();
        passengers(&mut city, metro, [a, b], 7.0);
        let before = city.saved_transit().passengers;
        assert_eq!(travelers(&city), 7.0);
        city.set_station_interior(a, InterruptLift).unwrap();
        assert!(city.journey_between_stops([a, b], true).is_none());
        assert_eq!(city.saved_transit().passengers, before);
        let mut loaded = City::load(&city.save_file().unwrap()).unwrap();
        assert_eq!(loaded.saved_transit().passengers, before);
        assert!(loaded.journey_between_stops([a, b], true).is_none());

        run(&mut city, 75);
        run(&mut loaded, 75);
        let ledger = &city.transit().lines()[&metro].ledger;
        assert_eq!(ledger.boardings, 7.0);
        assert_eq!(ledger.completed_passenger_weight, 7.0);
        assert_eq!(ledger.fare_revenue, 14.0);
        assert_eq!(travelers(&city), 0.0);
        assert_eq!(city.save_file(), loaded.save_file());
    }

    #[test]
    fn station_interior_old_save_stays_exact_and_contradictory_profiles_are_refused() {
        let (mut city, stops) = town(StopKind::SurfaceStop, 1);
        assert_eq!(
            city.set_station_interior(stops[0], StationInteriorEdit::MarkStairs),
            Err(StationInteriorRefusal::NoStation)
        );
        let stop_id = stops[0].to_string();
        let saved = city.save_file().unwrap();
        let plain: serde_json::Value = serde_json::from_slice(&saved).unwrap();
        let loaded = City::load(&saved).unwrap();
        assert_eq!(saved, loaded.save_file().unwrap());
        for bad in [
            serde_json::json!("liftOperating"),
            serde_json::json!("liftUninstalled"),
            serde_json::json!({"operating": true}),
        ] {
            let mut edited = plain.clone();
            let stop = edited["transit"]["network"]["stops"]
                .as_array_mut()
                .unwrap()
                .iter_mut()
                .find(|stop| stop["id"] == stop_id)
                .unwrap();
            assert!(stop.get("interiorAccess").is_none());
            stop["interiorAccess"] = bad;
            assert!(City::load(&serde_json::to_vec(&edited).unwrap()).is_err());
        }
        let (city, stops) = town(StopKind::MetroStation, 1);
        let metro_id = stops[0].to_string();
        let mut edited: serde_json::Value =
            serde_json::from_slice(&city.save_file().unwrap()).unwrap();
        let metro = edited["transit"]["network"]["stops"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .find(|stop| stop["id"] == metro_id)
            .unwrap();
        metro["interiorAccess"] = serde_json::json!("liftUninstalled");
        assert!(City::load(&serde_json::to_vec(&edited).unwrap()).is_err());
    }

    #[test]
    fn tunnels_in_saves_lead_between_stations() {
        let (mut city, stops) = town(StopKind::MetroStation, 2);
        let metro = line(&mut city, TransitMode::Metro, &stops);
        let save: serde_json::Value = serde_json::from_slice(&city.save_file().unwrap()).unwrap();
        let load = |tunnels: Option<serde_json::Value>| {
            let mut save = save.clone();
            let network = save["transit"]["network"].as_object_mut().unwrap();
            assert_eq!(network.remove("tunnels"), Some(serde_json::json!([])));
            if let Some(tunnels) = tunnels {
                network.insert("tunnels".into(), tunnels);
            }
            City::load(&serde_json::to_vec(&save).unwrap()).ok()
        };
        let [a, b, bus] = [
            stops[0].to_string(),
            stops[1].to_string(),
            "transit-stop:1".to_owned(),
        ];
        // Nobody had to dig when older saves were made.
        assert!(load(None).unwrap().transit().has_tunnels(metro));
        let dug = load(Some(serde_json::json!([[a, b]]))).unwrap();
        assert!(dug.transit().has_tunnels(metro));
        for bad in [
            serde_json::json!([[b, a]]),
            serde_json::json!([[a, a]]),
            serde_json::json!([[a, b], [a, b]]),
            serde_json::json!([[bus, b]]),
            serde_json::json!([[a, "transit-stop:99"]]),
        ] {
            assert!(load(Some(bad.clone())).is_none(), "{bad}");
        }
    }
}
