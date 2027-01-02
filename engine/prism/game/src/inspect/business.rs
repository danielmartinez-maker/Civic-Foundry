//! The firm in a building.

use prism_city::city::City;
use prism_city::economy::accounts::{Account, credit_limit, full_equipment, profit};
use prism_city::economy::firms::{Firm, is_manufacturer};
use prism_city::economy::labor::Hiring;
use prism_city::economy::sectors::{Occupation, Profile};
use prism_city::economy::stocks::COMMODITIES;
use prism_city::economy::{FirmReport, SupplierReport};
use prism_domain::economy::{Commodity, FirmKind, FirmStatus, PartnerKind};

use super::firm_moves;
use crate::numbers::{fixed, whole};
use crate::panels::economy::sector_name;
use crate::panels::{clusters, emission_tax};

pub fn lines(city: &City, cell: usize) -> Vec<String> {
    let economy = city.economy();
    let Some(firm) = economy.firm_at(cell) else {
        return Vec::new();
    };
    let report = economy.firm_report(firm);
    let mut lines = overview(firm, &report.id, economy.shipments_of(firm));
    if economy.warehouse_admission().is_limited()
        && let Some(shelves) = economy.warehouse_shelves(firm)
    {
        lines.push("Warehouse shelf limits: on. New loads wait when there is no room.".into());
        for shelf in shelves {
            let Some(good) = firm.trade().goods.get(shelf.commodity) else {
                continue;
            };
            let queued = shelf.waiting_for_space;
            lines.push(format!(
                "{}: {} on hand · {} shelf limit · {} inbound · {} held for returns · {} room for dispatch · {queued} orders do not fit.",
                good.name,
                fixed(shelf.on_hand, 1),
                fixed(shelf.limit, 1),
                fixed(shelf.inbound, 1),
                fixed(shelf.return_hold, 1),
                fixed(shelf.free(), 1)
            ));
        }
    }
    if let Some(outlook) = stock_outlook(city, firm) {
        lines.extend(outlook);
    }
    if let Some(account) = &firm.account {
        lines.extend(money(firm, account));
        if is_manufacturer(firm.kind) {
            lines.extend(emission_tax::at(city, firm));
        }
    }
    lines.extend(clusters::at(city, firm));
    lines.extend(firm_moves::outlook(city, cell));
    lines.push(capacity(firm));
    if firm.is_open() && firm.kind != FirmKind::Office {
        let activity = match firm.kind {
            FirmKind::RetailLocal => "sales",
            _ => "output",
        };
        lines.push(format!(
            "Rated {activity}: {} units per production cycle at full staffing and services, before stock and demand limits.",
            fixed(firm.rated_units(), 2)
        ));
    }
    let FirmReport {
        hiring, supplier, ..
    } = report;
    lines.extend(supplier.iter().flat_map(last_supplier));
    if let Some((hiring, account)) = hiring.zip(firm.account.as_ref()) {
        lines.extend(staff(&hiring, Profile::of(account.sector).occupation()));
    }
    lines
}

/// Only target-holding firms have an input arrival report.
pub fn has_input_arrivals(city: &City, cell: usize) -> bool {
    city.economy().firm_at(cell).is_some_and(|firm| {
        firm.is_open()
            && firm
                .stocks
                .get(firm.trade().consumes.commodity)
                .target_stock
                > 0.0
    })
}

/// On-demand snapshot; reopening the disclosure refreshes it from the live city.
pub fn input_arrival_html(city: &City, cell: usize) -> String {
    let body = match city.economy().firm_at(cell) {
        Some(firm) if has_input_arrivals(city, cell) => {
            let effects = city.obstructions().effects(city.network(), city.tick);
            let arrivals = city.economy().input_arrival_bounds(
                firm,
                city.network(),
                city.junctions(),
                &effects,
                city.tick,
            );
            let mut known = 0.0;
            let mut unknown = 0.0;
            let mut first = None::<u64>;
            let mut last = 0;
            for arrival in &arrivals {
                if let Some(ticks) = arrival.road_ticks {
                    known += arrival.quantity;
                    first = Some(first.map_or(ticks, |previous| previous.min(ticks)));
                    last = last.max(ticks);
                } else {
                    unknown += arrival.quantity;
                }
            }
            let bound = match first {
                Some(first) => format!(
                    "<p>{} units have an optimistic road bound of {first}–{last} ticks.</p>",
                    fixed(known, 1)
                ),
                None => "<p>No dispatched units have a usable road bound.</p>".to_owned(),
            };
            format!(
                "{bound}<p>{} units: arrival unknown.</p><p>Dispatched inputs only. Free-flow road travel excludes future traffic, queues, unloading and consumption. This is not a delivery promise.</p><p>Snapshot at tick {}. Reopen to refresh.</p>",
                fixed(unknown, 1),
                city.tick
            )
        }
        _ => "<p>No current input target at this firm.</p>".to_owned(),
    };
    format!("<details><summary>Input arrival forecast</summary>{body}</details>")
}

