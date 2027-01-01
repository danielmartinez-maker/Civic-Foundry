//! Inspectors, who check the condition of private buildings, and what they ask of owners.

use crate::Invalid;
use std::collections::BTreeMap;

use prism_domain::inspections::SavedInspections;
pub use prism_domain::inspections::{SavedOrder as Order, Strictness, Visits};
use prism_domain::js_math::MAX_SAFE_INTEGER;

use prism_domain::buildings::Lifecycle;

use crate::reconstruction::repair_cost;
use crate::wear::restore;

/// Owners have so long to repair a building.
pub const TIME: u64 = 100;
/// What the city pays for a visit.
const VISIT_COST: f64 = 60.0;
/// The reason for fines in the books.
pub const FINES: &str = "Fines of inspectors";
/// The fine for each square meter of floor that tenants pay for. An empty building brings
/// its owner nothing that the city could take.
const FINE: f64 = 0.5;
/// After repairs, no part of a building is in a worse condition than this much above what
/// inspectors ask for.
const MARGIN: f64 = 10.0;
/// Owners can pay for repairs if tenants pay for this share of the building at least.
pub(crate) const ENOUGH: f64 = 0.5;

/// How many of all buildings inspectors see in a month.
pub fn visits_a_month(visits: Visits, buildings: usize) -> usize {
    match visits {
        Visits::None => 0,
        Visits::Few => buildings.div_ceil(24),
        Visits::Many => buildings.div_ceil(6),
    }
}

/// What so many visits cost the city.
pub fn visit_cost(visits: usize) -> f64 {
    visits as f64 * VISIT_COST
}

/// The condition that a building needs, in percent.
pub fn least_condition(strictness: Strictness) -> f64 {
    match strictness {
        Strictness::Lenient => 60.0,
        Strictness::Usual => 70.0,
        Strictness::Strict => 80.0,
    }
}

/// What an owner pays if a building is not repaired in time. `floor` is what tenants pay
/// for.
fn fine(floor: f64) -> f64 {
    floor * FINE
}

/// The most that the owner of a building with this much floor pays. Those with more
/// tenants can repair it.
pub fn most_fine(floor: f64) -> f64 {
    fine(floor * ENOUGH)
}

/// What is missing of each part until inspectors are content.
fn missing(before: &Lifecycle, strictness: Strictness) -> [f64; 3] {
    let target = least_condition(strictness) + MARGIN;
    let parts = [
        before.structural_condition,
        before.systems_condition,
        before.exterior_condition,
    ];
    parts.map(|it| f64::max(0.0, target - it))
}

/// The state of a building after its owner repaired what inspectors asked for.
pub(crate) fn repaired(before: &Lifecycle, strictness: Strictness) -> Lifecycle {
    restore(before, missing(before, strictness))
}

