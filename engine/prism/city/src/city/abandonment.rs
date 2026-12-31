//! When owners give up a building, and when somebody takes it over.

use prism_domain::buildings::{Building, BuildingStatus, Use};
use prism_world::js_math::min;

use super::City;
use crate::building_types::Typology;
use crate::projects::TICKS_PER_YEAR;

/// How long owners wait for somebody to move in.
const PATIENCE: f64 = 2.0 * TICKS_PER_YEAR;
/// Owners keep buildings that are in less trouble, from 0 to 100.
const HOPELESS: f64 = 40.0;
/// Buildings that get less of their power or water are in the dark.
pub(super) const DARK: f64 = 0.5;
/// What is left of the price after each year in which nobody wants the building.
const PRICE_LEFT: f64 = 0.8;
/// The price stops falling after so many years.
const LONGEST_FALL: f64 = 15.0;

/// Whether the owner no longer looks after a building.
pub fn is_abandoned(building: &Building) -> bool {
    building.status == BuildingStatus::Abandoned
}

/// Whether nothing keeps the owner of an unused building any longer.
pub(super) fn is_hopeless(building: &Building) -> bool {
    let state = &building.lifecycle;
    state.vacancy_duration_ticks >= PATIENCE && state.distress_score >= HOPELESS
}

/// The share of what an abandoned building is worth that its owner asks for.
pub(super) fn price_left(building: &Building) -> f64 {
    let waited = building.lifecycle.vacancy_duration_ticks - PATIENCE;
    let years = (waited / TICKS_PER_YEAR).max(0.0);
    prism_domain::math::pow(PRICE_LEFT, min(years, LONGEST_FALL))
}

impl City {
    /// Whether more people or firms look for buildings of this kind than there are.
    pub(super) fn are_wanted(&self, typology: &Typology) -> bool {
        let demand = &self.conditions.demand;
        let demand = match typology.primary_use {
            Use::Residential => demand.residential,
            Use::HeavyIndustrial | Use::LightIndustrial | Use::Logistics => demand.industrial,
            Use::Civic | Use::Hospitality | Use::Office | Use::Retail => demand.commercial,
        };
        demand > 0.0
    }

