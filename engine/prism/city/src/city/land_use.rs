//! Empty land of the city that brings money: fields for farmers, and forests.

use prism_domain::fields::Crops;
use prism_domain::woods::Cutting;
use prism_world::soil::SoilClass;
use prism_world::terrain::Vegetation;

use super::City;
use super::features::InCity;
use crate::fields::{FieldMonth, Fields, LEASES, worth};
use crate::seasons::season_at;
use crate::woods::{TIMBER, Woods};

impl InCity for Fields {
    fn read(&self, _: &City) {}
}

impl InCity for Woods {
    fn read(&self, _: &City) {}
}

/// Land where nobody builds.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EmptyLand {
    /// What could be fields, in cells of the best soil.
    pub fields: f64,
    /// Cells of forest.
    pub forest: usize,
}

impl City {
    pub fn fields(&self) -> &Fields {
        &self.features.fields
    }

    pub fn woods(&self) -> &Woods {
        &self.features.woods
    }

    pub(super) fn do_lease_fields(&mut self, crops: Crops) {
        self.features.fields.plant(crops);
    }

    pub(super) fn do_water_fields(&mut self, are_watered: bool) {
        self.features.fields.water(are_watered);
    }

    pub(super) fn do_cut_woods(&mut self, cutting: Cutting) {
        self.features.woods.cut_by(cutting);
    }

    /// Land without streets, zones and buildings. Forests are no fields.
    pub fn empty_land(&self) -> EmptyLand {
        let terrain = self.world.terrain();
        let (roads, zones) = (self.roads.cells(), self.zones.cells());
        let mut land = EmptyLand::default();
        for (cell, &vegetation) in terrain.vegetation.iter().enumerate() {
            let is_forest = vegetation == Vegetation::Forest as u8;
            let soil = SoilClass::from_code(terrain.soil[cell]).map_or(0.0, worth);
            let is_field = !is_forest && soil > 0.0 && terrain.buildable[cell] == 1;
            let is_empty = (is_forest || is_field)
                && roads[cell].is_none()
                && zones[cell].is_none()
                && !self.is_occupied(cell);
            if !is_empty {
                continue;
            }
            if is_forest {
                land.forest += 1;
            } else {
                land.fields += soil;
            }
        }
        land
    }

    /// The month of farmers and of those who cut wood. They pay at once.
    pub(super) fn work_the_land(&mut self) {
        let (fields, woods) = (self.fields(), self.woods());
        let is_used = fields.crops() != Crops::None || woods.cutting() != Cutting::None;
        // Nobody has to count the cells of a city that uses none.
        let land = if is_used {
            self.empty_land()
        } else {
            EmptyLand::default()
        };
        let dryness = self.dryness();
        let asks_for_water = fields.crops() != Crops::None && fields.are_watered();
        let has_spare_water = dryness > 0.0 && asks_for_water && {
            let water = self.water_outlook(None);
            water.makes > water.needs
        };
        let month = FieldMonth {
            area: land.fields,
            season: season_at(self.tick),
            dryness,
            has_spare_water,
        };
        let leases = self.features.fields.pass(month);
        let timber = self.features.woods.pass(land.forest);
        for (income, reason) in [(leases, LEASES), (timber, TIMBER)] {
            if income > 0.0 {
                self.treasury.credit(income, reason.to_owned());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::city::CityError;
    use crate::fields::POOREST;
    use crate::woods::FEWEST;
    use crate::zones::Zoning;

    fn save(city: &City) -> Vec<u8> {
        serde_json::to_vec(&city.saved()).unwrap()
    }

    fn pass(city: &mut City, ticks: u64) {
        for _ in 0..ticks {
            city.step().unwrap();
        }
    }

    fn paid(city: &City, reason: &str) -> f64 {
        let postings = city.treasury.postings().iter();
        let paid = postings.filter(|it| it.reason == reason);
        paid.map(|it| it.amount).sum()
    }

    #[test]
    fn farmers_pay_the_city_until_someone_builds_there() {
        let mut city = City::living().ok().unwrap();
        let land = city.empty_land();
        assert!(land.fields > 0.0);
        city.lease_fields(Crops::Rotation);
        pass(&mut city, 600);
        let leases = paid(&city, LEASES);
        assert!(leases > 0.0);
        assert!(leases <= land.fields * crate::fields::LEASE * 12.0 * 1.01);
        assert!(city.treasury.audit().mistakes() == 0);
        let lots = Zoning::Residential;
        let cells = city.world.terrain().buildable.len();
        for cell in 0..cells {
            if city.roads.cells()[cell].is_none() {
                city.zones.paint(cell, lots);
            }
        }
        assert_eq!(city.empty_land(), EmptyLand::default());
    }

    #[test]
    fn cut_forests_bring_money_and_draw_fewer_visitors() {
        let mut city = City::living().ok().unwrap();
        let usual = city.interest();
        let forest = city.empty_land().forest;
        city.cut_woods(Cutting::Heavy);
        pass(&mut city, 200);
        if forest > 0 {
            assert!(paid(&city, TIMBER) > 0.0);
            assert!(city.woods().stock() < 1.0);
            assert!(city.interest().woods < usual.woods);
        } else {
            assert_eq!(paid(&city, TIMBER), 0.0);
        }
        assert_eq!(usual.woods, 1.0);
    }

    #[test]
    fn a_loaded_city_goes_on_in_the_same_way() {
        let mut city = City::living().ok().unwrap();
        let text = String::from_utf8(save(&city)).unwrap();
        assert!(!text.contains("\"fields\"") && !text.contains("\"woods\""));
        city.lease_fields(Crops::Grain);
        city.water_fields(true);
        city.cut_woods(Cutting::Careful);
        pass(&mut city, 130);
        let mut loaded = City::load(&save(&city)).unwrap();
        pass(&mut city, 200);
        pass(&mut loaded, 200);
        assert_eq!(save(&loaded), save(&city));
        assert!(city.fields().fertility() < 1.0);
    }

    #[test]
    fn soil_and_forests_that_cannot_be_are_refused() {
        let saved = serde_json::to_value(City::living().ok().unwrap().saved()).unwrap();
        let load = |name: &str, value: serde_json::Value| {
            let mut saved = saved.clone();
            saved[name] = value;
            City::load(saved.to_string().as_bytes()).err()
        };
        let fields = |fertility: f64, earned: f64| serde_json::json!({ "crops": "grain", "fertility": fertility, "earned": earned });
        let woods = |stock: f64| serde_json::json!({ "cutting": "heavy", "stock": stock });
        assert_eq!(load("fields", fields(POOREST, 3.0)), None);
        assert_eq!(load("woods", woods(FEWEST)), None);
        for bad in [fields(1.1, 0.0), fields(0.1, 0.0), fields(1.0, -1.0)] {
            assert_eq!(load("fields", bad), Some(CityError::Damaged("fields")));
        }
        for stock in [0.0, 1.1] {
            assert_eq!(
                load("woods", woods(stock)),
                Some(CityError::Damaged("woods"))
            );
        }
    }
}
