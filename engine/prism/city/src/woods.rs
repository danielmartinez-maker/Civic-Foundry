//! Wood that is cut in the forests of a city, and how they grow back.

use prism_domain::woods::{Cutting, SavedWoods};
use prism_world::js_math::clamp;

use crate::features::Feature;

/// The reason for payments of those who buy the wood.
pub const TIMBER: &str = "Timber";
/// What all trees of a cell are worth.
pub const WORTH: f64 = 30.0;
/// How fast forests grow back in a month if few trees are left.
const GROWTH: f64 = 0.06;
/// So many young trees are always left.
pub const FEWEST: f64 = 0.05;
/// How many fewer visitors come if no old trees are left.
const MISSED: f64 = 0.15;

/// The share of the trees that is cut in a month.
pub const fn cut(cutting: Cutting) -> f64 {
    match cutting {
        Cutting::None => 0.0,
        Cutting::Careful => 0.02,
        Cutting::Heavy => 0.08,
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Woods {
    cutting: Cutting,
    stock: f64,
    earned: f64,
}

impl Default for Woods {
    fn default() -> Self {
        Self {
            cutting: Cutting::None,
            stock: 1.0,
            earned: 0.0,
        }
    }
}

impl Feature for Woods {
    type Saved = SavedWoods;
    type Reads = ();

    fn of_saved(saved: Self::Saved) -> Self {
        let SavedWoods {
            cutting,
            stock,
            earned,
        } = saved;
        Self {
            cutting,
            stock,
            earned,
        }
    }

    fn to_saved(&self) -> Self::Saved {
        SavedWoods {
            cutting: self.cutting,
            stock: self.stock,
            earned: self.earned,
        }
    }

    fn can_be(&self, _: u64) -> bool {
        (FEWEST..=1.0).contains(&self.stock) && self.earned.is_finite() && self.earned >= 0.0
    }

    /// Wood is paid for at once, see `pass`.
    fn pass_month(&mut self, (): ()) -> f64 {
        0.0
    }
}

impl Woods {
    pub fn cutting(&self) -> Cutting {
        self.cutting
    }

    /// The share of the trees that stand.
    pub fn stock(&self) -> f64 {
        self.stock
    }

    /// What the city got for the last month.
    pub fn earned(&self) -> f64 {
        self.earned
    }

    pub(crate) fn cut_by(&mut self, cutting: Cutting) {
        self.cutting = cutting;
    }

    /// How many visitors come, compared with a city whose forests nobody cuts.
    pub fn appeal(&self) -> f64 {
        1.0 - MISSED * (1.0 - self.stock)
    }

    /// The end of a month with so many cells of forest. Returns what the city gets.
    pub(crate) fn pass(&mut self, cells: usize) -> f64 {
        let taken = if cells > 0 {
            self.stock * cut(self.cutting)
        } else {
            0.0
        };
        self.earned = taken * cells as f64 * WORTH;
        let left = self.stock - taken;
        let grown = left + GROWTH * left * (1.0 - left);
        // The last bit would take forever.
        let is_whole = taken == 0.0 && grown > 0.995;
        self.stock = if is_whole {
            1.0
        } else {
            clamp(grown, FEWEST, 1.0)
        };
        self.earned
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn woods(cutting: Cutting) -> Woods {
        Woods {
            cutting,
            ..Woods::default()
        }
    }

    fn months(woods: &mut Woods, months: usize) -> f64 {
        (0..months).map(|_| woods.pass(100)).sum()
    }

    #[test]
    fn careful_cutting_goes_on_forever_and_heavy_cutting_does_not() {
        let (mut careful, mut heavy) = (woods(Cutting::Careful), woods(Cutting::Heavy));
        assert!(months(&mut heavy, 12) > months(&mut careful, 12));
        months(&mut careful, 1_000);
        months(&mut heavy, 1_000);
        assert!((0.6..0.7).contains(&careful.stock()), "{}", careful.stock());
        assert_eq!(heavy.stock(), FEWEST);
        assert!(months(&mut careful, 12) > months(&mut heavy, 12));
        assert!(careful.appeal() > heavy.appeal());
    }

    #[test]
    fn forests_grow_back_if_nobody_cuts_them() {
        let mut all = woods(Cutting::Heavy);
        months(&mut all, 300);
        all.cut_by(Cutting::None);
        let before = all.stock();
        assert_eq!(months(&mut all, 20), 0.0);
        assert!(all.stock() > before);
        months(&mut all, 400);
        assert_eq!(all, Woods::default());
        assert_eq!(all.appeal(), 1.0);
    }

    #[test]
    fn nobody_cuts_where_no_forest_is() {
        let mut none = woods(Cutting::Heavy);
        assert_eq!(none.pass(0), 0.0);
        assert_eq!(none.stock(), 1.0);
    }
}
