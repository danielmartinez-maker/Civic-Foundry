//! Groups of neighbors who help each other through hard times.

use prism_domain::community::SavedCommunity;
pub use prism_domain::community::Support;
use prism_world::js_math::clamp01;

use crate::features::Feature;

pub const SUPPORTS: [Support; 3] = [Support::None, Support::Rooms, Support::Staff];
/// How much of the worries about money and debts neighbors take away if everyone is in a
/// group.
const HELP: f64 = 0.3;
/// How much closer the share of members comes in a month to those who would join.
const JOINING: f64 = 0.05;
/// Fewer than this are nobody.
const LEAST: f64 = 0.001;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Community {
    support: Support,
    /// From 0 to 1.
    members: f64,
    area: Option<u32>,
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

/// The people of a city, as groups of neighbors find them.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Neighbors {
    pub residents: f64,
    /// The share of the households that are under stress.
    pub stressed: f64,
}

impl Feature for Community {
    type Saved = SavedCommunity;
    type Reads = Neighbors;

    fn of_saved(saved: Self::Saved) -> Self {
        let SavedCommunity { support, members } = saved;
        Self {
            support,
            members,
            area: None,
        }
    }

    fn to_saved(&self) -> Self::Saved {
        let Self {
            support, members, ..
        } = *self;
        SavedCommunity { support, members }
    }

    fn saved(&self) -> Option<SavedCommunity> {
        (self.support != Support::None || self.members != 0.0).then(|| self.to_saved())
    }

    fn can_be(&self, _: u64) -> bool {
        self.members == 0.0 || (LEAST..=1.0).contains(&self.members)
    }

    fn pass_month(&mut self, neighbors: Neighbors) -> f64 {
        if self.area.is_some() && neighbors.residents <= 0.0 {
            self.members = 0.0;
            return 0.0;
        }
        let goal = would_join(self.support, neighbors.stressed);
        let next = clamp01(self.members + JOINING * (goal - self.members));
        self.members = if next < LEAST { 0.0 } else { next };
        neighbors.residents * price(self.support)
    }
}

impl Community {
    pub fn area(&self) -> Option<u32> {
        self.area
    }

    pub(crate) fn set_area(&mut self, area: Option<u32>) {
        self.area = area;
    }

    pub(crate) fn clear_area(&mut self) {
        self.area = None;
        self.members = 0.0;
        self.support = Support::None;
    }

    /// Model the surviving share only over overlapping residents after a boundary change.
    pub(crate) fn rebase(&mut self, overlap: f64, residents: f64) {
        let share = if residents > 0.0 {
            self.members * clamp01(overlap / residents)
        } else {
            0.0
        };
        self.members = if share < LEAST { 0.0 } else { share };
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
}

#[cfg(test)]
mod tests {
    use super::*;

    fn after(months: usize, mut it: Community, stressed: f64) -> Community {
        for _ in 0..months {
            let cost = it.pass_month(Neighbors {
                residents: 100.0,
                stressed,
            });
            assert_eq!(cost, 100.0 * price(it.support()));
        }
        it
    }

    fn with(support: Support) -> Community {
        Community {
            support,
            members: 0.0,
            area: None,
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
        let load = |support, members| Community::load(Some(SavedCommunity { support, members }), 0);
        for good in [with(Support::Rooms), after(3, with(Support::Staff), 0.1)] {
            assert_eq!(Community::load(good.saved(), 0), Some(good));
        }
        assert_eq!(Community::load(None, 0), Some(Community::default()));
        assert_eq!(Community::default().saved(), None);
        for members in [0.0, -0.1, 1.1, 1e-5, f64::NAN] {
            assert_eq!(load(Support::None, members), None);
        }
    }
}
