//! Mayors who change their mind. A rule that is again what it was less than a year ago
//! makes voters doubt that the mayor has a plan.

use std::collections::BTreeMap;

pub use prism_domain::reversals::Rule;
use prism_domain::reversals::{SavedChange, SavedReversals};

/// How long people remember a change.
pub const MEMORY: u64 = 600;
/// The share of voters whom each reversal turns against the mayor.
pub const DOUBT: f64 = 0.02;
/// Never more than this.
pub const MOST_DOUBT: f64 = 0.1;

pub const RULES: [Rule; 14] = [
    Rule::MinimumWage,
    Rule::RentLimit,
    Rule::RentAssistance,
    Rule::Sentence,
    Rule::Filters,
    Rule::EmissionTax,
    Rule::ProfitTax,
    Rule::Subsidies,
    Rule::Meals,
    Rule::Vaccinations,
    Rule::Inspections,
    Rule::Auditors,
    Rule::Books,
    Rule::Pensions,
];

/// What each rule is, as a number. Those that are 0 may be missing.
pub(crate) type Rules = BTreeMap<Rule, u16>;

/// Changes that cannot be.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvalidReversals;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Reversals {
    known: Rules,
    changes: Vec<SavedChange>,
}

fn of(rules: &Rules, rule: Rule) -> u16 {
    rules.get(&rule).copied().unwrap_or(0)
}

/// Only those that are not 0.
fn set(rules: &Rules) -> Rules {
    let set = rules.iter().filter(|it| *it.1 != 0);
    set.map(|(&rule, &value)| (rule, value)).collect()
}

impl Reversals {
    /// Nobody knows what a city did that did not save it, so its rules of now count as those
    /// that it always had.
    pub(crate) fn load(
        saved: Option<SavedReversals>,
        now: u64,
        rules: &Rules,
    ) -> Result<Self, InvalidReversals> {
        let Some(SavedReversals { known, changes }) = saved else {
            return Ok(Self {
                known: set(rules),
                changes: Vec::new(),
            });
        };
        let is_valid = known.values().all(|&it| it != 0)
            && changes.iter().all(|it| it.tick <= now)
            && changes.is_sorted_by_key(|it| (it.tick, it.rule));
        is_valid
            .then_some(Self { known, changes })
            .ok_or(InvalidReversals)
    }

    pub(crate) fn saved(&self, rules: &Rules) -> Option<SavedReversals> {
        let is_new = *self == Self::default() && set(rules).is_empty();
        (!is_new).then(|| SavedReversals {
            known: self.known.clone(),
            changes: self.changes.clone(),
        })
    }

    /// The end of a month, with the rules of now.
    pub(crate) fn review(&mut self, tick: u64, rules: &Rules) {
        self.changes.retain(|it| it.tick + MEMORY > tick);
        for rule in RULES {
            let (before, now) = (of(&self.known, rule), of(rules, rule));
            if before == now {
                continue;
            }
            let mut earlier = self.changes.iter().filter(|it| it.rule == rule);
            let reversal = earlier.any(|it| it.from == now);
            self.changes.push(SavedChange {
                tick,
                rule,
                from: before,
                reversal,
            });
        }
        self.known = set(rules);
    }

    /// The rules that were turned around and when people forget it, the oldest first.
    pub fn remembered(&self, tick: u64) -> impl Iterator<Item = (Rule, u64)> {
        let changes = self.changes.iter().filter(|it| it.reversal);
        let changes = changes.map(|it| (it.rule, it.tick + MEMORY));
        changes.filter(move |it| it.1 > tick)
    }

    /// Those that were turned around after a tick.
    pub fn after(&self, tick: u64) -> impl Iterator<Item = Rule> {
        let changes = self.changes.iter().filter(move |it| it.tick > tick);
        changes.filter(|it| it.reversal).map(|it| it.rule)
    }

    /// The share of voters who are against the mayor because of it.
    pub fn doubt(&self, tick: u64) -> f64 {
        f64::min(self.remembered(tick).count() as f64 * DOUBT, MOST_DOUBT)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn meals(value: u16) -> Rules {
        BTreeMap::from([(Rule::Meals, value)])
    }

    #[test]
    fn who_goes_back_within_a_year_loses_votes() {
        let mut mayor = Reversals::default();
        mayor.review(50, &meals(1));
        assert_eq!(mayor.doubt(50), 0.0);
        mayor.review(100, &meals(1));
        mayor.review(150, &meals(0));
        assert_eq!(mayor.doubt(150), DOUBT);
        assert_eq!(mayor.after(100).collect::<Vec<_>>(), [Rule::Meals]);
        assert_eq!(mayor.after(150).count(), 0);
        mayor.review(200, &meals(1));
        assert_eq!(mayor.doubt(200), 2.0 * DOUBT);
        assert_eq!(mayor.doubt(750), DOUBT);
        mayor.review(800, &meals(1));
        assert_eq!(mayor.doubt(800), 0.0);
        assert!(mayor.changes.is_empty());
    }

    #[test]
    fn a_new_course_or_a_late_end_costs_nothing() {
        let mut mayor = Reversals::default();
        for (tick, value) in [(50, 1), (100, 2), (150, 3)] {
            mayor.review(tick, &meals(value));
        }
        assert_eq!(mayor.doubt(150), 0.0);
        let mut mayor = Reversals::default();
        mayor.review(50, &meals(1));
        mayor.review(650, &meals(0));
        assert_eq!(mayor.doubt(650), 0.0);
    }

    #[test]
    fn doubt_has_a_limit() {
        let mut mayor = Reversals::default();
        for month in 1..=9 {
            mayor.review(month * 50, &meals(month as u16 % 2));
        }
        assert_eq!(mayor.doubt(450), MOST_DOUBT);
    }

    #[test]
    fn older_cities_start_with_the_rules_they_have() {
        let old = Reversals::load(None, 900, &meals(1)).unwrap();
        let mut mayor = old.clone();
        mayor.review(950, &meals(0));
        assert_eq!(mayor.doubt(950), 0.0);
        assert!(old.saved(&meals(1)).is_some());
        // What was chosen since the month began is not lost.
        assert_eq!(Reversals::default().saved(&meals(0)), None);
        let fresh = Reversals::default().saved(&meals(1));
        let loaded = Reversals::load(fresh, 20, &meals(1)).unwrap();
        assert_eq!(loaded, Reversals::default());
    }

    #[test]
    fn changes_that_cannot_be_are_refused() {
        let change = |tick| SavedChange {
            tick,
            rule: Rule::Meals,
            from: 0,
            reversal: false,
        };
        let load = |known: Rules, ticks: &[u64]| {
            let changes = ticks.iter().map(|&it| change(it)).collect();
            Reversals::load(Some(SavedReversals { known, changes }), 100, &Rules::new())
        };
        assert!(load(meals(1), &[50, 100]).is_ok());
        assert_eq!(load(meals(0), &[]), Err(InvalidReversals));
        assert_eq!(load(meals(1), &[150]), Err(InvalidReversals));
        assert_eq!(load(meals(1), &[100, 50]), Err(InvalidReversals));
    }
}
