//! What stands in the way of roads and zones: a read-only summary of buildings,
//! facilities, stops, depots and land deals. Each part goes away once the
//! system that owns it is ported.

use std::collections::BTreeSet;

use prism_domain::cadastre::graph::CadastralGraph;
use prism_domain::compat::city_save::SavedOccupancy;
use prism_world::drainage::Grid;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Occupant {
    Building,
    /// A utility or service facility, transit stop or depot.
    Facility,
}

/// Something saved off the map, or tied to a parcel that does not exist.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvalidOccupancy;

#[derive(Clone, Debug, PartialEq)]
pub struct Occupancy {
    /// One per map cell.
    cells: Vec<Option<Occupant>>,
    protected_parcels: BTreeSet<String>,
}

impl Occupancy {
    pub fn load(
        saved: SavedOccupancy,
        grid: &Grid,
        parcels: &CadastralGraph,
    ) -> Result<Self, InvalidOccupancy> {
        let mut cells = vec![None; grid.len()];
        let facilities = (Occupant::Facility, saved.facilities);
        for (occupant, places) in [facilities, (Occupant::Building, saved.buildings)] {
            for place in places {
                let cell = grid.cell_at(place.x, place.y).ok_or(InvalidOccupancy)?;
                cells[cell] = Some(occupant);
            }
        }
        if saved
            .parcel_ids
            .iter()
            .any(|id| parcels.get_parcel(id).is_none())
        {
            return Err(InvalidOccupancy);
        }
        Ok(Self {
            cells,
            protected_parcels: saved.parcel_ids,
        })
    }

    /// What is at each map cell, row by row.
    pub fn cells(&self) -> &[Option<Occupant>] {
        &self.cells
    }

    /// Parcels with a building, an owner or zoning rules of their own. Their
    /// outlines must not change.
    pub fn protected_parcels(&self) -> &BTreeSet<String> {
        &self.protected_parcels
    }
}
