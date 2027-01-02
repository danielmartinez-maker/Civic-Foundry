//! Goals for players. They measure what the city really does and change nothing in it by
//! themselves: players choose what they take for a goal. A goal that is reached stays reached.

use crate::Invalid;
use std::collections::BTreeMap;

pub use prism_domain::goals::{ChallengeMetric, Goal, Reward, SavedChallenge};
use prism_domain::goals::{SavedGoals, SavedReached, SavedReward, SavedUnderWay};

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
/// The only historical charter that uses the Market Street result.
pub(crate) const MARKET_STREET_ID: &str = "market-street-1954";
/// The last month end at which the council accepts a demonstration.
pub const MARKET_STREET_DEADLINE: u64 = 4 * crate::city::TICKS_PER_MONTH;
/// Passenger equivalents who must finish, not board, on one qualifying bus line.
pub const MARKET_STREET_RIDERS: u32 = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CharterStatus {
    Open,
    Won(u64),
    Missed,
}

/// How long a city has to be good enough: a year.
pub const MONTHS: u32 = 12;
/// Smaller places do too easily what is hard for a city.
pub const LEAST_RESIDENTS: f64 = 250.0;

/// How many steps there are after the first tools: one for each size of a city.
pub const STEPS: u32 = 4;
/// Dollars for each resident, for those who take money for a goal.
const REWARD: f64 = 20.0;

/// Why there is no reward.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RewardRefusal {
    /// No goal is reached for which the player took nothing yet.
    NoGoal,
    /// The player has all tools already.
    HasTools,
}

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
    /// Whether players get their tools step by step.
    step_by_step: bool,
    /// What they took for goals.
    rewards: BTreeMap<Goal, Reward>,
    pub(crate) market_street_won_at: Option<u64>,
    custom_challenge: Option<SavedChallenge>,
}

/// Dollars that the region gives for a goal.
pub fn reward_money(residents: f64) -> f64 {
    (residents * REWARD).round()
}

/// A refusal leaves the authored challenge and journal unchanged.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChallengeRefusal {
    AlreadyExists,
    Missing,
    InvalidTarget,
    InvalidMonths,
    DeadlineOverflow,
}

impl ChallengeRefusal {
    pub fn message(self) -> &'static str {
        match self {
            Self::AlreadyExists => "Clear the existing challenge before starting another.",
            Self::Missing => "There is no custom challenge.",
            Self::InvalidTarget => "Choose a positive target within the allowed range.",
            Self::InvalidMonths => "Choose between one and twelve monthly reviews.",
            Self::DeadlineOverflow => "The challenge deadline is outside the supported clock.",
        }
    }
}

fn valid_target(metric: ChallengeMetric, target: u32) -> bool {
    let max = match metric {
        ChallengeMetric::Residents => 1_000_000,
        ChallengeMetric::RecurringBalance => 10_000_000,
    };
    (1..=max).contains(&target)
}

/// First regular goals review after the first new monthly settlement, then the last review.
pub fn challenge_reviews(challenge: &SavedChallenge) -> Option<(u64, u64)> {
    use crate::city::{EARLY_MONTH, TICKS_PER_MONTH};
    if !(1..=12).contains(&challenge.months) {
        return None;
    }
    let first = (challenge.started_at / TICKS_PER_MONTH)
        .checked_add(1)?
        .checked_mul(TICKS_PER_MONTH)?
        .checked_add(EARLY_MONTH)?;
    let last = first.checked_add(u64::from(challenge.months - 1) * TICKS_PER_MONTH)?;
    (last <= prism_domain::js_math::MAX_SAFE_INTEGER as u64).then_some((first, last))
}

