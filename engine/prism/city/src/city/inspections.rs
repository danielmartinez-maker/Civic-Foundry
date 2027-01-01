//! Inspectors at work in a city.

use std::collections::{BTreeMap, BTreeSet};

use prism_domain::buildings::{Building, BuildingStatus};
use prism_domain::error::P2AError;

use super::City;
use crate::inspections::{
    ENOUGH, Inspections, Strictness, Visits, help_cost, least_condition, repaired, visit_cost,
    visits_a_month,
};

/// Whether an owner has to look after a building.
fn is_in_use(building: &Building) -> bool {
    use BuildingStatus::{Abandoned, Occupied, Vacant};
    matches!(building.status, Occupied | Vacant | Abandoned)
}

impl City {
    pub fn inspections(&self) -> &Inspections {
        &self.inspections
    }

    /// Hires inspectors or sends them home.
    pub(super) fn do_plan_inspections(&mut self, visits: Visits, strictness: Strictness) {
        self.inspections.plan(visits, strictness);
    }

    /// Pays for repairs that owners cannot pay from now on, or no longer.
    pub(super) fn do_help_with_repairs(&mut self, helps: bool) {
        self.inspections.help(helps);
    }

    /// Whether inspectors check a building. The city looks after its own.
    fn is_inspected(&self, building: &Building) -> bool {
        let is_public = self
            .cell_of(building)
            .is_some_and(|cell| self.public_homes.is_at(cell));
        is_in_use(building) && !is_public
    }

    /// How many buildings are in a worse condition than inspectors who are so strict ask
    /// for, and how many they check at all.
    pub fn below_standard(&self, strictness: Strictness) -> (usize, usize) {
        let least = least_condition(strictness);
        let all = self.buildings.standing().iter();
        let all = all.filter(|it| self.is_inspected(it));
        all.fold((0, 0), |(bad, count), it| {
            (bad + usize::from(it.lifecycle.condition < least), count + 1)
        })
    }

    /// What so many inspectors cost each month.
    pub fn inspection_cost(&self, visits: Visits) -> f64 {
        let (_, all) = self.below_standard(Strictness::default());
        visit_cost(visits_a_month(visits, all))
    }

