//! Protects old buildings, and pays for a part of their repairs.

use super::City;
use crate::building_types::Definition;
use crate::heritage::{CITY_PART, Heritage, HeritageAccess, HeritageRefusal, is_old};
use crate::wear;
use prism_domain::buildings::{Building, LotBuildingStatus};

impl City {
    pub fn heritage(&self) -> &Heritage {
        &self.heritage
    }

    /// Whether players can protect the building in a cell.
    pub fn can_protect(&self, cell: usize) -> Result<(), HeritageRefusal> {
        let building = self.buildings.on_lots().get(&cell);
        if building.is_none_or(|it| it.status != LotBuildingStatus::Occupied) {
            return Err(HeritageRefusal::NoBuilding);
        }
        if let Some(protection) = self.heritage.at(cell) {
            let ends = protection.ends.is_some();
            return ends.then_some(()).ok_or(HeritageRefusal::NoChange);
        }
        if !self
            .old_building(cell)
            .is_some_and(|it| is_old(it.lifecycle.age_ticks))
        {
            return Err(HeritageRefusal::TooNew);
        }
        if self.developers.has_stake(cell) {
            return Err(HeritageRefusal::Developer);
        }
        Ok(())
    }

    /// Protects the building in a cell, or keeps the protection that players wanted to end.
    pub(super) fn do_protect(&mut self, cell: usize) -> Result<(), HeritageRefusal> {
        self.can_protect(cell)?;
        self.heritage.protect(cell, self.tick);
        Ok(())
    }

    /// Lets protection end after the time of notice. Returns when.
    pub(super) fn do_end_protection(&mut self, cell: usize) -> Result<u64, HeritageRefusal> {
        let ends = self.heritage.give_notice(cell, self.tick);
        ends.ok_or(HeritageRefusal::NoChange)
    }

    fn old_building(&self, cell: usize) -> Option<&Building> {
        let width = self.world.terrain().grid.width;
        self.buildings.standing_at(cell, width)
    }

    /// What the city pays each month for the repairs of the building in a cell.
    pub fn heritage_upkeep(&self, cell: usize) -> f64 {
        let building = self.old_building(cell);
        let cost = building.and_then(|it| {
            let typology = self.typology_of(it)?;
            Some(wear::maintenance_cost(it, typology) * CITY_PART)
        });
        cost.unwrap_or(0.0)
    }

