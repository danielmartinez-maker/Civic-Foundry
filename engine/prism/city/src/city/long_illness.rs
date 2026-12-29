//! Illnesses that stay among those who live in a city.

use std::collections::BTreeMap;

use super::City;
use crate::households::members;
use crate::long_illness::{Home, LongIllness, MEDICINES_PRICE, Patients};
use crate::stress::Stress;

impl City {
    pub fn long_illness(&self) -> &LongIllness {
        &self.long_illness
    }

    /// How many are ill in the whole city.
    pub fn patients(&self) -> Patients {
        self.long_illness.report(&self.homes_of_patients())
    }

    /// The same for each building.
    pub fn patients_at_home(&self) -> BTreeMap<usize, Patients> {
        let homes = self.homes_of_patients().into_iter();
        homes
            .map(|home| (home.cell, self.long_illness.report([&home])))
            .collect()
    }

    /// Has the city pay for check-ups from now on, or no longer.
    pub(super) fn do_offer_checkups(&mut self, offered: bool) {
        self.long_illness.offer_checkups(offered);
    }

    /// What check-ups cost in a month, with the people and clinics of now.
    pub fn checkups_cost(&self) -> f64 {
        let homes = self.homes_of_patients();
        homes.iter().fold(0.0, |sum, it| sum + it.checkups_cost())
    }

    /// Has the city pay for medicines of the ill from now on, or no longer.
    pub(super) fn do_pay_medicines(&mut self, are_paid: bool) {
        self.long_illness.pay_medicines(are_paid);
    }

    /// What medicines cost in a month, with the ill of now.
    pub fn medicines_cost(&self) -> f64 {
        self.patients().ill * MEDICINES_PRICE
    }

    /// How the ill do with or without free medicines, and how many more patients they are.
    pub fn patients_with(&self, has_medicines: bool) -> (Patients, f64) {
        let mut illness = self.long_illness.clone();
        illness.pay_medicines(has_medicines);
        let all = illness.report(&self.homes_of_patients());
        let more = all.ill * illness.more_visits();
        (all, more)
    }

    /// The end of a month.
    pub(super) fn follow_illness(&mut self, stress: &BTreeMap<usize, Stress>) {
        let homes = self.homes_with(stress);
        self.long_illness.advance(&homes);
    }

    /// How many patients the ill are on top of what others need.
    pub(super) fn extra_patients(&self, stress: &BTreeMap<usize, Stress>) -> f64 {
        let ill = self.long_illness.report(&self.homes_with(stress)).ill;
        ill * self.long_illness.more_visits()
    }

    /// In the order of their cells.
    fn homes_of_patients(&self) -> Vec<Home> {
        self.homes_with(&self.stress().1)
    }

