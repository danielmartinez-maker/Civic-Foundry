//! Loans of new firms that the city vouches for. Banks lend those more, so that more of them
//! get over a bad start, but the city pays the bank if one fails.

use std::collections::{BTreeMap, BTreeSet};

use prism_domain::economy::FirmKind;
use prism_domain::loan_guarantees::{SavedLoanGuarantee, SavedLoanGuarantees};

use super::City;
use super::features::InCity;
use crate::economy::firms::{Firm, Trade};
use crate::economy::{Economy, TICKS_PER_SETTLEMENT};
use crate::features::{Feature, is_money};

/// What the city vouches for at first, for each job that is usual in the trade of a firm.
pub const LOAN_PER_JOB: f64 = 20.0;
/// It vouches for one of so many parts less each time the books of a firm are settled.
pub const PARTS: u32 = 8;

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

impl Feature for LoanGuarantees {
    type Saved = SavedLoanGuarantees;
    type Reads = ();

    fn of_saved(saved: Self::Saved) -> Self {
        let SavedLoanGuarantees {
            is_offered,
            loans,
            owed,
            paid,
        } = saved;
        let loans = loans.iter().map(|it| (it.firm, it.parts)).collect();
        Self {
            is_offered,
            loans,
            owed,
            paid,
        }
    }

    fn to_saved(&self) -> Self::Saved {
        let loans = self.loans.iter();
        SavedLoanGuarantees {
            is_offered: self.is_offered,
            loans: loans
                .map(|(&firm, &parts)| SavedLoanGuarantee { firm, parts })
                .collect(),
            owed: self.owed,
            paid: self.paid,
        }
    }

    /// The city checks whether there are or were such firms, as only it knows them.
    fn can_be(&self, _: u64) -> bool {
        self.loans.values().all(|parts| (1..PARTS).contains(parts))
            && is_money(self.owed)
            && is_money(self.paid)
    }

    /// Banks get what they asked for.
    fn pass_month(&mut self, (): ()) -> f64 {
        let bill = std::mem::take(&mut self.owed);
        self.paid += bill;
        bill
    }
}

impl LoanGuarantees {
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
        let parts = match self.loans.get(&firm.number.get()) {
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
}

impl InCity for LoanGuarantees {
    fn read(&self, _: &City) {}
}

impl City {
    pub fn loan_guarantees(&self) -> &LoanGuarantees {
        &self.features.loan_guarantees
    }

    /// Vouches for the loans of new firms from now on, or no longer.
    pub(super) fn do_vouch_for_loans(&mut self, is_offered: bool) {
        self.features.loan_guarantees.offer(is_offered);
    }

    /// What the city would have to pay if all firms that it vouches for failed now.
    pub fn loans_at_risk(&self) -> f64 {
        let firms = self.economy.firms().filter_map(|firm| {
            let cover = self.features.loan_guarantees.cover(firm);
            firm.account.map(|it| i64::min(it.debt, cover))
        });
        firms.sum::<i64>() as f64 / 100.0
    }

