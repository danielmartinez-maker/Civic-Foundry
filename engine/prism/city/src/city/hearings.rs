//! Hearings that the city holds before private building.

use super::features::InCity;
use super::{City, CityError};
use crate::hearings::Hearings;
use crate::protests::{Temper, USUAL};

/// People who are heard put up with more, for longer.
pub const HEARD: Temper = Temper {
    angry: 0.3,
    patience: 5,
};

impl InCity for Hearings {
    const REFUSED: CityError = CityError::Damaged("hearings");

    fn read(&self, _: &City) {}
}

impl City {
    pub fn hearings(&self) -> &Hearings {
        &self.features.hearings
    }

    /// Asks the neighbors about each project from now on, or no longer. Projects that
    /// already asked for a permit go on as before.
    pub(super) fn do_hold_hearings(&mut self, are_held: bool) {
        self.features.hearings.hold(are_held, self.tick);
    }

    /// When residents march now.
    pub fn temper(&self) -> Temper {
        if self.features.hearings.are_trusted(self.tick) {
            HEARD
        } else {
            USUAL
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hearings::TRUST_TICKS;

    fn pass(city: &mut City, ticks: u64) {
        for _ in 0..ticks {
            city.step().unwrap();
        }
    }

    fn save(city: &City) -> Vec<u8> {
        serde_json::to_vec(&city.saved()).unwrap()
    }

    #[test]
    fn people_are_calmer_once_they_feel_heard() {
        let mut city = City::living().ok().unwrap();
        city.hold_hearings(true);
        assert_eq!(city.temper(), USUAL);
        pass(&mut city, TRUST_TICKS);
        assert_eq!(city.temper(), HEARD);
        city.hold_hearings(false);
        assert_eq!(city.temper(), USUAL);
    }

    #[test]
    fn a_loaded_city_goes_on_in_the_same_way() {
        let mut city = City::living().ok().unwrap();
        assert!(!String::from_utf8(save(&city)).unwrap().contains("hearings"));
        city.hold_hearings(true);
        pass(&mut city, 130);
        let mut loaded = City::load(&save(&city)).unwrap();
        assert_eq!(loaded.hearings(), city.hearings());
        pass(&mut city, 200);
        pass(&mut loaded, 200);
        assert_eq!(save(&loaded), save(&city));
        let mut bad = serde_json::to_value(city.saved()).unwrap();
        bad["hearings"]["since"] = serde_json::json!(1_000_000);
        let refused = City::load(bad.to_string().as_bytes());
        assert_eq!(refused.err(), Some(CityError::Damaged("hearings")));
    }
}
