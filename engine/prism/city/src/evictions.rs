//! When owners can evict households that do not pay their rent.

pub use prism_domain::evictions::Rule;
use prism_domain::evictions::SavedEvictions;

/// Ticks between a new rule and the first evictions, for a last notice to all.
pub const NOTICE: u64 = 50;
/// The share of all cases that courts decide in a month.
pub const DECIDED: f64 = 0.1;
/// The share of those with neither a home nor a bed who leave the city in a month.
const LEAVING: f64 = 0.25;
/// Households that owe this many months of rent pay nothing for the upkeep of buildings.
pub const FAR_BEHIND: f64 = 3.0;
/// The part of their share of the upkeep that owners do not pay either.
pub const NEGLECT: f64 = 0.5;

/// Saved rules that cannot be.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvalidEvictions;

/// How many months of rent a household owes before owners can go to court.
pub fn months(rule: Rule) -> f64 {
    match rule {
        Rule::ThreeMonths => 3.0,
        Rule::SixMonths => 6.0,
    }
}

/// How many people leave in a month if so many have neither a home nor a bed. Only whole
/// people do.
pub(crate) fn leaving(without_bed: f64) -> f64 {
    f64::min((without_bed * LEAVING).ceil(), without_bed.floor()).max(0.0)
}

/// The rule of the city, if it has one.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Evictions(Option<SavedEvictions>);

impl Evictions {
    pub(crate) fn load(saved: Option<SavedEvictions>, tick: u64) -> Result<Self, InvalidEvictions> {
        let is_valid = saved.is_none_or(|it| {
            let people = it.evicted.is_finite() && it.evicted >= 0.0;
            people && it.from <= tick.saturating_add(NOTICE)
        });
        is_valid.then_some(Self(saved)).ok_or(InvalidEvictions)
    }

    pub(crate) fn saved(&self) -> Option<SavedEvictions> {
        self.0
    }

    pub fn rule(&self) -> Option<Rule> {
        self.0.map(|it| it.rule)
    }

    /// The first tick at which courts can decide.
    pub fn from(&self) -> Option<u64> {
        self.0.map(|it| it.from)
    }

    /// How many people lost their home in the last month.
    pub fn evicted(&self) -> f64 {
        self.0.map_or(0.0, |it| it.evicted)
    }

    pub(crate) fn note(&mut self, evicted: f64) {
        if let Some(it) = &mut self.0 {
            it.evicted = evicted;
        }
    }

    /// Changes the rule. Everyone gets notice of one that lets owners evict earlier.
    pub(crate) fn choose(&mut self, rule: Option<Rule>, tick: u64) {
        self.0 = rule.map(|rule| {
            let milder = self.0.filter(|old| months(old.rule) <= months(rule));
            SavedEvictions {
                rule,
                from: milder.map_or(tick + NOTICE, |old| old.from),
                evicted: self.evicted(),
            }
        });
    }

    /// How many months of rent a household must owe to lose its home at a tick. `None` if
    /// nobody can lose it.
    pub(crate) fn limit(&self, tick: u64) -> Option<f64> {
        let active = self.0.filter(|it| tick >= it.from);
        active.map(|it| months(it.rule))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stricter_rules_begin_after_a_notice() {
        let mut it = Evictions::default();
        assert_eq!(it.limit(1_000), None);
        it.choose(Some(Rule::SixMonths), 100);
        assert_eq!((it.limit(149), it.limit(150)), (None, Some(6.0)));
        // To choose the same again changes nothing.
        it.choose(Some(Rule::SixMonths), 200);
        assert_eq!(it.limit(200), Some(6.0));
        it.choose(Some(Rule::ThreeMonths), 200);
        assert_eq!((it.limit(249), it.limit(250)), (None, Some(3.0)));
        // A milder rule needs no notice.
        it.choose(Some(Rule::SixMonths), 300);
        assert_eq!(it.limit(300), Some(6.0));
        it.choose(None, 310);
        assert_eq!((it.limit(900), it), (None, Evictions::default()));
    }

    #[test]
    fn whole_people_leave_until_nobody_is_left() {
        let left = [0.0, 0.9, 1.0, 3.0, 8.5, 40.0].map(leaving);
        assert_eq!(left, [0.0, 0.0, 1.0, 1.0, 3.0, 10.0]);
        assert_eq!(leaving(-5.0), 0.0);
    }

    #[test]
    fn a_notice_goes_on_if_the_rule_gets_milder() {
        let mut it = Evictions::default();
        it.choose(Some(Rule::ThreeMonths), 100);
        it.choose(Some(Rule::SixMonths), 110);
        assert_eq!((it.limit(149), it.limit(150)), (None, Some(6.0)));
    }

    #[test]
    fn saves_keep_the_rule_and_refuse_what_cannot_be() {
        assert_eq!(Evictions::default().saved(), None);
        let mut it = Evictions::default();
        it.choose(Some(Rule::SixMonths), 100);
        it.note(2.5);
        let saved = it.saved().expect("there is a rule");
        assert_eq!(Evictions::load(Some(saved), 100), Ok(it));
        let refused = [
            SavedEvictions { from: 151, ..saved },
            SavedEvictions {
                evicted: -1.0,
                ..saved
            },
            SavedEvictions {
                evicted: f64::NAN,
                ..saved
            },
        ];
        for bad in refused {
            assert_eq!(Evictions::load(Some(bad), 100), Err(InvalidEvictions));
        }
    }
}