/// Numbers are goods, not orders or vehicles. A pending request is not a delivery.
fn stock_outlook(city: &City, firm: &Firm) -> Option<[String; 3]> {
    let view = city.economy().input_stock_outlook(firm, city.tick)?;
    let good = firm.trade().goods.get(view.commodity)?;
    let units = |value: f64| {
        if value > 0.0 && value < 0.05 {
            "less than 0.1".to_owned()
        } else {
            fixed(value, 1)
        }
    };
    let gap = view.short_after_delivery();
    let outcome = if view.on_hand >= view.target {
        "Stock on hand already covers the target.".to_owned()
    } else if gap == 0.0 {
        "Dispatched cargo would cover the target if it arrives before further use.".to_owned()
    } else {
        format!(
            "{} units short of target even if all dispatched cargo arrives before further use.",
            units(gap)
        )
    };
    let ticks = view.ticks_to_review;
    let when = if ticks == 1 { "tick" } else { "ticks" };
    Some([
        format!(
            "Stock outlook ({}): {} on hand / {} target.",
            good.name,
            units(view.on_hand),
            units(view.target)
        ),
        format!(
            "Input orders: {} in transit / {} awaiting dispatch.",
            units(view.dispatched),
            units(view.waiting)
        ),
        format!("{outcome} Next order review in {ticks} {when}."),
    ])
}

fn overview(firm: &Firm, id: &str, (arriving, leaving): (usize, usize)) -> Vec<String> {
    let kind = match firm.kind {
        FirmKind::RetailLocal => "retail_local",
        FirmKind::WholesaleLogistics => "wholesale_logistics",
        FirmKind::LightManufacturing => "light_manufacturing",
        FirmKind::AssemblyManufacturing => "assembly_manufacturing",
        FirmKind::Office => "office",
    };
    let status = match firm.status {
        FirmStatus::Forming => "forming",
        FirmStatus::Operating => "operating",
        FirmStatus::Distressed => "distressed",
        FirmStatus::Closed => "closed",
    };
    let logistics = firm.financials.map_or(0.0, |it| it.logistics_cost);
    let stock = |commodity| fixed(firm.stocks.get(commodity).on_hand, 1);
    let trade = firm.trade();
    let kind = if trade.is_extra { trade.name } else { kind };
    let extras = trade.goods.list().skip(COMMODITIES.len());
    let extras = extras.filter(|it| trade.deals_in(it.0));
    let extras = extras.map(|(it, good)| format!("Stock of {}: {}", good.name, stock(it)));
    let mut lines = vec![
        format!("Firm: {id} · {kind} · {status}"),
        format!(
            "Firm jobs: {}/{} · {} vacancies",
            firm.filled_jobs, firm.job_capacity, firm.vacancies
        ),
        format!("Input shortage: {}%", whole(firm.stocks.shortage() * 100.0)),
        format!("Logistics cost: {}", fixed(logistics, 2)),
        format!("Operating margin: {}", fixed(firm.margin, 2)),
        format!("Cash health: {}%", whole(firm.health * 100.0)),
        format!(
            "Inventory inputs / manufactured / consumer: {} / {} / {}",
            stock(Commodity::IndustrialInputs),
            stock(Commodity::ManufacturedGoods),
            stock(Commodity::ConsumerGoods)
        ),
        format!("Active shipments in / out: {arriving} / {leaving}"),
    ];
    lines.extend(extras);
    lines
}

/// Cents as dollars.
fn dollars(cents: i64) -> String {
    format!("${}", fixed(cents as f64 / 100.0, 2))
}

fn money(firm: &Firm, account: &Account) -> [String; 4] {
    let last = &account.last;
    let water = match last.water {
        0 => String::new(),
        paid => format!(" · water {}", dollars(paid)),
    };
    let sewage = match last.sewage {
        0 => String::new(),
        paid => format!(" · sewage {}", dollars(paid)),
    };
    let subsidy = match last.subsidy {
        0 => String::new(),
        got => format!(" · subsidy {}", dollars(got)),
    };
    let tax = match last.profit_tax {
        0 => String::new(),
        paid => format!(" · profit tax {}", dollars(paid)),
    };
    let losses = match account.losses {
        0 => String::new(),
        left => format!(" · losses for later tax {}", dollars(left)),
    };
    [
        format!("Sector: {}", sector_name(account.sector)),
        equipment(firm, account),
        format!(
            "Cash / debt: {} / {} of {} credit",
            dollars(account.cash),
            dollars(account.debt),
            dollars(credit_limit(firm, account.sector))
        ),
        format!(
            "Last cycle: revenue {} · goods {} · payroll {} · rent {}{water}{sewage}{tax}{subsidy} · profit {}{losses}",
            dollars(last.revenue),
            dollars(i64::max(0, last.inputs - last.stocked)),
            dollars(last.payroll),
            dollars(last.rent),
            dollars(profit(last))
        ),
    ]
}