    /// Follows the firms that the city vouches for each time after books are settled.
    pub(super) fn follow_loans(&mut self, tick: u64) {
        if Economy::ticks_to_settlement(tick) != TICKS_PER_SETTLEMENT
            || self.features.loan_guarantees == LoanGuarantees::default()
        {
            return;
        }
        let firms = self.economy.firms().filter(|firm| firm.is_open());
        let open: BTreeSet<_> = firms.map(|firm| firm.number.get()).collect();
        let firms = self.economy.firms().filter(|firm| firm.is_open());
        let new = firms.filter(|firm| firm.account.is_some_and(|it| it.settlements == 1));
        let new: Vec<_> = new.map(|firm| firm.number.get()).collect();
        self.features.loan_guarantees
            .follow(|firm| open.contains(&firm), new.into_iter());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::economy::accounts::Account;
    use crate::economy::names::FirmNumber;
    use crate::city::CityError;
    use crate::city::press::TICKS_PER_MONTH;

    const SHOP: FirmKind = FirmKind::RetailLocal;

    #[test]
    fn the_city_vouches_for_less_each_time_and_only_for_firms_that_were_new() {
        let firm = |number, settlements| {
            let mut firm = Firm::forming(FirmNumber::new(number), 0, SHOP, 0);
            let mut account = Account::open(firm.sector(), firm.job_capacity);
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
            assert_eq!((city.pass_month(()), city.pass_month(())), (5.0, 0.0));
        }
        assert_eq!(city.paid(), 10.0);
    }

    fn save(city: &City) -> Vec<u8> {
        serde_json::to_vec(&city.saved()).unwrap()
    }

    fn pass(city: &mut City, ticks: u64) {
        for _ in 0..ticks {
            city.step().unwrap();
        }
    }

    #[test]
    fn more_new_firms_get_over_a_bad_start_and_the_city_pays_for_the_others() {
        let years = |is_offered| {
            let mut city = City::living().ok().unwrap();
            city.vouch_for_loans(is_offered);
            pass(&mut city, 16 * TICKS_PER_SETTLEMENT);
            let closures = city.economy().report(city.tick).business_closures;
            (closures, city.loan_guarantees().paid())
        };
        let ((closed, paid), (closed_alone, nothing)) = (years(true), years(false));
        assert!(closed < closed_alone, "{closed} and {closed_alone}");
        assert!(paid > 0.0 && nothing == 0.0);
    }

    #[test]
    fn the_treasury_pays_what_banks_ask_for() {
        let mut city = City::living().ok().unwrap();
        city.vouch_for_loans(true);
        while city.loan_guarantees().paid() == 0.0 {
            pass(&mut city, 1);
            assert!(city.tick < 5000);
        }
        let cost = city.last_settlement().service_operating_cost;
        let paid = city.loan_guarantees().paid();
        pass(&mut city, TICKS_PER_MONTH);
        assert_eq!(city.loan_guarantees().paid(), paid, "only once");
        let without = city.last_settlement().service_operating_cost;
        assert!(cost >= without + 0.9 * paid, "{cost} {without} {paid}");
    }

    #[test]
    fn a_loaded_city_goes_on_in_the_same_way() {
        let mut city = City::living().ok().unwrap();
        assert!(
            !String::from_utf8(save(&city))
                .unwrap()
                .contains("\"loanGuarantees\"")
        );
        city.vouch_for_loans(true);
        while city.loan_guarantees().loans().is_empty() {
            pass(&mut city, 1);
            assert!(city.tick < 5000);
        }
        let mut loaded = City::load(&save(&city)).unwrap();
        assert_eq!(loaded.loan_guarantees(), city.loan_guarantees());
        pass(&mut city, 300);
        pass(&mut loaded, 300);
        assert_eq!(save(&loaded), save(&city));
        let mut bad = serde_json::to_value(city.saved()).unwrap();
        bad["loanGuarantees"]["paid"] = serde_json::json!(-1);
        let refused = City::load(bad.to_string().as_bytes());
        assert_eq!(refused.err(), Some(CityError::Damaged("loan_guarantees")));
        let mut bad = serde_json::to_value(city.saved()).unwrap();
        bad["loanGuarantees"]["loans"] = serde_json::json!([{"firm": 1_000_000, "parts": 3}]);
        let refused = City::load(bad.to_string().as_bytes());
        assert_eq!(refused.err(), Some(CityError::Damaged("loan_guarantees")));
    }

    #[test]
    fn a_city_loads_after_the_building_of_a_firm_with_a_loan_is_gone() {
        let mut city = City::living().ok().unwrap();
        city.vouch_for_loans(true);
        while city.loan_guarantees().loans().is_empty() {
            pass(&mut city, 1);
            assert!(city.tick < 5000);
        }
        let number = *city.loan_guarantees().loans().keys().next().unwrap();
        let mut firms = city.economy().firms();
        let cell = firms.find(|it| it.number.get() == number).unwrap().cell;
        let width = city.world().terrain().grid.width;
        let _ = city.bulldoze(cell % width, cell / width);
        pass(&mut city, 1);
        assert!(!city.economy().is_open(number));
        assert!(city.loan_guarantees().loans().contains_key(&number));
        assert_eq!(save(&City::load(&save(&city)).unwrap()), save(&city));
    }
}
