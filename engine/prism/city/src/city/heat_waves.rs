//! Heat waves in a city, and who suffers in them.

use std::collections::BTreeMap;

use super::City;
use crate::heat_waves::{HeatRisk, HeatWave, MIDSUMMER, USUAL};
use crate::households::members;

impl City {
    /// The heat wave that lasts now.
    pub fn heat_wave(&self) -> Option<HeatWave> {
        HeatWave::at(self.world.climate().seed, self.tick)
    }

    /// The one that people know will come.
    pub fn coming_heat_wave(&self) -> Option<HeatWave> {
        HeatWave::coming(self.world.climate().seed, self.tick)
    }

    /// How much those in each home suffer in the heat wave of now, or would in one at the
    /// height of summer. By cell.
    pub fn heat_risks(&self) -> BTreeMap<usize, HeatRisk> {
        let mut people: BTreeMap<usize, (f64, f64)> = BTreeMap::new();
        for (home, kind, households) in self.households.groups() {
            let who = members(kind);
            let (all, seniors) = people.entry(home.address.cell).or_default();
            *all += households * who.count();
            *seniors += households * who.seniors;
        }
        let lived_in = people.into_iter().filter(|(_, (all, _))| *all > 0.0);
        let risks = lived_in.map(|(cell, (all, seniors))| {
            let risk = HeatRisk::new(
                self.heat_in_wave(cell),
                seniors / all,
                self.supplied(cell).0,
            );
            (cell, risk)
        });
        risks.collect()
    }

    pub fn heat_risk_at(&self, cell: usize) -> Option<HeatRisk> {
        self.heat_risks().get(&cell).copied()
    }

    /// The temperature in a cell now, or in a usual heat wave if there is none.
    fn heat_in_wave(&self, cell: usize) -> f64 {
        if self.heat_wave().is_some() {
            return self.heat(cell).local.air_temperature;
        }
        let climate = self.world.climate();
        let weather = climate.weather(MIDSUMMER as f64, 0.0);
        let usual = weather.map_or(0.0, |it| it.reference_temperature);
        self.local_heat(cell, usual + USUAL).air_temperature
    }

    /// What services a building needed when that was last measured.
    #[cfg(test)]
    pub(crate) fn needs_at(&self, cell: usize) -> Option<&crate::service_demand::Needs> {
        self.needs.get(&cell)
    }
}
