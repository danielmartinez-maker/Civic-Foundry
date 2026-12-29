//! What a city says of its goals.

use super::City;
use crate::goals::{Goals, LEAST_RESIDENTS, Measures};
use crate::zones::ZoneKind;

impl City {
    pub fn goals(&self) -> &Goals {
        &self.goals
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
    }
}
