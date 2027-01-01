//! What makes the air dirty, where the wind carries it, and what it does to people. Dirt stays in
//! the air until it falls, rain washes it out, trees take it or it leaves the map.

use crate::Invalid;
use prism_domain::air::{SavedAir, SavedDirtFlows, SavedDirtyCells};
use prism_world::drainage::Grid;
use prism_world::js_math::{clamp01, round};

use crate::ecs::Workers;
use crate::spreading::{Flows, GRAIN, Step, parts, spread};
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

/// How much of the dirt in a cell moves to each neighbor in a tick without wind.
const MIXES: f64 = 0.18;
/// How much more than that goes to where the strongest wind blows, and how much less comes back.
const BLOWN: f64 = 0.09;
/// The share that falls to the ground in a tick, and what the worst storm washes out.
const FALLS: f64 = 0.018;
const WASHED: f64 = 0.06;
/// What trees and parks take in a tick where they are.
const CLEANED: f64 = 0.015;
/// What a source of one emits in a tick, so that there is one in the air on average. In dry
/// weather, which is most of the time, dirt stays for longer.
const EMITTED: f64 = 0.0237;
/// The wind of a season comes from one direction.
const SEASON: u64 = 150;
/// More than this in a cell cannot be, in parts.
const FULL: u64 = 1 << 40;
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

    /// Where it blows, to the east and to the south.
    fn blows(self) -> (f64, f64) {
        let slant = std::f64::consts::FRAC_1_SQRT_2;
        [
            (0.0, 1.0),
            (-slant, slant),
            (-1.0, 0.0),
            (-slant, -slant),
            (0.0, -1.0),
            (slant, -slant),
            (1.0, 0.0),
            (slant, slant),
        ][self.0]
    }
}

/// What the weather does to the air.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Breeze {
    pub wind: Wind,
    /// From 0 to 1.
    pub strength: f64,
    /// From 0, dry, to 1, a storm.
    pub wetness: f64,
}

impl Breeze {
    fn step(self) -> Step {
        let (east, south) = self.wind.blows();
        let to = |along: f64| parts(MIXES + BLOWN * self.strength * along);
        Step {
            to: [to(-south), to(east), to(south), to(-east)],
            falls: parts(FALLS),
            washed: parts(WASHED * self.wetness),
        }
    }
}

/// Amounts for all cells of a map.
#[derive(Clone, Debug)]
pub(crate) struct Layer(Vec<u64>);

impl Layer {
    pub fn new(cells: usize) -> Self {
        Self(vec![0; cells])
    }

    pub fn add(&mut self, cell: usize, amount: f64) {
        self.0[cell] += round(amount * EMITTED * GRAIN as f64) as u64;
    }

    #[cfg(test)]
    pub fn total(&self) -> u64 {
        self.0.iter().sum()
    }
}

/// All of it as if it came from one kind of source.
pub(crate) fn as_one([mut all, stations, traffic, waste]: [Layer; 4]) -> [Layer; 4] {
    let others = [stations, traffic, waste].map(|other| {
        for (all, other) in all.0.iter_mut().zip(&other.0) {
            *all += other;
        }
        Layer::new(other.0.len())
    });
    let [stations, traffic, waste] = others;
    [all, stations, traffic, waste]
}

/// The share of the dirt that trees take in a tick where so much is green, from 0 to 1.
pub(crate) fn cleaning(green: f64) -> u64 {
    parts(CLEANED * clamp01(green))
}

/// The air over a city, with what is in it.
#[derive(Clone, Debug, PartialEq)]
pub struct Air {
    width: usize,
    /// By cell, as in `DIRT`, in parts of `GRAIN`.
    dirt: [Vec<u64>; 4],
    /// What came and went in the last round.
    went: Flows,
}

impl Air {
    pub(crate) fn clean(grid: Grid) -> Self {
        Self {
            width: grid.width,
            dirt: [(); 4].map(|()| vec![0; grid.len()]),
            went: Flows::default(),
        }
    }

    pub(crate) fn load(saved: Option<SavedAir>, grid: Grid) -> Result<Self, Invalid> {
        let mut air = Self::clean(grid);
        let Some(saved) = saved else {
            return Ok(air);
        };
        let SavedAir {
            factories,
            stations,
            traffic,
            waste,
            went,
        } = saved;
        for (dirt, saved) in air
            .dirt
            .iter_mut()
            .zip([factories, stations, traffic, waste])
        {
            // Row by row, and each once.
            let mut free = 0;
            for SavedDirtyCells { x, y, dirt: here } in saved {
                let fits = x < grid.width && y < grid.height && here.len() <= grid.width - x;
                let first = fits.then(|| y * grid.width + x).ok_or(Invalid("air"))?;
                let is_valid = |it: &u64| (1..FULL).contains(it);
                if first < free || here.is_empty() || !here.iter().all(is_valid) {
                    return Err(Invalid("air"));
                }
                free = first + here.len();
                dirt[first..free].copy_from_slice(&here);
            }
        }
        let SavedDirtFlows {
            came,
            fell,
            washed,
            taken,
            left,
        } = went;
        let most = FULL * grid.len() as u64;
        if [came, fell, washed, taken, left]
            .iter()
            .any(|&it| it > most)
        {
            return Err(Invalid("air"));
        }
        air.went = Flows {
            came,
            fell,
            washed,
            taken,
            left,
        };
        if air == Self::clean(grid) {
            return Err(Invalid("air"));
        }
        Ok(air)
    }

