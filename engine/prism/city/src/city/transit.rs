//! Public transport in the city.

use prism_domain::transit::{DepotKind, SavedTransit, StopKind, TransitMode};
use serde::{Deserialize, Serialize};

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
    pub(super) fn do_create_line(&mut self, mode: TransitMode, name: &str) -> Option<Number> {
        self.transit.create_line(mode, name)
    }

    /// Changes how a line runs, as far as that is possible.
    pub(super) fn do_set_line_service(&mut self, line: Number, service: LineService) {
        self.transit.set_headway(line, service.headway);
        self.transit.set_fare(line, service.fare);
        self.transit.set_fleet_limit(line, service.fleet);
        self.transit
            .set_enabled(line, service.is_enabled, self.tick);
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
        line: Number,
        stops: &[Number],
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
