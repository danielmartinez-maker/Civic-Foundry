//! Shelters, where people without a home can sleep while they look for one.
//!
//! Without a bed, they leave the city when a month ends.

use std::collections::BTreeMap;

use prism_domain::shelters::SavedShelter;
use prism_world::js_math::clamp01;
use prism_world::world::World;

use crate::roads::Roads;
use crate::zones::Zones;

pub const LABEL: &str = "Shelter";
pub const CONSTRUCTION_COST: f64 = 25_000.0;
/// How many beds a shelter can have. New ones have the fewest.
pub const BEDS: [u32; 3] = [20, 40, 80];

/// What a shelter costs each month, for the building and for each bed.
const BASE_COST: f64 = 50.0;
const COST_PER_BED: f64 = 5.0;
const BEDS_PER_WORKER: u32 = 20;

/// A saved shelter where none can be, two in one place, or beds that cannot be.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvalidShelters;

/// Why the beds stay as they are.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BedsRefusal {
    NoShelter,
    /// Not one of `BEDS`.
    Number,
}

/// What a shelter with so many beds costs each month.
pub fn monthly_cost(beds: u32) -> f64 {
    BASE_COST + COST_PER_BED * f64::from(beds)
}

/// Residents who work in a shelter with so many beds.
pub fn staff(beds: u32) -> u64 {
    u64::from(1 + beds / BEDS_PER_WORKER)
}

/// How many beds each shelter has, by cell.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Shelters {
    by_cell: BTreeMap<usize, u32>,
}

impl Shelters {
    /// `is_taken` tells where something else stands.
    pub(crate) fn load(
        saved: &[SavedShelter],
        world: &World,
        roads: &Roads,
        zones: &Zones,
        is_taken: impl Fn(usize) -> bool,
    ) -> Result<Self, InvalidShelters> {
        let mut shelters = Self::default();
        for it in saved {
            let cell = world
                .buildable_cell(it.x, it.y)
                .filter(|&cell| roads.cells()[cell].is_none() && zones.cells()[cell].is_none())
                .filter(|&cell| !is_taken(cell) && BEDS.contains(&it.beds))
                .ok_or(InvalidShelters)?;
            if shelters.by_cell.insert(cell, it.beds).is_some() {
                return Err(InvalidShelters);
            }
        }
        Ok(shelters)
    }

    /// `None` if there are none.
    pub(crate) fn saved(&self, width: usize) -> Option<Vec<SavedShelter>> {
        let saved = |(cell, beds): (usize, u32)| SavedShelter {
            x: (cell % width) as f64,
            y: (cell / width) as f64,
            beds,
        };
        (!self.by_cell.is_empty()).then(|| self.list().map(saved).collect())
    }

    /// The beds of the shelter in a cell.
    pub fn at(&self, cell: usize) -> Option<u32> {
        self.by_cell.get(&cell).copied()
    }

    /// Cells and beds, in the order of the cells.
    pub fn list(&self) -> impl Iterator<Item = (usize, u32)> {
        self.by_cell.iter().map(|(&cell, &beds)| (cell, beds))
    }

    /// Whether the cell is free is for the caller to check.
    pub(crate) fn open(&mut self, cell: usize) {
        self.by_cell.insert(cell, BEDS[0]);
    }

    pub(crate) fn close(&mut self, cell: usize) -> Option<u32> {
        self.by_cell.remove(&cell)
    }

    pub(crate) fn set_beds(&mut self, cell: usize, beds: u32) -> Result<(), BedsRefusal> {
        let shelter = self.by_cell.get_mut(&cell).ok_or(BedsRefusal::NoShelter)?;
        if !BEDS.contains(&beds) {
            return Err(BedsRefusal::Number);
        }
        *shelter = beds;
        Ok(())
    }

    /// The beds that people can sleep in if the city pays this share of its bills.
    pub(crate) fn open_beds(&self, paid_share: f64) -> f64 {
        if paid_share.is_nan() {
            return 0.0;
        }
        let beds = self.list().map(|(_, beds)| f64::from(beds)).sum::<f64>();
        (beds.max(0.0) * clamp01(paid_share)).floor()
    }

    /// What all of them cost each month.
    pub fn operating_cost(&self) -> f64 {
        self.list()
            .fold(0.0, |sum, (_, beds)| sum + monthly_cost(beds))
    }

    /// Residents who work in them.
    pub(crate) fn staff(&self) -> u64 {
        self.list().map(|(_, beds)| staff(beds)).sum()
    }
}
