//! How something in the air moves from cell to cell. Amounts are whole numbers: whatever comes in
//! is still there, went somewhere that can be named, or left the map.

use std::iter::Sum;
use std::ops::AddAssign;

/// So many parts make one unit.
pub(crate) const GRAIN: u64 = 1 << 18;
/// Shares are counted in parts of this size.
const WHOLE: f64 = 65_536.0;
/// Less than this falls to the ground at once, or traces would stay forever.
const DUST: u64 = 64;

/// A share from 0 to 1 as whole parts.
pub(crate) fn parts(share: f64) -> u64 {
    (share * WHOLE).round() as u64
}

/// What happens in a step to what is in each cell, in parts of it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Step {
    /// What moves to the cells in the north, east, south and west. Together less than all.
    pub to: [u64; 4],
    /// What falls to the ground.
    pub falls: u64,
    /// What rain washes out.
    pub washed: u64,
}

/// Where everything went, in the parts of `GRAIN`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Flows {
    pub came: u64,
    pub fell: u64,
    pub washed: u64,
    /// By trees.
    pub taken: u64,
    /// Over the edge of the map.
    pub left: u64,
}

impl Flows {
    /// All that is no longer in the air.
    pub fn gone(&self) -> u64 {
        self.fell + self.washed + self.taken + self.left
    }
}

impl AddAssign for Flows {
    fn add_assign(&mut self, other: Self) {
        self.came += other.came;
        self.fell += other.fell;
        self.washed += other.washed;
        self.taken += other.taken;
        self.left += other.left;
    }
}

impl Sum for Flows {
    fn sum<I: Iterator<Item = Self>>(all: I) -> Self {
        all.fold(Self::default(), |mut sum, it| {
            sum += it;
            sum
        })
    }
}

fn share(amount: u64, parts: u64) -> u64 {
    (amount * parts) >> 16
}

/// Lets something come in and spread for so many steps. `sources` is what comes in each step, and
/// `green` the share that trees take out in each cell, in parts. The land outside of the map is
/// clean.
pub(crate) fn spread(
    amounts: &mut [u64],
    width: usize,
    sources: &[u64],
    green: &[u64],
    step: Step,
    steps: usize,
) -> Flows {
    let height = amounts.len() / width;
    // There is a cell more on each side, so that no cell is special.
    let wide = width + 2;
    let mut rests = vec![0; wide * (height + 2)];
    let mut flows = Flows::default();
    let [north, east, south, west] = step.to;
    for _ in 0..steps {
        let all = amounts.chunks_exact(width).zip(sources.chunks_exact(width));
        let all = all.zip(green.chunks_exact(width));
        let rows = rests.chunks_exact_mut(wide).skip(1);
        for (((amounts, sources), green), rests) in all.zip(rows) {
            let rests = &mut rests[1..=width];
            for x in 0..width {
                let all = amounts[x] + sources[x];
                let (falls, washed) = (share(all, step.falls), share(all, step.washed));
                let taken = share(all, green[x]);
                let rest = all - falls - washed - taken;
                let (rest, dust) = if rest < DUST { (0, rest) } else { (rest, 0) };
                flows.came += sources[x];
                flows.fell += falls + dust;
                flows.washed += washed;
                flows.taken += taken;
                rests[x] = rest;
            }
        }
        for (y, amounts) in amounts.chunks_exact_mut(width).enumerate() {
            let row = |y: usize| &rests[y * wide..][..wide];
            let (above, here, below) = (row(y), row(y + 1), row(y + 2));
            for (x, amount) in amounts.iter_mut().enumerate() {
                let rest = here[x + 1];
                let moved =
                    share(rest, north) + share(rest, east) + share(rest, south) + share(rest, west);
                *amount = rest - moved
                    + share(below[x + 1], north)
                    + share(here[x], east)
                    + share(above[x + 1], south)
                    + share(here[x + 2], west);
            }
            flows.left += share(here[1], west) + share(here[width], east);
        }
        let edge = |y: usize, to: u64| {
            let row = &rests[y * wide..][1..=width];
            row.iter().map(|&it| share(it, to)).sum::<u64>()
        };
        flows.left += edge(1, north) + edge(height, south);
    }
    flows
}

