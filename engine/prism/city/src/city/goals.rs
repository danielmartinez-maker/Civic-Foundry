//! What a city says of its goals.

use super::City;
use crate::goals::{
    ChallengeMetric, ChallengeRefusal, CharterStatus, Goal, Goals, LEAST_RESIDENTS, Measures,
    Reward, RewardRefusal, reward_money,
};
use crate::zones::ZoneKind;

impl City {
    pub fn goals(&self) -> &Goals {
        &self.goals
    }

    /// Whether players get their tools step by step from now on. The city does not change.
    pub(super) fn do_grow_step_by_step(&mut self, is_wanted: bool) {
        self.goals.grow_step_by_step(is_wanted);
    }

    /// Takes something for the first goal for which the player took nothing yet.
    pub(super) fn do_choose_reward(&mut self, reward: Reward) -> Result<Goal, RewardRefusal> {
        let goal = self.goals.take(reward)?;
        if reward == Reward::Money {
            let amount = reward_money(self.population());
            self.treasury.credit(amount, "Reward of the region".into());
        }
        Ok(goal)
    }

    /// How the city does now.
    pub fn goal_measures(&self) -> Measures {
        let opinion = self.public_opinion().city;
        Measures {
            residents: self.population(),
            balance: self.conditions.settlement.net_recurring_balance,
            employment: self.employment_rate(),
            services: self.service_quality(ZoneKind::Residential),
            health: self.healthcare_reach(),
            parks: self.park_access().share(),
            approval: opinion.map_or(0.0, |it| it.approval),
        }
    }

    /// How well healthcare reaches residents on average.
    pub(super) fn healthcare_reach(&self) -> f64 {
        let (mut reached, mut residents) = (0.0, 0.0);
        for (home, count) in self.households.housed() {
            let access = self.access.get(&home.address.cell);
            reached += count * access.map_or(0.0, |it| it.healthcare);
            residents += count;
        }
        if residents > 0.0 {
            reached / residents
        } else {
            0.0
        }
    }

    /// The charter is specific to its map origin. The city remains playable after either outcome.
    pub fn market_street_status(&self) -> Option<crate::goals::CharterStatus> {
        use crate::goals::{CharterStatus, MARKET_STREET_DEADLINE, MARKET_STREET_ID};
        if self.papers.map.scenario_id.as_deref() != Some(MARKET_STREET_ID) {
            return None;
        }
        Some(if let Some(at) = self.goals.market_street_won_at {
            CharterStatus::Won(at)
        } else if self.tick >= MARKET_STREET_DEADLINE {
            CharterStatus::Missed
        } else {
            CharterStatus::Open
        })
    }

    /// Completed riders on the best single active bus line with at least three stops;
    /// None if no line qualifies. Never sum overlapping lines or count boardings.
    pub fn market_street_riders(&self) -> Option<f64> {
        self.transit
            .lines()
            .values()
            .filter(|line| {
                line.is_enabled
                    && line.stops.len() >= 3
                    && line.mode == prism_domain::transit::TransitMode::Bus
            })
            .map(|line| line.ledger.completed_passenger_weight)
            .reduce(f64::max)
    }

    pub(super) fn review_market_street(&mut self, tick: u64) {
        use crate::goals::{MARKET_STREET_DEADLINE, MARKET_STREET_ID, MARKET_STREET_RIDERS};
        if tick <= MARKET_STREET_DEADLINE
            && self.papers.map.scenario_id.as_deref() == Some(MARKET_STREET_ID)
            && self.goals.market_street_won_at.is_none()
            && self
                .market_street_riders()
                .is_some_and(|n| n >= f64::from(MARKET_STREET_RIDERS))
        {
            self.goals.market_street_won_at = Some(tick);
        }
    }

    pub(super) fn do_start_custom_challenge(
        &mut self,
        metric: ChallengeMetric,
        target: u32,
        months: u32,
    ) -> Result<(), ChallengeRefusal> {
        self.goals
            .start_custom_challenge(metric, target, months, self.tick)
    }

    pub(super) fn do_clear_custom_challenge(&mut self) -> Result<(), ChallengeRefusal> {
        self.goals.clear_custom_challenge()
    }

    pub fn custom_challenge_status(&self) -> Option<CharterStatus> {
        self.goals.custom_challenge_status(self.tick)
    }

    pub fn custom_challenge_value(&self) -> Option<f64> {
        let challenge = self.goals.custom_challenge()?;
        Some(match challenge.metric {
            ChallengeMetric::Residents => self.population(),
            ChallengeMetric::RecurringBalance => self.conditions.settlement.net_recurring_balance,
        })
    }

    pub(super) fn review_goals(&mut self, tick: u64) {
        // Nothing else counts in small places, and asking everyone takes time.
        let measures = if self.population() < LEAST_RESIDENTS {
            Measures {
                residents: self.population(),
                ..Measures::default()
            }
        } else {
            self.goal_measures()
        };
        self.goals.review(tick, &measures);
        self.goals.review_custom_challenge(
            tick,
            measures.residents,
            self.conditions.settlement.net_recurring_balance,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn good_town() -> City {
        let mut save = serde_json::to_value(City::living().ok().unwrap().saved()).unwrap();
        save["goals"] = serde_json::json!({
            "reached": [{ "goal": "work", "tick": 1 }, { "goal": "parks", "tick": 1 }],
            "underWay": [],
        });
        City::load(save.to_string().as_bytes()).unwrap()
    }

    #[test]
    fn players_choose_what_they_get_for_a_goal() {
        let mut city = good_town();
        let before = city.treasury.balance();
        assert_eq!(
            city.choose_reward(Reward::Tools),
            Err(RewardRefusal::HasTools)
        );
        assert_eq!(city.choose_reward(Reward::Money), Ok(Goal::Work));
        let gain = city.treasury.balance() - before;
        assert_eq!(gain, reward_money(city.population()));
        city.grow_step_by_step(true);
        assert_eq!(city.choose_reward(Reward::Tools), Ok(Goal::Parks));
        assert_eq!(city.treasury.balance(), before + gain);
        let loaded = City::load(&city.save_file().unwrap()).ok().unwrap();
        assert_eq!(loaded.goals(), city.goals());
    }

    #[test]
    fn locked_system_still_simulates() {
        let mut free = City::living().ok().unwrap();
        let mut in_steps = free.clone();
        in_steps.grow_step_by_step(true);
        for _ in 0..300 {
            free.step().unwrap();
            in_steps.step().unwrap();
        }
        in_steps.grow_step_by_step(false);
        let texts = [&free, &in_steps].map(|it| serde_json::to_string(&it.saved()).unwrap());
        assert!(texts[0] == texts[1]);
    }
}
