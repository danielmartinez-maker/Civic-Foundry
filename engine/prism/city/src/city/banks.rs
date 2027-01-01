//! Adds up what those who know it say about the money that people keep and owe.

use super::City;
use crate::banks::{Banks, Customers};
use crate::economy::banks::{loss_everywhere, savings_interest};
use crate::households::Others;

impl City {
    /// What savings earn in a year, as a share of them. Banks that lose loans pay less.
    pub fn savings_interest(&self) -> f64 {
        savings_interest(loss_everywhere(self.economy.sectors()))
    }

    /// What a month brings households and costs them, besides work, aid and their home.
    pub(super) fn other_money(&self) -> Others {
        Others {
            interest: self.savings_interest(),
            car_tax: crate::car_tax::price(self.car_tax().rate()),
            cars: self.car_shares(),
            wage_tax: crate::wage_tax::share(self.wage_tax().rate()),
            debt_help: self.debt_advice().most(),
        }
    }

    pub fn banks(&self) -> Banks {
        let accounts = self.economy.firms().filter_map(|it| it.account);
        let firms = accounts.fold(Customers::default(), |sum, it| Customers {
            deposits: sum.deposits + it.cash,
            loans: sum.loans + it.debt,
        });
        let (deposits, loans) = self.households.money_and_debts();
        Banks {
            firms,
            owners: self.property.ledger.with_banks(),
            home_buyers: Customers {
                deposits: 0,
                loans: self.property.mortgages.outstanding(),
            },
            households: Customers { deposits, loans },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::economy::banks::{INTEREST, loss, loss_everywhere};

    fn town(ticks: u64) -> City {
        let mut city = City::living().ok().unwrap();
        for _ in 0..ticks {
            city.step().unwrap();
        }
        city
    }

    #[test]
    fn the_banks_agree_with_the_books_of_all_others() {
        let city = town(1_500);
        let banks = city.banks();
        let ledger = city.economy().ledger();
        // Lenders gave what firms still owe or never repaid, and got interest.
        let given = banks.firms.loans + ledger.written_off - ledger.flows.interest;
        assert_eq!(-ledger.balances.lenders, given);
        assert!(banks.firms.loans > 0 && ledger.written_off > 0);

        let households = banks.households;
        assert_eq!(
            households.deposits - households.loans,
            city.households.wealth()
        );
        let of_owners = &city.property().ledger.saved().owners;
        let net: i64 = of_owners
            .iter()
            .map(|it| it.cash - it.debt - it.construction_debt_cents)
            .sum();
        assert_eq!(banks.owners.deposits - banks.owners.loans, net);
    }

    #[test]
    fn sectors_that_did_not_repay_pay_more_for_loans() {
        let mut city = town(0);
        let mut seen = [false; 2];
        for _ in 0..2_000 {
            city.step().unwrap();
            let everyone = INTEREST * (1.0 + loss_everywhere(city.economy().sectors()));
            for (&sector, book) in city.economy().sectors() {
                let asked = city.economy().interest_in(sector);
                assert!((INTEREST..=4.0 * INTEREST).contains(&asked));
                assert_eq!(asked > everyone, loss(book) > 0.0, "{sector:?}");
                seen[usize::from(asked > everyone)] = true;
            }
        }
        assert_eq!(seen, [true; 2], "some repaid, and others did not");
    }

    #[test]
    fn firms_at_risk_are_a_part_of_those_with_debts() {
        let mut city = town(0);
        assert_eq!(city.economy().exposure().at_risk, 0);
        let mut most = 0;
        for _ in 0..1_500 {
            city.step().unwrap();
            let exposure = city.economy().exposure();
            assert!(exposure.at_risk <= exposure.debtors);
            assert!((0..=exposure.owed).contains(&exposure.uncovered));
            assert!(exposure.owed <= city.banks().firms.loans);
            assert_eq!(exposure.interest_then > INTEREST, exposure.uncovered > 0);
            most = most.max(exposure.at_risk);
        }
        assert!(most > 0, "no firm was ever at risk");
    }

    #[test]
    fn a_loaded_city_asks_the_same() {
        let mut city = town(1_100);
        let saved = |city: &City| serde_json::to_value(city.saved()).unwrap();
        let mut again = City::load(saved(&city).to_string().as_bytes())
            .ok()
            .unwrap();
        assert_eq!(again.banks(), city.banks());
        for _ in 0..300 {
            city.step().unwrap();
            again.step().unwrap();
        }
        assert_eq!(saved(&again), saved(&city));
    }
}
