//! How lines of public transport do.

use prism_city::city::City;
use prism_city::economy::names::{LineNumber, StopNumber};
use prism_city::transit::{FleetReport, Line, Transit};
use prism_domain::transit::TransitMode;
use prism_world::js_math::{clamp01, max};

use super::escape;
use crate::numbers::{dollars, fixed, plain, whole};

/// Payments that the fare settlement looks at.
const RECENT_POSTINGS: usize = 128;
/// Stops that are named for each line, those with the most people first.
const STOPS_SHOWN: usize = 3;

pub fn mode_name(mode: TransitMode) -> &'static str {
    match mode {
        TransitMode::Bus => "bus",
        TransitMode::Brt => "brt",
        TransitMode::Tram => "tram",
        TransitMode::Metro => "metro",
    }
}

fn percent(share: f64) -> String {
    if share.is_finite() {
        whole(clamp01(share) * 100.0) + "%"
    } else {
        "—".to_owned()
    }
}

fn number(value: f64) -> String {
    if value.is_finite() {
        fixed(value, usize::from(value.abs() < 100.0))
    } else {
        "—".to_owned()
    }
}

fn money(value: f64) -> String {
    let sign = if value < 0.0 { "−" } else { "" };
    format!("{sign}${}", number(value.abs()))
}

fn net(line: &Line) -> f64 {
    line.ledger.fare_revenue - line.ledger.operating_cost
}

/// The most urgent trouble of a line.
fn hint(line: &Line, fleet: &FleetReport, has_tunnels: bool) -> &'static str {
    let ledger = &line.ledger;
    let schedule = &line.schedule;
    if line.stops.len() < 2 {
        "needs at least two stops to run"
    } else if !has_tunnels {
        "tunnels are missing: dig them first"
    } else if !line.is_enabled {
        "line is switched off"
    } else if ledger.missed_runs > 0 || schedule.unit_shortfall > 0 {
        "missed slots: add vehicles"
    } else if ledger.failed_runs > 0 {
        "failed runs: check the route for closed roads"
    } else if fleet.ready == 0 && fleet.in_service == 0 && fleet.in_maintenance > 0 {
        "all units in maintenance: wait for repairs or add vehicles"
    } else if schedule.left_behind_weight > 0.0 {
        "riders left behind: add capacity or shorten the headway"
    } else if schedule.bunched_arrivals > 0 {
        "bunched arrivals: space the vehicles out"
    } else if schedule.on_time_share() < 0.8 {
        "late arrivals: check for congestion on the route"
    } else if net(line) < 0.0 && ledger.dispatched_runs > 0 {
        "operating at a loss: raise the fare or carry more riders"
    } else {
        "running well"
    }
}

/// Where most people wait for a line.
fn waiting(transit: &Transit, number: LineNumber, line: &Line) -> Vec<(StopNumber, f64)> {
    let queues = transit.queues();
    let stops = line.stops.iter();
    let mut waiting: Vec<_> = stops
        .map(|&stop| (stop, queues.waiting_for(number, stop)))
        .filter(|&(_, weight)| weight > 0.0)
        .collect();
    waiting.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    waiting.truncate(STOPS_SHOWN);
    waiting
}

