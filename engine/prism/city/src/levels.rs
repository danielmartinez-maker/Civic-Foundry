//! How exactly traffic is worked out in each part of the city, and why.
//!
//! Cars drive, wait and park one by one everywhere, so nobody is lost when this changes. What
//! changes is how much drivers know of each other when they choose their way. Where single
//! cars are known, they foresee where the others will be. That takes too long for a whole large
//! city, so there they know how full streets are now, except where a player watches closely.
//!
//! The level follows from the people, the areas and the streets of a city, and never from a clock
//! or from what a player looks at. So a loaded city goes on in the same way.

use std::collections::BTreeSet;

use crate::areas::Areas;
use crate::network::Network;

/// Cities with this many people know flows.
const PEOPLE_WITH_FLOWS: f64 = 30_000.0;
/// To foresee cars at more junctions than this would take too long.
pub const MOST_WATCHED: usize = 4_000;

/// What drivers know of each other.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    /// Where each of the others will be, for some time. That takes as long as there are cars
    /// times streets ahead of them.
    Cars,
    /// How full streets and queues are now. That takes as long as there are streets.
    Flows,
}

/// Why a place has its level.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reason {
    /// The city is small enough to know all cars.
    SmallCity,
    /// The city is large.
    LargeCity,
    /// The city is large, but a player watches this area closely.
    Watched,
    /// A player wants to watch this area, but with it there would be too many junctions.
    TooMuch,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Levels {
    usual: Level,
    /// By junction. Empty if none is watched, and if the usual level is that of cars.
    watched: Vec<bool>,
    count: usize,
    /// The numbers of areas that would be too much.
    refused: BTreeSet<u32>,
}

impl Levels {
    /// The same level everywhere.
    pub fn all(usual: Level) -> Self {
        Self {
            usual,
            watched: Vec::new(),
            count: 0,
            refused: BTreeSet::new(),
        }
    }

    /// Areas are watched in the order of their numbers, as long as that is not too much.
    pub(crate) fn of(people: f64, areas: &Areas, network: &Network) -> Self {
        if people < PEOPLE_WITH_FLOWS {
            return Self::all(Level::Cars);
        }
        let mut levels = Self::all(Level::Flows);
        for (&number, area) in areas.list() {
            if !area.rules.is_watched {
                continue;
            }
            let cells = area.cells.iter();
            let junctions: Vec<_> = cells
                .filter_map(|&cell| network.junction_at(cell))
                .collect();
            if levels.count + junctions.len() > MOST_WATCHED {
                levels.refused.insert(number);
                continue;
            }
            if levels.watched.is_empty() && !junctions.is_empty() {
                levels.watched = vec![false; network.junctions().len()];
            }
            levels.count += junctions.len();
            for junction in junctions {
                levels.watched[junction] = true;
            }
        }
        levels
    }

    /// The level where nobody watches.
    pub fn usual(&self) -> Level {
        self.usual
    }

    /// How many junctions are watched in a large city.
    pub fn count(&self) -> usize {
        self.count
    }

    pub(crate) fn has_watched(&self) -> bool {
        self.count > 0
    }

    pub(crate) fn is_watched(&self, junction: usize) -> bool {
        self.watched.get(junction).copied().unwrap_or(false)
    }

    pub fn at(&self, junction: usize) -> Level {
        if self.is_watched(junction) {
            Level::Cars
        } else {
            self.usual
        }
    }

    /// The level of a carriageway. It is watched if both its ends are.
    pub fn along(&self, [from, to]: [usize; 2]) -> Level {
        if self.is_watched(from) && self.is_watched(to) {
            Level::Cars
        } else {
            self.usual
        }
    }

    /// Why a junction has its level. `area` is the number of the area where it is.
    pub fn reason(&self, junction: usize, area: Option<u32>) -> Reason {
        if self.usual == Level::Cars {
            Reason::SmallCity
        } else if self.is_watched(junction) {
            Reason::Watched
        } else if area.is_some_and(|area| self.refused.contains(&area)) {
            Reason::TooMuch
        } else {
            Reason::LargeCity
        }
    }

    /// Whether a player wants to watch an area, but that would be too much.
    pub fn is_refused(&self, area: u32) -> bool {
        self.refused.contains(&area)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::areas::AreaRules;
    use crate::roads::{RoadKind, Roads};

    const WIDTH: usize = 80;

    fn network() -> Network {
        let cells = vec![Some(RoadKind::Local); WIDTH * WIDTH];
        Network::build(&Roads::from_cells(cells), WIDTH)
    }

    fn watch(areas: &mut Areas, cells: impl Iterator<Item = usize>) -> u32 {
        let number = areas.draw(None, &cells.collect::<Vec<_>>()).unwrap();
        let rules = AreaRules {
            is_watched: true,
            ..AreaRules::default()
        };
        areas.set_rules(number, rules).unwrap();
        number
    }

    #[test]
    fn large_cities_know_flows_except_where_someone_watches() {
        let network = network();
        let mut areas = Areas::default();
        let number = watch(&mut areas, 0..10);
        let small = Levels::of(29_999.0, &areas, &network);
        assert_eq!(small, Levels::all(Level::Cars));
        assert_eq!(small.reason(0, Some(number)), Reason::SmallCity);

        let large = Levels::of(30_000.0, &areas, &network);
        let at = |cell: usize| network.junction_at(cell).unwrap();
        let level = |cell: usize| (large.at(at(cell)), large.reason(at(cell), areas.at(cell)));
        assert_eq!(level(9), (Level::Cars, Reason::Watched));
        assert_eq!(level(10), (Level::Flows, Reason::LargeCity));
        // A street that leads out of the area is not watched.
        assert_eq!(large.along([at(8), at(9)]), Level::Cars);
        assert_eq!(large.along([at(9), at(10)]), Level::Flows);
        assert_eq!(large.count(), 10);
    }

    #[test]
    fn areas_that_would_be_too_much_are_not_watched() {
        let network = network();
        let mut areas = Areas::default();
        let first = watch(&mut areas, 0..2_400);
        let second = watch(&mut areas, 2_400..4_800);
        // A smaller one still fits.
        let third = watch(&mut areas, 4_800..6_400);
        let levels = Levels::of(400_000.0, &areas, &network);
        assert_eq!(
            [first, second, third].map(|it| levels.is_refused(it)),
            [false, true, false]
        );
        assert_eq!(levels.count(), MOST_WATCHED);
        let at = network.junction_at(2_500).unwrap();
        assert_eq!(levels.reason(at, Some(second)), Reason::TooMuch);
        assert_eq!(levels.at(at), Level::Flows);
    }
}
