//! Loans of new firms that the city vouches for. Banks lend those more, so that more of them
//! get over a bad start, but the city pays the bank if one fails.

use std::collections::BTreeMap;

use prism_domain::economy::FirmKind;
use prism_domain::loan_guarantees::{SavedLoanGuarantee, SavedLoanGuarantees};

use crate::economy::firms::{Firm, Trade};

/// What the city vouches for at first, for each job that is usual in the trade of a firm.
pub const LOAN_PER_JOB: f64 = 20.0;
/// It vouches for one of so many parts less each time the books of a firm are settled.
pub const PARTS: u32 = 8;

/// Saved guarantees that cannot be.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvalidLoanGuarantees;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct LoanGuarantees {
    is_offered: bool,
    /// How many parts are left, by the number of the firm.
    loans: BTreeMap<u64, u32>,
    owed: f64,
    paid: f64,
}

/// For how much of the debts of a new firm the city vouches.
pub fn loan(kind: FirmKind) -> f64 {
    f64::from(Trade::of(kind).jobs) * LOAN_PER_JOB
}

impl LoanGuarantees {
    /// `is_open` tells whether there is an open firm with a number.
    pub(crate) fn load(
        saved: Option<SavedLoanGuarantees>,
        is_open: impl Fn(u64) -> bool,
    ) -> Result<Self, InvalidLoanGuarantees> {
        let Some(saved) = saved else {
            return Ok(Self::default());
        };
        let is_ordered = saved.loans.is_sorted_by(|a, b| a.firm < b.firm);
        let are_sound = saved
            .loans
            .iter()
            .all(|it| (1..PARTS).contains(&it.parts) && is_open(it.firm));
        let loaded = Self {
            is_offered: saved.is_offered,
            loans: saved.loans.iter().map(|it| (it.firm, it.parts)).collect(),
            owed: saved.owed,
            paid: saved.paid,
        };
        let is_money = [loaded.owed, loaded.paid]
            .iter()
            .all(|it| it.is_finite() && *it >= 0.0);
        let is_valid = is_ordered && are_sound && is_money && loaded != Self::default();
        is_valid.then_some(loaded).ok_or(InvalidLoanGuarantees)
    }

    pub(crate) fn saved(&self) -> Option<SavedLoanGuarantees> {
        let loans = self.loans.iter();
        (*self != Self::default()).then(|| SavedLoanGuarantees {
            is_offered: self.is_offered,
            loans: loans
                .map(|(&firm, &parts)| SavedLoanGuarantee { firm, parts })
                .collect(),
            owed: self.owed,
            paid: self.paid,
        })
    }

    pub fn is_offered(&self) -> bool {
        self.is_offered
    }

    /// Loans that the city vouched for stay as they are.
    pub(crate) fn offer(&mut self, is_offered: bool) {
        self.is_offered = is_offered;
    }

    /// For how many cents of the debts of a firm the city vouches now.
    pub(crate) fn cover(&self, firm: &Firm) -> i64 {
        let is_new = firm.account.is_none_or(|it| it.settlements == 0);
        let parts = match self.loans.get(&firm.number.0) {
            Some(&parts) => parts,
            None if self.is_offered && is_new => PARTS,
            None => 0,
        };
        let cover = loan(firm.kind) * 100.0 * f64::from(parts) / f64::from(PARTS);
        cover.round() as i64
    }

    /// Banks ask for so many dollars.
    pub(crate) fn owe(&mut self, dollars: f64) {
        self.owed += dollars;
    }

    /// The firms with a loan, by number, and how many parts are left of each.
    pub fn loans(&self) -> &BTreeMap<u64, u32> {
        &self.loans
    }

    /// What the city paid banks so far.
    pub fn paid(&self) -> f64 {
        self.paid
    }

    /// Follows the firms after their books were settled. `new` ones settled theirs for the
    /// first time.
    pub(crate) fn follow(&mut self, is_open: impl Fn(u64) -> bool, new: impl Iterator<Item = u64>) {
        self.loans.retain(|&firm, parts| {
            *parts -= 1;
            *parts > 0 && is_open(firm)
        });
        if self.is_offered {
            self.loans.extend(new.map(|firm| (firm, PARTS - 1)));
        }
    }

    /// Hands over the bill.
    pub(crate) fn settle(&mut self) -> f64 {
        let bill = std::mem::take(&mut self.owed);
        self.paid += bill;
        bill
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::economy::accounts::Account;
    use crate::economy::names::Number;

    const SHOP: FirmKind = FirmKind::RetailLocal;

    #[test]
    fn the_city_vouches_for_less_each_time_and_only_for_firms_that_were_new() {
        let firm = |number, settlements| {
            let mut firm = Firm::forming(Number(number), 0, SHOP, 0);
            let mut account = Account::open(firm.sector());
            account.settlements = settlements;
            firm.account = Some(account);
            firm
        };
        let most = (loan(SHOP) * 100.0) as i64;
        let mut city = LoanGuarantees::default();
        assert_eq!(city.cover(&firm(1, 0)), 0);
        city.offer(true);
        assert_eq!(city.cover(&firm(1, 0)), most);
        assert_eq!(city.cover(&firm(1, 5)), 0, "it is not new");
        city.follow(|_| true, [1, 2].into_iter());
        assert_eq!(city.cover(&firm(1, 1)), most / 8 * 7);
        city.offer(false);
        assert_eq!(city.cover(&firm(3, 0)), 0);
        city.follow(|firm| firm == 1, [3].into_iter());
        assert_eq!(city.loans().iter().collect::<Vec<_>>(), [(&1, &6)]);
        for _ in 0..6 {
            city.follow(|_| true, [].into_iter());
        }
        assert_eq!(city, LoanGuarantees::default());
        for _ in 0..2 {
            city.owe(5.0);
            assert_eq!((city.settle(), city.settle()), (5.0, 0.0));
        }
        assert_eq!(city.paid(), 10.0);
    }

    #[test]
    fn saves_only_have_what_can_be() {
        let load = |loans: &[(u64, u32)], owed| {
            let loans = loans.iter();
            let saved = SavedLoanGuarantees {
                is_offered: false,
                loans: loans
                    .map(|&(firm, parts)| SavedLoanGuarantee { firm, parts })
                    .collect(),
                owed,
                paid: 0.0,
            };
            LoanGuarantees::load(Some(saved), |firm| firm < 9)
        };
        for (loans, owed) in [
            (&[] as &[_], 0.0),
            (&[(1, 0)], 0.0),
            (&[(1, 8)], 0.0),
            (&[(9, 1)], 0.0),
            (&[(2, 1), (1, 1)], 0.0),
            (&[(1, 1), (1, 1)], 0.0),
            (&[(1, 1)], -1.0),
            (&[(1, 1)], f64::NAN),
        ] {
            assert_eq!(load(loans, owed), Err(InvalidLoanGuarantees));
        }
        let city = load(&[(1, 3), (2, 7)], 5.0).unwrap();
        assert_eq!(LoanGuarantees::load(city.saved(), |_| true), Ok(city));
        assert_eq!(LoanGuarantees::default().saved(), None);
    }
}
