//! Floods, in which rivers and lakes rise and low ground beside them goes under water, and
//! barriers against them. Whether and when floods come follows from the seed of the map and
//! the year, so that nothing about them has to be saved and forecasts are always right.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use prism_domain::flood_barriers::SavedFloodBarriers;
use prism_world::js_math::round;
use prism_world::terrain::{SurfaceWater, Terrain};

use crate::droughts::Drought;
use crate::weather::{Fate, hash_unit};

const TICKS_PER_YEAR: u64 = 600;
/// The water changes this often.
pub const TICKS_PER_ROUND: u64 = 10;
/// When one starts, in rounds of the year: in the first two thirds of spring.
const STARTS: std::ops::Range<u64> = 15..25;
/// The share of years with a flood.
const FREQUENCY: f64 = 0.4;
/// How long they last, in rounds.
const SHORTEST: u64 = 5;
const LONGEST: u64 = 8;
/// How long before it starts people know. There is time to raise the ground.
pub const NOTICE: u64 = 60;

/// How many meters above its bed the water gets. Banks are about three meters high.
const MILDEST: f64 = 3.5;
pub const WORST: f64 = 5.0;
/// How high it is in the first round and the last one, of the most, and in those next to
/// them.
const RISING: [f64; 2] = [0.7, 0.85];
/// How many meters lower the water is for each cell away from the river or lake.
const DROP: f64 = 0.25;
/// Nobody drives through deeper water, and machines stop in it. In meters.
pub const DEEP: f64 = 0.2;

/// How many meters of water barriers hold back.
pub const HELD_BACK: f64 = 1.0;
/// What they cost in each round of a flood, and on top for each cell of the banks.
const COST: f64 = 200.0;
const COST_PER_BANK: f64 = 1.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Flood {
    pub start: u64,
    /// The first tick after it.
    pub end: u64,
    /// How many meters above its bed the water gets at most.
    pub rise: f64,
}

impl Flood {
    /// The flood of a year, if there is one. A new city has a year to get ready.
    pub(crate) fn of_year(fate: impl Into<Fate>, year: u64) -> Option<Self> {
        let fate = fate.into();
        let roll = |what| hash_unit(fate.seed, year, what);
        if year == 0 || !fate.brings_weather("flood", year, FREQUENCY) {
            return None;
        }
        let pick = |what, range: u64| (roll(what) * (range + 1) as f64) as u64;
        let start = STARTS.start + pick("flood-start", STARTS.end - STARTS.start - 1);
        let start = year * TICKS_PER_YEAR + start * TICKS_PER_ROUND;
        let rounds = SHORTEST + pick("flood-length", LONGEST - SHORTEST);
        let rise = MILDEST + roll("flood-rise") * (WORST - MILDEST);
        let flood = Self {
            start,
            end: start + rounds * TICKS_PER_ROUND,
            rise: round(rise * 10.0) / 10.0,
        };
        // Rivers do not rise while they run dry.
        let drought = Drought::of_year(fate, year);
        let is_dry = drought.is_some_and(|it| it.start < flood.end);
        (!is_dry).then_some(flood)
    }

    /// The one that lasts now.
    pub fn at(fate: impl Into<Fate>, tick: u64) -> Option<Self> {
        let flood = Self::of_year(fate, tick / TICKS_PER_YEAR)?;
        (flood.start..flood.end).contains(&tick).then_some(flood)
    }

    /// The one that people know will come.
    pub fn coming(fate: impl Into<Fate>, tick: u64) -> Option<Self> {
        let flood = Self::of_year(fate, tick / TICKS_PER_YEAR)?;
        let known = flood.start - NOTICE..flood.start;
        known.contains(&tick).then_some(flood)
    }

    /// How many meters above its bed the water is at a tick of the flood.
    pub fn level(&self, tick: u64) -> f64 {
        let round = tick.saturating_sub(self.start) / TICKS_PER_ROUND;
        let left = (self.end - self.start) / TICKS_PER_ROUND - 1;
        let from_end = left.saturating_sub(round);
        let share = RISING.get(round.min(from_end) as usize);
        self.rise * share.copied().unwrap_or(1.0)
    }
}

/// The rivers and lakes of a map, which rise, but not the sea.
pub fn waters(terrain: &Terrain) -> impl Iterator<Item = usize> {
    let kinds = [SurfaceWater::Lake as u8, SurfaceWater::River as u8];
    let cells = terrain.surface_water.iter().enumerate();
    cells.filter_map(move |(cell, kind)| kinds.contains(kind).then_some(cell))
}

