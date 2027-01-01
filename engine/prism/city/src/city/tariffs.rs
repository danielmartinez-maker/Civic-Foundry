//! What firms pay for water and sewage, compared to homes.

use super::City;
use crate::tariffs::{Bills, FirmShare, NoSuchShare};
use crate::water_charges::{READINGS_PER_MONTH, units_each};

impl City {
    /// Sets how much more or less than homes firms pay for water, from the next reading on.
    pub(super) fn do_set_water_share(&mut self, share: f64) -> Result<(), NoSuchShare> {
        self.water_charges.set_firm_share(FirmShare::new(share)?);
        Ok(())
    }

    /// Sets how much more or less than homes firms pay for sewage.
    pub(super) fn do_set_sewage_share(&mut self, share: f64) -> Result<(), NoSuchShare> {
        self.sewage_charges.set_firm_share(FirmShare::new(share)?);
        Ok(())
    }

    /// What everyone pays for water, if all pay the price of homes.
    pub fn water_bills(&self) -> Bills {
        let readings = self.water_readings().iter();
        let readings = readings.map(|it| (it.cell, it.delivered_units));
        self.bills(readings, self.water_charges.price())
    }

    /// What everyone pays for sewage, if all pay the price of homes.
    pub fn sewage_bills(&self) -> Bills {
        let readings = self.sewage_readings().iter();
        let readings = readings.map(|it| (it.cell, it.collected_units));
        self.bills(readings, self.sewage_charges.price())
    }

    fn bills(&self, readings: impl Iterator<Item = (usize, u64)>, price: f64) -> Bills {
        let people = self.households.people_by_cell();
        let mut bills = Bills::default();
        for (cell, units) in readings {
            let people = people.get(&cell).copied().unwrap_or(0.0);
            let firm = self.economy.firm_at(cell).filter(|firm| firm.is_open());
            let jobs = firm.map_or(0.0, |firm| f64::from(firm.filled_jobs));
            let units = units_each(units, self.places_at(cell), people + jobs);
            let each = units * price * READINGS_PER_MONTH;
            bills.homes += people * each;
            bills.low_incomes += self.households.low_incomes_at(cell) * each;
            bills.firms += jobs * each;
        }
        bills
    }
}
