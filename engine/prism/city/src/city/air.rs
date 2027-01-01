//! What dirties the air of a city, who breathes it, and filters for factories.

use prism_world::terrain::Vegetation;

use super::City;
use super::tick::{TICKS_PER_MONTH, TICKS_PER_ROUND};
use crate::air::{
    Air, BAD, Breeze, Dirt, Layer, PER_DEPOT, PER_JOB, PER_UNIT, PER_VEHICLE, WORRY, Wind, as_one,
    cleaning,
};
use crate::economy::firms::is_manufacturer;
use crate::renewables::Source;
use crate::services::ServiceKind;
use crate::street_trees::GREEN;
use crate::utilities::UtilityKind;

/// Who breathes which air.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Breathing {
    /// The mean index of the air that residents breathe, from 0 to 100.
    pub mean: f64,
    pub residents: f64,
    /// How many live in bad air.
    pub in_bad_air: f64,
    /// What makes the air at home dirty and which part each has, the most first.
    pub sources: Vec<(Dirt, f64)>,
}

impl City {
    pub fn wind(&self) -> Wind {
        Wind::at(self.world.climate().seed, self.tick)
    }

    /// The air everywhere now.
    pub fn air(&self) -> &Air {
        &self.air
    }

    fn breeze(&self) -> Breeze {
        let skies = self.skies();
        Breeze {
            wind: self.wind(),
            strength: skies.wind(),
            wetness: skies.wetness(),
        }
    }

    /// Lets a round pass for what is in the air.
    pub(super) fn pass_air(&mut self) {
        let (emitted, green) = (self.emitted(), self.green(self.street_trees().grown()));
        let breeze = self.breeze();
        let ticks = TICKS_PER_ROUND as usize;
        self.air.pass(&self.cores, &emitted, &green, breeze, ticks);
    }

    /// How dirty the air at home would be in a month if trees along streets were that far and
    /// nothing else changed, from 0 to 100.
    pub fn air_with_trees(&self, grown: f64) -> f64 {
        let mut air = self.air.as_one();
        let emitted = as_one(self.emitted());
        let ticks = TICKS_PER_MONTH as usize;
        let green = self.green(grown);
        air.pass(&self.cores, &emitted, &green, self.breeze(), ticks);
        self.breathing(&air).mean
    }

    /// What trees and parks take from the air in each cell in a tick.
    fn green(&self, grown: f64) -> Vec<u64> {
        let terrain = self.world.terrain();
        let cells = terrain.vegetation.iter().enumerate();
        let green = cells.map(|(cell, &plants)| {
            let is_used = self.roads.cells()[cell].is_some() || self.is_built_on(cell);
            if plants == Vegetation::Forest as u8 && !is_used || self.parks.at(cell).is_some() {
                cleaning(1.0)
            } else if grown > 0.0 && self.has_room_for_trees(cell) {
                cleaning(GREEN * grown)
            } else {
                0
            }
        });
        green.collect()
    }

    /// What comes into the air in each cell in a tick, as in `DIRT`.
    fn emitted(&self) -> [Layer; 4] {
        let cells = self.world.terrain().grid.len();
        let [mut factories, mut stations, mut traffic, mut waste] =
            [(); 4].map(|()| Layer::new(cells));

        let rules = self.emission_rules();
        let open = self.economy.firms().filter(|it| it.is_open());
        for firm in open.filter(|it| is_manufacturer(it.kind)) {
            let emitted = rules.emitted(firm.job_capacity);
            factories.add(firm.cell, f64::from(firm.filled_jobs) * PER_JOB * emitted);
        }
        let mut burning = self.utilities.of_kind(UtilityKind::Power);
        burning.retain(|it| it.source == Source::Gas);
        // All stations share what is needed by what they can give.
        let skies = self.skies();
        let running = self.utilities.of_kind(UtilityKind::Power).into_iter();
        let running = running.filter(|it| !it.health.is_broken());
        let all = running.fold(0.0, |sum, it| sum + skies.output(it.source));
        for it in burning.iter().filter(|it| !it.health.is_broken()) {
            let given = self.supply.power.served * skies.output(it.source) / all;
            stations.add(it.cell, given * PER_UNIT);
        }
        let burning = self.electric_cars().burning();
        for (way, vehicles) in self.traffic.on_the_road(&self.network) {
            let [from, to] = self.network.ends_of(way);
            traffic.add(from.max(to), vehicles * burning * PER_VEHICLE);
        }
        let old = self.utilities.of_kind(UtilityKind::Landfill);
        let depots = self.services.list().iter();
        let depots = depots.filter(|it| it.definition.kind == ServiceKind::Landfill);
        for cell in old.iter().map(|it| it.cell).chain(depots.map(|it| it.cell)) {
            waste.add(cell, PER_DEPOT);
        }

        [factories, stations, traffic, waste]
    }