    /// The largest building that the rules allow in place of the one in a cell, if it is
    /// larger.
    pub fn larger_allowed(&self, cell: usize) -> Option<&'static Definition> {
        let now = self.buildings.on_lots().get(&cell)?.definition;
        let lot = self.plots.lot_at(cell)?;
        let access = self.person_accessibility();
        let plot = self.plot(lot, &self.land_prices(access), access, &self.leisure());
        let larger = self.definitions.buildings().iter().copied();
        let larger = larger.filter(|kind| lot.takes(kind) && kind.intensity > now.intensity);
        let allowed = larger.filter(|kind| plot.on_lot(kind).legal);
        allowed.max_by_key(|kind| kind.intensity)
    }

    /// Which homes have protected buildings nearby.
    pub fn heritage_access(&self) -> HeritageAccess {
        HeritageAccess::of(&self.heritage, self.streets())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::city::{ClearRefusal, Cleared};
    use crate::heritage::{NOTICE, SIGHTS_EACH};
    use crate::lots::lot_id;
    use crate::redevelopment::Verdict;
    use crate::zones::ZoneKind;
    use prism_domain::compat::city_save::SavedPolicy;

    fn save(city: &City) -> Vec<u8> {
        serde_json::to_vec(&city.saved()).unwrap()
    }

    fn again(city: &City) -> City {
        City::load(&save(city)).ok().unwrap()
    }

    fn after(mut city: City, ticks: u64) -> City {
        for _ in 0..ticks {
            city.step().unwrap();
        }
        city
    }

    /// A town whose first buildings are old enough, and the cell of a home that players can
    /// protect.
    fn old_town() -> (City, usize) {
        let city = after(City::living().ok().unwrap(), 1290);
        let home = protectable(&city, ZoneKind::Residential)[0];
        (city, home)
    }

    fn protectable(city: &City, zone: ZoneKind) -> Vec<usize> {
        let buildings = city.buildings.on_lots().iter();
        let of_zone = buildings.filter(|(_, it)| it.definition.zone == zone);
        let cells = of_zone.map(|(&cell, _)| cell);
        cells
            .filter(|&cell| city.can_protect(cell).is_ok())
            .collect()
    }

    fn condition(city: &City, cell: usize) -> f64 {
        city.old_building(cell).unwrap().lifecycle.condition
    }

    #[test]
    fn only_old_buildings_can_be_protected() {
        let mut young = City::living().ok().unwrap();
        let home = young.sites()[0].cell;
        assert_eq!(young.protect(home), Err(HeritageRefusal::TooNew));
        assert_eq!(young.protect(0), Err(HeritageRefusal::NoBuilding));
        assert_eq!(young.heritage, Heritage::default());

        let (mut city, home) = old_town();
        city.protect(home).unwrap();
        assert_eq!(city.protect(home), Err(HeritageRefusal::NoChange));
        assert_eq!(city.heritage.list().count(), 1);
    }

    #[test]
    fn a_building_that_a_developer_still_pays_for_cannot_be_protected() {
        let mut city = City::living().ok().unwrap();
        // Someone builds on one of the free lots.
        city.treasury.credit(1_000_000.0, "Test".into());
        for site in city.sites().iter().take(8) {
            city.clear(site.cell).unwrap();
        }
        let bound = |city: &City| {
            let mut buildings = city.buildings.on_lots().iter();
            let bound = buildings.find(|(cell, it)| {
                it.status == LotBuildingStatus::Occupied && city.developers.has_stake(**cell)
            });
            bound.map(|(&cell, _)| cell)
        };
        while bound(&city).is_none() {
            city.step().unwrap();
            assert!(city.tick < 3_000, "no developer built anything");
        }
        let cell = bound(&city).unwrap();
        for building in city.buildings.standing_mut() {
            building.lifecycle.age_ticks = 9_000.0;
        }
        assert_eq!(city.protect(cell), Err(HeritageRefusal::Developer));
    }

    #[test]
    fn nobody_can_tear_down_a_protected_building() {
        let (mut city, home) = old_town();
        city.protect(home).unwrap();
        let before = save(&city);
        assert_eq!(city.clear(home), Err(ClearRefusal::Protected));
        assert_eq!(save(&city), before);
        let mut free = old_town().0;
        assert_eq!(
            free.clear(home),
            Ok(Cleared::Building(ZoneKind::Residential))
        );
    }

    /// Lets people build more on all land for homes.
    fn allow_more(city: &mut City) {
        let policy = SavedPolicy {
            density_bonus: 1.0,
            ..*city.policy.state()
        };
        city.set_policy(policy).unwrap();
    }

    #[test]
    fn developers_leave_protected_buildings_alone() {
        let (mut city, _) = old_town();
        allow_more(&mut city);
        let access = 1.0;
        let width = city.world.terrain().grid.width;
        let decisions = |city: &City| city.redevelopment(access).decisions;
        // Developers do not look at a lot in every month.
        while decisions(&city).is_empty() {
            assert!(city.tick < 5_000, "nobody wants to rebuild");
            city = after(city, 50);
        }
        let (lot, before) = decisions(&city).remove(0);
        assert_ne!(before, Verdict::Protected);
        let homes = city.sites().into_iter().map(|it| it.cell);
        let home = homes.into_iter().find(|&it| lot_id(it, width) == lot);
        city.protect(home.unwrap()).unwrap();
        let after = decisions(&city).into_iter().find(|it| it.0 == lot);
        assert_eq!(after, Some((lot, Verdict::Protected)));
    }

    #[test]
    fn the_city_pays_for_repairs_and_the_building_lasts_longer() {
        let (mut city, home) = old_town();
        let without = after(again(&city), 250);
        city.protect(home).unwrap();
        let upkeep = city.heritage_upkeep(home);
        assert!((300.0..400.0).contains(&upkeep), "{upkeep}");
        let with = after(city, 250);
        assert!(condition(&with, home) > condition(&without, home) + 0.5);
        assert!(with.treasury.balance() < without.treasury.balance());
        // Repairs are paid for when the month ends.
        assert!(after(with, 20).heritage.saved(1).unwrap().owed > 300.0);
    }

    #[test]
    fn homes_near_protected_buildings_are_better_to_live_in() {
        let (mut city, home) = old_town();
        let access = city.person_accessibility();
        let quality = |city: &City| {
            let lot = city.plots.lot_at(home).unwrap();
            let conditions = city.lot_conditions(lot, access, &city.leisure());
            conditions.neighborhood_quality
        };
        let before = quality(&city);
        city.protect(home).unwrap();
        assert!(quality(&city) > before);
    }

    #[test]
    fn visitors_come_to_see_them() {
        let (mut city, home) = old_town();
        let (all, near) = (city.interest(), city.sights_near(home));
        city.protect(home).unwrap();
        assert!(city.interest().visitors() > all.visitors());
        assert_eq!(city.sights_near(home), near + SIGHTS_EACH);
    }

    #[test]
    fn protection_ends_after_notice_unless_players_keep_it() {
        let (mut city, home) = old_town();
        city.protect(home).unwrap();
        let ends = city.end_protection(home).unwrap();
        assert_eq!(ends, city.tick + NOTICE);
        assert_eq!(city.end_protection(home), Err(HeritageRefusal::NoChange));
        assert_eq!(city.clear(home), Err(ClearRefusal::Protected));
        let mut kept = again(&city);
        kept.protect(home).unwrap();
        let mut ended = after(city, NOTICE);
        assert_eq!(ended.heritage.at(home), None);
        assert!(ended.clear(home).is_ok());
        let kept = after(kept, NOTICE);
        assert!(kept.heritage.at(home).is_some_and(|it| it.ends.is_none()));
    }

    #[test]
    fn players_see_what_the_rules_would_allow_instead() {
        let (mut city, _) = old_town();
        let homes = protectable(&city, ZoneKind::Residential);
        // Where people hardly get anywhere, homes stay small.
        for &home in &homes {
            city.travel.reached_mut().note([home; 2], 500.0, 0.0);
        }
        let quiet = homes.iter().find(|&&it| city.larger_allowed(it).is_none());
        let quiet = *quiet.unwrap();
        allow_more(&mut city);
        let larger = city.larger_allowed(quiet).unwrap();
        let now = city.buildings.on_lots()[&quiet].definition;
        assert!(larger.resident_capacity > now.resident_capacity);
        assert_eq!(city.larger_allowed(0), None);
    }

    #[test]
    fn a_loaded_city_goes_on_in_the_same_way() {
        let (mut city, _) = old_town();
        assert!(city.saved().city.heritage.is_none());
        let homes = protectable(&city, ZoneKind::Residential);
        let shops = protectable(&city, ZoneKind::Commercial);
        for &cell in homes.iter().take(2).chain(shops.first()) {
            city.protect(cell).unwrap();
        }
        city.end_protection(homes[0]).unwrap();
        let city = after(city, 33);
        assert_eq!(save(&again(&city)), save(&city));
        let (loaded, city) = (after(again(&city), 300), after(city, 300));
        assert_eq!(save(&loaded), save(&city));
    }

    #[test]
    fn impossible_protection_is_refused() {
        let (mut city, home) = old_town();
        city.protect(home).unwrap();
        let loads = |change: &dyn Fn(&mut prism_domain::heritage::SavedHeritage)| {
            let mut save = city.saved();
            change(save.city.heritage.as_mut().unwrap());
            City::load(&serde_json::to_vec(&save).unwrap()).is_ok()
        };
        let now = city.tick;
        assert!(loads(&|_| ()));
        assert!(loads(&|it| it.buildings[0].ends = Some(now + NOTICE)));
        assert!(!loads(&|it| it.buildings[0].ends = Some(now + NOTICE + 1)));
        assert!(!loads(&|it| it.buildings[0].ends = Some(now)));
        assert!(!loads(&|it| it.buildings[0].since = now + 1));
        assert!(!loads(&|it| it.buildings[0].x = 0.0));
        assert!(!loads(&|it| it.buildings.push(it.buildings[0])));
        assert!(!loads(&|it| it.owed = -1.0));
    }
}
