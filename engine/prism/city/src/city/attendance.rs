//! Who goes to school, and what the city does for that.

use std::collections::BTreeMap;

use prism_domain::flu::Distance;

use super::City;
use crate::attendance::{Absence, Attendance, BUSES_COST, Home, MEALS_COST};
use crate::stress::Stress;

impl City {
    pub fn school_attendance(&self) -> &Attendance {
        &self.school_attendance
    }

    /// How many pupils of the whole city stay at home on a usual day of now.
    pub fn absence(&self) -> Absence {
        self.school_attendance
            .report(&self.homes_of_pupils(&self.stress().1))
    }

    /// The same for each building with pupils.
    pub fn absence_at_home(&self) -> BTreeMap<usize, Absence> {
        let homes = self.homes_of_pupils(&self.stress().1).into_iter();
        homes
            .map(|home| (home.cell, self.school_attendance.report([&home])))
            .collect()
    }

    /// Has the city pay for meals at schools from now on, or no longer.
    pub(super) fn do_offer_meals(&mut self, offered: bool) {
        self.school_attendance.offer_meals(offered);
    }

    /// What meals cost in a month with the pupils of now.
    pub fn meals_cost(&self) -> f64 {
        self.schooling().enrolled * MEALS_COST
    }

    /// Runs school buses from now on, or no longer. Pupils get to school faster from the
    /// next round of the services on.
    pub(super) fn do_run_school_buses(&mut self, has_buses: bool) {
        self.school_attendance.run_buses(has_buses);
    }

    /// What buses cost in a month with the pupils of now.
    pub fn school_buses_cost(&self) -> f64 {
        self.schooling().enrolled * BUSES_COST
    }

    /// Fund catch-up lessons for pupils with seats from the next school round.
    pub(super) fn do_offer_catch_up(&mut self, offered: bool) {
        self.school_attendance.offer_catch_up(offered);
    }

    pub(super) fn do_offer_school_preparation(&mut self, offered: bool) {
        self.school_attendance.offer_preparation(offered);
    }

    /// The end of a month.
    pub(super) fn follow_attendance(&mut self, stress: &BTreeMap<usize, Stress>) {
        let homes = self.homes_of_pupils(stress);
        let is_closed = self.closed_by_flu() != Distance::None;
        self.school_attendance
            .advance(&homes, self.schooling.enrolled, is_closed);
    }

