//! Deadlines for the permits that private builders need.

use super::features::InCity;
use super::{City, CityError};
use crate::deadlines::Deadlines;

impl InCity for Deadlines {
    const REFUSED: CityError = CityError::Damaged("deadlines");

    fn read(&self, _: &City) {}
}

impl City {
    pub fn deadlines(&self) -> &Deadlines {
        &self.features.deadlines
    }

    /// Decides about new projects in half of the time from now on, or as before. Projects
    /// that already asked for a permit go on as they are.
    pub(super) fn do_set_deadlines(&mut self, are_set: bool) {
        self.features.deadlines.set(are_set);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_loaded_city_goes_on_in_the_same_way() {
        let save = |city: &City| serde_json::to_string(&city.saved()).unwrap();
        let mut city = City::living().ok().unwrap();
        assert!(!save(&city).contains("\"deadlines\""));
        city.set_deadlines(true);
        let mut loaded = City::load(save(&city).as_bytes()).unwrap();
        assert!(loaded.deadlines().are_set());
        for city in [&mut city, &mut loaded] {
            for _ in 0..200 {
                city.step().unwrap();
            }
        }
        assert_eq!(save(&loaded), save(&city));
        let mut bad = serde_json::to_value(city.saved()).unwrap();
        bad["deadlines"]["owed"] = serde_json::json!(-5);
        let refused = City::load(bad.to_string().as_bytes());
        assert_eq!(refused.err(), Some(CityError::Damaged("deadlines")));
    }
}
