//! Presentation of the existing obstruction authority on demand.

use prism_city::city::City;
use prism_city::obstructions::Effect;
use std::fmt::Write;

/// A snapshot, not a historical counter or prediction.
pub fn network_html(city: &City) -> String {
    let report = city
        .obstructions()
        .network_report(city.network(), city.tick);
    let [crash, breakdown, closure, hazard] = report.by_kind;
    let next = report
        .next_end_tick
        .map_or_else(|| "none".to_owned(), |end| end.to_string());
    let mut html = format!(
        r#"<details data-testid="network-incident-report"><summary>Network incident report</summary><p>Snapshot at tick {}. Close and reopen to refresh.</p><p data-testid="incident-report-counts">Active records: {}. Crashes: {crash}; breakdowns: {breakdown}; closures: {closure}; hazards: {hazard}.</p><p data-testid="incident-report-links">Affected live links: {}. Capacity-closed directions: {}; lane-only blocked directions: {}.</p><p data-testid="incident-report-end">Next scheduled end: {next} (may change).</p>"#,
        city.tick,
        report.active_records,
        report.affected_links,
        report.capacity_closed_directions,
        report.lane_only_directions
    );
    if report.worst.is_empty() {
        html.push_str("<p>No affected live roads at this tick.</p></details>");
        return html;
    }
    let width = city.world.terrain().grid.width;
    let coordinate = |cell| format!("({}, {})", cell % width, cell / width);
    html.push_str("<h5>Most affected links (up to eight)</h5><ul>");
    for row in report.worst {
        let [a, b] = row.ends.map(coordinate);
        let [there, back] = row.effects.map(effect_text);
        let _ = write!(
            html,
            r#"<li data-testid="incident-report-link">{a} to {b}: {there}. {b} to {a}: {back}.</li>"#
        );
    }
    html.push_str("</ul><p>Combined modeled approach capacity and added ticks; not measured actual trip time. Active records are not lifetime incident totals.</p></details>");
    html
}

fn effect_text(effect: Effect) -> String {
    let state = if effect.is_closed() {
        "capacity closed"
    } else if effect.has_no_lanes {
        "all car/bicycle lanes blocked"
    } else {
        "lanes available"
    };
    format!(
        "{state}; {:.1}% open capacity; {:.1} added ticks",
        effect.open_share * 100.0,
        effect.delay
    )
}
