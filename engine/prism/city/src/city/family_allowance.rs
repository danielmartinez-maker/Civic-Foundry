//! Pays families for their children.

use super::City;
use crate::family_allowance::{Allowance, CITY_SHARE, Families, FamilyAllowance, Promise, each};
use crate::homes::{Band, Incomes, MinimumWage};

impl City {
    pub fn family_allowance(&self) -> &FamilyAllowance {
        &self.family_allowance
    }

    /// Changes what families get from the next month on.
    pub(super) fn do_support_families(&mut self, allowance: Allowance) {
        self.family_allowance.choose(allowance);
    }

    /// Changes who gets it from the next month on.
    pub(super) fn do_support_only(&mut self, families: Families) {
        self.family_allowance.give_to(families);
    }

    /// What they get now. A city that did not pay all its bills of the last month gives
    /// nothing.
    pub fn paid_allowance(&self) -> Promise {
        let promise = self.family_allowance.promise();
        if self.conditions.settlement.unpaid_operating_cost > 0.0 {
            return Promise {
                allowance: Allowance::None,
                ..promise
            };
        }
        promise
    }

    /// Children who live with their parents, in these families.
    pub fn children(&self, families: Families) -> f64 {
        let groups = self.households.groups();
        let those = groups.filter(|it| families == Families::All || it.home.band == Band::Lower);
        those.fold(0.0, |sum, it| sum + it.people.children)
    }

    /// What this would cost the city in a month, with the children of now.
    pub fn allowance_cost(&self, promise: Promise) -> f64 {
        each(promise.allowance) * self.children(promise.families) * CITY_SHARE
    }

    /// What people would earn and get with these rules.
    pub fn incomes_with(&self, wage: Option<MinimumWage>, promise: Promise) -> Incomes {
        Incomes::with(wage)
            .and_for_each_child(each(promise.allowance), promise.families == Families::Poor)
            .at_wages(self.economy.markets().wages)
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

    fn save(city: &City) -> String {
        serde_json::to_string(&city.saved()).unwrap()
    }

    /// What all households have, less what they owe, in dollars.
    fn wealth(city: &City) -> f64 {
        city.households.wealth() as f64 / 100.0
    }

    #[test]
    fn families_get_money_and_the_city_pays_a_part() {
        let mut city = City::living().ok().unwrap();
        pass(&mut city, 50);
        let children = city.children(Families::All);
        assert!(children > 1.0);
        let mut other = city.clone();
        city.support_families(Allowance::Large);
        let poor = |city: &City| city.wealth().all.poor;
        assert!(poor(&city) <= poor(&other));
        pass(&mut city, 100);
        pass(&mut other, 100);
        assert!(wealth(&city) > wealth(&other));
        let less = other.treasury.balance() - city.treasury.balance();
        let month = city.allowance_cost(city.family_allowance.promise());
        assert!(less > 0.5 * month && less < 2.5 * month, "{less}, {month}");
    }

    #[test]
    fn only_families_with_low_incomes_get_it_if_the_city_wants_that() {
        let mut city = City::living().ok().unwrap();
        pass(&mut city, 50);
        let months = |city: &City| {
            let all = city.households.all();
            let months = all.filter_map(|it| city.household_month(it.number));
            months
                .map(|it| (it.home.band, it.allowance))
                .collect::<Vec<_>>()
        };
        city.support_families(Allowance::Large);
        let all = months(&city);
        let richer = |it: &&(Band, i64)| it.0 != Band::Lower;
        assert!(all.iter().filter(richer).any(|it| it.1 > 0));
        let poor_now = city.wealth().all.poor;
        let cost = city.allowance_cost(city.paid_allowance());
        city.support_only(Families::Poor);
        let poor = months(&city);
        for (now, before) in poor.iter().zip(&all) {
            let expected = if now.0 == Band::Lower { before.1 } else { 0 };
            assert_eq!(now.1, expected);
        }
        let less = city.allowance_cost(city.paid_allowance());
        let paid = poor.iter().map(|it| it.1).sum::<i64>() as f64 / 100.0;
        assert!((less - paid * CITY_SHARE).abs() < 1e-6, "{less}, {paid}");
        assert!(less < cost);
        assert!(city.wealth().all.poor >= poor_now);
    }

    #[test]
    fn a_city_that_does_not_pay_its_bills_gives_nothing() {
        let mut city = City::living().ok().unwrap();
        city.support_families(Allowance::Small);
        assert_eq!(city.paid_allowance().allowance, Allowance::Small);
        city.conditions.settlement.unpaid_operating_cost = 1.0;
        assert_eq!(city.paid_allowance().allowance, Allowance::None);
    }

    #[test]
    fn a_loaded_city_goes_on_in_the_same_way() {
        let mut city = City::living().ok().unwrap();
        assert!(!save(&city).contains("familyAllowance"));
        city.support_families(Allowance::Small);
        city.support_only(Families::Poor);
        pass(&mut city, 60);
        let mut loaded = City::load(save(&city).as_bytes()).unwrap();
        assert_eq!(loaded.family_allowance(), city.family_allowance());
        pass(&mut city, 200);
        pass(&mut loaded, 200);
        assert_eq!(save(&loaded), save(&city));
        let mut bad = serde_json::to_value(city.saved()).unwrap();
        bad["familyAllowance"]["owed"] = serde_json::json!(-5);
        let refused = City::load(bad.to_string().as_bytes());
        assert_eq!(refused.err(), Some(CityError::Damaged("family allowance")));
    }
}