    /// A month of the inspectors. First comes what owners had time to repair until now.
    pub(super) fn inspect_buildings(&mut self, tick: u64) -> Result<(), P2AError> {
        if self.inspections.visits() == Visits::None {
            return Ok(());
        }
        self.settle_buildings();
        let earning = self.earning_shares()?;
        let strictness = self.inspections.strictness();
        let least = least_condition(strictness);
        let standing = self.buildings.standing().iter().enumerate();
        let checked: BTreeMap<String, usize> = standing
            .filter(|(_, it)| self.is_inspected(it))
            .map(|(at, it)| (it.id.clone(), at))
            .collect();
        // Those who renovate do more than any inspector asks for.
        self.inspections.keep(|id| checked.contains_key(id));
        // A city that did not pay its bills helps nobody.
        let helps = self.inspections.helps() && self.can_rebuild();
        for id in self.inspections.due(tick) {
            let at = checked[&id];
            let building = self.buildings.edit(at);
            if building.lifecycle.condition >= least {
                self.inspections.close(&id, false);
            } else if earning[at] >= ENOUGH {
                building.lifecycle = repaired(&building.lifecycle, strictness);
                self.inspections.close(&id, true);
            } else if helps {
                let floor = building.gross_floor_area_m2;
                let cost = help_cost(floor, &building.lifecycle, strictness);
                building.lifecycle = repaired(&building.lifecycle, strictness);
                self.inspections.aid(&id, cost);
            } else {
                let floor = building.gross_floor_area_m2 * earning[at];
                self.inspections.punish(&id, floor, tick);
            }
        }
        if !self.can_rebuild() {
            return Ok(());
        }
        let ids: Vec<_> = checked.keys().map(String::as_str).collect();
        let seen: BTreeSet<_> = self.inspections.round(&ids).into_iter().collect();
        for id in seen {
            let condition = self.buildings.standing()[checked[id]].lifecycle.condition;
            if condition < least {
                self.inspections.order(id, tick);
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::city::CityError;

    fn json(city: &City) -> serde_json::Value {
        serde_json::to_value(city.saved()).unwrap()
    }

    fn load(save: &serde_json::Value) -> Result<City, CityError> {
        City::load(save.to_string().as_bytes())
    }

    /// The living town after so many months, with all buildings in this condition.
    fn worn_town(condition: f64) -> City {
        let mut city = City::living().ok().unwrap();
        city.treasury.credit(1e6, "Test".to_owned());
        city.settle_buildings();
        for building in city.buildings.edit_all() {
            let lifecycle = &mut building.lifecycle;
            lifecycle.condition = condition;
            lifecycle.structural_condition = condition;
            lifecycle.systems_condition = condition;
            lifecycle.exterior_condition = condition;
        }
        city
    }

    fn pass(city: &mut City, ticks: usize) {
        for _ in 0..ticks {
            city.step().unwrap();
        }
    }

    fn average(city: &City) -> f64 {
        let all = city.buildings().standing();
        all.iter().fold(0.0, |sum, it| sum + it.lifecycle.condition) / all.len() as f64
    }

    #[test]
    fn owners_repair_what_inspectors_find_or_pay_for_it() {
        let mut city = worn_town(66.0);
        let mut other = city.clone();
        city.plan_inspections(Visits::Many, Strictness::Usual);
        pass(&mut city, 40);
        let orders = city.inspections().orders().len();
        assert_eq!(orders, visits_a_month(Visits::Many, 40));
        pass(&mut city, 460);
        pass(&mut other, 500);
        let inspections = city.inspections();
        assert!(inspections.repaired() > 0);
        // Nobody gets rich with fines.
        let visits = city.inspection_cost(Visits::Many) * 10.0;
        let fined = inspections.fined();
        assert!(fined > 0.0 && fined < visits, "{fined} {visits}");
        assert!(average(&city) > average(&other) + 2.0);
        let is_told = |save: serde_json::Value| save.to_string().contains("Fines of inspectors");
        assert!(is_told(json(&city)) && !is_told(json(&other)));
    }

    #[test]
    fn the_city_repairs_what_owners_cannot_pay() {
        let mut city = worn_town(66.0);
        city.plan_inspections(Visits::Many, Strictness::Usual);
        pass(&mut city, 210);
        let mut helped = city.clone();
        helped.help_with_repairs(true);
        let mut poor = helped.clone();
        pass(&mut city, 490);
        pass(&mut helped, 490);
        let fined = |city: &City| city.inspections().fined();
        assert!(fined(&helped) < fined(&city));
        assert!(helped.inspections().repaired() > city.inspections().repaired());
        assert!(average(&helped) > average(&city));
        let aided = helped.inspections().aided();
        assert!(aided > 0.0 && city.inspections().aided() == 0.0);
        let less = city.treasury.balance() - helped.treasury.balance();
        assert!(less > 0.5 * aided, "{less}, {aided}");
        // Without money for its own bills, it helps nobody.
        poor.conditions.settlement.unpaid_operating_cost = 1.0;
        poor.inspect_buildings(poor.tick + 100).unwrap();
        assert_eq!(poor.inspections().aided(), 0.0);
        let save = json(&helped);
        let again = load(&save).ok().unwrap();
        assert_eq!(again.inspections(), helped.inspections());
    }

    #[test]
    fn good_buildings_get_no_orders() {
        let mut city = worn_town(95.0);
        city.plan_inspections(Visits::Many, Strictness::Strict);
        pass(&mut city, 400);
        assert!(city.inspections().orders().is_empty());
        assert_eq!(city.below_standard(Strictness::Strict).0, 0);
    }

    #[test]
    fn inspectors_cost_money_and_leave_with_their_orders() {
        let mut city = worn_town(66.0);
        assert_eq!(city.inspection_cost(Visits::None), 0.0);
        let cost = |visits| city.inspection_cost(visits);
        assert!(cost(Visits::Few) > 0.0 && cost(Visits::Many) > cost(Visits::Few));
        city.plan_inspections(Visits::Many, Strictness::Usual);
        pass(&mut city, 60);
        assert!(!city.inspections().orders().is_empty());
        city.plan_inspections(Visits::None, Strictness::Usual);
        assert!(city.inspections().orders().is_empty());
    }

    #[test]
    fn a_loaded_city_goes_on_with_its_inspections() {
        let mut city = worn_town(66.0);
        assert!(json(&city).get("inspections").is_none());
        city.plan_inspections(Visits::Many, Strictness::Usual);
        pass(&mut city, 210);
        let save = json(&city);
        let mut again = load(&save).ok().unwrap();
        assert_eq!(again.inspections(), city.inspections());
        pass(&mut city, 200);
        pass(&mut again, 200);
        assert_eq!(json(&city), json(&again));

        let refused = |change: &dyn Fn(&mut serde_json::Value)| {
            let mut save = save.clone();
            change(&mut save["inspections"]);
            load(&save).err()
        };
        assert_eq!(refused(&|_| ()), None);
        let wrong = Some(CityError::Damaged("inspections"));
        assert_eq!(refused(&|it| it["owed"] = (-1).into()), wrong);
        assert_eq!(refused(&|it| it["visits"] = "none".into()), wrong);
        let order = |until: u64| serde_json::json!({ "until": until });
        let now = save["clock"]["tick"].as_u64().unwrap();
        assert_eq!(
            refused(&|it| it["orders"]["nowhere"] = order(now + 50)),
            wrong
        );
        let change = |it: &mut serde_json::Value, until| {
            let orders = it["orders"].as_object_mut().unwrap();
            *orders.values_mut().next().unwrap() = order(until);
        };
        assert_eq!(refused(&|it| change(it, now)), wrong);
        assert_eq!(refused(&|it| change(it, now + 101)), wrong);
    }
}
