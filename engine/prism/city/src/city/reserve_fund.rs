//! What the city sets aside, and when it takes that back.

use super::City;
use crate::Invalid;
use crate::budget::Bill;
use crate::credit_history::Terms;
use crate::reserve_fund::{FROM_FUND, INTO_FUND, ReserveFund, costs};

impl City {
    pub fn reserve_fund(&self) -> &ReserveFund {
        &self.reserve_fund
    }

    /// What bills and debt service came to in the last month.
    pub fn monthly_costs(&self) -> f64 {
        costs(&self.conditions.settlement)
    }

    /// Changes how many months of costs the fund is meant to hold, or changes nothing.
    /// Returns how much money came back.
    pub(super) fn do_set_reserve_fund(&mut self, months: u32) -> Result<f64, Invalid> {
        let freed = self.reserve_fund.resize(months, self.monthly_costs())?;
        if freed > 0.0 {
            self.treasury.credit(freed, FROM_FUND.into());
        }
        Ok(freed)
    }

    /// What lenders think of the city now.
    pub(super) fn lending_terms(&self) -> Terms {
        let mut terms = self.credit_history.terms();
        terms.premium -= self.reserve_fund.discount(self.monthly_costs());
        terms.claims = self.pensions.as_debt();
        self.debt_rule().apply(&mut terms);
        terms
    }

    /// Takes from the fund what the city lacks for the bills of this month.
    pub(super) fn use_reserve_fund(&mut self, bill: &Bill) {
        let there = self.treasury.balance() + bill.income();
        let missing = bill.cost() + self.bonds.payment() - there;
        let given = self.reserve_fund.help(missing);
        if given > 0.0 {
            self.treasury.credit(given, FROM_FUND.into());
        }
    }

    /// Pays into the fund after the bills are paid.
    pub(super) fn fill_reserve_fund(&mut self) {
        let cash = self.treasury.balance();
        let wanted = self.reserve_fund.wants(&self.conditions.settlement, cash);
        let is_paid = wanted > 0.0 && self.treasury.try_debit(wanted, INTO_FUND.into()).is_ok();
        self.reserve_fund
            .pass_month(if is_paid { wanted } else { 0.0 });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::city::CityError;

    fn pass(city: &mut City, ticks: u64) {
        for _ in 0..ticks {
            city.step().unwrap();
        }
    }

    fn save(city: &City) -> Vec<u8> {
        serde_json::to_vec(&city.saved()).unwrap()
    }

    /// A city with a fund that holds this much, and so much cash.
    fn with_fund(balance: f64, cash: f64) -> City {
        let mut city = City::living().ok().unwrap();
        pass(&mut city, 150);
        let mut saved = serde_json::to_value(city.saved()).unwrap();
        saved["reserveFund"] = serde_json::json!({ "months": 6, "balance": balance });
        let mut city = City::load(saved.to_string().as_bytes()).ok().unwrap();
        let spare = city.treasury.balance() - cash;
        city.treasury
            .try_debit(spare, "Terrain earthworks".into())
            .unwrap();
        city
    }

    fn bill(services: f64) -> Bill {
        Bill {
            services,
            ..Bill::default()
        }
    }

    #[test]
    fn it_pays_bills_that_the_city_could_not_pay() {
        let mut city = with_fund(10_000.0, 100.0);
        city.use_reserve_fund(&bill(90.0));
        assert_eq!(city.reserve_fund().balance(), 10_000.0);
        city.use_reserve_fund(&bill(600.0));
        let given = 10_000.0 - city.reserve_fund().balance();
        assert!((500.0..=502.0).contains(&given), "{given}");
        assert_eq!(city.treasury.balance(), 100.0 + given);
        // With less than what is missing, it gives all that there is.
        city.use_reserve_fund(&bill(1e6));
        assert_eq!(city.reserve_fund().balance(), 0.0);
        assert!((city.treasury.balance() - 10_100.0).abs() < 1e-6);
        assert_eq!(city.treasury.audit().mistakes(), 0);
    }

    #[test]
    fn money_only_moves_and_comes_back() {
        let mut city = with_fund(0.0, 5_000.0);
        city.conditions.settlement.net_recurring_balance = 400.0;
        city.conditions.settlement.facility_operating_cost = 1_000.0;
        city.fill_reserve_fund();
        assert_eq!(city.reserve_fund().balance(), 200.0);
        assert_eq!(city.treasury.balance(), 4_800.0);
        assert!(city.set_reserve_fund(4).is_err());
        assert_eq!(city.set_reserve_fund(0), Ok(200.0));
        assert_eq!(city.treasury.balance(), 5_000.0);
    }

    #[test]
    fn lenders_ask_less_from_a_city_with_a_fund() {
        let rate = |balance| {
            let city = with_fund(balance, 1_000.0);
            city.bond_offer(10_000.0, 24).unwrap().rate
        };
        let costs = with_fund(0.0, 1_000.0).monthly_costs();
        assert!(costs > 0.0);
        let (none, half, full) = (rate(0.0), rate(3.0 * costs), rate(60.0 * costs));
        assert!((none - half - 0.0025).abs() < 1e-9);
        assert!((none - full - 0.005).abs() < 1e-9);
    }

    #[test]
    fn a_loaded_city_goes_on_in_the_same_way() {
        let mut city = City::living().ok().unwrap();
        let text = String::from_utf8(save(&city)).unwrap();
        assert!(!text.contains("\"reserveFund\""));
        city.set_reserve_fund(3).unwrap();
        pass(&mut city, 130);
        let mut loaded = City::load(&save(&city)).unwrap();
        assert_eq!(loaded.reserve_fund(), city.reserve_fund());
        pass(&mut city, 200);
        pass(&mut loaded, 200);
        assert_eq!(save(&loaded), save(&city));
        let mut bad = serde_json::to_value(city.saved()).unwrap();
        bad["reserveFund"]["months"] = 5.into();
        let refused = City::load(bad.to_string().as_bytes());
        assert_eq!(refused.err(), Some(CityError::Damaged("reserve fund")));
    }
}