/// What these repairs cost, if the city pays them.
pub(crate) fn help_cost(floor: f64, before: &Lifecycle, strictness: Strictness) -> f64 {
    repair_cost(floor, &missing(before, strictness))
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Inspections {
    visits: Visits,
    strictness: Strictness,
    last: Option<String>,
    orders: BTreeMap<String, Order>,
    owed: f64,
    collected: f64,
    repaired: u64,
    fined: f64,
    helps: bool,
    aided: f64,
}

impl Inspections {
    pub(crate) fn load(
        saved: Option<SavedInspections>,
        now: u64,
        is_building: impl Fn(&str) -> bool,
    ) -> Result<Self, Invalid> {
        let Some(saved) = saved else {
            return Ok(Self::default());
        };
        let is_known = saved.orders.keys().all(|id| is_building(id));
        let is_open = saved
            .orders
            .values()
            .all(|it| (now + 1..=now + TIME).contains(&it.until) && it.fines <= now);
        let is_idle = saved.visits != Visits::None || saved.orders.is_empty();
        let sums = [saved.owed, saved.collected, saved.fined, saved.aided];
        let is_money = sums.iter().all(|it| it.is_finite() && *it >= 0.0);
        let is_count = saved.repaired <= MAX_SAFE_INTEGER as u64;
        let is_valid = is_known && is_open && is_idle && is_money && is_count;
        is_valid
            .then_some(Self {
                visits: saved.visits,
                strictness: saved.strictness,
                last: saved.last,
                orders: saved.orders,
                owed: saved.owed,
                collected: saved.collected,
                repaired: saved.repaired,
                fined: saved.fined,
                helps: saved.helps,
                aided: saved.aided,
            })
            .ok_or(Invalid("inspections"))
    }

    /// Nothing if there never were any. Orders for buildings that are gone are left out.
    pub(crate) fn saved(&self, is_building: impl Fn(&str) -> bool) -> Option<SavedInspections> {
        let mut left = self.clone();
        left.keep(is_building);
        (left != Self::default()).then_some(SavedInspections {
            visits: left.visits,
            strictness: left.strictness,
            last: left.last,
            orders: left.orders,
            owed: left.owed,
            collected: left.collected,
            repaired: left.repaired,
            fined: left.fined,
            helps: left.helps,
            aided: left.aided,
        })
    }

    pub fn visits(&self) -> Visits {
        self.visits
    }

    pub fn strictness(&self) -> Strictness {
        self.strictness
    }

    /// What owners have to repair now, by building.
    pub fn orders(&self) -> &BTreeMap<String, Order> {
        &self.orders
    }

    /// How many buildings owners repaired because of an order, ever.
    pub fn repaired(&self) -> u64 {
        self.repaired
    }

    /// All fines ever.
    pub fn fined(&self) -> f64 {
        self.fined
    }

    /// Whether the city pays for repairs that owners cannot pay.
    pub fn helps(&self) -> bool {
        self.helps
    }

    /// All that the city paid for that, ever.
    pub fn aided(&self) -> f64 {
        self.aided
    }

    pub(crate) fn help(&mut self, helps: bool) {
        self.helps = helps;
    }

    /// The city pays for the repairs of an order, which ends it.
    pub(crate) fn aid(&mut self, building: &str, cost: f64) {
        self.owed += cost;
        self.aided += cost;
        self.close(building, true);
    }

    /// Without inspectors, nobody has to do anything any more.
    pub(crate) fn plan(&mut self, visits: Visits, strictness: Strictness) {
        self.visits = visits;
        self.strictness = strictness;
        if visits == Visits::None {
            self.orders.clear();
        }
    }

    pub(crate) fn keep(&mut self, is_building: impl Fn(&str) -> bool) {
        self.orders.retain(|id, _| is_building(id));
    }

    /// Those of the buildings that inspectors see this month, after the last one that they
    /// saw. `buildings` are in order.
    pub(crate) fn round<'a>(&mut self, buildings: &[&'a str]) -> Vec<&'a str> {
        let count = visits_a_month(self.visits, buildings.len());
        let last = self.last.as_deref().unwrap_or_default();
        let first = buildings.partition_point(|&id| id <= last);
        let all = buildings.iter().cycle().skip(first);
        let seen: Vec<_> = all.take(count).copied().collect();
        if let Some(&last) = seen.last() {
            self.last = Some(last.to_owned());
        }
        self.owed += visit_cost(count);
        seen
    }

    pub(crate) fn order(&mut self, building: &str, tick: u64) {
        let order = Order {
            until: tick + TIME,
            fines: 0,
        };
        self.orders.entry(building.to_owned()).or_insert(order);
    }

    /// Orders whose time is over.
    pub(crate) fn due(&self, tick: u64) -> Vec<String> {
        let due = self.orders.iter().filter(|it| it.1.until <= tick);
        due.map(|it| it.0.clone()).collect()
    }

    /// Ends an order, because of repairs or since the building is good enough anyway.
    pub(crate) fn close(&mut self, building: &str, is_repaired: bool) {
        if self.orders.remove(building).is_some() && is_repaired {
            self.repaired += 1;
        }
    }

    /// The owner pays a fine for the floor that tenants pay for, and has to repair it later.
    pub(crate) fn punish(&mut self, building: &str, floor: f64, tick: u64) {
        if let Some(order) = self.orders.get_mut(building) {
            order.until = tick + TIME;
            order.fines += 1;
            let fine = fine(floor);
            self.collected += fine;
            self.fined += fine;
        }
    }

    /// Hands over the bill of the inspectors.
    pub(crate) fn settle(&mut self) -> f64 {
        std::mem::take(&mut self.owed)
    }

    /// Hands over the fines.
    pub(crate) fn hand_over(&mut self) -> f64 {
        std::mem::take(&mut self.collected)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inspectors_see_one_building_after_the_other() {
        let mut inspections = Inspections::default();
        let ids = ["a", "b", "c", "d", "e", "f", "g"];
        assert!(inspections.round(&ids).is_empty());
        inspections.plan(Visits::Many, Strictness::Usual);
        assert_eq!(inspections.round(&ids), ["a", "b"]);
        assert_eq!(inspections.round(&ids), ["c", "d"]);
        // One of them is gone.
        assert_eq!(inspections.round(&["a", "b", "c", "e", "f"]), ["e"]);
        assert_eq!(inspections.round(&ids), ["f", "g"]);
        assert_eq!(inspections.round(&ids), ["a", "b"]);
        assert_eq!(inspections.settle(), 9.0 * VISIT_COST);
        assert!(inspections.round(&[]).is_empty());
    }

    #[test]
    fn the_city_pays_for_repairs_with_the_next_bill() {
        let mut inspections = Inspections::default();
        inspections.plan(Visits::Few, Strictness::Usual);
        inspections.help(true);
        inspections.order("a", 50);
        inspections.aid("a", 300.0);
        assert!(inspections.orders().is_empty());
        assert_eq!((inspections.repaired(), inspections.aided()), (1, 300.0));
        let saved = inspections.saved(|_| true);
        assert_eq!(
            Inspections::load(saved, 60, |_| true),
            Ok(inspections.clone())
        );
        assert_eq!((inspections.settle(), inspections.settle()), (300.0, 0.0));
        let bad = SavedInspections {
            aided: -1.0,
            ..SavedInspections::default()
        };
        assert!(Inspections::load(Some(bad), 60, |_| true).is_err());
    }

    #[test]
    fn an_order_ends_with_repairs_or_costs_a_fine_again_and_again() {
        let mut inspections = Inspections::default();
        inspections.plan(Visits::Few, Strictness::Usual);
        inspections.order("a", 50);
        inspections.order("b", 50);
        inspections.order("a", 100);
        assert_eq!(inspections.due(149), Vec::<String>::new());
        assert_eq!(inspections.due(150), ["a", "b"]);
        inspections.close("a", true);
        inspections.punish("b", 100.0, 150);
        assert_eq!(inspections.due(249), Vec::<String>::new());
        assert_eq!(inspections.orders()["b"].fines, 1);
        inspections.punish("b", 100.0, 250);
        assert_eq!(inspections.repaired(), 1);
        assert_eq!(inspections.fined(), 100.0);
        assert_eq!(
            (inspections.hand_over(), inspections.hand_over()),
            (100.0, 0.0)
        );
        inspections.plan(Visits::None, Strictness::Usual);
        assert!(inspections.orders().is_empty());
    }
}
