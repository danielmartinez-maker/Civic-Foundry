//! An on-demand inspection of lots still being built. Querying it never advances the city.
use super::escape;
use crate::inspect::company_name;
use prism_city::{buildings::LotBuilding, city::City};
use prism_domain::buildings::LotBuildingStatus;
use std::fmt::Write;

const PER_PAGE: usize = 8;

pub fn html(city: &City, page: usize) -> String {
    let mut sites: Vec<_> = city
        .buildings()
        .on_lots()
        .iter()
        .filter(|(_, b)| b.status == LotBuildingStatus::Construction)
        .collect();
    let mut out = format!(
        "<h4 tabindex=\"-1\" data-commission-heading>Construction openings at tick {}</h4>",
        city.tick
    );
    if sites.is_empty() {
        out.push_str("<p>No lots are under construction. Check again after a project starts.</p>");
        return out;
    }
    sites.sort_unstable_by_key(|(cell, b)| (b.completion_tick, **cell));
    let (homes, jobs) = sites.iter().fold((0u64, 0u64), |(h, j), (_, b)| {
        (
            h + u64::from(b.definition.resident_capacity),
            j + u64::from(b.definition.job_capacity),
        )
    });
    let count = sites.len();
    let pages = count.div_ceil(PER_PAGE);
    let page = page.min(pages - 1);
    let _ = write!(
        out,
        "<p>Sites under construction: {count}. Planned capacity: {homes} resident places and {jobs} jobs. Occupancy is not guaranteed.</p><p>Page {} of {pages}, ordered by physical opening tick.</p>",
        page + 1
    );
    let start = page * PER_PAGE;
    for &(cell, b) in sites.iter().skip(start).take(PER_PAGE) {
        write_site(&mut out, city, *cell, b);
    }
    for (target, label) in [
        (page.checked_sub(1), "Previous sites"),
        ((page + 1 < pages).then_some(page + 1), "Next sites"),
    ] {
        if let Some(target) = target {
            let _ = write!(
                out,
                "<button class=\"action-btn\" type=\"button\" data-commission-page=\"{target}\">{label}</button>"
            );
        }
    }
    out
}

fn write_site(out: &mut String, city: &City, cell: usize, b: &LotBuilding) {
    let w = city.world.terrain().grid.width;
    let name = escape(b.definition.name);
    let (start, open) = (b.construction_started_tick, b.completion_tick);
    let _ = write!(
        out,
        "<details data-site-cell=\"{cell}\"><summary>{name} at ({}, {}): ",
        cell % w,
        cell / w
    );
    if b.commissioning_required && open <= city.tick {
        out.push_str("Awaiting commissioning clearance");
    } else if open <= city.tick {
        out.push_str("Opening due");
    } else {
        let left = open - city.tick;
        let unit = if left == 1 { "tick" } else { "ticks" };
        let _ = write!(out, "{left} {unit} until opening");
    }
    let _ = write!(
        out,
        "</summary><p>Started at tick {start}. Physical opening: tick {open}. Planned capacity: {} resident places and {} jobs.</p>",
        b.definition.resident_capacity, b.definition.job_capacity
    );
    if b.commissioning_required {
        out.push_str(
            "<p>Commissioning hold prevents physical opening until clearance in the Inspector.</p>",
        );
    }
    if let Some(p) = city.works_at(cell).project {
        let _ = write!(
            out,
            "<p>Financing milestone: tick {}. Contractor: {}. Crews: {}. Lender: {}. This financing date does not open the building.</p>",
            p.completion_tick,
            escape(company_name(p.contractor)),
            p.crews,
            escape(company_name(p.lender))
        );
    } else {
        out.push_str("<p>No linked construction loan on record.</p>");
    }
    out.push_str("</details>");
}

/// Controls for the currently inspected, genuine construction site.
pub fn site_controls(city: &City, cell: usize) -> String {
    let Some(site) = city.buildings().on_lots().get(&cell) else {
        return String::new();
    };
    let Some(id) = city.buildings().id_at(cell) else {
        return String::new();
    };
    if site.status != LotBuildingStatus::Construction {
        return String::new();
    }
    let (name, detail, disabled) = if site.commissioning_required {
        if city.tick >= site.completion_tick {
            (
                "Clear commissioning inspection",
                "Physical construction is due. Clearance allows opening on the next simulation tick.",
                "",
            )
        } else {
            (
                "Clear commissioning inspection",
                "The site is held. Clearance is available only at its physical completion date.",
                " disabled",
            )
        }
    } else {
        (
            "Require commissioning inspection",
            "The site will remain closed until explicitly cleared, regardless of financing.",
            "",
        )
    };
    format!(
        r#"<section data-testid="site-commissioning"><h4 id="site-commissioning-heading" tabindex="-1">Construction commissioning</h4><p>{detail}</p><button type="button" data-testid="site-commissioning-toggle" data-identity="{}" data-required="{}"{disabled}>{name}</button></section>"#,
        id.packed(),
        !site.commissioning_required
    )
}
