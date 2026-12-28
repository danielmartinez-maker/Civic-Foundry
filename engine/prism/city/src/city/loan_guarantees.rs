//! Loans of new firms in a city that vouches for them.

use std::collections::BTreeSet;

use super::City;
use crate::economy::TICKS_PER_SETTLEMENT;
use crate::loan_guarantees::LoanGuarantees;

impl City {
    pub fn loan_guarantees(&self) -> &LoanGuarantees {
        &self.loan_guarantees
    }

    /// Vouches for the loans of new firms from now on, or no longer.
    pub(super) fn do_vouch_for_loans(&mut self, is_offered: bool) {
        self.loan_guarantees.offer(is_offered);
    }

    /// What the city would have to pay if all firms that it vouches for failed now.
    pub fn loans_at_risk(&self) -> f64 {
        let firms = self.economy.firms().filter_map(|firm| {
            let cover = self.loan_guarantees.cover(firm);
            firm.account.map(|it| i64::min(it.debt, cover))
        });
        firms.sum::<i64>() as f64 / 100.0
    }

    /// Follows the firms that the city vouches for each time after books are settled.
    pub(super) fn follow_loans(&mut self, tick: u64) {
        if !tick.is_multiple_of(TICKS_PER_SETTLEMENT)
            || self.loan_guarantees == LoanGuarantees::default()
        {
            return;
        }
        let firms = self.economy.firms().filter(|firm| firm.is_open());
        let open: BTreeSet<_> = firms.map(|firm| firm.number.0).collect();
        let firms = self.economy.firms().filter(|firm| firm.is_open());
        let new = firms.filter(|firm| firm.account.is_some_and(|it| it.settlements == 1));
        let new: Vec<_> = new.map(|firm| firm.number.0).collect();
        self.loan_guarantees
            .follow(|firm| open.contains(&firm), new.into_iter());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::city::CityError;
    use crate::city::press::TICKS_PER_MONTH;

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
        assert_eq!(refused.err(), Some(CityError::LoanGuarantees));
    }
}
