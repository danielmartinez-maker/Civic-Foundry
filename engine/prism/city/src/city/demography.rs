//! Who would live in the city in later years if nobody moved.

use super::City;
use crate::demography::Demography;
use crate::stress::Stress;

impl City {
    /// With the health that people have now, and as many births as their stress allows.
    pub fn demography(&self) -> Demography {
        let stress = self.stress_at_home();
        Demography::of(&self.households, |household| {
            let stress = household.home().and_then(|home| stress.get(&home));
            stress.map_or(1.0, Stress::births)
        })
    }
}
