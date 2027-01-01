//! A radio station of the city. It tells voters the side of the mayor, and makes it worse if
//! the mayor hid something.

use prism_domain::city_radio::SavedCityRadio;

use super::City;
use super::features::InCity;
use crate::features::Feature;

/// What it costs in a month, and for each resident on top.
pub const PRICE: f64 = 80.0;
pub const PER_RESIDENT: f64 = 0.1;
/// How much less the front pages of newspapers weigh with voters.
pub const CALMING: f64 = 0.5;
/// How many more voters turn against a mayor who hid trouble and praised the city on air.
pub const ANGER: f64 = 0.5;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CityRadio {
    is_on_air: bool,
}

impl Feature for CityRadio {
    type Saved = SavedCityRadio;
    /// What the city pays for it.
    type Reads = f64;

    fn of_saved(saved: Self::Saved) -> Self {
        let SavedCityRadio { is_on_air } = saved;
        Self { is_on_air }
    }

    fn to_saved(&self) -> Self::Saved {
        SavedCityRadio {
            is_on_air: self.is_on_air,
        }
    }

    fn can_be(&self, _: u64) -> bool {
        true
    }

    fn pass_month(&mut self, price: f64) -> f64 {
        if self.is_on_air { price } else { 0.0 }
    }
}

impl CityRadio {
    pub fn is_on_air(&self) -> bool {
        self.is_on_air
    }

    /// What is left of how much more voters care about what newspapers wrote.
    pub(crate) fn calm(&self, salience: [f64; 10]) -> [f64; 10] {
        if self.is_on_air {
            salience.map(|it| 1.0 + (it - 1.0) * (1.0 - CALMING))
        } else {
            salience
        }
    }

    /// How many voters turn away over what reporters found, compared to a city without it.
    pub(crate) fn anger(&self) -> f64 {
        if self.is_on_air { 1.0 + ANGER } else { 1.0 }
    }
}

impl InCity for CityRadio {
    fn read(&self, city: &City) -> f64 {
        city.radio_price()
    }
}

impl City {
    pub fn city_radio(&self) -> &CityRadio {
        &self.features.city_radio
    }

    pub(super) fn do_run_city_radio(&mut self, is_on_air: bool) {
        self.features.city_radio.is_on_air = is_on_air;
    }

    /// What the station costs in a month.
    pub fn radio_price(&self) -> f64 {
        PRICE + self.population() * PER_RESIDENT
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ON_AIR: CityRadio = CityRadio { is_on_air: true };

    #[test]
    fn newspapers_weigh_less_but_secrets_cost_more() {
        let mut salience = [1.0; 10];
        salience[3] = 1.3;
        let calm = ON_AIR.calm(salience);
        assert!((calm[3] - 1.15).abs() < 1e-12);
        assert_eq!(calm[0], 1.0);
        assert_eq!(CityRadio::default().calm(salience), salience);
        assert_eq!((ON_AIR.anger(), CityRadio::default().anger()), (1.5, 1.0));
        assert_eq!(ON_AIR.clone().pass_month(90.0), 90.0);
        assert_eq!(CityRadio::default().pass_month(90.0), 0.0);
    }

    #[test]
    fn voters_hear_it_and_a_loaded_city_goes_on_in_the_same_way() {
        let save = |city: &City| serde_json::to_vec(&city.saved()).unwrap();
        let mut city = City::living().ok().unwrap();
        for _ in 0..250 {
            city.step().unwrap();
        }
        assert!(
            !String::from_utf8(save(&city))
                .unwrap()
                .contains("cityRadio")
        );
        let importance = |city: &City| {
            let opinion = city.public_opinion().city.unwrap();
            let all = crate::opinion::CONCERNS.iter();
            let most = all.map(|&it| opinion.of(it).importance);
            most.fold(0.0, f64::max)
        };
        let has_front_page = city.press().issues().last().is_some();
        let before = importance(&city);
        city.run_city_radio(true);
        assert!(has_front_page && importance(&city) < before);
        assert_eq!(
            city.opinion_without_press(),
            {
                let mut quiet = city.clone();
                quiet.run_city_radio(false);
                quiet.opinion_without_press()
            },
            "without newspapers, there is nothing to answer"
        );
        let mut loaded = City::load(&save(&city)).unwrap();
        for _ in 0..200 {
            city.step().unwrap();
            loaded.step().unwrap();
        }
        assert_eq!(save(&loaded), save(&city));
    }
}
