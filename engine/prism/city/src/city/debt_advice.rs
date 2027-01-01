//! Plans with which households pay back what they owe. The city adds to what they pay.

use prism_domain::debt_advice::SavedDebtAdvice;

use super::City;
use super::features::InCity;
use crate::features::Feature;

/// The most that the city adds for a household in a month, in cents.
pub const MOST: i64 = 6_000;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct DebtAdvice {
    is_offered: bool,
    /// What the treasury has not paid yet, in dollars.
    owed: f64,
}

impl Feature for DebtAdvice {
    type Saved = SavedDebtAdvice;
    type Reads = ();

    fn of_saved(saved: Self::Saved) -> Self {
        let SavedDebtAdvice { is_offered, owed } = saved;
        Self { is_offered, owed }
    }

    fn to_saved(&self) -> Self::Saved {
        SavedDebtAdvice {
            is_offered: self.is_offered,
            owed: self.owed,
        }
    }

    fn can_be(&self, _: u64) -> bool {
        self.owed >= 0.0 && self.owed.is_finite()
    }

    /// Also pays for what was added before the city stopped.
    fn pass_month(&mut self, (): ()) -> f64 {
        std::mem::take(&mut self.owed)
    }
}

impl DebtAdvice {
    pub fn is_offered(&self) -> bool {
        self.is_offered
    }

    /// The most that it adds for a household in a month, in cents.
    pub(super) fn most(&self) -> i64 {
        if self.is_offered { MOST } else { 0 }
    }

    pub(super) fn owe(&mut self, cents: i64) {
        self.owed += cents as f64 / 100.0;
    }
}

impl InCity for DebtAdvice {
    fn read(&self, _: &City) {}
}

impl City {
    pub fn debt_advice(&self) -> &DebtAdvice {
        &self.features.debt_advice
    }

    pub(super) fn do_offer_debt_advice(&mut self, is_offered: bool) {
        self.features.debt_advice.is_offered = is_offered;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::city::CityError;

    fn save(city: &City) -> Vec<u8> {
        serde_json::to_vec(&city.saved()).unwrap()
    }

    /// A city where everyone owes this much, in cents.
    fn indebted(debt: i64) -> City {
        let city = City::living().ok().unwrap();
        let mut saved = serde_json::to_value(city.saved()).unwrap();
        let all = &mut saved["residents"]["households"];
        assert!(!all.as_array().unwrap().is_empty());
        for it in all.as_array_mut().unwrap() {
            it["savings"] = 0.into();
            it["debt"] = debt.into();
        }
        saved["residents"].as_object_mut().unwrap().remove("books");
        City::load(saved.to_string().as_bytes()).unwrap()
    }

    #[test]
    fn households_owe_less_by_what_the_city_adds() {
        let mut usual = indebted(200_000);
        let mut city = usual.clone();
        city.offer_debt_advice(true);
        let next = city.tick + 50;
        for city in [&mut usual, &mut city] {
            city.settle_households(next);
        }
        let added = city.households().books().month.debt_help;
        assert!(added > 0);
        assert_eq!(usual.households().books().month.debt_help, 0);
        let owed = |city: &City| city.households().money_and_debts().1;
        assert_eq!(owed(&usual) - owed(&city), added);
        assert_eq!(city.households().books().sum(), 0);
        let households = city.households().at_home().count() as i64;
        assert!(added <= households * MOST);
        let bill = city.features.debt_advice.pass_month(());
        assert!((bill - added as f64 / 100.0).abs() < 1e-9);
        assert_eq!(city.features.debt_advice.pass_month(()), 0.0);
    }

    #[test]
    fn those_without_debts_get_nothing() {
        let mut city = indebted(0);
        city.offer_debt_advice(true);
        city.settle_households(city.tick + 50);
        assert_eq!(city.households().books().month.debt_help, 0);
    }

    #[test]
    fn a_loaded_city_goes_on_in_the_same_way() {
        let mut city = indebted(200_000);
        let text = String::from_utf8(save(&city)).unwrap();
        assert!(!text.contains("\"debtAdvice\"") && !text.contains("\"debtHelp\""));
        city.offer_debt_advice(true);
        for _ in 0..130 {
            city.step().unwrap();
        }
        let mut loaded = City::load(&save(&city)).unwrap();
        for city in [&mut city, &mut loaded] {
            for _ in 0..200 {
                city.step().unwrap();
            }
        }
        assert_eq!(save(&loaded), save(&city));
        let mut bad = serde_json::to_value(city.saved()).unwrap();
        bad["debtAdvice"] = serde_json::json!({ "isOffered": true, "owed": -1 });
        let refused = City::load(bad.to_string().as_bytes());
        assert_eq!(refused.err(), Some(CityError::Damaged("debt_advice")));
    }
}
