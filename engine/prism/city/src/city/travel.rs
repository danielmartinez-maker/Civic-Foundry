//! How people get around in the city, from `SimulationCoreBase.ts` and
//! `LegacySimulationCoreBase.ts`.

use std::collections::VecDeque;

use prism_domain::travel::SavedTravel;

use super::{City, Streets, add_loads, sites};
use crate::travel::{Demand, People, Places, Scene, StreetJourney, Travel, TravelReport};
use crate::zones::ZoneKind;

impl City {
    /// Moves the clock to a tick, then works out how long streets take with everyone who
    /// is on them now. `delays` has the ticks that crashes and road works add on each
    /// carriageway, which are infinite where it is closed. Goes before anyone moves.
    /// Returns whether there is one delay for each, and none is negative.
    pub fn follow_traffic(&mut self, tick: u64, delays: &[f64]) -> bool {
        let is_valid =
            delays.len() == self.street_delays.len() && delays.iter().all(|&delay| delay >= 0.0);
        if is_valid {
            self.tick = tick;
            self.street_delays = delays.to_vec();
            // The order matters for the sums.
            let mut loads = self.field_services.responders.loads(&self.network);
            add_loads(&mut loads, &self.transit.loads(&self.network));
            add_loads(&mut loads, &self.economy.loads(&self.network));
            self.traffic.refresh(&self.network, &loads);
            self.street_costs = self.crowded(|free, now, delay| f64::max(free, now) + delay);
        }
        is_valid
    }

    /// Something about each carriageway from the ticks it takes when it is empty, and
    /// now, and the delay on it.
    pub(super) fn crowded(&self, cost: impl Fn(f64, f64, f64) -> f64) -> Vec<f64> {
        let ways = self.traffic.streets().iter().zip(&self.street_delays);
        ways.enumerate()
            .map(|(way, (street, &delay))| {
                let free = self.network.road_kind(way).free_flow_ticks();
                cost(free, street.ticks, delay)
            })
            .collect()
    }

    /// Moves the clock to a tick, then runs transit, and lets people travel every hundred
    /// ticks.
    pub fn step_travel(&mut self, tick: u64) {
        self.step_transit(tick);
        self.travel.advance(tick);
        if Travel::is_due(tick) {
            self.send_travelers();
        }
        self.travel_report = self.travel.report(&self.transit, |_| true);
    }

    fn send_travelers(&mut self) {
        // As far as cars go, the game adds up the ticks in another way.
        let car_costs = self.crowded(|free, now, delay| free + f64::max(0.0, now - free) + delay);
        let sites = sites(&self.buildings, self.world.terrain().grid.width);
        let cells = |is_wanted: fn(ZoneKind) -> bool| {
            let sites = sites.iter();
            let sites = sites.filter(|site| is_wanted(site.definition.zone));
            sites.map(|site| site.cell).collect()
        };
        let places = Places {
            homes: cells(|zone| zone == ZoneKind::Residential),
            workplaces: cells(|zone| zone != ZoneKind::Residential),
            shops: cells(|zone| zone == ZoneKind::Commercial),
        };
        let people = People {
            population: self.population,
            employed: self.economy.employment().employed as f64,
        };
        let terrain = self.world.terrain();
        let scene = Scene {
            streets: Streets {
                network: &self.network,
                grid: terrain.grid,
                costs: &self.street_costs,
            },
            car_costs: &car_costs,
            terrain,
            junctions: &self.junctions,
            congestion: self.congestion,
            reliability: self.travel_report.reliability,
            traffic: &mut self.traffic,
            transit: &mut self.transit,
            parking: &mut self.parking,
        };
        let demand = Demand::of(&self.residents, &self.households);
        self.travel.run(self.tick, &places, &demand, people, scene);
    }

    /// What transit cost and earned since this was last asked.
    pub fn settle_transit(&mut self) -> [f64; 2] {
        self.travel.settle_transit(&self.transit)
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
