//! Goals for players. They measure what the city really does and change nothing in it.
//! A goal that is reached stays reached.

use std::collections::BTreeMap;

pub use prism_domain::goals::Goal;
use prism_domain::goals::{SavedGoals, SavedReached, SavedUnderWay};

pub const GOALS: [Goal; 10] = [
    Goal::Village,
    Goal::Town,
    Goal::City,
    Goal::Metropolis,
    Goal::Budget,
    Goal::Work,
    Goal::Services,
    Goal::Health,
    Goal::Parks,
    Goal::Approval,
];
/// How long a city has to be good enough: a year.
pub const MONTHS: u32 = 12;
/// Smaller places do too easily what is hard for a city.
pub const LEAST_RESIDENTS: f64 = 250.0;

/// Saved goals that cannot be.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvalidGoals;

/// How the city does. All but the first two are shares from 0 to 1.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Measures {
    pub residents: f64,
    /// Dollars that the last month left over.
    pub balance: f64,
    pub employment: f64,
    pub services: f64,
    pub health: f64,
    pub parks: f64,
    pub approval: f64,
}

/// What a goal is about: the value now, and the least that is enough.
pub fn standing(goal: Goal, measures: &Measures) -> (f64, f64) {
    match goal {
        Goal::Village => (measures.residents, LEAST_RESIDENTS),
        Goal::Town => (measures.residents, 1_000.0),
        Goal::City => (measures.residents, 5_000.0),
        Goal::Metropolis => (measures.residents, 20_000.0),
        Goal::Budget => (measures.balance, 0.0),
        Goal::Work => (measures.employment, 0.92),
        Goal::Services => (measures.services, 0.7),
        Goal::Health => (measures.health, 0.7),
        Goal::Parks => (measures.parks, 0.6),
        Goal::Approval => (measures.approval, 0.6),
    }
}

