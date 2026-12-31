//! Money for families with children.
//!
//! They get it for each child. The city pays a small part of it, and the country, which is
//! not modeled, pays the rest.

pub use prism_domain::family_allowance::Allowance;
use prism_domain::family_allowance::SavedFamilyAllowance;

pub const ALLOWANCES: [Allowance; 3] = [Allowance::None, Allowance::Small, Allowance::Large];

/// The part of it that the city pays.
pub const CITY_SHARE: f64 = 0.1;

/// What a family gets each month for each child.
pub fn each(allowance: Allowance) -> f64 {
    match allowance {
        Allowance::None => 0.0,
        Allowance::Small => 60.0,
        Allowance::Large => 120.0,
    }
}

/// Saved money that cannot be, or a field that says nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvalidFamilyAllowance;

/// What the city promised, and what it owes for it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FamilyAllowance(SavedFamilyAllowance);

impl FamilyAllowance {
    pub(crate) fn load(
        saved: Option<SavedFamilyAllowance>,
    ) -> Result<Self, InvalidFamilyAllowance> {
        let Some(saved) = saved else {
            return Ok(Self::default());
        };
        let is_valid = saved.owed.is_finite() && saved.owed >= 0.0 && saved != Default::default();
        is_valid
            .then_some(Self(saved))
            .ok_or(InvalidFamilyAllowance)
    }

    pub(crate) fn saved(&self) -> Option<SavedFamilyAllowance> {
        (*self != Self::default()).then_some(self.0)
    }

    pub fn allowance(&self) -> Allowance {
        self.0.allowance
    }

    pub(crate) fn choose(&mut self, allowance: Allowance) {
        self.0.allowance = allowance;
    }

    pub(crate) fn owe(&mut self, amount: f64) {
        self.0.owed += amount;
    }

    /// Hands over the bill.
    pub(crate) fn settle(&mut self) -> f64 {
        std::mem::take(&mut self.0.owed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saves_only_have_what_can_be() {
        let mut families = FamilyAllowance::default();
        assert_eq!(families.saved(), None);
        families.choose(Allowance::Large);
        families.owe(20.0);
        assert_eq!(FamilyAllowance::load(families.saved()), Ok(families));
        assert_eq!((families.settle(), families.settle()), (20.0, 0.0));
        let allowance = Allowance::None;
        for owed in [0.0, -1.0, f64::NAN, f64::INFINITY] {
            let saved = Some(SavedFamilyAllowance { allowance, owed });
            assert_eq!(FamilyAllowance::load(saved), Err(InvalidFamilyAllowance));
        }
    }
}