    pub(crate) fn saved(&self) -> Option<SavedAir> {
        let cells = |dirt: &Vec<u64>| {
            let rows = dirt.chunks_exact(self.width).enumerate();
            let runs = rows.flat_map(|(y, row)| {
                let mut x = 0;
                row.chunk_by(|a, b| (*a > 0) == (*b > 0))
                    .filter_map(move |run| {
                        let first = x;
                        x += run.len();
                        (run[0] > 0).then(|| SavedDirtyCells {
                            x: first,
                            y,
                            dirt: run.to_vec(),
                        })
                    })
            });
            runs.collect::<Vec<_>>()
        };
        let [factories, stations, traffic, waste] = self.dirt.each_ref().map(cells);
        let Flows {
            came,
            fell,
            washed,
            taken,
            left,
        } = self.went;
        let saved = SavedAir {
            factories,
            stations,
            traffic,
            waste,
            went: SavedDirtFlows {
                came,
                fell,
                washed,
                taken,
                left,
            },
        };
        (saved != SavedAir::default()).then_some(saved)
    }

    /// Lets so many ticks pass. `emitted` is what comes out in each cell in a tick, as in `DIRT`,
    /// and `green` what trees take, see `cleaning`.
    pub(crate) fn pass(
        &mut self,
        workers: &Workers,
        emitted: &[Layer; 4],
        green: &[u64],
        breeze: Breeze,
        ticks: usize,
    ) {
        let before = std::mem::take(&mut self.dirt);
        let is_clean = |all: &[u64]| all.iter().all(|&it| it == 0);
        let after = workers.map(
            before.len(),
            || (),
            |(), at| {
                let (mut dirt, emitted) = (before[at].clone(), &emitted[at].0);
                let flows = if is_clean(&dirt) && is_clean(emitted) {
                    Flows::default()
                } else {
                    spread(&mut dirt, self.width, emitted, green, breeze.step(), ticks)
                };
                (dirt, flows)
            },
        );
        self.went = after.iter().map(|it| it.1).sum();
        for (dirt, (after, _)) in self.dirt.iter_mut().zip(after) {
            *dirt = after;
        }
    }

    /// The same air as if all dirt came from one kind of source. What could be is faster to find
    /// out with it.
    pub(crate) fn as_one(&self) -> Self {
        Self {
            dirt: as_one(self.dirt.clone().map(Layer)).map(|it| it.0),
            ..*self
        }
    }

    /// What came and went in the last round.
    pub fn went(&self) -> Flows {
        self.went
    }

    /// How much dirt is in a cell, by what it is from.
    fn amounts(&self, cell: usize) -> [f64; 4] {
        self.dirt
            .each_ref()
            .map(|it| it[cell] as f64 / GRAIN as f64)
    }

    /// How dirty the air is, from 0 to 100.
    pub fn index(&self, cell: usize) -> f64 {
        let all = self.dirt.iter().map(|it| it[cell]).sum::<u64>() as f64 / GRAIN as f64;
        100.0 * all / (all + HALF)
    }

    /// How much harm it does, from 0 to 1.
    pub fn harm(&self, cell: usize) -> f64 {
        clamp01((self.index(cell) - HARMLESS) / (WORST - HARMLESS))
    }

    /// What makes it dirty and which part each has, the most first.
    pub fn sources(&self, cell: usize) -> Vec<(Dirt, f64)> {
        shares(self.amounts(cell))
    }

    /// The same for the air that people breathe, with how many live in which cells.
    pub fn sources_for(&self, people: &[(usize, f64)]) -> Vec<(Dirt, f64)> {
        let sum = |it: &Vec<u64>| {
            let breathed = people.iter().map(|&(cell, many)| many * it[cell] as f64);
            breathed.fold(0.0, |sum, it| sum + it)
        };
        shares(self.dirt.each_ref().map(sum))
    }
}

