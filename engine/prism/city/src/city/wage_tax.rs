//! A tax that people who work here pay on their wages. Fewer move to a city that has one.

use prism_domain::wage_tax::{SavedWageTax, WageRate};

use super::City;
use super::features::InCity;
use crate::features::Feature;

/// The reason for payments.
pub const WAGE_TAX: &str = "Wage tax";
/// How many fewer people move in for each part of their wages that the city takes.
const PUT_OFF: f64 = 5.0;

/// The share of wages that the city takes.
pub const fn share(rate: WageRate) -> f64 {
    match rate {
        WageRate::None => 0.0,
        WageRate::Low => 0.01,
        WageRate::High => 0.03,
    }
}

/// The share of newcomers who come all the same.
pub const fn still_come(rate: WageRate) -> f64 {
    1.0 - PUT_OFF * share(rate)
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct WageTax {
    rate: WageRate,
    /// What households paid and the treasury has not got yet, in dollars.
    collected: f64,
}

impl Feature for WageTax {
    type Saved = SavedWageTax;
    type Reads = ();

    fn of_saved(saved: Self::Saved) -> Self {
        let SavedWageTax { rate, collected } = saved;
        Self { rate, collected }
    }

    fn to_saved(&self) -> Self::Saved {
        SavedWageTax {
            rate: self.rate,
            collected: self.collected,
        }
    }

    fn can_be(&self, _: u64) -> bool {
        self.collected >= 0.0 && self.collected.is_finite()
    }

    fn pass_month(&mut self, (): ()) -> f64 {
        0.0
    }
}

impl WageTax {
    pub fn rate(&self) -> WageRate {
        self.rate
    }

    pub(super) fn collect(&mut self, cents: i64) {
        self.collected += cents as f64 / 100.0;
    }

    /// Hands over what came in.
    pub(super) fn settle(&mut self) -> f64 {
        std::mem::take(&mut self.collected)
    }
}

impl InCity for WageTax {
    fn read(&self, _: &City) {}
}

impl City {
    pub fn wage_tax(&self) -> &WageTax {
        &self.features.wage_tax
    }

    pub(super) fn do_tax_wages(&mut self, rate: WageRate) {
        self.features.wage_tax.rate = rate;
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

    /// A city whose people have been paid for some months.
    fn town() -> City {
        let mut city = City::living().ok().unwrap();
        pass(&mut city, 200);
        city
    }

    #[test]
    fn workers_pay_a_part_of_their_wages_and_the_city_gets_it() {
        let mut free = town();
        let mut city = free.clone();
        city.tax_wages(WageRate::High);
        for city in [&mut free, &mut city] {
            city.settle_households(city.tick);
        }
        let (usual, month) = (
            free.households().books().month,
            city.households().books().month,
        );
        assert_eq!(usual.wage_tax, 0);
        assert_eq!(month.wages, usual.wages);
        let exact = month.wages as f64 * share(WageRate::High);
        let households = city.households().at_home().count() as f64;
        assert!(
            (month.wage_tax as f64 - exact).abs() <= households,
            "{exact}"
        );
        assert!(month.wage_tax > 0);
        assert_eq!(city.households().books().sum(), 0);
        let (poorer, richer) = (city.households().wealth(), free.households().wealth());
        assert_eq!(richer - poorer, month.wage_tax);
        let collected = city.features.wage_tax.settle();
        assert!((collected - month.wage_tax as f64 / 100.0).abs() < 1e-9);
    }

    #[test]
    fn the_budget_has_a_line_for_it() {
        let mut city = town();
        city.tax_wages(WageRate::Low);
        pass(&mut city, 100);
        assert!(city.last_settlement().wage_tax_revenue > 0.0);
        let mut postings = city.treasury.postings().iter();
        assert!(postings.any(|it| it.reason == WAGE_TAX));
    }

    #[test]
    fn fewer_people_move_in() {
        assert_eq!(still_come(WageRate::None), 1.0);
        let mut city = town();
        assert_eq!(city.more_newcomers(), 0.0);
        let usual = city.coming_people(0.9, 10_000.0);
        city.tax_wages(WageRate::High);
        assert!((city.more_newcomers() + 0.15).abs() < 1e-12);
        assert!(city.coming_people(0.9, 10_000.0) < usual);
    }

    #[test]
    fn a_loaded_city_goes_on_in_the_same_way() {
        let mut city = City::living().ok().unwrap();
        let text = String::from_utf8(save(&city)).unwrap();
        assert!(!text.contains("\"wageTax"));
        city.tax_wages(WageRate::High);
        pass(&mut city, 130);
        let mut loaded = City::load(&save(&city)).unwrap();
        pass(&mut city, 200);
        pass(&mut loaded, 200);
        assert_eq!(save(&loaded), save(&city));
        let mut bad = serde_json::to_value(city.saved()).unwrap();
        bad["wageTax"] = serde_json::json!({ "rate": "high", "collected": -1 });
        let refused = City::load(bad.to_string().as_bytes());
        assert_eq!(refused.err(), Some(CityError::Damaged("wage_tax")));
    }
}
