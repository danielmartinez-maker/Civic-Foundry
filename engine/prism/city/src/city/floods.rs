//! What floods do to a city, and barriers against them.

use std::collections::BTreeMap;

use super::City;
use crate::floods::{DEEP, Flood, FloodBarriers, WORST, banks, barrier_cost, depths, has_water};
use crate::wear::soak;

/// Whether the water in a cell is too deep to drive or work in.
pub(super) fn is_deep(flooded: &BTreeMap<usize, f64>, cell: usize) -> bool {
    flooded.get(&cell).is_some_and(|&it| it > DEEP)
}

impl City {
    /// Whether there is a river or lake that can rise.
    pub fn is_by_water(&self) -> bool {
        has_water(self.world.terrain())
    }

    /// The flood that lasts now.
    pub fn flood(&self) -> Option<Flood> {
        Flood::at(self.fate(), self.tick).filter(|_| self.is_by_water())
    }

    /// The one that people know will come.
    pub fn coming_flood(&self) -> Option<Flood> {
        Flood::coming(self.fate(), self.tick).filter(|_| self.is_by_water())
    }

    /// How deep land is under water now, in meters. By cell, without those that are dry.
    pub fn flooded(&self) -> BTreeMap<usize, f64> {
        let flood = self.flood();
        flood.map_or_default(|it| self.depths_at(it.level(self.tick)))
    }

    /// The same at the height of the worst flood.
    pub fn flood_risks(&self) -> BTreeMap<usize, f64> {
        if self.is_by_water() {
            self.depths_at(WORST)
        } else {
            BTreeMap::new()
        }
    }

    /// With the barriers as they are.
    fn depths_at(&self, level: f64) -> BTreeMap<usize, f64> {
        depths(self.world.terrain(), self.flood_barriers.hold_back(level))
    }

    /// Whether the water in a cell is too deep to drive or work in.
    pub fn is_flooded(&self, cell: usize) -> bool {
        is_deep(&self.flooded(), cell)
    }

    pub fn flood_barriers(&self) -> &FloodBarriers {
        &self.flood_barriers
    }

    /// Has crews put up barriers in this and all later floods.
    pub(super) fn do_put_up_flood_barriers(&mut self, on_call: bool) {
        self.flood_barriers.set_on_call(on_call);
    }

    /// What barriers cost in each round of a flood.
    pub fn flood_barrier_cost(&self) -> f64 {
        barrier_cost(banks(self.world.terrain()))
    }

    /// Pays the crews for a round if there is a flood.
    pub(crate) fn pay_flood_barriers(&mut self) {
        if self.flood_barriers.is_on_call() && self.flood().is_some() {
            self.flood_barriers.work(self.flood_barrier_cost());
        }
    }

    /// Wears down the buildings that are under water, once in each round.
    pub(crate) fn soak_buildings(&mut self) {
        let flooded = self.flooded();
        if flooded.is_empty() {
            return;
        }
        self.settle_buildings();
        let standing = self.buildings.standing().iter().enumerate();
        let wet: Vec<_> = standing
            .filter_map(|(at, it)| {
                let depth = *flooded.get(&self.cell_of(it)?)?;
                Some((at, depth, self.flood_weakness(it)))
            })
            .collect();
        for (at, depth, weakness) in wet {
            let building = &mut self.buildings.standing_mut()[at];
            let after = soak(&building.lifecycle, depth, weakness);
            let before = std::mem::replace(&mut building.lifecycle, after);
            self.report_flood_damage(at, &before);
        }
    }

    /// How many cells with streets are under too much water to drive there.
    pub fn flooded_streets(&self) -> usize {
        self.count_streets(&self.flooded())
    }

    /// The same at the height of the worst flood.
    pub fn streets_at_risk(&self) -> usize {
        self.count_streets(&self.flood_risks())
    }

    fn count_streets(&self, depths: &BTreeMap<usize, f64>) -> usize {
        let deep = depths.iter().filter(|&(_, &depth)| depth > DEEP);
        deep.filter(|&(&cell, _)| self.roads.cells()[cell].is_some())
            .count()
    }
}

#[cfg(test)]
pub(super) mod tests {
    use prism_domain::buildings::Lifecycle;
    use prism_world::earthworks::{Earthworks, Operation};

    use super::*;
    use crate::roads::RoadKind;
    use crate::utilities::UtilityKind;
    use crate::zones::Zoning;

    const WIDTH: usize = 120;

    /// The first year with a flood that rises so high at least.
    fn flood_of(city: &City, rise: f64) -> Flood {
        let seed = city.world.climate().seed;
        let mut all = (0..200).filter_map(|year| Flood::of_year(seed, year));
        all.find(|it| it.rise >= rise).expect("a flood")
    }

