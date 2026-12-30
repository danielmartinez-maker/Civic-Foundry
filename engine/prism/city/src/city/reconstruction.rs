//! Repairs what floods damaged and no insurer repairs.

use std::collections::BTreeMap;

use prism_domain::buildings::{Building, BuildingStatus, Use};

use super::City;
use super::flood_insurance::{is_insured, missing};
use crate::definitions::Definitions;
use crate::reconstruction::{
    CREWS, First, Reconstruction, STRONGER_LOSS, SiteOrder, repair_cost, stronger_cost,
};
use crate::wear::restore;

/// What floods left to repair, and what that would cost the city now.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Losses {
    pub homes: usize,
    pub others: usize,
    pub repairs: f64,
    /// More, if all of them get stronger.
    pub stronger: f64,
    /// Total ceiling of approved per-site additions, excluding ordinary repairs.
    pub approved_extra: f64,
}

impl Losses {
    pub fn buildings(&self) -> usize {
        self.homes + self.others
    }
}

fn is_home(definitions: &Definitions, building: &Building) -> bool {
    let typology = definitions.typology(&building.typology_id);
    typology.is_some_and(|it| it.primary_use == Use::Residential)
}

impl City {
    pub fn reconstruction(&self) -> &Reconstruction {
        &self.reconstruction
    }

    /// Whether and how the city repairs what floods damaged, now and later.
    pub(super) fn do_plan_reconstruction(&mut self, first: Option<First>, stronger: bool) {
        self.reconstruction.plan(first, stronger);
    }

    /// What the player can approve or withdraw at this moment. An existing
    /// order can be withdrawn even while the repair program is paused.
    pub fn site_order_at(&self, cell: usize) -> Option<SiteOrder> {
        let plan = &self.reconstruction;
        let grid = &self.world.terrain().grid;
        if plan.is_stronger() || plan.damage().is_empty() || cell >= grid.len() {
            return None;
        }
        let (building, id) = self.buildings.identified_at(cell, grid.width)?;
        if !plan.damage().contains_key(&building.id) || plan.has_strengthened(&building.id) {
            return None;
        }
        let cap = plan.site_order(&building.id);
        let price = cap.unwrap_or_else(|| stronger_cost(building.gross_floor_area_m2));
        ((cap.is_some() || plan.first().is_some()) && price.is_finite() && price > 0.0).then_some(
            SiteOrder {
                identity: id.packed(),
                price,
                approved: cap.is_some(),
            },
        )
    }

    pub(super) fn do_set_site_order(
        &mut self,
        cell: usize,
        identity: u64,
        price: f64,
        add: bool,
    ) -> Option<()> {
        let quote = self.site_order_at(cell)?;
        if quote.identity != identity || quote.price != price || quote.approved == add {
            return None;
        }
        let building = self
            .buildings
            .standing_at(cell, self.world.terrain().grid.width)?;
        self.reconstruction
            .set_site_order(&building.id, add.then_some(price));
        Some(())
    }

    pub fn flood_losses(&self) -> Losses {
        let known = self.reconstruction.damage();
        let mut losses = Losses::default();
        if known.is_empty() {
            return losses;
        }
        for building in self.buildings.standing() {
            let Some(damage) = known.get(&building.id) else {
                continue;
            };
            let floor = building.gross_floor_area_m2;
            losses.approved_extra += self.reconstruction.site_order(&building.id).unwrap_or(0.0);
            if is_home(self.definitions, building) {
                losses.homes += 1;
            } else {
                losses.others += 1;
            }
            losses.repairs += repair_cost(floor, damage) * self.reconstruction.city_share();
            if !self.reconstruction.has_strengthened(&building.id) {
                losses.stronger += stronger_cost(floor);
            }
        }
        losses
    }

    /// Whether the city can pay crews: it paid all its bills of the last month.
    pub fn can_rebuild(&self) -> bool {
        self.conditions.settlement.unpaid_operating_cost <= 0.0
    }

    /// How much of the damage of a flood a building takes.
    pub(super) fn flood_weakness(&self, building: &Building) -> f64 {
        if self.reconstruction.has_strengthened(&building.id) {
            STRONGER_LOSS
        } else {
            1.0
        }
    }

