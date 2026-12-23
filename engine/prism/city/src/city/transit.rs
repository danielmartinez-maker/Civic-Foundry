//! Public transport in the city, from `SimulationCoreBase.ts` and `MobilityScheduler.ts`.

use prism_domain::transit::{DepotKind, SavedCohort, SavedTransit, StopKind};

use super::{City, PlaceRefusal};
use crate::economy::names::Number;
use crate::transit::saves::Land;
use crate::transit::{StopsRefusal, Transit, modes};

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

impl City {
    pub fn transit(&self) -> &Transit {
        &self.transit
    }

    /// Lines can be changed freely, but `place_stop`, `place_depot` and
    /// `set_line_stops` have to do with the rest of the city.
    pub fn transit_mut(&mut self) -> &mut Transit {
        &mut self.transit
    }

    /// Builds a stop at these coordinates and pays for it.
    pub fn place_stop(&mut self, kind: StopKind, x: f64, y: f64) -> Result<(), PlaceRefusal> {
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
    pub fn place_depot(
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
    pub fn set_line_stops(&mut self, line: Number, stops: &[Number]) -> Result<(), StopsRefusal> {
        self.transit.set_stops(line, stops, self.tick)
    }

    /// Lets people wait for a line. Returns false if they, or what they refer to, do
    /// not exist.
    pub fn queue_passengers(&mut self, cohort: SavedCohort) -> bool {
        let cohort = self.transit.read_cohort(cohort, &self.network);
        cohort.is_some_and(|cohort| self.transit.queue(cohort))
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
