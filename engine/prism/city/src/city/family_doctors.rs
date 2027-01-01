//! Family doctors, who treat many patients so that they do not need a clinic.
//!
//! This is the example of `docs/NEW_SYSTEMS.md`: all about a feature in one file.

use prism_domain::family_doctors::SavedFamilyDoctors;
use prism_world::js_math::clamp01;

use super::features::InCity;
use super::{City, CityError};
use crate::features::Feature;

/// What a resident with a family doctor costs the city in a month.
pub const PRICE: f64 = 1.8;
/// The share of the patients of a family doctor who do not need a clinic any more.
pub const TREATED: f64 = 0.4;
/// The share of residents who can find one.
const MOST: f64 = 0.9;
/// The share of residents who find one in a month.
const FOUND: f64 = 0.05;
/// The share who lose theirs in a month if the city no longer pays.
const LOST: f64 = 0.1;
/// Many small steps never add up exactly.
const CLOSE: f64 = 1e-9;
/// The share of remaining demand from covered residents that warrants a referral.
const REFERRED: f64 = 0.25;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FamilyDoctors {
    are_paid: bool,
    /// From 0 to `MOST`.
    share: f64,
    specialist_referrals: bool,
}

impl Feature for FamilyDoctors {
    type Saved = SavedFamilyDoctors;
    /// Residents.
    type Reads = f64;

    fn of_saved(saved: Self::Saved) -> Self {
        let SavedFamilyDoctors {
            are_paid,
            share,
            specialist_referrals,
        } = saved;
        Self {
            are_paid,
            share,
            specialist_referrals,
        }
    }

    fn to_saved(&self) -> Self::Saved {
        SavedFamilyDoctors {
            are_paid: self.are_paid,
            share: self.share,
            specialist_referrals: self.specialist_referrals,
        }
    }

    fn can_be(&self, _: u64) -> bool {
        (0.0..=MOST).contains(&self.share)
    }

    fn pass_month(&mut self, residents: f64) -> f64 {
        let change = if self.are_paid { FOUND } else { -LOST };
        let share = (self.share + change).clamp(0.0, MOST);
        self.share = if share > MOST - CLOSE {
            MOST
        } else if share < CLOSE {
            0.0
        } else {
            share
        };
        if self.are_paid {
            residents * self.share * PRICE
        } else {
            0.0
        }
    }
}

impl FamilyDoctors {
    pub fn are_paid(&self) -> bool {
        self.are_paid
    }

    pub fn specialist_referrals(&self) -> bool {
        self.specialist_referrals
    }

    /// The share of remaining walk-ins considered for referral. No extra patients.
    pub fn referral_fraction(&self) -> f64 {
        if self.specialist_referrals {
            let covered_demand_left = self.share * (1.0 - TREATED);
            REFERRED * covered_demand_left / self.left()
        } else {
            0.0
        }
    }

    /// The share of residents who have one.
    pub fn share(&self) -> f64 {
        self.share
    }

    /// The share of residents who have one after a long time, if the city pays.
    pub fn in_the_end() -> f64 {
        MOST
    }

    pub(crate) fn pay(&mut self, are_paid: bool) {
        self.are_paid = are_paid;
    }

    /// How many still go to a clinic, of all who would without family doctors.
    pub fn left(&self) -> f64 {
        left(self.share)
    }
}

/// How many still go to a clinic if so many residents have a family doctor.
pub fn left(share: f64) -> f64 {
    1.0 - TREATED * clamp01(share)
}

impl InCity for FamilyDoctors {
    const REFUSED: CityError = CityError::Damaged("family doctors");

    fn read(&self, city: &City) -> f64 {
        city.population()
    }
}

impl City {
    pub fn family_doctors(&self) -> &FamilyDoctors {
        &self.features.family_doctors
    }

    /// Pays for family doctors from now on, or no longer.
    pub(super) fn do_pay_family_doctors(&mut self, are_paid: bool) {
        self.features.family_doctors.pay(are_paid);
    }

    pub(super) fn do_choose_specialist_referrals(&mut self, offered: bool) {
        self.features.family_doctors.specialist_referrals = offered;
    }

