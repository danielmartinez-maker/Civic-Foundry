//! Cemeteries and crematoriums, and those who wait for a funeral.
//!
//! Hearses fetch those who died longest ago first. What the city cannot do, undertakers of
//! other towns do, but only for a few people each month. The others wait where they lived,
//! and that is bad for the health of those who still live there.

use std::collections::BTreeMap;

use prism_domain::funerals::{SavedCemetery, SavedFunerals, SavedPlaceOfRest, SavedWaiting};
use prism_world::js_math::clamp01;
use prism_world::world::World;

use crate::roads::Roads;
use crate::zones::Zones;

/// How many people undertakers of other towns fetch each month.
pub const ELSEWHERE: u32 = 3;
/// How long the way can be, in ticks.
pub(crate) const LONGEST_WAY: f64 = 240.0;

/// How much a hearse can do in a month. A funeral takes some of it, and so does each tick of
/// the way, there and back.
const WORK: f64 = 600.0;
const WORK_PER_FUNERAL: f64 = 20.0;
/// So many who wait in a building are as bad for the health there as it gets.
const WORST: f64 = 3.0;
/// More cannot wait in any building or have a funeral in a month.
const MOST: u32 = 1_000_000;

pub const KINDS: [Kind; 2] = [Kind::Cemetery, Kind::Crematorium];

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Kind {
    Cemetery,
    Crematorium,
}

/// What a kind costs and can do.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Definition {
    pub label: &'static str,
    pub construction_cost: f64,
    /// Each month.
    pub operating_cost: f64,
    pub hearses: u32,
    pub staff: u64,
    /// `None` if it never fills up.
    pub graves: Option<u32>,
}

impl Kind {
    pub fn definition(self) -> &'static Definition {
        match self {
            Self::Cemetery => &Definition {
                label: "Cemetery",
                construction_cost: 18_000.0,
                operating_cost: 150.0,
                hearses: 2,
                staff: 3,
                graves: Some(600),
            },
            Self::Crematorium => &Definition {
                label: "Crematorium",
                construction_cost: 48_000.0,
                operating_cost: 420.0,
                hearses: 4,
                staff: 6,
                graves: None,
            },
        }
    }
}

impl From<SavedPlaceOfRest> for Kind {
    fn from(saved: SavedPlaceOfRest) -> Self {
        match saved {
            SavedPlaceOfRest::Cemetery => Self::Cemetery,
            SavedPlaceOfRest::Crematorium => Self::Crematorium,
        }
    }
}

impl From<Kind> for SavedPlaceOfRest {
    fn from(kind: Kind) -> Self {
        match kind {
            Kind::Cemetery => Self::Cemetery,
            Kind::Crematorium => Self::Crematorium,
        }
    }
}

/// A saved place where none can be, or funerals that cannot have been.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvalidFunerals;

/// A cemetery or crematorium.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Place {
    pub kind: Kind,
    /// How many graves are taken.
    pub graves: u32,
    /// How many funerals there were in the last month.
    pub last_month: u32,
}

impl Place {
    /// `None` if it never fills up.
    pub fn free_graves(&self) -> Option<u32> {
        let graves = self.kind.definition().graves?;
        Some(graves.saturating_sub(self.graves))
    }

    pub fn is_full(&self) -> bool {
        self.free_graves() == Some(0)
    }
}

/// All places by cell, and who waits.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Funerals {
    places: BTreeMap<usize, Place>,
    /// How many died at a tick and lived in a cell.
    waiting: BTreeMap<(u64, usize), u32>,
    elsewhere: u32,
}

