//! Ground and water that sewage makes dirty.

use crate::Invalid;
use std::collections::BTreeMap;

use prism_domain::soil::{SavedDirt, SavedSoil};
use prism_world::drainage::Grid;

/// So many units of sewage make a cell as dirty as it can be.
const WORST: f64 = 1_000.0;
/// What the ground cleans in a month, and what running water does.
const FADES: f64 = 0.04;
const WASHES: f64 = 0.4;
/// What rain takes to the next cell downhill in a month.
const RUNS_OFF: f64 = 0.1;
/// Nobody finds less than that.
const LEAST: f64 = 0.005;
/// How much less water plants can make from the dirtiest place.
const HARD_TO_CLEAN: f64 = 0.7;
/// How much living on the dirtiest ground harms, of what the worst air does.
const HARM: f64 = 0.6;

/// How dirty cells are, from 0 to 1. Those that are not named are clean.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Soil {
    dirt: BTreeMap<usize, f64>,
}

impl Soil {
    pub(crate) fn load(saved: Option<SavedSoil>, grid: Grid) -> Result<Self, Invalid> {
        let Some(saved) = saved else {
            return Ok(Self::default());
        };
        let mut dirt = BTreeMap::new();
        for SavedDirt { x, y, dirt: here } in &saved.cells {
            let is_valid = *x < grid.width && *y < grid.height && *here > 0.0 && *here <= 1.0;
            let cell = is_valid
                .then(|| y * grid.width + x)
                .ok_or(Invalid("soil"))?;
            // Row by row, and each once.
            if dirt.last_key_value().is_some_and(|(&last, _)| last >= cell) {
                return Err(Invalid("soil"));
            }
            dirt.insert(cell, *here);
        }
        if dirt.is_empty() {
            return Err(Invalid("soil"));
        }
        Ok(Self { dirt })
    }

    pub(crate) fn saved(&self, grid: Grid) -> Option<SavedSoil> {
        let cells = self.dirt.iter().map(|(&cell, &dirt)| SavedDirt {
            x: cell % grid.width,
            y: cell / grid.width,
            dirt,
        });
        (!self.dirt.is_empty()).then(|| SavedSoil {
            cells: cells.collect(),
        })
    }

    /// How dirty a cell is, from 0 to 1.
    pub fn at(&self, cell: usize) -> f64 {
        self.dirt.get(&cell).copied().unwrap_or(0.0)
    }

    /// All dirty cells, row by row.
    pub fn list(&self) -> impl Iterator<Item = (usize, f64)> {
        self.dirt.iter().map(|(&cell, &dirt)| (cell, dirt))
    }

    /// The share of the water there that plants can clean.
    pub fn clean(&self, cell: usize) -> f64 {
        1.0 - HARD_TO_CLEAN * self.at(cell)
    }

    /// How much it harms those who live there, from 0 to 1, as bad air does.
    pub fn harm(&self, cell: usize) -> f64 {
        HARM * self.at(cell)
    }

    /// Lets sewage that no sewer takes soak into the ground.
    pub(crate) fn soak(&mut self, cell: usize, units: u64) {
        if units > 0 {
            let dirt = self.dirt.entry(cell).or_default();
            *dirt = f64::min(1.0, *dirt + units as f64 / WORST);
        }
    }

    /// Removes at most the requested amount of the actual normalized dirt stock.
    pub(crate) fn treat(&mut self, cell: usize, amount: f64) {
        let left = self.at(cell) - amount.min(self.at(cell));
        if left > 0.0 {
            self.dirt.insert(cell, left);
        } else {
            self.dirt.remove(&cell);
        }
    }

    /// The end of a month. Some fades, and some runs downhill. `downhill` is the next cell,
    /// if there is one.
    pub(crate) fn pass_month(
        &mut self,
        is_water: impl Fn(usize) -> bool,
        downhill: impl Fn(usize) -> Option<usize>,
    ) {
        for (cell, dirt) in std::mem::take(&mut self.dirt) {
            let gone = if is_water(cell) { WASHES } else { FADES };
            let left = dirt * (1.0 - gone);
            let runs = left * RUNS_OFF;
            *self.dirt.entry(cell).or_default() += left - runs;
            if let Some(next) = downhill(cell) {
                *self.dirt.entry(next).or_default() += runs;
            }
        }
        self.dirt.retain(|_, dirt| {
            *dirt = dirt.min(1.0);
            *dirt >= LEAST
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GRID: Grid = Grid {
        width: 5,
        height: 1,
    };

    #[test]
    fn dirt_runs_downhill_and_fades() {
        let mut soil = Soil::default();
        assert_eq!(soil.saved(GRID), None);
        soil.soak(0, 500);
        assert_eq!((soil.at(0), soil.at(1)), (0.5, 0.0));
        let month = |soil: &mut Soil| {
            soil.pass_month(|cell| cell == 4, |cell| (cell < 4).then_some(cell + 1))
        };
        for _ in 0..5 {
            month(&mut soil);
        }
        assert!(soil.at(0) > soil.at(1) && soil.at(1) > soil.at(2) && soil.at(2) > 0.0);
        assert!(soil.clean(0) < 1.0 && soil.harm(0) > 0.0);
        let all = |soil: &Soil| soil.list().map(|it| it.1).sum::<f64>();
        assert!(all(&soil) < 0.5);
        let saved = soil.saved(GRID);
        assert_eq!(Soil::load(saved, GRID), Ok(soil.clone()));
        for _ in 0..200 {
            month(&mut soil);
        }
        assert_eq!(soil, Soil::default());
        soil.soak(2, 5_000);
        assert_eq!(soil.at(2), 1.0);
    }

    #[test]
    fn dirt_that_cannot_be_is_refused() {
        let dirt = |x, dirt| SavedDirt { x, y: 0, dirt };
        for cells in [
            vec![],
            vec![dirt(5, 0.5)],
            vec![dirt(1, 0.0)],
            vec![dirt(1, 1.5)],
            vec![dirt(1, f64::NAN)],
            vec![dirt(2, 0.5), dirt(1, 0.5)],
            vec![dirt(1, 0.5), dirt(1, 0.5)],
        ] {
            assert_eq!(
                Soil::load(Some(SavedSoil { cells }), GRID),
                Err(Invalid("soil"))
            );
        }
    }
}