fn is_land(terrain: &Terrain, cell: usize) -> bool {
    terrain.surface_water[cell] == SurfaceWater::None as u8
}

/// Whether there is a river or lake.
pub fn has_water(terrain: &Terrain) -> bool {
    waters(terrain).next().is_some()
}

/// How many cells of land are beside a river or lake.
pub fn banks(terrain: &Terrain) -> usize {
    let sides = waters(terrain).flat_map(|it| terrain.grid.sides(it));
    let land = sides.filter(|&it| is_land(terrain, it));
    land.collect::<BTreeSet<_>>().len()
}

/// How deep land is under water, in meters, if rivers and lakes are so high above their
/// beds. By cell, without those that stay dry. Water only gets where it finds a way over
/// low ground, so a ridge keeps dry what is behind it.
pub fn depths(terrain: &Terrain, level: f64) -> BTreeMap<usize, f64> {
    let mut surface = vec![f64::NEG_INFINITY; terrain.grid.len()];
    let mut open: VecDeque<usize> = waters(terrain).collect();
    for &cell in &open {
        surface[cell] = terrain.elevation[cell] + level;
    }
    // Until nowhere can be any higher, so that the order does not matter.
    while let Some(cell) = open.pop_front() {
        let level = surface[cell] - DROP;
        for side in terrain.grid.sides(cell) {
            let is_wet = level > terrain.elevation[side] && is_land(terrain, side);
            if is_wet && level > surface[side] {
                surface[side] = level;
                open.push_back(side);
            }
        }
    }
    let land = (0..surface.len()).filter(|&it| is_land(terrain, it));
    let depths = land.map(|it| (it, surface[it] - terrain.elevation[it]));
    depths.filter(|&(_, depth)| depth > 0.0).collect()
}

/// Saved barriers that cannot be.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvalidFloodBarriers;

/// Whether barriers are put up in floods, and what the city owes for that.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FloodBarriers {
    on_call: bool,
    owed: f64,
}

impl FloodBarriers {
    pub(crate) fn load(saved: Option<SavedFloodBarriers>) -> Result<Self, InvalidFloodBarriers> {
        let Some(SavedFloodBarriers { on_call, owed }) = saved else {
            return Ok(Self::default());
        };
        if !owed.is_finite() || owed < 0.0 {
            return Err(InvalidFloodBarriers);
        }
        Ok(Self { on_call, owed })
    }

    /// Nothing if there are none and all is paid.
    pub(crate) fn saved(&self) -> Option<SavedFloodBarriers> {
        let Self { on_call, owed } = *self;
        (*self != Self::default()).then_some(SavedFloodBarriers { on_call, owed })
    }

    pub fn is_on_call(&self) -> bool {
        self.on_call
    }

    /// What the treasury has not paid yet.
    pub fn owed(&self) -> f64 {
        self.owed
    }

    pub(crate) fn set_on_call(&mut self, on_call: bool) {
        self.on_call = on_call;
    }

    pub(crate) fn work(&mut self, cost: f64) {
        self.owed += cost;
    }

    /// Hands over the bill.
    pub(crate) fn settle(&mut self) -> f64 {
        std::mem::take(&mut self.owed)
    }

    /// How high the water still counts where they are.
    pub(crate) fn hold_back(&self, level: f64) -> f64 {
        if self.on_call {
            level - HELD_BACK
        } else {
            level
        }
    }
}

