//! Deep wells at the water plants of a city.

use super::City;
use super::features::InCity;
use crate::groundwater::{Groundwater, Plants};
use crate::utilities::UtilityKind;

impl InCity for Groundwater {
    fn read(&self, city: &City) -> Plants {
        Plants {
            count: city.water_plants(),
            site_units: if self.site_rated() {
                city.site_well_outlook()
            } else {
                0
            },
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
        if self.groundwater().site_rated() {
            self.water_plan = None;
        }
    }

    /// Use the optional local depth-based well rating; no change to ordinary wells.
    pub(super) fn do_rate_well_sites(&mut self, enabled: bool) {
        if self.groundwater().site_rated() != enabled {
            self.features.groundwater.rate_sites(enabled);
            self.water_plan = None;
        }
    }

    /// Eligible clean deep-well output for the current regional level and terrain.
    /// Also a quote before drilling; only actual installed, connected, working plants count.
    pub fn site_well_outlook(&self) -> u64 {
        let base = self.groundwater().units();
        self.utilities
            .of_kind(UtilityKind::Water)
            .into_iter()
            .filter(|plant| {
                !plant.health.is_broken() && !self.road_groups.beside(plant.cell).is_empty()
            })
            .map(|plant| {
                crate::groundwater::rated_site_units(
                    base,
                    self.world.terrain().groundwater_depth[plant.cell],
                    self.soil.clean(plant.cell),
                )
            })
            .sum()
    }

    pub fn water_plants(&self) -> usize {
        self.utilities.of_kind(UtilityKind::Water).len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::city::CityError;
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
                site_units: 0,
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
                site_units: 0,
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
    #[test]
    fn site_rated_wells_change_actual_local_output_and_regional_draw() {
        use prism_domain::world::{raster::TerrainRaster, types::SurfaceWaterClass};
        let raster = TerrainRaster {
            seed: 42,
            width: 24,
            height: 16,
            meters_per_cell: 30.0,
            elevation: vec![100.0; 24 * 16],
            water: vec![SurfaceWaterClass::None; 24 * 16],
        };
        let world = World::import(&raster).unwrap();
        let grid = world.terrain().grid;
        let depth = |x, y| world.terrain().groundwater_depth[y * grid.width + x];
        let shallow = (3..13)
            .flat_map(|y| (3..11).map(move |x| (x, y)))
            .find(|&(x, y)| depth(x, y) <= 3.0)
            .expect("real generated shallow site");
        let deep = (3..13)
            .flat_map(|y| (13..21).map(move |x| (x, y)))
            .find(|&(x, y)| depth(x, y) >= 7.0)
            .expect("real generated deeper site");
        let mut city = City::found_on_import(&raster).unwrap();
        for (x, y) in [shallow, deep] {
            let (x, y) = (x as f64, y as f64);
            city.build_road(&[(x, y - 1.0)], RoadKind::Local).unwrap();
            city.place_utility(UtilityKind::Water, x, y).unwrap();
        }
        let names: Vec<_> = city
            .utilities()
            .of_kind(UtilityKind::Water)
            .into_iter()
            .map(|plant| (plant.id.clone(), plant.cell))
            .collect();
        assert_eq!(names.len(), 2);
        city.drill_wells(true);
        pass(&mut city, 10);
        let uniform = city.water_outlook(None);
        let reading = |city: &City, cell| {
            let id = &names.iter().find(|(_, at)| *at == cell).unwrap().0;
            city.plant(id).unwrap().water.unwrap().1.well_units
        };
        let site = |(x, y)| y * grid.width + x;
        assert_eq!(reading(&city, site(shallow)), 60);
        assert_eq!(reading(&city, site(deep)), 60);
        city.rate_well_sites(true);
        assert!(city.groundwater().site_rated());
        let rated = city.water_outlook(None);
        pass(&mut city, 10);
        let shallow_units = reading(&city, site(shallow));
        let deep_units = reading(&city, site(deep));
        assert_eq!(shallow_units, 60);
        let expected_deep = prism_world::js_math::round(
            60.0 * (1.0 - (depth(deep.0, deep.1) - 3.0).clamp(0.0, 9.0) / 18.0),
        ) as u64;
        assert_eq!(deep_units, expected_deep);
        assert!(deep_units > 0 && deep_units < shallow_units);
        let units = shallow_units + deep_units;
        assert_eq!(rated.makes, uniform.makes - (120 - units));
        assert_eq!(rated.needs, uniform.needs);
        assert_eq!(city.dryness(), 0.0);
        let initial = city.groundwater().level();
        assert_eq!(city.pass_month_of::<Groundwater>(), 2.0 * PRICE);
        let expected = initial + 0.01 - 0.01 * units as f64 / 60.0;
        assert!((city.groundwater().level() - expected).abs() < 1e-12);
        city.rate_well_sites(false);
        assert!(!city.groundwater().site_rated());
        assert_eq!(city.water_outlook(None), uniform);
    }

    #[test]
    fn site_rated_wells_save_round_trip_and_refuse_invalid_policy() {
        let mut city = City::living().ok().unwrap();
        let saved = |city: &City| serde_json::to_value(city.saved()).unwrap();
        city.drill_wells(true);
        assert!(saved(&city)["groundwater"].get("siteRated").is_none());
        city.rate_well_sites(true);
        assert_eq!(saved(&city)["groundwater"]["siteRated"], true);
        let mut loaded = City::load(&save(&city)).unwrap();
        assert!(loaded.groundwater().site_rated());
        assert_eq!(saved(&city), saved(&loaded));
        pass(&mut city, 60);
        pass(&mut loaded, 60);
        assert_eq!(saved(&city), saved(&loaded));
        let mut bad = saved(&city);
        bad["groundwater"]["siteRated"] = 1.into();
        assert!(City::load(bad.to_string().as_bytes()).is_err());
        city.rate_well_sites(false);
        assert!(saved(&city)["groundwater"].get("siteRated").is_none());
    }
}
