//! Rebuilding after disasters: what is damaged that no insurer repairs, and what crews of the
//! city do about it.

use crate::Invalid;
use std::collections::{BTreeMap, BTreeSet};
use std::mem;

pub use prism_domain::reconstruction::First;
use prism_domain::reconstruction::SavedReconstruction;

use crate::flood_insurance::{Damage, NOTHING, add, can_be_lost, repair};

/// Dollars for a square meter of floor and a point of the condition of the building.
const PRICE: f64 = 1.0;
/// Dollars for each square meter of a building that gets stronger.
const STRONGER_PRICE: f64 = 5.0;
/// How much of the usual damage a flood does to a stronger building.
pub const STRONGER_LOSS: f64 = 0.5;
/// How much more it costs to build if new buildings have to be stronger. That is less than
/// to change them later.
pub const STRICT_COST: f64 = 0.03;
/// How many buildings crews work on at once.
pub const CREWS: usize = 10;
/// From this share of all buildings on, the region pays a part.
pub const BAD_FLOOD: f64 = 0.1;
/// What the region pays of repairs after a bad flood.
pub const REGION_SHARE: f64 = 0.5;

/// One change to the scope of a city-funded reconstruction job.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SiteOrder {
    pub identity: u64,
    pub price: f64,
    pub approved: bool,
}

/// What repairs of a building with this much floor cost.
pub fn repair_cost(floor: f64, points: &Damage) -> f64 {
    let [structure, systems, exterior] = points;
    floor * (structure * 0.4 + systems * 0.35 + exterior * 0.25) * PRICE
}

