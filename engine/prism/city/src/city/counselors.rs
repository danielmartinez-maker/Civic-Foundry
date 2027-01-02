//! What counselors do in a city, and what they cost.

use super::City;
use super::features::InCity;
use crate::counselors::{COST_PER_HEAD, Counselors, help};
use crate::stress::Stress;

impl InCity for Counselors {
    fn read(&self, _: &City) {}
}

impl City {
    pub fn counselors(&self) -> &Counselors {
        &self.features.counselors
    }

    /// Has the city pay for counselors from now on, or no longer.
    pub(super) fn do_pay_counselors(&mut self, is_paid: bool) {
        self.features.counselors.pay(is_paid);
    }

    /// How well healthcare reaches a building, from 0 to 1.
    fn care_at(&self, cell: usize) -> f64 {
        let access = self.access.get(&cell);
        access.map_or(0.0, |it| it.healthcare.clamp(0.0, 1.0))
    }

    /// The share of what weighs on people in a building that counselors would take away.
    pub(super) fn counseling_at(&self, cell: usize) -> f64 {
        help(self.care_at(cell))
    }

    /// How many residents counselors reach, with the people and clinics of now.
    pub fn reached_by_counselors(&self) -> f64 {
        let people = self.households.people_by_cell().iter();
        people.fold(0.0, |sum, (&cell, people)| {
            sum + people * self.care_at(cell)
        })
    }

    /// What they cost in a month.
    pub fn counselors_cost(&self) -> f64 {
        self.reached_by_counselors() * COST_PER_HEAD
    }

    /// Who would be under stress now with counselors, or without.
    pub fn stress_if(&self, has_counselors: bool) -> Stress {
        let homes = self.stress_with(has_counselors, self.opening_hours);
        homes.values().fold(Stress::default(), |mut all, it| {
            all.include(it);
            all
        })
    }

    /// The end of a month.
    pub(super) fn charge_for_counselors(&mut self) {
        if self.features.counselors.is_paid() {
            self.features.counselors.owe(self.counselors_cost());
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

    fn town(ticks: u64) -> City {
        let mut city = City::living().ok().unwrap();
        pass(&mut city, ticks);
        city
    }

    #[test]
    fn counselors_take_stress_away_at_once() {
        let mut city = town(900);
        let before = city.stress().0;
        assert!(before.stressed_households > 1.0 && city.reached_by_counselors() > 10.0);
        assert_eq!(city.stress_if(false), before);
        let with = city.stress_if(true);
        assert!(with.stressed_households < before.stressed_households);
        assert_eq!(with.households, before.households);
        city.pay_counselors(true);
        assert_eq!(city.stress().0, with);
        city.pay_counselors(false);
        assert_eq!(city.stress().0, before);
    }

    #[test]
    fn nobody_is_helped_without_doctors() {
        let mut city = town(900);
        for access in city.access.values_mut() {
            access.healthcare = 0.0;
        }
        assert_eq!(city.stress_if(true), city.stress_if(false));
        assert_eq!(city.counselors_cost(), 0.0);
    }

    #[test]
    fn the_city_pays_them_each_month() {
        let mut city = town(1);
        while !(city.tick + 1).is_multiple_of(50) {
            pass(&mut city, 1);
        }
        city.pay_counselors(true);
        pass(&mut city, 1);
        let owed = city.counselors().owed();
        assert!(owed > 1.0);
        let (mut free, mut paid) = (City::load(&save(&city)).unwrap(), city);
        free.pass_month_of::<Counselors>();
        // The bill comes with the next settlement.
        pass(&mut free, 50);
        pass(&mut paid, 50);
        let costs = |city: &City| city.last_settlement().service_operating_cost;
        assert!((costs(&paid) - costs(&free) - owed).abs() < 0.01);
    }

    #[test]
    fn counseling_desk_uses_real_staff_and_bounded_household_capacity() {
        let mut city = town(900);
        let clinic_id = city
            .services
            .list()
            .iter()
            .find(|service| {
                matches!(
                    service.definition.kind,
                    crate::services::ServiceKind::Clinic | crate::services::ServiceKind::Hospital
                ) && service.upkeep.staff > 0
            })
            .expect("living city has staffed healthcare")
            .id
            .clone();
        let before = save(&city);
        assert!(
            city.set_counseling_desk(Some("service:9999999".to_owned()))
                .is_err()
        );
        assert_eq!(save(&city), before);
        city.set_counseling_desk(Some(clinic_id)).unwrap();
        let report = city.counseling_desk_report().expect("configured desk");
        assert!(report.capacity > 0);
        assert!(report.eligible > 0);
        assert_eq!(report.eligible, report.served + report.waiting);
        assert!(report.served <= report.capacity);
        assert_eq!(report.served, report.capacity.min(report.eligible));
        city.pay_counselors(true);
        assert!(
            city.stress_if(true).stressed_households <= city.stress_if(false).stressed_households
        );
        let mut loaded = City::load(&save(&city)).unwrap();
        assert_eq!(
            loaded.counseling_desk_report(),
            city.counseling_desk_report()
        );
        pass(&mut city, 50);
        pass(&mut loaded, 50);
        assert_eq!(save(&loaded), save(&city));
        city.set_counseling_desk(None).unwrap();
        assert!(city.counseling_desk_report().is_none());
    }

    fn save(city: &City) -> Vec<u8> {
        serde_json::to_vec(&city.saved()).unwrap()
    }

    #[test]
    fn a_loaded_city_goes_on_in_the_same_way() {
        let mut city = town(100);
        assert!(
            !String::from_utf8(save(&city))
                .unwrap()
                .contains("counselors")
        );
        city.pay_counselors(true);
        pass(&mut city, 120);
        let mut loaded = City::load(&save(&city)).unwrap();
        assert_eq!(loaded.counselors(), city.counselors());
        pass(&mut city, 200);
        pass(&mut loaded, 200);
        assert_eq!(save(&loaded), save(&city));
        let mut bad = serde_json::to_value(city.saved()).unwrap();
        bad["counselors"]["owed"] = serde_json::json!(-1);
        let refused = City::load(bad.to_string().as_bytes());
        assert_eq!(refused.err(), Some(CityError::Damaged("counselors")));
    }
}
