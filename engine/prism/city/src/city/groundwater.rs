//! Deep wells at the water plants of a city.

use super::features::InCity;
use super::{City, CityError};
use crate::groundwater::{Groundwater, Plants};
use crate::utilities::UtilityKind;

impl InCity for Groundwater {
    const REFUSED: CityError = CityError::Damaged("groundwater");

    fn read(&self, city: &City) -> Plants {
        Plants {
            count: city.water_plants(),
            dryness: city.dryness(),
        }
    }
}

impl City {
    pub fn groundwater(&self) -> &Groundwater {
        &self.features.groundwater
    }

    /// Pumps ground water at all water plants from now on, or no longer.
    pub(super) fn do_drill_wells(&mut self, has_wells: bool) {
        self.features.groundwater.drill(has_wells);
    }

    pub fn water_plants(&self) -> usize {
        self.utilities.of_kind(UtilityKind::Water).len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::features::Feature;
    use crate::groundwater::PRICE;
    use crate::roads::RoadKind;
    use prism_world::terrain_generator::Preset;
    use prism_world::world::World;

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
        assert_eq!(city.pass_month_of::<Groundwater>(), PRICE * plants as f64);
        for _ in 0..200 {
            city.features.groundwater.pass_month(Plants {
                count: 5,
                dryness: 0.5,
            });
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
            city.features.groundwater.pass_month(Plants {
                count: 4,
                dryness: 0.0,
            });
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
        assert_eq!(refused.err(), Some(CityError::Damaged("groundwater")));
    }

    #[test]
    fn wells_do_not_count_as_water_of_a_lake() {
        let mut shared = 0;
        for seed in 0..12 {
            let preset = Preset::RiverValley;
            let world = World::generate(seed, 48, 36, 30.0, preset).ok().unwrap();
            let mut city = City::found(&world, 5e7).ok().unwrap();
            for y in (3..33).step_by(3) {
                for x in 3..44 {
                    let ends = [
                        (f64::from(x), f64::from(y)),
                        (f64::from(x + 1), f64::from(y)),
                    ];
                    // Water and slopes refuse roads.
                    let _ = city.build_road(&ends, RoadKind::Local);
                    let _ = city.place_utility(UtilityKind::Water, f64::from(x), f64::from(y + 1));
                }
            }
            city.drill_wells(true);
            pass(&mut city, 20);
            let names: Vec<_> = city
                .utilities
                .list()
                .iter()
                .map(|it| it.id.clone())
                .collect();
            for share in names.iter().filter_map(|it| city.source_share(it)) {
                assert!(share.used_units <= share.yield_units, "{seed} {share:?}");
                assert!(
                    share.available_units <= share.yield_units,
                    "{seed} {share:?}"
                );
                shared += usize::from(share.pumps > 1);
            }
        }
        assert!(shared > 0, "no plants share a lake or river");
    }
}
