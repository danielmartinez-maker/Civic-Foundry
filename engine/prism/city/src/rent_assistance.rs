//! Help with the rent for households with low incomes.
//!
//! They get a part of what their rent is above a fair share of their income. The landlord
//! gets the same rent as before. The city pays a small part of that, and the country,
//! which is not modeled, pays the rest.

pub use prism_domain::rent_assistance::Help;
use prism_domain::rent_assistance::SavedRentAssistance;

use crate::homes::{Band, Incomes};

/// At most this much is paid for a home in a month, and half of it if only half is paid.
pub const MOST_AID: f64 = 400.0;

/// The part of it that the city pays. The country pays the rest.
pub const CITY_SHARE: f64 = 0.1;

/// Saved money that cannot be.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvalidRentAssistance;

/// What a household with a low income gets each month for a home with this rent.
pub fn aid(help: Help, rent: f64, incomes: Incomes) -> f64 {
    let share = match help {
        Help::None => return 0.0,
        Help::Half => 0.5,
        Help::Full => 1.0,
    };
    let too_much = rent - incomes.fair_cost(Band::Lower);
    // Whole cents, so that the books of the city and the households agree. They are
    // rounded up, as people would still pay a little too much otherwise.
    (too_much.clamp(0.0, MOST_AID) * share * 100.0).ceil() / 100.0
}

/// What the city promised, and what it owes for it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RentAssistance(SavedRentAssistance);

impl RentAssistance {
    pub(crate) fn load(saved: Option<SavedRentAssistance>) -> Result<Self, InvalidRentAssistance> {
        let saved = saved.unwrap_or_default();
        (saved.owed.is_finite() && saved.owed >= 0.0)
            .then_some(Self(saved))
            .ok_or(InvalidRentAssistance)
    }

    pub(crate) fn saved(&self) -> Option<SavedRentAssistance> {
        (*self != Self::default()).then_some(self.0)
    }

    pub fn help(&self) -> Help {
        self.0.help
    }

    pub(crate) fn choose(&mut self, help: Help) {
        self.0.help = help;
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
    fn the_city_pays_a_part_of_what_is_too_much() {
        // People with low incomes can pay 525 dollars.
        assert_eq!(aid(Help::Full, 525.0, Incomes::default()), 0.0);
        assert_eq!(aid(Help::Full, 400.0, Incomes::default()), 0.0);
        assert_eq!(aid(Help::None, 625.0, Incomes::default()), 0.0);
        assert_eq!(aid(Help::Half, 625.0, Incomes::default()), 50.0);
        assert_eq!(aid(Help::Full, 625.0, Incomes::default()), 100.0);
        assert_eq!(aid(Help::Half, 1_500.0, Incomes::default()), MOST_AID / 2.0);
        // What is left to pay is never above the fair rent because of a rounding.
        assert_eq!(aid(Help::Full, 600.004, Incomes::default()), 75.01);
        assert_eq!(aid(Help::Full, 1_500.0, Incomes::default()), MOST_AID);
    }

    #[test]
    fn debts_that_cannot_be_are_refused() {
        let help = Help::Half;
        for owed in [-1.0, f64::NAN, f64::INFINITY] {
            let saved = SavedRentAssistance { help, owed };
            assert_eq!(
                RentAssistance::load(Some(saved)),
                Err(InvalidRentAssistance)
            );
        }
        let saved = SavedRentAssistance { help, owed: 20.0 };
        let mut loaded = RentAssistance::load(Some(saved)).unwrap();
        assert_eq!(loaded.saved(), Some(saved));
        assert_eq!((loaded.settle(), loaded.settle()), (20.0, 0.0));
        assert_eq!(RentAssistance::load(None).unwrap().saved(), None);
    }
}