    /// A round of the crews. They wait until the flood is over.
    pub(crate) fn rebuild(&mut self) {
        if self.reconstruction == Reconstruction::default() {
            return;
        }
        self.settle_buildings();
        let standing = self.buildings.standing().iter();
        let there: BTreeMap<_, _> = standing
            .filter(|it| is_insured(it))
            .map(|it| (it.id.as_str(), missing(it)))
            .collect();
        self.reconstruction.keep(|id| there.contains_key(id));
        self.reconstruction.trim(&there);
        if self.reconstruction.damage().is_empty() || self.flood().is_some() {
            return;
        }
        self.reconstruction.ask_region(there.len());
        let Some(first) = self.reconstruction.first().filter(|_| self.can_rebuild()) else {
            return;
        };
        let damage = self.reconstruction.damage();
        let standing = self.buildings.standing().iter().enumerate();
        // Those who renovate a building are in the way.
        let waiting = standing.filter(|(_, it)| {
            it.status != BuildingStatus::Renovation && damage.contains_key(&it.id)
        });
        let mut waiting: Vec<_> = waiting
            .map(|(at, it)| (is_home(self.definitions, it) != (first == First::Homes), at))
            .collect();
        waiting.sort_unstable();
        for (_, at) in waiting.into_iter().take(CREWS) {
            let building = &mut self.buildings.standing_mut()[at];
            let floor = building.gross_floor_area_m2;
            let work = self
                .reconstruction
                .work(&building.id, floor, missing(building));
            building.lifecycle = restore(&building.lifecycle, work);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::city::floods::tests::{before_flood, worst_condition};
    use crate::flood_insurance::Cover;
    use crate::floods::Flood;

    fn save(city: &City) -> Vec<u8> {
        serde_json::to_vec(&city.saved()).unwrap()
    }

    fn at(mut city: City, tick: u64) -> City {
        while city.tick < tick {
            city.step().unwrap();
        }
        city
    }

    /// A town at the river when the water has just gone.
    fn after_flood(cover: Cover) -> (City, u64) {
        let mut city = before_flood();
        let tick = city.tick;
        city.tick -= crate::flood_insurance::WAIT + 10;
        city.insure_against_floods(cover);
        city.tick = tick;
        let end = Flood::coming(city.fate(), tick).unwrap().end;
        (at(city, end - 1), end)
    }

    #[test]
    fn site_order_rejects_stale_prices_and_survives_save_reload() {
        let (mut city, end) = after_flood(Cover::None);
        city.plan_reconstruction(Some(First::Homes), false);
        let cell = city
            .buildings()
            .on_lots()
            .keys()
            .copied()
            .find(|&cell| {
                city.standing_at(cell)
                    .is_some_and(|b| city.reconstruction().damage().contains_key(&b.id))
            })
            .unwrap();
        let id = city.standing_at(cell).unwrap().id.clone();
        let key = city
            .buildings()
            .identified_at(cell, city.world.terrain().grid.width)
            .unwrap()
            .1
            .packed();
        let price = stronger_cost(city.standing_at(cell).unwrap().gross_floor_area_m2);
        let command = |price: f64, key: u64, add: bool| {
            serde_json::from_value::<crate::city::edits::Edit>(serde_json::json!({
                "do":"setSiteOrder","cell":cell,"identity":key,"price":price,"add":add
            }))
            .expect("journal knows the change-order edit")
        };
        let before = save(&city);
        assert!(!city.redo(&command(price + 1.0, key, true)));
        assert!(!city.redo(&command(price, key + 1, true)));
        assert_eq!(before, save(&city));
        assert!(city.redo(&command(price, key, true)));
        let ordered = save(&city);
        assert!(!city.redo(&command(price, key, true)));
        assert_eq!(save(&city), ordered);
        let mut loaded = City::load(&ordered).ok().unwrap();
        let mut withdrawn = loaded.clone();
        assert!(withdrawn.redo(&command(price, key, false)));
        assert!(!withdrawn.redo(&command(price, key, false)));
        city = at(city, end + 250);
        loaded = at(loaded, end + 250);
        withdrawn = at(withdrawn, end + 250);
        assert!(save(&city) == save(&loaded));
        assert!(city.reconstruction().has_strengthened(&id));
        assert!(!withdrawn.reconstruction().has_strengthened(&id));
        assert!(!city.redo(&command(price, key, true)));
    }

    #[test]
    fn a_flood_leaves_losses_that_insurers_do_not_repair() {
        let losses = [Cover::None, Cover::Half, Cover::Full]
            .map(|cover| after_flood(cover).0.flood_losses());
        let [none, half, full] = losses;
        assert!(none.homes > 0, "{none:?}");
        assert!(none.repairs > 0.0 && none.stronger > 0.0);
        assert_eq!(half.buildings(), none.buildings());
        let ratio = half.repairs / none.repairs;
        assert!((0.45..0.55).contains(&ratio), "{losses:?}");
        assert_eq!(full, Losses::default());
        assert_eq!(before_flood().flood_losses(), Losses::default());
    }

    #[test]
    fn crews_repair_buildings_once_the_water_is_gone_and_the_city_pays() {
        let (mut city, end) = after_flood(Cover::None);
        let mut idle = City::load(&save(&city)).ok().unwrap();
        city.plan_reconstruction(Some(First::Homes), false);
        let damage = city.reconstruction().damage().clone();
        let mut dry = at(city, end);
        assert_ne!(dry.reconstruction().damage(), &damage, "work begins");
        assert!(dry.reconstruction().is_aided(), "it was a bad flood");
        let (mut paid, mut unpaid) = (0.0, 0.0);
        while dry.tick < end + 250 {
            for (city, sum) in [(&mut dry, &mut paid), (&mut idle, &mut unpaid)] {
                city.step().unwrap();
                if city.tick.is_multiple_of(50) {
                    *sum += city.last_settlement().service_operating_cost;
                }
            }
        }
        let idle = at(idle, end + 250);
        assert_eq!(dry.flood_losses(), Losses::default());
        assert!(worst_condition(&dry) > worst_condition(&idle) + 1.0);
        assert!(paid > unpaid + 100.0, "{paid} {unpaid}");
        assert!(idle.flood_losses().buildings() > 0, "nobody repaired it");
    }

    #[test]
    fn homes_or_firms_come_first() {
        // More damaged buildings than there are crews.
        for first in [First::Homes, First::Firms] {
            let mut city = City::living().ok().unwrap();
            city.settle_buildings();
            let ids = city.buildings().standing().iter().map(|it| it.id.clone());
            for id in ids.collect::<Vec<_>>() {
                city.reconstruction.report(&id, [0.5; 3]);
            }
            let before = city.reconstruction().damage().clone();
            // There is no work on what is as new.
            for building in city.buildings.standing_mut() {
                building.lifecycle = crate::wear::soak(&building.lifecycle, 1.0, 1.0);
            }
            city.plan_reconstruction(Some(first), false);
            city.rebuild();
            let left = city.reconstruction().damage();
            let standing = city.buildings().standing().iter();
            let done = standing.filter(|it| before.get(&it.id) != left.get(&it.id));
            let done: Vec<_> = done.map(|it| is_home(Definitions::stock(), it)).collect();
            assert_eq!(done, [first == First::Homes; CREWS]);
        }
    }

    #[test]
    fn work_waits_while_the_city_does_not_pay_its_bills() {
        let (mut city, end) = after_flood(Cover::None);
        city.plan_reconstruction(Some(First::Homes), false);
        city.tick = end;
        let before = city.reconstruction().damage().clone();
        city.conditions.settlement.unpaid_operating_cost = 1.0;
        city.rebuild();
        assert!(!city.can_rebuild());
        assert_eq!(city.reconstruction().damage(), &before);
        city.conditions.settlement.unpaid_operating_cost = 0.0;
        city.rebuild();
        assert_ne!(city.reconstruction().damage(), &before);
    }

    #[test]
    fn stronger_buildings_lose_half_as_much_and_cost_less_to_insure() {
        let (mut city, end) = after_flood(Cover::None);
        city.plan_reconstruction(Some(First::Homes), true);
        let mut city = at(city, end + 250);
        assert!(city.reconstruction().strengthened() > 0);
        let strong = city.flood_premium(Cover::Full);
        let mut usual = city.clone();
        usual.reconstruction = Reconstruction::default();
        assert!(strong < usual.flood_premium(Cover::Full) * 0.6);
        // The same flood again.
        let start = before_flood().tick;
        let lost = |city: &mut City| {
            city.tick = start;
            while city.flood().is_none() || !city.tick.is_multiple_of(10) {
                city.tick += 1;
            }
            city.tick += 20;
            let sum = |city: &City| {
                let standing = city.buildings().standing().iter();
                standing.fold(0.0, |sum, it| sum + it.lifecycle.condition)
            };
            let before = sum(city);
            city.soak_buildings();
            before - sum(city)
        };
        let (strong, usual) = (lost(&mut city), lost(&mut usual));
        assert!(usual > 0.0);
        assert!(
            (strong / usual - STRONGER_LOSS).abs() < 0.05,
            "{strong} {usual}"
        );
    }

    #[test]
    fn a_loaded_city_goes_on_rebuilding() {
        let (mut city, end) = after_flood(Cover::Half);
        city.plan_reconstruction(Some(First::Firms), true);
        let mut city = at(city, end + 23);
        let mut loaded = City::load(&save(&city)).ok().unwrap();
        assert!(save(&city) == save(&loaded));
        for city in [&mut city, &mut loaded] {
            for _ in 0..200 {
                city.step().unwrap();
            }
        }
        assert!(save(&city) == save(&loaded));
        assert_eq!(city.flood_losses(), Losses::default());
        assert!(city.reconstruction().strengthened() > 0);
    }
}
