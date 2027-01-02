//! How streets are for those who use them.

use std::collections::HashMap;

use prism_domain::obstructions::{SavedObstructions, SavedWear};

use super::{City, Streets, add_loads};
use crate::network::Network;
use crate::obstructions::{
    CrashMarker, Detour, Effect, Obstructions, Risks, WorkSite, WorksRefusal,
};
use crate::pavement::{BridgeSpanQuote, BridgeUpkeepRefusal, Pavement, Resurfacing};
use crate::storms::Storm;
use crate::travel::USUAL_MONEY_WEIGHT;

/// How much longer a street of a calm area seems to those who choose a way for a private car,
/// of what it takes when it is empty.
const CALM_DISLIKE: f64 = 2.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResurfaceRefusal {
    NoStreets,
    NotWorn,
    InsufficientFunds { cost: u32 },
}

impl City {
    /// Moves the clock to a tick, then lets everyone who is on the streets wear them down
    /// and have crashes, and works out how long streets take now. Goes before anyone
    /// moves.
    pub fn prepare_streets(&mut self, tick: u64) {
        self.tick = tick;
        let loads = self.other_loads();
        self.traffic.refresh(&self.network, &loads);
        self.junctions
            .see_streets(self.traffic.streets(), &self.network, tick);
        // Travelers of this tick read it, and a city that was just loaded has the same.
        self.traffic_report = self.traffic.report(&self.network);
        self.advance_parking(tick);

        let seed = self.world.climate().seed;
        let traffic = self.traffic.streets();
        if Pavement::is_wear_due(tick) {
            self.pavement.wear(&self.network, traffic, seed, tick);
        }
        let risks = Risks {
            network: &self.network,
            junctions: &self.junctions,
            traffic,
            pavement: &self.pavement,
            seed,
        };
        let crashes = self.obstructions.happen(&risks, tick);
        let (storm, clearing) = (
            Storm::at(self.fate(), tick),
            self.storm_crews.clearing_ticks(),
        );
        self.obstructions
            .fell_trees(&self.network, seed, tick, storm, clearing);
        self.obstructions.expire_flood(tick);
        if tick.is_multiple_of(crate::floods::TICKS_PER_ROUND) {
            let flooded = self.flooded();
            self.obstructions.drown(&self.network, tick, &flooded);
        }
        self.drop_rubble(tick);
        let effects = self.obstructions.effects(&self.network, tick);
        self.measure_streets(&effects);
        self.look_at_streets(&effects);
        drop(effects);

        self.field_services.forget_crashes(
            &self.obstructions,
            Streets {
                network: &self.network,
                grid: self.world.terrain().grid,
                costs: &self.street_costs,
            },
            &mut self.junctions,
            tick,
        );
        if crashes.is_empty() {
            return;
        }
        let sites = self.sites();
        let grid = &self.world.terrain().grid;
        for crash in crashes {
            self.field_services.report_crash(crash, &sites, grid, tick);
        }
    }

    /// What everything but cars adds to the traffic on each carriageway.
    pub(super) fn other_loads(&self) -> Vec<f64> {
        // The order matters for the sums.
        let mut loads = self.field_services.responders.loads(&self.network);
        add_loads(&mut loads, &self.transit.loads(&self.network));
        add_loads(&mut loads, &self.economy.loads(&self.network));
        loads
    }

    /// Works out how long streets take with the traffic of the last step.
    pub(super) fn measure_streets(&mut self, effects: &[Effect]) {
        self.street_ticks.clear();
        self.street_ticks
            .extend(self.traffic.streets().iter().map(|street| street.ticks));
        self.price_streets(effects);
    }

    /// Prices streets again after one was closed or opened between two measurements.
    pub(super) fn reprice_streets(&mut self) {
        let effects = self.obstructions.effects(&self.network, self.tick);
        self.price_streets(&effects);
    }

    /// What each traveler pays now at the end of each carriageway. Empty without tolls.
    pub fn toll_prices(&self) -> Vec<f64> {
        self.tolls.prices(&self.network, self.traffic.streets())
    }

    /// The least and the most that the toll point in a cell asks now.
    pub fn toll_at(&self, cell: usize) -> Option<[f64; 2]> {
        let traffic = self.traffic.streets();
        let is_there = self.tolls.is_at(cell);
        is_there.then(|| self.tolls.range_at(cell, &self.network, traffic))
    }

