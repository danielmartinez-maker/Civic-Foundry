//! Counselors in clinics and hospitals, who help people under stress.

use prism_domain::counselors::SavedCounselors;
use prism_world::js_math::clamp01;

/// What they take away of all that weighs on a household that doctors reach best.
pub const COUNSELORS_HELP: f64 = 0.2;
/// What they cost in a month for each resident whom clinics reach.
pub const COST_PER_HEAD: f64 = 0.4;

/// Saved numbers that cannot be.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvalidCounselors;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Counselors {
    is_paid: bool,
    owed: f64,
}

/// The share of what weighs on people that counselors take away. `care` is how well
/// healthcare reaches them, from 0 to 1.
pub(crate) fn help(care: f64) -> f64 {
    COUNSELORS_HELP * clamp01(care)
}

impl Counselors {
    pub(crate) fn load(saved: Option<SavedCounselors>) -> Result<Self, InvalidCounselors> {
        let Some(SavedCounselors { paid, owed }) = saved else {
            return Ok(Self::default());
        };
        let counselors = Self {
            is_paid: paid,
            owed,
        };
        let is_valid = owed.is_finite() && owed >= 0.0 && counselors != Self::default();
        is_valid.then_some(counselors).ok_or(InvalidCounselors)
    }

    pub(crate) fn saved(&self) -> Option<SavedCounselors> {
        let Self { is_paid, owed } = *self;
        (*self != Self::default()).then_some(SavedCounselors {
            paid: is_paid,
            owed,
        })
    }

    pub fn is_paid(&self) -> bool {
        self.is_paid
    }

    pub(crate) fn pay(&mut self, is_paid: bool) {
        self.is_paid = is_paid;
    }

    /// What the treasury has not paid yet.
    pub fn owed(&self) -> f64 {
        self.owed
    }

    pub(crate) fn owe(&mut self, dollars: f64) {
        self.owed += dollars;
    }

    /// Hands over the bill.
    pub(crate) fn settle(&mut self) -> f64 {
        std::mem::take(&mut self.owed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn they_help_more_where_doctors_are_near() {
        assert_eq!(help(0.0), 0.0);
        assert!(help(0.5) > 0.0 && help(0.5) < help(1.0));
        assert_eq!(help(3.0), COUNSELORS_HELP);
    }

    #[test]
    fn saves_only_have_what_can_be() {
        let load = |paid, owed| Counselors::load(Some(SavedCounselors { paid, owed }));
        for (paid, owed) in [(true, 0.0), (true, 4.5), (false, 4.5)] {
            let counselors = load(paid, owed).unwrap();
            assert_eq!(Counselors::load(counselors.saved()), Ok(counselors));
        }
        assert_eq!(Counselors::load(None), Ok(Counselors::default()));
        assert_eq!(Counselors::default().saved(), None);
        for (paid, owed) in [(false, 0.0), (true, -1.0), (true, f64::NAN)] {
            assert_eq!(load(paid, owed), Err(InvalidCounselors));
        }
    }
}
