//! A tax that households pay for their cars. Some give theirs up.

use prism_domain::car_tax::{CarRate, SavedCarTax};

use super::City;
use super::features::InCity;
use crate::features::Feature;
use crate::homes::{BANDS, Band};
use crate::travel::demand::{CarShares, car_shares};

/// The reason for payments.
pub const CAR_TAX: &str = "Car tax";

/// What a car costs in a month, in dollars.
pub const fn price(rate: CarRate) -> f64 {
    match rate {
        CarRate::None => 0.0,
        CarRate::Low => 10.0,
        CarRate::High => 25.0,
    }
}

/// The share of their cars that people of a band give up for each dollar.
const fn given_up(band: Band) -> f64 {
    match band {
        Band::Lower => 0.008,
        Band::Middle => 0.004,
        Band::Upper => 0.002,
    }
}

/// The share of cars that each band keeps at a rate.
pub(crate) fn kept(rate: CarRate) -> [f64; 3] {
    BANDS.map(|band| 1.0 - given_up(band) * price(rate))
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CarTax {
    rate: CarRate,
    /// What households paid and the treasury has not got yet, in dollars.
    collected: f64,
}

impl Feature for CarTax {
    type Saved = SavedCarTax;
    type Reads = ();

    fn of_saved(saved: Self::Saved) -> Self {
        let SavedCarTax { rate, collected } = saved;
        Self { rate, collected }
    }

    fn to_saved(&self) -> Self::Saved {
        SavedCarTax {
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

impl CarTax {
    pub fn rate(&self) -> CarRate {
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

impl InCity for CarTax {
    fn read(&self, _: &City) {}
}

impl City {
    pub fn car_tax(&self) -> &CarTax {
        &self.features.car_tax
    }

    pub(super) fn do_tax_cars(&mut self, rate: CarRate) {
        self.features.car_tax.rate = rate;
    }

    /// The share of households with a car now.
    pub(super) fn car_shares(&self) -> CarShares {
        car_shares(kept(self.car_tax().rate()))
    }

    /// How many cars people who live here would have at a rate.
    pub fn cars_at(&self, rate: CarRate) -> f64 {
        let shares = car_shares(kept(rate));
        let households = self.households.at_home();
        households.fold(0.0, |sum, (home, it)| {
            sum + shares[home.band as usize][it.kind as usize]
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::city::CityError;
    use crate::household_books::Party;

    fn pass(city: &mut City, ticks: u64) {
        for _ in 0..ticks {
            city.step().unwrap();
        }
    }

    fn save(city: &City) -> Vec<u8> {
        serde_json::to_vec(&city.saved()).unwrap()
    }

    #[test]
    fn people_with_low_incomes_give_up_more_cars() {
        assert_eq!(kept(CarRate::None), [1.0; 3]);
        let [lower, middle, upper] = kept(CarRate::High);
        assert!(lower < middle && middle < upper && upper < 1.0);
        let city = City::living().ok().unwrap();
        let cars = [CarRate::None, CarRate::Low, CarRate::High].map(|it| city.cars_at(it));
        assert!(cars[0] > cars[1] && cars[1] > cars[2] && cars[2] > 0.0);
        assert!(cars[0] <= city.households.at_home().count() as f64);
    }

    /// The treasury gets each cent that households pay.
    #[test]
    fn what_households_pay_is_what_the_city_gets() {
        let mut city = City::living().ok().unwrap();
        city.tax_cars(CarRate::High);
        let mut seen = 0;
        for _ in 0..8 {
            pass(&mut city, 50);
            let paid = city.households().books().month.car_tax as f64 / 100.0;
            let waiting = city.car_tax().collected;
            let got = city.last_settlement().car_tax_revenue;
            assert!((paid - waiting).abs() < 1e-9 || (paid - got).abs() < 1e-9);
            seen += u32::from(got > 0.0);
            let books = city.households().books();
            assert_eq!(books.sum(), 0);
            assert_eq!(books.balance(Party::Households), city.households().wealth());
        }
        assert!(seen > 5, "{seen}");
    }

    #[test]
    fn a_loaded_city_goes_on_in_the_same_way() {
        let mut city = City::living().ok().unwrap();
        let text = String::from_utf8(save(&city)).unwrap();
        assert!(!text.contains("carTax"));
        city.tax_cars(CarRate::Low);
        pass(&mut city, 130);
        let mut loaded = City::load(&save(&city)).unwrap();
        pass(&mut city, 200);
        pass(&mut loaded, 200);
        assert_eq!(save(&loaded), save(&city));
        let mut bad = serde_json::to_value(city.saved()).unwrap();
        bad["carTax"]["collected"] = serde_json::json!(-1);
        let refused = City::load(bad.to_string().as_bytes());
        assert_eq!(refused.err(), Some(CityError::Damaged("car_tax")));
    }
}
