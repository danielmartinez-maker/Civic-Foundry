//! Times when a kind of goods is scarce in the region around the city and costs more. As
//! with slumps, everything follows from the seed of the map and the year, so that nothing
//! has to be saved and forecasts are always right.

use prism_domain::economy::Commodity;
use prism_world::js_math::round;

use crate::economy::stocks::COMMODITIES;
use crate::weather::{Fate, hash_unit};

const TICKS_PER_YEAR: u64 = 600;
/// A new city has some time to grow first.
const FIRST_YEAR: u64 = 2;
/// The share of years with one.
const FREQUENCY: f64 = 0.3;
const LATEST_START: u64 = 300;
const SHORTEST: u64 = 150;
const LONGEST: u64 = 300;
/// How much more goods from the region cost at the worst.
const MILDEST: f64 = 0.15;
const WORST: f64 = 0.4;
/// How long before it starts people know.
pub const NOTICE: u64 = 50;

/// How much more goods from the region cost now, in the order of `COMMODITIES`, as a share
/// of what they usually cost.
pub type Surcharges = [f64; 3];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shortage {
    pub commodity: Commodity,
    pub start: u64,
    /// From here on, prices fall back.
    pub recovery: u64,
    /// The first tick after it.
    pub end: u64,
    /// How much more the goods cost until the recovery.
    pub surcharge: f64,
}

impl Shortage {
    /// The one that starts in a year, if there is one. It ends in the same year.
    fn of_year(fate: Fate, year: u64) -> Option<Self> {
        let roll = |what| hash_unit(fate.seed, year, what);
        if year < FIRST_YEAR || !fate.brings("shortage", year, FREQUENCY) {
            return None;
        }
        let pick = |what, range: u64| (roll(what) * (range + 1) as f64) as u64;
        let start = year * TICKS_PER_YEAR + pick("shortage-start", LATEST_START);
        let length = SHORTEST + pick("shortage-length", LONGEST - SHORTEST);
        let surcharge = MILDEST + roll("shortage-price") * (WORST - MILDEST);
        let goods = pick("shortage-goods", COMMODITIES.len() as u64 - 1) as usize;
        Some(Self {
            commodity: *COMMODITIES.get(goods)?,
            start,
            recovery: start + length / 2,
            end: start + length,
            surcharge: round(surcharge * 100.0) / 100.0,
        })
    }

    /// The one that lasts now.
    pub fn at(fate: Fate, tick: u64) -> Option<Self> {
        let shortage = Self::of_year(fate, tick / TICKS_PER_YEAR)?;
        (shortage.start..shortage.end)
            .contains(&tick)
            .then_some(shortage)
    }

    /// The one that people know will come.
    pub fn coming(fate: Fate, tick: u64) -> Option<Self> {
        let shortage = Self::of_year(fate, (tick + NOTICE) / TICKS_PER_YEAR)?;
        let known = shortage.start.saturating_sub(NOTICE)..shortage.start;
        known.contains(&tick).then_some(shortage)
    }

    /// How much more the goods cost in this tick.
    pub fn surcharge_at(&self, tick: u64) -> f64 {
        if tick < self.start || tick >= self.end {
            0.0
        } else if tick < self.recovery {
            self.surcharge
        } else {
            let left = (self.end - tick) as f64 / (self.end - self.recovery) as f64;
            self.surcharge * left
        }
    }

    pub(crate) fn surcharges(&self, tick: u64) -> Surcharges {
        COMMODITIES.map(|it| {
            if it == self.commodity {
                self.surcharge_at(tick)
            } else {
                0.0
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all(fate: Fate) -> Vec<Shortage> {
        let years = (0..2000).filter_map(|year| Shortage::of_year(fate, year));
        years.collect()
    }

    #[test]
    fn some_years_have_one_and_each_kind_of_goods_can_run_short() {
        let fate = Fate {
            seed: 7,
            trouble: 1.0,
        };
        let all = all(fate);
        assert!((500..700).contains(&all.len()), "{}", all.len());
        for commodity in COMMODITIES {
            assert!(all.iter().any(|it| it.commodity == commodity));
        }
        for it in &all {
            assert!(it.start / TICKS_PER_YEAR >= FIRST_YEAR);
            assert_eq!((it.end - 1) / TICKS_PER_YEAR, it.start / TICKS_PER_YEAR);
            assert!((SHORTEST..=LONGEST).contains(&(it.end - it.start)));
            assert!((MILDEST..=WORST).contains(&it.surcharge));
            assert_eq!(Shortage::at(fate, it.start), Some(*it));
            assert_eq!(Shortage::at(fate, it.end), None);
            assert_eq!(Shortage::coming(fate, it.start - NOTICE), Some(*it));
            assert_eq!(Shortage::coming(fate, it.start), None);
        }
        let calm = Fate {
            trouble: 0.0,
            ..fate
        };
        assert!((0..100).all(|year| Shortage::of_year(calm, year).is_none()));
    }

    #[test]
    fn prices_jump_and_then_fall_back_step_by_step() {
        let it = Shortage {
            commodity: Commodity::ManufacturedGoods,
            start: 100,
            recovery: 200,
            end: 300,
            surcharge: 0.4,
        };
        assert_eq!(it.surcharge_at(99), 0.0);
        assert_eq!(it.surcharge_at(100), 0.4);
        assert_eq!(it.surcharge_at(200), 0.4);
        assert_eq!(it.surcharge_at(250), 0.2);
        assert_eq!(it.surcharge_at(300), 0.0);
        assert_eq!(it.surcharges(100), [0.0, 0.4, 0.0]);
    }
}
