//! Old buildings that the city protects.
//!
//! The buildings are like all others. This knows which of them are protected, for how
//! long, and what the city owes for their repairs.

use std::collections::BTreeMap;
use std::mem;

use prism_domain::heritage::{SavedHeritage, SavedProtection};
use prism_world::js_math::clamp01;
use prism_world::world::World;

use crate::coverage::Streets;
use crate::parks::within;
use crate::projects::TICKS_PER_YEAR;

/// How old a building has to be, in the years that buildings count.
pub const OLD_YEARS: f64 = 5.0;
/// Ticks between the decision to end protection and its end: six months.
pub const NOTICE: u64 = 300;
/// The part of the upkeep of a building that the city pays on top of its owner.
pub const CITY_PART: f64 = 0.5;
/// How many shops a protected building is worth to visitors.
pub const SIGHTS_EACH: f64 = 2.0;
/// More of them bring no more visitors.
pub const MOST_FOR_VISITORS: usize = 10;
/// How far people care about a building, in cells of road.
pub const REACH: usize = 8;
/// What one building is worth to homes nearby, from 0 to 1. Several add up.
const WORTH: f64 = 0.25;

/// A saved protection where no finished building is, two of one building, a time that
/// cannot be, or money that cannot be.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvalidHeritage;

/// Why nothing changes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HeritageRefusal {
    /// No finished building.
    NoBuilding,
    TooNew,
    /// A developer still has money in the building, or in what comes after it.
    Developer,
    /// It is as players want it already.
    NoChange,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Protection {
    pub since: u64,
    pub ends: Option<u64>,
}

/// Whether a building is old enough.
pub fn is_old(age_ticks: f64) -> bool {
    age_ticks >= OLD_YEARS * TICKS_PER_YEAR
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Heritage {
    by_cell: BTreeMap<usize, Protection>,
    owed: f64,
}

impl Heritage {
    /// `is_finished` tells whether a finished building is on a lot.
    pub(crate) fn load(
        saved: Option<SavedHeritage>,
        world: &World,
        now: u64,
        is_finished: impl Fn(usize) -> bool,
    ) -> Result<Self, InvalidHeritage> {
        let SavedHeritage { buildings, owed } = saved.unwrap_or_default();
        if !owed.is_finite() || owed < 0.0 {
            return Err(InvalidHeritage);
        }
        let mut by_cell = BTreeMap::new();
        for SavedProtection { x, y, since, ends } in buildings {
            let cell = world.buildable_cell(x, y).filter(|&cell| is_finished(cell));
            let is_possible =
                since <= now && ends.is_none_or(|ends| ends > now && ends - now <= NOTICE);
            let cell = cell.filter(|_| is_possible).ok_or(InvalidHeritage)?;
            if by_cell.insert(cell, Protection { since, ends }).is_some() {
                return Err(InvalidHeritage);
            }
        }
        Ok(Self { by_cell, owed })
    }

    pub(crate) fn saved(&self, width: usize) -> Option<SavedHeritage> {
        let place = |(&cell, protection): (&usize, &Protection)| SavedProtection {
            x: (cell % width) as f64,
            y: (cell / width) as f64,
            since: protection.since,
            ends: protection.ends,
        };
        (*self != Self::default()).then(|| SavedHeritage {
            buildings: self.by_cell.iter().map(place).collect(),
            owed: self.owed,
        })
    }

    pub fn at(&self, cell: usize) -> Option<Protection> {
        self.by_cell.get(&cell).copied()
    }

    /// In the order of the cells.
    pub fn list(&self) -> impl Iterator<Item = (usize, Protection)> {
        self.by_cell.iter().map(|(&cell, &it)| (cell, it))
    }

    /// Also takes back the decision to end the protection.
    pub(crate) fn protect(&mut self, cell: usize, now: u64) {
        let new = Protection {
            since: now,
            ends: None,
        };
        self.by_cell.entry(cell).or_insert(new).ends = None;
    }

    /// When it ends. `None` if there is nothing to end, or it ends already.
    pub(crate) fn give_notice(&mut self, cell: usize, now: u64) -> Option<u64> {
        let protection = self.by_cell.get_mut(&cell)?;
        if protection.ends.is_some() {
            return None;
        }
        protection.ends = Some(now + NOTICE);
        protection.ends
    }

    /// Forgets those that end by now.
    pub(crate) fn expire(&mut self, now: u64) {
        self.by_cell
            .retain(|_, it| it.ends.is_none_or(|ends| ends > now));
    }

    pub(crate) fn owe(&mut self, amount: f64) {
        self.owed += amount;
    }

    /// What the city owes, which it pays now.
    pub(crate) fn settle(&mut self) -> f64 {
        mem::take(&mut self.owed)
    }

    /// How many shops the buildings are worth to visitors.
    pub fn sights(&self) -> f64 {
        SIGHTS_EACH * self.by_cell.len().min(MOST_FOR_VISITORS) as f64
    }
}

/// Which protected buildings people live near.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct HeritageAccess {
    /// For each junction near buildings, their cells.
    near: BTreeMap<usize, Vec<usize>>,
}

impl HeritageAccess {
    pub fn of(heritage: &Heritage, streets: Streets) -> Self {
        let mut near: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
        for (cell, _) in heritage.list() {
            for junction in within(streets, cell, REACH) {
                near.entry(junction).or_default().push(cell);
            }
        }
        Self { near }
    }

    /// The cells of the buildings near a cell, in order.
    pub fn near_to(&self, streets: Streets, cell: usize) -> Vec<usize> {
        if self.near.is_empty() {
            return Vec::new();
        }
        let doors = streets.doors(cell);
        let near = doors.iter().filter_map(|door| self.near.get(door));
        let mut near: Vec<_> = near.flatten().copied().collect();
        near.sort_unstable();
        near.dedup();
        near
    }

    /// What they are worth to people in a cell, from 0 to 1.
    pub fn worth_at(&self, streets: Streets, cell: usize) -> f64 {
        clamp01(self.near_to(streets, cell).len() as f64 * WORTH)
    }
}