    /// How much dirt cars bring into the air in a tick.
    #[cfg(test)]
    pub(super) fn traffic_dirt(&self) -> u64 {
        let [_, _, traffic, _] = self.emitted();
        traffic.total()
    }

    /// Who breathes the air of now.
    pub fn breathing(&self, air: &Air) -> Breathing {
        let people = self.residents_by_cell();
        let residents = people.iter().fold(0.0, |sum, it| sum + it.1);
        if residents <= 0.0 {
            return Breathing::default();
        }
        let bad = people.iter().filter(|it| air.index(it.0) >= BAD);
        Breathing {
            mean: people
                .iter()
                .fold(0.0, |sum, it| sum + it.1 * air.index(it.0))
                / residents,
            residents,
            in_bad_air: bad.fold(0.0, |sum, it| sum + it.1),
            sources: air.sources_for(&people),
        }
    }

    pub fn has_factory_filters(&self) -> bool {
        self.has_factory_filters
    }

    /// Makes factories filter what they emit, or no longer.
    pub(super) fn do_require_factory_filters(&mut self, required: bool) {
        self.has_factory_filters = required;
    }
}

/// How satisfied people are with their health if the air does them this much harm.
pub(super) fn in_air(satisfaction: f64, harm: f64) -> f64 {
    satisfaction * (1.0 - WORRY * harm)
}

#[cfg(test)]
mod tests {
    use super::super::CityError;
    use super::*;
    use crate::air::{FILTER_COST, FILTERED};
    use crate::opinion::Concern;

    fn town(ticks: u64) -> City {
        let mut city = City::living().ok().unwrap();
        for _ in 0..ticks {
            city.step().unwrap();
        }
        city
    }

    /// The air if all else stays as it is for long.
    fn settled(city: &City) -> City {
        let mut city = city.clone();
        for _ in 0..60 {
            city.pass_air();
        }
        city
    }

    fn json(city: &City) -> String {
        serde_json::to_string(&city.saved()).unwrap()
    }

    /// The part that factories add in all cells.
    fn from_factories(city: &City) -> f64 {
        let air = city.air();
        let cells = 0..city.world.terrain().grid.len();
        cells.fold(0.0, |sum, cell| {
            let parts = air.sources(cell);
            let part = parts.iter().find(|it| it.0 == Dirt::Factories);
            let index = air.index(cell);
            sum + part.map_or(0.0, |it| it.1) * index / (100.0 - index)
        })
    }

    #[test]
    fn factories_stations_traffic_and_waste_dirty_the_air() {
        let city = town(250);
        let air = city.air();
        let breathing = city.breathing(air);
        assert!(
            breathing.mean > 1.0 && breathing.mean < 60.0,
            "{breathing:?}"
        );
        assert!(breathing.residents > 0.0);
        let sources: Vec<_> = breathing.sources.iter().map(|it| it.0).collect();
        for dirt in [Dirt::Factories, Dirt::Stations, Dirt::Traffic] {
            assert!(sources.contains(&dirt), "{sources:?}");
        }
        let parts = breathing.sources.iter().fold(0.0, |sum, it| sum + it.1);
        assert!((parts - 1.0).abs() < 1e-9);
        let empty = City::starter().ok().unwrap();
        assert_eq!(empty.breathing(empty.air()), Breathing::default());
    }

