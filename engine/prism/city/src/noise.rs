//! How the noise of streets spreads from cell to cell. Walls and trees take some of it. Noise does
//! not stay: it is worked out from the traffic of now, and nothing is saved.

use prism_world::js_math::{clamp01, round};

use crate::spreading::{GRAIN, Step, parts, spread};

/// More vehicles than this are not louder.
const LOUDEST_VEHICLES: f64 = 10_000.0;
const FULL_SPEED: f64 = 4.0;
/// So many vehicles nearby are half as loud as can be.
const HALF_LOUD: f64 = 8.0;
/// So many times noise goes on to the next cells. None is heard farther away.
pub(crate) const HEARD: usize = 16;
/// The share of the noise that goes on to each neighbor, and that is lost each time.
const GOES_ON: f64 = 0.2;
const FADES: f64 = 0.08;
/// What a building and what trees take of the noise in their cell, on top of that.
const WALLS: f64 = 0.15;
const TREES: f64 = 0.06;

/// How loud a street is, in cars that pass at half of the full speed.
pub(crate) fn loudness(vehicles: f64, cells_per_second: f64) -> f64 {
    f64::min(LOUDEST_VEHICLES, vehicles) * (0.5 + clamp01(cells_per_second / FULL_SPEED))
}

/// What takes noise in a cell.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Cover {
    Open,
    Trees,
    Walls,
}

/// A part of a map, in which noise spreads.
#[derive(Clone, Debug)]
pub(crate) struct Field {
    width: usize,
    /// In parts of `GRAIN`.
    made: Vec<u64>,
    dampened: Vec<u64>,
}

impl Field {
    pub fn new(width: usize, cover: impl Iterator<Item = Cover>) -> Self {
        let dampened = cover.map(|it| match it {
            Cover::Open => 0,
            Cover::Trees => parts(TREES),
            Cover::Walls => parts(WALLS),
        });
        let dampened: Vec<_> = dampened.collect();
        Self {
            width,
            made: vec![0; dampened.len()],
            dampened,
        }
    }

    /// Adds noise that is made in a cell.
    pub fn add(&mut self, cell: usize, loudness: f64) {
        self.made[cell] += round(loudness * GRAIN as f64) as u64;
    }

    /// How loud it is in each cell, from 0 to 100.
    pub fn spread(&self) -> Vec<f64> {
        let step = Step {
            to: [parts(GOES_ON); 4],
            falls: parts(FADES),
            washed: 0,
        };
        let mut heard = vec![0; self.made.len()];
        spread(
            &mut heard,
            self.width,
            &self.made,
            &self.dampened,
            step,
            HEARD,
        );
        let index = heard.into_iter().map(|heard| {
            let heard = heard as f64 / GRAIN as f64;
            100.0 * heard / (heard + HALF_LOUD)
        });
        index.collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WIDTH: usize = 41;
    const MIDDLE: usize = 20 * WIDTH + 20;

    /// The noise of one loud place, with something in the column three cells east of it.
    fn heard(screen: Cover) -> Vec<f64> {
        let cover = (0..WIDTH * WIDTH).map(|cell| {
            if cell % WIDTH == 23 {
                screen
            } else {
                Cover::Open
            }
        });
        let mut field = Field::new(WIDTH, cover);
        field.add(MIDDLE, 40.0);
        field.spread()
    }

    #[test]
    fn noise_gets_weaker_with_the_distance() {
        let heard = heard(Cover::Open);
        for way in 0..8 {
            let [here, next] = [way, way + 1].map(|it| heard[MIDDLE + it]);
            assert!(here > next, "{way}: {here} {next}");
            assert_eq!(heard[MIDDLE - way], here);
        }
        assert!(heard[MIDDLE] > 60.0 && heard[MIDDLE + 6] < 15.0);
        assert_eq!(heard[MIDDLE + HEARD], 0.0);
    }

    #[test]
    fn it_is_quieter_behind_walls_and_a_little_behind_trees() {
        let [open, trees, walls] = [Cover::Open, Cover::Trees, Cover::Walls].map(heard);
        let behind = MIDDLE + 5;
        assert!(open[behind] > trees[behind] && trees[behind] > walls[behind]);
        assert!(
            walls[behind] < 0.75 * open[behind],
            "{} {}",
            walls[behind],
            open[behind]
        );
        // On the other side it is almost as loud as before.
        assert!((open[MIDDLE - 5] - walls[MIDDLE - 5]).abs() < 0.5);
    }

    #[test]
    fn noise_is_not_louder_than_can_be() {
        let mut field = Field::new(WIDTH, (0..WIDTH * WIDTH).map(|_| Cover::Open));
        for _ in 0..100 {
            field.add(MIDDLE, loudness(1e9, 1e9));
        }
        let all = field.spread();
        assert!(all.iter().all(|it| (0.0..=100.0).contains(it)));
        assert!(all[MIDDLE] > 99.0);
    }
}
