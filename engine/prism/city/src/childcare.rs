//! Childcare centers, where children have a place while their parents look for work.
//!
//! Without a place, a household with children keeps one adult at home.

use std::collections::BTreeMap;

use prism_domain::childcare::SavedChildcare;
use prism_world::js_math::clamp01;
use prism_world::world::World;

use crate::households::Households;
use crate::roads::Roads;
use crate::zones::Zones;

pub const LABEL: &str = "Childcare";
pub const CONSTRUCTION_COST: f64 = 30_000.0;
/// How many places a center can have. New ones have the fewest.
pub const PLACES: [u32; 3] = [20, 40, 80];

/// What a center costs each month, for the building and for each place.
const BASE_COST: f64 = 80.0;
const COST_PER_PLACE: f64 = 4.0;
const PLACES_PER_WORKER: u32 = 20;

/// A saved center where none can be, two in one place, or places that cannot be.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvalidChildcare;

/// Why the places stay as they are.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlacesRefusal {
    NoCenter,
    /// Not one of `PLACES`.
    Number,
}

/// What a center with so many places costs each month.
pub fn monthly_cost(places: u32) -> f64 {
    BASE_COST + COST_PER_PLACE * f64::from(places)
}

/// Residents who work in a center with so many places.
pub fn staff(places: u32) -> u64 {
    u64::from(1 + places / PLACES_PER_WORKER)
}

/// How many places each center has, by cell.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Childcare {
    by_cell: BTreeMap<usize, u32>,
}

impl Childcare {
    /// `is_taken` tells where something else stands.
    pub(crate) fn load(
        saved: &[SavedChildcare],
        world: &World,
        roads: &Roads,
        zones: &Zones,
        is_taken: impl Fn(usize) -> bool,
    ) -> Result<Self, InvalidChildcare> {
        let mut centers = Self::default();
        for it in saved {
            let cell = world
                .buildable_cell(it.x, it.y)
                .filter(|&cell| roads.cells()[cell].is_none() && zones.cells()[cell].is_none())
                .filter(|&cell| !is_taken(cell) && PLACES.contains(&it.places))
                .ok_or(InvalidChildcare)?;
            if centers.by_cell.insert(cell, it.places).is_some() {
                return Err(InvalidChildcare);
            }
        }
        Ok(centers)
    }

    /// `None` if there are none.
    pub(crate) fn saved(&self, width: usize) -> Option<Vec<SavedChildcare>> {
        let saved = |(cell, places): (usize, u32)| SavedChildcare {
            x: (cell % width) as f64,
            y: (cell / width) as f64,
            places,
        };
        (!self.by_cell.is_empty()).then(|| self.list().map(saved).collect())
    }

    /// The places of the center in a cell.
    pub fn at(&self, cell: usize) -> Option<u32> {
        self.by_cell.get(&cell).copied()
    }

    /// Cells and places, in the order of the cells.
    pub fn list(&self) -> impl Iterator<Item = (usize, u32)> {
        self.by_cell.iter().map(|(&cell, &places)| (cell, places))
    }

    /// Whether the cell is free is for the caller to check.
    pub(crate) fn open(&mut self, cell: usize) {
        self.by_cell.insert(cell, PLACES[0]);
    }

    pub(crate) fn close(&mut self, cell: usize) -> Option<u32> {
        self.by_cell.remove(&cell)
    }

    pub(crate) fn set_places(&mut self, cell: usize, places: u32) -> Result<(), PlacesRefusal> {
        let center = self.by_cell.get_mut(&cell).ok_or(PlacesRefusal::NoCenter)?;
        if !PLACES.contains(&places) {
            return Err(PlacesRefusal::Number);
        }
        *center = places;
        Ok(())
    }

    /// The places that children can have if the city pays this share of its bills.
    pub(crate) fn open_places(&self, paid_share: f64) -> f64 {
        if paid_share.is_nan() {
            return 0.0;
        }
        let places = self
            .list()
            .map(|(_, places)| f64::from(places))
            .sum::<f64>();
        (places.max(0.0) * clamp01(paid_share)).floor()
    }

    /// What all of them cost each month.
    pub fn operating_cost(&self) -> f64 {
        self.list()
            .fold(0.0, |sum, (_, places)| sum + monthly_cost(places))
    }

    /// Residents who work in them.
    pub(crate) fn staff(&self) -> u64 {
        self.list().map(|(_, places)| staff(places)).sum()
    }
}

/// How many children have a place, and how many adults stay home for the others.
pub fn care(households: &Households, places: f64) -> (f64, f64) {
    let mut left = places.max(0.0);
    let mut covered = 0.0;
    let mut at_home = 0.0;
    for (count, children, adults) in households.care_units() {
        let need = count * children;
        let give = need.min(left);
        left -= give;
        covered += give;
        if need - give > 1e-9 && adults > 0.0 {
            at_home += count;
        }
    }
    (covered, at_home)
}