impl Goals {
    pub(crate) fn load(saved: Option<SavedGoals>, tick: u64) -> Result<Self, Invalid> {
        let mut goals = Self::default();
        let Some(saved) = saved else {
            return Ok(goals);
        };
        for SavedReached { goal, tick: at } in saved.reached {
            if at > tick || goals.reached.insert(goal, at).is_some() {
                return Err(Invalid("goals"));
            }
        }
        for SavedUnderWay { goal, months } in saved.under_way {
            let is_possible = takes_a_year(goal)
                && (1..MONTHS).contains(&months)
                && !goals.reached.contains_key(&goal);
            if !is_possible || goals.under_way.insert(goal, months).is_some() {
                return Err(Invalid("goals"));
            }
        }
        if saved.market_street_won_at.is_some_and(|at| {
            at == 0
                || at > tick
                || at > MARKET_STREET_DEADLINE
                || !at.is_multiple_of(crate::city::TICKS_PER_MONTH)
        }) {
            return Err(Invalid("goals"));
        }
        goals.market_street_won_at = saved.market_street_won_at;
        goals.step_by_step = saved.step_by_step;
        for SavedReward { goal, reward } in saved.rewards {
            let is_possible = takes_a_year(goal) && goals.reached.contains_key(&goal);
            if !is_possible || goals.rewards.insert(goal, reward).is_some() {
                return Err(Invalid("goals"));
            }
        }
        Ok(goals)
    }

