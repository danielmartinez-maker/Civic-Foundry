//! A selected firm's input inventory, conditional on cargo already on the road.

use super::firms::Firm;
use super::names::Partner;
use super::{Economy, ORDERS_AT, TICKS_PER_ORDERS};
use crate::junctions::Junctions;
use crate::network::Network;
use crate::obstructions::Effect;
use std::collections::BTreeMap;
use prism_domain::economy::{Commodity, OrderStatus};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct InputStockOutlook {
    pub commodity: Commodity,
    pub on_hand: f64,
    pub target: f64,
    pub dispatched: f64,
    pub waiting: f64,
    pub ticks_to_review: u64,
}

/// One dispatched order, never a waiting or historical request.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct InputArrivalBound {
    pub quantity: f64,
    pub road_ticks: Option<u64>,
}

impl InputStockOutlook {
    /// If every truck delivers before the firm uses any more input.
    pub fn short_after_delivery(self) -> f64 {
        (self.target - (self.on_hand + self.dispatched)).max(0.0)
    }
}

fn ticks_to_review(tick: u64) -> u64 {
    let phase = tick % TICKS_PER_ORDERS;
    if phase < ORDERS_AT {
        ORDERS_AT - phase
    } else {
        TICKS_PER_ORDERS - (phase - ORDERS_AT)
    }
}

impl Economy {
    /// Match the authoritative active order to exactly one carrier and cargo ID.
    /// This is a snapshot of remaining road travel, not an arrival promise.
    pub fn input_arrival_bounds(
        &self,
        firm: &Firm,
        network: &Network,
        junctions: &Junctions,
        effects: &[Effect],
        tick: u64,
    ) -> Vec<InputArrivalBound> {
        if !firm.is_open() {
            return Vec::new();
        }
        let commodity = firm.trade().consumes.commodity;
        let buyer = Partner::Firm(firm.number);
        if firm.stocks.get(commodity).target_stock <= 0.0 {
            return Vec::new();
        }
        let mut carriers = BTreeMap::new();
        for truck in self.trucks.list() {
            let cargo = &truck.shipment;
            if cargo.to == buyer && cargo.commodity == commodity {
                carriers
                    .entry(cargo.order)
                    .and_modify(|entry| *entry = None)
                    .or_insert(Some(truck));
            }
        }
        self.orders
            .active()
            .filter(|order| {
                order.destination == buyer
                    && order.commodity == commodity
                    && order.status == OrderStatus::Dispatched
            })
            .map(|order| {
                let road_ticks = carriers
                    .get(&order.number)
                    .and_then(|entry| *entry)
                    .filter(|truck| {
                        order.shipment == Some(truck.shipment.number)
                            && order.quantity == truck.shipment.quantity
                            && self.receiving_window().wait(tick) == 0
                    })
                    .and_then(|truck| truck.optimistic_road_ticks(network, junctions, effects));
                InputArrivalBound {
                    quantity: order.quantity,
                    road_ticks,
                }
            })
            .collect()
    }

    /// Read only active input orders; historical orders and exports do not arrive here.
    pub fn input_stock_outlook(&self, firm: &Firm, tick: u64) -> Option<InputStockOutlook> {
        if !firm.is_open() {
            return None;
        }
        let commodity = firm.trade().consumes.commodity;
        let stock = firm.stocks.get(commodity);
        if stock.target_stock <= 0.0 {
            return None;
        }
        let mut outlook = InputStockOutlook {
            commodity,
            on_hand: stock.on_hand,
            target: stock.target_stock,
            dispatched: 0.0,
            waiting: 0.0,
            ticks_to_review: ticks_to_review(tick),
        };
        // A dispatched order has exactly one matching truck and cargo token.
        // Counting its order and truck would count the same goods twice.
        let buyer = Partner::Firm(firm.number);
        for order in self
            .orders
            .active()
            .filter(|it| it.destination == buyer && it.commodity == commodity)
        {
            match order.status {
                OrderStatus::Waiting => outlook.waiting += order.quantity,
                OrderStatus::Dispatched => outlook.dispatched += order.quantity,
                OrderStatus::Cancelled | OrderStatus::Delivered => {}
            }
        }
        Some(outlook)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn countdown_refers_to_the_next_review_not_the_one_just_finished() {
        assert_eq!(ticks_to_review(0), 12);
        assert_eq!(ticks_to_review(11), 1);
        assert_eq!(ticks_to_review(12), 100);
        assert_eq!(ticks_to_review(13), 99);
        assert_eq!(ticks_to_review(111), 1);
        assert_eq!(ticks_to_review(112), 100);
    }
}
