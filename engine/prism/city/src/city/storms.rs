//! What storms do to a city, and crews that stand by.

use super::City;
use crate::obstructions::FallenTree;
use crate::storms::{Storm, StormCrews, crew_cost};

impl City {
    /// The storm that rages now.
    pub fn storm(&self) -> Option<Storm> {
        Storm::at(self.world.climate().seed, self.tick)
    }

    /// The one that people know will come.
    pub fn coming_storm(&self) -> Option<Storm> {
        Storm::coming(self.world.climate().seed, self.tick)
    }

    pub fn storm_crews(&self) -> &StormCrews {
        &self.storm_crews
    }

    /// Has crews stand by in this and all later storms.
    pub fn put_crews_on_call(&mut self, on_call: bool) {
        self.storm_crews.set_on_call(on_call);
    }

    /// What crews that stand by cost in each round of a storm.
    pub fn storm_crew_cost(&self) -> f64 {
        crew_cost(self.network.carriageways().len() / 2)
    }

    /// Pays the crews for a round if there is a storm.
    pub(crate) fn pay_storm_crews(&mut self) {
        if self.storm_crews.is_on_call() && self.storm().is_some() {
            self.storm_crews.work(self.storm_crew_cost());
        }
    }

    /// The trees that lie on streets now.
    pub fn fallen_trees(&self) -> Vec<FallenTree> {
        self.obstructions.fallen_trees(&self.network, self.tick)
    }
}
