//! How people get around in the city.

use std::collections::VecDeque;

use prism_domain::travel::SavedTravel;

use super::{City, Streets, sites};
use crate::planner::Planner;
use crate::travel::{
    Demand, Gathering, Leaving, People, Places, Scene, StreetJourney, Travel, TravelReport,
};
use crate::zones::ZoneKind;

/// How often some of those who drive cars look for a better way, which is when others leave.
const TICKS_PER_LOOK: u64 = 10;
/// The same for trucks and crews, who all look then.
const TICKS_PER_FLEET_LOOK: u64 = 20;
const FLEET_LOOKS_AT: u64 = 5;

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

    fn send_travelers(&mut self, leaving: Leaving) {
        let car_costs = self.car_costs();
        let sites = sites(&self.buildings, self.world.terrain().grid.width);
        let cells = |is_wanted: fn(ZoneKind) -> bool| {
            let sites = sites.iter();
            let sites = sites.filter(|site| is_wanted(site.definition.zone));
            sites.map(|site| site.cell).collect()
        };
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
            homes: cells(|zone| zone == ZoneKind::Residential),
            workplaces: cells(|zone| zone != ZoneKind::Residential),
            shops: cells(|zone| zone == ZoneKind::Commercial),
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
        let people = People {
            population: self.population,
            employed: self.economy.employment().employed as f64,
        };
        let terrain = self.world.terrain();
        let effects = self.obstructions.effects(&self.network, self.tick);
        let others = self.other_loads();
        let junctions = &self.junctions;
        let tolls = self.tolls.prices(&self.network);
        let planner = Planner::new(&self.network, junctions, &effects, others, self.tick);
        let mut planner = planner.with_tolls(&tolls);
        // To foresee where all cars go takes long, so that is done once for those who leave and
        // those who look for a better way. Guests take the streets as they are now, and look
        // again soon.
        if !is_for_guests {
            let look = self.tick / TICKS_PER_LOOK;
            self.traffic.divert(&mut planner, &self.network, look);
            if self.tick % TICKS_PER_FLEET_LOOK == FLEET_LOOKS_AT {
                self.economy.divert_trucks(&planner, &self.network);
                let responders = &mut self.field_services.responders;
                responders.divert(&planner, &self.network);
            }
        }
        let scene = Scene {
            groups: &self.road_groups,
            streets: Streets {
                network: &self.network,
                grid: terrain.grid,
                costs: &self.street_costs,
            },
            car_costs: &car_costs,
            planner: &mut planner,
            terrain,
            junctions: &self.junctions,
            congestion: self.traffic_report.congestion_index,
            reliability: self.travel_report.reliability,
            traffic: &mut self.traffic,
            transit: &mut self.transit,
            parking: &mut self.parking,
            tolls: &tolls,
        };
        let demand = Demand::of(&self.residents, &self.households);
        let arrived = self
            .travel
            .run((self.tick, leaving), &places, &demand, people, scene);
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