impl Funerals {
    /// `is_taken` tells where something else stands.
    pub(crate) fn load(
        saved: Option<SavedFunerals>,
        world: &World,
        roads: &Roads,
        zones: &Zones,
        is_taken: impl Fn(usize) -> bool,
        now: u64,
    ) -> Result<Self, InvalidFunerals> {
        let mut funerals = Self::default();
        let Some(saved) = saved else {
            return Ok(funerals);
        };
        for it in saved.places {
            let cell = world
                .buildable_cell(it.x, it.y)
                .filter(|&cell| roads.cells()[cell].is_none() && zones.cells()[cell].is_none())
                .filter(|&cell| !is_taken(cell))
                .ok_or(InvalidFunerals)?;
            let kind = Kind::from(it.kind);
            let place = Place {
                kind,
                graves: it.graves,
                last_month: it.last_month,
            };
            let is_possible = it.graves <= kind.definition().graves.unwrap_or(0)
                && it.last_month <= MOST
                && (kind == Kind::Crematorium || it.last_month <= it.graves);
            if !is_possible || funerals.places.insert(cell, place).is_some() {
                return Err(InvalidFunerals);
            }
        }
        for it in saved.waiting {
            let cell = world.terrain().grid.cell_at(it.x, it.y);
            let cell = cell.ok_or(InvalidFunerals)?;
            let is_possible = it.since <= now && (1..=MOST).contains(&it.count);
            let before = funerals.waiting.insert((it.since, cell), it.count);
            if !is_possible || before.is_some() {
                return Err(InvalidFunerals);
            }
        }
        if saved.elsewhere > MOST {
            return Err(InvalidFunerals);
        }
        funerals.elsewhere = saved.elsewhere;
        Ok(funerals)
    }

    /// `None` if there is nothing to tell.
    pub(crate) fn saved(&self, width: usize) -> Option<SavedFunerals> {
        let at = |cell: usize| ((cell % width) as f64, (cell / width) as f64);
        let places = self.places.iter().map(|(&cell, it)| SavedCemetery {
            x: at(cell).0,
            y: at(cell).1,
            kind: it.kind.into(),
            graves: it.graves,
            last_month: it.last_month,
        });
        let waiting = self.waiting.iter();
        let waiting = waiting.map(|(&(since, cell), &count)| SavedWaiting {
            x: at(cell).0,
            y: at(cell).1,
            since,
            count,
        });
        (*self != Self::default()).then(|| SavedFunerals {
            places: places.collect(),
            waiting: waiting.collect(),
            elsewhere: self.elsewhere,
        })
    }

    pub fn at(&self, cell: usize) -> Option<&Place> {
        self.places.get(&cell)
    }

    /// In the order of the cells.
    pub fn list(&self) -> impl Iterator<Item = (usize, &Place)> {
        self.places.iter().map(|(&cell, it)| (cell, it))
    }

    /// Whether the cell is free is for the caller to check.
    pub(crate) fn open(&mut self, cell: usize, kind: Kind) {
        let place = Place {
            kind,
            graves: 0,
            last_month: 0,
        };
        self.places.insert(cell, place);
    }

    pub(crate) fn close(&mut self, cell: usize) -> Option<Kind> {
        self.places.remove(&cell).map(|it| it.kind)
    }

    /// How many in the whole city still wait for a funeral.
    pub fn waiting(&self) -> u32 {
        self.waiting.values().sum()
    }

    /// How many who lived in each cell still wait.
    pub fn waiting_by_cell(&self) -> BTreeMap<usize, u32> {
        let mut cells = BTreeMap::new();
        for (&(_, cell), count) in &self.waiting {
            *cells.entry(cell).or_insert(0) += count;
        }
        cells
    }

    /// How many were taken to other towns in the last month.
    pub fn elsewhere(&self) -> u32 {
        self.elsewhere
    }

    /// What all places cost each month.
    pub fn operating_cost(&self) -> f64 {
        let places = self.places.values();
        places.fold(0.0, |sum, it| sum + it.kind.definition().operating_cost)
    }

    /// Residents who work there.
    pub(crate) fn staff(&self) -> u64 {
        let places = self.places.values();
        places.map(|it| it.kind.definition().staff).sum()
    }

    /// Writes down who died now and where they lived. `None` is for those without a home, whom
    /// other towns take in.
    pub(crate) fn mourn(&mut self, now: u64, died: &BTreeMap<Option<usize>, u32>) {
        self.elsewhere = died.get(&None).copied().unwrap_or(0);
        for (&home, &count) in died {
            if let Some(cell) = home
                && count > 0
            {
                *self.waiting.entry((now, cell)).or_insert(0) += count;
            }
        }
    }

