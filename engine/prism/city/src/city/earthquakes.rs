//! What earthquakes do to a city, and how it gets ready for them.

use prism_domain::buildings::Building;
use prism_world::soil::SoilClass;

use super::City;
use super::flood_insurance::is_insured;
use crate::earthquakes::{
    Earthquake, breaks, fragility, losses, rubble_chance, softness, station_chance,
};
use crate::flood_insurance::NOTHING;
use crate::reconstruction::stronger_cost;
use crate::wear::damage;

/// How many buildings crews make safer in a round.
const CREWS: usize = 2;

/// How ready the buildings of a city are.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Readiness {
    pub buildings: usize,
    pub safer: usize,
    /// What it costs to make the others safer, too.
    pub cost: f64,
}

impl City {
    /// The earthquake that people still talk about.
    pub fn recent_earthquake(&self) -> Option<Earthquake> {
        Earthquake::recent(self.fate(), self.tick)
    }

    /// How much more or less than usual the ground of a cell shakes, from 1.
    pub fn softness_at(&self, cell: usize) -> f64 {
        softness(SoilClass::from_code(self.world.terrain().soil[cell]))
    }

    /// How much an earthquake shakes a cell, from 0 to 1.
    pub fn shaking_at(&self, quake: &Earthquake, cell: usize) -> f64 {
        let grid = self.world.terrain().grid;
        let (x, y) = (cell % grid.width, cell / grid.width);
        let size = (grid.width as f64, grid.height as f64);
        quake.shaking(x as f64, y as f64, size, self.softness_at(cell))
    }

    /// Throws rubble onto streets if the ground shakes at a tick.
    pub(super) fn drop_rubble(&mut self, tick: u64) {
        self.obstructions.expire_rubble(tick);
        let Some(quake) = Earthquake::at(self.fate(), tick) else {
            return;
        };
        let seed = self.fate().seed;
        let ways = 0..self.network.carriageways().len();
        let middle = |way| {
            let [from, to] = self.network.ends_of(way);
            from.max(to)
        };
        let chances: Vec<_> = ways
            .map(|way| rubble_chance(self.shaking_at(&quake, middle(way))))
            .collect();
        self.obstructions
            .drop_rubble(&self.network, tick, |way, name| {
                breaks(seed, tick, name, chances[way])
            });
    }

    /// The cells that stand for streets under rubble now.
    pub fn rubble(&self) -> Vec<usize> {
        self.obstructions.rubble(&self.network, self.tick)
    }

    /// Stops the power stations and water plants that an earthquake breaks at a tick.
    pub(super) fn shake_utilities(&mut self, tick: u64) {
        let Some(quake) = Earthquake::at(self.fate(), tick) else {
            return;
        };
        let seed = self.fate().seed;
        let all = self.utilities.list().iter();
        let broken: Vec<_> = all
            .filter(|it| {
                let chance = station_chance(self.shaking_at(&quake, it.cell), it.health.condition);
                breaks(seed, tick, &it.id, chance)
            })
            .map(|it| it.cell)
            .collect();
        for utility in self.utilities.breakable_mut() {
            if broken.contains(&utility.cell) {
                utility.health.shatter(tick);
            }
        }
    }

    /// Damages the buildings if the ground shakes at a tick.
    pub(super) fn shake_buildings(&mut self, tick: u64) {
        let Some(quake) = Earthquake::at(self.fate(), tick) else {
            return;
        };
        self.settle_buildings();
        let standing = self.buildings.standing().iter().enumerate();
        let shaken: Vec<_> = standing
            .filter(|(_, it)| is_insured(it))
            .filter_map(|(at, it)| {
                let shaking = self.shaking_at(&quake, self.cell_of(it)?);
                let weakness = self.flood_weakness(it);
                let lost = losses(shaking, it.lifecycle.condition).map(|it| it * weakness);
                let is_harmed = lost.iter().any(|&it| it >= NOTHING);
                is_harmed.then_some((at, lost))
            })
            .collect();
        for (at, lost) in shaken {
            let building = &mut self.buildings.standing_mut()[at];
            building.lifecycle = damage(&building.lifecycle, lost);
            // Insurers only cover floods.
            self.reconstruction.report(&building.id, lost);
        }
    }

