//! Bad years in the region around the city, when people spend less and buy less from it.
//! Whether and when one comes follows from the seed of the map and the year, so that
//! nothing has to be saved and forecasts are always right.

use prism_world::js_math::round;

use crate::weather::{Fate, hash_unit};

const TICKS_PER_YEAR: u64 = 600;
/// A new city has some years to grow first.
const FIRST_YEAR: u64 = 3;
/// The share of years with one.
const FREQUENCY: f64 = 0.25;
const LATEST_START: u64 = 300;
const SHORTEST: u64 = 150;
const LONGEST: u64 = 300;
/// How much less people buy.
const MILDEST: f64 = 0.1;
const DEEPEST: f64 = 0.3;
/// How long before it starts people know.
pub const NOTICE: u64 = 100;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Slump {
    pub start: u64,
    /// The first tick after it.
    pub end: u64,
    /// How much less shops, hotels and exporters sell, as a share.
    pub depth: f64,
}

impl Slump {
    /// The one that starts in a year, if there is one. It ends in the same year.
    fn of_year(fate: Fate, year: u64) -> Option<Self> {
        let roll = |what| hash_unit(fate.seed, year, what);
        if year < FIRST_YEAR || !fate.brings("slump", year, FREQUENCY) {
            return None;
        }
        let pick = |what, range: u64| (roll(what) * (range + 1) as f64) as u64;
        let start = year * TICKS_PER_YEAR + pick("slump-start", LATEST_START);
        let depth = MILDEST + roll("slump-depth") * (DEEPEST - MILDEST);
        Some(Self {
            start,
            end: start + SHORTEST + pick("slump-length", LONGEST - SHORTEST),
            depth: round(depth * 100.0) / 100.0,
        })
    }

    /// The one that lasts now.
    pub fn at(fate: Fate, tick: u64) -> Option<Self> {
        let slump = Self::of_year(fate, tick / TICKS_PER_YEAR)?;
        (slump.start..slump.end).contains(&tick).then_some(slump)
    }

    /// The one that people know will come.
    pub fn coming(fate: Fate, tick: u64) -> Option<Self> {
        let slump = Self::of_year(fate, (tick + NOTICE) / TICKS_PER_YEAR)?;
        let known = slump.start.saturating_sub(NOTICE)..slump.start;
        known.contains(&tick).then_some(slump)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn some_years_have_one_and_forecasts_are_right() {
        let mut slumps = 0;
        for seed in 0..20 {
            let fate = Fate::from(seed);
            for year in 0..50 {
                let Some(slump) = Slump::of_year(fate, year) else {
                    continue;
                };
                slumps += 1;
                assert!(year >= FIRST_YEAR);
                assert!((SHORTEST..=LONGEST).contains(&(slump.end - slump.start)));
                assert!((MILDEST..=DEEPEST).contains(&slump.depth));
                assert_eq!(Slump::at(fate, slump.start), Some(slump));
                assert_eq!(Slump::at(fate, slump.end - 1), Some(slump));
                assert_eq!(Slump::at(fate, slump.start - 1), None);
                assert_eq!(Slump::at(fate, slump.end), None);
                assert_eq!(Slump::coming(fate, slump.start - NOTICE), Some(slump));
                assert_eq!(Slump::coming(fate, slump.start - 1), Some(slump));
                assert_eq!(Slump::coming(fate, slump.start), None);
            }
        }
        // A quarter of 47 years on 20 maps.
        assert!((170..300).contains(&slumps), "{slumps}");
    }
}
