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
use crate::ecs::Workers;
use crate::routes::Board;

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
    /// How near the best connection to other cities is.
    gateways: Shares,
}

/// The place of a block in lists of all blocks.
pub(crate) fn block_of(grid: Grid, cell: usize) -> usize {
    cell / grid.width / BLOCK * columns(grid.width) + cell % grid.width / BLOCK
}

/// How many blocks a map has.
pub(crate) fn blocks(grid: Grid) -> usize {
    columns(grid.width) * columns(grid.height)
}

/// The blocks whose middles are nearest to a cell, with weights that sum up to one.
pub(crate) fn blocks_around(grid: Grid, cell: usize) -> impl Iterator<Item = (usize, f64)> {
    let near = |at: usize, count: usize| {
        let middle = (at as f64 + 0.5) / BLOCK as f64 - 0.5;
        let before = middle.max(0.0).floor();
        let part = clamp01(middle - before);
        let before = before as usize;
        [(before, 1.0 - part), ((before + 1).min(count - 1), part)]
    };
    let columns = [grid.width, grid.height].map(columns);
    let across = near(cell % grid.width, columns[0]);
    let down = near(cell / grid.width, columns[1]);
    down.into_iter()
        .flat_map(move |(y, down)| across.map(|(x, right)| (y * columns[0] + x, down * right)))
}

/// How many are in some cells.
pub(crate) type Crowd = Vec<(usize, f64)>;

impl Nearness {
    pub(crate) fn new(grid: Grid) -> Self {
        Self {
            grid,
            jobs: Vec::new(),
            people: Vec::new(),
            gateways: Vec::new(),
        }
    }

    pub(crate) fn load(grid: Grid, saved: Option<SavedNearness>) -> Result<Self, InvalidNearness> {
        let Some(SavedNearness {
            jobs,
            people,
            gateways,
        }) = saved
        else {
            return Ok(Self::new(grid));
        };
        let count = blocks(grid);
        let is_share = |share: &Option<f64>| share.is_none_or(|it| (0.0..=1.0).contains(&it));
        let is_valid = |shares: &Shares| shares.len() == count && shares.iter().all(is_share);
        let has_gateways = !gateways.is_empty();
        if !is_valid(&jobs) || !is_valid(&people) || has_gateways && !is_valid(&gateways) {
            return Err(InvalidNearness);
        }
        Ok(Self {
            grid,
            jobs,
            people,
            gateways,
        })
    }

    pub(crate) fn saved(&self) -> Option<SavedNearness> {
        (!self.jobs.is_empty()).then(|| SavedNearness {
            jobs: self.jobs.clone(),
            people: self.people.clone(),
            gateways: self.gateways.clone(),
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

    /// How near a cell is to other cities for trucks, from 0 to 1, if that is known.
    pub fn gateways(&self, cell: usize) -> Option<f64> {
        self.at(&self.gateways, cell)
    }

    /// Between the middles of blocks, shares change evenly.
    fn at(&self, shares: &Shares, cell: usize) -> Option<f64> {
        let mut sum = 0.0;
        let mut weights = 0.0;
        for (block, weight) in blocks_around(self.grid, cell) {
            if let Some(Some(share)) = shares.get(block)
                && weight > 0.0
            {
                sum += share * weight;
                weights += weight;
            }
        }
        (weights > 0.0).then(|| sum / weights)
    }

    /// Measures a part of all blocks, or all if none was yet. `round` counts the rounds.
    /// `gateways` are the cells of streets that lead out of the city.
    pub(crate) fn measure(
        &mut self,
        workers: &Workers,
        streets: Streets,
        [jobs, people]: [&Crowd; 2],
        gateways: &[usize],
        round: u64,
    ) {
        let count = blocks(self.grid);
        let is_first = self.gateways.is_empty();
        if is_first {
            self.jobs = vec![None; count];
            self.people = vec![None; count];
            self.gateways = vec![None; count];
        }
        let junctions = streets.network.junctions();
        let mut in_block = vec![Vec::new(); count];
        for (at, junction) in junctions.iter().enumerate() {
            in_block[block_of(self.grid, junction.cell)].push(at);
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
        let gateways = gateways.iter().flat_map(|&cell| {
            let on_road = streets.network.junction_at(cell);
            on_road.or_else(|| streets.doors(cell).first().copied())
        });
        let gateways: Vec<_> = gateways.collect();
        let is_there = |at: &usize| by_door.iter().any(|it| it[*at] > 0.0) || gateways.contains(at);
        let places: Vec<_> = (0..junctions.len()).filter(is_there).collect();
        let ends = streets.network.ends(places.iter().copied());
        let is_due = |block: &usize| is_first || block % TURNS == round as usize % TURNS;
        let due: Vec<_> = (0..count).filter(is_due).collect();
        let shares = workers.map(due.len(), Board::default, |board, at| {
            let starts = &in_block[due[at]];
            if starts.is_empty() {
                [None; 3]
            } else {
                let cost = |way: usize| streets.costs[way];
                let costs = streets.network.costs_from(board, starts, &ends, FAR, cost);
                let [jobs, people] = [0, 1].map(|of| {
                    let near = places.iter().filter_map(|&at| {
                        let nearness = 1.0 - costs[at]? / FAR;
                        Some(by_door[of][at] * nearness)
                    });
                    (all[of] > 0.0).then(|| clamp01(near.sum::<f64>() / all[of]))
                });
                let near = gateways.iter().filter_map(|&at| costs[at]);
                let near = near.map(|cost| clamp01(1.0 - cost / FAR));
                let best = near.fold(0.0, f64::max);
                [jobs, people, Some(best)]
            }
        });
        for (block, [jobs, people, best]) in due.into_iter().zip(shares) {
            self.jobs[block] = jobs;
            self.people[block] = people;
            self.gateways[block] = best;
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
            &Workers::default(),
            Streets {
                network,
                grid,
                costs,
            },
            [jobs, &Vec::new()],
            &[WIDTH],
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
        // The street leaves the city at its left end.
        assert_eq!(it.gateways(60), Some(0.0));
        assert_eq!(it.gateways(4), before.gateways(4));
        assert!(before.gateways(4) > before.gateways(60));
        assert_eq!(it, measured(&cut, &jobs, None, 0));
    }
}