    /// A town in the valley with a street, homes, a power station and a water plant beside
    /// the river, just before a high flood. Only its clock moved.
    pub fn before_flood() -> City {
        let mut city = City::mountain_valley().ok().unwrap();
        let low: Vec<usize> = city.flood_risks().into_iter().map(|it| it.0).collect();
        // A row of low land that a street from the road into the valley can follow.
        let road = |cell: usize| city.roads().cells()[cell].is_some();
        let is_free = |from: usize| {
            (0..8).all(|it| {
                [0, WIDTH].iter().all(|down| {
                    let cell = from + it + down;
                    low.binary_search(&cell).is_ok() && !road(cell)
                })
            })
        };
        let from = low.iter().copied().find(|&it| road(it - 1) && is_free(it));
        let from = from.expect("low land beside the road");
        let (x, y) = ((from % WIDTH) as f64, (from / WIDTH) as f64);
        let street: Vec<_> = (0..8).map(|it| (x - 1.0 + f64::from(it), y)).collect();
        city.build_road(&street, RoadKind::Local).unwrap();
        city.place_utility(UtilityKind::Power, x, y + 1.0).unwrap();
        city.place_utility(UtilityKind::Water, x + 1.0, y + 1.0)
            .unwrap();
        let homes: Vec<_> = (2..6).map(|it| (x + f64::from(it), y + 1.0)).collect();
        city.paint_zone(&homes, Zoning::Residential).unwrap();
        while city.population() <= 0.0 {
            assert!(city.tick < 3000, "nobody moves there");
            city.step().unwrap();
        }
        while city.flood().is_some() {
            city.step().unwrap();
        }
        city.tick = flood_of(&city, 4.8).start - 1;
        city
    }

    fn load(save: &serde_json::Value) -> Result<City, super::super::CityError> {
        City::load(save.to_string().as_bytes())
    }

    fn streets_closed(city: &City) -> usize {
        let effects = city.obstructions().effects(city.network(), city.tick);
        effects.iter().filter(|it| it.is_closed()).count()
    }

    pub fn worst_condition(city: &City) -> f64 {
        let all = city.buildings().standing().iter();
        let all = all.map(|it| it.lifecycle.condition);
        all.fold(100.0, f64::min)
    }

    #[test]
    fn a_flood_closes_low_streets_until_the_water_is_gone() {
        let mut city = before_flood();
        let flood = Flood::coming(city.fate(), city.tick).unwrap();
        assert_eq!((city.flood(), city.flooded().len()), (None, 0));
        let mut most = 0;
        while city.tick < flood.end - 1 {
            city.prepare_streets(city.tick + 1);
            let wet = city.flooded();
            assert!(!wet.is_empty());
            let ends =
                (0..city.network().carriageways().len()).map(|it| city.network().ends_of(it));
            let effects = city.obstructions().effects(city.network(), city.tick);
            for (ends, effect) in ends.zip(effects) {
                let is_deep = ends.iter().any(|it| city.is_flooded(*it));
                assert_eq!(effect.is_closed(), is_deep, "at {ends:?}");
            }
            most = most.max(streets_closed(&city));
        }
        assert!(most >= 14, "{most}");
        city.prepare_streets(city.tick + 1);
        assert_eq!((city.tick, streets_closed(&city)), (flood.end, 0));
        // They are not remembered for ever.
        assert_eq!(city.obstructions().list(), []);
    }

    #[test]
    fn machines_under_water_stop_and_are_repaired_after_it() {
        let mut city = before_flood();
        let end = Flood::coming(city.fate(), city.tick).unwrap().end;
        let broken = |city: &City| {
            let all = city.utilities().list().iter();
            all.filter(|it| it.health.is_broken()).count()
        };
        assert_eq!(broken(&city), 0);
        while city.tick < end - 1 {
            city.step().unwrap();
        }
        assert_eq!(broken(&city), 2);
        let station = city.utilities().list()[0].cell;
        // Nobody could be faster while it is under water.
        let is_wet = city.is_flooded(station);
        let care = city.utility_care(station).unwrap();
        assert!(!is_wet || care.rush.is_none());
        while broken(&city) > 0 {
            assert!(city.tick < end + 70, "nobody repairs it");
            city.step().unwrap();
        }
        assert!(city.tick >= end);
    }

    #[test]
    fn nobody_can_hurry_crews_that_wait_for_the_water_to_go() {
        let mut city = before_flood();
        let station = city.utilities().list()[0].cell;
        while !city.is_flooded(station) || !city.tick.is_multiple_of(10) {
            city.step().unwrap();
        }
        assert!(city.utilities().list()[0].health.is_broken());
        assert_eq!(city.utility_care(station).unwrap().rush, None);
        assert!(city.rush_repair(station).is_err());
    }

