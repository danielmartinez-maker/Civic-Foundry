//! Public libraries, and which homes use them.
//!
//! Residents go to the library that is nearest along the streets. What it is worth to them
//! depends on how many of those who wanted to come found a way and a place.

use std::collections::{BTreeMap, VecDeque};

use prism_domain::libraries::{SavedHours, SavedLibrary};
use prism_world::js_math::clamp01;
use prism_world::world::World;

use crate::coverage::Streets;
use crate::roads::Roads;
use crate::zones::Zones;

pub const LABEL: &str = "Library";
pub const CONSTRUCTION_COST: f64 = 35_000.0;
/// How many road cells away homes can be.
pub const REACH: usize = 30;
/// The share of the residents who want to come each time that people travel.
pub(crate) const VISITING: f64 = 0.15;

/// More cannot be in any city.
const MOST_WANTED: f64 = 1e9;

pub const HOURS: [Hours; 3] = [Hours::Short, Hours::Usual, Hours::Long];

/// How long a library is open.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Hours {
    Short,
    Usual,
    Long,
}

/// What opening hours cost and allow.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Opening {
    /// Hours a day.
    pub length: u32,
    /// How many people can come each time that people travel.
    pub places: f64,
    /// Residents who work there.
    pub staff: u64,
    /// Each month, for the building and the staff.
    pub cost: f64,
}

impl Hours {
    pub fn opening(self) -> Opening {
        let (length, places, staff, cost) = match self {
            Self::Short => (4, 30.0, 2, 200.0),
            Self::Usual => (8, 60.0, 4, 350.0),
            Self::Long => (12, 90.0, 6, 500.0),
        };
        Opening {
            length,
            places,
            staff,
            cost,
        }
    }
}

impl From<SavedHours> for Hours {
    fn from(saved: SavedHours) -> Self {
        match saved {
            SavedHours::Short => Self::Short,
            SavedHours::Usual => Self::Usual,
            SavedHours::Long => Self::Long,
        }
    }
}

impl From<Hours> for SavedHours {
    fn from(hours: Hours) -> Self {
        match hours {
            Hours::Short => Self::Short,
            Hours::Usual => Self::Usual,
            Hours::Long => Self::Long,
        }
    }
}

/// A saved library where none can be, two in one place, or visitors that cannot be.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvalidLibraries;

/// There is no library in that cell.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NoLibrary;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Library {
    pub hours: Hours,
    /// How many wanted to come the last time.
    pub wanted: f64,
    /// How many of them did.
    pub visitors: f64,
}

impl Library {
    /// The share of those who wanted to come that did.
    pub fn welcomed(&self) -> f64 {
        if self.wanted > 0.0 {
            self.visitors / self.wanted
        } else {
            0.0
        }
    }
}

/// All libraries, by cell.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Libraries {
    by_cell: BTreeMap<usize, Library>,
}

impl Libraries {
    /// `is_taken` tells where something else stands.
    pub(crate) fn load(
        saved: &[SavedLibrary],
        world: &World,
        roads: &Roads,
        zones: &Zones,
        is_taken: impl Fn(usize) -> bool,
    ) -> Result<Self, InvalidLibraries> {
        let mut libraries = Self::default();
        for it in saved {
            let cell = world
                .buildable_cell(it.x, it.y)
                .filter(|&cell| roads.cells()[cell].is_none() && zones.cells()[cell].is_none())
                .filter(|&cell| !is_taken(cell))
                .ok_or(InvalidLibraries)?;
            // The hours may have changed since they came.
            let most = f64::min(it.wanted, Hours::Long.opening().places);
            let is_possible = it.wanted <= MOST_WANTED && (0.0..=most).contains(&it.visitors);
            if !is_possible {
                return Err(InvalidLibraries);
            }
            let library = Library {
                hours: it.hours.into(),
                wanted: it.wanted,
                visitors: it.visitors,
            };
            if libraries.by_cell.insert(cell, library).is_some() {
                return Err(InvalidLibraries);
            }
        }
        Ok(libraries)
    }

    /// `None` if there are none.
    pub(crate) fn saved(&self, width: usize) -> Option<Vec<SavedLibrary>> {
        let saved = |(&cell, it): (&usize, &Library)| SavedLibrary {
            x: (cell % width) as f64,
            y: (cell / width) as f64,
            hours: it.hours.into(),
            wanted: it.wanted,
            visitors: it.visitors,
        };
        (!self.by_cell.is_empty()).then(|| self.by_cell.iter().map(saved).collect())
    }

