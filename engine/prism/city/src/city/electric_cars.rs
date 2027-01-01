//! Residents who buy electric cars if they find places to charge them. These cars leave the air
//! clean where they drive, but need power at home.

use prism_domain::electric_cars::SavedElectricCars;
use prism_domain::js_math::round;

use super::City;
use super::features::InCity;
use crate::building_types::Definition;
use crate::features::Feature;

/// What charging points cost in a month for each resident.
pub const PRICE: f64 = 0.5;
/// So many of all private cars become electric in a month with charging points.
pub const GAIN: f64 = 0.02;
/// So many go back to fuel in a month without them.
pub const LOSS: f64 = 0.01;
/// The share that it ends at.
pub const MOST: f64 = 0.8;
/// How much more power homes need if all cars are electric.
pub const CHARGING: f64 = 0.3;
/// Many small steps never add up exactly.
const CLOSE: f64 = 1e-9;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ElectricCars {
    has_points: bool,
    /// From 0 to `MOST`.
    share: f64,
}

impl Feature for ElectricCars {
    type Saved = SavedElectricCars;
    /// Residents.
    type Reads = f64;

    fn of_saved(saved: Self::Saved) -> Self {
        let SavedElectricCars { has_points, share } = saved;
        Self { has_points, share }
    }

    fn to_saved(&self) -> Self::Saved {
        SavedElectricCars {
            has_points: self.has_points,
            share: self.share,
        }
    }

    fn can_be(&self, _: u64) -> bool {
        (0.0..=MOST).contains(&self.share)
    }

    fn pass_month(&mut self, residents: f64) -> f64 {
        let share = self.share + if self.has_points { GAIN } else { -LOSS };
        self.share = if share > MOST - CLOSE {
            MOST
        } else if share < CLOSE {
            0.0
        } else {
            share
        };
        if self.has_points {
            residents * PRICE
        } else {
            0.0
        }
    }
}

impl ElectricCars {
    /// Whether the city pays for charging points.
    pub fn has_points(&self) -> bool {
        self.has_points
    }

    /// The share of private cars that are electric.
    pub fn share(&self) -> f64 {
        self.share
    }

    /// The share of private cars that burn fuel.
    pub(crate) fn burning(&self) -> f64 {
        1.0 - self.share
    }

    /// The power that residents of a building need for their cars.
    pub(crate) fn charging(&self, definition: &Definition) -> f64 {
        if definition.resident_capacity == 0 {
            return 0.0;
        }
        round(definition.power_demand * self.share * CHARGING * 100.0) / 100.0
    }
}

impl InCity for ElectricCars {
    fn read(&self, city: &City) -> f64 {
        city.population()
    }
}

impl City {
    pub fn electric_cars(&self) -> &ElectricCars {
        &self.features.electric_cars
    }

    pub(super) fn do_pay_charging_points(&mut self, is_paid: bool) {
        self.features.electric_cars.has_points = is_paid;
    }

    /// What charging points cost in a month.
    pub fn charging_points_price(&self) -> f64 {
        self.population() * PRICE
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::air::Dirt;
    use crate::city::CityError;

    fn after(months: usize, mut it: ElectricCars) -> ElectricCars {
        for _ in 0..months {
            it.pass_month(100.0);
        }
        it
    }

    fn with(has_points: bool, share: f64) -> ElectricCars {
        ElectricCars { has_points, share }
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
    fn people_switch_with_charging_points_and_slowly_go_back_without() {
        assert_eq!(after(9, ElectricCars::default()), ElectricCars::default());
        assert!((after(10, with(true, 0.0)).share() - 0.2).abs() < 1e-12);
        assert_eq!(after(60, with(true, 0.0)).share(), MOST);
        assert!((after(10, with(false, MOST)).share() - 0.7).abs() < 1e-12);
        assert_eq!(after(90, with(false, MOST)), ElectricCars::default());
        assert_eq!(with(true, 0.3).pass_month(100.0), 50.0);
        assert_eq!(with(false, 0.3).pass_month(100.0), 0.0);
    }

    #[test]
    fn they_keep_the_air_clean_but_need_power() {
        let mut usual = City::living().ok().unwrap();
        pass(&mut usual, 60);
        let mut city = usual.clone();
        city.features.electric_cars = with(true, MOST);
        let power = |city: &City| {
            let consumers = city.consumers();
            consumers.iter().map(|it| it.power_demand).sum::<f64>()
        };
        assert!(power(&city) > power(&usual));
        for city in [&mut usual, &mut city] {
            city.traffic.jam(60.0);
            pass(city, 1);
        }
        let of_traffic = |city: &City| {
            let cells = 0..city.world.terrain().grid.len();
            let in_cell = |it| {
                let parts = city.air().sources(it).into_iter();
                let traffic = parts.filter(|part| part.0 == Dirt::Traffic);
                city.air().index(it) * traffic.map(|part| part.1).sum::<f64>()
            };
            cells.map(in_cell).sum::<f64>()
        };
        assert!(of_traffic(&usual) > 0.0);
        assert!(of_traffic(&city) < of_traffic(&usual));
        let carbon = |city: &City| {
            serde_json::to_value(city.saved()).unwrap()["carbon"]["traffic"]
                .as_f64()
                .unwrap()
        };
        assert!(carbon(&city) < carbon(&usual));
    }

    #[test]
    fn a_loaded_city_goes_on_in_the_same_way() {
        let mut city = City::living().ok().unwrap();
        let text = String::from_utf8(save(&city)).unwrap();
        assert!(!text.contains("\"electricCars\""));
        city.pay_charging_points(true);
        pass(&mut city, 130);
        assert!(city.electric_cars().share() > 0.0);
        let mut loaded = City::load(&save(&city)).unwrap();
        pass(&mut city, 200);
        pass(&mut loaded, 200);
        assert_eq!(save(&loaded), save(&city));
        let mut bad = serde_json::to_value(city.saved()).unwrap();
        bad["electricCars"]["share"] = serde_json::json!(0.9);
        let refused = City::load(bad.to_string().as_bytes());
        assert_eq!(refused.err(), Some(CityError::Damaged("electric_cars")));
    }
}
