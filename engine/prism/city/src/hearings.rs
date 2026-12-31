//! Public hearings: neighbors are asked before anyone builds next to them.

use prism_domain::hearings::SavedHearings;

use crate::features::{Feature, is_money};

/// What a hearing costs the city.
pub const PRICE: f64 = 300.0;
/// How long it takes until people feel that they are heard.
pub const TRUST_TICKS: u64 = 150;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Hearings {
    since: Option<u64>,
    owed: f64,
}

impl Feature for Hearings {
    type Saved = SavedHearings;
    type Reads = ();

    fn of_saved(saved: Self::Saved) -> Self {
        let SavedHearings { since, owed } = saved;
        Self { since, owed }
    }

    fn to_saved(&self) -> Self::Saved {
        let Self { since, owed } = *self;
        SavedHearings { since, owed }
    }

    fn can_be(&self, now: u64) -> bool {
        is_money(self.owed) && self.since.is_none_or(|it| it <= now)
    }

    /// Hands over the bill.
    fn pass_month(&mut self, (): ()) -> f64 {
        std::mem::take(&mut self.owed)
    }
}

impl Hearings {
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
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::features::Refused;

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
            assert_eq!(load(since, owed), Err(Refused));
        }
    }
}
