//! A building code that makes new buildings withstand floods and earthquakes better.

use super::City;
use super::flood_insurance::is_insured;
use crate::reconstruction::STRICT_COST;

impl City {
    /// Requires stronger new buildings from now on, or no longer.
    pub(super) fn do_require_strong_buildings(&mut self, is_strict: bool) {
        let since = is_strict.then_some(self.tick);
        self.reconstruction.require(since);
    }

    /// How much more it costs to build than without the code, as a factor.
    pub(super) fn code_cost(&self) -> f64 {
        if self.reconstruction.strict_since().is_some() {
            1.0 + STRICT_COST
        } else {
            1.0
        }
    }

    /// Notes the buildings that opened and were planned since the code holds. Their owners
    /// paid for it.
    pub(super) fn check_new_buildings(&mut self) {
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
    use crate::city::CityError;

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
