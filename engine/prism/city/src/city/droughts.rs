//! What droughts do to the water of the city, and saving water.

use super::City;
use crate::droughts::Drought;
use crate::water::{self, Sources};

/// Units of water in a pass.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WaterOutlook {
    /// What the plants of now make, without what they hold.
    pub makes: u64,
    /// What the buildings of now use.
    pub needs: u64,
}

impl City {
    pub fn drought(&self) -> Option<Drought> {
        Drought::at(self.world.climate().seed, self.tick)
    }

    /// The one that people know will come.
    pub fn coming_drought(&self) -> Option<Drought> {
        Drought::coming(self.world.climate().seed, self.tick)
    }

    /// From 0 for a usual year to 1 for the worst drought.
    pub fn dryness(&self) -> f64 {
        self.drought().map_or(0.0, |it| it.dryness)
    }

    /// Whether everyone has to save water.
    pub fn is_saving_water(&self) -> bool {
        self.is_saving_water
    }

    pub fn save_water(&mut self, saves: bool) {
        self.is_saving_water = saves;
    }

    /// The water of now, or how it would be if it were as dry as that.
    pub fn water_outlook(&self, dryness: Option<f64>) -> WaterOutlook {
        let dryness = dryness.unwrap_or_else(|| self.dryness());
        let consumers = self.consumers();
        let sources = Sources::of(&self.world, dryness);
        let pass = water::plan(&self.utilities, &self.road_groups, &sources, &consumers);
        WaterOutlook {
            makes: pass.production_units,
            needs: consumers.iter().map(|it| it.water_demand).sum(),
        }
    }
}
