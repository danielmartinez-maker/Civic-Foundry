//! Public hearings: neighbors are asked before anyone builds next to them.

use prism_domain::hearings::SavedHearings;

/// What a hearing costs the city.
pub const PRICE: f64 = 300.0;
/// How long it takes until people feel that they are heard.
pub const TRUST_TICKS: u64 = 150;

/// Saved hearings that cannot be.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvalidHearings;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Hearings {
    since: Option<u64>,
    owed: f64,
}

impl Hearings {
    pub(crate) fn load(saved: Option<SavedHearings>, now: u64) -> Result<Self, InvalidHearings> {
        let Some(SavedHearings { since, owed }) = saved else {
            return Ok(Self::default());
        };
        let hearings = Self { since, owed };
        let is_valid = owed.is_finite()
            && owed >= 0.0
            && since.is_none_or(|it| it <= now)
            && hearings != Self::default();
        is_valid.then_some(hearings).ok_or(InvalidHearings)
    }

    pub(crate) fn saved(&self) -> Option<SavedHearings> {
        let Self { since, owed } = *self;
        (*self != Self::default()).then_some(SavedHearings { since, owed })
    }

    pub fn are_held(&self) -> bool {
        self.since.is_some()
    }

    /// The tick at which people begin to feel heard, or did.
    pub fn trusted_from(&self) -> Option<u64> {
        self.since.map(|it| it + TRUST_TICKS)
    }

    /// Whether people feel heard, so that they get angry later.
    pub fn are_trusted(&self, now: u64) -> bool {
        self.trusted_from().is_some_and(|it| it <= now)
    }

    pub(crate) fn hold(&mut self, are_held: bool, now: u64) {
        self.since = are_held.then(|| self.since.unwrap_or(now));
    }

    /// What the treasury has not paid yet.
    pub fn owed(&self) -> f64 {
        self.owed
    }

    pub(crate) fn charge(&mut self) {
        self.owed += PRICE;
    }

    /// Hands over the bill.
    pub(crate) fn settle(&mut self) -> f64 {
        std::mem::take(&mut self.owed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trust_takes_time_and_choosing_again_does_not_start_over() {
        let mut hearings = Hearings::default();
        assert!(!hearings.are_trusted(1_000));
        hearings.hold(true, 100);
        hearings.hold(true, 200);
        assert_eq!(hearings.trusted_from(), Some(250));
        assert!(!hearings.are_trusted(249) && hearings.are_trusted(250));
        hearings.hold(false, 300);
        assert!(!hearings.are_held() && !hearings.are_trusted(300));
        hearings.hold(true, 310);
        assert!(!hearings.are_trusted(400));
    }

    #[test]
    fn saves_only_have_what_can_be() {
        let load = |since, owed| Hearings::load(Some(SavedHearings { since, owed }), 100);
        for (since, owed) in [(Some(100), 0.0), (Some(0), 300.0), (None, 300.0)] {
            let hearings = load(since, owed).unwrap();
            assert_eq!(Hearings::load(hearings.saved(), 100), Ok(hearings));
        }
        assert_eq!(Hearings::load(None, 0), Ok(Hearings::default()));
        assert_eq!(Hearings::default().saved(), None);
        for (since, owed) in [
            (None, 0.0),
            (Some(101), 0.0),
            (Some(1), -1.0),
            (None, f64::INFINITY),
        ] {
            assert_eq!(load(since, owed), Err(InvalidHearings));
        }
    }
}
