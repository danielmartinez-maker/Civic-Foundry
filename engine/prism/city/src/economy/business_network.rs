//! A measured, read-only snapshot of current business freight links, not a contract ledger.

use std::collections::{BTreeMap, BTreeSet};

use prism_domain::economy::{Commodity, Sector};

use super::Economy;
use super::names::{FirmNumber, Partner, Place};

/// Count actual vehicles and their cargo, never count an assigned order again.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Cargo {
    pub trucks: usize,
    pub units: f64,
}

impl Cargo {
    fn add(&mut self, units: f64) {
        self.trucks += 1;
        self.units += units;
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Waiting {
    pub orders: usize,
    pub units: f64,
}

impl Waiting {
    fn add(&mut self, units: f64) {
        self.orders += 1;
        self.units += units;
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct GoodNetwork {
    pub commodity: Commodity,
    pub local: Cargo,
    pub imports: Cargo,
    pub exports: Cargo,
    /// Cargo whose endpoints no longer include the required open businesses/gateways.
    pub unresolved: Cargo,
    pub waiting_supply: Waiting,
    pub waiting_export: Waiting,
    pub links: usize,
    pub local_buyers: usize,
    /// Buyers with cargo in flight from only one currently observed source,
    /// including imports. Does not claim exclusivity of future supply.
    pub single_source_buyers: usize,
}

impl GoodNetwork {
    fn new(commodity: Commodity) -> Self {
        Self {
            commodity,
            local: Cargo::default(),
            imports: Cargo::default(),
            exports: Cargo::default(),
            unresolved: Cargo::default(),
            waiting_supply: Waiting::default(),
            waiting_export: Waiting::default(),
            links: 0,
            local_buyers: 0,
            single_source_buyers: 0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Endpoint {
    Firm {
        number: FirmNumber,
        sector: Sector,
        cell: (usize, usize),
    },
    Gateway(Place),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Link {
    pub commodity: Commodity,
    pub from: Endpoint,
    pub to: Endpoint,
    pub cargo: Cargo,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct BusinessNetwork {
    pub goods: Vec<GoodNetwork>,
    /// Up to four highest-quantity edges for each commodity; totals above include all.
    pub links: Vec<Link>,
    /// Distinct directed local firm pairs across all commodities.
    pub local_connections: usize,
}

const SHOWN_PER_GOOD: usize = 4;

impl Economy {
    fn network_endpoint(&self, partner: Partner) -> Option<Endpoint> {
        match partner {
            Partner::Firm(number) => {
                let firm = self.firms.get(number).filter(|f| f.is_open())?;
                Some(Endpoint::Firm {
                    number,
                    sector: firm.sector(),
                    cell: (firm.cell % self.grid.width, firm.cell / self.grid.width),
                })
            }
            Partner::Gateway(place) => self
                .gateways
                .contains(&place)
                .then_some(Endpoint::Gateway(place)),
        }
    }

    /// Only called when the player requests a snapshot. Reads active trucks/orders,
    /// never historical records, route searches or new allocations of simulation state.
    pub fn business_network(&self) -> BusinessNetwork {
        let mut summaries = BTreeMap::new();
        let mut edges =
            BTreeMap::<(Commodity, Partner, Partner), (Endpoint, Endpoint, Cargo)>::new();
        let mut buyers = BTreeMap::<(Commodity, FirmNumber), BTreeSet<Partner>>::new();
        let mut pairs = BTreeSet::<(FirmNumber, FirmNumber)>::new();
        // The freight owner supplies the canonical order of truck names after load.
        for truck in self.trucks.named() {
            let shipment = truck.shipment;
            let good = summaries
                .entry(shipment.commodity)
                .or_insert_with(|| GoodNetwork::new(shipment.commodity));
            let (Some(from), Some(to)) = (
                self.network_endpoint(shipment.from),
                self.network_endpoint(shipment.to),
            ) else {
                good.unresolved.add(shipment.quantity);
                continue;
            };
            match (from, to) {
                (Endpoint::Firm { number: a, .. }, Endpoint::Firm { number: b, .. }) if a != b => {
                    good.local.add(shipment.quantity);
                    pairs.insert((a, b));
                }
                (Endpoint::Gateway(_), Endpoint::Firm { .. }) => {
                    good.imports.add(shipment.quantity)
                }
                (Endpoint::Firm { .. }, Endpoint::Gateway(_)) => {
                    good.exports.add(shipment.quantity)
                }
                _ => {
                    good.unresolved.add(shipment.quantity);
                    continue;
                }
            }
            if let Endpoint::Firm { number, .. } = to {
                buyers
                    .entry((shipment.commodity, number))
                    .or_default()
                    .insert(shipment.from);
            }
            edges
                .entry((shipment.commodity, shipment.from, shipment.to))
                .or_insert((from, to, Cargo::default()))
                .2
                .add(shipment.quantity);
        }
        for order in self.orders.waiting() {
            let good = summaries
                .entry(order.commodity)
                .or_insert_with(|| GoodNetwork::new(order.commodity));
            match order.destination {
                Partner::Firm(_) => good.waiting_supply.add(order.quantity),
                Partner::Gateway(_) => good.waiting_export.add(order.quantity),
            }
        }
        for ((commodity, _), sources) in buyers {
            if let Some(good) = summaries.get_mut(&commodity) {
                good.local_buyers += 1;
                good.single_source_buyers += usize::from(sources.len() == 1);
            }
        }
        let mut selected = BTreeMap::<Commodity, Vec<Link>>::new();
        // Bounded per-good top list. The map's stable key order decides exact ties.
        for ((commodity, _, _), (from, to, cargo)) in edges {
            summaries
                .get_mut(&commodity)
                .expect("cargo has a good")
                .links += 1;
            let list = selected.entry(commodity).or_default();
            let idx = list.partition_point(|link| link.cargo.units >= cargo.units);
            if idx < SHOWN_PER_GOOD {
                list.insert(
                    idx,
                    Link {
                        commodity,
                        from,
                        to,
                        cargo,
                    },
                );
                list.truncate(SHOWN_PER_GOOD);
            }
        }
        BusinessNetwork {
            goods: summaries.into_values().collect(),
            links: selected.into_values().flatten().collect(),
            local_connections: pairs.len(),
        }
    }
}
