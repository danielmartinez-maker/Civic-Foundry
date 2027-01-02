//! Counselors in clinics and hospitals, who help people under stress.

use prism_domain::counselors::SavedCounselors;
use prism_world::js_math::clamp01;

use crate::features::{Feature, is_money};

/// What they take away of all that weighs on a household that doctors reach best.
pub const COUNSELORS_HELP: f64 = 0.2;
/// What they cost in a month for each resident whom clinics reach.
pub const COST_PER_HEAD: f64 = 0.4;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Counselors {
    is_paid: bool,
    owed: f64,
    desk: Option<u64>,
}

/// The share of what weighs on people that counselors take away. `care` is how well
/// healthcare reaches them, from 0 to 1.
pub(crate) fn help(care: f64) -> f64 {
    COUNSELORS_HELP * clamp01(care)
}

impl Feature for Counselors {
    type Saved = SavedCounselors;
    type Reads = ();

    fn of_saved(saved: Self::Saved) -> Self {
        let SavedCounselors { paid, owed } = saved;
        Self {
            is_paid: paid,
            owed,
            desk: None,
        }
    }

    fn to_saved(&self) -> Self::Saved {
        let Self { is_paid, owed, .. } = *self;
        SavedCounselors {
            paid: is_paid,
            owed,
        }
    }

    fn saved(&self) -> Option<SavedCounselors> {
        (self.is_paid || self.owed != 0.0).then(|| self.to_saved())
    }

    fn can_be(&self, _: u64) -> bool {
        is_money(self.owed)
    }

    /// Hands over the bill.
    fn pass_month(&mut self, (): ()) -> f64 {
        std::mem::take(&mut self.owed)
    }
}

impl Counselors {
    pub fn desk(&self) -> Option<u64> {
        self.desk
    }

    pub(crate) fn set_desk(&mut self, desk: Option<u64>) {
        self.desk = desk;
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
        let load = |paid, owed| Counselors::load(Some(SavedCounselors { paid, owed }), 0);
        for (paid, owed) in [(true, 0.0), (true, 4.5), (false, 4.5)] {
            let counselors = load(paid, owed).unwrap();
            assert_eq!(Counselors::load(counselors.saved(), 0), Some(counselors));
        }
        assert_eq!(Counselors::load(None, 0), Some(Counselors::default()));
        assert_eq!(Counselors::default().saved(), None);
        for (paid, owed) in [(false, 0.0), (true, -1.0), (true, f64::NAN)] {
            assert_eq!(load(paid, owed), None);
        }
    }
}
