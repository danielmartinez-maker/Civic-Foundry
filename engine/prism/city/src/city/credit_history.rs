//! What lenders remember of the city.

use super::City;
use crate::bonds;
use crate::credit_history::CreditHistory;

impl City {
    pub fn credit_history(&self) -> &CreditHistory {
        &self.credit_history
    }

    /// The most that lenders let the city owe for bonds now. Pensions that no money is there
    /// for take room away.
    pub fn debt_limit(&self) -> f64 {
        self.debt_limit_with(self.debt_rule().part())
    }

    /// The same if the city let itself owe this part of it.
    pub(super) fn debt_limit_with(&self, part: f64) -> f64 {
        let limit = bonds::limit(&self.conditions.settlement) * self.credit_history.limit();
        f64::max(0.0, limit * part - self.pensions.as_debt())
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

    #[test]
    fn a_city_that_pays_its_bills_borrows_for_less() {
        let mut city = City::living().ok().unwrap();
        pass(&mut city, 1_000);
        assert!(city.credit_history().paid_months() >= 20);
        let known = city.bond_offer(10_000.0, 24).unwrap().rate;
        let mut limit = city.debt_limit();
        city.credit_history = CreditHistory::default();
        let unknown = city.bond_offer(10_000.0, 24).unwrap().rate;
        assert!(known < unknown);
        assert!(limit > city.debt_limit());
        limit = city.debt_limit();
        city.credit_history.ruin();
        assert!(city.bond_offer(10_000.0, 24).unwrap().rate > unknown);
        assert!(limit > city.debt_limit());
    }

    #[test]
    fn a_loaded_city_goes_on_in_the_same_way() {
        let mut city = City::living().ok().unwrap();
        pass(&mut city, 130);
        let mut loaded = City::load(&save(&city)).unwrap();
        assert_eq!(loaded.credit_history(), city.credit_history());
        pass(&mut city, 200);
        pass(&mut loaded, 200);
        assert_eq!(save(&loaded), save(&city));
        let mut bad = serde_json::to_value(city.saved()).unwrap();
        bad["creditHistory"]["trust"] = serde_json::json!(2);
        let refused = City::load(bad.to_string().as_bytes());
        assert_eq!(refused.err(), Some(CityError::Damaged("credit history")));
    }
}