    pub fn at(&self, cell: usize) -> Option<&Library> {
        self.by_cell.get(&cell)
    }

    /// In the order of the cells.
    pub fn list(&self) -> impl Iterator<Item = (usize, &Library)> {
        self.by_cell.iter().map(|(&cell, it)| (cell, it))
    }

    /// Whether the cell is free is for the caller to check.
    pub(crate) fn open(&mut self, cell: usize) {
        let library = Library {
            hours: Hours::Usual,
            wanted: 0.0,
            visitors: 0.0,
        };
        self.by_cell.insert(cell, library);
    }

    pub(crate) fn close(&mut self, cell: usize) -> Option<Library> {
        self.by_cell.remove(&cell)
    }

    pub(crate) fn set_hours(&mut self, cell: usize, hours: Hours) -> Result<(), NoLibrary> {
        self.by_cell.get_mut(&cell).ok_or(NoLibrary)?.hours = hours;
        Ok(())
    }

    /// Writes down who wanted to come to a library, and who did.
    pub(crate) fn receive(&mut self, cell: usize, wanted: f64, visitors: f64) {
        if let Some(library) = self.by_cell.get_mut(&cell) {
            library.wanted = wanted;
            library.visitors = f64::min(visitors, wanted);
        }
    }

    /// What all of them cost each month.
    pub fn operating_cost(&self) -> f64 {
        self.list().map(|(_, it)| it.hours.opening().cost).sum()
    }

    /// Residents who work in them.
    pub(crate) fn staff(&self) -> u64 {
        self.list().map(|(_, it)| it.hours.opening().staff).sum()
    }
}

/// Which homes use which library.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LibraryAccess {
    /// For each junction near libraries, how far the nearest is, and its cell.
    nearest: BTreeMap<usize, (usize, usize)>,
    /// What each library is worth now, from 0 to 1.
    worth: BTreeMap<usize, f64>,
}

impl LibraryAccess {
    /// `upkeep` is the share of the bills that the city pays.
    pub(crate) fn of(libraries: &Libraries, streets: Streets, upkeep: f64) -> Self {
        let mut access = Self::default();
        let mut next = VecDeque::new();
        for (cell, library) in libraries.list() {
            let worth = library.welcomed() * clamp01(upkeep);
            access.worth.insert(cell, worth);
            for door in streets.doors(cell) {
                access.nearest.entry(door).or_insert_with(|| {
                    next.push_back(door);
                    (1, cell)
                });
            }
        }
        // From all libraries at once, so that the nearest gets to each junction first.
        while let Some(junction) = next.pop_front() {
            let (steps, cell) = access.nearest[&junction];
            if steps >= REACH {
                continue;
            }
            for &way in streets.network.leaving(junction) {
                let to = streets.network.carriageways()[way].to;
                access.nearest.entry(to).or_insert_with(|| {
                    next.push_back(to);
                    (steps + 1, cell)
                });
            }
        }
        access
    }

    /// The cell of the library that people beside a cell use.
    pub fn nearest(&self, streets: Streets, cell: usize) -> Option<usize> {
        if self.nearest.is_empty() {
            return None;
        }
        let doors = streets.doors(cell);
        let near = doors.iter().filter_map(|door| self.nearest.get(door));
        near.min().map(|it| it.1)
    }

