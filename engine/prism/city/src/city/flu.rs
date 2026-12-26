//! Flu among those who live in a city.

use super::City;
use crate::flu::{self, Flu, FluReport, Household};
use crate::households::members;

impl City {
    pub fn flu(&self) -> &Flu {
        &self.flu
    }

    pub fn flu_report(&self) -> FluReport {
        self.flu.report(&self.flu_homes())
    }

    /// When the flu comes that people know of.
    pub fn coming_flu(&self) -> Option<u64> {
        flu::coming(self.fate(), self.tick)
    }

    /// Has clinics and hospitals vaccinate people each autumn and winter from now on.
    pub fn offer_vaccinations(&mut self, offered: bool) {
        self.flu.set_vaccinating(offered);
    }

    /// The share of workers who are not ill.
    pub fn attendance(&self) -> f64 {
        let flu = if self.flu.is_there() {
            self.flu_report().sick_workers
        } else {
            0.0
        };
        (1.0 - flu) * (1.0 - self.long_illness.lost_work())
    }

    pub(super) fn spread_flu(&mut self, tick: u64) {
        let homes = self.flu_homes();
        self.flu.advance(self.fate(), tick, &homes);
    }

    /// In the order of their cells.
    fn flu_homes(&self) -> Vec<Household> {
        let mut homes = vec![Household::default(); self.world.terrain().elevation.len()];
        for (home, kind, households) in self.households.groups() {
            let who = members(kind);
            let home = &mut homes[home.address.cell];
            home.people += households * who.count();
            home.workers += households * (who.youths + who.adults);
            home.pupils += households * who.children;
        }
        let homes = homes.into_iter().enumerate();
        let homes = homes.filter(|(_, home)| home.people > 0.0);
        let homes = homes.map(|(cell, home)| Household {
            cell,
            care: self.access.get(&cell).map_or(0.0, |it| it.healthcare),
            ..home
        });
        homes.collect()
    }
}
