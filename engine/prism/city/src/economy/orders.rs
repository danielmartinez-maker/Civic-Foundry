//! Who wants which goods, and what they cost at the door.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use prism_domain::economy::{Commodity, OrderStatus, PartnerKind, SavedOrder, SavedOrders};
use prism_domain::js_math::MAX_SAFE_INTEGER;
use prism_world::drainage::Grid;
use serde::Serialize;

use crate::economy::firms::{FIRM, Firm};
use crate::economy::names::{Number, Partner, Place};
use crate::economy::stocks::Goods;

const ORDER: &str = "order:";
pub const SHIPMENT: &str = "shipment:";

const HANDLING_PER_UNIT: f64 = 0.4;
const IMPORT_MULTIPLIER: f64 = 1.15;
const TRANSPORT_PER_UNIT_TICK: f64 = 0.002 * 10.0;
/// What a supplier's low stock counts as, for each unit.
const STOCK_RISK_PER_UNIT: f64 = 1.5;
/// Spare stock, compared to an order, that is without risk.
const COMFORTABLE_STOCK: f64 = 2.0;
/// Orders are never smaller than this when dividing by them.
const SMALLEST_QUANTITY: f64 = 1e-9;

pub const SUPPLY_PRIORITY: f64 = 1.0;
pub const EXPORT_PRIORITY: f64 = 0.5;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Order {
    pub number: Number,
    pub commodity: Commodity,
    pub quantity: f64,
    pub destination: Partner,
    pub created_tick: u64,
    /// The highest goes first.
    pub priority: f64,
    pub status: OrderStatus,
    pub shipment: Option<Number>,
    /// Who exports the goods.
    pub exporter: Option<Number>,
}

impl Order {
    pub fn is_active(&self) -> bool {
        matches!(self.status, OrderStatus::Waiting | OrderStatus::Dispatched)
    }
}

/// Saved orders that share a name, have one that is still to be given, or name a
/// place that is not there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvalidOrders;

#[derive(Clone, Debug, PartialEq)]
pub struct Orders {
    all: BTreeMap<Number, Order>,
    active: BTreeSet<Number>,
    next: u64,
}

impl Orders {
    pub fn load(saved: SavedOrders, grid: &Grid) -> Result<Self, InvalidOrders> {
        let next = saved.next_order_id;
        if !(1..=MAX_SAFE_INTEGER as u64).contains(&next) {
            return Err(InvalidOrders);
        }
        let mut orders = Self {
            all: BTreeMap::new(),
            active: BTreeSet::new(),
            next,
        };
        for saved in saved.orders {
            let order = load_order(&saved, grid).ok_or(InvalidOrders)?;
            let is_new = orders.all.insert(order.number, order).is_none();
            if !is_new || order.number.0 >= next {
                return Err(InvalidOrders);
            }
            if order.is_active() {
                orders.active.insert(order.number);
            }
        }
        Ok(orders)
    }

    pub fn saved(&self) -> SavedOrders {
        SavedOrders {
            orders: self.all.values().map(save_order).collect(),
            next_order_id: self.next,
        }
    }

    pub fn all(&self) -> impl Iterator<Item = &Order> {
        self.all.values()
    }

    pub fn get(&self, number: Number) -> Option<&Order> {
        self.all.get(&number)
    }

    /// Those that wait or are on their way, in the order of their names.
    pub fn active(&self) -> impl Iterator<Item = &Order> {
        self.active.iter().map(|number| &self.all[number])
    }

    pub fn waiting(&self) -> impl Iterator<Item = &Order> {
        let active = self.active();
        active.filter(|order| order.status == OrderStatus::Waiting)
    }

    /// How much is ordered for each firm already.
    pub fn inbound(&self) -> HashMap<(Number, Commodity), f64> {
        let mut inbound = HashMap::new();
        for order in self.active() {
            if let Partner::Firm(firm) = order.destination {
                *inbound.entry((firm, order.commodity)).or_insert(0.0) += order.quantity;
            }
        }
        inbound
    }

    pub fn add(
        &mut self,
        commodity: Commodity,
        quantity: f64,
        destination: Partner,
        exporter: Option<Number>,
        tick: u64,
    ) {
        let number = Number(self.next);
        self.next += 1;
        let order = Order {
            number,
            commodity,
            quantity,
            destination,
            created_tick: tick,
            priority: match destination {
                Partner::Firm(_) => SUPPLY_PRIORITY,
                Partner::Gateway(_) => EXPORT_PRIORITY,
            },
            status: OrderStatus::Waiting,
            shipment: None,
            exporter,
        };
        self.all.insert(number, order);
        self.active.insert(number);
    }

