//! What the city does with people whom the police caught.

use super::City;
use crate::justice::{Justice, Sentence};

impl City {
    pub fn justice(&self) -> &Justice {
        &self.justice
    }

    pub(super) fn do_staff_court(&mut self, bench: crate::justice::Bench) {
        self.justice.staff(bench);
    }

    /// Decides what follows for those who are caught from now on.
    pub(super) fn do_choose_sentence(&mut self, sentence: Sentence) {
        self.justice.choose(sentence);
    }

    /// How many crimes there are for each one that there would be with warnings only and
    /// usual opening hours.
    pub fn crime(&self) -> f64 {
        self.justice.crime(self.population()) * (1.0 + self.nights().crime)
    }

    /// The end of a month.
    pub(super) fn follow_justice(&mut self) {
        let jobs = self.economy.employment();
        let idle = jobs.workforce.saturating_sub(jobs.employed) as f64;
        self.justice.advance(idle / jobs.workforce.max(1) as f64);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::city::CityError;
    use crate::justice::CAUGHT;
    use crate::service_demand::{People, Situation};
    use crate::services::ServiceKind;
    use prism_domain::compat::city_save::SavedEmergencyKind;

    fn town(sentence: Sentence, ticks: u64) -> City {
        let mut city = City::living().ok().unwrap();
        city.choose_sentence(sentence);
        pass(&mut city, ticks);
        city
    }

    fn pass(city: &mut City, ticks: u64) {
        for _ in 0..ticks {
            city.step().unwrap();
        }
    }

    #[test]
    fn those_whom_the_police_catch_go_to_prison_and_the_city_pays() {
        let mut city = town(Sentence::Prison, 0);
        let police = ServiceKind::PoliceStation;
        let near = (30..=44).flat_map(|y| (44..=68).map(move |x| (f64::from(x), f64::from(y))));
        let mut near = near.into_iter();
        assert!(near.any(|(x, y)| city.place_service(police, x, y).is_ok()));
        while city.justice().held() == 0.0 {
            assert!(city.tick < 6_000, "the police caught nobody");
            city.step().unwrap();
        }
        let endings = city.field_services().emergencies().endings();
        let last = endings.last().unwrap();
        assert!(last.kind == SavedEmergencyKind::Police && last.success);
        assert_eq!(city.justice().held(), CAUGHT);
        assert!(city.crime() < 1.0);
        let police = |city: &City| {
            let people = People {
                workforce: 100.0,
                unemployed: 5.0,
            };
            let needs = city.find_needs(&city.sites(), &people, |_| Situation::default());
            needs.iter().fold(0.0, |sum, it| sum + it.police)
        };
        let mut free = city.clone();
        free.justice = Justice::default();
        assert!((police(&city) - police(&free) * city.crime()).abs() < 1e-9);
        let cost = city.justice().cost();
        city.justice.settle();
        city.follow_justice();
        assert!(cost > 0.0);
        assert_eq!(city.justice().owed(), cost);
    }

    #[test]
    fn with_warnings_nothing_is_saved_or_changed() {
        let city = town(Sentence::Warning, 600);
        assert_eq!(city.crime(), 1.0);
        assert!(city.saved().city.justice.is_none());
    }

    #[test]
    fn a_loaded_city_has_the_same_prisoners() {
        let mut city = town(Sentence::Prison, 600);
        city.choose_sentence(Sentence::Training);
        let save = serde_json::to_value(city.saved()).unwrap();
        assert_eq!(save["justice"]["sentence"], "training");
        let load = |save: &serde_json::Value| City::load(save.to_string().as_bytes());
        let mut loaded = load(&save).ok().unwrap();
        pass(&mut city, 300);
        pass(&mut loaded, 300);
        let [here, there] = [&city, &loaded].map(|it| serde_json::to_string(&it.saved()).unwrap());
        assert!(here == there);
        for name in ["held", "trained", "settled", "bitter", "owed"] {
            let mut save = save.clone();
            save["justice"][name] = (-1.0).into();
            assert_eq!(
                load(&save).err(),
                Some(CityError::Damaged("justice")),
                "{name}"
            );
        }
    }
}
