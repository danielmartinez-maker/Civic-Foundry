//! What can be in the city, and mods that bring more.

use prism_domain::buildings::Building;
use prism_domain::mods::ModFile;

use super::City;
use crate::building_types::Typology;
use crate::definitions::{Definitions, ModError};

impl City {
    pub fn definitions(&self) -> &'static Definitions {
        self.definitions
    }

    /// Adds what a mod has. It stays for as long as the city, as buildings of it can stand
    /// anywhere.
    pub(super) fn do_add_mod(&mut self, file: &ModFile) -> Result<(), ModError> {
        self.definitions = self.definitions.with(file.clone())?;
        self.economy.follow_definitions(self.definitions);
        Ok(())
    }

    pub(super) fn typology_of(&self, building: &Building) -> Option<&'static Typology> {
        self.definitions.typology(&building.typology_id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::city::CityError;
    use crate::definitions::{EXAMPLE, read};
    use crate::economy::firms::Firm;
    use crate::zones::Zoning;

    fn example() -> ModFile {
        read(EXAMPLE.as_bytes()).unwrap()
    }

    /// A town where homes have just been torn down, so that new ones come.
    fn growing() -> City {
        let mut city = City::living().ok().unwrap();
        city.treasury.credit(1e7, "test".into());
        let width = city.world.terrain().grid.width;
        let cells: Vec<_> = city.buildings().on_lots().keys().copied().collect();
        for cell in cells {
            let zone = city.zones().cells()[cell].unwrap();
            if zone == Zoning::Residential {
                city.tear_down(cell).unwrap();
                let place = ((cell % width) as f64, (cell / width) as f64);
                city.paint_zone(&[place], zone).unwrap();
            }
        }
        city
    }

    fn buildings_of(city: &City, id: &str) -> usize {
        let all = city.buildings().on_lots().values();
        all.filter(|it| it.definition.id == id).count()
    }

    #[test]
    fn new_building_definition_loads_without_code_change() {
        let mut city = growing();
        city.add_mod(&example()).unwrap();
        for _ in 0..100 {
            city.step().unwrap();
        }
        assert!(buildings_of(&city, "garden_city_terrace") > 0);
        let mut loaded = City::load(&city.save_file().unwrap()).ok().unwrap();
        assert_eq!(loaded.definitions().mods(), [example()]);
        for _ in 0..600 {
            city.step().unwrap();
            loaded.step().unwrap();
        }
        assert!(city.save_file().unwrap() == loaded.save_file().unwrap());
    }

    /// A town where no firm has opened yet.
    fn trading() -> City {
        let mut city = City::living().ok().unwrap();
        city.add_mod(&example()).unwrap();
        city
    }

    #[test]
    fn founders_choose_trades_of_mods_too() {
        let mut city = trading();
        for _ in 0..300 {
            city.step().unwrap();
        }
        for id in [
            "garden_city_nursery",
            "garden_city_florist",
            "retail_local",
            "light_manufacturing",
        ] {
            let mut firms = city.economy().firms();
            assert!(firms.any(|it| it.trade().id == id), "nobody chose {id}");
        }
    }

    #[test]
    fn mods_bring_goods_that_firms_make_and_sell() {
        let mut city = City::living().ok().unwrap();
        for _ in 0..300 {
            city.step().unwrap();
        }
        city.add_mod(&example()).unwrap();
        // Two firms that have workers already take up something new.
        city.economy.take_up("garden_city_nursery");
        city.economy.take_up("garden_city_florist");
        let rules = city.definitions().policies().last().unwrap().rules;
        let area = city.draw_area(None, &[40, 41]).unwrap();
        city.set_area_rules(area, rules).unwrap();
        let flowers = city.definitions().goods().find("garden_city_flowers");
        let flowers = flowers.unwrap();
        let has = |city: &City, id: &str, is_so: fn(&Firm) -> bool| {
            let mut firms = city.economy().firms();
            firms.any(|it| it.is_open() && it.trade().id == id && is_so(it))
        };
        let earns = |it: &Firm| it.account.as_ref().is_some_and(|it| it.last.revenue > 0);
        let (mut is_grown, mut is_sold) = (false, false);
        for _ in 0..1_500 {
            city.step().unwrap();
            is_grown |= has(&city, "garden_city_nursery", earns);
            is_sold |= has(&city, "garden_city_florist", earns);
        }
        assert!(is_grown, "no nursery has sold anything");
        assert!(is_sold, "no florist has sold anything");
        let held = |city: &City| -> f64 {
            let firms = city.economy().firms();
            firms.map(|it| it.stocks.get(flowers).on_hand).sum()
        };
        assert!(held(&city) > 0.0);

        let mut loaded = City::load(&city.save_file().unwrap()).ok().unwrap();
        assert_eq!(held(&loaded), held(&city));
        for _ in 0..600 {
            city.step().unwrap();
            loaded.step().unwrap();
        }
        assert!(city.save_file().unwrap() == loaded.save_file().unwrap());
    }

    #[test]
    fn saves_with_goods_or_trades_that_nobody_knows_are_refused() {
        let mut city = trading();
        for _ in 0..600 {
            city.step().unwrap();
        }
        let refused = |list: &str| {
            let mut save = serde_json::to_value(city.saved()).unwrap();
            // The buildings stay known.
            save["mods"][0][list] = serde_json::json!([]);
            if list == "goods" {
                save["mods"][0]["trades"] = serde_json::json!([]);
            }
            City::load(save.to_string().as_bytes()).err()
        };
        assert_eq!(refused("trades"), Some(CityError::Damaged("economy")));
        assert_eq!(refused("goods"), Some(CityError::Damaged("economy")));
    }

    #[test]
    fn cities_without_mods_do_not_mention_them() {
        let mut city = City::living().ok().unwrap();
        let save = |city: &City| serde_json::to_value(city.saved()).unwrap();
        assert!(save(&city).get("mods").is_none());
        city.add_mod(&example()).unwrap();
        assert_eq!(save(&city)["mods"][0]["id"], "garden_city");
        let known = ModError::Known("garden_city".into());
        assert_eq!(city.add_mod(&example()), Err(known));
    }

    #[test]
    fn save_with_unknown_definition_names_the_missing_definition() {
        let mut save = serde_json::to_value(growing_with_terrace().saved()).unwrap();
        save.as_object_mut().unwrap().remove("mods");
        let result = City::load(save.to_string().as_bytes());
        let missing = CityError::UnknownBuilding("garden_city_terrace".into());
        assert_eq!(result.err(), Some(missing));
    }

    fn growing_with_terrace() -> City {
        let mut city = growing();
        city.add_mod(&example()).unwrap();
        for _ in 0..100 {
            city.step().unwrap();
        }
        city
    }

    #[test]
    fn cities_with_broken_mods_are_refused() {
        let mut city = City::living().ok().unwrap();
        city.add_mod(&example()).unwrap();
        let mut save = serde_json::to_value(city.saved()).unwrap();
        save["mods"][0]["buildings"][0]["residentCapacity"] = 0.into();
        let result = City::load(save.to_string().as_bytes());
        assert!(matches!(
            result.err(),
            Some(CityError::Mods(ModError::Wrong {
                field: "residentCapacity",
                ..
            }))
        ));
    }
}