    pub(crate) fn saved(&self) -> Option<SavedGoals> {
        if self.reached.is_empty()
            && self.under_way.is_empty()
            && !self.step_by_step
            && self.rewards.is_empty()
            && self.market_street_won_at.is_none()
        {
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
            step_by_step: self.step_by_step,
            market_street_won_at: self.market_street_won_at,
            rewards: {
                let rewards = self.rewards.iter();
                rewards
                    .map(|(&goal, &reward)| SavedReward { goal, reward })
                    .collect()
            },
        })
    }

    pub(crate) fn load_custom_challenge(
        &mut self,
        saved: Option<SavedChallenge>,
        tick: u64,
    ) -> Result<(), Invalid> {
        if let Some(challenge) = saved {
            let (first, last) = challenge_reviews(&challenge).ok_or(Invalid("customChallenge"))?;
            if !valid_target(challenge.metric, challenge.target)
                || challenge.started_at > tick
                || challenge.won_at.is_some_and(|at| {
                    at < first
                        || at > last
                        || at > tick
                        || !(at - first).is_multiple_of(crate::city::TICKS_PER_MONTH)
                })
            {
                return Err(Invalid("customChallenge"));
            }
        }
        self.custom_challenge = saved;
        Ok(())
    }

    pub fn custom_challenge(&self) -> Option<SavedChallenge> {
        self.custom_challenge
    }

    pub(crate) fn start_custom_challenge(
        &mut self,
        metric: ChallengeMetric,
        target: u32,
        months: u32,
        tick: u64,
    ) -> Result<(), ChallengeRefusal> {
        if self.custom_challenge.is_some() {
            return Err(ChallengeRefusal::AlreadyExists);
        }
        if !valid_target(metric, target) {
            return Err(ChallengeRefusal::InvalidTarget);
        }
        if !(1..=12).contains(&months) {
            return Err(ChallengeRefusal::InvalidMonths);
        }
        let challenge = SavedChallenge {
            metric,
            target,
            months,
            started_at: tick,
            won_at: None,
        };
        challenge_reviews(&challenge).ok_or(ChallengeRefusal::DeadlineOverflow)?;
        self.custom_challenge = Some(challenge);
        Ok(())
    }

    pub(crate) fn clear_custom_challenge(&mut self) -> Result<(), ChallengeRefusal> {
        self.custom_challenge
            .take()
            .map(|_| ())
            .ok_or(ChallengeRefusal::Missing)
    }

    pub fn custom_challenge_status(&self, tick: u64) -> Option<CharterStatus> {
        let challenge = self.custom_challenge?;
        let (_, deadline) = challenge_reviews(&challenge)?;
        Some(if let Some(won) = challenge.won_at {
            CharterStatus::Won(won)
        } else if tick >= deadline {
            CharterStatus::Missed
        } else {
            CharterStatus::Open
        })
    }

    pub(crate) fn review_custom_challenge(&mut self, tick: u64, residents: f64, balance: f64) {
        let Some(challenge) = self.custom_challenge.as_mut() else {
            return;
        };
        let Some((first, last)) = challenge_reviews(challenge) else {
            return;
        };
        if challenge.won_at.is_some()
            || tick < first
            || tick > last
            || !(tick - first).is_multiple_of(crate::city::TICKS_PER_MONTH)
        {
            return;
        }
        let value = match challenge.metric {
            ChallengeMetric::Residents => residents,
            ChallengeMetric::RecurringBalance => balance,
        };
        if value >= f64::from(challenge.target) {
            challenge.won_at = Some(tick);
        }
    }

    /// The tick at which it was.
    pub fn reached(&self, goal: Goal) -> Option<u64> {
        self.reached.get(&goal).copied()
    }

    /// How many months in a row the city was good enough.
    pub fn months(&self, goal: Goal) -> u32 {
        self.under_way.get(&goal).copied().unwrap_or(0)
    }

    /// Whether players get their tools step by step.
    pub fn is_step_by_step(&self) -> bool {
        self.step_by_step
    }

    pub(crate) fn grow_step_by_step(&mut self, is_wanted: bool) {
        self.step_by_step = is_wanted;
    }

    /// How many steps the player has made, up to [`STEPS`]. Only tools ask for it: what is in
    /// the city works in the same way.
    pub fn step(&self) -> u32 {
        if !self.step_by_step {
            return STEPS;
        }
        let sizes = self.reached.keys().filter(|it| !takes_a_year(**it));
        let taken = self.rewards.values().filter(|it| **it == Reward::Tools);
        STEPS.min((sizes.count() + taken.count()) as u32)
    }

    /// The first goal for which the player can take something.
    pub fn unrewarded(&self) -> Option<Goal> {
        let reached = self.reached.keys().copied();
        let mut open = reached.filter(|it| takes_a_year(*it) && !self.rewards.contains_key(it));
        open.next()
    }

    /// What the player took for a goal.
    pub fn reward(&self, goal: Goal) -> Option<Reward> {
        self.rewards.get(&goal).copied()
    }

    pub(crate) fn take(&mut self, reward: Reward) -> Result<Goal, RewardRefusal> {
        let goal = self.unrewarded().ok_or(RewardRefusal::NoGoal)?;
        if reward == Reward::Tools && self.step() >= STEPS {
            return Err(RewardRefusal::HasTools);
        }
        self.rewards.insert(goal, reward);
        Ok(goal)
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
    fn steps_come_with_size_or_as_a_reward() {
        let mut goals = Goals::default();
        assert_eq!(goals.step(), STEPS, "all tools from the start");
        goals.grow_step_by_step(true);
        assert_eq!(goals.step(), 0);
        assert_eq!(goals.take(Reward::Money), Err(RewardRefusal::NoGoal));
        for month in 1..=12 {
            goals.review(month * 50, &GOOD);
        }
        assert_eq!(goals.step(), 1, "a village");
        for step in 2..=4 {
            assert!(goals.take(Reward::Tools).is_ok());
            assert_eq!(goals.step(), step);
        }
        assert_eq!(goals.take(Reward::Tools), Err(RewardRefusal::HasTools));
        for _ in 0..3 {
            assert!(goals.take(Reward::Money).is_ok());
        }
        assert_eq!(goals.take(Reward::Money), Err(RewardRefusal::NoGoal));
        assert_eq!(Goals::load(goals.saved(), 600), Ok(goals.clone()));
        let mut wrong = goals.saved().unwrap();
        wrong.rewards.push(wrong.rewards[0]);
        assert_eq!(
            Goals::load(Some(wrong), 600),
            Err(Invalid("goals")),
            "twice"
        );
        let mut wrong = goals.saved().unwrap();
        wrong.reached.retain(|it| it.goal != Goal::Work);
        assert_eq!(Goals::load(Some(wrong), 600), Err(Invalid("goals")));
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
        let refused = Err(CityError::Damaged("goals"));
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
