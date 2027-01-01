//! Money that the city adds to what apprentices earn, so that more people learn a trade.

use prism_domain::apprentice_wages::SavedApprenticeWages;

use super::City;
use super::features::InCity;
use crate::features::Feature;

/// What the city adds for each apprentice in a month.
pub const RAISE: f64 = 80.0;
/// How many more people want to learn then.
pub const GAIN: f64 = 0.5;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ApprenticeWages {
    are_raised: bool,
}

impl Feature for ApprenticeWages {
    type Saved = SavedApprenticeWages;
    /// What it costs if they are raised.
    type Reads = f64;

    fn of_saved(saved: Self::Saved) -> Self {
        let SavedApprenticeWages { are_raised } = saved;
        Self { are_raised }
    }

    fn to_saved(&self) -> Self::Saved {
        SavedApprenticeWages {
            are_raised: self.are_raised,
        }
    }

    fn can_be(&self, _: u64) -> bool {
        true
    }

    fn pass_month(&mut self, price: f64) -> f64 {
        if self.are_raised { price } else { 0.0 }
    }
}

impl ApprenticeWages {
    pub fn are_raised(&self) -> bool {
        self.are_raised
    }

    /// How many want to learn, compared to usual wages.
    pub(super) fn wish(&self) -> f64 {
        if self.are_raised { 1.0 + GAIN } else { 1.0 }
    }
}

impl InCity for ApprenticeWages {
    fn read(&self, city: &City) -> f64 {
        if city.has_apprentices() {
            RAISE * city.apprentices()
        } else {
            0.0
        }
    }
}

impl City {
    pub fn apprentice_wages(&self) -> &ApprenticeWages {
        &self.features.apprentice_wages
    }

    pub(super) fn do_raise_apprentice_wages(&mut self, are_raised: bool) {
        self.features.apprentice_wages.are_raised = are_raised;
    }

    /// How many would learn with or without higher wages.
    pub fn apprentices_if(&self, are_raised: bool) -> f64 {
        self.apprentices_with(ApprenticeWages { are_raised }.wish())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pass(city: &mut City, ticks: u64) {
        for _ in 0..ticks {
            city.step().unwrap();
        }
    }

    fn save(city: &City) -> Vec<u8> {
        serde_json::to_vec(&city.saved()).unwrap()
    }

    #[test]
    fn more_people_learn_for_more_money() {
        let mut city = City::living().ok().unwrap();
        pass(&mut city, 150);
        let usual = city.apprentices();
        assert!(usual > 0.0);
        city.raise_apprentice_wages(true);
        assert!(city.apprentices() >= usual);
        assert!(city.apprentices_with(1.0) == usual);
        assert!(city.apprentices_with(0.01) < usual);
        assert_eq!(
            city.apprentice_wages().read(&city),
            0.0,
            "nobody is paid for"
        );
        city.pay_for_apprentices(true);
        let price = RAISE * city.apprentices();
        assert_eq!(city.apprentice_wages().read(&city), price);
        assert_eq!(city.features.apprentice_wages.pass_month(price), price);
    }

    #[test]
    fn a_loaded_city_goes_on_in_the_same_way() {
        let mut city = City::living().ok().unwrap();
        let text = String::from_utf8(save(&city)).unwrap();
        assert!(!text.contains("\"apprenticeWages\""));
        city.raise_apprentice_wages(true);
        city.pay_for_apprentices(true);
        pass(&mut city, 130);
        let mut loaded = City::load(&save(&city)).unwrap();
        pass(&mut city, 200);
        pass(&mut loaded, 200);
        assert_eq!(save(&loaded), save(&city));
    }
}
