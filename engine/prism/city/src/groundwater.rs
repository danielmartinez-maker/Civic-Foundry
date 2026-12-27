//! Ground water that deep wells pump up and rain brings back.

use prism_domain::groundwater::SavedGroundwater;
use prism_world::js_math::{clamp01, round};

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

/// Saved ground water that cannot be.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvalidGroundwater;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Groundwater {
    has_wells: bool,
    /// From 0 for none left to 1.
    level: f64,
}

impl Default for Groundwater {
    fn default() -> Self {
        Self {
            has_wells: false,
            level: 1.0,
        }
    }
}

impl Groundwater {
    pub(crate) fn load(saved: Option<SavedGroundwater>) -> Result<Self, InvalidGroundwater> {
        let Some(SavedGroundwater { has_wells, level }) = saved else {
            return Ok(Self::default());
        };
        let loaded = Self { has_wells, level };
        let is_valid = (0.0..=1.0).contains(&level) && loaded != Self::default();
        is_valid.then_some(loaded).ok_or(InvalidGroundwater)
    }

    pub(crate) fn saved(&self) -> Option<SavedGroundwater> {
        let Self { has_wells, level } = *self;
        (*self != Self::default()).then_some(SavedGroundwater { has_wells, level })
    }

    pub fn has_wells(&self) -> bool {
        self.has_wells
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

    /// How much the level would change in a month with wells at so many plants. `dryness` is
    /// from 0 for a usual year to 1 for the worst drought.
    pub fn change(&self, plants: usize, dryness: f64) -> f64 {
        RAIN * (1.0 - clamp01(dryness)) - TAKEN * plants as f64 * self.yielded()
    }

    /// A month goes by with so many plants. Returns what their wells cost.
    pub(crate) fn pass_month(&mut self, plants: usize, dryness: f64) -> f64 {
        let pumping = if self.has_wells { plants } else { 0 };
        self.level = clamp01(self.level + self.change(pumping, dryness));
        PRICE * pumping as f64
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wells_empty_the_ground_and_rain_fills_it() {
        let mut water = Groundwater::default();
        assert_eq!(water.pass_month(3, 0.0), 0.0);
        assert_eq!(water, Groundwater::default());
        water.drill(true);
        assert_eq!(water.units(), 60);
        assert_eq!(water.pass_month(3, 0.0), 3.0 * PRICE);
        assert!(water.level() < 1.0);
        for _ in 0..600 {
            water.pass_month(3, 0.0);
        }
        // Three plants get no more than rain brings back.
        assert!((water.yielded() - 1.0 / 3.0).abs() < 1e-6, "{water:?}");
        assert_eq!(water.units(), 20);
        for _ in 0..60 {
            water.pass_month(3, 1.0);
        }
        assert!(water.units() < 10, "{water:?}");
        water.drill(false);
        for _ in 0..101 {
            water.pass_month(3, 0.0);
        }
        assert_eq!(water, Groundwater::default());
    }

    #[test]
    fn one_plant_takes_no_more_than_rain_brings() {
        let mut water = Groundwater::default();
        water.drill(true);
        for _ in 0..100 {
            water.pass_month(1, 0.0);
        }
        assert_eq!(water.level(), 1.0);
    }

    #[test]
    fn saves_only_have_what_can_be() {
        let load =
            |has_wells, level| Groundwater::load(Some(SavedGroundwater { has_wells, level }));
        for level in [-0.1, 1.1, f64::NAN] {
            assert_eq!(load(true, level), Err(InvalidGroundwater));
        }
        assert_eq!(load(false, 1.0), Err(InvalidGroundwater));
        let water = load(false, 0.4).unwrap();
        assert_eq!(Groundwater::load(water.saved()), Ok(water));
        assert_eq!(Groundwater::default().saved(), None);
    }
}