    /// What it costs in a month if so many of the residents have a family doctor.
    pub fn family_doctors_cost(&self, share: f64) -> f64 {
        self.population() * share * PRICE
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::features::Refused;

    fn after(months: usize, mut it: FamilyDoctors) -> FamilyDoctors {
        for _ in 0..months {
            it.pass_month(100.0);
        }
        it
    }

    #[test]
    fn residents_find_one_and_lose_them_again() {
        assert_eq!(after(5, FamilyDoctors::default()), FamilyDoctors::default());
        let mut doctors = FamilyDoctors::default();
        doctors.pay(true);
        assert_eq!(doctors.left(), 1.0);
        let half = after(10, doctors);
        assert!((half.share() - 0.5).abs() < 1e-12);
        assert!((half.left() - 0.8).abs() < 1e-12);
        let mut all = after(50, doctors);
        assert_eq!(all.share(), MOST);
        all.specialist_referrals = true;
        assert!((all.referral_fraction() - 0.210_937_5).abs() < 1e-12);
        all.specialist_referrals = false;
        all.pay(false);
        assert!(after(3, all).share() > 0.5);
        assert_eq!(after(20, all), FamilyDoctors::default());
    }

    #[test]
    fn saves_only_have_what_can_be() {
        let load = |are_paid, share| {
            FamilyDoctors::load(
                Some(SavedFamilyDoctors {
                    are_paid,
                    share,
                    specialist_referrals: false,
                }),
                0,
            )
        };
        for share in [-0.1, 0.95, f64::NAN] {
            assert_eq!(load(true, share), Err(Refused));
        }
        assert_eq!(load(false, 0.0), Err(Refused));
        let doctors = load(false, 0.4).unwrap();
        assert_eq!(FamilyDoctors::load(doctors.saved(), 0), Ok(doctors));
        assert_eq!(FamilyDoctors::default().saved(), None);
    }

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
        assert_eq!(city.pass_month_of::<FamilyDoctors>(), 0.0);
        city.pay_family_doctors(true);
        assert_eq!(city.future_patients(), before);
        assert_eq!(
            city.pass_month_of::<FamilyDoctors>(),
            city.family_doctors_cost(0.05)
        );
        for _ in 0..40 {
            city.pass_month_of::<FamilyDoctors>();
        }
        let after = city.future_patients();
        assert!(
            after < before * 2 / 3 && after > before / 2,
            "{after} {before}"
        );
        city.pay_family_doctors(false);
        assert_eq!(city.pass_month_of::<FamilyDoctors>(), 0.0);
        assert!(city.future_patients() > after);
    }

    #[test]
    fn hlt01_referrals_save_and_replay_without_changing_primary_care_or_price() {
        let mut city = City::living().ok().unwrap();
        city.choose_specialist_referrals(true);
        assert_eq!(city.family_doctors().referral_fraction(), 0.0);
        let loaded = City::load(&save(&city)).unwrap();
        assert!(loaded.family_doctors().specialist_referrals());
        assert_eq!(save(&loaded), save(&city));
        city.pay_family_doctors(true);
        pass(&mut city, 130);
        let json = serde_json::to_value(city.saved()).unwrap();
        assert_eq!(json["familyDoctors"]["specialistReferrals"], true);
        let mut legacy = json.clone();
        legacy["familyDoctors"]
            .as_object_mut()
            .unwrap()
            .remove("specialistReferrals");
        let mut ordinary = City::load(legacy.to_string().as_bytes()).unwrap();
        assert!(!ordinary.family_doctors().specialist_referrals());
        assert_eq!(ordinary.family_doctors().referral_fraction(), 0.0);
        assert_eq!(ordinary.future_patients(), city.future_patients());
        assert_eq!(
            ordinary.pass_month_of::<FamilyDoctors>(),
            city.pass_month_of::<FamilyDoctors>()
        );
        assert!(city.family_doctors().referral_fraction() > 0.0);
        let mut loaded = City::load(&save(&city)).unwrap();
        pass(&mut city, 130);
        pass(&mut loaded, 130);
        assert_eq!(save(&loaded), save(&city));
        let mut malformed = json;
        malformed["familyDoctors"]["specialistReferrals"] = serde_json::json!("yes");
        assert!(City::load(malformed.to_string().as_bytes()).is_err());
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
        assert_eq!(refused.err(), Some(CityError::Damaged("family doctors")));
    }
}
