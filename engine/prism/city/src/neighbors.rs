//! What towns in the region around the city take in taxes. Their rates follow from the seed
//! of the map and the year, so that nothing has to be saved.

use prism_domain::compat::city_save::ByZone;
use prism_world::js_math::round;

use crate::weather::hash_unit;

const TICKS_PER_YEAR: u64 = 600;
/// Their councils decide on rates for so many years.
const TERM: u64 = 2;
/// In the first years they take as much as a new city does.
const USUAL: f64 = 0.1;
/// How far from it their rates can be.
const RANGE: f64 = 0.04;
/// Rates are full shares of this.
const STEP: f64 = 0.005;
/// How much of the difference to the usual rates residents and firms feel in the city.
pub const FELT: f64 = 0.5;

/// Which part of the taxes towns decide on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Neighbors {
    /// What they take of homes, and of shops and industry.
    pub homes: f64,
    pub firms: f64,
    /// The tick in which they decide again.
    pub until: u64,
}

impl Neighbors {
    pub fn at(seed: u32, tick: u64) -> Self {
        let term = tick / (TERM * TICKS_PER_YEAR);
        let rate = |what| {
            if term == 0 {
                return USUAL;
            }
            let rate = USUAL - RANGE + 2.0 * RANGE * hash_unit(seed, term, what);
            round(rate / STEP) * STEP
        };
        Self {
            homes: rate("neighbor-homes"),
            firms: rate("neighbor-firms"),
            until: (term + 1) * TERM * TICKS_PER_YEAR,
        }
    }

    /// How high a rate for firms seems to those who could also go to another town.
    pub fn felt_by_firms(&self, rate: f64) -> f64 {
        felt(rate, self.firms)
    }

    /// The same for each zone.
    pub(crate) fn felt(&self, rates: &ByZone) -> ByZone {
        ByZone {
            residential: felt(rates.residential, self.homes),
            commercial: felt(rates.commercial, self.firms),
            industrial: felt(rates.industrial, self.firms),
        }
    }
}

/// No tax can seem better than none.
fn felt(rate: f64, elsewhere: f64) -> f64 {
    f64::max(0.0, rate - FELT * (elsewhere - USUAL))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn towns_start_like_the_city_and_then_decide_every_two_years() {
        let first = Neighbors::at(7, 1199);
        assert_eq!(
            (first.homes, first.firms, first.until),
            (USUAL, USUAL, 1200)
        );
        assert_eq!(first.felt_by_firms(0.12), 0.12);
        let mut seen = Vec::new();
        for term in 1..200 {
            let now = Neighbors::at(7, term * 1200);
            assert_eq!(now, Neighbors::at(7, term * 1200 + 1199));
            for rate in [now.homes, now.firms] {
                assert!((USUAL - RANGE - 1e-9..=USUAL + RANGE + 1e-9).contains(&rate));
                seen.push(rate);
            }
        }
        let lowest = seen.iter().copied().fold(1.0, f64::min);
        let highest = seen.iter().copied().fold(0.0, f64::max);
        assert!(lowest < 0.07 && highest > 0.13, "{lowest} {highest}");
    }

    #[test]
    fn taxes_seem_lower_where_towns_take_more() {
        let of = |firms| Neighbors {
            homes: 0.1,
            firms,
            until: 0,
        };
        assert!((of(0.14).felt_by_firms(0.1) - 0.08).abs() < 1e-12);
        assert!((of(0.06).felt_by_firms(0.1) - 0.12).abs() < 1e-12);
        assert_eq!(of(0.14).felt_by_firms(0.0), 0.0);
    }
}