    pub fn send(&mut self, number: Number, shipment: Number) {
        self.change(number, OrderStatus::Dispatched);
        if let Some(order) = self.all.get_mut(&number) {
            order.shipment = Some(shipment);
        }
    }

    /// Lets an order wait for another truck.
    pub fn retry(&mut self, number: Number) {
        self.change(number, OrderStatus::Waiting);
        if let Some(order) = self.all.get_mut(&number) {
            order.shipment = None;
        }
    }

    pub fn deliver(&mut self, number: Number) {
        self.change(number, OrderStatus::Delivered);
    }

    pub fn cancel(&mut self, number: Number) {
        self.change(number, OrderStatus::Cancelled);
    }

    /// Cancels what is active and matches.
    pub fn cancel_if(&mut self, is_cancelled: impl Fn(&Order) -> bool) {
        let cancelled = self.active().filter(|order| is_cancelled(order));
        let cancelled: Vec<_> = cancelled.map(|order| order.number).collect();
        for number in cancelled {
            self.cancel(number);
        }
    }

    fn change(&mut self, number: Number, status: OrderStatus) {
        let Some(order) = self.all.get_mut(&number) else {
            return;
        };
        order.status = status;
        if order.is_active() {
            self.active.insert(number);
        } else {
            self.active.remove(&number);
        }
    }
}

pub fn load_partner(kind: PartnerKind, id: &str, grid: &Grid) -> Option<Partner> {
    match kind {
        PartnerKind::Firm => Number::read(FIRM, id).map(Partner::Firm),
        PartnerKind::Gateway => Place::read_gateway(id, grid).map(Partner::Gateway),
    }
}

pub fn save_partner(partner: Partner) -> (PartnerKind, String) {
    match partner {
        Partner::Firm(number) => (PartnerKind::Firm, format!("{FIRM}{}", number.0)),
        Partner::Gateway(place) => (PartnerKind::Gateway, place.gateway_id()),
    }
}

fn load_order(saved: &SavedOrder, grid: &Grid) -> Option<Order> {
    let shipment = match &saved.assigned_shipment_id {
        Some(id) => Some(Number::read(SHIPMENT, id)?),
        None => None,
    };
    let exporter = match &saved.origin_firm_id {
        Some(id) => Some(Number::read(FIRM, id)?),
        None => None,
    };
    let destination = load_partner(saved.destination_kind, &saved.destination_id, grid)?;
    let is_valid = saved.quantity.is_finite()
        && saved.quantity >= 0.0
        && saved.priority.is_finite()
        && exporter.is_some() == destination.gateway().is_some();
    is_valid.then_some(Order {
        number: Number::read(ORDER, &saved.id)?,
        commodity: saved.commodity,
        quantity: saved.quantity,
        destination,
        created_tick: saved.created_tick,
        priority: saved.priority,
        status: saved.status,
        shipment,
        exporter,
    })
}

fn save_order(order: &Order) -> SavedOrder {
    let (destination_kind, destination_id) = save_partner(order.destination);
    let name = |prefix, number: Option<Number>| {
        number.map(|number: Number| format!("{prefix}{}", number.0))
    };
    SavedOrder {
        id: order_id(order.number),
        commodity: order.commodity,
        quantity: order.quantity,
        destination_kind,
        destination_id,
        created_tick: order.created_tick,
        priority: order.priority,
        status: order.status,
        assigned_shipment_id: name(SHIPMENT, order.shipment),
        origin_firm_id: name(FIRM, order.exporter),
    }
}

pub fn order_id(number: Number) -> String {
    format!("{ORDER}{}", number.0)
}

pub fn read_order(id: &str) -> Option<Number> {
    Number::read(ORDER, id)
}

/// Someone who could send the goods.
#[derive(Clone, Copy, Debug)]
pub struct Offer {
    pub from: Partner,
    /// Units that they have.
    pub available: f64,
    /// Compared to usual prices.
    pub price_multiplier: f64,
}

impl Offer {
    pub fn by_firm(firm: &Firm, commodity: Commodity) -> Self {
        Self {
            from: Partner::Firm(firm.number),
            available: firm.stocks.get(commodity).on_hand,
            price_multiplier: firm.profile().price_multiplier,
        }
    }

    /// `surcharge` is how much more the goods cost now, as a share.
    pub fn by_gateway(gateway: Place, available: f64, surcharge: f64) -> Self {
        Self {
            from: Partner::Gateway(gateway),
            available,
            price_multiplier: IMPORT_MULTIPLIER + surcharge,
        }
    }

