//! Insurance against floods: what it costs, when it counts, and what insurers repair.

use std::collections::BTreeMap;

pub use prism_domain::flood_insurance::Cover;
use prism_domain::flood_insurance::{SavedComingCover, SavedFloodInsurance};

/// More cover counts after so many ticks. By then every flood that people knew of is
/// over, so nobody buys cover for a flood that is sure to come.
pub const WAIT: u64 = 150;
/// What full cover costs each month for a square meter of floor under a meter of water or
/// more in the worst flood.
const PREMIUM: f64 = 0.02;
/// How many points of each part of a building are repaired in a round.
const REPAIRED: f64 = 1.0;
/// No part of a building can lose more.
const MOST_DAMAGE: f64 = 100.0;
/// Less than this is no damage.
pub(crate) const NOTHING: f64 = 1e-9;

/// Points of the condition of the structure, the systems and the exterior.
pub type Damage = [f64; 3];

/// The share of the damage that insurers repair.
pub fn share(cover: Cover) -> f64 {
    match cover {
        Cover::None => 0.0,
        Cover::Half => 0.5,
        Cover::Full => 1.0,
    }
}

/// What cover costs each month for buildings with this much floor and so much water in the
/// worst flood.
pub fn premium(cover: Cover, at_risk: impl IntoIterator<Item = (f64, f64)>) -> f64 {
    let weighed = at_risk
        .into_iter()
        .map(|(floor, depth)| floor * depth.clamp(0.0, 1.0));
    // A sum of nothing would be -0.
    weighed.fold(0.0, |sum, it| sum + it) * PREMIUM * share(cover)
}

/// Whether a building can have lost so much. It lost something.
pub(crate) fn can_be_lost(lost: &Damage) -> bool {
    let each = lost.iter().all(|it| (0.0..=MOST_DAMAGE).contains(it));
    each && lost.iter().any(|&it| it > 0.0)
}

/// More damage to the same building.
pub(crate) fn add(old: &Damage, more: &Damage) -> Damage {
    std::array::from_fn(|it| f64::min(MOST_DAMAGE, old[it] + more[it]))
}

/// What a round of work repairs of some damage. There is nothing to repair beyond what is
/// `missing`.
pub(crate) fn repair(damage: &mut Damage, missing: Damage) -> Damage {
    let done: Damage = std::array::from_fn(|it| {
        let most = f64::min(damage[it], missing[it]);
        most.clamp(0.0, REPAIRED)
    });
    for part in 0..3 {
        let left = f64::min(damage[part], missing[part]) - done[part];
        damage[part] = if left < NOTHING { 0.0 } else { left };
    }
    done
}

/// Saved insurance that cannot be.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvalidFloodInsurance;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct FloodInsurance {
    in_force: Cover,
    coming: Option<SavedComingCover>,
    lapsed: bool,
    damage: BTreeMap<String, Damage>,
}

impl FloodInsurance {
    pub(crate) fn load(
        saved: Option<SavedFloodInsurance>,
        tick: u64,
        is_building: impl Fn(&str) -> bool,
    ) -> Result<Self, InvalidFloodInsurance> {
        let Some(saved) = saved else {
            return Ok(Self::default());
        };
        let SavedFloodInsurance {
            in_force,
            coming,
            lapsed,
            damage,
        } = saved;
        let can_come = coming.is_none_or(|it| it.cover > in_force && it.tick <= tick + WAIT);
        let has_cover = in_force != Cover::None || coming.is_some();
        let are_known = damage
            .iter()
            .all(|(id, lost)| is_building(id) && can_be_lost(lost));
        if !can_come || (lapsed && has_cover) || !are_known {
            return Err(InvalidFloodInsurance);
        }
        Ok(Self {
            in_force,
            coming,
            lapsed,
            damage,
        })
    }

    /// Nothing if there is none and all is repaired. Buildings that are gone are left out.
    pub(crate) fn saved(&self, is_building: impl Fn(&str) -> bool) -> Option<SavedFloodInsurance> {
        let mut left = self.clone();
        left.damage.retain(|id, _| is_building(id));
        (left != Self::default()).then_some(SavedFloodInsurance {
            in_force: left.in_force,
            coming: left.coming,
            lapsed: left.lapsed,
            damage: left.damage,
        })
    }

    pub fn in_force(&self) -> Cover {
        self.in_force
    }

