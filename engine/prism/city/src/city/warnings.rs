//! Sirens and drills, so that fewer people are hurt in storms, floods and earthquakes.

use prism_domain::warnings::SavedWarnings;

use super::City;
use super::features::InCity;
use crate::features::Feature;

/// What they cost in a month, and for each resident on top.
pub const PRICE: f64 = 40.0;
pub const PER_RESIDENT: f64 = 0.1;
/// So many more residents know what to do after a month with drills.
pub const LEARNED: f64 = 0.1;
/// So many forget it in a month without them.
pub const FORGOTTEN: f64 = 0.05;
/// Some never listen.
pub const MOST: f64 = 0.9;
/// Of those who know what to do, so many fewer are hurt in storms and floods, which come with
/// a warning.
pub const SAFER: f64 = 0.6;
/// The same for earthquakes, which come without one.
pub const SAFER_IN_QUAKES: f64 = 0.2;
/// Many small steps never add up exactly.
const CLOSE: f64 = 1e-9;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Warnings {
    is_paid: bool,
    /// From 0 to `MOST`.
    share: f64,
}

impl Feature for Warnings {
    type Saved = SavedWarnings;
    /// What the city pays for them.
    type Reads = f64;

    fn of_saved(saved: Self::Saved) -> Self {
        let SavedWarnings { is_paid, share } = saved;
        Self { is_paid, share }
    }

    fn to_saved(&self) -> Self::Saved {
        SavedWarnings {
            is_paid: self.is_paid,
            share: self.share,
        }
    }

    fn can_be(&self, _: u64) -> bool {
        (0.0..=MOST).contains(&self.share)
    }

    fn pass_month(&mut self, price: f64) -> f64 {
        let change = if self.is_paid { LEARNED } else { -FORGOTTEN };
        let share = self.share + change;
        self.share = if share > MOST - CLOSE {
            MOST
        } else if share < CLOSE {
            0.0
        } else {
            share
        };
        if self.is_paid { price } else { 0.0 }
    }
}

impl Warnings {
    pub fn are_paid(&self) -> bool {
        self.is_paid
    }

    /// The share of residents who know what to do.
    pub fn share(&self) -> f64 {
        self.share
    }

    /// How likely storms and floods hurt people, compared to a city without warnings.
    pub fn risk(&self) -> f64 {
        1.0 - SAFER * self.share
    }

    /// The same for earthquakes.
    pub fn quake_risk(&self) -> f64 {
        1.0 - SAFER_IN_QUAKES * self.share
    }
}

impl InCity for Warnings {
    fn read(&self, city: &City) -> f64 {
        city.warnings_price()
    }
}

impl City {
    pub fn warnings(&self) -> &Warnings {
        &self.features.warnings
    }

    pub(super) fn do_pay_warnings(&mut self, is_paid: bool) {
        self.features.warnings.is_paid = is_paid;
    }

    /// What sirens and drills cost in a month.
    pub fn warnings_price(&self) -> f64 {
        PRICE + self.population() * PER_RESIDENT
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::city::CityError;

    fn after(months: usize, mut it: Warnings) -> Warnings {
        for _ in 0..months {
            it.pass_month(50.0);
        }
        it
    }

    fn with(is_paid: bool, share: f64) -> Warnings {
        Warnings { is_paid, share }
    }

    fn pass(city: &mut City, ticks: u64) {
        for _ in 0..ticks {
            city.step().unwrap();
        }
    }

    fn save(city: &City) -> Vec<u8> {
        serde_json::to_vec(&city.saved()).unwrap()
    }

    #[test]
    fn people_learn_what_to_do_and_forget_it() {
        assert_eq!(after(9, Warnings::default()), Warnings::default());
        assert!((after(3, with(true, 0.0)).share() - 0.3).abs() < 1e-12);
        assert_eq!(after(20, with(true, 0.0)).share(), MOST);
        assert!((after(4, with(false, MOST)).share() - 0.7).abs() < 1e-12);
        assert_eq!(after(20, with(false, MOST)), Warnings::default());
        assert_eq!(with(true, 0.0).pass_month(50.0), 50.0);
        assert_eq!(with(false, 0.5).pass_month(50.0), 0.0);
        let drilled = with(true, MOST);
        assert!(drilled.risk() < drilled.quake_risk() && drilled.quake_risk() < 1.0);
        assert_eq!(Warnings::default().risk(), 1.0);
    }

    /// Who is hurt with warnings would also be hurt without them.
    #[test]
    fn fewer_people_are_hurt() {
        let calls = |share: f64| {
            let mut city = City::living().ok().unwrap();
            city.features.warnings = with(false, share);
            let mut hurt = 0;
            for tick in 0..60_000 {
                let wind = crate::casualties::storm_chance(1.0, 10.0) * city.warnings().risk();
                let is_hurt = crate::casualties::strikes(7, tick, "wind", 3, wind);
                hurt += usize::from(is_hurt);
            }
            hurt
        };
        let (none, most) = (calls(0.0), calls(MOST));
        assert!(none > 0 && most < none * 2 / 3, "{most} of {none}");
    }

    #[test]
    fn a_loaded_city_goes_on_in_the_same_way() {
        let mut city = City::living().ok().unwrap();
        let text = String::from_utf8(save(&city)).unwrap();
        assert!(!text.contains("\"warnings\""));
        city.pay_warnings(true);
        pass(&mut city, 130);
        assert!(city.warnings().share() > 0.0);
        let mut loaded = City::load(&save(&city)).unwrap();
        pass(&mut city, 200);
        pass(&mut loaded, 200);
        assert_eq!(save(&loaded), save(&city));
        let mut bad = serde_json::to_value(city.saved()).unwrap();
        bad["warnings"]["share"] = serde_json::json!(1);
        let refused = City::load(bad.to_string().as_bytes());
        assert_eq!(refused.err(), Some(CityError::Damaged("warnings")));
    }
}
