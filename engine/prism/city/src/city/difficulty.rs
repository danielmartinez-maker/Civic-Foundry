//! How hard a city is.

use super::City;
use crate::breakdowns::Health;
use crate::difficulty::{Difficulty, SANDBOX_FUNDS, SANDBOX_REFILL, funds_share, trouble};
use crate::weather::Fate;

const START: &str = "Difficulty of the city";

impl City {
    pub fn difficulty(&self) -> Difficulty {
        self.difficulty
    }

    /// Sets how hard a city is that has just been founded, and gives it the money for that.
    pub(super) fn do_begin(&mut self, difficulty: Difficulty) {
        self.difficulty = difficulty;
        let funds = self.treasury.balance();
        if difficulty.is_usual() {
            return;
        }
        if trouble(difficulty) == 0.0 {
            for utility in self.utilities.breakable_mut() {
                utility.health = Health::default();
            }
        }
        let wanted = if difficulty == Difficulty::Sandbox {
            SANDBOX_FUNDS
        } else {
            (funds * funds_share(difficulty)).round()
        };
        if wanted > funds {
            self.treasury.credit(wanted - funds, START.to_owned());
        } else if wanted < funds {
            self.treasury
                .try_debit(funds - wanted, START.to_owned())
                .expect("no more than there is");
        }
    }

    /// Gives a city in the sandbox new money when much of it is spent.
    pub(super) fn refill_treasury(&mut self) {
        let funds = self.treasury.balance();
        if self.difficulty == Difficulty::Sandbox && funds < SANDBOX_REFILL {
            self.treasury
                .credit(SANDBOX_FUNDS - funds, "Sandbox money".to_owned());
        }
    }

    /// What decides which troubles come to this city.
    pub(crate) fn fate(&self) -> Fate {
        Fate {
            seed: self.world.climate().seed,
            trouble: trouble(self.difficulty),
        }
    }
}
