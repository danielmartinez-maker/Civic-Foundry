//! Petitions of residents to the mayor of a city.

use super::City;
use crate::opinion::Opinion;
use crate::petitions::{Ending, NothingToAnswer, Petition, Petitions};

impl City {
    pub fn petitions(&self) -> &Petitions {
        &self.petitions
    }

    /// Promises what the open petition asks for.
    pub(super) fn do_promise_petition(&mut self) -> Result<Petition, NothingToAnswer> {
        self.petitions.promise(self.tick)
    }

    pub(super) fn do_decline_petition(&mut self) -> Result<Petition, NothingToAnswer> {
        self.petitions.decline(self.tick)
    }

    /// What everyone would think, and vote today, if the open petition ended like this.
    /// `None` without a petition or without adults.
    pub fn votes_after(&self, ending: Ending) -> Option<Opinion> {
        self.petitions.open()?;
        let petitions = self.petitions.after(ending, self.tick);
        self.opinion_with(self.topics(), &self.swings(&petitions, &self.protests))
            .city
    }

    /// Residents see whether the mayor kept a promise, or ask for something.
    pub(super) fn review_petitions(&mut self, tick: u64) {
        if self.petitions.wants_opinion(tick) {
            let opinion = self.public_opinion();
            self.petitions.review(tick, &opinion.districts);
        }
    }
}