    /// In the order of their cells.
    fn homes_of_pupils(&self, stress: &BTreeMap<usize, Stress>) -> Vec<Home> {
        let pupils = self.households.pupils();
        if pupils.is_empty() {
            return Vec::new();
        }
        let poverty = self.wealth().by_building;
        let homes = pupils.iter().map(|(&cell, &pupils)| Home {
            cell,
            pupils,
            poor: poverty.get(&cell).map_or(0.0, |it| it.share()),
            stressed: stress.get(&cell).map_or(0.0, |it| {
                if it.people > 0.0 {
                    it.stressed_people / it.people
                } else {
                    0.0
                }
            }),
            sick: self.flu.at(cell).sick,
        });
        homes.collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::city::CityError;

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
    fn all_pupils_are_counted_and_some_stay_at_home() {
        let city = town(600);
        let all = city.absence();
        let pupils = city.households().pupils();
        let count = pupils.values().fold(0.0, |sum, it| sum + it);
        assert!((all.pupils - count).abs() < 1e-9);
        assert!(all.present() > 0.6 && all.present() < 0.97);
        let homes = city.absence_at_home();
        let away = homes.values().fold(0.0, |sum, it| sum + it.away());
        assert!((away - all.away()).abs() < 1e-9);
    }

    #[test]
    fn who_misses_school_does_not_finish_it() {
        let mut city = town(600);
        let present = city.school_attendance().present();
        assert!(present < 1.0);
        assert!((city.graduates() - city.schooling().quality * present).abs() < 1e-12);
        let without = city.absence();
        city.offer_meals(true);
        let with = city.absence();
        assert!(with.present() > without.present());
        assert!(city.meals_cost() > 0.0);
        city.follow_attendance(&city.stress().1);
        assert_eq!(city.school_attendance().owed(), city.meals_cost());
        assert_eq!(city.school_attendance().present(), with.present());
    }

    #[test]
    fn buses_shorten_the_way_to_school() {
        let mut city = town(600);
        let mut other = city.clone();
        city.run_school_buses(true);
        pass(&mut city, 10);
        pass(&mut other, 10);
        let [with, without] = [&city, &other].map(|it| *it.schooling());
        assert!(without.average_ticks > 0.0);
        assert!(with.average_ticks < without.average_ticks * 0.6);
        assert!(with.quality > without.quality);
        let schools = |city: &City| {
            let quality = city.quality.values();
            quality.fold(0.0, |sum, it| sum + it.education_access)
        };
        assert!(schools(&city) > schools(&other));
        let owed = city.school_attendance().owed();
        city.follow_attendance(&city.stress().1);
        let more = city.school_attendance().owed() - owed;
        assert!((more - city.school_buses_cost()).abs() < 1e-9 && more > 0.0);
    }

    #[test]
    fn catch_up_changes_graduation_not_attendance_and_survives_reload() {
        let mut city = town(100);
        let mut control = city.clone();
        city.offer_catch_up(true);
        // Editing the switch cannot award learning or debit the city.
        assert_eq!(city.graduates(), control.graduates());
        let stress = city.stress().1;
        city.follow_attendance(&stress);
        control.follow_attendance(&stress);
        assert_eq!(
            city.school_attendance().present(),
            control.school_attendance().present()
        );
        assert!(city.graduates() > control.graduates());
        assert!(city.school_attendance().owed() > control.school_attendance().owed());
        let learned = city.graduates();
        city.offer_catch_up(false);
        assert_eq!(city.graduates(), learned);
        let bytes = serde_json::to_vec(&city.saved()).unwrap();
        let mut restored = City::load(&bytes).ok().unwrap();
        assert_eq!(restored.graduates(), learned);
        pass(&mut city, 51);
        pass(&mut restored, 51);
        assert_eq!(
            serde_json::to_vec(&city.saved()).unwrap(),
            serde_json::to_vec(&restored.saved()).unwrap()
        );
        assert_eq!(city.school_attendance().recovered(), 0.0);
        let mut invalid = serde_json::from_slice::<serde_json::Value>(&bytes).unwrap();
        invalid["attendance"]["recovered"] = 0.26.into();
        assert_eq!(
            City::load(&serde_json::to_vec(&invalid).unwrap()).err(),
            Some(CityError::Damaged("attendance"))
        );
    }

    #[test]
    fn a_loaded_city_has_the_same_pupils() {
        let empty = City::starter().ok().unwrap();
        assert!(empty.saved().city.attendance.is_none());
        let mut city = town(20);
        city.offer_meals(true);
        city.run_school_buses(true);
        pass(&mut city, 120);
        let save = serde_json::to_value(city.saved()).unwrap();
        assert_eq!(save["attendance"]["meals"], true);
        assert_eq!(save["attendance"]["buses"], true);
        let load = |save: &serde_json::Value| City::load(save.to_string().as_bytes());
        let mut loaded = load(&save).ok().unwrap();
        pass(&mut city, 120);
        pass(&mut loaded, 120);
        let [here, there] = [&city, &loaded].map(|it| serde_json::to_string(&it.saved()).unwrap());
        assert!(here == there);
        for (name, value) in [("present", 1.5), ("present", -0.5), ("owed", -1.0)] {
            let mut save = save.clone();
            save["attendance"][name] = value.into();
            assert_eq!(
                load(&save).err(),
                Some(CityError::Damaged("attendance")),
                "{name}"
            );
        }
    }
}
