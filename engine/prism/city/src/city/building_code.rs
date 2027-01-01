//! A building code that makes new buildings withstand floods and earthquakes better.

use prism_domain::buildings::LotBuildingStatus;

use super::City;
use super::flood_insurance::is_insured;
use crate::reconstruction::STRICT_COST;

impl City {
    /// Requires stronger new buildings from now on, or no longer.
    pub(super) fn do_require_strong_buildings(&mut self, is_strict: bool) {
        let since = is_strict.then_some(self.tick);
        self.reconstruction.require(since);
    }

    /// How much more it costs to build in a cell than without the code, as a factor.
    pub(super) fn code_cost(&self, cell: usize) -> f64 {
        if self.reconstruction.strict_since().is_some()
            || self.areas.rules_at(cell).strong_buildings
        {
            1.0 + STRICT_COST
        } else {
            1.0
        }
    }

    /// What was begun where a policy area has the code is stronger once it opens, also if the
    /// area has other rules by then.
    fn finish_strong_sites(&mut self) {
        if !self.reconstruction.has_strong_sites() {
            return;
        }
        let on_lots = self.buildings.on_lots();
        let is_done = |cell: &usize| {
            let building = on_lots.get(cell);
            building.is_none_or(|it| it.status != LotBuildingStatus::Construction)
        };
        let done = self.reconstruction.finish_sites(is_done);
        for cell in done {
            if self.buildings.on_lots().contains_key(&cell) {
                let name = self.building_name(cell);
                self.reconstruction.note_strong(&name);
            }
        }
    }

    /// Notes the buildings that opened and were planned since the code holds. Their owners
    /// paid for it.
    pub(super) fn check_new_buildings(&mut self) {
        self.finish_strong_sites();
        let Some(since) = self.reconstruction.strict_since() else {
            return;
        };
        self.settle_buildings();
        for building in self.buildings.standing().iter() {
            if is_insured(building) && building.entitlement.approval_tick >= since {
                self.reconstruction.note_strong(&building.id);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::areas::AreaRules;
    use crate::city::CityError;
    use crate::roads::RoadKind;
    use crate::utilities::UtilityKind;
    use crate::zones::Zoning;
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

    fn cost(city: &City) -> f64 {
        let mut places = city.plots.in_order().iter();
        let lot = places
            .find_map(|&it| city.plots.lots_of(it).first())
            .unwrap();
        let leisure = city.leisure();
        city.lot_conditions(lot, 0.8, &leisure)
            .construction_cost_index
    }

    #[test]
    fn it_costs_more_to_build() {
        let mut city = City::living().ok().unwrap();
        let before = cost(&city);
        city.require_strong_buildings(true);
        assert!((cost(&city) / before - 1.03).abs() < 1e-12);
        city.require_strong_buildings(false);
        assert_eq!(cost(&city), before);
    }

    #[test]
    fn a_policy_area_can_have_the_code_alone() {
        let mut city = City::living().ok().unwrap();
        let before = cost(&city);
        let lot = city.plots.lots_of(city.plots.in_order()[0])[0].cell;
        let first = city.plots.in_order().iter();
        let lots = first
            .flat_map(|&it| city.plots.lots_of(it))
            .collect::<Vec<_>>();
        let other = lots.iter().find(|it| it.cell != lot).unwrap().cell;
        let area = city.draw_area(None, &[lot]).unwrap();
        let rules = AreaRules {
            strong_buildings: true,
            ..AreaRules::default()
        };
        city.set_area_rules(area, rules).unwrap();
        assert!((cost(&city) / before - 1.03).abs() < 1e-12);
        assert_eq!(city.code_cost(other), 1.0);
        // Both rules together cost no more than one.
        city.require_strong_buildings(true);
        assert!((cost(&city) / before - 1.03).abs() < 1e-12);
    }

    /// A new town on a plain, where developers start at once.
    fn growing() -> City {
        let world = World::generate(6060, 40, 24, 30.0, Preset::Plain).unwrap();
        let mut city = City::found(&world, 2e6).ok().unwrap();
        let road: Vec<_> = (0..40).map(|x| (f64::from(x), 12.0)).collect();
        city.build_road(&road, RoadKind::Collector).unwrap();
        let homes: Vec<_> = (4..15).map(|x| (f64::from(x), 11.0)).collect();
        assert_eq!(city.paint_zone(&homes, Zoning::Residential), Ok(11));
        for (x, kind) in [(20.0, UtilityKind::Power), (24.0, UtilityKind::Water)] {
            city.place_utility(kind, x, 13.0).unwrap();
        }
        city
    }

    #[test]
    fn what_begins_in_such_an_area_is_stronger_once_it_opens() {
        let mut city = growing();
        let all: Vec<_> = (0..city.world.terrain().elevation.len()).collect();
        let area = city.draw_area(None, &all).unwrap();
        let strong = AreaRules {
            strong_buildings: true,
            ..AreaRules::default()
        };
        city.set_area_rules(area, strong).unwrap();
        while !city.reconstruction.has_strong_sites() {
            city.step().unwrap();
            assert!(city.tick < 3_000, "nobody builds");
        }
        let old = city.reconstruction().strengthened();
        // The rule ends, but not for those who paid for it.
        city.remove_area(area).unwrap();
        let mut loaded = City::load(&save(&city)).unwrap();
        while city.reconstruction.has_strong_sites() {
            city.step().unwrap();
            loaded.step().unwrap();
            assert!(city.tick < 6_000, "it never opens");
        }
        assert!(city.reconstruction().strengthened() > old);
        assert_eq!(save(&city), save(&loaded));
        pass(&mut city, 100);
        let mut bad = serde_json::to_value(city.saved()).unwrap();
        bad["reconstruction"]["strongSites"] = serde_json::json!([0]);
        let refused = City::load(bad.to_string().as_bytes());
        assert_eq!(refused.err(), Some(CityError::Damaged("reconstruction")));
    }

    #[test]
    fn only_buildings_planned_since_then_are_stronger() {
        let mut city = City::living().ok().unwrap();
        pass(&mut city, 60);
        city.require_strong_buildings(true);
        city.check_new_buildings();
        assert_eq!(city.reconstruction().strengthened(), 0);
        let old = city.buildings.standing()[0].id.clone();
        let new = city.buildings.standing()[1].id.clone();
        city.buildings.edit(1).entitlement.approval_tick = city.tick;
        city.check_new_buildings();
        assert!(city.reconstruction().has_strengthened(&new));
        assert!(!city.reconstruction().has_strengthened(&old));
        // The owner paid, not the city.
        assert_eq!(city.reconstruction.settle(), 0.0);
        let weakness = |at: usize| city.flood_weakness(&city.buildings.standing()[at]);
        assert!(weakness(1) < weakness(0));
        city.require_strong_buildings(false);
        assert!(city.reconstruction().has_strengthened(&new));
    }

    #[test]
    fn a_loaded_city_goes_on_in_the_same_way() {
        let mut city = City::living().ok().unwrap();
        city.require_strong_buildings(true);
        pass(&mut city, 130);
        let mut loaded = City::load(&save(&city)).unwrap();
        assert_eq!(loaded.reconstruction(), city.reconstruction());
        pass(&mut city, 200);
        pass(&mut loaded, 200);
        assert_eq!(save(&loaded), save(&city));
        let mut bad = serde_json::to_value(city.saved()).unwrap();
        bad["reconstruction"]["strictSince"] = serde_json::json!(city.tick + 1);
        let refused = City::load(bad.to_string().as_bytes());
        assert_eq!(refused.err(), Some(CityError::Damaged("reconstruction")));
    }
}
