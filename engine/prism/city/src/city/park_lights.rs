//! Lights in parks, which make homes near parks safer at night.

use super::City;

/// What light in a park costs each month.
pub const PRICE: f64 = 40.0;
/// How many fewer crimes there are where a lit park is worth all it can be.
const SAFER: f64 = 0.15;

impl City {
    pub fn has_park_lights(&self) -> bool {
        self.park_lights
    }

    /// Lights all parks from now on, also those that are built later, or none.
    pub(super) fn do_light_parks(&mut self, are_lit: bool) {
        self.park_lights = are_lit;
    }

    /// What lights cost each month if all parks have them.
    pub fn lights_price(&self) -> f64 {
        PRICE * self.parks.list().count() as f64
    }

    /// What they cost in the month that ends now.
    pub(super) fn lights_cost(&self) -> f64 {
        if self.park_lights {
            self.lights_price()
        } else {
            0.0
        }
    }

    /// How many fewer crimes there would be at homes with lights, as a share.
    pub fn safer_with_lights(&self) -> f64 {
        SAFER * self.park_access().share()
    }

    /// How many crimes there are at places for each one that there would be without lights.
    /// `None` if it is the same everywhere.
    pub(super) fn light_at_night(&self) -> Option<impl Fn(usize) -> f64> {
        if !self.park_lights || self.parks.list().next().is_none() {
            return None;
        }
        let access = self.park_access();
        Some(move |cell| 1.0 - SAFER * access.worth_at(self.streets(), cell))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parks::ParkKind;

    fn pass(city: &mut City, ticks: u64) {
        for _ in 0..ticks {
            city.step().unwrap();
        }
    }

    fn save(city: &City) -> String {
        serde_json::to_string(&city.saved()).unwrap()
    }

    /// A town with some parks that people can walk to.
    fn town() -> City {
        let mut city = City::living().ok().unwrap();
        let places = (30..=44).flat_map(|y| (44..=68).map(move |x| (f64::from(x), f64::from(y))));
        let parks = places.filter(|&(x, y)| city.place_park(ParkKind::Playground, x, y).is_ok());
        assert!(parks.take(6).count() > 0);
        assert!(city.park_access().share() > 0.0);
        city
    }

    #[test]
    fn homes_near_lit_parks_need_the_police_less_and_the_city_pays() {
        let mut city = town();
        pass(&mut city, 60);
        let mut other = city.clone();
        city.light_parks(true);
        let price = city.lights_price();
        assert!(price >= PRICE);
        pass(&mut city, 50);
        pass(&mut other, 50);
        let less = other.treasury.balance() - city.treasury.balance();
        assert!((less - price).abs() < 1.0, "{less}");
        let police = |city: &City| {
            let needs = city.needs.values();
            needs.fold(0.0, |sum, it| sum + it.police)
        };
        assert!(police(&city) < police(&other));
    }

    #[test]
    fn light_without_parks_does_nothing() {
        let mut city = City::living().ok().unwrap();
        city.light_parks(true);
        assert_eq!(city.lights_cost(), 0.0);
        assert!(city.light_at_night().is_none());
    }

    #[test]
    fn a_loaded_city_goes_on_in_the_same_way() {
        let mut city = town();
        assert!(!save(&city).contains("parkLights"));
        city.light_parks(true);
        pass(&mut city, 60);
        let mut loaded = City::load(save(&city).as_bytes()).unwrap();
        assert!(loaded.has_park_lights());
        pass(&mut city, 200);
        pass(&mut loaded, 200);
        assert_eq!(save(&loaded), save(&city));
    }
}