/// What it costs to make a building stronger.
pub fn stronger_cost(floor: f64) -> f64 {
    floor * STRONGER_PRICE
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Reconstruction {
    first: Option<First>,
    stronger: bool,
    aided: bool,
    damage: BTreeMap<String, Damage>,
    strengthened: BTreeSet<String>,
    site_orders: BTreeMap<String, f64>,
    owed: f64,
    /// Whether crews also make buildings stronger that nothing damaged.
    prepares: bool,
    /// The tick from which on new buildings have to be stronger.
    strict_since: Option<u64>,
    /// Cells of building sites that began under the code of a policy area.
    strong_sites: BTreeSet<usize>,
}

impl Reconstruction {
    pub(crate) fn load(
        saved: Option<SavedReconstruction>,
        now: u64,
        is_building: impl Fn(&str) -> bool,
        is_lot: impl Fn(&usize) -> bool,
    ) -> Result<Self, Invalid> {
        let saved = saved.unwrap_or_default();
        let mut names = saved.damage.keys().chain(&saved.strengthened);
        let count = saved.site_orders.len();
        let site_orders: BTreeMap<_, _> = saved.site_orders.into_iter().collect();
        let valid_orders = count == site_orders.len()
            && (!saved.stronger || site_orders.is_empty())
            && site_orders.iter().all(|(id, price)| {
                saved.damage.contains_key(id)
                    && !saved.strengthened.contains(id)
                    && price.is_finite()
                    && *price > 0.0
            });
        let is_valid = valid_orders
            && names.all(|id| is_building(id))
            && saved.damage.values().all(can_be_lost)
            && (!saved.aided || !saved.damage.is_empty())
            && saved.strict_since.is_none_or(|it| it <= now)
            && saved.strong_sites.iter().all(is_lot)
            && saved.owed.is_finite()
            && saved.owed >= 0.0;
        is_valid
            .then_some(Self {
                site_orders,
                first: saved.first,
                stronger: saved.stronger,
                aided: saved.aided,
                damage: saved.damage,
                strengthened: saved.strengthened,
                owed: saved.owed,
                prepares: saved.prepares,
                strict_since: saved.strict_since,
                strong_sites: saved.strong_sites,
            })
            .ok_or(Invalid("reconstruction"))
    }

    /// Nothing if there is nothing to say. Buildings that are gone are left out.
    pub(crate) fn saved(
        &self,
        is_building: impl Fn(&str) -> bool,
        is_lot: impl Fn(&usize) -> bool,
    ) -> Option<SavedReconstruction> {
        let mut left = self.clone();
        left.strong_sites.retain(is_lot);
        left.keep(is_building);
        (left != Self::default()).then_some(SavedReconstruction {
            site_orders: left.site_orders.into_iter().collect(),
            first: left.first,
            stronger: left.stronger,
            aided: left.aided,
            damage: left.damage,
            strengthened: left.strengthened,
            owed: left.owed,
            prepares: left.prepares,
            strict_since: left.strict_since,
            strong_sites: left.strong_sites,
        })
    }

    /// Whose buildings the city repairs first. `None` if it repairs nothing.
    pub fn first(&self) -> Option<First> {
        self.first
    }

    /// Whether repaired buildings get stronger.
    pub fn is_stronger(&self) -> bool {
        self.stronger
    }

    /// Whether the region pays a part of the repairs.
    pub fn is_aided(&self) -> bool {
        self.aided
    }

    pub(crate) fn plan(&mut self, first: Option<First>, stronger: bool) {
        self.first = first;
        self.stronger = stronger;
        if stronger {
            // This scope is now covered for all sites, at the citywide terms.
            self.site_orders.clear();
        }
    }

    /// Authorized ceiling for extra work at this damaged site, if approved.
    pub fn site_order(&self, building: &str) -> Option<f64> {
        self.site_orders.get(building).copied()
    }

    /// Called after the city matches the quote to a live site and its identity.
    pub(crate) fn set_site_order(&mut self, building: &str, price: Option<f64>) {
        if let Some(price) = price {
            self.site_orders.insert(building.to_owned(), price);
        } else {
            self.site_orders.remove(building);
        }
    }

    /// Whether crews make buildings stronger before anything happens.
    pub fn prepares(&self) -> bool {
        self.prepares
    }

    pub(crate) fn prepare(&mut self, prepares: bool) {
        self.prepares = prepares;
    }

    /// From when on new buildings have to be stronger, if they do.
    pub fn strict_since(&self) -> Option<u64> {
        self.strict_since
    }

    pub(crate) fn require(&mut self, since: Option<u64>) {
        self.strict_since = since;
    }

    /// A building site begins, where a policy area asks for stronger buildings or not.
    pub(crate) fn begin_site(&mut self, cell: usize, is_strong: bool) {
        if is_strong {
            self.strong_sites.insert(cell);
        } else {
            self.strong_sites.remove(&cell);
        }
    }

    /// Whether stronger buildings are being built because a policy area asks for them.
    pub(crate) fn has_strong_sites(&self) -> bool {
        !self.strong_sites.is_empty()
    }

    /// Keeps the sites where crews still build. Returns the cells of the others.
    pub(crate) fn finish_sites(&mut self, is_open: impl Fn(&usize) -> bool) -> Vec<usize> {
        self.strong_sites.extract_if(.., |it| is_open(it)).collect()
    }

    /// Notes a building that was built stronger at the expense of its owner.
    pub(crate) fn note_strong(&mut self, building: &str) {
        self.site_orders.remove(building);
        if !self.has_strengthened(building) {
            self.strengthened.insert(building.to_owned());
        }
    }

    /// Makes a building with this much floor stronger, if it is not yet.
    pub(crate) fn strengthen(&mut self, building: &str, floor: f64) {
        self.site_orders.remove(building);
        if self.strengthened.insert(building.to_owned()) {
            self.owed += stronger_cost(floor);
        }
    }

    pub fn damage(&self) -> &BTreeMap<String, Damage> {
        &self.damage
    }

    /// Whether a building was made stronger.
    pub fn has_strengthened(&self, building: &str) -> bool {
        self.strengthened.contains(building)
    }

    pub fn strengthened(&self) -> usize {
        self.strengthened.len()
    }

    /// Forgets buildings that are not there.
    pub(crate) fn keep(&mut self, is_building: impl Fn(&str) -> bool) {
        self.damage.retain(|id, _| is_building(id));
        self.strengthened.retain(|id| is_building(id));
        self.site_orders
            .retain(|id, _| self.damage.contains_key(id));
        self.aided &= !self.damage.is_empty();
    }

    /// A building is gone.
    pub(crate) fn forget(&mut self, building: &str) {
        self.damage.remove(building);
        self.site_orders.remove(building);
        self.strengthened.remove(building);
        self.aided &= !self.damage.is_empty();
    }

    /// Notes what a building lost in a flood that no insurer repairs.
    pub(crate) fn report(&mut self, building: &str, lost: Damage) {
        let lost = lost.map(|it| f64::max(0.0, it));
        if lost.iter().all(|&it| it < NOTHING) {
            return;
        }
        let known = self.damage.entry(building.to_owned()).or_default();
        *known = add(known, &lost);
    }

    /// Forgets damage that is gone, as a renovation repairs it too. `missing` is what the
    /// parts of all buildings lack until they are as new.
    pub(crate) fn trim(&mut self, missing: &BTreeMap<&str, Damage>) {
        self.damage.retain(|id, damage| {
            let missing = missing.get(id.as_str()).copied().unwrap_or_default();
            for (part, missing) in damage.iter_mut().zip(missing) {
                *part = f64::min(*part, missing);
            }
            damage.iter().any(|&it| it >= NOTHING)
        });
        self.site_orders
            .retain(|id, _| self.damage.contains_key(id));
        self.aided &= !self.damage.is_empty();
    }

    /// Asks the region for help if enough of all buildings are damaged. It goes on until
    /// all is repaired.
    pub(crate) fn ask_region(&mut self, all: usize) {
        let is_bad = self.damage.len() as f64 >= all as f64 * BAD_FLOOD;
        self.aided |= is_bad && !self.damage.is_empty();
    }

    /// The share of repairs that the city pays itself.
    pub fn city_share(&self) -> f64 {
        if self.aided { 1.0 - REGION_SHARE } else { 1.0 }
    }

    /// A round of crews on a building with this much floor. Returns what they repaired.
    pub(crate) fn work(&mut self, building: &str, floor: f64, missing: Damage) -> Damage {
        let share = self.city_share();
        let Some(damage) = self.damage.get_mut(building) else {
            return [0.0; 3];
        };
        let done = repair(damage, missing);
        self.owed += repair_cost(floor, &done) * share;
        if *damage == [0.0; 3] {
            self.damage.remove(building);
            self.aided &= !self.damage.is_empty();
            let within_quote = self
                .site_orders
                .remove(building)
                .is_some_and(|cap| stronger_cost(floor) <= cap);
            if self.stronger || within_quote {
                self.strengthen(building, floor);
            }
        }
        done
    }

    /// Hands over what the city owes.
    pub(crate) fn settle(&mut self) -> f64 {
        mem::take(&mut self.owed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn damaged(first: Option<First>, stronger: bool) -> Reconstruction {
        let mut it = Reconstruction::default();
        it.plan(first, stronger);
        it.report("a", [2.0, 1.0, 0.0]);
        it
    }

    const HOMES: Option<First> = Some(First::Homes);
    const MISSING: Damage = [50.0; 3];

    #[test]
    fn a_site_change_order_bills_the_extra_scope_once_at_completion() {
        let json = r#"{"first":"homes","aided":true,"damage":{"a":[2,1,0],"b":[1,0,0]},"siteOrders":[["a",500.0]],"owed":0}"#;
        let mut it = Reconstruction::load(
            Some(serde_json::from_str(json).unwrap()),
            0,
            |_| true,
            |_| true,
        )
        .unwrap();
        it.work("b", 100.0, MISSING);
        it.work("a", 100.0, MISSING);
        assert_eq!(it.settle(), (40.0 + 75.0) * 0.5);
        assert!(!it.has_strengthened("a") && !it.has_strengthened("b"));
        it.work("a", 100.0, MISSING);
        assert_eq!(
            it.settle(),
            40.0 * 0.5 + 500.0,
            "the region subsidizes repairs, not this order"
        );
        assert!(it.has_strengthened("a"));
        it.work("a", 100.0, MISSING);
        assert_eq!(it.settle(), 0.0, "no second bill");
    }

    #[test]
    fn site_orders_reject_unknown_duplicate_or_already_strengthened_sites() {
        let original = serde_json::json!({"first":"homes","damage":{"a":[2,1,0]},"owed":0});
        for (orders, stronger, completed) in [
            (vec!["missing"], false, false),
            (vec!["a", "a"], false, false),
            (vec!["a"], false, true),
            (vec!["a"], true, false),
        ] {
            let mut json = original.clone();
            json["siteOrders"] =
                serde_json::json!(orders.into_iter().map(|id| (id, 500.0)).collect::<Vec<_>>());
            json["stronger"] = serde_json::json!(stronger);
            if completed {
                json["strengthened"] = serde_json::json!(["a"]);
            }
            assert!(
                Reconstruction::load(
                    Some(serde_json::from_value(json).unwrap()),
                    0,
                    |_| true,
                    |_| true
                )
                .is_err()
            );
        }
        let it = Reconstruction::load(
            Some(serde_json::from_value(original).unwrap()),
            0,
            |_| true,
            |_| true,
        )
        .unwrap();
        assert!(
            serde_json::to_value(it.saved(|_| true, |_| true))
                .unwrap()
                .get("siteOrders")
                .is_none()
        );
    }

    #[test]
    fn canceled_replaced_or_over_budget_work_never_bills_the_addition() {
        let fresh = || {
            let mut it = damaged(HOMES, false);
            it.set_site_order("a", Some(500.0));
            it
        };
        let mut priced = fresh();
        priced.work("a", 101.0, MISSING);
        priced.work("a", 101.0, MISSING);
        assert!(!priced.has_strengthened("a"));
        assert!((priced.settle() - 116.15).abs() < 1e-9);
        assert_eq!(priced.site_order("a"), None);
        let mut removed = fresh();
        removed.forget("a");
        removed.report("a", [1.0; 3]);
        removed.work("a", 100.0, MISSING);
        assert_eq!(removed.settle(), 100.0);
        assert!(!removed.has_strengthened("a"));
        let mut superseded = fresh();
        superseded.plan(HOMES, true);
        assert_eq!(superseded.site_order("a"), None);
        let mut externally_repaired = fresh();
        externally_repaired.trim(&BTreeMap::new());
        assert_eq!(externally_repaired.site_order("a"), None);
        assert_eq!(externally_repaired.settle(), 0.0);
    }

    #[test]
    fn repairs_cost_what_they_give_back() {
        let mut it = damaged(HOMES, false);
        assert_eq!(it.work("a", 100.0, MISSING), [1.0, 1.0, 0.0]);
        assert_eq!(it.settle(), 75.0);
        assert_eq!(it.work("a", 100.0, MISSING), [1.0, 0.0, 0.0]);
        assert_eq!(it.settle(), 40.0);
        assert!(it.damage().is_empty() && !it.has_strengthened("a"));
        assert_eq!(it.work("a", 100.0, MISSING), [0.0; 3]);
        assert_eq!(it.settle(), 0.0);
    }

    #[test]
    fn a_building_is_made_stronger_once_it_is_repaired() {
        let mut it = damaged(HOMES, true);
        it.work("a", 100.0, MISSING);
        assert!(!it.has_strengthened("a"));
        it.settle();
        it.work("a", 100.0, MISSING);
        assert!(it.has_strengthened("a"));
        assert_eq!(it.settle(), 40.0 + stronger_cost(100.0));
        // The next time, that is not done again.
        it.report("a", [1.0, 0.0, 0.0]);
        it.work("a", 100.0, MISSING);
        assert_eq!(it.settle(), 40.0);
    }

    #[test]
    fn the_region_pays_a_part_after_a_bad_flood_until_all_is_repaired() {
        let mut it = damaged(HOMES, true);
        it.ask_region(11);
        assert!(!it.is_aided());
        assert_eq!(it.city_share(), 1.0);
        it.ask_region(10);
        it.ask_region(500);
        assert!(it.is_aided());
        it.work("a", 100.0, MISSING);
        assert_eq!(it.settle(), 75.0 * (1.0 - REGION_SHARE));
        it.work("a", 100.0, MISSING);
        // It does not pay for stronger buildings.
        assert_eq!(it.settle(), 20.0 + stronger_cost(100.0));
        assert!(!it.is_aided());
    }

    #[test]
    fn what_a_renovation_repaired_is_not_repaired_again() {
        let mut it = damaged(HOMES, false);
        it.report("b", [1.0; 3]);
        it.trim(&BTreeMap::from([("a", [0.5, 9.0, 9.0]), ("b", [0.0; 3])]));
        assert_eq!(it.damage().get("a"), Some(&[0.5, 1.0, 0.0]));
        assert_eq!(it.damage().len(), 1);
    }

    #[test]
    fn saves_keep_it_and_refuse_what_cannot_be() {
        assert_eq!(Reconstruction::default().saved(|_| true, |_| true), None);
        let mut it = damaged(HOMES, true);
        it.work("a", 100.0, MISSING);
        it.ask_region(1);
        it.strengthened.insert("b".to_owned());
        let saved = it.saved(|_| true, |_| true).unwrap();
        let load = |saved: &SavedReconstruction| {
            Reconstruction::load(
                Some(saved.clone()),
                9,
                |id| ["a", "b"].contains(&id),
                |_| true,
            )
        };
        assert_eq!(load(&saved), Ok(it.clone()));
        assert_eq!(
            it.saved(|id| id == "a", |_| true)
                .unwrap()
                .strengthened
                .len(),
            0
        );
        let changed = |change: &dyn Fn(&mut SavedReconstruction)| {
            let mut saved = saved.clone();
            change(&mut saved);
            load(&saved)
        };
        let lost = |id: &str, lost: Damage| {
            changed(&|it| {
                it.damage.insert(id.to_owned(), lost);
            })
        };
        for bad in [
            lost("c", [1.0; 3]),
            lost("a", [0.0; 3]),
            lost("a", [-1.0, 1.0, 1.0]),
            lost("a", [101.0, 1.0, 1.0]),
            changed(&|it| it.damage.clear()),
            changed(&|it| it.owed = -1.0),
            changed(&|it| it.strict_since = Some(10)),
            changed(&|it| it.owed = f64::NAN),
            changed(&|it| {
                it.strengthened.insert("c".to_owned());
            }),
        ] {
            assert_eq!(bad, Err(Invalid("reconstruction")));
        }
    }
}