    /// What the library that they use is worth to people in a cell, from 0 to 1.
    pub fn worth_at(&self, streets: Streets, cell: usize) -> f64 {
        let library = self.nearest(streets, cell);
        library.map_or(0.0, |it| self.worth[&it])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::city::{City, Cleared, PlaceRefusal};
    use crate::parks::ParkKind;
    use crate::roads::RoadKind;
    use crate::zones::{ZoneKind, Zoning};
    use prism_world::terrain_generator::Preset;

    const WIDTH: usize = 48;
    const ROAD: usize = 12;

    /// A road across a plain.
    fn plain() -> City {
        let world = World::generate(6060, WIDTH, 24, 30.0, Preset::Plain).unwrap();
        let mut city = City::found(&world, 2e6).ok().unwrap();
        let road: Vec<_> = (0..WIDTH).map(|x| (x as f64, ROAD as f64)).collect();
        city.build_road(&road, RoadKind::Collector).unwrap();
        city
    }

    fn cell(x: usize, y: usize) -> usize {
        y * WIDTH + x
    }

    fn save(city: &City) -> Vec<u8> {
        serde_json::to_vec(&city.saved()).unwrap()
    }

    fn step_to(city: &mut City, tick: u64) {
        while city.tick < tick {
            city.step().unwrap();
        }
    }

    /// The town of the game, with a library among its homes.
    fn town() -> (City, usize) {
        let mut city = City::living().ok().unwrap();
        let width = city.world.terrain().grid.width;
        let cells = city.roads().cells().len();
        let at = (34 * width..cells)
            .find(|at| {
                let (x, y) = ((at % width) as f64, (at / width) as f64);
                city.place_library(x, y).is_ok()
            })
            .unwrap();
        (city, at)
    }

    #[test]
    fn homes_use_the_nearest_library_that_streets_lead_to() {
        let mut city = plain();
        city.place_library(4.0, 13.0).unwrap();
        let nearest = |city: &City, x, y| {
            let access = city.library_access();
            access.nearest(city.streets(), cell(x, y))
        };
        let last = 4 + REACH - 1;
        assert_eq!(nearest(&city, last, 11), Some(cell(4, 13)));
        assert_eq!(nearest(&city, last + 1, 11), None, "too far");
        assert_eq!(nearest(&city, 5, 14), None, "not beside a street");
        city.place_library(24.0, 13.0).unwrap();
        assert_eq!(nearest(&city, 13, 11), Some(cell(4, 13)));
        assert_eq!(nearest(&city, 15, 11), Some(cell(24, 13)));
        // As far from both.
        assert_eq!(nearest(&city, 14, 11), Some(cell(4, 13)));
    }

    #[test]
    fn a_library_that_nobody_uses_has_no_visitors() {
        let mut city = plain();
        city.place_library(4.0, 13.0).unwrap();
        step_to(&mut city, 100);
        let library = city.libraries().at(cell(4, 13)).unwrap();
        for count in [library.wanted, library.visitors] {
            assert!(count == 0.0 && count.is_sign_positive(), "{library:?}");
        }
    }

    #[test]
    fn longer_hours_have_room_for_more_people_and_need_more_staff() {
        let openings = HOURS.map(Hours::opening);
        for [less, more] in [[openings[0], openings[1]], [openings[1], openings[2]]] {
            assert!(more.length > less.length && more.places > less.places);
            assert!(more.staff > less.staff && more.cost > less.cost);
        }
    }

    #[test]
    fn residents_travel_to_a_library_until_it_is_full() {
        let (mut city, at) = town();
        assert_eq!(city.libraries().at(at).unwrap().welcomed(), 0.0);
        let wanted = city.library_demand(at).unwrap();
        assert!(wanted > 0.0 && wanted <= 0.15 * city.population() + 1e-9);
        step_to(&mut city, 200);
        let library = *city.libraries().at(at).unwrap();
        assert!(library.wanted > 1.0, "{library:?}");
        assert!(library.visitors > 0.0 && library.visitors <= library.wanted);
        // A crowd that is too large for short hours.
        let mut libraries = Libraries::default();
        libraries.open(at);
        libraries.receive(at, 120.0, 30.0);
        assert_eq!(libraries.at(at).unwrap().welcomed(), 0.25);
    }

    #[test]
    fn homes_with_a_library_are_better_to_live_in() {
        let (mut with, at) = town();
        let mut without = City::living().ok().unwrap();
        for city in [&mut with, &mut without] {
            step_to(city, 200);
        }
        let quality = |city: &City| {
            let (streets, leisure) = (city.streets(), city.leisure());
            let access = with.library_access();
            let lots = city.lots();
            let homes = lots.iter().filter(|it| it.zone == ZoneKind::Residential);
            let near = homes.filter(|it| access.nearest(streets, it.cell) == Some(at));
            let quality = near.map(|it| {
                let conditions = city.lot_conditions(it, 0.3, &leisure);
                conditions.neighborhood_quality
            });
            quality.sum::<f64>()
        };
        assert!(quality(&with) > quality(&without) + 0.05);
        let worth = |upkeep| {
            let access = LibraryAccess::of(with.libraries(), with.streets(), upkeep);
            access.worth[&at]
        };
        assert!(worth(1.0) > 0.0);
        assert_eq!(worth(0.5), worth(1.0) / 2.0, "nobody pays the staff");
    }

    #[test]
    fn a_library_costs_money_and_employs_residents() {
        let (mut with, at) = town();
        let mut without = City::living().ok().unwrap();
        with.set_library_hours(at, Hours::Long).unwrap();
        for city in [&mut with, &mut without] {
            step_to(city, 150);
        }
        let bill = |city: &City| city.last_settlement().facility_operating_cost;
        assert!((bill(&with) - bill(&without) - 500.0).abs() < 1.0);
        let employed = |city: &City| city.economy().employment().employed;
        assert!(employed(&with) > employed(&without));
        assert_eq!(with.set_library_hours(0, Hours::Long), Err(NoLibrary));
    }

    #[test]
    fn a_library_that_is_refused_changes_nothing() {
        let mut city = plain();
        city.place_park(ParkKind::PocketPark, 10.0, 13.0).unwrap();
        for (x, y, why) in [
            (10.0, 13.0, PlaceRefusal::Occupied),
            (5.0, 12.0, PlaceRefusal::OnRoad),
            (5.0, 20.0, PlaceRefusal::NoRoadBeside),
            (-1.0, 5.0, PlaceRefusal::Unbuildable),
        ] {
            let before = save(&city);
            assert_eq!(city.place_library(x, y), Err(why), "{x}, {y}");
            assert!(before == save(&city));
        }
        let cash = city.treasury.balance();
        city.treasury.try_debit(cash - 10.0, "Test".into()).unwrap();
        let before = save(&city);
        let result = city.place_library(20.0, 13.0);
        assert_eq!(result, Err(PlaceRefusal::InsufficientFunds));
        assert!(before == save(&city));
    }

    #[test]
    fn nothing_else_goes_where_a_library_is_until_it_is_cleared() {
        let mut city = plain();
        let (at, cash) = (cell(10, 13), city.treasury.balance());
        city.place_library(10.0, 13.0).unwrap();
        assert_eq!(city.treasury.balance(), cash - CONSTRUCTION_COST);
        assert!(!city.can_be_zoned(at, Zoning::Residential));
        assert!(city.place_park(ParkKind::PocketPark, 10.0, 13.0).is_err());
        assert!(city.place_library(10.0, 13.0).is_err());
        assert!(city.build_road(&[(10.0, 13.0)], RoadKind::Local).is_err());
        assert!(city.tear_down(cell(10, ROAD)).is_err(), "the only street");
        assert_eq!(city.tear_down(at), Ok(Cleared::Library));
        assert!(city.can_be_zoned(at, Zoning::Residential));
        assert!(city.saved().city.libraries.is_none());
    }

    #[test]
    fn a_loaded_city_with_libraries_goes_on_in_the_same_way() {
        let (mut city, at) = town();
        city.set_library_hours(at, Hours::Short).unwrap();
        step_to(&mut city, 237);
        let text = save(&city);
        let mut loaded = City::load(&text).ok().unwrap();
        assert!(text == save(&loaded));
        for city in [&mut city, &mut loaded] {
            step_to(city, 420);
        }
        assert!(save(&city) == save(&loaded));
    }

    #[test]
    fn saves_with_impossible_libraries_are_refused() {
        let mut city = plain();
        city.paint_zone(&[(5.0, 11.0)], Zoning::Residential)
            .unwrap();
        city.place_park(ParkKind::PocketPark, 20.0, 13.0).unwrap();
        let good = serde_json::to_value(city.saved()).unwrap();
        let load = |libraries: serde_json::Value| {
            let mut save = good.clone();
            save["libraries"] = libraries;
            City::load(&serde_json::to_vec(&save).unwrap())
        };
        let library = |x: f64, y: f64, wanted: f64, visitors: f64| {
            serde_json::json!({
                "x": x, "y": y, "hours": "short", "wanted": wanted, "visitors": visitors
            })
        };
        assert!(load(serde_json::json!([library(10.0, 13.0, 40.0, 30.0)])).is_ok());
        for libraries in [
            serde_json::json!([library(10.0, 13.0, 0.0, 0.0), library(10.0, 13.0, 0.0, 0.0)]),
            serde_json::json!([library(5.0, 11.0, 0.0, 0.0)]),
            serde_json::json!([library(5.0, 12.0, 0.0, 0.0)]),
            serde_json::json!([library(20.0, 13.0, 0.0, 0.0)]),
            serde_json::json!([library(99.0, 13.0, 0.0, 0.0)]),
            serde_json::json!([library(10.0, 13.0, 20.0, 21.0)]),
            serde_json::json!([library(10.0, 13.0, 200.0, 91.0)]),
            serde_json::json!([library(10.0, 13.0, 1e12, 5.0)]),
            serde_json::json!([library(10.0, 13.0, 5.0, -1.0)]),
            serde_json::json!([{ "x": 10, "y": 13, "hours": "never", "wanted": 0, "visitors": 0 }]),
            serde_json::json!({}),
        ] {
            assert!(load(libraries.clone()).is_err(), "{libraries}");
        }
    }
}
