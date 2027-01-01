//! Homes that the city builds and owns, for people with low incomes.
//!
//! The buildings are like all others. This knows which of them belong to the city, and
//! how much rent came in.

use crate::Invalid;
use std::collections::BTreeSet;
use std::mem;

pub use prism_domain::public_homes::PublicRent;
use prism_domain::public_homes::{SavedPlace, SavedPublicHomes};
use prism_world::world::World;

use crate::building_types::Definition;
use crate::property::units::homes_for;

/// The reason for paying for a building.
pub const CONSTRUCTION: &str = "Build public homes";
/// The reason for the money from those who live there.
pub const RENTS: &str = "Rents of public homes";

/// What a household usually pays each month, less than what people with low incomes can afford.
pub const RENT: f64 = 500.0;
pub const PUBLIC_RENTS: [PublicRent; 3] =
    [PublicRent::Half, PublicRent::Reduced, PublicRent::Usual];
/// What each home costs the city each month, also if nobody lives there.
pub const UPKEEP: f64 = 450.0;

/// Why nothing is built.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HomesRefusal {
    /// No lot for homes.
    NoLot,
    /// Something stands there.
    Taken,
    /// The rules or the ground do not allow a building of this kind.
    NotAllowed,
    InsufficientFunds,
}

/// A building that the city could put on a lot.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Plan {
    /// Of the lot.
    pub cell: usize,
    pub definition: &'static Definition,
    /// With the land.
    pub cost: f64,
}

/// What a household pays each month at most.
pub fn most(rent: PublicRent) -> f64 {
    match rent {
        PublicRent::Half => 250.0,
        PublicRent::Reduced => 375.0,
        PublicRent::Usual => RENT,
    }
}

/// How many homes a building has.
pub fn homes_in(definition: &Definition) -> i64 {
    homes_for(f64::from(definition.resident_capacity))
}

/// What a building costs the city each month.
pub fn upkeep(definition: &Definition) -> f64 {
    homes_in(definition) as f64 * UPKEEP
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct PublicHomes {
    cells: BTreeSet<usize>,
    collected: f64,
    rent: PublicRent,
}

impl PublicHomes {
    /// `is_home` tells whether a residential building is on a lot, finished or not.
    pub(crate) fn load(
        saved: Option<SavedPublicHomes>,
        world: &World,
        is_home: impl Fn(usize) -> bool,
    ) -> Result<Self, Invalid> {
        let Some(saved) = saved else {
            return Ok(Self::default());
        };
        let mut cells = BTreeSet::new();
        for place in &saved.buildings {
            let cell = world.buildable_cell(place.x, place.y);
            let cell = cell.filter(|&cell| is_home(cell));
            if !cells.insert(cell.ok_or(Invalid("public homes"))?) {
                return Err(Invalid("public homes"));
            }
        }
        let collected = saved.collected;
        (collected.is_finite() && collected >= 0.0)
            .then_some(Self {
                cells,
                collected,
                rent: saved.rent,
            })
            .ok_or(Invalid("public homes"))
    }

    pub(crate) fn saved(&self, width: usize) -> Option<SavedPublicHomes> {
        let place = |&cell: &usize| SavedPlace {
            x: (cell % width) as f64,
            y: (cell / width) as f64,
        };
        (*self != Self::default()).then(|| SavedPublicHomes {
            buildings: self.cells.iter().map(place).collect(),
            collected: self.collected,
            rent: self.rent,
        })
    }

    /// Whether the building in a cell belongs to the city.
    pub fn is_at(&self, cell: usize) -> bool {
        self.cells.contains(&cell)
    }

    pub fn rent(&self) -> PublicRent {
        self.rent
    }

    pub(crate) fn ask(&mut self, rent: PublicRent) {
        self.rent = rent;
    }

    /// What a household pays at most in a cell. `None` for what others own, and for the usual
    /// rent.
    pub(crate) fn unusual_rent_at(&self, cell: usize) -> Option<f64> {
        (self.rent != PublicRent::Usual && self.is_at(cell)).then(|| most(self.rent))
    }

    /// The cells of the buildings, in order.
    pub fn list(&self) -> impl Iterator<Item = usize> {
        self.cells.iter().copied()
    }

    pub(crate) fn add(&mut self, cell: usize) {
        self.cells.insert(cell);
    }

    pub(crate) fn remove(&mut self, cell: usize) {
        self.cells.remove(&cell);
    }

    pub(crate) fn collect(&mut self, amount: f64) {
        self.collected += amount;
    }

    /// Hands over the rents.
    pub(crate) fn settle(&mut self) -> f64 {
        mem::take(&mut self.collected)
    }
}
