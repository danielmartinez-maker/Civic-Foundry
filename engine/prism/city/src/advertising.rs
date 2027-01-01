//! Advertising for the city, so that more people want to visit it or to live there.

use crate::Invalid;
use prism_domain::advertising::SavedAdvertising;
pub use prism_domain::advertising::{Audience, Reach};
use prism_world::js_math::clamp01;

pub const REACHES: [Reach; 3] = [Reach::None, Reach::Region, Reach::Country];
/// How many more want to come if all have heard of a famous city.
const MOST_GAIN: f64 = 0.3;
/// The part of that for a city that is known for nothing.
const UNKNOWN: f64 = 0.2;
/// How much closer the share of those who have heard of it comes in a month to what the
/// advertising can reach.
const HEARD: f64 = 0.08;
/// Fewer than this are nobody.
const LEAST: f64 = 0.001;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Advertising {
    reach: Reach,
    /// From 0 to 1.
    heard: f64,
    audience: Audience,
}

/// Each month.
pub fn price(reach: Reach) -> f64 {
    match reach {
        Reach::None => 0.0,
        Reach::Region => 1_000.0,
        Reach::Country => 2_800.0,
    }
}

/// The share of people who have heard of the city after a long time.
pub fn in_the_end(reach: Reach) -> f64 {
    match reach {
        Reach::None => 0.0,
        Reach::Region => 0.5,
        Reach::Country => 1.0,
    }
}

/// How many more want to come, as a share, if so many have heard of a city that is known
/// so well for a trade.
pub fn gain(heard: f64, fame: f64) -> f64 {
    MOST_GAIN * clamp01(heard) * (UNKNOWN + (1.0 - UNKNOWN) * clamp01(fame))
}

impl Advertising {
    pub(crate) fn load(saved: Option<SavedAdvertising>) -> Result<Self, Invalid> {
        let Some(SavedAdvertising {
            reach,
            heard,
            audience,
        }) = saved
        else {
            return Ok(Self::default());
        };
        let advertising = Self {
            reach,
            heard,
            audience,
        };
        let is_valid =
            (heard == 0.0 || (LEAST..=1.0).contains(&heard)) && advertising != Self::default();
        is_valid
            .then_some(advertising)
            .ok_or(Invalid("advertising"))
    }

    pub(crate) fn saved(&self) -> Option<SavedAdvertising> {
        let Self {
            reach,
            heard,
            audience,
        } = *self;
        (*self != Self::default()).then_some(SavedAdvertising {
            reach,
            heard,
            audience,
        })
    }

    pub fn reach(&self) -> Reach {
        self.reach
    }

    /// The share of people outside who have heard of the city.
    pub fn heard(&self) -> f64 {
        self.heard
    }

    pub fn audience(&self) -> Audience {
        self.audience
    }

    /// Talks to others from now on. They have heard nothing yet.
    pub(crate) fn address(&mut self, audience: Audience) {
        if self.audience != audience {
            self.audience = audience;
            self.heard = 0.0;
        }
    }

    /// The share of an audience that has heard of the city.
    pub(crate) fn heard_by(&self, audience: Audience) -> f64 {
        if self.audience == audience {
            self.heard
        } else {
            0.0
        }
    }

    pub(crate) fn advertise(&mut self, reach: Reach) {
        self.reach = reach;
    }

    /// The end of a month. Returns what it cost.
    pub(crate) fn pass_month(&mut self) -> f64 {
        let next = clamp01(self.heard + HEARD * (in_the_end(self.reach) - self.heard));
        self.heard = if next < LEAST { 0.0 } else { next };
        price(self.reach)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn after(months: usize, mut it: Advertising) -> Advertising {
        for _ in 0..months {
            it.pass_month();
        }
        it
    }

    fn with(reach: Reach) -> Advertising {
        Advertising {
            reach,
            ..Advertising::default()
        }
    }

    #[test]
    fn people_hear_of_the_city_and_forget_it_again() {
        let year = REACHES.map(|it| after(12, with(it)).heard());
        assert_eq!(year[0], 0.0);
        assert!(year.is_sorted_by(|a, b| a < b), "{year:?}");
        let mut known = after(300, with(Reach::Country));
        assert!((known.heard() - 1.0).abs() < 1e-6);
        assert_eq!(known.pass_month(), 2_800.0);
        known.advertise(Reach::None);
        assert_eq!(known.pass_month(), 0.0);
        assert!((0.3..0.5).contains(&after(12, known).heard()));
        assert_eq!(after(300, known), Advertising::default());
    }

    #[test]
    fn a_new_audience_has_heard_nothing() {
        let mut it = after(12, with(Reach::Country));
        let heard = it.heard();
        it.address(Audience::Visitors);
        assert_eq!(it.heard(), heard);
        assert_eq!(it.heard_by(Audience::Visitors), heard);
        assert_eq!(it.heard_by(Audience::Residents), 0.0);
        it.address(Audience::Residents);
        assert_eq!(it.heard(), 0.0);
        let it = after(12, it);
        assert_eq!(it.heard_by(Audience::Residents), heard);
        assert_eq!(it.heard_by(Audience::Visitors), 0.0);
        assert_eq!(Advertising::load(it.saved()), Ok(it));
    }

    #[test]
    fn it_does_more_for_a_famous_city() {
        assert_eq!(gain(0.0, 1.0), 0.0);
        assert!((gain(1.0, 1.0) - 0.3).abs() < 1e-12);
        assert!((gain(1.0, 0.0) - 0.06).abs() < 1e-12);
        assert!(gain(0.5, 0.5) < gain(0.5, 0.9));
    }

    #[test]
    fn saves_only_have_what_can_be() {
        let load = |reach, heard| {
            Advertising::load(Some(SavedAdvertising {
                reach,
                heard,
                audience: Audience::Visitors,
            }))
        };
        for good in [with(Reach::Region), after(3, with(Reach::Country))] {
            assert_eq!(Advertising::load(good.saved()), Ok(good));
        }
        assert_eq!(Advertising::load(None), Ok(Advertising::default()));
        assert_eq!(Advertising::default().saved(), None);
        for heard in [0.0, -0.1, 1.1, 1e-5, f64::NAN] {
            assert_eq!(
                load(Reach::None, heard),
                Err(Invalid("advertising")),
                "{heard}"
            );
        }
    }
}