fn row(label: &str, value: &str) -> String {
    format!(r#"<div class="transit-ops-row"><span>{label}</span><strong>{value}</strong></div>"#)
}

fn line_html(transit: &Transit, number: LineNumber, line: &Line) -> String {
    let fleet = transit.fleet().report(number);
    let ledger = &line.ledger;
    let schedule = &line.schedule;
    let waiting = waiting(transit, number, line);
    let waiting: Vec<_> = waiting
        .iter()
        .map(|(stop, weight)| format!("{stop} · {}", self::number(*weight)))
        .collect();
    let waiting = if waiting.is_empty() {
        "none waiting".to_owned()
    } else {
        waiting.join(" · ")
    };
    let condition = if fleet.units > 0 {
        whole(fleet.condition) + "% condition"
    } else {
        "no fleet".to_owned()
    };
    let rows = [
        (
            "Fleet",
            format!(
                "{} active / {} limit · {} in service · {} ready · {} maintenance · {condition}",
                transit.vehicles_on(number),
                ledger.fleet_limit,
                fleet.in_service,
                fleet.ready,
                fleet.in_maintenance,
            ),
        ),
        (
            "Runs",
            format!(
                "{} dispatched · {} missed · {} failed",
                ledger.dispatched_runs, ledger.missed_runs, ledger.failed_runs
            ),
        ),
        (
            "On time",
            format!(
                "{} · {} bunched",
                percent(schedule.on_time_share()),
                schedule.bunched_arrivals
            ),
        ),
        ("Boardings", self::number(ledger.boardings)),
        (
            "Fare / cost",
            format!(
                "{} fare · {} cost · {} net",
                money(ledger.fare_revenue),
                money(ledger.operating_cost),
                money(net(line))
            ),
        ),
        ("Waiting", waiting),
    ];
    let rows: String = rows
        .iter()
        .map(|(label, value)| row(label, value))
        .collect();
    format!(
        concat!(
            r#"<section class="transit-ops-line" data-testid="transit-operations-line" data-line-id="{id}">"#,
            r#"<div class="transit-ops-heading"><strong>{name}</strong><span>{mode} · {state} · {stops} stops</span></div>"#,
            r#"{rows}<p class="transit-ops-hint">{hint}</p></section>"#
        ),
        id = number,
        name = escape(&line.name),
        mode = mode_name(line.mode),
        state = if line.is_enabled { "running" } else { "off" },
        stops = line.stops.len(),
        rows = rows,
        hint = hint(line, &fleet, transit.has_tunnels(number)),
    )
}

/// How each line and all together do.
pub fn operations_html(transit: &Transit) -> String {
    let lines = transit.lines();
    let total = |value: fn(&Line) -> f64| lines.values().fold(0.0, |sum, line| sum + value(line));
    let fares = total(|line| line.ledger.fare_revenue);
    let cost = total(|line| line.ledger.operating_cost);
    let worst = lines.values().reduce(
        |worst, line| {
            if net(line) < net(worst) { line } else { worst }
        },
    );
    let worst = worst.map_or("none".to_owned(), |line| {
        format!("{} ({} net)", escape(&line.name), money(net(line)))
    });
    let summary = format!(
        r#"<div class="transit-ops-summary" data-testid="transit-operations-network"><strong>Network</strong><span>{} line{} · {} fare · {} cost · {} net</span><span>Worst line: {worst}</span></div>"#,
        lines.len(),
        if lines.len() == 1 { "" } else { "s" },
        money(fares),
        money(cost),
        money(fares - cost),
    );
    if lines.is_empty() {
        return summary + r#"<p class="transit-ops-empty">No transit lines yet.</p>"#;
    }
    let lines = lines.iter();
    let lines = lines.map(|(&number, line)| line_html(transit, number, line));
    summary + &lines.collect::<String>()
}

/// What fares the treasury got, and what it is still to get.
pub fn fare_settlement(city: &City) -> String {
    let lines = city.transit().lines().values();
    let net = lines.fold(0.0, |sum, line| sum + line.ledger.fare_revenue);
    let credited = city.fares_credited();
    let postings = city.treasury.postings();
    let recent = Vec::from_iter(postings.tail(RECENT_POSTINGS));
    let credits: Vec<_> = recent
        .iter()
        .filter(|posting| posting.reason == "Transit fare revenue" && posting.amount > 0.0)
        .collect();
    let total = credits.iter().fold(0.0, |sum, credit| sum + credit.amount);
    let tolerance = max(1e-8, total.abs() * f64::EPSILON * 16.0);
    let coverage = if recent.len() < postings.len() {
        "Only recent postings shown; earlier cash credits are outside this view."
    } else if (total - credited).abs() <= tolerance {
        "Visible fare credits match the settlement cursor."
    } else {
        "Visible fare credits differ from the cursor. Older attribution cannot be established from this save."
    };
    let money = |amount| dollars(amount, 4);
    format!(
        "Tick {}. Net fares logged: {}. Cumulative settlement cursor: {}. Pending next credit: {}. Refund offset against future credits: {}. Visible Treasury fare credits: {} ({} credits across {} postings). {coverage}",
        city.tick,
        money(net),
        money(credited),
        money(max(0.0, net - credited)),
        money(max(0.0, -(net - credited))),
        money(total),
        credits.len(),
        recent.len(),
    )
}

/// How many changes at a stop are listed.
const TRANSFERS_SHOWN: usize = 8;

/// Where people can change to another mode from a stop, by line. The stop must exist.
pub fn transfers(city: &City, stop: StopNumber) -> Vec<String> {
    let transfers = city.transfers_at(stop);
    if transfers.is_empty() {
        return vec!["No incoming and onward rides connect different modes here via the same stop or a shared street approach.".to_owned()];
    }
    let line = |number: LineNumber| {
        let line = &city.transit().lines()[&number];
        format!("{} ({})", line.name, mode_name(line.mode))
    };
    let shown = transfers.iter().take(TRANSFERS_SHOWN).map(|transfer| {
        let way = if transfer.to_stop == stop {
            "same stop".to_owned()
        } else {
            let (ticks, to) = (plain(transfer.ticks), transfer.to_stop);
            format!("{ticks} ticks walking to {to}")
        };
        let note = if transfer.is_steep {
            "; approach exceeds the modeled low-gradient threshold"
        } else {
            ""
        };
        let interior = if transfer.interior_blocks_step_free {
            "; a station platform has no operating lift"
        } else {
            ""
        };
        let (from, to) = (line(transfer.from), line(transfer.to));
        format!("{from} to {to}: {way}{note}{interior}.")
    });
    let mut lines: Vec<_> = shown.collect();
    if transfers.len() > TRANSFERS_SHOWN {
        let rest = transfers.len() - TRANSFERS_SHOWN;
        lines.push(format!("{rest} more connections not shown."));
    }
    lines.push("Route options only: no boarding, timing or step-free guarantee.".to_owned());
    lines
}