    /// More cover that counts later, and from when.
    pub fn coming(&self) -> Option<(Cover, u64)> {
        self.coming.map(|it| (it.cover, it.tick))
    }

    /// What players chose.
    pub fn chosen(&self) -> Cover {
        self.coming.map_or(self.in_force, |it| it.cover)
    }

    /// Whether it ended because the city did not pay its bills.
    pub fn has_lapsed(&self) -> bool {
        self.lapsed
    }

    /// How many buildings insurers still repair.
    pub fn claims(&self) -> usize {
        self.damage.len()
    }

    pub fn claim(&self, building: &str) -> Option<&Damage> {
        self.damage.get(building)
    }

    /// Less cover counts at once, more only after some time.
    pub(crate) fn choose(&mut self, cover: Cover, tick: u64) {
        if cover == self.chosen() {
            return;
        }
        self.lapsed = false;
        self.coming = None;
        if cover > self.in_force {
            let tick = tick + WAIT;
            self.coming = Some(SavedComingCover { cover, tick });
        } else {
            self.in_force = cover;
        }
    }

    /// Ends all cover. What insurers already owe is still repaired.
    pub(crate) fn lapse(&mut self) {
        if self.in_force != Cover::None {
            self.in_force = Cover::None;
            self.coming = None;
            self.lapsed = true;
        }
    }

    /// Lets cover begin that is due, and forgets buildings that are not there.
    pub(crate) fn start_round(&mut self, tick: u64, is_building: impl Fn(&str) -> bool) {
        if let Some(coming) = self.coming.take_if(|it| it.tick <= tick) {
            self.in_force = coming.cover;
        }
        self.damage.retain(|id, _| is_building(id));
    }

    /// A building is gone, and with it its claim.
    pub(crate) fn forget(&mut self, building: &str) {
        self.damage.remove(building);
    }

    /// Notes what a building lost in a flood.
    pub(crate) fn report(&mut self, building: &str, lost: Damage) {
        let covered = lost.map(|it| f64::max(0.0, it) * share(self.in_force));
        if covered.iter().all(|&it| it < NOTHING) {
            return;
        }
        let owed = self.damage.entry(building.to_owned()).or_default();
        *owed = add(owed, &covered);
    }

