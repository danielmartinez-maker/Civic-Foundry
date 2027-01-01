//! What people say about districts. It follows slowly how life there is compared with the
//! rest of the city, and it changes what homes and land are worth.

use crate::Invalid;
use std::collections::BTreeMap;

use prism_domain::reputation::SavedReputations;
use prism_world::js_math::clamp;

use crate::opinion::{Concern, Opinion};

/// What people talk about if they talk about a district.
const TOPICS: [Concern; 5] = [
    Concern::Safety,
    Concern::Health,
    Concern::Schools,
    Concern::Parks,
    Concern::Waste,
];
/// If residents are this much more satisfied than others, the district is as good as any.
const FULL: f64 = 0.25;
/// How much of the way a name goes each month to what the district deserves.
const PACE: f64 = 0.05;
/// Nobody talks about less than this.
const SMALLEST: f64 = 0.001;

/// By the positions of the districts, from -1 to 1. Those with 0 are left out.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Reputations(BTreeMap<usize, f64>);

/// What a district deserves, compared with the whole city.
pub fn deserved(district: &Opinion, city: &Opinion) -> f64 {
    let gains = TOPICS.map(|it| district.of(it).satisfaction - city.of(it).satisfaction);
    let mean = gains.iter().sum::<f64>() / TOPICS.len() as f64;
    clamp(mean / FULL, -1.0, 1.0)
}

impl Reputations {
    pub(crate) fn load(saved: Option<SavedReputations>, names: &[String]) -> Result<Self, Invalid> {
        let saved = saved.unwrap_or_default().0.into_iter();
        let known = saved.map(|(name, value)| {
            let is_valid = value != 0.0 && (-1.0..=1.0).contains(&value);
            let at = names.iter().position(|it| *it == name).filter(|_| is_valid);
            at.map(|at| (at, value)).ok_or(Invalid("reputations"))
        });
        known.collect::<Result<_, _>>().map(Self)
    }

    pub(crate) fn saved(&self, names: &[String]) -> Option<SavedReputations> {
        let named = self.0.iter().map(|(&at, &it)| (names[at].clone(), it));
        (!self.0.is_empty()).then(|| SavedReputations(named.collect()))
    }

    /// From -1 to 1.
    pub fn of(&self, district: usize) -> f64 {
        self.0.get(&district).copied().unwrap_or(0.0)
    }

    /// The end of a month. `deserved` has the districts where people live. Others are
    /// slowly forgotten. Bad names get better `recovery` times as fast as usual.
    pub(crate) fn pass_month(&mut self, deserved: &BTreeMap<usize, f64>, recovery: f64) {
        for &at in deserved.keys() {
            self.0.entry(at).or_insert(0.0);
        }
        self.0.retain(|at, value| {
            let goal = deserved.get(at).copied().unwrap_or(0.0);
            let recovers = *value < 0.0 && goal > *value;
            let pace = if recovers { PACE * recovery } else { PACE };
            *value = clamp(*value + (goal - *value) * pace, -1.0, 1.0);
            value.abs() >= SMALLEST
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn after(months: usize, mut reputations: Reputations, goal: f64) -> Reputations {
        for _ in 0..months {
            reputations.pass_month(&BTreeMap::from([(1, goal)]), 1.0);
        }
        reputations
    }

    #[test]
    fn a_name_is_made_slowly_and_lost_slowly() {
        let new = after(1, Reputations::default(), 1.0);
        assert_eq!(new.of(1), PACE);
        assert_eq!(new.of(0), 0.0);
        let good = after(60, new, 1.0);
        assert!((0.9..1.0).contains(&good.of(1)));
        // The district is bad now, but people still say that it is good.
        let falling = after(6, good, -1.0);
        assert!((0.3..0.6).contains(&falling.of(1)), "{}", falling.of(1));
        assert!(after(60, falling, -1.0).of(1) < -0.8);
    }

    #[test]
    fn only_bad_names_that_get_better_change_faster() {
        let next = |value, goal, recovery| {
            let mut all = Reputations(BTreeMap::from([(1, value)]));
            all.pass_month(&BTreeMap::from([(1, goal)]), recovery);
            all.of(1)
        };
        assert!((next(-0.5, 0.5, 3.0) + 0.35).abs() < 1e-12);
        for (value, goal) in [(-0.5, -0.9), (0.5, 0.9), (0.5, -0.9)] {
            assert_eq!(next(value, goal, 3.0), next(value, goal, 1.0));
        }
    }

    #[test]
    fn empty_districts_are_forgotten() {
        let mut good = after(60, Reputations::default(), 1.0);
        for _ in 0..200 {
            good.pass_month(&BTreeMap::new(), 1.0);
        }
        assert_eq!(good, Reputations::default());
    }

    #[test]
    fn reputations_that_cannot_be_are_refused() {
        let names = ["a", "b"].map(str::to_owned);
        let load = |name: &str, value| {
            let saved = SavedReputations(BTreeMap::from([(name.to_owned(), value)]));
            Reputations::load(Some(saved), &names)
        };
        let good = load("b", 0.5).unwrap();
        assert_eq!(good.of(1), 0.5);
        assert_eq!(Reputations::load(good.saved(&names), &names), Ok(good));
        for (name, value) in [("c", 0.5), ("a", 0.0), ("a", 1.5), ("a", f64::NAN)] {
            assert_eq!(load(name, value), Err(Invalid("reputations")));
        }
        assert_eq!(Reputations::default().saved(&names), None);
    }
}
