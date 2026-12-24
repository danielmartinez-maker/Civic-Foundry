//! Elections in a city.

use super::City;
use crate::elections::{Elections, TICKS_PER_TERM};

impl City {
    pub fn elections(&self) -> &Elections {
        &self.elections
    }

    /// Lets residents vote if this is the day.
    pub(super) fn hold_election(&mut self, tick: u64) {
        if !tick.is_multiple_of(TICKS_PER_TERM) {
            return;
        }
        if let Some(opinion) = self.public_opinion().city {
            self.elections.hold(tick, &opinion, self.taxes.rates());
        }
    }

    /// Whether the council watches the money, after a defeat.
    pub fn is_watched(&self) -> bool {
        self.elections.tax_limit(self.tick).is_some()
    }
}
