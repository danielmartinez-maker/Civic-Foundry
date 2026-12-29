//! How near each part of the city is to jobs and to people.
//!
//! The map is divided into blocks. For each block with a street it is known what share of all
//! jobs, and of all residents, can be reached from there, where those farther away count less.
//! A few blocks are measured again in each round, so that takes a month for all of them, and
//! places do not feel a new street or a jam at once.

use prism_domain::nearness::SavedNearness;
use prism_world::drainage::Grid;
use prism_world::js_math::clamp01;

use crate::coverage::Streets;

/// How many cells wide a block is.
pub(crate) const BLOCK: usize = 8;
/// In how many rounds all blocks are measured.
const TURNS: usize = 5;
/// What takes this long to get to, in ticks, is not near at all.
const FAR: f64 = 240.0;

/// Saved shares that cannot be.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvalidNearness;

/// By block, row by row. Those without a street have none.
type Shares = Vec<Option<f64>>;

#[derive(Clone, Debug, PartialEq)]
pub struct Nearness {
    grid: Grid,
    /// Both are empty as long as nothing was measured.
    jobs: Shares,
    people: Shares,
}

/// How many are in some cells.
pub(crate) type Crowd = Vec<(usize, f64)>;

impl Nearness {
    pub(crate) fn new(grid: Grid) -> Self {
        Self {
            grid,
            jobs: Vec::new(),
            people: Vec::new(),
        }
    }

    pub(crate) fn load(grid: Grid, saved: Option<SavedNearness>) -> Result<Self, InvalidNearness> {
        let Some(SavedNearness { jobs, people }) = saved else {
            return Ok(Self::new(grid));
        };
        let count = columns(grid.width) * columns(grid.height);
        let is_share = |share: &Option<f64>| share.is_none_or(|it| (0.0..=1.0).contains(&it));
        let is_valid = |shares: &Shares| shares.len() == count && shares.iter().all(is_share);
        if !is_valid(&jobs) || !is_valid(&people) {
            return Err(InvalidNearness);
        }
        Ok(Self { grid, jobs, people })
    }

    pub(crate) fn saved(&self) -> Option<SavedNearness> {
        (!self.jobs.is_empty()).then(|| SavedNearness {
            jobs: self.jobs.clone(),
            people: self.people.clone(),
        })
    }

    /// The share of all jobs that is near a cell, if that is known.
    pub fn jobs(&self, cell: usize) -> Option<f64> {
        self.at(&self.jobs, cell)
    }

    /// The share of all residents who are near a cell, if that is known.
    pub fn people(&self, cell: usize) -> Option<f64> {
        self.at(&self.people, cell)
    }

    /// Between the middles of blocks, shares change evenly.
    fn at(&self, shares: &Shares, cell: usize) -> Option<f64> {
        let (width, height) = (self.grid.width, self.grid.height);
        let near = |at: usize, count: usize| {
            let middle = (at as f64 + 0.5) / BLOCK as f64 - 0.5;
            let before = middle.max(0.0).floor();
            let part = clamp01(middle - before);
            let before = before as usize;
            [(before, 1.0 - part), ((before + 1).min(count - 1), part)]
        };
        let columns = [width, height].map(columns);
        let mut sum = 0.0;
        let mut weights = 0.0;
        for (y, down) in near(cell / width, columns[1]) {
            for (x, right) in near(cell % width, columns[0]) {
                let weight = down * right;
                if let Some(Some(share)) = shares.get(y * columns[0] + x)
                    && weight > 0.0
                {
                    sum += share * weight;
                    weights += weight;
                }
            }
        }
        (weights > 0.0).then(|| sum / weights)
    }

