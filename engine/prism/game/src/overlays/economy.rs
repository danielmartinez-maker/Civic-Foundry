//! How businesses and goods do.

use std::collections::HashMap;

use prism_city::city::City;
use prism_city::economy::clusters::can_cluster;
use prism_city::economy::firms::Firm;
use prism_city::zones::ZoneKind;
use prism_domain::economy::Commodity;
use prism_world::js_math::max;

use super::{Mark, Overlay, Place, known_share, nearby, percent};
use crate::numbers::{fixed, plain};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EconomyView {
    Health,
    Jobs,
    Production,
    Shortages,
    FreightVolume,
    FreightRoutes,
    LogisticsDelay,
    Gateways,
    TradeFlow,
    /// How much firms gain from others of their trade.
    Clusters,
    /// How much of the city lives near a lot.
    PeopleNearby,
}

pub fn overlay(city: &City, view: EconomyView) -> Overlay {
    let marks = match view {
        EconomyView::Health
        | EconomyView::Jobs
        | EconomyView::Production
        | EconomyView::Shortages => firms(city, view),
        EconomyView::FreightVolume | EconomyView::FreightRoutes | EconomyView::LogisticsDelay => {
            trucks(city, view)
        }
        EconomyView::Gateways | EconomyView::TradeFlow => gateways(city, view),
        EconomyView::Clusters => in_clusters(city),
        EconomyView::PeopleNearby => nearby(city, |it, cell| it.people(cell)),
    };
    let legend = match view {
        EconomyView::Health => "Firm health: 0% distressed → 100% healthy.",
        EconomyView::Jobs => "Jobs: 0% unfilled → 100% filled positions.",
        EconomyView::Production => "Production stock: 0% empty → 100% output/storage capacity.",
        EconomyView::Shortages => "Input shortage: 0% stocked → 100% target stock missing.",
        EconomyView::FreightVolume => {
            "Freight volume: active weighted truck routes; thicker means more vehicle load."
        }
        EconomyView::FreightRoutes => "Freight routes: active shipment paths on the road network.",
        EconomyView::LogisticsDelay => {
            "Logistics delay: active freight delay in ticks along shipment routes."
        }
        EconomyView::Gateways => {
            let plural = if marks.len() == 1 { "" } else { "s" };
            &format!(
                "Freight gateways: {} boundary road connection{plural}.",
                marks.len()
            )
        }
        EconomyView::TradeFlow => {
            "Trade flow: current import/export cargo moving through each gateway."
        }
        EconomyView::PeopleNearby => {
            "People nearby: 0% nobody can come here quickly → 100% all of the city. Shops and factories are worth more where many can."
        }
        EconomyView::Clusters => "Clusters: 0% no firm of the same trade is near → 100% many are.",
    };
    Overlay {
        legend: legend.to_owned(),
        marks,
    }
}

fn firm(city: &City, view: EconomyView, firm: &Firm) -> Option<Mark> {
    let building = city.buildings().on_lots().get(&firm.cell)?;
    let (value, label) = match view {
        EconomyView::Health => {
            let share = known_share(firm.health);
            (share, percent(share) + " health")
        }
        EconomyView::Jobs => {
            let (filled, all) = (firm.filled_jobs, firm.job_capacity);
            let share = if all == 0 {
                0.0
            } else {
                known_share(f64::from(filled) / f64::from(all))
            };
            (share, format!("{filled}/{all} jobs"))
        }
        EconomyView::Production => {
            let made = if building.definition.zone == ZoneKind::Industrial {
                Commodity::ManufacturedGoods
            } else {
                Commodity::ConsumerGoods
            };
            let stock = firm.stocks.get(made);
            let share = if stock.storage_capacity <= 0.0 {
                0.0
            } else {
                known_share(stock.on_hand / stock.storage_capacity)
            };
            (share, fixed(stock.on_hand, 1) + " stock")
        }
        _ => {
            let share = firm.stocks.shortage();
            (share, percent(share) + " shortage")
        }
    };
    Some(Mark {
        place: Place::Cell(firm.cell),
        value,
        label,
    })
}

fn firms(city: &City, view: EconomyView) -> Vec<Mark> {
    let firms = city.economy().firms().filter(|it| !it.is_closed());
    firms.filter_map(|it| firm(city, view, it)).collect()
}

/// Factories and warehouses, by how good their clusters are.
fn in_clusters(city: &City) -> Vec<Mark> {
    let economy = city.economy();
    let firms = economy
        .firms()
        .filter(|it| it.is_open() && can_cluster(it.sector()));
    firms
        .map(|it| Mark::share(it.cell, economy.cluster_strength(it)))
        .collect()
}

fn trucks(city: &City, view: EconomyView) -> Vec<Mark> {
    let trucks = city.economy().trucks().map(|truck| {
        let (value, label) = if view == EconomyView::LogisticsDelay {
            let delay = truck.delay;
            (delay, fixed(delay, 1) + " ticks delay")
        } else {
            let cargo = fixed(truck.shipment.quantity, 1) + " cargo";
            (truck.shipment.weight, cargo)
        };
        Mark {
            place: Place::Route(truck.route.clone()),
            value: max(0.0, value),
            label,
        }
    });
    trucks.collect()
}

/// The goods on their way through each gateway.
fn gateways(city: &City, view: EconomyView) -> Vec<Mark> {
    let mut flows = HashMap::new();
    for truck in city.economy().trucks() {
        let shipment = &truck.shipment;
        for end in [shipment.from, shipment.to] {
            if let Some(gateway) = end.gateway() {
                *flows.entry(gateway).or_insert(0.0) += shipment.quantity;
            }
        }
    }
    let width = city.world.terrain().grid.width;
    let gateways = city.economy().gateways().map(|(gateway, capacity)| {
        let flow = flows.get(&gateway).copied().unwrap_or(0.0);
        let label = if view == EconomyView::TradeFlow {
            fixed(flow, 1) + " flow"
        } else {
            let capacity = plain(capacity);
            format!("{} · cap {capacity}/{capacity}", gateway.gateway_id())
        };
        Mark {
            place: Place::Cell(gateway.cell(width)),
            value: flow,
            label,
        }
    });
    gateways.collect()
}