/// What barriers cost in each round of a flood.
pub fn barrier_cost(banks: usize) -> f64 {
    COST + COST_PER_BANK * banks as f64
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::city::City;

    #[test]
    fn floods_come_in_some_springs_and_with_notice() {
        let all: Vec<_> = (0..300)
            .filter_map(|year| Some((year, Flood::of_year(7, year)?)))
            .collect();
        assert!((80..150).contains(&all.len()), "{}", all.len());
        for (year, flood) in &all {
            assert!(*year > 0);
            let start = flood.start - year * TICKS_PER_YEAR;
            assert!((150..250).contains(&start) && start.is_multiple_of(TICKS_PER_ROUND));
            assert!((50..=80).contains(&(flood.end - flood.start)));
            assert!((MILDEST..=WORST).contains(&flood.rise));
            assert_eq!(Flood::at(7, flood.start), Some(*flood));
            assert_eq!(Flood::at(7, flood.end - 1), Some(*flood));
            assert_eq!(Flood::at(7, flood.start - 1), None);
            assert_eq!(Flood::at(7, flood.end), None);
            assert_eq!(Flood::coming(7, flood.start - NOTICE), Some(*flood));
            assert_eq!(Flood::coming(7, flood.start - NOTICE - 1), None);
            assert_eq!(Flood::coming(7, flood.start), None);
            // Rivers do not rise while they run dry.
            for tick in flood.start..flood.end {
                assert_eq!(Drought::at(7, tick), None);
            }
        }
    }

    #[test]
    fn the_water_rises_stays_and_falls_in_rounds() {
        let flood = Flood {
            start: 800,
            end: 860,
            rise: 4.0,
        };
        let levels: Vec<_> = (800..860).map(|tick| flood.level(tick)).collect();
        let rounds: Vec<_> = levels.chunks(10).map(|it| it[0]).collect();
        assert!(levels.chunks(10).all(|it| it.iter().all(|&at| at == it[0])));
        assert_eq!(rounds, [2.8, 3.4, 4.0, 4.0, 3.4, 2.8]);
    }

    /// Land of this height, with a river of height 0 in the first column.
    fn beside_a_river(width: usize, rows: &[f64]) -> Terrain {
        let city = City::mountain_valley().ok().unwrap();
        let mut terrain = city.world.terrain().clone();
        let count = terrain.grid.len();
        let at = |cell: usize| (cell % terrain.grid.width, cell / terrain.grid.width);
        for cell in 0..count {
            let (x, y) = at(cell);
            terrain.surface_water[cell] = if x == 0 && y < rows.len() / width {
                2
            } else {
                0
            };
            terrain.elevation[cell] = if x < width {
                rows.get(y * width + x).copied().unwrap_or(100.0)
            } else {
                100.0
            };
        }
        terrain
    }

    #[test]
    fn water_gets_less_deep_away_from_the_river() {
        let terrain = beside_a_river(4, &[0.0, 3.0, 3.0, 3.5]);
        let depths = depths(&terrain, 4.0);
        assert_eq!(depths, BTreeMap::from([(1, 0.75), (2, 0.5)]));
        assert!(super::depths(&terrain, 3.0).is_empty());
    }

    #[test]
    fn high_ground_keeps_dry_what_is_behind_it() {
        let open = beside_a_river(4, &[0.0, 3.0, 3.0, 3.0]);
        assert!(depths(&open, 4.5).contains_key(&3));
        let dam = beside_a_river(4, &[0.0, 5.0, 3.0, 3.0]);
        assert!(depths(&dam, 4.5).is_empty());
        // Unless the water finds a way around.
        let width = open.grid.width;
        let gap = beside_a_river(4, &[0.0, 5.0, 3.0, 3.0, 0.0, 3.0, 3.0, 3.0]);
        let depths = depths(&gap, 4.5);
        assert_eq!(depths.get(&2), Some(&0.75));
        assert_eq!(depths.get(&(width + 1)), Some(&1.25));
        assert_eq!(depths.get(&1), None);
    }

    #[test]
    fn only_rivers_and_lakes_rise() {
        let coast = City::starter().ok().unwrap();
        assert!(!has_water(coast.world.terrain()));
        assert!(depths(coast.world.terrain(), WORST).is_empty());
        let valley = City::mountain_valley().ok().unwrap();
        let terrain = valley.world.terrain();
        assert!(has_water(terrain));
        assert!((200..500).contains(&banks(terrain)), "{}", banks(terrain));
        let [mild, bad] = [MILDEST, WORST].map(|it| depths(terrain, it).len());
        assert!(mild > 100 && bad > 2 * mild && bad < 3000, "{mild} {bad}");
        assert!(depths(terrain, MILDEST - HELD_BACK).is_empty());
    }

    #[test]
    fn impossible_barriers_are_refused() {
        let load = |owed| {
            let on_call = true;
            FloodBarriers::load(Some(SavedFloodBarriers { on_call, owed }))
        };
        assert!(load(12.5).is_ok());
        for owed in [-1.0, f64::NAN, f64::INFINITY] {
            assert_eq!(load(owed), Err(InvalidFloodBarriers));
        }
        assert_eq!(FloodBarriers::load(None).unwrap().saved(), None);
    }
}