    /// Has crews make buildings safer before anything happens, or no longer.
    pub(super) fn do_prepare_buildings(&mut self, prepares: bool) {
        self.reconstruction.prepare(prepares);
    }

    pub fn readiness(&self) -> Readiness {
        let mut readiness = Readiness::default();
        let standing = self.buildings.standing().iter();
        for building in standing.filter(|it| is_insured(it)) {
            readiness.buildings += 1;
            if self.reconstruction.has_strengthened(&building.id) {
                readiness.safer += 1;
            } else {
                readiness.cost += stronger_cost(building.gross_floor_area_m2);
            }
        }
        readiness
    }

    /// How much an earthquake would harm a building, to compare it with others.
    pub fn quake_risk(&self, building: &Building) -> f64 {
        let ground = self
            .cell_of(building)
            .map_or(1.0, |cell| self.softness_at(cell));
        ground * ground * fragility(building.lifecycle.condition) * self.flood_weakness(building)
    }

    /// A round of the crews that make buildings safer. Those at the highest risk come first,
    /// and nobody works on credit or in a flood.
    pub(super) fn strengthen_buildings(&mut self) {
        if !self.reconstruction.prepares() || !self.can_rebuild() || self.flood().is_some() {
            return;
        }
        self.settle_buildings();
        let standing = self.buildings.standing().iter();
        let mut waiting: Vec<_> = standing
            .filter(|it| is_insured(it) && !self.reconstruction.has_strengthened(&it.id))
            .map(|it| (self.quake_risk(it), it.id.clone(), it.gross_floor_area_m2))
            .collect();
        waiting.sort_by(|a, b| b.0.total_cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
        for (_, id, floor) in waiting.into_iter().take(CREWS) {
            self.reconstruction.strengthen(&id, floor);
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::reconstruction::{First, STRONGER_LOSS};

    fn json(city: &City) -> String {
        serde_json::to_string(&city.saved()).unwrap()
    }

    fn condition(city: &City) -> f64 {
        let standing = city.buildings().standing().iter();
        standing.fold(0.0, |sum, it| sum + it.lifecycle.condition)
    }

    /// A living town just before a strong earthquake. Its clock moved before anything
    /// happened there.
    pub fn before_quake() -> City {
        let mut city = City::living().ok().unwrap();
        city.settle_buildings();
        let mut quakes = (0..500).filter_map(|it| Earthquake::of_year(city.fate(), it));
        let quake = quakes
            .find(|quake| {
                let standing = city.buildings().standing().iter();
                let shaking = standing
                    .filter_map(|it| Some(city.shaking_at(quake, city.cell_of(it)?)))
                    .fold(0.0, f64::max);
                shaking > 0.45 && Earthquake::of_year(city.fate(), quake.tick / 600 + 1).is_none()
            })
            .expect("a strong earthquake");
        city.tick = quake.tick - 101;
        for _ in 0..100 {
            city.step().unwrap();
        }
        city
    }

    #[test]
    fn an_earthquake_damages_buildings_and_streets_at_once() {
        let mut city = before_quake();
        assert_eq!(city.recent_earthquake(), None, "nobody knows");
        let before = condition(&city);
        let count = city.buildings().standing().len() as f64;
        city.step().unwrap();
        assert!(city.recent_earthquake().is_some());
        let lost = (before - condition(&city)) / count;
        assert!((1.0..20.0).contains(&lost), "{lost}");
        assert!(city.flood_losses().buildings() > 0);
        assert!(city.flood_losses().repairs > 0.0);
        let rubble = city.rubble().len();
        assert!(rubble > 0);
        let after = condition(&city);
        for _ in 0..45 {
            city.step().unwrap();
        }
        assert_eq!(city.rubble().len(), 0, "crews cleared the streets");
        let change = (condition(&city) - after) / count;
        assert!(change.abs() < 1.0, "only once: {change}");
    }

    #[test]
    fn worn_stations_break_and_are_repaired() {
        let mut city = before_quake();
        for utility in city.utilities.breakable_mut() {
            utility.health.condition = 81.0;
        }
        let tick = city.tick + 1;
        let broken = |city: &City| {
            let all = city.utilities().list().iter();
            all.filter(|it| it.health.is_broken()).count()
        };
        assert_eq!(broken(&city), 0);
        city.shake_utilities(tick);
        let quake = Earthquake::at(city.fate(), tick).unwrap();
        let seed = city.fate().seed;
        let all = city.utilities().list().iter();
        let expected = all.filter(|it| {
            let chance = station_chance(city.shaking_at(&quake, it.cell), 81.0);
            it.kind.can_break() && breaks(seed, tick, &it.id, chance)
        });
        let expected = expected.count();
        assert_eq!(broken(&city), expected);
        let mut found = 0;
        for name in 0..1_000 {
            found += usize::from(breaks(seed, tick, &name.to_string(), 0.3));
        }
        assert!((250..350).contains(&found), "{found}");
    }

    #[test]
    fn safer_buildings_lose_half_as_much_and_cost_money() {
        let mut city = before_quake();
        let mut other = city.clone();
        city.prepare_buildings(true);
        assert_eq!(city.readiness().safer, 0);
        assert!(city.readiness().cost > 1_000.0);
        while city.readiness().safer < city.readiness().buildings {
            let before = city.readiness();
            city.strengthen_buildings();
            assert!(city.readiness().safer <= before.safer + CREWS);
            assert!(city.readiness().safer > before.safer);
        }
        assert!(city.reconstruction.settle() > 1_000.0);
        let tick = city.tick + 1;
        let lost = [&mut city, &mut other].map(|city| {
            let before = condition(city);
            city.shake_buildings(tick);
            before - condition(city)
        });
        assert!((lost[0] / lost[1] - STRONGER_LOSS).abs() < 0.02, "{lost:?}");
    }

    #[test]
    fn crews_begin_with_what_is_at_the_highest_risk_and_wait_for_money() {
        let mut city = before_quake();
        city.prepare_buildings(true);
        city.conditions.settlement.unpaid_operating_cost = 1.0;
        city.strengthen_buildings();
        assert_eq!(city.readiness().safer, 0);
        city.conditions.settlement.unpaid_operating_cost = 0.0;
        let risks = |city: &City, safer: bool| {
            let standing = city.buildings().standing().iter();
            let chosen = standing
                .filter(|it| is_insured(it))
                .filter(|it| city.reconstruction.has_strengthened(&it.id) == safer);
            chosen
                .map(|it| city.quake_risk(it) / city.flood_weakness(it))
                .collect::<Vec<_>>()
        };
        city.strengthen_buildings();
        let least = risks(&city, true).into_iter().fold(f64::MAX, f64::min);
        assert!(risks(&city, false).into_iter().all(|it| it <= least));
    }

    #[test]
    fn a_loaded_city_goes_on_after_an_earthquake() {
        let mut city = before_quake();
        assert!(!json(&city).contains("\"prepares\""));
        city.prepare_buildings(true);
        city.plan_reconstruction(Some(First::Homes), true);
        for _ in 0..15 {
            city.step().unwrap();
        }
        let save = json(&city);
        assert!(save.contains("\"prepares\":true"));
        let mut loaded = City::load(save.as_bytes()).unwrap();
        for city in [&mut city, &mut loaded] {
            for _ in 0..150 {
                city.step().unwrap();
            }
        }
        assert!(json(&city) == json(&loaded));
        assert!(city.readiness().safer > 0);
    }
}

#[cfg(test)]
mod dec26_audit {
    use super::*;
    #[test]
    fn quiet_ticks_keep_then_expire_rubble() {
        let mut city = City::living().ok().unwrap();
        let tick = 1;
        assert!(Earthquake::at(city.fate(), tick).is_none());
        city.obstructions
            .drop_rubble(&city.network, tick, |_, _| true);
        assert!(!city.obstructions.rubble(&city.network, tick).is_empty());
        let before = city.obstructions.clone();
        city.drop_rubble(tick + 1);
        assert_eq!(city.obstructions, before);
        let expiry = tick + crate::earthquakes::CLEARING_TICKS;
        assert!(Earthquake::at(city.fate(), expiry).is_none());
        city.drop_rubble(expiry);
        assert_ne!(city.obstructions, before);
        assert!(city.obstructions.rubble(&city.network, expiry).is_empty());
    }
}