    pub fn has(&self, quantity: f64) -> bool {
        self.available + 1e-9 >= quantity
    }

    /// What a unit costs at the door, in parts.
    pub fn quote(&self, order: &Order, route_cost: f64, goods: &Goods) -> Quote {
        let quantity = f64::max(SMALLEST_QUANTITY, order.quantity);
        let spare = f64::max(0.0, self.available - quantity) / quantity;
        let basis = goods.price(order.commodity);
        let handling = match self.from {
            Partner::Firm(_) => 0.0,
            Partner::Gateway(_) => HANDLING_PER_UNIT,
        };
        let unit_price = basis * self.price_multiplier + handling;
        Quote {
            commodity: order.commodity,
            booked_commodity_basis: basis,
            supplier_unit_price: unit_price,
            supplier_adjustment: unit_price - basis - handling,
            handling_per_unit: handling,
            route_per_unit: route_cost * TRANSPORT_PER_UNIT_TICK,
            stock_risk_per_unit: f64::max(0.0, 1.0 - spare / COMFORTABLE_STOCK)
                * STOCK_RISK_PER_UNIT,
        }
    }

    /// What the order costs at the door. Exporters only pay for the way.
    pub fn delivered_cost(&self, order: &Order, route_cost: f64, goods: &Goods) -> f64 {
        match order.destination {
            Partner::Gateway(_) => route_cost,
            Partner::Firm(_) => {
                let quantity = f64::max(SMALLEST_QUANTITY, order.quantity);
                self.quote(order, route_cost, goods).per_unit() * quantity
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Quote {
    pub commodity: Commodity,
    /// What firms book for a unit, whatever it costs.
    pub booked_commodity_basis: f64,
    pub supplier_unit_price: f64,
    pub supplier_adjustment: f64,
    pub handling_per_unit: f64,
    pub route_per_unit: f64,
    pub stock_risk_per_unit: f64,
}

impl Quote {
    fn per_unit(&self) -> f64 {
        self.supplier_unit_price + self.route_per_unit + self.stock_risk_per_unit
    }
}

/// Who a firm bought from last.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Supplier {
    pub from: Partner,
    pub unit_cost: f64,
    pub tick: u64,
    pub quote: Quote,
}

impl Supplier {
    pub fn of(order: &Order, offer: &Offer, route_cost: f64, goods: &Goods, tick: u64) -> Self {
        let quantity = f64::max(SMALLEST_QUANTITY, order.quantity);
        Self {
            from: offer.from,
            unit_cost: offer.delivered_cost(order, route_cost, goods) / quantity,
            tick,
            quote: offer.quote(order, route_cost, goods),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::definitions::Definitions;

    #[test]
    fn low_stock_and_long_ways_cost_more() {
        let mut orders = Orders {
            all: BTreeMap::new(),
            active: BTreeSet::new(),
            next: 9,
        };
        let buyer = Partner::Firm(Number(1));
        orders.add(Commodity::ConsumerGoods, 10.0, buyer, None, 5);
        orders.add(Commodity::ConsumerGoods, 10.0, buyer, None, 5);
        let order = *orders.get(Number(9)).unwrap();
        let goods = Definitions::stock().goods();
        let offer = |available| Offer {
            from: Partner::Firm(Number(2)),
            available,
            price_multiplier: 1.0,
        };
        assert_eq!(offer(30.0).delivered_cost(&order, 0.0, goods), 240.0);
        assert_eq!(offer(10.0).delivered_cost(&order, 0.0, goods), 255.0);
        assert_eq!(offer(30.0).delivered_cost(&order, 50.0, goods), 250.0);
        let import = Offer::by_gateway(Place::of(0, 4), f64::INFINITY, 0.0);
        assert_eq!(import.quote(&order, 0.0, goods).stock_risk_per_unit, 0.0);
        let scarce = Offer::by_gateway(Place::of(0, 4), f64::INFINITY, 0.25);
        let more =
            scarce.delivered_cost(&order, 0.0, goods) - import.delivered_cost(&order, 0.0, goods);
        assert!((more - 60.0).abs() < 1e-9);

        // 10 comes before 9.
        let numbers: Vec<_> = orders.active().map(|order| order.number.0).collect();
        assert_eq!(numbers, [10, 9]);
        assert_eq!(
            orders.inbound()[&(Number(1), Commodity::ConsumerGoods)],
            20.0
        );
        orders.send(Number(9), Number(3));
        assert_eq!(orders.waiting().count(), 1);
        orders.deliver(Number(9));
        assert_eq!(orders.active().count(), 1);
    }
}
