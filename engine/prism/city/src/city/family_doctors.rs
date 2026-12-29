//! Family doctors in a city, and what they cost.

use super::City;
use crate::family_doctors::{FamilyDoctors, PRICE};

impl City {
    pub fn family_doctors(&self) -> &FamilyDoctors {
        &self.family_doctors
    }

    /// Pays for family doctors from now on, or no longer.
    pub(super) fn do_pay_family_doctors(&mut self, are_paid: bool) {
        self.family_doctors.pay(are_paid);
    }

    /// What it costs in a month if so many of the residents have a family doctor.
    pub fn family_doctors_cost(&self, share: f64) -> f64 {
        self.population() * share * PRICE
    }

    /// The end of a month. Returns what it cost.
    pub(super) fn settle_family_doctors(&mut self) -> f64 {
        self.family_doctors.pass_month();
        if self.family_doctors.are_paid() {
            self.family_doctors_cost(self.family_doctors.share())
        } else {
            0.0
        }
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
    fn fewer_patients_need_a_clinic_and_the_city_pays() {
        let mut city = City::living().ok().unwrap();
        pass(&mut city, 100);
        let before = city.future_patients();
        assert_eq!(city.settle_family_doctors(), 0.0);
        city.pay_family_doctors(true);
        assert_eq!(city.future_patients(), before);
        assert_eq!(city.settle_family_doctors(), city.family_doctors_cost(0.05));
        for _ in 0..40 {
            city.settle_family_doctors();
        }
        let after = city.future_patients();
        assert!(
            after < before * 2 / 3 && after > before / 2,
            "{after} {before}"
        );
        city.pay_family_doctors(false);
        assert_eq!(city.settle_family_doctors(), 0.0);
        assert!(city.future_patients() > after);
    }

    #[test]
    fn a_loaded_city_goes_on_in_the_same_way() {
        let mut city = City::living().ok().unwrap();
        let text = String::from_utf8(save(&city)).unwrap();
        assert!(!text.contains("\"familyDoctors\""));
        city.pay_family_doctors(true);
        pass(&mut city, 130);
        assert!(city.family_doctors().share() > 0.0);
        let mut loaded = City::load(&save(&city)).unwrap();
        assert_eq!(loaded.family_doctors(), city.family_doctors());
        pass(&mut city, 200);
        pass(&mut loaded, 200);
        assert_eq!(save(&loaded), save(&city));
        let mut bad = serde_json::to_value(city.saved()).unwrap();
        bad["familyDoctors"]["share"] = serde_json::json!(2);
        let refused = City::load(bad.to_string().as_bytes());
        assert_eq!(refused.err(), Some(CityError::FamilyDoctors));
    }
}
