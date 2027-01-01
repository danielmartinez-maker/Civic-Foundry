//! A board that sets the prices of water and sewage in a city.

use super::City;
use crate::utilities::UtilityKind;
use crate::utility_board::{TooEarly, UtilityBoard, next_price};

impl City {
    pub fn utility_board(&self) -> UtilityBoard {
        self.utility_board
    }

    /// Lets a board set the prices of water and sewage from the next settlement on, or the
    /// mayor from now on.
    pub(super) fn do_use_utility_board(&mut self, is_wanted: bool) -> Result<(), TooEarly> {
        if is_wanted {
            self.utility_board.found(self.tick);
            // It covers the costs with prices alone.
            self.water_charges.end_base_fee();
            Ok(())
        } else {
            self.utility_board.dissolve(self.tick)
        }
    }

    /// What water plants cost in a month.
    pub fn water_cost(&self) -> f64 {
        let plants = self.utilities.of_kind(UtilityKind::Water).len();
        plants as f64 * UtilityKind::Water.operating_cost()
    }

    /// How people see the prices of water and sewage, from 1.
    pub(super) fn price_appeal(&self) -> f64 {
        let [water, sewage] = self.price_appeals();
        water * sewage
    }

    /// The same for each of them. The order in which these are multiplied with something
    /// else changes the last digits.
    pub(super) fn price_appeals(&self) -> [f64; 2] {
        let prices = [self.water_charges.appeal(), self.sewage_charges.appeal()];
        prices.map(|usual| self.utility_board.appeal(usual))
    }

    /// The board looks at the month that just ended. It asks as much for water as for
    /// sewage.
    pub(super) fn set_fair_prices(&mut self) {
        if !self.utility_board.is_there() {
            return;
        }
        let last = &self.conditions.settlement;
        let revenue = last.water_revenue + last.sewage_revenue;
        let price = f64::max(self.water_charges.price(), self.sewage_charges.price());
        let price = next_price(price, revenue, self.water_cost());
        // All prices of a board are allowed.
        let _ = self.water_charges.set_price(price);
        let _ = self.sewage_charges.set_price(price);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::utility_board::{LEAST_STAY, PRICES, PriceRefusal};

    fn pass(city: &mut City, ticks: u64) {
        for _ in 0..ticks {
            city.step().unwrap();
        }
    }

    fn save(city: &City) -> Vec<u8> {
        serde_json::to_vec(&city.saved()).unwrap()
    }

    #[test]
    fn a_board_sets_prices_until_the_mayor_takes_them_back() {
        let mut city = City::living().ok().unwrap();
        city.set_water_price(1.0).unwrap();
        let usual = city.price_appeal();
        city.use_utility_board(true).unwrap();
        assert!(usual < city.price_appeal() && city.price_appeal() < 1.0);
        assert_eq!(city.set_water_price(0.0), Err(PriceRefusal::Board));
        assert_eq!(city.set_sewage_price(0.0), Err(PriceRefusal::Board));
        let prices = |city: &City| [city.water_charges.price(), city.sewage_charges.price()];
        for _ in 0..8 {
            let before = prices(&city)[0];
            pass(&mut city, 50);
            let [water, sewage] = prices(&city);
            assert!(water == sewage && PRICES.contains(&water));
            assert!(water <= before + 0.25);
        }
        assert!(city.use_utility_board(false).is_err());
        city.tick += LEAST_STAY;
        assert_eq!(city.use_utility_board(false), Ok(()));
        assert_eq!(city.set_water_price(0.0), Ok(()));
        assert_eq!(city.set_water_price(9.0), Err(PriceRefusal::Price));
    }

    #[test]
    fn a_loaded_city_goes_on_in_the_same_way() {
        let mut city = City::living().ok().unwrap();
        let text = String::from_utf8(save(&city)).unwrap();
        assert!(!text.contains("\"utilityBoard\""));
        city.use_utility_board(true).unwrap();
        pass(&mut city, 130);
        let mut loaded = City::load(&save(&city)).unwrap();
        assert_eq!(loaded.utility_board(), city.utility_board());
        pass(&mut city, 200);
        pass(&mut loaded, 200);
        assert_eq!(save(&loaded), save(&city));
        let mut bad = serde_json::to_value(city.saved()).unwrap();
        bad["utilityBoard"] = (city.tick + 1).into();
        assert!(City::load(bad.to_string().as_bytes()).is_err());
    }
}
