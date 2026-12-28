//! Pays families for their children.

use super::City;
use crate::family_allowance::{Allowance, CITY_SHARE, FamilyAllowance, each};
use crate::homes::{Incomes, MinimumWage};
use crate::households::children_of;

impl City {
    pub fn family_allowance(&self) -> &FamilyAllowance {
        &self.family_allowance
    }

    /// Changes what families get from the next month on.
    pub(super) fn do_support_families(&mut self, allowance: Allowance) {
        self.family_allowance.choose(allowance);
    }

    /// What they get now. A city that did not pay all its bills of the last month gives
    /// nothing.
    pub fn paid_allowance(&self) -> Allowance {
        if self.conditions.settlement.unpaid_operating_cost > 0.0 {
            return Allowance::None;
        }
        self.family_allowance.allowance()
    }

    /// Children who live with their parents. It can be a fraction, as households are counted
    /// in groups.
    pub fn children(&self) -> f64 {
        let groups = self.households.groups();
        groups.fold(0.0, |sum, (_, kind, households)| {
            sum + households * children_of(kind)
        })
    }

    /// What this allowance would cost the city in a month, with the children of now.
    pub fn allowance_cost(&self, allowance: Allowance) -> f64 {
        each(allowance) * self.children() * CITY_SHARE
    }

    /// What people would earn and get with these rules.
    pub fn incomes_with(&self, wage: Option<MinimumWage>, allowance: Allowance) -> Incomes {
        Incomes::with(wage).and_for_each_child(each(allowance))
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
        let cohorts = city.households.saved().cohorts.into_iter();
        cohorts.fold(0.0, |sum, it| {
            sum + it.households * (it.savings - it.debt) / 100.0
        })
    }

    #[test]
    fn families_get_money_and_the_city_pays_a_part() {
        let mut city = City::living().ok().unwrap();
        pass(&mut city, 50);
        let children = city.children();
        assert!(children > 1.0);
        let mut other = city.clone();
        city.support_families(Allowance::Large);
        let poor = |city: &City| city.wealth().all.poor;
        assert!(poor(&city) <= poor(&other));
        pass(&mut city, 100);
        pass(&mut other, 100);
        assert!(wealth(&city) > wealth(&other));
        let less = other.treasury.balance() - city.treasury.balance();
        let month = city.allowance_cost(Allowance::Large);
        assert!(less > 0.5 * month && less < 2.5 * month, "{less}, {month}");
    }

    #[test]
    fn a_city_that_does_not_pay_its_bills_gives_nothing() {
        let mut city = City::living().ok().unwrap();
        city.support_families(Allowance::Small);
        assert_eq!(city.paid_allowance(), Allowance::Small);
        city.conditions.settlement.unpaid_operating_cost = 1.0;
        assert_eq!(city.paid_allowance(), Allowance::None);
    }

    #[test]
    fn a_loaded_city_goes_on_in_the_same_way() {
        let mut city = City::living().ok().unwrap();
        assert!(!save(&city).contains("familyAllowance"));
        city.support_families(Allowance::Small);
        pass(&mut city, 60);
        let mut loaded = City::load(save(&city).as_bytes()).unwrap();
        assert_eq!(loaded.family_allowance(), city.family_allowance());
        pass(&mut city, 200);
        pass(&mut loaded, 200);
        assert_eq!(save(&loaded), save(&city));
        let mut bad = serde_json::to_value(city.saved()).unwrap();
        bad["familyAllowance"]["owed"] = serde_json::json!(-5);
        let refused = City::load(bad.to_string().as_bytes());
        assert_eq!(refused.err(), Some(CityError::FamilyAllowance));
    }
}
