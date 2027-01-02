//! Municipal warehouse contracts expand the existing stock owner.

use super::City;
use crate::economy::warehouse::{WarehouseShelfQuote, WarehouseShelfRefusal};

impl City {
    pub fn quote_warehouse_expansion(
        &self,
        cell: usize,
    ) -> Result<WarehouseShelfQuote, WarehouseShelfRefusal> {
        self.economy.warehouse_shelf_quote(cell)
    }

    pub(super) fn do_expand_warehouse_capacity(
        &mut self,
        cell: usize,
        firm: &str,
        expected: f64,
    ) -> Result<WarehouseShelfQuote, WarehouseShelfRefusal> {
        let quote = self.quote_warehouse_expansion(cell)?;
        if quote.firm_id != firm || quote.before != expected {
            return Err(WarehouseShelfRefusal::Changed);
        }
        self.treasury
            .try_debit(quote.cost, "Municipal warehouse shelf contract".to_owned())
            .map_err(|_| WarehouseShelfRefusal::InsufficientFunds)?;
        // No freight, firm or shelf can change between quote and application.
        self.economy.expand_warehouse_shelf(cell, firm, expected)
    }
}
