//! Family doctors, who treat many patients so that they do not need a clinic.

use prism_domain::family_doctors::SavedFamilyDoctors;
use prism_world::js_math::clamp01;

/// What a resident with a family doctor costs the city in a month.
pub const PRICE: f64 = 1.8;
/// The share of the patients of a family doctor who do not need a clinic any more.
pub const TREATED: f64 = 0.4;
/// The share of residents who can find one.
const MOST: f64 = 0.9;
/// The share of residents who find one in a month.
const FOUND: f64 = 0.05;
/// The share who lose theirs in a month if the city no longer pays.
const LOST: f64 = 0.1;
/// Many small steps never add up exactly.
const CLOSE: f64 = 1e-9;

/// Saved family doctors that cannot be.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvalidFamilyDoctors;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FamilyDoctors {
    are_paid: bool,
    /// From 0 to `MOST`.
    share: f64,
}

impl FamilyDoctors {
    pub(crate) fn load(saved: Option<SavedFamilyDoctors>) -> Result<Self, InvalidFamilyDoctors> {
        let Some(SavedFamilyDoctors { are_paid, share }) = saved else {
            return Ok(Self::default());
        };
        let loaded = Self { are_paid, share };
        let is_valid = (0.0..=MOST).contains(&share) && loaded != Self::default();
        is_valid.then_some(loaded).ok_or(InvalidFamilyDoctors)
    }

    pub(crate) fn saved(&self) -> Option<SavedFamilyDoctors> {
        let Self { are_paid, share } = *self;
        (*self != Self::default()).then_some(SavedFamilyDoctors { are_paid, share })
    }

    pub fn are_paid(&self) -> bool {
        self.are_paid
    }

    /// The share of residents who have one.
    pub fn share(&self) -> f64 {
        self.share
    }

    /// The share of residents who have one after a long time, if the city pays.
    pub fn in_the_end() -> f64 {
        MOST
    }

    pub(crate) fn pay(&mut self, are_paid: bool) {
        self.are_paid = are_paid;
    }

    /// How many still go to a clinic, of all who would without family doctors.
    pub fn left(&self) -> f64 {
        left(self.share)
    }

    /// The end of a month.
    pub(crate) fn pass_month(&mut self) {
        let change = if self.are_paid { FOUND } else { -LOST };
        let share = (self.share + change).clamp(0.0, MOST);
        self.share = if share > MOST - CLOSE {
            MOST
        } else if share < CLOSE {
            0.0
        } else {
            share
        };
    }
}

/// How many still go to a clinic if so many residents have a family doctor.
pub fn left(share: f64) -> f64 {
    1.0 - TREATED * clamp01(share)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn after(months: usize, mut it: FamilyDoctors) -> FamilyDoctors {
        for _ in 0..months {
            it.pass_month();
        }
        it
    }

    #[test]
    fn residents_find_one_and_lose_them_again() {
        assert_eq!(after(5, FamilyDoctors::default()), FamilyDoctors::default());
        let mut doctors = FamilyDoctors::default();
        doctors.pay(true);
        assert_eq!(doctors.left(), 1.0);
        let half = after(10, doctors);
        assert!((half.share() - 0.5).abs() < 1e-12);
        assert!((half.left() - 0.8).abs() < 1e-12);
        let mut all = after(50, doctors);
        assert_eq!(all.share(), MOST);
        all.pay(false);
        assert!(after(3, all).share() > 0.5);
        assert_eq!(after(20, all), FamilyDoctors::default());
    }

    #[test]
    fn saves_only_have_what_can_be() {
        let load =
            |are_paid, share| FamilyDoctors::load(Some(SavedFamilyDoctors { are_paid, share }));
        for share in [-0.1, 0.95, f64::NAN] {
            assert_eq!(load(true, share), Err(InvalidFamilyDoctors));
        }
        assert_eq!(load(false, 0.0), Err(InvalidFamilyDoctors));
        let doctors = load(false, 0.4).unwrap();
        assert_eq!(FamilyDoctors::load(doctors.saved()), Ok(doctors));
        assert_eq!(FamilyDoctors::default().saved(), None);
    }
}
