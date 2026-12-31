//! What makes the air dirty, where the wind carries it, and what it does to people. Nothing
//! here is saved but whether factories need filters, as all else follows from what goes on
//! in the city.

use crate::ecs::Workers;
use prism_world::js_math::{clamp01, round};

use crate::weather::hash_unit;

/// What dirties the air.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Dirt {
    Factories,
    /// Power stations that burn gas.
    Stations,
    Traffic,
    Waste,
}

/// In the order in which they are declared.
pub const DIRT: [Dirt; 4] = [Dirt::Factories, Dirt::Stations, Dirt::Traffic, Dirt::Waste];

/// For each worker in a factory.
pub(crate) const PER_JOB: f64 = 1.0;
/// For each unit of power from gas.
pub(crate) const PER_UNIT: f64 = 0.6;
/// For each vehicle on a street.
pub(crate) const PER_VEHICLE: f64 = 1.0;
/// For each waste depot.
pub(crate) const PER_DEPOT: f64 = 40.0;
/// What filters let through.
pub const FILTERED: f64 = 0.4;
/// What filters cost a factory for each worker, in a cycle of work.
pub(crate) const FILTER_COST: f64 = 0.04;

/// Amounts are counted in parts of this size.
const GRAIN: f64 = 1_024.0;
/// Dirt spreads in as many steps, each time over a square that reaches so far.
const STEPS: usize = 3;
const REACH: usize = 3;
/// How many cells the wind carries it.
const DRIFT: isize = 3;
/// The wind of a season comes from one direction.
const SEASON: u64 = 150;
/// What trees and parks take out of the air if they are everywhere.
const CLEANED: f64 = 0.4;
/// So much dirt means an index of 50.
const HALF: f64 = 3.0;

/// Air is bad from this index on.
pub const BAD: f64 = 40.0;
/// Up to `HARMLESS` it does nobody any harm, and from `WORST` on it is not worse.
const HARMLESS: f64 = 15.0;
const WORST: f64 = 75.0;

/// How much more often people in the worst air need a doctor, for each of them.
pub(crate) const ILLNESS: f64 = 0.02;
/// How much less satisfied with their health they are.
pub(crate) const WORRY: f64 = 0.5;
/// How much worse a place the worst air makes a neighborhood, as builders see it.
pub(crate) const LOSS: f64 = 0.3;

/// Where the wind comes from, by eighths of a turn from north over east.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Wind(usize);

impl Wind {
    pub fn at(seed: u32, tick: u64) -> Self {
        Self((hash_unit(seed, tick / SEASON, "wind-from") * 8.0) as usize % 8)
    }

    pub fn name(self) -> &'static str {
        [
            "north",
            "northeast",
            "east",
            "southeast",
            "south",
            "southwest",
            "west",
            "northwest",
        ][self.0]
    }

    /// How far it carries the air to the east and to the south.
    fn drift(self) -> (isize, isize) {
        let slant = DRIFT * 2 / 3;
        [
            (0, DRIFT),
            (-slant, slant),
            (-DRIFT, 0),
            (-slant, -slant),
            (0, -DRIFT),
            (slant, -slant),
            (DRIFT, 0),
            (slant, slant),
        ][self.0]
    }
}

/// Amounts for all cells of a map. They are whole numbers, so that sums are exact.
#[derive(Clone, Debug)]
pub(crate) struct Layer {
    width: usize,
    amounts: Vec<u64>,
}

impl Layer {
    pub fn new(width: usize, height: usize) -> Self {
        Self {
            width,
            amounts: vec![0; width * height],
        }
    }

    pub fn add(&mut self, cell: usize, amount: f64) {
        self.amounts[cell] += round(amount * GRAIN) as u64;
    }

    /// Adds up what is in each cell and up to `REACH` away in its row. Nothing comes from
    /// outside of the map.
    fn mix_rows(&mut self) {
        let mut before = vec![0; self.width];
        for row in self.amounts.chunks_exact_mut(self.width) {
            before.copy_from_slice(row);
            let mut sum = before.iter().take(REACH).sum::<u64>();
            for (x, amount) in row.iter_mut().enumerate() {
                sum += before.get(x + REACH).copied().unwrap_or(0);
                *amount = sum;
                if let Some(gone) = x.checked_sub(REACH) {
                    sum -= before[gone];
                }
            }
        }
    }

    /// The same in columns.
    fn mix_columns(&mut self) {
        let before = self.amounts.clone();
        let row = |y: usize| before.chunks_exact(self.width).nth(y);
        let mut sums = vec![0; self.width];
        for y in 0..REACH {
            for (sum, it) in sums.iter_mut().zip(row(y).unwrap_or_default()) {
                *sum += it;
            }
        }
        for (y, now) in self.amounts.chunks_exact_mut(self.width).enumerate() {
            for (sum, it) in sums.iter_mut().zip(row(y + REACH).unwrap_or_default()) {
                *sum += it;
            }
            now.copy_from_slice(&sums);
            let gone = y.checked_sub(REACH).and_then(row);
            for (sum, it) in sums.iter_mut().zip(gone.unwrap_or_default()) {
                *sum -= it;
            }
        }
    }

    /// What is left of it in each cell after it spread, with the wind if there is any.
    fn spread(mut self, wind: Option<Wind>) -> Vec<f64> {
        for _ in 0..STEPS {
            self.mix_rows();
            self.mix_columns();
        }
        let mixed = (2 * REACH + 1).pow(2 * STEPS as u32) as f64;
        let height = self.amounts.len() / self.width;
        let (east, south) = wind.map_or((0, 0), Wind::drift);
        let inside = |at: isize, end: usize| usize::try_from(at).ok().filter(|&it| it < end);
        let from = |cell: usize| {
            let x = inside((cell % self.width) as isize - east, self.width)?;
            let y = inside((cell / self.width) as isize - south, height)?;
            Some(self.amounts[y * self.width + x] as f64 / mixed / GRAIN)
        };
        (0..self.amounts.len())
            .map(|cell| from(cell).unwrap_or(0.0))
            .collect()
    }
}

