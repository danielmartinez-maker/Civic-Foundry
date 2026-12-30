//! Rebuilding after disasters: what is damaged that no insurer repairs, and what crews of the
//! city do about it.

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

/// Saved rebuilding that cannot be.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvalidReconstruction;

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
    owed: f64,
    /// Whether crews also make buildings stronger that nothing damaged.
    prepares: bool,
    /// The tick from which on new buildings have to be stronger.
    strict_since: Option<u64>,
}

impl Reconstruction {
    pub(crate) fn load(
        saved: Option<SavedReconstruction>,
        now: u64,
        is_building: impl Fn(&str) -> bool,
    ) -> Result<Self, InvalidReconstruction> {
        let saved = saved.unwrap_or_default();
        let mut names = saved.damage.keys().chain(&saved.strengthened);
        let is_valid = names.all(|id| is_building(id))
            && saved.damage.values().all(can_be_lost)
            && (!saved.aided || !saved.damage.is_empty())
            && saved.strict_since.is_none_or(|it| it <= now)
            && saved.owed.is_finite()
            && saved.owed >= 0.0;
        is_valid
            .then_some(Self {
                first: saved.first,
                stronger: saved.stronger,
                aided: saved.aided,
                damage: saved.damage,
                strengthened: saved.strengthened,
                owed: saved.owed,
                prepares: saved.prepares,
                strict_since: saved.strict_since,
            })
            .ok_or(InvalidReconstruction)
    }

    /// Nothing if there is nothing to say. Buildings that are gone are left out.
    pub(crate) fn saved(&self, is_building: impl Fn(&str) -> bool) -> Option<SavedReconstruction> {
        let mut left = self.clone();
        left.keep(is_building);
        (left != Self::default()).then_some(SavedReconstruction {
            first: left.first,
            stronger: left.stronger,
            aided: left.aided,
            damage: left.damage,
            strengthened: left.strengthened,
            owed: left.owed,
            prepares: left.prepares,
            strict_since: left.strict_since,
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

    /// Notes a building that was built stronger at the expense of its owner.
    pub(crate) fn note_strong(&mut self, building: &str) {
        if !self.has_strengthened(building) {
            self.strengthened.insert(building.to_owned());
        }
    }

    /// Makes a building with this much floor stronger, if it is not yet.
    pub(crate) fn strengthen(&mut self, building: &str, floor: f64) {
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
        self.aided &= !self.damage.is_empty();
    }

    /// A building is gone.
    pub(crate) fn forget(&mut self, building: &str) {
        self.damage.remove(building);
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
            if self.stronger {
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
        assert_eq!(Reconstruction::default().saved(|_| true), None);
        let mut it = damaged(HOMES, true);
        it.work("a", 100.0, MISSING);
        it.ask_region(1);
        it.strengthened.insert("b".to_owned());
        let saved = it.saved(|_| true).unwrap();
        let load = |saved: &SavedReconstruction| {
            Reconstruction::load(Some(saved.clone()), 9, |id| ["a", "b"].contains(&id))
        };
        assert_eq!(load(&saved), Ok(it.clone()));
        assert_eq!(it.saved(|id| id == "a").unwrap().strengthened.len(), 0);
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
            assert_eq!(bad, Err(InvalidReconstruction));
        }
    }
}
