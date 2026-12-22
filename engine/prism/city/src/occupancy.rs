//! What stands in the way of roads and zones besides buildings, utilities and
//! services: stops, depots and land deals. Each part goes away once the system
//! that owns it is ported.

use std::collections::{BTreeMap, BTreeSet};

use prism_domain::cadastre::graph::CadastralGraph;
use prism_domain::compat::city_save::SavedOccupancy;
use prism_world::drainage::Grid;

use crate::buildings::Buildings;

/// Something saved off the map, or tied to a parcel that does not exist.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvalidOccupancy;

#[derive(Clone, Debug, PartialEq)]
pub struct Occupancy {
    /// Whether each map cell has a transit stop or depot.
    transit: Vec<bool>,
    ruled_parcels: BTreeSet<String>,
    /// Owners by parcel.
    holdings: BTreeMap<String, String>,
    /// Can name parcels that are gone.
    traded_parcels: BTreeSet<String>,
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
        let holdings: BTreeMap<_, _> = saved
            .holdings
            .into_iter()
            .map(|holding| (holding.parcel_id, holding.owner_id))
            .collect();
        let mut known = saved.ruled_parcels.iter().chain(holdings.keys());
        if known.any(|id| parcels.get_parcel(id).is_none()) {
            return Err(InvalidOccupancy);
        }
        Ok(Self {
            transit,
            ruled_parcels: saved.ruled_parcels,
            holdings,
            traded_parcels: saved.traded_parcels,
        })
    }

    /// Whether each map cell has a transit stop or depot, row by row.
    pub fn transit(&self) -> &[bool] {
        &self.transit
    }

    /// The owners of parcels, in no order that means anything.
    pub fn owners(&self) -> impl Iterator<Item = &str> {
        self.holdings.values().map(String::as_str)
    }

    pub fn owner_of(&self, parcel: &str) -> Option<&str> {
        self.holdings.get(parcel).map(String::as_str)
    }

    /// Parcels with a building, an owner or zoning rules of their own. Their
    /// outlines must not change.
    pub fn protected_parcels(&self, buildings: &Buildings) -> BTreeSet<String> {
        let built_on = buildings.standing().iter().flat_map(|b| &b.parcel_ids);
        built_on
            .chain(&self.ruled_parcels)
            .chain(self.holdings.keys())
            .cloned()
            .collect()
    }

    /// Takes parcels off the market that were never sold and have no building
    /// left, as `releaseOrphanedHoldings` in `SimulationCore.ts` does.
    pub fn release_empty_holdings(&mut self, buildings: &Buildings) {
        let built_on: BTreeSet<_> = buildings
            .standing()
            .iter()
            .flat_map(|building| &building.parcel_ids)
            .collect();
        self.holdings.retain(|parcel, owner| {
            owner.strip_prefix("owner:") != Some(parcel)
                || built_on.contains(parcel)
                || self.traded_parcels.contains(parcel)
        });
    }
}
