//! What happens to the power stations and water plants of a city, and what players can do.

use std::collections::BTreeMap;

use super::City;
use crate::breakdowns::{CareRefusal, Health, Perils, REPAIR_TICKS, UtilityCare, luck, rush_price};
use crate::difficulty::trouble;
use crate::floods::DEEP;
use crate::utilities::WATER_CAPACITY;

impl City {
    /// How a power station or water plant is, and what could be done. `None` for anything
    /// else.
    pub fn utility_care(&self, cell: usize) -> Option<UtilityCare> {
        let mut all = self.utilities.list().iter();
        let utility = all.find(|it| it.cell == cell && it.kind.can_break())?;
        let health = utility.health;
        Some(UtilityCare {
            health,
            // Nobody can work under water.
            rush: health
                .rushed(self.tick)
                .filter(|_| !self.is_flooded(cell))
                .map(|ready| (rush_price(utility.kind), ready)),
            overhaul: health.overhaul_price(utility.kind),
        })
    }

    /// Hires a crew that repairs sooner. Returns what it cost.
    pub(super) fn do_rush_repair(&mut self, cell: usize) -> Result<f64, CareRefusal> {
        let care = self.utility_care(cell).ok_or(CareRefusal::Unavailable)?;
        let (price, ready) = care.rush.ok_or(CareRefusal::Unneeded)?;
        let health = Health {
            repaired_tick: Some(ready),
            ..care.health
        };
        self.pay_for_care(cell, price, "Rush repair of", health)
    }

    /// Makes a facility as good as new, if that costs what the player agreed to. Returns
    /// what it cost.
    pub(super) fn do_overhaul_utility(
        &mut self,
        cell: usize,
        agreed: f64,
    ) -> Result<f64, CareRefusal> {
        let care = self.utility_care(cell).ok_or(CareRefusal::Unavailable)?;
        let price = care.overhaul.ok_or(CareRefusal::Unneeded)?;
        if price != agreed {
            return Err(CareRefusal::PriceChanged);
        }
        self.pay_for_care(cell, price, "Overhaul", Health::default())
    }

    fn pay_for_care(
        &mut self,
        cell: usize,
        price: f64,
        what: &str,
        after: Health,
    ) -> Result<f64, CareRefusal> {
        let utility = self.utilities.breakable_at(cell);
        let utility = utility.ok_or(CareRefusal::Unavailable)?;
        self.treasury
            .try_debit(price, format!("{what} {}", utility.kind.label()))
            .map_err(|_| CareRefusal::InsufficientFunds)?;
        utility.health = after;
        Ok(price)
    }

    /// Wears everything down after power and water flowed, and sees what breaks and what
    /// is repaired.
    pub(crate) fn check_utilities(&mut self, tick: u64) {
        let unpaid = 1.0 - self.services.payment_ratio();
        let seed = self.world.climate().seed;
        let trouble = trouble(self.difficulty);
        let tunnels = *self.service_tunnels();
        let usual = Perils {
            trouble,
            repair_ticks: tunnels.repair_ticks(REPAIR_TICKS),
            ..Perils::USUAL
        };
        let perils = self.storm().map_or(usual, |storm| Perils {
            storm: storm.strength,
            repair_ticks: tunnels.repair_ticks(self.storm_crews.repair_ticks()),
            ..usual
        });
        let mut loads = BTreeMap::new();
        for station in self.last_stations() {
            loads.insert(station.facility_id.clone(), station.load);
        }
        for plant in self.last_plants() {
            let load = plant.delivered_units as f64 / WATER_CAPACITY as f64;
            loads.insert(plant.facility_id.clone(), load.min(1.0));
        }
        let flooded = self.flooded();
        for utility in self.utilities.breakable_mut() {
            if flooded.get(&utility.cell).is_some_and(|&it| it > DEEP) {
                utility.health.drown(tick);
                continue;
            }
            if trouble == 0.0 && !utility.health.is_broken() {
                continue;
            }
            let load = loads.get(&utility.id).copied().unwrap_or(0.0);
            let luck = luck(seed, &utility.id, tick);
            utility.health.check(tick, load, unpaid, luck, perils);
        }
    }
}
