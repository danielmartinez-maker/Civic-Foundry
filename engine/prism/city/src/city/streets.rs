//! How streets are for those who use them, from `prepareTransportationRouting` and what
//! the player does to streets in `SimulationCoreBase.ts`.

use std::collections::HashMap;

use prism_domain::compat::city_save::SavedSignalTiming;
use prism_domain::obstructions::{SavedObstructions, SavedWear};
use serde::Serialize;

use super::{City, Streets, add_loads};
use crate::network::Network;
use crate::obstructions::{
    CrashMarker, Detour, Effect, Obstructions, Risks, WorkSite, WorksRefusal,
};
use crate::pavement::Resurfacing;
use crate::planner::Planner;
use crate::routing::StreetTime;
use crate::signals::Control;

/// How often those who drive look for a better way, and when. They do so between two rounds
/// of travelers.
const TICKS_PER_LOOK: u64 = 20;
const LOOK_AT: u64 = 10;

/// A junction where someone has to wait, for the map.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct JunctionMarker {
    pub x: usize,
    pub y: usize,
    /// `None` for stop signs.
    pub timing: Option<SavedSignalTiming>,
}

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
        self.advance_parking(tick);

        let seed = self.world.climate().seed;
        let traffic = self.traffic.streets();
        self.pavement.wear(&self.network, traffic, seed, tick);
        let risks = Risks {
            network: &self.network,
            junctions: &self.junctions,
            traffic,
            pavement: &self.pavement,
            seed,
        };
        let crashes = self.obstructions.happen(&risks, tick);
        self.measure_streets();
        self.look_at_streets();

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
        let sites = self.sites();
        let grid = &self.world.terrain().grid;
        for crash in crashes {
            self.field_services.report_crash(crash, &sites, grid, tick);
        }
    }

    /// Lets everyone who drives and loses time look for a better way, now and then.
    pub fn divert(&mut self, tick: u64) {
        if tick % TICKS_PER_LOOK != LOOK_AT {
            return;
        }
        let effects = self.obstructions.effects(&self.network, tick);
        let others = self.other_loads();
        let network = &self.network;
        let mut planner = Planner::new(network, &self.junctions, &effects, others, tick);
        self.traffic.divert(&mut planner, network);
        self.economy.divert_trucks(&planner, network);
        self.field_services.responders.divert(&planner, network);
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
    pub(super) fn measure_streets(&mut self) {
        let streets = self.traffic.streets().iter();
        self.street_ticks = streets.map(|street| street.ticks).collect();
        self.price_streets();
    }

    fn price_streets(&mut self) {
        let effects = self.obstructions.effects(&self.network, self.tick);
        let ways = self.street_ticks.iter().zip(&effects).enumerate();
        self.street_costs = ways
            .map(|(way, (&ticks, effect))| cost(&self.network, way, ticks, effect))
            .collect();
    }

    /// Notes for saves how long streets take now.
    pub(super) fn look_at_streets(&mut self) {
        let network = &self.network;
        let effects = self.obstructions.effects(network, self.tick);
        let ways = self.street_ticks.iter().zip(&effects).enumerate();
        let times = ways.map(|(way, (&ticks, effect))| {
            let free = network.road_kind(way).free_flow_ticks();
            StreetTime {
                ends: network.ends_of(way),
                free,
                congestion: f64::max(0.0, ticks - free),
                obstructions: effect.delay,
                is_blocked: effect.is_closed() || effect.has_no_lanes,
            }
        });
        let times = times.collect();
        self.routing.look(network, times);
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
        self.network.rebuild(&self.roads);
        self.traffic.follow_streets(&before, &self.network);
        self.obstructions.follow_roads(&self.network, self.tick);
        self.pavement.follow_roads(&self.network);
        let effects = self.obstructions.effects(&self.network, self.tick);
        let ways = effects.iter().enumerate();
        (self.street_ticks, self.street_costs) = ways
            .map(|(way, effect)| {
                let known = known.get(&self.network.ends_of(way)).copied();
                known.unwrap_or_else(|| {
                    let free = self.network.road_kind(way).free_flow_ticks();
                    (free, cost(&self.network, way, free, effect))
                })
            })
            .unzip();
    }

    /// How long each carriageway takes, in ticks. Infinite if it is closed.
    pub fn street_costs(&self) -> &[f64] {
        &self.street_costs
    }

    /// Sets how long each carriageway takes, in ticks. Below zero, it is closed.
    /// Returns whether there is one cost for each.
    pub fn set_street_costs(&mut self, costs: &[f64]) -> bool {
        let is_valid = costs.len() == self.street_costs.len();
        if is_valid {
            let costs = costs.iter();
            let costs = costs.map(|&cost| if cost < 0.0 { f64::INFINITY } else { cost });
            self.street_costs = costs.collect();
        }
        is_valid
    }

    /// What it takes to make the streets at a cell as new. `None` if there are none.
    pub fn resurfacing(&self, cell: usize) -> Option<Resurfacing> {
        self.pavement.resurfacing(&self.network, cell)
    }

    /// Makes the streets at a cell as new and pays for it. Returns the cost.
    pub fn resurface(&mut self, cell: usize) -> Result<u32, ResurfaceRefusal> {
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

    /// The streets at a cell, where there can be road works.
    pub fn work_sites(&self, cell: usize) -> Vec<WorkSite> {
        self.obstructions.work_sites(&self.network, cell, self.tick)
    }

    /// Starts road works between two cells for some ticks, or stops them.
    pub fn set_road_works(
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
        self.price_streets();
        self.look_at_streets();
        Ok(())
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

    /// Junctions of three streets or more, for the map.
    pub fn junction_markers(&self) -> Vec<JunctionMarker> {
        let junctions = self.network.junctions().iter().enumerate();
        junctions
            .filter(|&(at, _)| self.network.leaving(at).len() >= 3)
            .map(|(at, junction)| {
                let (x, y) = self.network.position(at);
                let control = self.junctions.control(&self.network, at);
                let timing = (control == Control::Signal).then(|| {
                    let timing = self.junctions.timing(junction.cell);
                    timing.into()
                });
                JunctionMarker { x, y, timing }
            })
            .collect()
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
