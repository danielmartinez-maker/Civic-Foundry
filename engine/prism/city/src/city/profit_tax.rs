//! The tax on the profits of firms.

use super::City;
use crate::profit_tax::{Forecast, ProfitRate, ProfitTax};

impl City {
    pub fn profit_tax(&self) -> &ProfitTax {
        &self.profit_tax
    }

    /// Sets what firms pay when their books are settled next.
    pub(super) fn do_set_profit_tax(&mut self, rate: ProfitRate) {
        self.profit_tax.set_rate(rate);
    }

    pub fn forecast_profit_tax(&self, rate: ProfitRate) -> Forecast {
        self.economy.forecast_profit_tax(rate)
    }
}
