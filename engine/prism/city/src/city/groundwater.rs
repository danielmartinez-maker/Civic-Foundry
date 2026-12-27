//! Deep wells at the water plants of a city.

use super::City;
use crate::groundwater::Groundwater;
use crate::utilities::UtilityKind;

impl City {
    pub fn groundwater(&self) -> &Groundwater {
        &self.groundwater
    }

    /// Pumps ground water at all water plants from now on, or no longer.
    pub fn drill_wells(&mut self, has_wells: bool) {
        self.groundwater.drill(has_wells);
    }

    pub fn water_plants(&self) -> usize {
        self.utilities.of_kind(UtilityKind::Water).len()
    }

    /// The end of a month. Returns what the wells cost.
    pub(super) fn settle_groundwater(&mut self) -> f64 {
        let (plants, dryness) = (self.water_plants(), self.dryness());
        self.groundwater.pass_month(plants, dryness)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::city::CityError;
    use crate::groundwater::PRICE;

    fn pass(city: &mut City, ticks: u64) {
        for _ in 0..ticks {
            city.step().unwrap();
        }
    }

    fn save(city: &City) -> Vec<u8> {
        serde_json::to_vec(&city.saved()).unwrap()
    }

    #[test]
    fn wells_bring_water_until_the_ground_is_empty() {
        let mut city = City::living().ok().unwrap();
        let before = city.water_outlook(None);
        let plants = city.water_plants();
        assert!(plants > 0);
        city.drill_wells(true);
        let with = city.water_outlook(None);
        assert_eq!(with.makes, before.makes + 60 * plants as u64);
        assert_eq!(with.needs, before.needs);
        assert_eq!(city.settle_groundwater(), PRICE * plants as f64);
        for _ in 0..200 {
            city.groundwater.pass_month(5, 0.5);
        }
        assert!(city.water_outlook(None).makes < with.makes);
    }

    #[test]
    fn a_loaded_city_goes_on_in_the_same_way() {
        let mut city = City::living().ok().unwrap();
        let text = String::from_utf8(save(&city)).unwrap();
        assert!(!text.contains("\"groundwater\""));
        city.drill_wells(true);
        for _ in 0..30 {
            city.groundwater.pass_month(4, 0.0);
        }
        pass(&mut city, 130);
        let mut loaded = City::load(&save(&city)).unwrap();
        assert_eq!(loaded.groundwater(), city.groundwater());
        pass(&mut city, 200);
        pass(&mut loaded, 200);
        assert_eq!(save(&loaded), save(&city));
        let mut bad = serde_json::to_value(city.saved()).unwrap();
        bad["groundwater"]["level"] = serde_json::json!(2);
        let refused = City::load(bad.to_string().as_bytes());
        assert_eq!(refused.err(), Some(CityError::Groundwater));
    }
}
