//! What stands in the way of roads and zones besides buildings, utilities, services and
//! owners: stops, depots and zoning rules of single parcels. Each part goes away once
//! the system that owns it is ported.

use std::collections::BTreeSet;

use prism_domain::cadastre::graph::CadastralGraph;
use prism_domain::compat::city_save::SavedOccupancy;
use prism_world::drainage::Grid;

use crate::buildings::Buildings;
use crate::property::land::LandMarket;

/// Something saved off the map, or tied to a parcel that does not exist.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvalidOccupancy;

#[derive(Clone, Debug, PartialEq)]
pub struct Occupancy {
    /// Whether each map cell has a transit stop or depot.
    transit: Vec<bool>,
    ruled_parcels: BTreeSet<String>,
}

impl Occupancy {
    pub fn load(
        saved: SavedOccupancy,
        grid: &Grid,
        parcels: &CadastralGraph,
    ) -> Result<Self, InvalidOccupancy> {
        let mut transit = vec![false; grid.len()];
        for place in saved.transit {
            let cell = grid.cell_at(place.x, place.y).ok_or(InvalidOccupancy)?;
            transit[cell] = true;
        }
        if saved
            .ruled_parcels
            .iter()
            .any(|id| parcels.get_parcel(id).is_none())
        {
            return Err(InvalidOccupancy);
        }
        Ok(Self {
            transit,
            ruled_parcels: saved.ruled_parcels,
        })
    }

    /// Whether each map cell has a transit stop or depot, row by row.
    pub fn transit(&self) -> &[bool] {
        &self.transit
    }

    /// Parcels with a building, an owner or zoning rules of their own. Their
    /// outlines must not change.
    pub fn protected_parcels(&self, buildings: &Buildings, land: &LandMarket) -> BTreeSet<String> {
        let built_on = buildings.standing().iter().flat_map(|b| &b.parcel_ids);
        built_on
            .chain(&self.ruled_parcels)
            .chain(land.parcels())
            .cloned()
            .collect()
    }
}