    /// Measures a part of all blocks, or all if none was yet. `round` counts the rounds.
    pub(crate) fn measure(&mut self, streets: Streets, jobs: &Crowd, people: &Crowd, round: u64) {
        let columns = [self.grid.width, self.grid.height].map(columns);
        let count = columns[0] * columns[1];
        let is_first = self.jobs.is_empty();
        if is_first {
            self.jobs = vec![None; count];
            self.people = vec![None; count];
        }
        let junctions = streets.network.junctions();
        let mut in_block = vec![Vec::new(); count];
        for (at, junction) in junctions.iter().enumerate() {
            let [x, y] = [
                junction.cell % self.grid.width / BLOCK,
                junction.cell / self.grid.width / BLOCK,
            ];
            in_block[y * columns[0] + x].push(at);
        }
        let by_door = [jobs, people].map(|crowd| {
            let mut by_door = vec![0.0; junctions.len()];
            for &(cell, count) in crowd {
                if let Some(&door) = streets.doors(cell).first() {
                    by_door[door] += count;
                }
            }
            by_door
        });
        let all = by_door.each_ref().map(|it| it.iter().sum::<f64>());
        let is_there = |&at: &usize| by_door.iter().any(|it| it[at] > 0.0);
        let places: Vec<_> = (0..junctions.len()).filter(is_there).collect();
        let ends = streets.network.ends(places.iter().copied());
        for (block, starts) in in_block.iter().enumerate() {
            if !is_first && block % TURNS != round as usize % TURNS {
                continue;
            }
            let [jobs, people] = if starts.is_empty() {
                [None; 2]
            } else {
                let cost = |way: usize| streets.costs[way];
                let costs = streets.network.costs_from(starts, &ends, FAR, cost);
                [0, 1].map(|of| {
                    let near = places.iter().filter_map(|&at| {
                        let nearness = 1.0 - costs[at]? / FAR;
                        Some(by_door[of][at] * nearness)
                    });
                    (all[of] > 0.0).then(|| clamp01(near.sum::<f64>() / all[of]))
                })
            };
            self.jobs[block] = jobs;
            self.people[block] = people;
        }
    }
}

/// How many blocks there are next to each other.
fn columns(cells: usize) -> usize {
    cells.div_ceil(BLOCK)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::network::Network;
    use crate::roads::{RoadKind, Roads};

    const WIDTH: usize = 64;

    /// A street along the second row, with a gap from this cell on.
    fn network(gap: Option<usize>) -> Network {
        let mut cells = vec![None; WIDTH * BLOCK];
        for x in (0..WIDTH).filter(|&x| gap != Some(x)) {
            cells[WIDTH + x] = Some(RoadKind::Local);
        }
        Network::build(&Roads::from_cells(cells), WIDTH)
    }

    fn measured(network: &Network, jobs: &Crowd, it: Option<Nearness>, round: u64) -> Nearness {
        let grid = Grid {
            width: WIDTH,
            height: BLOCK,
        };
        let mut it = it.unwrap_or_else(|| Nearness::new(grid));
        let costs: Vec<_> = (0..network.carriageways().len())
            .map(|way| network.traversal_ticks(way))
            .collect();
        let costs = &costs;
        it.measure(
            Streets {
                network,
                grid,
                costs,
            },
            jobs,
            &Vec::new(),
            round,
        );
        it
    }

    #[test]
    fn places_near_most_jobs_are_better_off() {
        let network = network(None);
        // Below the street.
        let jobs = vec![(2 * WIDTH + 4, 90.0), (2 * WIDTH + 60, 10.0)];
        let it = measured(&network, &jobs, None, 0);
        let along: Vec<_> = (4..60).map(|x| it.jobs(x).unwrap()).collect();
        assert!(along[0] > 0.8 && along[55] < 0.5, "{along:?}");
        // The few jobs at the other end count there.
        assert!(along[..36].is_sorted_by(|a, b| a > b), "{along:?}");
        assert!(along[40] < along[55], "{along:?}");
        // Nobody lives there.
        assert_eq!(it.people(4), None);
        // Twice the jobs in the same places are as near.
        let twice = jobs
            .iter()
            .map(|&(cell, count)| (cell, 2.0 * count))
            .collect();
        assert_eq!(measured(&network, &twice, None, 0), it);
    }

    #[test]
    fn a_street_that_is_cut_is_felt_within_a_month() {
        let jobs = vec![(2 * WIDTH + 4, 90.0)];
        let before = measured(&network(None), &jobs, None, 0);
        let cut = network(Some(32));
        let mut it = before.clone();
        for round in 1..=TURNS as u64 {
            it = measured(&cut, &jobs, Some(it), round);
            let changed = it.jobs.iter().zip(&before.jobs).filter(|(a, b)| a != b);
            assert!(changed.count() <= round as usize);
        }
        assert_eq!(it.jobs(60), Some(0.0));
        assert_eq!(it.jobs(4), before.jobs(4));
        assert_eq!(it, measured(&cut, &jobs, None, 0));
    }
}
