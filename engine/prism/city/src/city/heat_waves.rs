//! Heat waves in a city, and who suffers in them.

use std::collections::BTreeMap;

use super::City;
use crate::cooling_centers::{CoolingCenters, Home, Refuge};
use crate::heat_waves::{HeatRisk, HeatWave, MIDSUMMER, USUAL};
use crate::households::members;

impl City {
    /// The heat wave that lasts now.
    pub fn heat_wave(&self) -> Option<HeatWave> {
        HeatWave::at(self.fate(), self.tick)
    }

    /// The one that people know will come.
    pub fn coming_heat_wave(&self) -> Option<HeatWave> {
        HeatWave::coming(self.fate(), self.tick)
    }

    pub fn cooling_centers(&self) -> &CoolingCenters {
        &self.cooling_centers
    }

    /// Has public buildings take people in, in this and all later heat waves.
    pub(super) fn do_open_cooling_centers(&mut self, open: bool) {
        self.cooling_centers.set_open(open);
    }

    /// Who goes to which cooling center, or would if they were open.
    pub fn refuge(&self) -> Refuge {
        self.find_refuge(&self.risks_at_home())
    }

    fn find_refuge(&self, risks: &BTreeMap<usize, HeatRisk>) -> Refuge {
        let people = self.households.people_by_cell();
        let homes: Vec<_> = risks
            .iter()
            .map(|(&cell, risk)| Home {
                cell,
                people: people.get(&cell).copied().unwrap_or_default(),
                risk: risk.score,
            })
            .collect();
        let services = self.services.list().iter();
        let services = services.map(|it| (it.cell, it.definition.kind));
        let power = self.supply.power.service_ratio;
        Refuge::find(services, &homes, self.streets(), power)
    }

    /// How much those in each home suffer in the heat wave of now, or would in one at the
    /// height of summer. By cell.
    pub fn heat_risks(&self) -> BTreeMap<usize, HeatRisk> {
        let mut risks = self.risks_at_home();
        if self.cooling_centers.is_open() {
            for (cell, share) in self.find_refuge(&risks).sheltered {
                if let Some(risk) = risks.get_mut(&cell) {
                    risk.shelter(share);
                }
            }
        }
        risks
    }

    /// The same if nobody could go anywhere.
    fn risks_at_home(&self) -> BTreeMap<usize, HeatRisk> {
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

    /// Opens the cooling centers for a round if there is a heat wave.
    pub(super) fn run_cooling_centers(&mut self) {
        if self.cooling_centers.is_open() && self.heat_wave().is_some() {
            let cost = self.refuge().cost();
            self.cooling_centers.run(cost);
        }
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

#[cfg(test)]
mod utility_audit_tests {
    use super::*;
    #[test]
    fn refuge_matches_the_previous_per_home_lookup() {
        let mut city = City::living().ok().unwrap();
        for _ in 0..50 {
            city.step().unwrap();
        }
        let risks = city.risks_at_home();
        assert!(!risks.is_empty());
        let homes: Vec<_> = risks
            .iter()
            .map(|(&cell, risk)| Home {
                cell,
                people: city.households.people_at(cell),
                risk: risk.score,
            })
            .collect();
        let services = city
            .services
            .list()
            .iter()
            .map(|it| (it.cell, it.definition.kind));
        let old = Refuge::find(
            services,
            &homes,
            city.streets(),
            city.supply.power.service_ratio,
        );
        assert_eq!(city.refuge(), old);
    }
}