#[cfg(test)]
mod tests {
    use super::*;
    use prism_world::random::SeededRandom;

    const WIDTH: usize = 61;
    const CELLS: usize = WIDTH * WIDTH;
    const MIDDLE: usize = CELLS / 2;

    fn even(share: f64) -> [u64; 4] {
        [parts(share); 4]
    }

    #[test]
    fn everything_is_somewhere() {
        let mut random = SeededRandom::new(6);
        for _ in 0..40 {
            let (width, height) = (1 + random.next_below(30), 1 + random.next_below(30));
            let mut roll = |most: u32| {
                let all = (0..width * height).map(|_| random.next_below(most) as u64);
                all.collect::<Vec<_>>()
            };
            let (mut amounts, sources, green) = (roll(1 << 24), roll(1 << 12), roll(9_000));
            let step = Step {
                to: [0; 4].map(|_| random.next_below(12_000) as u64),
                falls: random.next_below(3_000) as u64,
                washed: random.next_below(3_000) as u64,
            };
            let before: u64 = amounts.iter().sum();
            let steps = 1 + random.next_below(20);
            let flows = spread(&mut amounts, width, &sources, &green, step, steps);
            assert_eq!(flows.came, sources.iter().sum::<u64>() * steps as u64);
            let after: u64 = amounts.iter().sum();
            assert_eq!(before + flows.came, after + flows.gone());
        }
    }

    #[test]
    fn what_is_even_stays_even() {
        let mut amounts = vec![5 * GRAIN; CELLS];
        let step = Step {
            to: even(0.12),
            ..Step::default()
        };
        spread(&mut amounts, WIDTH, &[0; CELLS], &[0; CELLS], step, 10);
        for y in 10..WIDTH - 10 {
            for x in 10..WIDTH - 10 {
                assert_eq!(amounts[y * WIDTH + x], 5 * GRAIN);
            }
        }
        // Clean air comes in from outside.
        assert!(amounts[0] < 4 * GRAIN);
    }

    #[test]
    fn a_source_ends_with_as_much_as_goes_away_and_spreads_as_far_as_it_must() {
        let mut amounts = vec![0; CELLS];
        let mut sources = vec![0; CELLS];
        sources[MIDDLE] = 200 * GRAIN;
        let step = Step {
            to: even(0.12),
            falls: parts(0.02),
            ..Step::default()
        };
        let mut run = |steps| {
            let flows = spread(&mut amounts, WIDTH, &sources, &[0; CELLS], step, steps);
            (flows, amounts.clone())
        };
        run(800);
        let (flows, amounts) = run(1);
        assert!(flows.came.abs_diff(flows.gone()) < GRAIN / 10);
        // A fiftieth falls in each step, so there is 50 times as much as comes.
        let all = amounts.iter().sum::<u64>() as f64 / GRAIN as f64;
        assert!((all - 9_800.0).abs() < 20.0, "{all}");
        // In theory, the squares of the ways in each direction are 0.24 / 0.02 on average.
        let of = |cell: usize| amounts[cell] as f64 / GRAIN as f64;
        let ways = (0..CELLS).map(|it| of(it) * ((it % WIDTH) as f64 - 30.0).powi(2));
        let mean = ways.sum::<f64>() / all;
        assert!((mean - 12.0).abs() < 0.2, "{mean}");
        // It is the same in all directions.
        for way in [1, 5, 12] {
            let here = [way * WIDTH, way];
            for cell in here {
                assert_eq!(amounts[MIDDLE - cell], amounts[MIDDLE + cell]);
            }
            assert_eq!(amounts[MIDDLE + here[0]], amounts[MIDDLE + here[1]]);
        }
    }

    #[test]
    fn traces_do_not_stay_forever() {
        let mut amounts = vec![0; CELLS];
        amounts[MIDDLE] = GRAIN;
        let step = Step {
            to: even(0.12),
            falls: parts(0.02),
            ..Step::default()
        };
        spread(&mut amounts, WIDTH, &[0; CELLS], &[0; CELLS], step, 500);
        assert!(amounts.iter().all(|&it| it == 0));
    }
}