    #[test]
    fn stations_that_run_on_wind_leave_the_air_clean() {
        let mut city = town(20);
        city.treasury.credit(1e6, "Test".to_owned());
        let stations = city.utilities.of_kind(UtilityKind::Power);
        let cells: Vec<_> = stations.into_iter().map(|it| it.cell).collect();
        let before = settled(&city);
        for &cell in &cells {
            city.change_source(cell, Source::Wind).unwrap();
        }
        let after = settled(&city);
        let (before, after) = (before.air(), after.air());
        assert!(after.index(cells[0]) < before.index(cells[0]));
        assert!(
            after
                .sources(cells[0])
                .iter()
                .all(|it| it.0 != Dirt::Stations)
        );
    }

    #[test]
    fn filters_clean_the_air_and_cost_factories_money() {
        let mut city = town(250);
        let mut other = city.clone();
        let before = from_factories(&settled(&city));
        city.require_factory_filters(true);
        let after = from_factories(&settled(&city));
        assert!((after / before - FILTERED).abs() < 0.01, "{before} {after}");
        let costs = |city: &mut City| {
            for _ in 0..50 {
                city.step().unwrap();
            }
            let firms = city.economy.firms().filter(|it| is_manufacturer(it.kind));
            firms.fold(0.0, |sum, it| {
                sum + it.financials.as_ref().map_or(0.0, |it| it.utility_cost)
            })
        };
        let costs = [&mut city, &mut other].map(costs);
        // Both had the same workers in this shift.
        let workers = (costs[0] - costs[1]) / FILTER_COST;
        assert!(workers > 1.0, "{costs:?}");
        assert!((workers - workers.round()).abs() < 1e-6, "{costs:?}");
    }

    #[test]
    fn dirty_air_makes_people_ill_unhappy_and_stressed() {
        let city = town(250);
        assert_eq!(in_air(0.8, 0.0), 0.8);
        assert!((in_air(0.8, 1.0) - 0.4).abs() < 1e-12);
        let health = |city: &City| {
            let opinion = city.public_opinion().city.unwrap();
            opinion.judgments[Concern::Health as usize].satisfaction
        };
        let mut dirty = city.clone();
        dirty.traffic.jam(60.0);
        let dirty = settled(&dirty);
        assert!(dirty.breathing(dirty.air()).in_bad_air > 0.0);
        assert!(health(&dirty) < health(&city));
        assert!(dirty.stress().0.share() > city.stress().0.share());
    }

    #[test]
    fn a_loaded_city_has_the_same_air() {
        let city = town(63);
        let loaded = City::load(json(&city).as_bytes()).ok().unwrap();
        assert!(city.air().saved().is_some());
        assert_eq!(city.air(), loaded.air());
        let mut bad = serde_json::to_value(city.saved()).unwrap();
        bad["air"]["traffic"][0]["x"] = serde_json::json!(100_000);
        let refused = City::load(bad.to_string().as_bytes());
        assert!(matches!(refused, Err(CityError::Damaged("air"))));
    }

    #[test]
    fn filters_are_saved_and_a_loaded_city_goes_on() {
        let mut city = town(60);
        assert!(!json(&city).contains("factoryFilters"));
        city.require_factory_filters(true);
        let save = json(&city);
        assert!(save.contains("\"factoryFilters\":true"));
        let mut loaded = City::load(save.as_bytes()).ok().unwrap();
        for city in [&mut city, &mut loaded] {
            for _ in 0..150 {
                city.step().unwrap();
            }
        }
        assert!(json(&city) == json(&loaded));
    }
}
