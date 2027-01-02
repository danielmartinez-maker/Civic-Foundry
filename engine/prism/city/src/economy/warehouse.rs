//! Available warehouse space comes from firm stock and the existing cargo fleet.

use std::collections::HashMap;

use prism_domain::economy::{Commodity, FirmKind};

use super::firms::Firm;
use super::names::FirmNumber;
use super::trucks::{Shipment, Trucks};
use super::{Economy, TOLERANCE};

#[derive(Clone, Copy, Debug, Default)]
pub(super) struct CargoSpace {
    inbound: f64,
    return_hold: f64,
}

impl CargoSpace {
    pub(super) fn held(self) -> f64 {
        self.inbound + self.return_hold
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shelf {
    pub commodity: Commodity,
    pub limit: f64,
    pub on_hand: f64,
    pub inbound: f64,
    pub return_hold: f64,
    pub waiting_for_space: usize,
}

impl Shelf {
    pub fn free(self) -> f64 {
        f64::max(
            0.0,
            self.limit - self.on_hand - self.inbound - self.return_hold,
        )
    }
}

/// Ephemeral sums scanned only for an enabled production/dispatch round, or
/// for a selected warehouse. Nobody can acquire goods by taking shelf space.
#[derive(Default)]
pub(super) struct ShelfHolds(HashMap<(FirmNumber, Commodity), CargoSpace>);

impl ShelfHolds {
    pub(super) fn from_trucks(
        trucks: &Trucks,
        mut includes: impl FnMut(FirmNumber) -> bool,
    ) -> Self {
        let mut result = Self::default();
        // Saved trucks may be supplied in another order. Sum in vehicle order
        // so a reload cannot change a capacity decision at a boundary.
        for truck in trucks.named() {
            result.add(&truck.shipment, &mut includes);
        }
        result
    }

    pub(super) fn add(
        &mut self,
        shipment: &Shipment,
        mut includes: impl FnMut(FirmNumber) -> bool,
    ) {
        let good = shipment.commodity;
        if let Some(to) = shipment.to.firm().filter(|&number| includes(number)) {
            self.0.entry((to, good)).or_default().inbound += shipment.quantity;
        }
        if let Some(from) = shipment.from.firm().filter(|&number| includes(number)) {
            self.0.entry((from, good)).or_default().return_hold += shipment.quantity;
        }
    }

    pub(super) fn at(&self, firm: FirmNumber, good: Commodity) -> CargoSpace {
        self.0.get(&(firm, good)).copied().unwrap_or_default()
    }

    fn shelf(&self, firm: &Firm, good: Commodity) -> Shelf {
        // An older save can hold an unprepared stock. Use the same shelf rating
        // the next production/order round will initialize.
        let mut stocks = firm.stocks;
        stocks.prepare(firm.trade());
        let stock = stocks.get(good);
        let cargo = self.at(firm.number, good);
        Shelf {
            commodity: good,
            limit: stock.storage_capacity,
            on_hand: stock.on_hand,
            inbound: cargo.inbound,
            return_hold: cargo.return_hold,
            waiting_for_space: 0,
        }
    }

    pub(super) fn fits(&self, firm: &Firm, good: Commodity, quantity: f64) -> bool {
        quantity <= self.shelf(firm, good).free() + TOLERANCE
    }
}

pub(super) fn is_warehouse(firm: &Firm) -> bool {
    firm.kind == FirmKind::WholesaleLogistics && firm.is_open()
}

impl Economy {
    /// A presentation read of actual stock and truck holds. Waiting requests
    /// are shown separately and do not make claims against physical capacity.
    pub fn warehouse_shelves(&self, firm: &Firm) -> Option<Vec<Shelf>> {
        if !is_warehouse(firm) {
            return None;
        }
        let holds = ShelfHolds::from_trucks(&self.trucks, |number| firm.number == number);
        let mut waiting = [0; super::GOODS];
        if self.warehouse_admission().is_limited() {
            for order in self.orders.waiting() {
                if order.destination.firm() == Some(firm.number)
                    && !holds.fits(firm, order.commodity, order.quantity)
                {
                    waiting[order.commodity as usize] += 1;
                }
            }
        }
        let trade = firm.trade();
        let shelves = trade.goods.list().filter_map(|(good, _)| {
            let mut shelf = holds.shelf(firm, good);
            shelf.waiting_for_space = waiting[good as usize];
            (trade.deals_in(good)
                || shelf.on_hand > 0.0
                || shelf.inbound > 0.0
                || shelf.return_hold > 0.0
                || shelf.waiting_for_space > 0)
                .then_some(shelf)
        });
        Some(shelves.collect())
    }

    pub(super) fn warehouse_holds(&self) -> Option<ShelfHolds> {
        self.warehouse_admission().is_limited().then(|| {
            ShelfHolds::from_trucks(&self.trucks, |number| {
                self.firms.get(number).is_some_and(is_warehouse)
            })
        })
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct WarehouseShelfQuote {
    pub firm_id: String,
    pub commodity: Commodity,
    pub before: f64,
    pub after: f64,
    pub cost: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WarehouseShelfRefusal {
    NotAvailable,
    Capacity,
    Changed,
    InsufficientFunds,
}

impl Economy {
    /// Expand only the existing, prepared input shelf of an operating warehouse.
    pub fn warehouse_shelf_quote(
        &self,
        cell: usize,
    ) -> Result<WarehouseShelfQuote, WarehouseShelfRefusal> {
        let firm = self
            .firm_at(cell)
            .filter(|firm| is_warehouse(firm))
            .ok_or(WarehouseShelfRefusal::NotAvailable)?;
        let trade = firm.trade();
        let commodity = trade.consumes.commodity;
        let stock = firm.stocks.0[commodity as usize]
            .filter(|stock| stock.target_stock > 0.0 && stock.storage_capacity > 0.0)
            .ok_or(WarehouseShelfRefusal::NotAvailable)?;
        let before = stock.storage_capacity;
        let after = before + trade.storage * 0.25;
        if !after.is_finite() || after <= before || after > trade.storage * 2.0 {
            return Err(WarehouseShelfRefusal::Capacity);
        }
        Ok(WarehouseShelfQuote {
            firm_id: firm.number.to_string(),
            commodity,
            before,
            after,
            cost: 500.0,
        })
    }

    pub(crate) fn expand_warehouse_shelf(
        &mut self,
        cell: usize,
        expected_firm: &str,
        expected_capacity: f64,
    ) -> Result<WarehouseShelfQuote, WarehouseShelfRefusal> {
        let quote = self.warehouse_shelf_quote(cell)?;
        if quote.firm_id != expected_firm || quote.before != expected_capacity {
            return Err(WarehouseShelfRefusal::Changed);
        }
        let number = self.firm_at(cell).expect("quoted warehouse").number;
        self.firms
            .get_mut(number)
            .expect("quoted warehouse")
            .stocks
            .0[quote.commodity as usize]
            .as_mut()
            .expect("quoted shelf")
            .storage_capacity = quote.after;
        Ok(quote)
    }
}