    /// Lets toll points ask for less on quiet streets and more on busy ones, or not.
    pub(super) fn do_let_tolls_follow_traffic(&mut self, follows: bool) {
        self.tolls.follow_traffic(follows);
    }

    /// What keeps private cars from each carriageway, in dollars: tolls, and areas that do not
    /// want through traffic. Nobody pays the latter, and it takes no time. For planners only.
    pub(super) fn car_deterrents(&self) -> Vec<f64> {
        let network = &self.network;
        let mut deterrents = self.toll_prices();
        if self.areas.list().values().any(|it| it.rules.is_calm) {
            deterrents.resize(network.carriageways().len(), 0.0);
            let is_calm = |cell: usize| self.areas.rules_at(cell).is_calm;
            for (way, deterrent) in deterrents.iter_mut().enumerate() {
                if network.ends_of(way).into_iter().all(is_calm) {
                    let ticks = CALM_DISLIKE * network.road_kind(way).free_flow_ticks();
                    *deterrent += ticks / USUAL_MONEY_WEIGHT;
                }
            }
        }
        deterrents
    }

    fn price_streets(&mut self, effects: &[Effect]) {
        let ways = self.street_ticks.iter().zip(effects).enumerate();
        self.street_costs.clear();
        self.street_costs
            .extend(ways.map(|(way, (&ticks, effect))| cost(&self.network, way, ticks, effect)));
    }

    /// Notes for saves how long streets take now.
    pub(super) fn look_at_streets(&mut self, effects: &[Effect]) {
        self.routing
            .look(&self.network, &self.street_ticks, effects);
    }

    /// How long each carriageway takes a car or bicycle, in ticks.
    pub(super) fn car_costs(&self) -> Vec<f64> {
        let effects = self.obstructions.effects(&self.network, self.tick);
        let ways = self.street_ticks.iter().zip(&effects).enumerate();
        ways.map(|(way, (&ticks, effect))| {
            if effect.is_closed() || effect.has_no_lanes {
                return f64::INFINITY;
            }
            // The game adds this up in another way than for others.
            let free = self.network.road_kind(way).free_flow_ticks();
            free + f64::max(0.0, ticks - free) + effect.delay
        })
        .collect()
    }

    /// Builds the network again for changed roads. New streets are empty at first.
    pub(super) fn rebuild_network(&mut self) {
        let known: HashMap<_, _> = (0..self.street_costs.len())
            .map(|way| {
                let known = (self.street_ticks[way], self.street_costs[way]);
                (self.network.ends_of(way), known)
            })
            .collect();
        let before: Vec<_> = (0..self.street_costs.len())
            .map(|way| self.network.ends_of(way))
            .collect();
        self.network = self.network.rebuilt(&self.roads).into();
        self.traffic.follow_streets(&before, &self.network);
        self.obstructions.follow_roads(&self.network, self.tick);
        self.pavement.follow_roads(&self.network);
        let effects = self.obstructions.effects(&self.network, self.tick);
        let ways = effects.iter().enumerate();
        let (ticks, costs): (Vec<_>, Vec<_>) = ways
            .map(|(way, effect)| {
                let known = known.get(&self.network.ends_of(way)).copied();
                known.unwrap_or_else(|| {
                    let free = self.network.road_kind(way).free_flow_ticks();
                    (free, cost(&self.network, way, free, effect))
                })
            })
            .unzip();
        (self.street_ticks, self.street_costs) = (ticks.into(), costs.into());
    }

    /// What it takes to make the streets at a cell as new. `None` if there are none.
    pub fn resurfacing(&self, cell: usize) -> Option<Resurfacing> {
        self.pavement.resurfacing(&self.network, cell)
    }

    /// Makes the streets at a cell as new and pays for it. Returns the cost.
    pub(super) fn do_resurface(&mut self, cell: usize) -> Result<u32, ResurfaceRefusal> {
        let quote = self.resurfacing(cell).ok_or(ResurfaceRefusal::NoStreets)?;
        let cost = quote.cost;
        if cost == 0 {
            return Err(ResurfaceRefusal::NotWorn);
        }
        self.treasury
            .try_debit(f64::from(cost), "road resurfacing".into())
            .map_err(|_| ResurfaceRefusal::InsufficientFunds { cost })?;
        self.pavement.resurface(cell);
        Ok(cost)
    }

