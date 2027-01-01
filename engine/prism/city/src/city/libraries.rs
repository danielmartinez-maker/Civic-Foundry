//! The libraries of a city, and those who go there.

use std::collections::BTreeMap;

use super::local::Around;
use super::nearness::Usual;
use super::surroundings::Surroundings;
use super::{City, PlaceRefusal};
use crate::festivals::{Draw, audience};
use crate::heritage::HeritageAccess;
use crate::libraries::{
    CONSTRUCTION_COST, Hours, LABEL, Libraries, LibraryAccess, NoLibrary, VISITING,
};
use crate::parks::ParkAccess;
use crate::travel::Gathering;

/// What people find near their homes for the time that is theirs.
#[derive(Clone, Debug)]
pub struct Leisure {
    pub parks: ParkAccess,
    pub libraries: LibraryAccess,
    pub heritage: HeritageAccess,
    pub nearness: Usual,
    pub around: Around,
    pub surroundings: Surroundings,
}

/// The part of `Leisure` that depends on where people live.
struct Ways {
    parks: ParkAccess,
    libraries: LibraryAccess,
    heritage: HeritageAccess,
    nearness: Usual,
}

impl Ways {
    fn with(self, around: Around, surroundings: Surroundings) -> Leisure {
        Leisure {
            parks: self.parks,
            libraries: self.libraries,
            heritage: self.heritage,
            nearness: self.nearness,
            around,
            surroundings,
        }
    }
}

impl City {
    pub fn libraries(&self) -> &Libraries {
        &self.libraries
    }

    /// Which homes use which library now.
    pub fn library_access(&self) -> LibraryAccess {
        let upkeep = self.services.payment_ratio();
        LibraryAccess::of(&self.libraries, self.streets(), upkeep)
    }

    /// Who has which parks, libraries and protected buildings nearby now.
    pub fn leisure(&self) -> Leisure {
        let (surroundings, (around, ways)) = self.cores.both(
            || self.surroundings(),
            || (self.around(), self.ways_to_leisure()),
        );
        ways.with(around, surroundings)
    }

    /// The same after people moved, and nothing else changed.
    pub(super) fn leisure_after_moves(&self, before: Leisure) -> Leisure {
        let ways = self.ways_to_leisure();
        ways.with(before.around, before.surroundings)
    }

    fn ways_to_leisure(&self) -> Ways {
        Ways {
            parks: self.park_access(),
            libraries: self.library_access(),
            heritage: self.heritage_access(),
            nearness: self.usual_nearness(),
        }
    }

    /// Builds one at these coordinates and pays for it.
    pub(super) fn do_place_library(&mut self, x: f64, y: f64) -> Result<(), PlaceRefusal> {
        let cell = self.free_cell(x, y)?;
        self.treasury
            .try_debit(CONSTRUCTION_COST, format!("Build {LABEL}"))
            .map_err(|_| PlaceRefusal::InsufficientFunds)?;
        self.libraries.open(cell);
        Ok(())
    }

    /// Changes how long the library in a cell is open.
    pub(super) fn do_set_library_hours(
        &mut self,
        cell: usize,
        hours: Hours,
    ) -> Result<(), NoLibrary> {
        self.libraries.set_hours(cell, hours)
    }

    /// Those who want to come to each library, by where they live.
    fn readers(&self) -> Vec<(usize, Vec<(usize, f64)>)> {
        if self.libraries.list().next().is_none() {
            return Vec::new();
        }
        let (access, streets) = (self.library_access(), self.streets());
        let mut readers: BTreeMap<usize, Vec<(usize, f64)>> = BTreeMap::new();
        for (home, residents) in self.residents_by_cell() {
            if let Some(library) = access.nearest(streets, home) {
                let readers = readers.entry(library).or_default();
                readers.push((home, residents * VISITING));
            }
        }
        // Also those that nobody uses, so that they know.
        let libraries = self.libraries.list().map(|(cell, _)| cell);
        let libraries = libraries.map(|it| (it, readers.remove(&it).unwrap_or_default()));
        libraries.collect()
    }

    /// How many people want to come to the library in a cell today. `None` without one.
    pub fn library_demand(&self, cell: usize) -> Option<f64> {
        self.libraries.at(cell)?;
        let readers = self.readers().into_iter().find(|it| it.0 == cell);
        Some(readers.map_or(0.0, |it| count(&it.1)))
    }

    /// Who sets off for each library, with how many wanted to.
    pub(super) fn library_visits(&self) -> Vec<(f64, Gathering)> {
        let visits = self.readers().into_iter().filter_map(|(cell, people)| {
            let places = self.libraries.at(cell)?.hours.opening().places;
            let wanted = count(&people);
            let everyone = Draw {
                shares: [1.0, 0.0],
                ready: 1.0,
            };
            let people = audience(people.into_iter(), std::iter::empty(), everyone, places);
            Some((wanted, Gathering { cell, people }))
        });
        visits.collect()
    }

    /// Writes down who found a way to a library.
    pub(super) fn end_library_visit(&mut self, cell: usize, wanted: f64, visitors: f64) {
        self.libraries.receive(cell, wanted, visitors);
    }
}

fn count(people: &[(usize, f64)]) -> f64 {
    people.iter().fold(0.0, |all, it| all + it.1)
}