/// The air over a city.
#[derive(Clone, Debug)]
pub struct Air {
    /// By cell, as in `DIRT`.
    dirt: [Vec<f64>; 4],
}

impl Air {
    /// `dirt` is what comes out in each cell, as in `DIRT`, and `green` has 1 for trees.
    pub(crate) fn of(workers: &Workers, dirt: [Layer; 4], green: Layer, wind: Wind) -> Self {
        let [factories, stations, traffic, waste] = dirt;
        let layers = [green, factories, stations, traffic, waste];
        let spread = workers.map(
            layers.len(),
            || (),
            |(), at| {
                let wind = (at > 0).then_some(wind);
                layers[at].clone().spread(wind)
            },
        );
        let mut spread = spread.into_iter();
        let green = spread.next().unwrap_or_default();
        let dirt = [(); 4].map(|()| {
            let mut all = spread.next().unwrap_or_default();
            for (amount, green) in all.iter_mut().zip(&green) {
                *amount *= 1.0 - CLEANED * clamp01(*green);
            }
            all
        });
        Self { dirt }
    }

    /// How dirty the air is, from 0 to 100.
    pub fn index(&self, cell: usize) -> f64 {
        let all = self.dirt.iter().fold(0.0, |sum, it| sum + it[cell]);
        100.0 * all / (all + HALF)
    }

    /// How much harm it does, from 0 to 1.
    pub fn harm(&self, cell: usize) -> f64 {
        clamp01((self.index(cell) - HARMLESS) / (WORST - HARMLESS))
    }

    /// What makes it dirty and which part each has, the most first.
    pub fn sources(&self, cell: usize) -> Vec<(Dirt, f64)> {
        parts(self.dirt.each_ref().map(|it| it[cell]))
    }

    /// The same for the air that people breathe, with how many live in which cells.
    pub fn sources_for(&self, people: &[(usize, f64)]) -> Vec<(Dirt, f64)> {
        let sum = |it: &Vec<f64>| people.iter().fold(0.0, |sum, at| sum + at.1 * it[at.0]);
        parts(self.dirt.each_ref().map(sum))
    }
}

fn parts(amounts: [f64; 4]) -> Vec<(Dirt, f64)> {
    let total = amounts.iter().fold(0.0, |sum, it| sum + it);
    let parts = DIRT.into_iter().zip(amounts);
    let mut parts: Vec<_> = parts
        .filter(|it| it.1 > 0.0)
        .map(|(dirt, amount)| (dirt, amount / total))
        .collect();
    parts.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    parts
}

#[cfg(test)]
mod tests {
    use super::*;

    const WIDTH: usize = 40;
    const HEIGHT: usize = 30;
    const MIDDLE: usize = 15 * WIDTH + 20;

    fn with(amount: f64, green: f64, wind: Wind) -> Air {
        let empty = || Layer::new(WIDTH, HEIGHT);
        let (mut factories, mut trees) = (empty(), empty());
        factories.add(MIDDLE, amount);
        for cell in 0..WIDTH * HEIGHT {
            trees.add(cell, green);
        }
        Air::of(
            &Workers::default(),
            [factories, empty(), empty(), empty()],
            trees,
            wind,
        )
    }

    #[test]
    fn dirt_spreads_and_nothing_of_it_is_lost_far_from_the_border() {
        let air = with(100.0, 0.0, Wind(0));
        let sum = air.dirt[0].iter().sum::<f64>();
        assert!((sum - 100.0).abs() < 1e-9, "{sum}");
        assert!(air.dirt[0].iter().all(|&it| it >= 0.0));
        assert_eq!(air.index(0), 0.0, "too far away");
        assert_eq!(air.sources(MIDDLE), [(Dirt::Factories, 1.0)]);
        assert!(air.sources(0).is_empty());
    }

    #[test]
    fn the_wind_carries_it() {
        // From the west to the east.
        let air = with(100.0, 0.0, Wind(6));
        let worst = (0..WIDTH * HEIGHT).max_by(|&a, &b| air.index(a).total_cmp(&air.index(b)));
        assert_eq!(worst, Some(MIDDLE + 3));
        assert!(air.index(MIDDLE + 5) > air.index(MIDDLE - 5));
        // From the northeast to the southwest.
        let air = with(100.0, 0.0, Wind(1));
        assert!(air.index(MIDDLE - 4 + 4 * WIDTH) > air.index(MIDDLE + 4 - 4 * WIDTH));
    }

    #[test]
    fn trees_clean_it_and_more_dirt_is_worse() {
        let index = |amount, green| with(amount, green, Wind(0)).index(MIDDLE);
        assert!(index(200.0, 1.0) < index(200.0, 0.0));
        assert!(index(200.0, 0.0) > index(100.0, 0.0));
        assert!(index(1e9, 0.0) <= 100.0);
        let harm = |amount| with(amount, 0.0, Wind(0)).harm(MIDDLE);
        assert_eq!(harm(1.0), 0.0);
        assert_eq!(harm(1e9), 1.0);
    }

    #[test]
    fn the_wind_turns_with_the_seasons() {
        for tick in 0..150 {
            assert_eq!(Wind::at(3, tick), Wind::at(3, 0));
        }
        let mut seen: Vec<_> = (0..100).map(|it| Wind::at(3, it * 150).name()).collect();
        seen.sort_unstable();
        seen.dedup();
        assert_eq!(seen.len(), 8);
    }
}