fn shares(amounts: [f64; 4]) -> Vec<(Dirt, f64)> {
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

    const GRID: Grid = Grid {
        width: 60,
        height: 50,
    };
    const MIDDLE: usize = 25 * GRID.width + 30;
    const CALM: Breeze = Breeze {
        wind: Wind(0),
        strength: 0.0,
        wetness: 0.087,
    };

    fn emitted(cell: usize, amount: f64) -> [Layer; 4] {
        let mut all = [(); 4].map(|()| Layer::new(GRID.len()));
        all[0].add(cell, amount);
        all
    }

    /// The air after a source in the middle was there for long.
    fn with(amount: f64, green: f64, breeze: Breeze) -> Air {
        let mut air = Air::clean(GRID);
        let green = vec![cleaning(green); GRID.len()];
        let workers = Workers::default();
        air.pass(&workers, &emitted(MIDDLE, amount), &green, breeze, 300);
        air
    }

    fn all(air: &Air) -> f64 {
        (0..GRID.len())
            .map(|cell| air.amounts(cell)[0])
            .sum::<f64>()
    }

    #[test]
    fn a_source_keeps_as_much_in_the_air_as_it_counts() {
        let air = with(100.0, 0.0, CALM);
        assert!((all(&air) - 100.0).abs() < 2.0, "{}", all(&air));
        assert_eq!(air.sources(MIDDLE), [(Dirt::Factories, 1.0)]);
        assert_eq!(air.index(0), 0.0, "too far away");
        assert!(air.sources(0).is_empty());
        // Without wind it is the same on all sides.
        assert_eq!(air.index(MIDDLE - 4), air.index(MIDDLE + 4));
        let went = air.went();
        assert!(went.fell > went.washed && went.washed > 0);
        assert_eq!((went.taken, went.left), (0, 0));
    }

    #[test]
    fn dirt_stays_for_a_while_after_its_source_is_gone() {
        let mut air = with(100.0, 0.0, CALM);
        let green = vec![0; GRID.len()];
        let mut later = |ticks| {
            let workers = Workers::default();
            air.pass(&workers, &emitted(MIDDLE, 0.0), &green, CALM, ticks);
            all(&air)
        };
        let after = [later(10), later(40), later(600), later(10)];
        assert!((after[0] - 79.0).abs() < 3.0, "{after:?}");
        assert!((after[1] - 31.0).abs() < 3.0, "{after:?}");
        assert_eq!(after[2], 0.0);
        assert_eq!(air.saved().map(|it| it.factories), None);
    }

    #[test]
    fn the_wind_carries_it() {
        let blowing = |from| Breeze {
            wind: Wind(from),
            strength: 1.0,
            ..CALM
        };
        // From the west to the east.
        let air = with(100.0, 0.0, blowing(6));
        assert!(air.index(MIDDLE + 6) > 2.0 * air.index(MIDDLE - 6));
        assert_eq!(
            air.index(MIDDLE + 6 * GRID.width),
            air.index(MIDDLE - 6 * GRID.width)
        );
        // From the northeast to the southwest.
        let air = with(100.0, 0.0, blowing(1));
        assert!(air.index(MIDDLE - 4 + 4 * GRID.width) > air.index(MIDDLE + 4 - 4 * GRID.width));
        // It leaves the map at the edge.
        let mut air = Air::clean(GRID);
        let green = vec![0; GRID.len()];
        let here = emitted(10 * GRID.width, 100.0);
        air.pass(&Workers::default(), &here, &green, blowing(2), 300);
        assert!(air.went().left > air.went().fell);
        assert!(all(&air) < 50.0);
    }

    #[test]
    fn rain_and_trees_clean_it_and_more_dirt_is_worse() {
        let index = |amount, green| with(amount, green, CALM).index(MIDDLE);
        assert!(index(200.0, 1.0) < index(200.0, 0.0));
        assert!(index(200.0, 0.0) > index(100.0, 0.0));
        assert!(index(1e6, 0.0) <= 100.0);
        let storm = Breeze {
            wetness: 1.0,
            ..CALM
        };
        assert!(all(&with(100.0, 0.0, storm)) < 50.0);
        assert!((all(&with(100.0, 1.0, CALM)) - 60.0).abs() < 2.0);
        let harm = |amount| with(amount, 0.0, CALM).harm(MIDDLE);
        assert_eq!(harm(1.0), 0.0);
        assert_eq!(harm(1e6), 1.0);
    }

    #[test]
    fn saves_have_all_of_it_and_refuse_what_cannot_be() {
        let air = with(100.0, 0.5, CALM);
        let saved = air.saved().unwrap();
        assert_eq!(Air::load(Some(saved.clone()), GRID), Ok(air));
        assert_eq!(Air::load(None, GRID), Ok(Air::clean(GRID)));
        assert_eq!(Air::clean(GRID).saved(), None);
        let changes: [&dyn Fn(&mut SavedAir); 7] = [
            &|it| *it = SavedAir::default(),
            &|it| it.factories[0].x = GRID.width,
            &|it| it.factories[0].y = GRID.height,
            &|it| it.factories[0].dirt = vec![1; GRID.width + 1],
            &|it| it.factories[0].dirt[0] = 0,
            &|it| it.factories[0].dirt[0] = u64::MAX,
            &|it| it.factories.swap(0, 1),
        ];
        for (at, change) in changes.iter().enumerate() {
            let mut bad = saved.clone();
            change(&mut bad);
            assert_eq!(Air::load(Some(bad), GRID), Err(Invalid("air")), "{at}");
        }
    }

    #[test]
    fn what_could_be_is_the_same_with_one_kind_of_dirt() {
        let mut air = with(100.0, 0.0, CALM);
        air.dirt[2] = air.dirt[0].clone();
        let one = air.as_one();
        for cell in 0..GRID.len() {
            assert_eq!(one.index(cell), air.index(cell));
        }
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
