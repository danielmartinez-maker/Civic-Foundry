//! Ramps, lifts and low curbs, so that people who cannot use steps get around.

use prism_domain::step_free::SavedStepFree;
use prism_world::js_math::clamp01;

/// What building costs in a month for each resident, until all is done.
const BUILDING: f64 = 1.2;
/// What keeping it in order costs in a month for each resident once all is done.
const UPKEEP: f64 = 0.2;
/// The share of the city that is done in a month.
const BUILT: f64 = 0.025;
/// The share that breaks in a month if nobody takes care of it.
const BROKEN: f64 = 0.01;
/// How many more get to work if all is done, for each one who does without. Bad roads and
/// long ways stay as they are.
pub const HELPED: f64 = 0.05;
/// Many small steps never add up exactly.
const CLOSE: f64 = 1e-9;

/// Saved ramps and lifts that cannot be.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvalidStepFree;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct StepFree {
    is_built: bool,
    /// From 0 to 1.
    done: f64,
}

impl StepFree {
    pub(crate) fn load(saved: Option<SavedStepFree>) -> Result<Self, InvalidStepFree> {
        let Some(SavedStepFree { is_built, done }) = saved else {
            return Ok(Self::default());
        };
        let loaded = Self { is_built, done };
        let is_valid = (0.0..=1.0).contains(&done) && loaded != Self::default();
        is_valid.then_some(loaded).ok_or(InvalidStepFree)
    }

    pub(crate) fn saved(&self) -> Option<SavedStepFree> {
        let Self { is_built, done } = *self;
        (*self != Self::default()).then_some(SavedStepFree { is_built, done })
    }

    /// A city that has them everywhere.
    pub(crate) fn finished() -> Self {
        Self {
            is_built: true,
            done: 1.0,
        }
    }

    /// Whether the city builds and maintains them.
    pub fn is_built(&self) -> bool {
        self.is_built
    }

    /// The share of the city that has them.
    pub fn done(&self) -> f64 {
        self.done
    }

    pub(crate) fn build(&mut self, is_built: bool) {
        self.is_built = is_built;
    }

    /// The share of those who get to work, if so many do without ramps and lifts.
    pub fn helped(&self, access: f64) -> f64 {
        if self.done == 0.0 {
            return access;
        }
        access.max((access * (1.0 + HELPED * self.done)).min(1.0))
    }

    /// What it costs this month in a city with so many residents, if the city cares.
    pub fn cost(&self, residents: f64) -> f64 {
        let building = if self.done < 1.0 { BUILDING } else { 0.0 };
        residents * (building + UPKEEP * self.done)
    }

    /// How many months of building are left.
    pub fn months_left(&self) -> f64 {
        ((1.0 - self.done) / BUILT - CLOSE).ceil().max(0.0)
    }

    /// The end of a month. Returns what it cost.
    pub(crate) fn pass_month(&mut self, residents: f64) -> f64 {
        let cost = if self.is_built {
            self.cost(residents)
        } else {
            0.0
        };
        let change = if self.is_built { BUILT } else { -BROKEN };
        let done = clamp01(self.done + change);
        self.done = if done > 1.0 - CLOSE {
            1.0
        } else if done < CLOSE {
            0.0
        } else {
            done
        };
        cost
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_takes_years_to_build_and_is_cheap_to_keep() {
        let mut ways = StepFree::default();
        assert_eq!(ways.pass_month(1_000.0), 0.0);
        assert_eq!(ways, StepFree::default());
        ways.build(true);
        let mut months = 0;
        let first = ways.cost(1_000.0);
        while ways.done() < 1.0 {
            assert_eq!(ways.months_left(), f64::from(40 - months));
            ways.pass_month(1_000.0);
            months += 1;
        }
        assert_eq!((months, ways.months_left()), (40, 0.0));
        assert!(ways.cost(1_000.0) < first / 5.0);
        ways.build(false);
        for _ in 0..100 {
            assert_eq!(ways.pass_month(1_000.0), 0.0);
        }
        assert_eq!(ways, StepFree::default());
    }

    #[test]
    fn a_few_more_get_to_work() {
        let mut ways = StepFree::default();
        assert_eq!(ways.helped(0.7), 0.7);
        ways.build(true);
        for _ in 0..40 {
            ways.pass_month(1.0);
        }
        assert!((ways.helped(0.7) - 0.735).abs() < 1e-12);
        assert_eq!(ways.helped(1.0), 1.0);
    }

    #[test]
    fn saves_only_have_what_can_be() {
        let load = |is_built, done| StepFree::load(Some(SavedStepFree { is_built, done }));
        for done in [-0.1, 1.1, f64::NAN] {
            assert_eq!(load(true, done), Err(InvalidStepFree));
        }
        assert_eq!(load(false, 0.0), Err(InvalidStepFree));
        let ways = load(false, 0.4).unwrap();
        assert_eq!(StepFree::load(ways.saved()), Ok(ways));
        assert_eq!(StepFree::default().saved(), None);
    }
}
