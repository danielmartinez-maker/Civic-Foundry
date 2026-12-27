//! Flu among those who live in a city.

use prism_domain::flu::Distance;

use super::City;
use crate::flu::{self, Flu, FluReport, Household};
use crate::households::members;

impl City {
    pub fn flu(&self) -> &Flu {
        &self.flu
    }

    pub fn flu_report(&self) -> FluReport {
        self.flu.report(&self.flu_homes())
    }

    /// When the flu comes that people know of.
    pub fn coming_flu(&self) -> Option<u64> {
        flu::coming(self.fate(), self.tick)
    }

    /// Has clinics and hospitals vaccinate people each autumn and winter from now on.
    pub fn offer_vaccinations(&mut self, offered: bool) {
        self.flu.set_vaccinating(offered);
    }

    /// Closes schools, or also a part of the workplaces, whenever many are ill.
    pub fn keep_distance(&mut self, distance: Distance) {
        self.flu.keep_distance(distance);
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
        let homes = self.flu_homes();
        self.flu.advance(self.fate(), tick, &homes);
    }

    /// In the order of their cells.
    fn flu_homes(&self) -> Vec<Household> {
        let mut homes = vec![Household::default(); self.world.terrain().elevation.len()];
        for (home, kind, households) in self.households.groups() {
            let who = members(kind);
            let home = &mut homes[home.address.cell];
            home.people += households * who.count();
            home.workers += households * (who.youths + who.adults);
            home.pupils += households * who.children;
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
            city.follow_attendance();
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
    fn a_loaded_city_has_the_same_rule() {
        let mut city = ill_town();
        city.keep_distance(Distance::SchoolsAndWork);
        let save = serde_json::to_value(city.saved()).unwrap();
        assert_eq!(save["flu"]["distance"], "schoolsAndWork");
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