    /// The same if people in each building are under that much stress.
    fn homes_with(&self, stress: &BTreeMap<usize, Stress>) -> Vec<Home> {
        let mut homes: BTreeMap<usize, Home> = BTreeMap::new();
        for (home, kind, households) in self.households.groups() {
            let (cell, who) = (home.address.cell, members(kind));
            let home = homes.entry(cell).or_default();
            home.cell = cell;
            home.people += households * who.count();
            home.workers += households * (who.youths + who.adults);
            home.seniors += households * who.seniors;
        }
        let (air, parks) = (self.air(), self.park_access());
        let homes = homes.into_values().filter(|it| it.people > 0.0);
        let homes = homes.map(|home| Home {
            bad_air: air.harm(home.cell),
            stress: stress.get(&home.cell).map_or(0.0, |it| {
                if it.people > 0.0 {
                    it.stressed_people / it.people
                } else {
                    0.0
                }
            }),
            parks: parks.worth_at(self.streets(), home.cell),
            care: self.access.get(&home.cell).map_or(0.0, |it| it.healthcare),
            ..home
        });
        homes.collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::city::CityError;
    use crate::long_illness::MORE_VISITS;
    use crate::long_illness::USUAL;

    fn town(ticks: u64) -> City {
        let mut city = City::living().ok().unwrap();
        pass(&mut city, ticks);
        city
    }

    fn pass(city: &mut City, ticks: u64) {
        for _ in 0..ticks {
            city.step().unwrap();
        }
    }

    #[test]
    fn everyone_with_a_home_is_counted() {
        let city = town(300);
        let all = city.patients();
        let housed = city.stress().0.people;
        assert!((all.people - housed).abs() < 1e-6);
        assert!(all.share() > USUAL / 2.0 && all.share() < 0.3);
        assert!(all.controlled > 0.0 && all.controlled < all.ill);
        let homes = city.patients_at_home();
        let ill = homes.values().fold(0.0, |sum, it| sum + it.ill);
        assert!((ill - all.ill).abs() < 1e-9);
    }

    #[test]
    fn the_ill_work_less_and_see_doctors_more_often() {
        let city = town(300);
        let lost = city.long_illness().lost_work();
        assert!(lost > 0.0 && lost < 0.1, "{lost}");
        assert!(city.attendance() <= 1.0 - lost);
        let stressed = city.stress().0.stressed_people * crate::stress::MORE_PATIENTS;
        let expected = city.population() + stressed + city.patients().ill * MORE_VISITS;
        assert_eq!(city.future_patients(), expected as u64);
    }

    #[test]
    fn the_city_pays_for_checkups_and_fewer_are_ill() {
        let mut city = town(300);
        let mut checked = city.clone();
        checked.offer_checkups(true);
        let cost = checked.checkups_cost();
        assert!(cost > 10.0 && cost < 200.0, "{cost}");
        pass(&mut city, 1_200);
        pass(&mut checked, 1_200);
        let (without, with) = (city.patients(), checked.patients());
        assert!(with.share() < without.share());
        assert!(with.controlled / with.ill > without.controlled / without.ill);
        assert!(checked.long_illness().lost_work() < city.long_illness().lost_work());
    }

    #[test]
    fn a_loaded_city_has_the_same_patients() {
        let mut city = town(20);
        city.offer_checkups(true);
        pass(&mut city, 120);
        let save = serde_json::to_value(city.saved()).unwrap();
        assert_eq!(save["longIllness"]["checkups"], true);
        let load = |save: &serde_json::Value| City::load(save.to_string().as_bytes());
        let mut loaded = load(&save).ok().unwrap();
        pass(&mut city, 120);
        pass(&mut loaded, 120);
        let [here, there] = [&city, &loaded].map(|it| serde_json::to_string(&it.saved()).unwrap());
        assert!(here == there);

        let refused = |change: &dyn Fn(&mut serde_json::Value)| {
            let mut save = save.clone();
            change(&mut save["longIllness"]);
            load(&save).err()
        };
        let wrong = Some(CityError::LongIllness);
        assert_eq!(refused(&|it| it["owed"] = (-1.0).into()), wrong);
        assert_eq!(refused(&|it| it["lostWork"] = 1.5.into()), wrong);
        assert_eq!(refused(&|it| it["buildings"][0]["ill"] = 2.0.into()), wrong);
        assert_eq!(
            refused(&|it| it["buildings"][0]["x"] = (-3.0).into()),
            wrong
        );
        let twice = |it: &mut serde_json::Value| {
            let first = it["buildings"][0].clone();
            it["buildings"].as_array_mut().unwrap().push(first);
        };
        assert_eq!(refused(&twice), wrong);
    }

    #[test]
    fn free_medicines_leave_clinics_more_room_and_are_saved() {
        let mut city = City::living().ok().unwrap();
        for _ in 0..150 {
            city.step().unwrap();
        }
        let text = |city: &City| serde_json::to_string(&city.saved()).unwrap();
        assert!(!text(&city).contains("\"medicines\""));
        let ((before, visits), (after, fewer)) =
            (city.patients_with(false), city.patients_with(true));
        assert_eq!(visits, city.extra_patients(&city.stress().1));
        assert!(after.controlled > before.controlled && after.ill == before.ill);
        city.pay_medicines(true);
        assert_eq!(city.extra_patients(&city.stress().1), fewer);
        assert!(fewer < visits && city.medicines_cost() > 0.0);
        let mut loaded = City::load(text(&city).as_bytes()).ok().unwrap();
        assert!(loaded.long_illness().has_medicines());
        for city in [&mut city, &mut loaded] {
            for _ in 0..130 {
                city.step().unwrap();
            }
        }
        assert_eq!(text(&loaded), text(&city));
    }
}
