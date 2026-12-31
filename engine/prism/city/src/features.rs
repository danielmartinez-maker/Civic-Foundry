//! Small systems that are all of one shape: players turn them on or off, they remember a
//! little, and the city pays for them each month. What such a feature is, is declared in one
//! place: what saves have of it, what must hold, what it has to know of the city, and what a
//! month does. `city/features.rs` lists all of them, and does the rest.
//!
//! See `docs/NEW_SYSTEMS.md` for how to add one.

use std::fmt::Debug;

/// A saved feature that cannot be.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Refused;

/// The default is a city that never had it.
pub(crate) trait Feature: Clone + Debug + Default + PartialEq {
    /// As saves have it.
    type Saved;
    /// All that a month has to know of the city. The rule sees nothing else.
    type Reads;

    fn of_saved(saved: Self::Saved) -> Self;

    fn to_saved(&self) -> Self::Saved;

    /// Whether it can be like that at this tick. Saves that say otherwise are refused, and tests
    /// that play cities ask after every tick.
    fn can_be(&self, now: u64) -> bool;

    /// The end of a month. Returns what the city pays for it.
    fn pass_month(&mut self, reads: Self::Reads) -> f64;

    /// Saves have nothing of a feature that is as in a city that never had it.
    fn load(saved: Option<Self::Saved>, now: u64) -> Result<Self, Refused> {
        let Some(saved) = saved else {
            return Ok(Self::default());
        };
        let loaded = Self::of_saved(saved);
        let is_valid = loaded.can_be(now) && loaded != Self::default();
        is_valid.then_some(loaded).ok_or(Refused)
    }

    fn saved(&self) -> Option<Self::Saved> {
        (*self != Self::default()).then(|| self.to_saved())
    }
}

/// Whether a bill can be.
pub(crate) fn is_money(dollars: f64) -> bool {
    dollars.is_finite() && dollars >= 0.0
}
