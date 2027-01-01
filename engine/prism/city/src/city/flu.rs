//! Flu among those who live in a city.

use prism_domain::flu::Distance;

use super::City;
use crate::flu::{self, Flu, FluReport, Household, PARKS_LEFT, SOLD_TO_FEWER};

impl City {
    pub fn flu(&self) -> &Flu {
        &self.flu
    }

    pub fn flu_report(&self) -> FluReport {
        self.flu.report(&self.flu_homes())
    }

    /// When the flu comes that people know of.
    pub fn coming_flu(&self) -> Option<u64> {
        flu::coming(self.fate(), self.tick, self.flu.notice())
    }

    /// Has clinics and hospitals vaccinate people each autumn and winter from now on.
    pub(super) fn do_offer_vaccinations(&mut self, offered: bool) {
        self.flu.set_vaccinating(offered);
    }

    /// Pays a laboratory that looks for the flu in sewage and clinics, or stops that.
    pub(super) fn do_run_laboratory(&mut self, runs: bool) {
        self.flu.run_laboratory(runs);
    }

    /// Agrees with the other cities of the region to warn each other, or ends that.
    pub(super) fn do_warn_each_other(&mut self, is_agreed: bool) {
        self.flu.agree(is_agreed);
    }

    /// Closes schools, or also a part of the workplaces, whenever many are ill.
    pub(super) fn do_keep_distance(&mut self, distance: Distance) {
        self.flu.keep_distance(distance);
    }

    /// Lets few people into shops and closes playgrounds whenever many are ill.
    pub(super) fn do_limit_guests(&mut self, limited: bool) {
        self.flu.limit_guests(limited);
    }

    /// Whether shops and parks may have few guests now because of the flu.
    pub fn has_few_guests(&self) -> bool {
        self.flu.allows_fewer_guests()
            && self.flu.is_there()
            && self.flu.limits_guests(&self.flu_report())
    }

    /// The share of what people want to buy that shops can sell to them.
    pub(super) fn sold_during_flu(&self) -> f64 {
        if self.has_few_guests() {
            SOLD_TO_FEWER
        } else {
            1.0
        }
    }

    /// What is left of the worth of parks.
    pub(super) fn parks_during_flu(&self) -> f64 {
        if self.has_few_guests() {
            PARKS_LEFT
        } else {
            1.0
        }
    }

    /// What is closed now because of the flu.
    pub fn closed_by_flu(&self) -> Distance {
        if self.flu.is_there() {
            self.flu.closed(&self.flu_report())
        } else {
            Distance::None
        }
    }

    /// The share of the work that is not done because of what is closed.
    pub fn work_lost_by_distance(&self) -> f64 {
        if self.flu.is_there() {
            self.flu.lost_work(&self.flu_report())
        } else {
            0.0
        }
    }

    /// The share of workers who are not ill, and not at home to stop the flu.
    pub fn attendance(&self) -> f64 {
        let flu = if self.flu.is_there() {
            let report = self.flu_report();
            let away = self.flu.lost_work(&report);
            report.sick_workers + (1.0 - report.sick_workers) * away
        } else {
            0.0
        };
        (1.0 - flu) * (1.0 - self.long_illness.lost_work())
    }

    pub(super) fn spread_flu(&mut self, tick: u64) {
        let homes = if self.flu.asks_about_homes(self.fate(), tick) {
            self.flu_homes()
        } else {
            Vec::new()
        };
        let fate = self.fate();
        self.flu.advance(fate, tick, &homes);
    }

