//! What a limit on rents does to homes, renters and owners.

use std::collections::BTreeMap;

use super::City;
use crate::homes::Tenure;
use crate::households::Group;
use crate::rent_limit::{RentLimit, Rise};

/// What renters pay less than the market asks for, in a month.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct HeldRents {
    /// Those who pay less.
    pub households: f64,
    pub amount: f64,
}

impl City {
    pub fn rent_limit(&self) -> &RentLimit {
        &self.rent_limit
    }

    /// Changes how much rents may rise, between two ticks. It counts from the rents that
    /// people pay now.
    pub(super) fn do_limit_rents(&mut self, rise: Option<Rise>) {
        self.reprice_homes();
        self.rent_limit.choose(rise);
        self.follow_rents();
        self.reprice_homes();
    }

    /// Lets the limit know what homes of private owners cost.
    pub(super) fn follow_rents(&mut self) {
        let rentals = self.market.buildings().map(|(rental, ..)| rental);
        let private = rentals.filter(|it| !self.public_homes.is_at(it.address.cell));
        let rents: BTreeMap<_, _> = private.map(|it| (it.address, it.monthly_cost)).collect();
        self.rent_limit.follow(&rents, self.tick);
    }

    /// What the limit saves for renters in the whole city, or in the building in a cell.
    pub fn held_rents(&self, cell: Option<usize>) -> HeldRents {
        let mut held = HeldRents::default();
        for Group {
            home, households, ..
        } in self.households.groups()
        {
            if home.tenure != Tenure::Renter || cell.is_some_and(|it| it != home.address.cell) {
                continue;
            }
            let offer = self.market.offer(home.address, home.tenure);
            let less = offer.map_or(0.0, |it| it.held_back);
            if less > 0.0 {
                held.households += households;
                held.amount += households * less;
            }
        }
        held
    }

