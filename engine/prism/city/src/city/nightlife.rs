//! Nights in a city whose shops and bars may be open late.

use std::collections::BTreeMap;

use super::City;
use crate::nightlife::{HEARD, Nights, OpeningHours, nights};

impl City {
    pub fn opening_hours(&self) -> OpeningHours {
        self.opening_hours
    }

    pub(super) fn do_set_opening_hours(&mut self, hours: OpeningHours) {
        self.opening_hours = hours;
    }

    /// What the hours of now change.
    pub(super) fn nights(&self) -> Nights {
        nights(self.opening_hours)
    }

    /// How loud shops are at night with these hours, from 0 to 1, for each cell near one.
    pub(super) fn noise_at_night(&self, hours: OpeningHours) -> BTreeMap<usize, f64> {
        let mut shops: BTreeMap<usize, u32> = BTreeMap::new();
        if hours == OpeningHours::Usual {
            return BTreeMap::new();
        }
        let grid = &self.world.terrain().grid;
        for shop in self.open_shops() {
            let (x, y) = (shop % grid.width, shop / grid.width);
            for row in y.saturating_sub(HEARD)..=(y + HEARD).min(grid.height - 1) {
                for column in x.saturating_sub(HEARD)..=(x + HEARD).min(grid.width - 1) {
                    *shops.entry(row * grid.width + column).or_default() += 1;
                }
            }
        }
        let nights = nights(hours);
        let noise = shops.into_iter();
        noise
            .map(|(cell, it)| (cell, nights.noise_with(it)))
            .collect()
    }

    /// The share of the residents who would hear shops at night.
    pub fn people_near_shops(&self) -> f64 {
        let near = self.noise_at_night(OpeningHours::Late);
        let (mut all, mut hear) = (0.0, 0.0);
        for (cell, people) in self.residents_by_cell() {
            all += people;
            if near.contains_key(&cell) {
                hear += people;
            }
        }
        if all > 0.0 { hear / all } else { 0.0 }
    }

    /// The share of the households that would be under stress with these hours.
    pub fn stress_at(&self, hours: OpeningHours) -> f64 {
        let homes = self.stress_with(self.features.counselors.is_paid(), hours);
        let (mut all, mut stressed) = (0.0, 0.0);
        for stress in homes.values() {
            all += stress.households;
            stressed += stress.stressed_households;
        }
        if all > 0.0 { stressed / all } else { 0.0 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::nightlife::HOURS;

    fn pass(city: &mut City, ticks: u64) {
        for _ in 0..ticks {
            city.step().unwrap();
        }
    }

    fn save(city: &City) -> Vec<u8> {
        serde_json::to_vec(&city.saved()).unwrap()
    }

    #[test]
    fn late_hours_bring_visitors_and_crime_and_noise() {
        let mut city = City::living().ok().unwrap();
        pass(&mut city, 150);
        let (crime, wish) = (city.crime(), city.interest().season);
        let (home, _) = city.residents_by_cell()[0];
        let [usual, late, night] = HOURS.map(|it| city.stress_at(it));
        assert_eq!(usual, city.stress().0.share());
        assert!(usual <= late && late <= night);
        assert!(city.people_near_shops() <= 1.0);
        city.set_opening_hours(OpeningHours::AllNight);
        assert!((city.crime() - crime * 1.15).abs() < 1e-12);
        assert!((city.interest().season - wish * 1.2).abs() < 1e-12);
        let noise = city.noise_at_night(OpeningHours::AllNight);
        let loudest = noise.values().fold(0.0, |max, &it| f64::max(max, it));
        assert!(loudest > 0.0 && loudest <= 0.6);
        assert!(noise.get(&home).is_none_or(|&it| it <= 0.6));
        for shop in city.open_shops() {
            assert!(noise.contains_key(&shop));
        }
        city.set_opening_hours(OpeningHours::Usual);
        assert_eq!(city.crime(), crime);
    }

    #[test]
    fn a_loaded_city_goes_on_in_the_same_way() {
        let mut city = City::living().ok().unwrap();
        let text = String::from_utf8(save(&city)).unwrap();
        assert!(!text.contains("\"openingHours\""));
        city.set_opening_hours(OpeningHours::Late);
        pass(&mut city, 130);
        let mut loaded = City::load(&save(&city)).unwrap();
        assert_eq!(loaded.opening_hours(), OpeningHours::Late);
        pass(&mut city, 200);
        pass(&mut loaded, 200);
        assert_eq!(save(&loaded), save(&city));
        let mut bad = serde_json::to_value(city.saved()).unwrap();
        bad["openingHours"] = "always".into();
        assert!(City::load(bad.to_string().as_bytes()).is_err());
    }
}
