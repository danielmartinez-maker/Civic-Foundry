//! Grants from the region to a city.

use super::City;
use crate::grants::{Grant, Grants, NoOffer, PROJECTS, Project, Standing};
use crate::zones::ZoneKind;

impl City {
    pub fn grants(&self) -> &Grants {
        &self.grants
    }

    /// How well the city does what the region pays for, from 0 to 1.
    pub fn grant_standing(&self, project: Project) -> f64 {
        match project {
            Project::Work => self.employment_rate(),
            Project::Services => self.service_quality(ZoneKind::Residential),
            Project::Health => self.healthcare_reach(),
            Project::Parks => self.park_access().share(),
        }
    }

    /// Accepts the offer of the region, and gets the first half of the money.
    pub fn accept_grant(&mut self) -> Result<Grant, NoOffer> {
        self.grants.accept(self.tick, &mut self.treasury)
    }

    pub(super) fn review_grants(&mut self, tick: u64) {
        let standing = if self.grants.wants_standing(tick) {
            PROJECTS.map(|it| self.grant_standing(it))
        } else {
            Standing::default()
        };
        let residents = self.population;
        self.grants
            .review(tick, residents, standing, &mut self.treasury);
    }
}
