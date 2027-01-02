//! Ground water that deep wells pump up and rain brings back.

use prism_domain::groundwater::SavedGroundwater;
use prism_world::js_math::{clamp01, round};

use crate::features::Feature;
use crate::utilities::WATER_CAPACITY;

/// What the wells of a plant cost in a month.
pub const PRICE: f64 = 60.0;
/// What the wells of a plant add to its water, as a share of what a plant can make.
const WELLS: f64 = 0.4;
/// Below this level wells get less.
const LOW: f64 = 0.5;
/// What the wells of a plant take in a month, as a share of all ground water.
const TAKEN: f64 = 0.01;
/// What rain brings back in a month of a usual year.
const RAIN: f64 = 0.01;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Groundwater {
    has_wells: bool,
    site_rated: bool,
    /// From 0 for none left to 1.
    level: f64,
}

/// The water plants of a city.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Plants {
    pub count: usize,
    /// Current eligible site-rated clean output, already scaled for the regional level.
    pub site_units: u64,
    /// From 0 for a usual year to 1 for the worst drought.
    pub dryness: f64,
}

impl Default for Groundwater {
    fn default() -> Self {
        Self {
            has_wells: false,
            site_rated: false,
            level: 1.0,
        }
    }
}

impl Feature for Groundwater {
    type Saved = SavedGroundwater;
    type Reads = Plants;

    fn of_saved(saved: Self::Saved) -> Self {
        let SavedGroundwater {
            has_wells,
            site_rated,
            level,
        } = saved;
        Self {
            has_wells,
            site_rated,
            level,
        }
    }

    fn to_saved(&self) -> Self::Saved {
        let Self {
            has_wells,
            site_rated,
            level,
        } = *self;
        SavedGroundwater {
            has_wells,
            site_rated,
            level,
        }
    }

    fn can_be(&self, _: u64) -> bool {
        (0.0..=1.0).contains(&self.level)
    }

    fn pass_month(&mut self, plants: Plants) -> f64 {
        let pumping = if self.has_wells { plants.count } else { 0 };
        let change = if self.site_rated && self.has_wells {
            Self::change_site(plants.site_units, plants.dryness)
        } else {
            self.change(pumping, plants.dryness)
        };
        self.level = clamp01(self.level + change);
        PRICE * pumping as f64
    }
}

impl Groundwater {
    pub fn has_wells(&self) -> bool {
        self.has_wells
    }

    pub fn site_rated(&self) -> bool {
        self.site_rated
    }

    pub(crate) fn rate_sites(&mut self, enabled: bool) {
        self.site_rated = enabled;
    }

    pub fn level(&self) -> f64 {
        self.level
    }

    pub(crate) fn drill(&mut self, has_wells: bool) {
        self.has_wells = has_wells;
    }

    /// How much of their water wells still get, from 0 to 1.
    pub fn yielded(&self) -> f64 {
        clamp01(self.level / LOW)
    }

    /// Units of water that deep wells of one plant would get in a pass.
    pub fn units(&self) -> u64 {
        round(WATER_CAPACITY as f64 * WELLS * self.yielded()) as u64
    }

    /// Monthly net change with actual eligible site-rated output. These units
    /// already include regional depletion, so do not multiply by `yielded` again.
    pub fn change_site(site_units: u64, dryness: f64) -> f64 {
        RAIN * (1.0 - clamp01(dryness))
            - TAKEN * site_units as f64 / (WATER_CAPACITY as f64 * WELLS)
    }

    /// How much the level would change in a month with wells at so many plants. `dryness` is
    /// from 0 for a usual year to 1 for the worst drought.
    pub fn change(&self, plants: usize, dryness: f64) -> f64 {
        RAIN * (1.0 - clamp01(dryness)) - TAKEN * plants as f64 * self.yielded()
    }
}

/// Modelled derating for existing terrain depth. Full output through 3m, half
/// from 12m onward. The input base already reflects the existing regional level.
pub(crate) fn rated_site_units(base: u64, depth: f64, clean: f64) -> u64 {
    let factor = 1.0 - (depth - 3.0).clamp(0.0, 9.0) / 18.0;
    round(base as f64 * factor * clean) as u64
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plants(count: usize, dryness: f64) -> Plants {
        Plants {
            count,
            site_units: 0,
            dryness,
        }
    }

    #[test]
    fn wells_empty_the_ground_and_rain_fills_it() {
        let mut water = Groundwater::default();
        assert_eq!(water.pass_month(plants(3, 0.0)), 0.0);
        assert_eq!(water, Groundwater::default());
        water.drill(true);
        assert_eq!(water.units(), 60);
        assert_eq!(water.pass_month(plants(3, 0.0)), 3.0 * PRICE);
        assert!(water.level() < 1.0);
        for _ in 0..600 {
            water.pass_month(plants(3, 0.0));
        }
        // Three plants get no more than rain brings back.
        assert!((water.yielded() - 1.0 / 3.0).abs() < 1e-6, "{water:?}");
        assert_eq!(water.units(), 20);
        for _ in 0..60 {
            water.pass_month(plants(3, 1.0));
        }
        assert!(water.units() < 10, "{water:?}");
        water.drill(false);
        for _ in 0..101 {
            water.pass_month(plants(3, 0.0));
        }
        assert_eq!(water, Groundwater::default());
    }

    #[test]
    fn one_plant_takes_no_more_than_rain_brings() {
        let mut water = Groundwater::default();
        water.drill(true);
        for _ in 0..100 {
            water.pass_month(plants(1, 0.0));
        }
        assert_eq!(water.level(), 1.0);
    }

    #[test]
    fn saves_only_have_what_can_be() {
        let load = |has_wells, level| {
            Groundwater::load(
                Some(SavedGroundwater {
                    has_wells,
                    site_rated: false,
                    level,
                }),
                0,
            )
        };
        for level in [-0.1, 1.1, f64::NAN] {
            assert_eq!(load(true, level), None);
        }
        assert_eq!(load(false, 1.0), None);
        let water = load(false, 0.4).unwrap();
        assert_eq!(Groundwater::load(water.saved(), 0), Some(water));
        assert_eq!(Groundwater::default().saved(), None);
    }
    #[test]
    fn site_rated_wells_do_not_deplete_a_low_aquifer_twice() {
        let mut water = Groundwater::load(
            Some(SavedGroundwater {
                has_wells: true,
                site_rated: true,
                level: 0.25,
            }),
            0,
        )
        .unwrap();
        assert_eq!(water.units(), 30);
        assert_eq!(rated_site_units(30, 3.0, 1.0), 30);
        assert_eq!(rated_site_units(30, 12.0, 1.0), 15);
        assert_eq!(rated_site_units(30, 20.0, 1.0), 15);
        assert_eq!(rated_site_units(30, 12.0, 0.5), 8);
        let site_units = 45;
        assert_eq!(
            water.pass_month(Plants {
                count: 2,
                site_units,
                dryness: 0.0
            }),
            2.0 * PRICE
        );
        let expected = 0.25 + 0.01 - 0.01 * 45.0 / 60.0;
        assert!((water.level() - expected).abs() < 1e-12);
        water.drill(false);
        assert_eq!(
            water.pass_month(Plants {
                count: 2,
                site_units,
                dryness: 0.0
            }),
            0.0
        );
        assert!((water.level() - (expected + 0.01)).abs() < 1e-12);
    }
}