    /// By how much less owners can repair in each building, as if so many people did not
    /// pay for it.
    pub(super) fn held_upkeep(&self) -> BTreeMap<usize, f64> {
        let mut people = BTreeMap::new();
        for (home, amount) in self.households.housed() {
            if home.tenure != Tenure::Renter {
                continue;
            }
            let offer = self.market.offer(home.address, home.tenure);
            let Some(offer) = offer.filter(|it| it.held_back > 0.0) else {
                continue;
            };
            let share = offer.held_back / (offer.monthly_cost + offer.held_back);
            *people.entry(home.address.cell).or_default() += amount * share;
        }
        people
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::building_types::DEFINITIONS;
    use crate::homes::Address;
    use crate::zones::ZoneKind;

    fn town() -> City {
        City::living().ok().unwrap()
    }

    fn pass(city: &mut City, months: u64) {
        let end = (city.tick / 50 + months) * 50;
        while city.tick < end {
            city.step().unwrap();
        }
    }

    fn again(city: &City) -> City {
        let save = serde_json::to_vec(&city.saved()).unwrap();
        City::load(&save).ok().unwrap()
    }

    fn rents(city: &City) -> BTreeMap<Address, f64> {
        let rentals = city.market().buildings().map(|(rental, ..)| rental);
        rentals.map(|it| (it.address, it.monthly_cost)).collect()
    }

    #[test]
    fn rents_stay_as_they_are_while_those_of_others_rise() {
        let mut free = town();
        pass(&mut free, 1);
        let mut limited = again(&free);
        limited.limit_rents(Some(Rise::None));
        let first = rents(&limited);
        let [mut poor, mut poor_limited] = [0.0; 2];
        for _ in 0..18 {
            pass(&mut free, 1);
            pass(&mut limited, 1);
            poor += free.wealth().all.share();
            poor_limited += limited.wealth().all.share();
        }
        let market = rents(&free);
        let now = rents(&limited);
        let mut risen = 0;
        for (address, rent) in &first {
            let Some(now) = now.get(address) else {
                continue;
            };
            assert!(*now <= rent + 0.01, "{now} {rent}");
            risen += usize::from(market.get(address).is_some_and(|it| *it > rent + 50.0));
        }
        assert!(risen > 5, "rents do not rise: {risen}");
        let held = limited.held_rents(None);
        assert!(held.households > 5.0 && held.amount / held.households > 20.0);
        assert_eq!(free.held_rents(None), HeldRents::default());
        // Fewer are poor with rents that stay, if not in each month.
        assert!(poor_limited < poor, "{poor_limited} {poor}");
    }

    #[test]
    fn rents_go_up_at_once_when_the_limit_ends() {
        let mut city = town();
        pass(&mut city, 1);
        city.limit_rents(Some(Rise::None));
        pass(&mut city, 12);
        let before = rents(&city);
        let held = city.held_rents(None).amount;
        assert!(held > 0.0);
        city.limit_rents(None);
        assert_eq!(city.held_rents(None).amount, 0.0);
        let after = rents(&city);
        assert!(before.iter().any(|(at, rent)| after[at] > rent + 20.0));
        assert!(before.iter().all(|(at, rent)| after[at] >= *rent));
        assert!(city.saved().city.rent_limit.is_none());
    }

    #[test]
    fn a_new_rule_starts_from_what_people_pay() {
        let mut city = town();
        pass(&mut city, 1);
        city.limit_rents(Some(Rise::None));
        pass(&mut city, 12);
        // Owners found out this month what they could ask for.
        city.reprice_homes();
        let before = rents(&city);
        city.limit_rents(Some(Rise::FivePercent));
        for (address, rent) in rents(&city) {
            assert!((rent - before[&address]).abs() < 0.01, "{rent}");
        }
    }

    #[test]
    fn owners_who_earn_less_repair_less() {
        let mut free = town();
        pass(&mut free, 1);
        let mut limited = again(&free);
        limited.limit_rents(Some(Rise::None));
        pass(&mut limited, 18);
        let mut other = again(&limited);
        other.rent_limit.choose(None);
        other.reprice_homes();
        assert!(!limited.held_upkeep().is_empty() && other.held_upkeep().is_empty());
        let condition = |city: &City| {
            let standing = city.buildings().standing().iter();
            standing.fold(0.0, |sum, it| sum + it.lifecycle.systems_condition)
        };
        let tick = limited.tick;
        limited.age_buildings(tick).unwrap();
        other.age_buildings(tick).unwrap();
        assert!(condition(&limited) < condition(&other));
    }

    #[test]
    fn developers_count_with_less_rent() {
        let mut city = town();
        pass(&mut city, 1);
        let kind = DEFINITIONS.iter();
        let kind = kind.clone().find(|it| it.zone == ZoneKind::Residential);
        let rent = |city: &mut City| {
            let access = city.person_accessibility();
            let (prices, leisure) = (city.land_prices(access), city.leisure());
            let mut cells = 0..city.world.terrain().buildable.len();
            let lot = cells.find_map(|cell| {
                let lot = city.plots.lot_at(cell)?;
                (lot.zone == ZoneKind::Residential).then_some(lot)
            });
            let plot = city.plot(lot.unwrap(), &prices, access, &leisure);
            plot.on_lot(kind.unwrap()).achievable_rent
        };
        let before = rent(&mut city);
        city.limit_rents(Some(Rise::None));
        assert!((rent(&mut city) / before - 0.9).abs() < 1e-9);
    }

    #[test]
    fn the_city_sets_the_rents_of_its_own_homes() {
        let mut city = town();
        pass(&mut city, 1);
        city.limit_rents(Some(Rise::TwoPercent));
        let known = city.saved().city.rent_limit.unwrap().buildings.len();
        assert_eq!(known, city.market().buildings().count());
        let public = city.market().buildings().next().unwrap().0.address;
        city.rent_limit.follow(&BTreeMap::new(), city.tick);
        assert_eq!(city.rent_limit.most(public, city.tick), None);
    }

    #[test]
    fn a_loaded_city_goes_on_with_its_limit() {
        let mut city = town();
        pass(&mut city, 1);
        city.limit_rents(Some(Rise::TwoPercent));
        pass(&mut city, 3);
        for _ in 0..20 {
            city.step().unwrap();
        }
        let mut loaded = again(&city);
        assert_eq!(loaded.rent_limit(), city.rent_limit());
        pass(&mut city, 6);
        pass(&mut loaded, 6);
        assert_eq!(loaded.rent_limit(), city.rent_limit());
        let mut save = serde_json::to_value(city.saved()).unwrap();
        let buildings = save["rentLimit"]["buildings"].as_object_mut().unwrap();
        buildings.values_mut().next().unwrap()["rent"] = (-5.0).into();
        assert!(City::load(save.to_string().as_bytes()).is_err());
    }
}
