//! How well journeys from and to each part of the city went lately.
//!
//! The map is divided into the same blocks as for nearness. Each journey counts where it began
//! and where it was to end. Older ones count less and less.

use prism_domain::reached::SavedReached;
use prism_world::drainage::Grid;
use prism_world::js_math::clamp01;

use crate::nearness::{block_of, blocks, blocks_around};

/// What is left of what is known after each round of journeys.
const KEPT: f64 = 0.7;
/// Journeys of as many people as this say half of how well people get to a place. What is
/// expected there says the rest.
const PEOPLE_TO_TRUST: f64 = 20.0;
/// More cannot travel.
const MOST_PEOPLE: f64 = 1e9;

/// Saved numbers that cannot be.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvalidReached;

/// How many people, and how many of them got there.
type Count = [f64; 2];

#[derive(Clone, Debug, PartialEq)]
pub struct Reached {
    grid: Grid,
    /// By block. Both are empty as long as nobody traveled.
    from: Vec<Count>,
    to: Vec<Count>,
}

impl Reached {
    pub(crate) fn new(grid: Grid) -> Self {
        Self {
            grid,
            from: Vec::new(),
            to: Vec::new(),
        }
    }

    pub(crate) fn load(grid: Grid, saved: Option<SavedReached>) -> Result<Self, InvalidReached> {
        let Some(SavedReached { from, to }) = saved else {
            return Ok(Self::new(grid));
        };
        let is_count = |&[people, there]: &Count| {
            (0.0..=MOST_PEOPLE).contains(&people) && (0.0..=people).contains(&there)
        };
        let is_valid =
            |counts: &[Count]| counts.len() == blocks(grid) && counts.iter().all(is_count);
        let is_valid = is_valid(&from) && is_valid(&to);
        is_valid
            .then_some(Self { grid, from, to })
            .ok_or(InvalidReached)
    }

    pub(crate) fn saved(&self) -> Option<SavedReached> {
        (!self.from.is_empty()).then(|| SavedReached {
            from: self.from.clone(),
            to: self.to.clone(),
        })
    }

    /// Notes a journey between two cells. `quality` is from 0, if they never got there, to 1.
    pub(crate) fn note(&mut self, [from, to]: [usize; 2], people: f64, quality: f64) {
        if self.from.is_empty() {
            self.from = vec![[0.0; 2]; blocks(self.grid)];
            self.to = self.from.clone();
        }
        for (counts, cell) in [(&mut self.from, from), (&mut self.to, to)] {
            let count = &mut counts[block_of(self.grid, cell)];
            count[0] += people;
            count[1] += people * clamp01(quality);
        }
    }

    /// Another round of journeys begins.
    pub(crate) fn fade(&mut self) {
        for count in self.from.iter_mut().chain(&mut self.to) {
            *count = count.map(|it| it * KEPT);
        }
    }

    /// How well people who live at a cell get where they want to, from 0 to 1. `expected` is
    /// what to think if nobody left from there.
    pub fn from(&self, cell: usize, expected: f64) -> f64 {
        self.at(&self.from, cell, expected)
    }

    /// The same of those who want to get there.
    pub fn to(&self, cell: usize, expected: f64) -> f64 {
        self.at(&self.to, cell, expected)
    }

    /// Between the middles of blocks, it changes evenly.
    fn at(&self, counts: &[Count], cell: usize, expected: f64) -> f64 {
        let mut all = PEOPLE_TO_TRUST;
        let mut there = clamp01(expected) * PEOPLE_TO_TRUST;
        for (block, weight) in blocks_around(self.grid, cell) {
            if let Some(count) = counts.get(block) {
                all += count[0] * weight;
                there += count[1] * weight;
            }
        }
        clamp01(there / all)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GRID: Grid = Grid {
        width: 32,
        height: 16,
    };

    #[test]
    fn journeys_count_where_they_began_and_ended() {
        let mut it = Reached::new(GRID);
        assert_eq!(it.from(0, 0.6), 0.6);
        assert_eq!(it.saved(), None);
        it.note([3, 28], 60.0, 0.2);
        // 60 people count three times as much as what was expected.
        assert!((it.from(3, 0.6) - 0.3).abs() < 1e-9);
        assert!((it.to(28, 0.6) - 0.3).abs() < 1e-9);
        assert!((it.from(28, 0.6) - 0.6).abs() < 1e-9);
        assert!((it.to(3, 0.6) - 0.6).abs() < 1e-9);
        for _ in 0..30 {
            it.fade();
        }
        assert!(it.from(3, 0.6) > 0.59, "that was long ago");
    }

    #[test]
    fn saves_with_impossible_journeys_are_refused() {
        let mut it = Reached::new(GRID);
        it.note([3, 28], 60.0, 0.2);
        let saved = it.saved().unwrap();
        assert_eq!(Reached::load(GRID, Some(saved.clone())), Ok(it));
        for bad in [
            [1.0, 2.0],
            [-1.0, -1.0],
            [f64::NAN, 0.0],
            [f64::INFINITY, 1.0],
        ] {
            let mut saved = saved.clone();
            saved.to[1] = bad;
            assert_eq!(Reached::load(GRID, Some(saved)), Err(InvalidReached));
        }
        let mut short = saved;
        short.from.pop();
        assert_eq!(Reached::load(GRID, Some(short)), Err(InvalidReached));
    }
}
