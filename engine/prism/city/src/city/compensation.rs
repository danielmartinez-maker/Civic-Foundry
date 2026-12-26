//! What it costs to tear down buildings of others.

use prism_domain::buildings::LotBuildingStatus;
use prism_world::js_math::clamp01;

use super::{City, ClearRefusal};
use crate::compensation::{COMPENSATION, Compensation};

impl City {
    /// What the city would have to pay now to tear down the building in a cell. Buildings
    /// of the city cost nothing. `None` if there is no building on a lot.
    pub fn compensation(&self, cell: usize) -> Option<Compensation> {
        let building = self.buildings.on_lots().get(&cell)?;
        if self.public_homes.is_at(cell) {
            return Some(Compensation::default());
        }
        if building.status == LotBuildingStatus::Construction {
            let (start, end) = (building.construction_started_tick, building.completion_tick);
            let ticks = |tick: u64| tick.saturating_sub(start) as f64;
            let built = clamp01(ticks(self.tick) / f64::max(1.0, ticks(end)));
            let spent = building.definition.base_construction_cost * built;
            return Some(Compensation::of(spent, 0.0));
        }
        let mut firms = self.economy.firms();
        let firm = firms.find(|firm| firm.cell == cell && !firm.is_closed());
        let workers = firm.map_or(0.0, |firm| f64::from(firm.filled_jobs));
        let people = self.households.people_at(cell) + workers;
        let worth = self.worth_at(cell).unwrap_or(0.0);
        Some(Compensation::of(worth, people))
    }

    /// Pays for the building in a cell, or changes nothing.
    pub(super) fn compensate(&mut self, cell: usize) -> Result<(), ClearRefusal> {
        let price = self.compensation(cell).unwrap_or_default();
        if price.total() <= 0.0 {
            return Ok(());
        }
        self.treasury
            .try_debit(price.total(), COMPENSATION.to_owned())
            .map_err(|_| ClearRefusal::InsufficientFunds)?;
        let owner = self.owner_at(cell);
        // Owners get an account at the end of a month. What they had before is not known.
        if let Some(owner) = owner {
            let cents = (price.worth * 100.0) as i64;
            self.property.ledger.compensate(&owner.owner_id, cents);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::compensation::MOVING;
    use crate::zones::ZoneKind;

    fn town() -> City {
        let mut city = City::living().ok().unwrap();
        for _ in 0..200 {
            city.step().unwrap();
        }
        city
    }

    fn building(city: &City, zone: ZoneKind) -> usize {
        let mut lots = city.buildings().on_lots().iter();
        let is_used =
            |cell| city.households().people_at(cell) > 1.0 || zone != ZoneKind::Residential;
        *lots
            .find(|it| it.1.definition.zone == zone && is_used(*it.0))
            .unwrap()
            .0
    }

    #[test]
    fn owners_get_what_a_building_is_worth_and_residents_help_with_moving() {
        let mut city = town();
        let home = building(&city, ZoneKind::Residential);
        let price = city.compensation(home).unwrap();
        println!("PRICE {price:?}");
        assert!(price.worth > 1_000.0, "{price:?}");
        let people = city.households().people_at(home);
        assert_eq!(price.moving, (people * MOVING).round());
        let cash = city.treasury.balance();
        city.tear_down(home).unwrap();
        assert_eq!(city.treasury.balance(), cash - price.total());
        let last = city.treasury.postings().last().unwrap();
        assert_eq!(
            (last.amount, last.reason.as_str()),
            (-price.total(), COMPENSATION)
        );
        assert_eq!(city.compensation(home), None);
    }

    #[test]
    fn workers_of_a_shop_get_help_too() {
        let city = town();
        let mut firms = city.economy().firms();
        let firm = firms
            .find(|it| it.filled_jobs > 0 && !it.is_closed())
            .unwrap();
        let price = city.compensation(firm.cell).unwrap();
        println!("PRICE {price:?}");
        assert_eq!(price.moving, f64::from(firm.filled_jobs) * MOVING);
        assert!(price.worth > 1_000.0);
    }

    #[test]
    fn a_city_without_money_tears_nothing_down() {
        let mut city = town();
        let home = building(&city, ZoneKind::Residential);
        let cash = city.treasury.balance();
        city.treasury.try_debit(cash - 1.0, "Test".into()).unwrap();
        let before = city.saved();
        assert_eq!(city.tear_down(home), Err(ClearRefusal::InsufficientFunds));
        let json = |it| serde_json::to_string(&it).unwrap();
        assert_eq!(json(city.saved()), json(before));
    }

    #[test]
    fn everything_that_the_city_owns_is_free() {
        let mut city = town();
        let park = city.zones().cells().iter().position(Option::is_none);
        assert_eq!(city.compensation(park.unwrap()), None);
        let home = building(&city, ZoneKind::Residential);
        city.public_homes.add(home);
        assert_eq!(city.compensation(home), Some(Compensation::default()));
        let cash = city.treasury.balance();
        city.tear_down(home).unwrap();
        assert_eq!(city.treasury.balance(), cash);
    }

    #[test]
    fn the_owner_of_the_land_gets_the_money() {
        let mut city = town();
        let is_known = |city: &City| {
            let mut lots = city.buildings.on_lots().keys();
            lots.find_map(|&cell| Some((cell, city.owner_at(cell)?)))
        };
        while is_known(&city).is_none() {
            city.step().unwrap();
            assert!(city.tick < 2_000, "nobody has an account");
        }
        let (cell, before) = is_known(&city).unwrap();
        let price = city.compensation(cell).unwrap();
        city.tear_down(cell).unwrap();
        let after = city.property.ledger.account_of(&before.owner_id).unwrap();
        let wealth = |it: &prism_domain::property::SavedOwner| it.cash - it.debt;
        assert_eq!(wealth(&after) - wealth(&before), price.worth as i64 * 100);
        let loaded = City::load(&serde_json::to_vec(&city.saved()).unwrap());
        assert!(loaded.is_ok());
    }

    #[test]
    fn worn_buildings_are_worth_less() {
        let mut city = town();
        let home = building(&city, ZoneKind::Residential);
        let before = city.compensation(home).unwrap();
        for building in city.buildings.standing_mut() {
            building.lifecycle.condition = 5.0;
            building.lifecycle.maintenance_backlog += 500.0;
        }
        let after = city.compensation(home).unwrap();
        assert!(after.worth < before.worth, "{after:?} {before:?}");
        assert_eq!(after.moving, before.moving);
    }
}
