//! Public transport in the city.

use prism_domain::transit::{DepotKind, SavedTransit, StopKind, TransitMode};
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

    /// Digs the tunnels that a metro line lacks, and pays for them. Returns the cost.
    pub(super) fn do_dig_tunnels(&mut self, line: LineNumber) -> Result<f64, TunnelRefusal> {
        let grid = self.world.terrain().grid;
        let missing = self.transit.missing_tunnels(line, &grid);
        let cost = missing.ok_or(TunnelRefusal::Nothing)?.cost;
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
        let grid = city.world.terrain().grid;
        let missing = city.transit().missing_tunnels(metro, &grid).unwrap();
        assert_eq!(missing.between.len(), 2);

        let cash = city.treasury.balance();
        assert_eq!(city.dig_tunnels(metro), Ok(missing.cost));
        assert_eq!(city.treasury.balance(), cash - missing.cost);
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
