//! What droughts do to the water of the city, and saving water.

use super::City;
use crate::droughts::Drought;
use crate::water::{self, Sources};

/// Units of water in a pass.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WaterOutlook {
    /// What the plants of now make, without what they hold.
    pub makes: u64,
    /// What the buildings of now use.
    pub needs: u64,
}

impl City {
    pub fn drought(&self) -> Option<Drought> {
        Drought::at(self.fate(), self.tick)
    }

    /// The one that people know will come.
    pub fn coming_drought(&self) -> Option<Drought> {
        Drought::coming(self.fate(), self.tick)
    }

    /// From 0 for a usual year to 1 for the worst drought.
    pub fn dryness(&self) -> f64 {
        self.drought().map_or(0.0, |it| it.dryness)
    }

    /// Where plants get water if it is as dry as that.
    pub(super) fn sources(&self, dryness: f64) -> Sources<'_> {
        let sources = Sources::of(&self.world, dryness)
            .with_soil(&self.soil)
            .with_drought_reserve(self.drought_source_reserve);
        if self.groundwater().has_wells() {
            sources
                .with_wells(self.groundwater().units())
                .with_site_rated_wells(self.groundwater().site_rated())
        } else {
            sources
        }
    }

    /// Whether everyone has to save water.
    pub fn is_saving_water(&self) -> bool {
        self.is_saving_water
    }

    pub(super) fn do_save_water(&mut self, saves: bool) {
        self.is_saving_water = saves;
    }

    /// Whether mapped surface sources retain a reserve in droughts.
    pub fn is_reserving_drought_sources(&self) -> bool {
        self.drought_source_reserve
    }

    pub(super) fn do_reserve_drought_sources(&mut self, reserve: bool) {
        self.drought_source_reserve = reserve;
    }

    /// The water of now, or how it would be if it were as dry as that.
    pub fn water_outlook(&self, dryness: Option<f64>) -> WaterOutlook {
        let dryness = dryness.unwrap_or_else(|| self.dryness());
        let consumers = self.consumers();
        let sources = self.sources(dryness);
        let pass = water::plan(
            &self.utilities,
            (&self.roads, &self.road_groups),
            &sources,
            &consumers,
            &mut self.last_water.clone(),
        );
        WaterOutlook {
            makes: pass.production_units,
            needs: consumers.iter().map(|it| it.water_demand).sum(),
        }
    }
}

#[cfg(test)]
mod utility_audit_demand {
    use super::*;
    use crate::city::CityInput;
    use crate::utilities::UtilityKind;
    #[test]
    fn monthly_demand_respects_an_empty_tank_outage() {
        let mut city = City::living().ok().unwrap();
        let mut control = city.clone();
        let till = city.tick.next_multiple_of(50) + 50;
        for p in city.utilities.of_kind_mut(UtilityKind::Water) {
            p.stored_water = 0;
            p.health.repaired_tick = Some(till + 110);
        }
        let mut buffered = city.clone();
        for p in buffered.utilities.of_kind_mut(UtilityKind::Water) {
            p.stored_water = crate::utilities::WATER_STORAGE;
        }
        let stored = |city: &City| {
            city.utilities
                .of_kind(UtilityKind::Water)
                .iter()
                .map(|p| p.stored_water)
                .sum::<u64>()
        };
        let before_plan = stored(&buffered);
        let consumers = buffered.consumers();
        buffered.rate_utilities(&consumers);
        assert_eq!(buffered.supply.water.production, 0.0);
        assert!(buffered.supply.water.served > 0.0);
        assert_eq!(stored(&buffered), before_plan);
        buffered.supply_water();
        assert_eq!(
            stored(&buffered),
            before_plan - buffered.supply.water.served as u64
        );
        city.supply_water();
        let before = city.supply.water;
        assert!(before.demand > 0.0 && before.served == 0.0);
        let args = CityInput {
            person_accessibility: 0.5,
            transit_cost: 0.0,
            transit_fares: 0.0,
        };
        city.run_city_round(till, &args);
        control.run_city_round(till, &args);
        let rated = city.supply.water;

        assert_eq!(rated.served, 0.0);
        assert!(city.conditions.demand.residential < control.conditions.demand.residential);
        assert!(city.population() <= control.population());
        let planned_storage: Vec<_> = city
            .utilities
            .of_kind(UtilityKind::Water)
            .iter()
            .map(|p| p.stored_water)
            .collect();
        assert!(planned_storage.iter().all(|&n| n == 0));
        city.supply_water();
        assert_eq!(city.supply.water.served, 0.0);
    }
}