    pub fn bridge_upkeep_quote(&self, cell: usize) -> Result<BridgeSpanQuote, BridgeUpkeepRefusal> {
        if cell >= self.roads.cells().len() || !self.is_bridge(cell) {
            return Err(BridgeUpkeepRefusal::NotBridge);
        }
        self.pavement
            .bridge_span(&self.network, cell, |at| self.is_bridge(at))
    }

    pub(super) fn do_resurface_bridge(
        &mut self,
        cell: usize,
        fingerprint: &str,
    ) -> Result<u32, BridgeUpkeepRefusal> {
        let quote = self.bridge_upkeep_quote(cell)?;
        if quote.fingerprint() != fingerprint {
            return Err(BridgeUpkeepRefusal::QuoteChanged);
        }
        if quote.cost == 0 {
            return Err(BridgeUpkeepRefusal::NotWorn);
        }
        self.treasury
            .try_debit(f64::from(quote.cost), "bridge pavement upkeep".into())
            .map_err(|_| BridgeUpkeepRefusal::InsufficientFunds)?;
        self.pavement.resurface_bridge_span(&quote);
        Ok(quote.cost)
    }

    /// The streets at a cell, where there can be road works.
    pub fn work_sites(&self, cell: usize) -> Vec<WorkSite> {
        self.obstructions.work_sites(&self.network, cell, self.tick)
    }

    /// Starts road works between two cells for some ticks, or stops them.
    pub(super) fn do_set_road_works(
        &mut self,
        cells: [usize; 2],
        duration: Option<f64>,
    ) -> Result<(), WorksRefusal> {
        let way = self.network.way_through(cells);
        let way = way.ok_or(WorksRefusal::NoStreet)?;
        let (network, tick) = (&self.network, self.tick);
        match duration {
            Some(ticks) => self.obstructions.start_works(network, way, tick, ticks)?,
            None => self.obstructions.stop_works(network, way, tick)?,
        }
        self.refresh_work_effects();
        Ok(())
    }

    /// A complete construction closure is admitted only when no road transit vehicle
    /// has it on an already-started route and no nonprivate vehicle occupies the link.
    /// Existing car trips retain the established diversion/drain behavior.
    pub(super) fn do_start_construction_closure(
        &mut self,
        cells: [usize; 2],
        duration: f64,
    ) -> Result<(), WorksRefusal> {
        let way = self
            .network
            .way_through(cells)
            .ok_or(WorksRefusal::NoStreet)?;
        let uses_transit = self.transit.vehicles().values().any(|vehicle| {
            let crate::transit::Duty::Driving { route, step, .. } = &vehicle.duty else {
                return false;
            };
            route.get(*step..).is_some_and(|remaining| {
                remaining
                    .windows(2)
                    .any(|link| link == cells || link == [cells[1], cells[0]])
            })
        });
        if uses_transit {
            return Err(WorksRefusal::ActiveTransitRoute);
        }
        let directions = [way, self.network.opposite(way)];
        // A truck occupies its actual link even if its recorded shipment weight is zero.
        let has_truck = self.economy.trucks().any(|truck| {
            truck
                .way(&self.network)
                .is_some_and(|here| directions.contains(&here))
        });
        if has_truck {
            return Err(WorksRefusal::Occupied);
        }
        let responder_loads = self.field_services.responders.loads(&self.network);
        if directions
            .iter()
            .any(|&direction| responder_loads[direction] > 0.0)
        {
            return Err(WorksRefusal::Occupied);
        }
        self.obstructions
            .start_complete_works(&self.network, way, self.tick, duration)?;
        self.refresh_work_effects();
        Ok(())
    }

    fn refresh_work_effects(&mut self) {
        let effects = self.obstructions.effects(&self.network, self.tick);
        self.price_streets(&effects);
        self.look_at_streets(&effects);
    }

    /// When the next road works end.
    pub fn next_works_end(&self) -> Option<u64> {
        self.obstructions.next_works_end(self.tick)
    }

    /// The ways around the street between two cells, there and back. `None` if there is
    /// no such street.
    pub fn detours(&self, cells: [usize; 2]) -> Option<[Detour; 2]> {
        let way = self.network.way_through(cells)?;
        let detours = self.obstructions.detours(&self.network, way, self.tick);
        Some(detours)
    }

