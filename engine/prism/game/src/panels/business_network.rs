//! Player-requested business network snapshot. No work while the panel is closed or idle.

use prism_city::city::City;
use prism_city::economy::business_network::{Cargo, Endpoint, Waiting};
use prism_domain::economy::Commodity;

use super::economy::sector_name;
use super::escape;
use super::rows::{Row, rows_html};
use crate::numbers::fixed;

fn cargo(value: Cargo) -> String {
    format!("{} trucks, {} units", value.trucks, fixed(value.units, 2))
}

fn waiting(value: Waiting) -> String {
    format!(
        "{} waiting requests, {} units",
        value.orders,
        fixed(value.units, 2)
    )
}

fn endpoint(value: Endpoint) -> String {
    match value {
        Endpoint::Firm {
            number,
            sector,
            cell: (x, y),
        } => {
            format!("{} ({number}, {x},{y})", sector_name(sector))
        }
        Endpoint::Gateway(place) => format!("Outside city ({})", place.gateway_id()),
    }
}

fn key(commodity: Commodity) -> &'static str {
    match commodity {
        Commodity::IndustrialInputs => "industrial_inputs",
        Commodity::ManufacturedGoods => "manufactured_goods",
        Commodity::ConsumerGoods => "consumer_goods",
        Commodity::Extra1 => "extra1",
        Commodity::Extra2 => "extra2",
        Commodity::Extra3 => "extra3",
        Commodity::Extra4 => "extra4",
    }
}

pub fn html(city: &City) -> String {
    let economy = city.economy();
    let report = economy.business_network();
    let mut html = format!(
        "<p>Snapshot at tick {}. Refresh after the city changes. {} distinct local supplier-to-customer pairs.</p>",
        city.tick, report.local_connections
    );
    if report.goods.is_empty() {
        html.push_str("<p>No cargo trucks or unassigned requests right now.</p>");
        return html;
    }
    for good in report.goods {
        let Some(name) = economy.goods().get(good.commodity).map(|it| it.name) else {
            continue;
        };
        let count =
            good.local.trucks + good.imports.trucks + good.exports.trucks + good.unresolved.trucks;
        html.push_str(&format!(
            "<section data-network-good=\"{}\" data-trucks=\"{count}\"><h4>{}</h4>",
            key(good.commodity),
            escape(name)
        ));
        let rows = [
            Row::new("Local trade in flight", cargo(good.local)),
            Row::new("Imports in flight", cargo(good.imports)),
            Row::new("Exports in flight", cargo(good.exports)),
            Row::new("Other/unresolved cargo", cargo(good.unresolved)),
            Row::new("Supply not dispatched", waiting(good.waiting_supply)),
            Row::new("Exports not dispatched", waiting(good.waiting_export)),
            Row::new(
                "Observed receiving firms",
                format!(
                    "{}; {} with one observed source",
                    good.local_buyers, good.single_source_buyers
                ),
            ),
        ];
        html.push_str(&rows_html(&rows));
        let links = report
            .links
            .iter()
            .filter(|it| it.commodity == good.commodity)
            .map(|link| {
                Row::new(
                    format!("{} to {}", endpoint(link.from), endpoint(link.to)),
                    cargo(link.cargo),
                )
            })
            .collect::<Vec<_>>();
        if !links.is_empty() {
            html.push_str(&format!(
                "<p>Largest {} of {} observed links by quantity:</p>",
                links.len(),
                good.links
            ));
            html.push_str(&rows_html(&links));
        }
        html.push_str("</section>");
    }
    html.push_str("<p>These are goods currently on trucks, not completed deliveries or supply contracts. Waiting supply requests have no assigned truck or supplier. One observed source is a snapshot, not proof of exclusive supply.</p>");
    html
}