    /// Holds the funerals of a month. `way` tells how long the way from a place to a home is,
    /// if there is one, and `paid` which share of its bills the city pays.
    pub(crate) fn hold(&mut self, paid: f64, way: impl Fn(usize, usize) -> Option<f64>) {
        let mut work: BTreeMap<usize, f64> = BTreeMap::new();
        for (&cell, place) in &mut self.places {
            place.last_month = 0;
            let hearses = f64::from(place.kind.definition().hearses);
            work.insert(cell, hearses * WORK * clamp01(paid));
        }
        let mut others = ELSEWHERE;
        for (&(_, home), count) in &mut self.waiting {
            let ways = self.places.keys();
            let ways = ways.filter_map(|&place| Some((way(place, home)?, place)));
            let mut ways: Vec<_> = ways.collect();
            ways.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
            for (ticks, at) in ways {
                let (Some(place), Some(left)) = (self.places.get_mut(&at), work.get_mut(&at))
                else {
                    continue;
                };
                let effort = WORK_PER_FUNERAL + 2.0 * ticks;
                while *count > 0 && *left >= effort && !place.is_full() {
                    *count -= 1;
                    *left -= effort;
                    place.last_month += 1;
                    if place.kind.definition().graves.is_some() {
                        place.graves += 1;
                    }
                }
            }
            let taken = u32::min(*count, others);
            *count -= taken;
            others -= taken;
            self.elsewhere += taken;
        }
        self.waiting.retain(|_, count| *count > 0);
    }
}

/// How bad it is for the health of a home if so many who lived there wait, from 0 to 1.
pub(crate) fn harm(waiting: u32) -> f64 {
    clamp01(f64::from(waiting) / WORST)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn died(homes: &[(usize, u32)]) -> BTreeMap<Option<usize>, u32> {
        homes.iter().map(|&(cell, n)| (Some(cell), n)).collect()
    }

    #[test]
    fn nobody_is_forgotten() {
        let mut funerals = Funerals::default();
        funerals.open(1, Kind::Cemetery);
        funerals.open(2, Kind::Crematorium);
        let (mut all, mut held) = (0, 0);
        for month in 0..24 {
            let deaths = died(&[(10, 9), (11, 30), (12, 7)]);
            all += 46;
            funerals.mourn(month, &deaths);
            // Nobody finds a way to the last one.
            let way = |_: usize, home: usize| (home != 12).then_some(20.0);
            funerals.hold(1.0, way);
            held += funerals.elsewhere();
            held += funerals.list().map(|it| it.1.last_month).sum::<u32>();
            assert_eq!(held + funerals.waiting(), all);
        }
        assert!(funerals.waiting() > 0);
        let graves = funerals.at(1).unwrap().graves;
        assert!(graves > 0 && graves <= 600);
        assert_eq!(funerals.at(2).unwrap().graves, 0);
    }

    #[test]
    fn who_died_first_has_the_first_funeral() {
        let mut funerals = Funerals::default();
        funerals.mourn(50, &died(&[(9, 5)]));
        funerals.hold(1.0, |_, _| None);
        funerals.mourn(100, &died(&[(3, 2)]));
        funerals.hold(1.0, |_, _| None);
        assert_eq!(funerals.waiting_by_cell(), BTreeMap::from([(3, 1)]));
    }

    #[test]
    fn long_ways_full_graves_and_unpaid_bills_leave_people_waiting() {
        let held = |ticks: f64, paid: f64, graves: u32| {
            let mut funerals = Funerals::default();
            funerals.open(1, Kind::Cemetery);
            funerals.places.get_mut(&1).unwrap().graves = graves;
            funerals.mourn(50, &died(&[(9, 500)]));
            funerals.hold(paid, |_, _| Some(ticks));
            funerals.at(1).unwrap().last_month
        };
        assert_eq!(held(20.0, 1.0, 0), 20);
        assert_eq!(held(65.0, 1.0, 0), 8);
        assert_eq!(held(20.0, 0.5, 0), 10);
        assert_eq!(held(20.0, 1.0, 593), 7);
        assert_eq!(held(20.0, 1.0, 600), 0);
    }
}