    /// In the order of their cells.
    fn flu_homes(&self) -> Vec<Household> {
        let mut homes = vec![Household::default(); self.world.terrain().elevation.len()];
        for group in self.households.groups() {
            let who = group.people;
            let home = &mut homes[group.home.address.cell];
            home.people += who.count();
            home.workers += who.youths + who.adults;
            home.pupils += who.children;
        }
        let homes = homes.into_iter().enumerate();
        let homes = homes.filter(|(_, home)| home.people > 0.0);
        let homes = homes.map(|(cell, home)| Household {
            cell,
            care: self.access.get(&cell).map_or(0.0, |it| it.healthcare),
            ..home
        });
        homes.collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parks::ParkKind;

    /// A city in which many are ill.
    fn ill_town() -> City {
        let mut city = City::living().ok().unwrap();
        city.keep_distance(Distance::Schools);
        while city.closed_by_flu() == Distance::None {
            city.step().unwrap();
            assert!(city.tick < 5_000, "it never came");
        }
        city
    }

    #[test]
    fn closed_schools_teach_less_and_parents_stay_at_home() {
        let mut city = ill_town();
        let present = |city: &City| {
            let mut city = city.clone();
            city.follow_attendance(&city.stress().1);
            city.school_attendance().present()
        };
        let (closed, less_work) = (present(&city), city.attendance());
        assert!(city.work_lost_by_distance() > 0.0);
        city.keep_distance(Distance::None);
        assert!(closed < present(&city) * 0.6);
        assert!(less_work < city.attendance());
        assert_eq!(city.work_lost_by_distance(), 0.0);
    }

    #[test]
    fn with_a_laboratory_people_know_earlier_and_fewer_fall_ill() {
        let mut with = City::living().ok().unwrap();
        with.keep_distance(Distance::SchoolsAndWork);
        with.offer_vaccinations(true);
        let mut without = with.clone();
        with.run_laboratory(true);
        let mut known = [None; 2];
        let mut ill: [f64; 2] = [0.0; 2];
        while with.tick < 2_500 {
            for (at, city) in [&mut with, &mut without].into_iter().enumerate() {
                city.step().unwrap();
                if city.coming_flu().is_some() {
                    known[at].get_or_insert(city.tick);
                }
                let report = city.flu_report();
                ill[at] += report.sick / report.people;
            }
        }
        assert_eq!(known[0].unwrap() + 60, known[1].unwrap());
        assert!(ill[0] > 0.0 && ill[0] < ill[1], "{ill:?}");
    }

    #[test]
    fn cities_that_warn_each_other_know_earlier_and_fewer_fall_ill_at_first() {
        let mut with = City::living().ok().unwrap();
        let mut without = with.clone();
        with.warn_each_other(true);
        let mut known = [None; 2];
        let mut first = [None; 2];
        while with.tick < 2_500 && first.iter().any(Option::is_none) {
            for (at, city) in [&mut with, &mut without].into_iter().enumerate() {
                city.step().unwrap();
                if city.coming_flu().is_some() {
                    known[at].get_or_insert(city.tick);
                }
                let sick = city.flu_report().sick;
                if sick > 0.0 {
                    first[at].get_or_insert(sick);
                }
            }
        }
        assert_eq!(known[0].unwrap() + crate::flu::WARNING, known[1].unwrap());
        assert!(first[0].unwrap() < first[1].unwrap(), "{first:?}");
        let save = serde_json::to_value(with.saved()).unwrap();
        assert_eq!(save["flu"]["agreement"], true);
        let loaded = City::load(save.to_string().as_bytes()).ok().unwrap();
        assert!(loaded.flu().has_agreement());
    }

    #[test]
    fn the_laboratory_costs_the_same_each_month_and_stays_after_loading() {
        let mut city = City::living().ok().unwrap();
        let mut other = city.clone();
        assert!(city.saved().city.flu.is_none());
        city.run_laboratory(true);
        let save = serde_json::to_value(city.saved()).unwrap();
        assert_eq!(save["flu"]["laboratory"], true);
        assert!(
            City::load(save.to_string().as_bytes())
                .ok()
                .unwrap()
                .flu()
                .has_laboratory()
        );
        for city in [&mut city, &mut other] {
            for _ in 0..50 {
                city.step().unwrap();
            }
        }
        let cost = |city: &City| city.conditions().settlement.service_operating_cost;
        assert!((cost(&city) - cost(&other) - 800.0).abs() < 1e-6);
    }

    #[test]
    fn with_fewer_guests_shops_sell_less_and_fewer_fall_ill() {
        let mut city = ill_town();
        city.keep_distance(Distance::None);
        let mut other = city.clone();
        assert!(!city.has_few_guests());
        city.limit_guests(true);
        assert!(city.has_few_guests());
        assert_eq!(city.sold_during_flu(), 0.75);
        let mut ill: [f64; 2] = [0.0; 2];
        for _ in 0..60 {
            for (at, city) in [&mut city, &mut other].into_iter().enumerate() {
                city.step().unwrap();
                ill[at] += city.flu_report().sick;
            }
        }
        assert!(ill[0] < ill[1], "{ill:?}");
        // Once the flu is gone, all is as before.
        while city.flu().is_there() {
            city.step().unwrap();
        }
        assert!(!city.has_few_guests() && city.flu().allows_fewer_guests());
        assert_eq!(
            (city.sold_during_flu(), city.parks_during_flu()),
            (1.0, 1.0)
        );
    }

    #[test]
    fn closed_playgrounds_are_worth_less() {
        let mut city = ill_town();
        city.treasury.credit(50_000.0, "test".to_owned());
        let width = city.world.terrain().grid.width;
        let cells = 0..city.world.terrain().elevation.len();
        let mut spots = cells.map(|it| ((it % width) as f64, (it / width) as f64));
        assert!(spots.any(|(x, y)| city.place_park(ParkKind::Playground, x, y).is_ok()));
        let worth = |city: &City| city.park_access().list()[0].worth;
        let before = worth(&city);
        city.limit_guests(true);
        assert!(before > 0.0 && (worth(&city) - before / 2.0).abs() < 1e-12);
    }

    #[test]
    fn a_loaded_city_has_the_same_rule() {
        let mut city = ill_town();
        city.keep_distance(Distance::SchoolsAndWork);
        assert!(
            serde_json::to_value(city.saved()).unwrap()["flu"]
                .get("fewerGuests")
                .is_none()
        );
        city.limit_guests(true);
        let save = serde_json::to_value(city.saved()).unwrap();
        assert_eq!(save["flu"]["distance"], "schoolsAndWork");
        assert_eq!(save["flu"]["fewerGuests"], true);
        let mut loaded = City::load(save.to_string().as_bytes()).ok().unwrap();
        for city in [&mut city, &mut loaded] {
            for _ in 0..80 {
                city.step().unwrap();
            }
        }
        let [here, there] = [&city, &loaded].map(|it| serde_json::to_string(&it.saved()).unwrap());
        assert!(here == there);
        city.keep_distance(Distance::None);
        let save = serde_json::to_value(city.saved()).unwrap();
        assert!(save["flu"].get("distance").is_none());
    }
}