    /// What insurers repair of a building in this round. `missing` is what its parts lack
    /// until they are as new. There is nothing to repair beyond that.
    pub(crate) fn repair(&mut self, building: &str, missing: Damage) -> Damage {
        let Some(owed) = self.damage.get_mut(building) else {
            return [0.0; 3];
        };
        let done = repair(owed, missing);
        if *owed == [0.0; 3] {
            self.damage.remove(building);
        }
        done
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::floods::{Flood, NOTICE};

    fn insured(cover: Cover) -> FloodInsurance {
        let mut insurance = FloodInsurance::default();
        insurance.choose(cover, 0);
        insurance.start_round(WAIT, |_| true);
        insurance
    }

    #[test]
    fn premiums_follow_from_floors_and_the_depth_of_water() {
        assert_eq!(premium(Cover::Full, []), 0.0);
        assert_eq!(premium(Cover::None, [(1_000.0, 1.0)]), 0.0);
        assert_eq!(premium(Cover::Full, [(1_000.0, 1.0)]), 20.0);
        assert_eq!(premium(Cover::Half, [(1_000.0, 1.0)]), 10.0);
        assert_eq!(premium(Cover::Full, [(1_000.0, 0.5)]), 10.0);
        assert_eq!(premium(Cover::Full, [(1_000.0, 3.0), (500.0, 1.0)]), 30.0);
    }

    #[test]
    fn more_cover_has_to_wait_until_known_floods_are_over() {
        let longest = (0..300).filter_map(|year| Flood::of_year(7, year));
        let longest = longest.map(|it| it.end - it.start).max().unwrap();
        assert!(NOTICE + longest <= WAIT);

        let mut insurance = FloodInsurance::default();
        insurance.choose(Cover::Half, 20);
        assert_eq!(insurance.chosen(), Cover::Half);
        assert_eq!(insurance.coming(), Some((Cover::Half, 20 + WAIT)));
        insurance.start_round(19 + WAIT, |_| true);
        assert_eq!(insurance.in_force(), Cover::None);
        // To choose the same again does not start the time over.
        insurance.choose(Cover::Half, 100);
        insurance.start_round(20 + WAIT, |_| true);
        assert_eq!(
            (insurance.in_force(), insurance.coming()),
            (Cover::Half, None)
        );
        // What is there stays until there is more.
        insurance.choose(Cover::Full, 200);
        assert_eq!(insurance.in_force(), Cover::Half);
        insurance.choose(Cover::Half, 210);
        assert_eq!(insurance.coming(), None);
        insurance.choose(Cover::None, 220);
        assert_eq!(
            (insurance.in_force(), insurance.coming()),
            (Cover::None, None)
        );
    }

    #[test]
    fn insurers_repair_their_share_bit_by_bit() {
        let mut insurance = insured(Cover::Half);
        insurance.report("a", [1.0, 3.0, 0.0]);
        insurance.report("a", [1.0, 0.0, 0.0]);
        assert_eq!(insurance.claim("a"), Some(&[1.0, 1.5, 0.0]));
        insurance.choose(Cover::None, 300);
        let missing = [50.0; 3];
        assert_eq!(insurance.repair("a", missing), [1.0, 1.0, 0.0]);
        assert_eq!(insurance.repair("a", missing), [0.0, 0.5, 0.0]);
        assert_eq!(insurance.claims(), 0);
        assert_eq!(insurance.repair("a", missing), [0.0; 3]);
        insurance.report("a", [1.0; 3]);
        assert_eq!(insurance.claims(), 0, "nothing is covered any more");
    }

    #[test]
    fn nothing_gets_better_than_new() {
        let mut insurance = insured(Cover::Full);
        insurance.report("a", [5.0; 3]);
        assert_eq!(insurance.repair("a", [0.25, 0.0, 9.0]), [0.25, 0.0, 1.0]);
        assert_eq!(insurance.claim("a"), Some(&[0.0, 0.0, 4.0]));
    }

    #[test]
    fn buildings_that_are_gone_have_no_claim() {
        let mut insurance = insured(Cover::Full);
        insurance.report("a", [5.0; 3]);
        insurance.report("b", [5.0; 3]);
        assert_eq!(insurance.saved(|it| it == "b").unwrap().damage.len(), 1);
        insurance.start_round(400, |it| it == "b");
        assert_eq!((insurance.claim("a"), insurance.claims()), (None, 1));
    }

    #[test]
    fn a_city_that_does_not_pay_loses_its_cover() {
        let mut insurance = insured(Cover::Half);
        insurance.report("a", [4.0; 3]);
        insurance.choose(Cover::Full, 300);
        insurance.lapse();
        assert_eq!(insurance.chosen(), Cover::None);
        assert!(insurance.has_lapsed());
        assert_eq!(insurance.claims(), 1, "owed repairs go on");
        insurance.choose(Cover::Half, 310);
        assert!(!insurance.has_lapsed());

        let mut none = FloodInsurance::default();
        none.lapse();
        assert!(!none.has_lapsed(), "there was nothing to lose");
    }

    #[test]
    fn saves_keep_the_insurance_and_refuse_what_cannot_be() {
        assert_eq!(FloodInsurance::default().saved(|_| true), None);
        let mut insurance = insured(Cover::Half);
        insurance.report("a", [4.0, 2.0, 1.0]);
        insurance.choose(Cover::Full, 300);
        let saved = insurance.saved(|_| true).unwrap();
        let load = |saved: &SavedFloodInsurance| {
            FloodInsurance::load(Some(saved.clone()), 310, |it| it == "a")
        };
        assert_eq!(load(&saved), Ok(insurance));
        let changed = |change: &dyn Fn(&mut SavedFloodInsurance)| {
            let mut saved = saved.clone();
            change(&mut saved);
            load(&saved)
        };
        let coming = |cover, tick| Some(SavedComingCover { cover, tick });
        let damaged = |id: &str, lost: Damage| {
            changed(&|it| {
                it.damage.insert(id.to_owned(), lost);
            })
        };
        for bad in [
            changed(&|it| it.coming = coming(Cover::Half, 450)),
            changed(&|it| it.coming = coming(Cover::Full, 311 + WAIT)),
            changed(&|it| it.lapsed = true),
            damaged("b", [1.0; 3]),
            damaged("a", [0.0; 3]),
            damaged("a", [-1.0, 2.0, 0.0]),
            damaged("a", [101.0, 0.0, 0.0]),
            damaged("a", [f64::NAN, 0.0, 0.0]),
        ] {
            assert_eq!(bad, Err(InvalidFloodInsurance));
        }
    }
}