/// What the equipment is worth, and what that does to the work.
fn equipment(firm: &Firm, account: &Account) -> String {
    let full = full_equipment(firm.job_capacity, firm.profile());
    let worth = dollars(account.equipment);
    if account.equipment >= full {
        return format!("Equipment: worth {worth}, in good order");
    }
    let share = account.equipment as f64 / full as f64;
    format!(
        "Equipment: worth {worth}, {}% of what it should be, so {}% of the work gets done. The firm buys new equipment once it has cash",
        whole(share * 100.0),
        whole(firm.equipped() * 100.0)
    )
}

fn capacity(firm: &Firm) -> String {
    let (jobs, usual) = (firm.job_capacity, firm.trade().jobs);
    let change = if jobs > usual {
        format!(" (expanded from {usual})")
    } else if jobs < usual {
        format!(" (contracted from {usual})")
    } else {
        String::new()
    };
    format!("Capacity: {jobs} jobs{change}")
}

fn last_supplier(supplier: &SupplierReport) -> [String; 3] {
    let quote = &supplier.components;
    let (name, handling) = match supplier.origin_kind {
        PartnerKind::Gateway => (
            "regional import",
            format!(" · gateway handling {}", fixed(quote.handling_per_unit, 2)),
        ),
        PartnerKind::Firm => (supplier.origin_id.as_str(), String::new()),
    };
    let sign = if quote.supplier_adjustment < 0.0 {
        "-"
    } else {
        "+"
    };
    [
        format!(
            "Last dispatched supplier: {name} · selection quote ${} per unit",
            fixed(supplier.unit_delivered_cost, 2)
        ),
        format!(
            "Supplier price {} ({sign}{} against commodity basis{handling}) · route {} · stock risk {} per unit",
            fixed(quote.supplier_unit_price, 2),
            fixed(quote.supplier_adjustment.abs(), 2),
            fixed(quote.route_per_unit, 2),
            fixed(quote.stock_risk_per_unit, 2)
        ),
        format!(
            "Commodity basis if delivered: ${} per unit, excluding freight accounting.",
            fixed(quote.booked_commodity_basis, 2)
        ),
    ]
}

fn staff(hiring: &Hiring, occupation: Occupation) -> [String; 2] {
    let (jobs, filled) = (hiring.jobs, hiring.filled);
    let occupation = match occupation {
        Occupation::Sales => "Sales & service",
        Occupation::Production => "Production",
        Occupation::Logistics => "Logistics",
        Occupation::Professional => "Professional",
    };
    [
        format!(
            "Staff by skill (low / mid / high): {}/{} · {}/{} · {}/{}",
            filled.low, jobs.low, filled.mid, jobs.mid, filled.high, jobs.high
        ),
        format!(
            "Occupation: {occupation} · {} overqualified · {}-cell commute",
            hiring.overqualified,
            fixed(hiring.average_commute_cells, 1)
        ),
    ]
}

/// A paid physical input-shelf expansion; this form never changes admission policy.
pub fn warehouse_expansion_html(city: &City, cell: usize) -> String {
    let Some(firm) = city.economy().firm_at(cell) else {
        return String::new();
    };
    if firm.kind != FirmKind::WholesaleLogistics || !firm.is_open() {
        return String::new();
    }
    let heading = r#"<section><h3 id="warehouse-expansion-heading" tabindex="-1">Municipal warehouse shelf</h3>"#;
    let Ok(quote) = city.quote_warehouse_expansion(cell) else {
        return format!(
            "{heading}<p>No prepared input shelf expansion is available within the capacity limit.</p></section>"
        );
    };
    let Some(good) = firm.trade().goods.get(quote.commodity) else {
        return String::new();
    };
    let name = crate::panels::escape(good.name);
    let id = crate::panels::escape(&quote.firm_id);
    let commodity = crate::panels::escape(good.id);
    format!(
        r#"{heading}<p>{name} input shelf: {} → {} units. Fixed municipal fee: $500. Existing goods and cargo do not change. Receiving policy is unchanged.</p><button type="button" data-testid="expand-warehouse-capacity" data-firm-id="{id}" data-before="{}" data-commodity="{commodity}">Expand input shelf for $500</button></section>"#,
        fixed(quote.before, 2),
        fixed(quote.after, 2),
        quote.before,
    )
}
