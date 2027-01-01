//! Reading the water meters, and what everyone pays for that.

use std::collections::BTreeMap;

use super::City;
use crate::tariffs::SocialTariff;
use crate::utility_board::PriceRefusal;
use crate::water_charges::{FeeRefusal, READINGS_PER_MONTH, WaterBill, WaterCharges, units_each};

impl City {
    pub fn water_charges(&self) -> &WaterCharges {
        &self.water_charges
    }

    /// Sets what each unit of water costs, from the next reading on.
    pub(super) fn do_set_water_price(&mut self, price: f64) -> Result<(), PriceRefusal> {
        if self.utility_board.is_there() {
            return Err(PriceRefusal::Board);
        }
        let result = self.water_charges.set_price(price);
        result.map_err(|_| PriceRefusal::Price)
    }

    /// Sets what each home and firm with running water pays in a month, whatever it uses.
    pub(super) fn do_set_water_fee(&mut self, fee: f64) -> Result<(), FeeRefusal> {
        if self.utility_board.is_there() {
            return Err(FeeRefusal::Board);
        }
        self.water_charges.set_base_fee(fee)
    }

    /// What the building in a cell pays. `None` if its meter was not read, or if roads or
    /// utilities changed since.
    pub fn water_bill(&self, cell: usize) -> Option<WaterBill> {
        let (_, water) = self.water_meter(cell)?;
        let firm = self.economy.firm_at(cell).filter(|firm| firm.is_open());
        let jobs = firm.map_or(0.0, |firm| f64::from(firm.filled_jobs));
        let people = self.households.people_at(cell);
        let taken = people + jobs;
        let units_each = units_each(water.delivered_units, self.places_at(cell), taken);
        // Firms can pay another price, and households with low incomes too.
        let low_incomes = self.households.low_incomes_at(cell);
        let spared = low_incomes * (1.0 - self.social_tariff.share());
        let pays_nothing = self.social_tariff == SocialTariff::Free;
        let units = units_each * (taken - if pays_nothing { low_incomes } else { 0.0 });
        let price = self.water_charges.price() * READINGS_PER_MONTH;
        let firm_share = self.water_charges.firm_share().value();
        let paid = units_each * (people - spared + jobs * firm_share);
        let fee = if water.delivered_units == 0 {
            0.0
        } else {
            self.water_charges.base_fee()
        };
        let (homes, low_homes) = self.households.homes_at(cell);
        let spared_fees = low_homes * (1.0 - self.social_tariff.share()) * fee;
        let firm_fee = f64::from(u8::from(firm.is_some())) * firm_share * fee;
        Some(WaterBill {
            monthly: paid * price + homes * fee - spared_fees + firm_fee,
            spared: units_each * spared * price + spared_fees,
            paid_share: if water.delivered_units == 0 {
                0.0
            } else {
                units / water.delivered_units as f64
            },
        })
    }

    /// How many people can live and work in a building.
    pub(super) fn places_at(&self, cell: usize) -> f64 {
        let building = self.buildings.on_lots().get(&cell);
        building.map_or(0.0, |building| {
            let definition = building.definition;
            f64::from(definition.resident_capacity + definition.job_capacity)
        })
    }

    /// Everyone pays for the water that just came, and a part of the base fee.
    pub(super) fn charge_for_water(&mut self) {
        if self.water_charges.is_free() {
            return;
        }
        let price = self.water_charges.price();
        let fee = self.water_charges.base_fee() / READINGS_PER_MONTH;
        let mut taken = self.households.people_by_cell().clone();
        for firm in self.economy.firms().filter(|firm| firm.is_open()) {
            *taken.entry(firm.cell).or_default() += f64::from(firm.filled_jobs);
        }
        let readings = self.water_readings().iter();
        let prices: BTreeMap<_, _> = readings
            .map(|water| {
                let taken = taken.get(&water.cell).copied().unwrap_or(0.0);
                let units = units_each(water.delivered_units, self.places_at(water.cell), taken);
                let has_water = water.delivered_units > 0;
                (
                    water.cell,
                    (units * price, if has_water { fee } else { 0.0 }),
                )
            })
            .collect();
        let price_at = |cell| prices.get(&cell).map_or(0.0, |it| it.0);
        let fee_at = |cell| prices.get(&cell).map_or(0.0, |it| it.1);
        let homes = self.pay_from_homes(price_at, fee_at);
        let share = self.water_charges.firm_share().value();
        let firms = self
            .economy
            .pay_for_water(|cell| price_at(cell) * share, |cell| fee_at(cell) * share);
        let firms = firms as f64 / 100.0;
        self.water_charges.collect(homes + firms);
    }
}