/// Whether the city must be good enough for a year. The others are reached at once.
pub fn takes_a_year(goal: Goal) -> bool {
    !matches!(
        goal,
        Goal::Village | Goal::Town | Goal::City | Goal::Metropolis
    )
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Goals {
    /// With the tick.
    reached: BTreeMap<Goal, u64>,
    /// Months in a row.
    under_way: BTreeMap<Goal, u32>,
}

impl Goals {
    pub(crate) fn load(saved: Option<SavedGoals>, tick: u64) -> Result<Self, InvalidGoals> {
        let mut goals = Self::default();
        let Some(saved) = saved else {
            return Ok(goals);
        };
        for SavedReached { goal, tick: at } in saved.reached {
            if at > tick || goals.reached.insert(goal, at).is_some() {
                return Err(InvalidGoals);
            }
        }
        for SavedUnderWay { goal, months } in saved.under_way {
            let is_possible = takes_a_year(goal)
                && (1..MONTHS).contains(&months)
                && !goals.reached.contains_key(&goal);
            if !is_possible || goals.under_way.insert(goal, months).is_some() {
                return Err(InvalidGoals);
            }
        }
        Ok(goals)
    }

    pub(crate) fn saved(&self) -> Option<SavedGoals> {
        if *self == Self::default() {
            return None;
        }
        let reached = self.reached.iter();
        let under_way = self.under_way.iter();
        Some(SavedGoals {
            reached: reached
                .map(|(&goal, &tick)| SavedReached { goal, tick })
                .collect(),
            under_way: under_way
                .map(|(&goal, &months)| SavedUnderWay { goal, months })
                .collect(),
        })
    }

    /// The tick at which it was.
    pub fn reached(&self, goal: Goal) -> Option<u64> {
        self.reached.get(&goal).copied()
    }

    /// How many months in a row the city was good enough.
    pub fn months(&self, goal: Goal) -> u32 {
        self.under_way.get(&goal).copied().unwrap_or(0)
    }

    /// Each month.
    pub(crate) fn review(&mut self, tick: u64, measures: &Measures) {
        for goal in GOALS {
            if self.reached.contains_key(&goal) {
                continue;
            }
            let (value, least) = standing(goal, measures);
            let needed = if takes_a_year(goal) { MONTHS } else { 1 };
            if value < least || measures.residents < LEAST_RESIDENTS {
                self.under_way.remove(&goal);
                continue;
            }
            let months = self.months(goal) + 1;
            if months >= needed {
                self.under_way.remove(&goal);
                self.reached.insert(goal, tick);
            } else {
                self.under_way.insert(goal, months);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::city::{City, CityError};

    const GOOD: Measures = Measures {
        residents: 300.0,
        balance: 10.0,
        employment: 1.0,
        services: 0.9,
        health: 0.9,
        parks: 0.9,
        approval: 0.9,
    };

    #[test]
    fn a_place_grows_from_village_to_metropolis_and_never_back() {
        let mut goals = Goals::default();
        for (month, residents) in [249.0, 250.0, 5_000.0, 100.0].into_iter().enumerate() {
            let measures = Measures {
                residents,
                balance: -1.0,
                ..Measures::default()
            };
            goals.review(month as u64 * 50, &measures);
        }
        assert_eq!(goals.reached(Goal::Village), Some(50));
        assert_eq!(goals.reached(Goal::Town), Some(100));
        assert_eq!(goals.reached(Goal::City), Some(100));
        assert_eq!(goals.reached(Goal::Metropolis), None);
    }

    #[test]
    fn a_city_must_do_well_for_a_whole_year() {
        let mut goals = Goals::default();
        for month in 1..=11 {
            goals.review(month * 50, &GOOD);
        }
        assert_eq!(goals.reached(Goal::Budget), None);
        assert_eq!(goals.months(Goal::Budget), 11);
        // One bad month in one thing.
        goals.review(
            600,
            &Measures {
                balance: -1.0,
                ..GOOD
            },
        );
        assert_eq!(
            (goals.months(Goal::Budget), goals.reached(Goal::Budget)),
            (0, None)
        );
        for goal in GOALS
            .into_iter()
            .filter(|&it| takes_a_year(it) && it != Goal::Budget)
        {
            assert_eq!(goals.reached(goal), Some(600), "{goal:?}");
            assert_eq!(goals.months(goal), 0);
        }
        for month in 13..=24 {
            goals.review(month * 50, &GOOD);
        }
        assert_eq!(goals.reached(Goal::Budget), Some(1_200));
        assert_eq!(goals.reached(Goal::Work), Some(600));
    }

    #[test]
    fn small_places_do_not_count() {
        let mut goals = Goals::default();
        for month in 1..=20 {
            goals.review(
                month * 50,
                &Measures {
                    residents: 249.0,
                    ..GOOD
                },
            );
        }
        assert_eq!(goals, Goals::default());
    }

    #[test]
    fn a_city_measures_itself_each_month() {
        let mut city = City::living().ok().unwrap();
        let mut save = serde_json::to_value(city.saved()).unwrap();
        assert!(save.get("goals").is_none());
        let measures = city.goal_measures();
        assert_eq!(measures.residents, city.population());
        assert!((0.0..=1.0).contains(&measures.health) && measures.health > 0.0);
        // Progress goes on in a loaded city, or is lost if it no longer does well.
        save["goals"] = serde_json::json!({
            "reached": [{ "goal": "village", "tick": 1 }],
            "underWay": [{ "goal": "parks", "months": 11 }],
        });
        let mut loaded = City::load(save.to_string().as_bytes()).unwrap();
        assert_eq!(loaded.goals().months(Goal::Parks), 11);
        for _ in 0..50 {
            city.step().unwrap();
            loaded.step().unwrap();
        }
        assert_eq!(loaded.goals().months(Goal::Parks), 0);
        assert_eq!(loaded.goals().reached(Goal::Village), Some(1));
        // They change nothing else.
        let mut after = serde_json::to_value(loaded.saved()).unwrap();
        after.as_object_mut().unwrap().remove("goals");
        assert_eq!(after, serde_json::to_value(city.saved()).unwrap());
    }

    #[test]
    fn cities_with_impossible_goals_are_refused() {
        let save = serde_json::to_value(City::living().ok().unwrap().saved()).unwrap();
        let load = |reached: &[(&str, u64)], under_way: &[(&str, u32)]| {
            let reached = reached.iter();
            let reached =
                reached.map(|(goal, tick)| serde_json::json!({ "goal": goal, "tick": tick }));
            let under_way = under_way.iter();
            let under_way = under_way
                .map(|(goal, months)| serde_json::json!({ "goal": goal, "months": months }));
            let mut save = save.clone();
            save["goals"] = serde_json::json!({
                "reached": reached.collect::<Vec<_>>(),
                "underWay": under_way.collect::<Vec<_>>(),
            });
            City::load(save.to_string().as_bytes()).map(|_| ())
        };
        let refused = Err(CityError::Goals);
        assert_eq!(load(&[("work", 1)], &[("parks", 11)]), Ok(()));
        assert_eq!(load(&[("work", 1_000_000)], &[]), refused, "in the future");
        assert_eq!(load(&[("work", 1), ("work", 2)], &[]), refused, "twice");
        assert_eq!(load(&[("work", 1)], &[("work", 2)]), refused, "both");
        assert_eq!(
            load(&[], &[("work", 2), ("work", 3)]),
            refused,
            "twice under way"
        );
        assert_eq!(load(&[], &[("work", 0)]), refused, "no months");
        assert_eq!(load(&[], &[("work", 12)]), refused, "a whole year");
        assert_eq!(load(&[], &[("town", 3)]), refused, "a goal without months");
        assert!(load(&[("moon", 1)], &[]).is_err());
    }
}