    #[test]
    fn water_wears_buildings_and_deep_water_more() {
        let mut city = before_flood();
        let mut dry = before_flood();
        dry.tick -= 200;
        let before = worst_condition(&city);
        for _ in 0..80 {
            city.step().unwrap();
            dry.step().unwrap();
        }
        assert!(before - worst_condition(&dry) < 2.0);
        let lost = before - worst_condition(&city);
        assert!((4.0..20.0).contains(&lost), "{lost}");
    }

    #[test]
    fn barriers_hold_water_back_and_cost_money_only_in_floods() {
        let mut city = before_flood();
        let open = city.flood_risks().len();
        city.put_up_flood_barriers(true);
        assert!(city.flood_risks().len() < open);
        assert!(city.flood_barrier_cost() > 400.0);
        city.pay_flood_barriers();
        assert_eq!(city.flood_barriers().owed(), 0.0);
        city.tick += 1;
        city.pay_flood_barriers();
        assert_eq!(city.flood_barriers().owed(), city.flood_barrier_cost());
        let end = city.flood().unwrap().end;
        city.tick = end;
        city.pay_flood_barriers();
        assert_eq!(city.flood_barriers().owed(), city.flood_barrier_cost());
        // The treasury pays the bill at the end of the month.
        while city.flood_barriers().owed() > 0.0 {
            assert!(city.tick < end + 60, "nobody pays");
            city.step().unwrap();
        }
    }

    #[test]
    fn a_city_saved_in_a_flood_goes_on_the_same() {
        let mut city = before_flood();
        assert!(serde_json::to_value(city.saved()).unwrap()["floodBarriers"].is_null());
        city.put_up_flood_barriers(true);
        for _ in 0..33 {
            city.step().unwrap();
        }
        let save = serde_json::to_value(city.saved()).unwrap();
        assert_eq!(save["floodBarriers"]["onCall"], true);
        assert!(save["floodBarriers"]["owed"].as_f64().unwrap() > 0.0);
        let mut loaded = load(&save).ok().unwrap();
        for _ in 0..60 {
            city.step().unwrap();
            loaded.step().unwrap();
        }
        let text = |city: &City| serde_json::to_string(&city.saved()).unwrap();
        assert!(text(&city) == text(&loaded));

        for owed in [-1.0, -0.01] {
            let mut broken = save.clone();
            broken["floodBarriers"]["owed"] = owed.into();
            assert_eq!(
                load(&broken).err(),
                Some(super::super::CityError::FloodBarriers)
            );
        }
    }

    #[test]
    fn ground_that_players_raise_stays_dry() {
        let mut city = City::mountain_valley().ok().unwrap();
        let before = city.flood_risks();
        let raise = |city: &mut City, cell: usize| {
            city.sculpt(Earthworks {
                x: (cell % WIDTH) as f64,
                y: (cell / WIDTH) as f64,
                radius: 1.0,
                operation: Operation::Raise(3.0),
            })
        };
        let mut cells = before.keys().copied();
        let cell = cells
            .find_map(|it| raise(&mut city, it).ok().map(|_| it))
            .expect("low land that can be raised");
        let after = city.flood_risks();
        assert!(before.contains_key(&cell) && !after.contains_key(&cell));
        assert!(after.len() < before.len());
    }

    #[test]
    fn soaking_changes_only_the_condition() {
        let before = Lifecycle::NEW;
        let after = crate::wear::soak(&before, 0.5, 1.0);
        let deeper = crate::wear::soak(&before, 3.0, 1.0);
        assert!(after.condition < before.condition && deeper.condition < after.condition);
        assert_eq!(after.age_ticks, before.age_ticks);
        let ruin = (0..1000).fold(before, |it, _| crate::wear::soak(&it, 3.0, 1.0));
        assert_eq!(ruin.condition, 0.0);
    }
}

#[cfg(test)]
mod dec26_audit_flood {
    #[test]
    fn non_round_ticks_retain_closures_without_recomputing_them() {
        let mut city = super::tests::before_flood();
        let tick = city.tick + 21;
        city.prepare_streets(tick);
        let old: Vec<_> = city
            .obstructions
            .list()
            .iter()
            .filter(|row| row.id.starts_with("flood"))
            .cloned()
            .collect();
        assert!(!old.is_empty());
        for at in tick + 1..tick + 10 {
            city.prepare_streets(at);
            let new: Vec<_> = city
                .obstructions
                .list()
                .iter()
                .filter(|row| row.id.starts_with("flood"))
                .cloned()
                .collect();
            assert_eq!(old, new);
        }
    }
}