    /// The cells of all abandoned buildings, in order.
    pub fn abandoned(&self) -> Vec<usize> {
        if !self.buildings.standing().iter().any(is_abandoned) {
            return Vec::new();
        }
        let by_cell = self.buildings.by_cell();
        let abandoned = by_cell.into_iter();
        abandoned
            .filter(|&(_, position)| is_abandoned(&self.buildings.standing()[position]))
            .map(|(cell, _)| cell)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::utilities::UtilityKind;
    use crate::zones::ZoneKind;

    /// A town with a shop where no firm is, that the owner waited for so long.
    fn with_empty_shop(years: f64) -> (City, usize) {
        let mut city = City::living().ok().unwrap();
        for _ in 0..60 {
            city.step().unwrap();
        }
        let is_open = |cell| {
            let mut firms = city.economy().firms();
            firms.any(|it| it.cell == cell && it.is_open())
        };
        let shops = city.buildings().on_lots().iter();
        let mut shops = shops.filter(|it| it.1.definition.zone == ZoneKind::Commercial);
        let cell = *shops.find(|it| !is_open(*it.0)).unwrap().0;
        let position = position_of(&city, cell);
        let lifecycle = &mut city.buildings.standing_mut()[position].lifecycle;
        lifecycle.vacancy_duration_ticks = years * TICKS_PER_YEAR;
        lifecycle.distress_score = 70.0;
        lifecycle.condition = 30.0;
        lifecycle.structural_condition = 30.0;
        lifecycle.systems_condition = 30.0;
        lifecycle.exterior_condition = 30.0;
        (city, cell)
    }

    fn position_of(city: &City, cell: usize) -> usize {
        city.buildings().by_cell()[&cell]
    }

    fn market(city: &mut City, demand: f64) {
        city.conditions.demand.commercial = demand;
        let tick = city.tick;
        city.run_land_market(tick, 0.5).unwrap();
    }

    #[test]
    fn a_neglected_building_is_abandoned_and_used_again_when_it_is_cheap() {
        let (mut city, cell) = with_empty_shop(3.0);
        market(&mut city, -0.5);
        assert_eq!(city.abandoned(), [cell]);
        assert_eq!(city.renewal().given_up, 1);
        // No firm opens there.
        let mut later = city.clone();
        let position = position_of(&later, cell);
        let mut settled = false;
        while later.tick < 260 {
            // Somebody could buy it in the land market before the firms look for places.
            if later.tick == 241 {
                later.buildings.standing_mut()[position].status = BuildingStatus::Abandoned;
                settled = true;
            }
            later.step().unwrap();
        }
        assert!(settled && later.abandoned() == [cell]);
        let mut firms = later.economy().firms();
        assert!(!firms.any(|it| it.cell == cell && it.is_open()));
        // Nobody buys it as long as there are enough shops.
        market(&mut city, -0.5);
        assert_eq!(city.abandoned(), [cell]);

        // Later it costs little, and firms look for shops.
        let position = position_of(&city, cell);
        let old = &mut city.buildings.standing_mut()[position].lifecycle;
        old.vacancy_duration_ticks = 12.0 * TICKS_PER_YEAR;
        market(&mut city, 0.8);
        assert!(city.abandoned().is_empty());
        assert_eq!(city.renewal().taken_over, 1);
        city.advance_renovations(city.tick + 200);
        let building = &city.buildings().standing()[position];
        assert_eq!(building.status, BuildingStatus::Occupied);
        assert!(building.lifecycle.condition >= 68.0);
    }

    #[test]
    fn owners_keep_what_somebody_wants_or_what_is_not_empty_for_long() {
        let (mut wanted, _) = with_empty_shop(3.0);
        market(&mut wanted, 0.5);
        assert!(wanted.abandoned().is_empty());
        let (mut patient, _) = with_empty_shop(1.0);
        market(&mut patient, -0.5);
        assert!(patient.abandoned().is_empty());
    }

    #[test]
    fn nobody_looks_after_abandoned_buildings() {
        let (mut city, cell) = with_empty_shop(3.0);
        let mut kept = city.clone();
        market(&mut city, -0.5);
        let state = |city: &City| {
            let position = position_of(city, cell);
            city.buildings().standing()[position].lifecycle.clone()
        };
        for it in [&mut city, &mut kept] {
            let tick = it.tick;
            it.age_buildings(tick).unwrap();
        }
        assert!(state(&city).condition < state(&kept).condition);
    }

    #[test]
    fn saves_keep_abandoned_buildings() {
        let (mut city, cell) = with_empty_shop(3.0);
        market(&mut city, -0.5);
        let saved = serde_json::to_vec(&city.saved()).unwrap();
        let mut loaded = City::load(&saved).unwrap();
        assert_eq!(loaded.abandoned(), [cell]);
        for _ in 0..300 {
            city.step().unwrap();
            loaded.step().unwrap();
        }
        let texts = [&city, &loaded].map(|it| serde_json::to_string(&it.saved()).unwrap());
        assert!(texts[0] == texts[1]);
    }

    #[test]
    fn long_blackouts_empty_buildings_until_owners_give_them_up() {
        let mut lit = City::living().ok().unwrap();
        for _ in 0..50 {
            lit.step().unwrap();
        }
        // The same city, but no crew ever repairs its power stations.
        let mut dark = lit.clone();
        for station in dark.utilities.of_kind_mut(UtilityKind::Power) {
            station.health.repaired_tick = Some(1_000_000);
        }
        let years = |city: &mut City, years: u64| {
            for _ in 0..250 * years {
                city.step().unwrap();
            }
        };
        years(&mut dark, 8);
        years(&mut lit, 8);
        assert!(dark.population() < lit.population() / 2.0);
        let worn = |city: &City| {
            let all = city.buildings().standing().iter();
            all.map(|it| it.lifecycle.systems_condition).sum::<f64>()
        };
        assert!(worn(&dark) < worn(&lit));
        assert!(dark.abandoned().len() > lit.abandoned().len() + 5);
    }
}
