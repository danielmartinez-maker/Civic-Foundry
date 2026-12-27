//! Trees along streets. They clean the air and give shade.

use prism_domain::street_trees::SavedStreetTrees;

/// What planting costs in a month for each cell of a street, until all have trees.
const PLANTING: f64 = 4.0;
/// What care costs in a month for each cell once all have big trees.
const CARE: f64 = 1.0;
/// How much they grow in a month.
const GROWTH: f64 = 0.02;
/// How much dies in a month if nobody waters and cuts them.
const DECAY: f64 = 0.01;
/// How much a street full of trees cleans the air, of what a forest does.
pub(crate) const GREEN: f64 = 0.4;
/// How many degrees cooler it is where there are only such streets.
pub(crate) const SHADE: f64 = 1.5;
/// Many small steps never add up exactly.
const CLOSE: f64 = 1e-9;

/// Saved trees that cannot be.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvalidStreetTrees;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct StreetTrees {
    are_planted: bool,
    /// From 0 to 1.
    grown: f64,
}

impl StreetTrees {
    pub(crate) fn load(saved: Option<SavedStreetTrees>) -> Result<Self, InvalidStreetTrees> {
        let Some(SavedStreetTrees { are_planted, grown }) = saved else {
            return Ok(Self::default());
        };
        let loaded = Self { are_planted, grown };
        let is_valid = (0.0..=1.0).contains(&grown) && loaded != Self::default();
        is_valid.then_some(loaded).ok_or(InvalidStreetTrees)
    }

    pub(crate) fn saved(&self) -> Option<SavedStreetTrees> {
        let Self { are_planted, grown } = *self;
        (*self != Self::default()).then_some(SavedStreetTrees { are_planted, grown })
    }

    /// Whether the city plants them and cares for them.
    pub fn are_planted(&self) -> bool {
        self.are_planted
    }

    /// How far they are, from 0 to 1, where all streets have big trees.
    pub fn grown(&self) -> f64 {
        self.grown
    }

    pub(crate) fn plant(&mut self, are_planted: bool) {
        self.are_planted = are_planted;
    }

    /// What they cost this month along so many cells of streets, if the city cares.
    pub fn cost(&self, cells: f64) -> f64 {
        let planting = if self.grown < 1.0 { PLANTING } else { 0.0 };
        cells * (planting + CARE * self.grown)
    }

    /// How many months it takes until all streets have big trees.
    pub fn months_left(&self) -> f64 {
        ((1.0 - self.grown) / GROWTH - CLOSE).ceil().max(0.0)
    }

    /// The end of a month. Returns what it cost.
    pub(crate) fn pass_month(&mut self, cells: f64) -> f64 {
        let (cost, change) = if self.are_planted {
            (self.cost(cells), GROWTH)
        } else {
            (0.0, -DECAY)
        };
        let grown = (self.grown + change).clamp(0.0, 1.0);
        self.grown = if grown > 1.0 - CLOSE {
            1.0
        } else if grown < CLOSE {
            0.0
        } else {
            grown
        };
        cost
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn they_grow_for_years_and_need_care() {
        let mut trees = StreetTrees::default();
        assert_eq!(trees.pass_month(100.0), 0.0);
        assert_eq!(trees, StreetTrees::default());
        trees.plant(true);
        let mut months = 0;
        while trees.grown() < 1.0 {
            assert_eq!(trees.months_left(), f64::from(50 - months));
            assert!(trees.pass_month(100.0) >= 100.0 * PLANTING);
            months += 1;
        }
        assert_eq!((months, trees.months_left()), (50, 0.0));
        assert_eq!(trees.pass_month(100.0), 100.0 * CARE);
        trees.plant(false);
        for _ in 0..100 {
            assert_eq!(trees.pass_month(100.0), 0.0);
        }
        assert_eq!(trees, StreetTrees::default());
    }

    #[test]
    fn saves_only_have_what_can_be() {
        let load =
            |are_planted, grown| StreetTrees::load(Some(SavedStreetTrees { are_planted, grown }));
        for grown in [-0.1, 1.1, f64::NAN] {
            assert_eq!(load(true, grown), Err(InvalidStreetTrees));
        }
        assert_eq!(load(false, 0.0), Err(InvalidStreetTrees));
        let trees = load(false, 0.4).unwrap();
        assert_eq!(StreetTrees::load(trees.saved()), Ok(trees));
        assert_eq!(StreetTrees::default().saved(), None);
    }
}