    /// How much can come into the city at a cell of its border, if road works limit that.
    pub fn import_limit(&self, cell: usize, capacity: f64) -> Option<f64> {
        let grid = &self.world.terrain().grid;
        self.obstructions
            .import_limit(&self.network, grid, cell, capacity, self.tick)
    }

    /// The crashes on the streets now, for the map.
    pub fn crash_markers(&self) -> Vec<CrashMarker> {
        self.obstructions.crash_markers(&self.network, self.tick)
    }

    pub fn obstructions(&self) -> &Obstructions {
        &self.obstructions
    }

    /// As a save has them.
    pub fn saved_obstructions(&self) -> SavedObstructions {
        self.obstructions.saved(self.tick)
    }

    /// As a save has it.
    pub fn saved_wear(&self) -> Vec<SavedWear> {
        self.pavement.saved(&self.network)
    }
}

/// How long a carriageway takes, in ticks, for those who do not mind closed lanes.
fn cost(network: &Network, way: usize, ticks: f64, effect: &Effect) -> f64 {
    if effect.is_closed() {
        f64::INFINITY
    } else {
        f64::max(network.road_kind(way).free_flow_ticks(), ticks) + effect.delay
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn construction_order(cells: [usize; 2], duration: f64) -> crate::city::edits::Edit {
        serde_json::from_value(serde_json::json!({
            "do": "startConstructionClosure",
            "cells": cells,
            "duration": duration
        }))
        .expect("journal knows the complete construction closure edit")
    }

    #[test]
    fn point_caps_feed_the_real_car_route_deterrents_and_remove_with_road() {
        let mut city = City::living().ok().unwrap();
        let cell = city.network().ends_of(0)[1];
        city.toggle_toll_point(cell).unwrap();
        city.set_toll_rate(5.0).unwrap();
        city.let_tolls_follow_traffic(true);
        let before = city.car_deterrents();
        city.set_toll_point_cap(cell, Some(50)).unwrap();
        let after = city.car_deterrents();
        let mut affected = false;
        for (way, (&old, &new)) in before.iter().zip(&after).enumerate() {
            if city.network().ends_of(way)[1] == cell {
                assert_eq!(new, old.min(0.5));
                affected |= new < old;
            } else {
                assert_eq!(new, old);
            }
        }
        assert!(affected);
        assert_eq!(city.car_deterrents(), city.toll_prices());
        assert!(city.tear_down(cell).is_ok());
        assert!(!city.tolls().is_at(cell));
        assert_eq!(city.tolls().point_cap(cell), None);
    }

    #[test]
    fn construction_closure_blocks_both_directions_and_reopens_after_reload() {
        let mut city = City::starter().ok().expect("starter");
        let width = city.world.terrain().grid.width;
        let cells = [31 * width + 48, 31 * width + 49];
        let way = city.network.way_through(cells).expect("loop link");
        let directions = [way, city.network.opposite(way)];
        assert!(
            city.detours(cells)
                .unwrap()
                .iter()
                .all(|detour| matches!(detour, Detour::Alternate(_)))
        );
        let edit = construction_order(cells, 10.0);
        assert!(city.redo(&edit));
        let effects = city.obstructions.effects(&city.network, city.tick);
        for direction in directions {
            assert!(effects[direction].is_closed());
            assert!(city.street_costs[direction].is_infinite());
            assert!(city.car_costs()[direction].is_infinite());
        }
        for direction in directions {
            let street = city.network.carriageways()[direction];
            let route = city
                .network
                .cheapest_route(street.from, street.to, |way| city.street_costs[way])
                .expect("physical alternate remains routable");
            assert!(
                !route
                    .carriageways
                    .iter()
                    .any(|way| directions.contains(way))
            );
        }
        let saved = serde_json::to_vec(&city.saved()).unwrap();
        let mut loaded = City::load(&saved).expect("valid construction closure save");
        assert_eq!(serde_json::to_vec(&loaded.saved()).unwrap(), saved);
        for _ in 0..10 {
            city.step().unwrap();
            loaded.step().unwrap();
        }
        let effects = city.obstructions.effects(&city.network, city.tick);
        for direction in directions {
            assert!(!effects[direction].is_closed());
            assert!(city.street_costs[direction].is_finite());
        }
        assert_eq!(
            serde_json::to_vec(&city.saved()).unwrap(),
            serde_json::to_vec(&loaded.saved()).unwrap()
        );
    }

    #[test]
    fn construction_closure_refuses_a_gateway_link_without_an_alternate() {
        let mut city = City::starter().ok().expect("starter");
        let width = city.world.terrain().grid.width;
        let cells = [56, width + 56];
        assert_eq!(city.detours(cells), Some([Detour::NoAlternate; 2]));
        let before = serde_json::to_vec(&city.saved()).unwrap();
        assert!(!city.redo(&construction_order(cells, 10.0)));
        assert_eq!(serde_json::to_vec(&city.saved()).unwrap(), before);
    }

    #[test]
    fn construction_closure_refuses_an_actual_road_transit_vehicle_route() {
        let mut city = City::living().ok().expect("living city");
        let mut selected = None;
        for _ in 0..100 {
            selected = city.transit.vehicles().values().find_map(|vehicle| {
                let crate::transit::Duty::Driving { route, step, .. } = &vehicle.duty else {
                    return None;
                };
                route.get(*step..)?.windows(2).find_map(|link| {
                    let cells = [link[0], link[1]];
                    city.detours(cells)
                        .filter(|directions| {
                            directions
                                .iter()
                                .all(|it| matches!(it, Detour::Alternate(_)))
                        })
                        .map(|_| cells)
                })
            });
            if selected.is_some() {
                break;
            }
            city.step().unwrap();
        }
        let cells = selected.expect("a moving bus with a possible physical detour");
        let before = serde_json::to_vec(&city.saved()).unwrap();
        assert!(!city.redo(&construction_order(cells, 10.0)));
        assert_eq!(serde_json::to_vec(&city.saved()).unwrap(), before);
    }

    #[test]
    fn construction_closure_refuses_a_real_truck_on_the_link() {
        let mut city = City::living().ok().expect("living city");
        let mut found = None;
        for _ in 0..600 {
            // Select an actually traveling truck on a link with a physical alternate,
            // excluding links also needed by a road transit vehicle.
            found = city.economy.trucks().find_map(|truck| {
                let way = truck.way(&city.network)?;
                let cells = city.network.ends_of(way);
                let has_alternate = city
                    .detours(cells)?
                    .iter()
                    .all(|it| matches!(it, Detour::Alternate(_)));
                let has_bus = city.transit.vehicles().values().any(|vehicle| {
                    let crate::transit::Duty::Driving { route, step, .. } = &vehicle.duty else {
                        return false;
                    };
                    route.get(*step..).is_some_and(|remaining| {
                        remaining
                            .windows(2)
                            .any(|link| link == cells || link == [cells[1], cells[0]])
                    })
                });
                (has_alternate && !has_bus).then_some(cells)
            });
            if found.is_some() {
                break;
            }
            city.step().unwrap();
        }
        let cells = found.expect("a real freight truck on an otherwise closable road link");
        let before = serde_json::to_vec(&city.saved()).unwrap();
        let network = city.economy().business_network();
        assert!(network.goods.iter().any(|good| good.local.trucks
            + good.imports.trucks
            + good.exports.trucks
            + good.unresolved.trucks
            > 0));
        assert_eq!(
            city.start_construction_closure(cells, 10.0),
            Err(WorksRefusal::Occupied)
        );
        assert_eq!(serde_json::to_vec(&city.saved()).unwrap(), before);
        assert_eq!(city.economy().business_network(), network);
        let loaded = City::load(&before).unwrap();
        assert_eq!(loaded.economy().business_network(), network);
    }

    /// Cars go on over small junctions after it was counted how full streets are, so a loaded
    /// city finds them elsewhere.
    #[test]
    fn travelers_hear_of_the_same_traffic_after_loading() {
        let mut city = City::living().ok().unwrap();
        let mut moved = 0;
        for _ in 0..300 {
            city.step().unwrap();
            let mut one = city.clone();
            let save = serde_json::to_vec(&city.saved()).unwrap();
            let mut again = City::load(&save).ok().unwrap();
            moved += usize::from(one.traffic_report != again.traffic_report);
            one.prepare_streets(city.tick + 1);
            again.prepare_streets(city.tick + 1);
            assert!(
                one.traffic_report == again.traffic_report,
                "tick {}",
                city.tick
            );
        }
        assert!(moved > 0, "no car went on");
    }
}
