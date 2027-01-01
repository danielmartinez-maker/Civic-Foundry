//! Reading what plants collected, and what everyone pays for that.

use std::collections::BTreeMap;

use super::City;
use crate::sewage_charges::{READINGS_PER_MONTH, SewageBill, SewageCharges, units_each};
use crate::tariffs::SocialTariff;
use crate::utility_board::PriceRefusal;

impl City {
    pub fn sewage_charges(&self) -> &SewageCharges {
        &self.sewage_charges
    }

    /// Sets what each unit of collected sewage costs, from the next reading on.
    pub(super) fn do_set_sewage_price(&mut self, price: f64) -> Result<(), PriceRefusal> {
        if self.utility_board.is_there() {
            return Err(PriceRefusal::Board);
        }
        let result = self.sewage_charges.set_price(price);
        result.map_err(|_| PriceRefusal::Price)
    }

    /// What the building in a cell pays. `None` if sewage was not read, or if roads or
    /// utilities changed since.
    pub fn sewage_bill(&self, cell: usize) -> Option<SewageBill> {
        let (_, sewage) = self.sewage_meter(cell)?;
        let firm = self.economy.firm_at(cell).filter(|firm| firm.is_open());
        let jobs = firm.map_or(0.0, |firm| f64::from(firm.filled_jobs));
        let people = self.households.people_at(cell);
        let taken = people + jobs;
        let units_each = units_each(sewage.collected_units, self.places_at(cell), taken);
        // Firms can pay another price, and households with low incomes too.
        let low_incomes = self.households.low_incomes_at(cell);
        let spared = low_incomes * (1.0 - self.social_tariff.share());
        let pays_nothing = self.social_tariff == SocialTariff::Free;
        let units = units_each * (taken - if pays_nothing { low_incomes } else { 0.0 });
        let price = self.sewage_charges.price() * READINGS_PER_MONTH;
        let paid = units_each * (people - spared + jobs * self.sewage_charges.firm_share().value());
        Some(SewageBill {
            monthly: paid * price,
            spared: units_each * spared * price,
            paid_share: if sewage.collected_units == 0 {
                0.0
            } else {
                units / sewage.collected_units as f64
            },
        })
    }

    /// Everyone pays for the sewage that plants just collected.
    pub(super) fn charge_for_sewage(&mut self) {
        let price = self.sewage_charges.price();
        if price == 0.0 {
            return;
        }
        let mut taken = self.households.people_by_cell().clone();
        for firm in self.economy.firms().filter(|firm| firm.is_open()) {
            *taken.entry(firm.cell).or_default() += f64::from(firm.filled_jobs);
        }
        let readings = self.sewage_readings().iter();
        let prices: BTreeMap<_, _> = readings
            .map(|sewage| {
                let taken = taken.get(&sewage.cell).copied().unwrap_or(0.0);
                let units = units_each(sewage.collected_units, self.places_at(sewage.cell), taken);
                (sewage.cell, units * price)
            })
            .collect();
        let price_at = |cell| prices.get(&cell).copied().unwrap_or(0.0);
        let homes = self.pay_from_homes(price_at, |_| 0.0);
        let share = self.sewage_charges.firm_share().value();
        let firms = self.economy.pay_for_sewage(|cell| price_at(cell) * share) as f64 / 100.0;
        self.sewage_charges.collect(homes + firms);
    }
}
