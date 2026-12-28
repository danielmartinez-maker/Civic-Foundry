//! Fire crews of other towns that come if the city has nobody to send.

use std::collections::BTreeSet;

use prism_domain::fire_aid::SavedFireAid;

/// What the agreement costs in a month.
pub const FEE: f64 = 40.0;
/// What it costs each time a crew comes.
pub const PRICE: f64 = 350.0;
/// Crews are there this many ticks after a fire broke out, if the city sent nobody.
pub const ARRIVAL: u64 = 30;

/// A saved agreement that cannot be.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvalidFireAid;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FireAid {
    is_agreed: bool,
    /// The names of the calls for fires that they fight.
    calls: BTreeSet<String>,
    /// How often they came since the last end of a month.
    came: u32,
}

impl FireAid {
    /// `is_fire` tells whether a call is for a fire that still burns.
    pub(crate) fn load(
        saved: Option<SavedFireAid>,
        is_fire: impl Fn(&str) -> bool,
    ) -> Result<Self, InvalidFireAid> {
        let Some(saved) = saved else {
            return Ok(Self::default());
        };
        let count = saved.calls.len();
        let loaded = Self {
            is_agreed: saved.is_agreed,
            calls: saved.calls.into_iter().collect(),
            came: saved.came,
        };
        let is_valid = loaded.calls.len() == count
            && loaded.calls.iter().all(|call| is_fire(call))
            && loaded != Self::default();
        is_valid.then_some(loaded).ok_or(InvalidFireAid)
    }

    pub(crate) fn saved(&self) -> Option<SavedFireAid> {
        (*self != Self::default()).then(|| SavedFireAid {
            is_agreed: self.is_agreed,
            calls: self.calls.iter().cloned().collect(),
            came: self.came,
        })
    }

    pub fn is_agreed(&self) -> bool {
        self.is_agreed
    }

    /// Crews that are at a fire finish their work.
    pub(crate) fn agree(&mut self, is_agreed: bool) {
        self.is_agreed = is_agreed;
    }

    /// The names of the calls for fires that they fight now.
    pub fn calls(&self) -> &BTreeSet<String> {
        &self.calls
    }

    /// How often they came since the last end of a month.
    pub fn came(&self) -> u32 {
        self.came
    }

    pub(crate) fn come(&mut self, call: String) {
        if self.calls.insert(call) {
            self.came += 1;
        }
    }

    /// Sends crews home from fires that are over.
    pub(crate) fn leave(&mut self, burns: impl Fn(&str) -> bool) {
        self.calls.retain(|call| burns(call));
    }

    /// The end of a month. Returns what it cost.
    pub(crate) fn settle(&mut self) -> f64 {
        let fee = if self.is_agreed { FEE } else { 0.0 };
        fee + f64::from(std::mem::take(&mut self.came)) * PRICE
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_city_pays_for_the_agreement_and_for_each_fire() {
        let mut aid = FireAid::default();
        assert_eq!(aid.settle(), 0.0);
        aid.agree(true);
        assert_eq!(aid.settle(), FEE);
        aid.come("a".into());
        aid.come("a".into());
        aid.come("b".into());
        aid.agree(false);
        assert_eq!(aid.settle(), 2.0 * PRICE);
        assert_eq!(aid.settle(), 0.0);
        aid.leave(|call| call == "b");
        assert_eq!(aid.calls().iter().collect::<Vec<_>>(), ["b"]);
    }

    #[test]
    fn saves_only_have_what_can_be() {
        let load = |calls: &[&str]| {
            let saved = SavedFireAid {
                calls: calls.iter().map(|&call| call.into()).collect(),
                ..SavedFireAid::default()
            };
            FireAid::load(Some(saved), |call| call != "gone")
        };
        assert_eq!(load(&[]), Err(InvalidFireAid));
        assert_eq!(load(&["a", "gone"]), Err(InvalidFireAid));
        assert_eq!(load(&["a", "a"]), Err(InvalidFireAid));
        let aid = load(&["a", "b"]).unwrap();
        assert_eq!(FireAid::load(aid.saved(), |_| true), Ok(aid));
        assert_eq!(FireAid::default().saved(), None);
    }
}
