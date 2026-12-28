//! Groups of neighbors who help each other through hard times.

use prism_domain::community::SavedCommunity;
pub use prism_domain::community::Support;
use prism_world::js_math::clamp01;

pub const SUPPORTS: [Support; 3] = [Support::None, Support::Rooms, Support::Staff];
/// How much of the worries about money and debts neighbors take away if everyone is in a
/// group.
const HELP: f64 = 0.3;
/// How much closer the share of members comes in a month to those who would join.
const JOINING: f64 = 0.05;
/// Fewer than this are nobody.
const LEAST: f64 = 0.001;

/// Saved groups that cannot be.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvalidCommunity;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Community {
    support: Support,
    /// From 0 to 1.
    members: f64,
}

/// Each month for each resident.
pub fn price(support: Support) -> f64 {
    match support {
        Support::None => 0.0,
        Support::Rooms => 0.3,
        Support::Staff => 0.9,
    }
}

/// The share of residents who would join after a long time, if so many of the households are
/// under stress. Those have no time for others.
pub fn would_join(support: Support, stressed: f64) -> f64 {
    let most = match support {
        Support::None => 0.0,
        Support::Rooms => 0.35,
        Support::Staff => 0.7,
    };
    most * (1.0 - clamp01(stressed))
}

/// What is left of worries about money and debts if so many are in a group.
pub fn worries(members: f64) -> f64 {
    1.0 - HELP * clamp01(members)
}

impl Community {
    pub(crate) fn load(saved: Option<SavedCommunity>) -> Result<Self, InvalidCommunity> {
        let Some(SavedCommunity { support, members }) = saved else {
            return Ok(Self::default());
        };
        let community = Self { support, members };
        let is_valid =
            (members == 0.0 || (LEAST..=1.0).contains(&members)) && community != Self::default();
        is_valid.then_some(community).ok_or(InvalidCommunity)
    }

    pub(crate) fn saved(&self) -> Option<SavedCommunity> {
        let Self { support, members } = *self;
        (*self != Self::default()).then_some(SavedCommunity { support, members })
    }

    pub fn support(&self) -> Support {
        self.support
    }

    /// The share of residents who are in a group.
    pub fn members(&self) -> f64 {
        self.members
    }

    pub(crate) fn give(&mut self, support: Support) {
        self.support = support;
    }

    /// The end of a month in a city with this share of its households under stress.
    pub(crate) fn pass_month(&mut self, stressed: f64) {
        let goal = would_join(self.support, stressed);
        let next = clamp01(self.members + JOINING * (goal - self.members));
        self.members = if next < LEAST { 0.0 } else { next };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn after(months: usize, mut it: Community, stressed: f64) -> Community {
        for _ in 0..months {
            it.pass_month(stressed);
        }
        it
    }

    fn with(support: Support) -> Community {
        Community {
            support,
            members: 0.0,
        }
    }

    #[test]
    fn people_join_slowly_and_leave_without_help() {
        let year = SUPPORTS.map(|it| after(12, with(it), 0.2).members());
        assert_eq!(year[0], 0.0);
        assert!(year.is_sorted_by(|a, b| a < b), "{year:?}");
        let mut full = after(600, with(Support::Staff), 0.0);
        assert!((full.members() - 0.7).abs() < 1e-6);
        let tired = after(600, with(Support::Staff), 0.5);
        assert!((tired.members() - 0.35).abs() < 1e-6);
        full.give(Support::None);
        assert_eq!(after(300, full, 0.0), Community::default());
    }

    #[test]
    fn neighbors_only_take_a_part_of_the_worries() {
        assert_eq!(worries(0.0), 1.0);
        assert!((worries(0.5) - 0.85).abs() < 1e-12);
        assert!((worries(2.0) - 0.7).abs() < 1e-12);
    }

    #[test]
    fn saves_only_have_what_can_be() {
        let load = |support, members| Community::load(Some(SavedCommunity { support, members }));
        for good in [with(Support::Rooms), after(3, with(Support::Staff), 0.1)] {
            assert_eq!(Community::load(good.saved()), Ok(good));
        }
        assert_eq!(Community::load(None), Ok(Community::default()));
        assert_eq!(Community::default().saved(), None);
        for members in [0.0, -0.1, 1.1, 1e-5, f64::NAN] {
            assert_eq!(load(Support::None, members), Err(InvalidCommunity));
        }
    }
}
