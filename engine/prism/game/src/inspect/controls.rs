//! What players can change about a place, as HTML. Everything is empty where it does not
//! apply.

use prism_city::breakdowns::{CareRefusal, OVERHAUL_CONDITION};
use prism_city::city::City;
use prism_city::city::RenewalRefusal;
use prism_city::city::streets::ResurfaceRefusal;
use prism_city::economy::names::StopNumber;
use prism_city::obstructions::{Detour, WORKS_DELAY, WORKS_OPEN_SHARE, WorksRefusal};
use prism_city::parking::CurbRefusal;
use prism_city::service_reports::{ClosingRefusal, Renewal, Renewals, ReplacementCapacity};
use prism_city::services::ServiceKind;
use prism_city::upkeep::{Asset, RenewalQuote};
use prism_domain::transit::StopKind;

use super::{district, transit::stop_name};
use crate::numbers::{dollars, fixed, grouped, plain, whole};
use crate::panels::escape;

/// How long road works can take, in ticks.
const WORK_TICKS: [u32; 4] = [10, 30, 60, 120];
/// What is chosen at first.
const USUAL_WORK_TICKS: u32 = 30;

pub(super) fn paragraph(text: impl AsRef<str>) -> String {
    format!("<p>{}</p>", escape(text.as_ref()))
}

pub(super) fn off(is_off: bool) -> &'static str {
    if is_off { r#" disabled="""# } else { "" }
}

pub(super) fn option(value: &str, label: &str, is_chosen: bool) -> String {
    let chosen = if is_chosen { r#" selected="""# } else { "" };
    let (value, label) = (escape(value), escape(label));
    format!(r#"<option value="{value}"{chosen}>{label}</option>"#)
}

fn position(city: &City, cell: usize) -> (usize, usize) {
    let width = city.world.terrain().grid.width;
    (cell % width, cell / width)
}

/// The decision on the selected property bills; citywide business tax petitions are separate.
pub fn assessment(city: &City, cell: usize) -> String {
    use prism_city::city::assessment::Refusal;
    if !city.buildings().on_lots().contains_key(&cell) {
        return String::new();
    }
    let granted = city.granted_assessment(cell);
    let terms = granted.map_or_else(|| city.assessment_quote(cell), Ok);
    let detail = match terms {
        Ok(offer) => {
            let label = if granted.is_some() {
                "Approved"
            } else {
                "Eligible"
            };
            let buttons = if granted.is_none() {
                let mut buttons = r#" <button type="button" data-testid="review-assessment" aria-describedby="assessment-bill">Approve assessment appeal</button>"#.to_owned();
                if city.multi_bill_assessment_quote(cell).is_ok() {
                    buttons += r#"<p>Severely damaged properties may keep this same percentage for 2 or 3 consecutive bills.</p><label for="assessment-term">Appeal duration</label><select id="assessment-term"><option value="2">2 bills</option><option value="3">3 bills</option></select> <button type="button" data-testid="review-assessment-multiple" aria-describedby="assessment-bill">Approve extended assessment appeal</button>"#;
                }
                buttons
            } else {
                String::new()
            };
            if granted.is_none() {
                format!(
                    r#"<p id="assessment-bill">{label}: {}% off the assessed value for the bill at tick {}. Base {} → {}; estimated tax relief {} at current rates. The following bill returns to the ordinary assessment.</p>{buttons}"#,
                    offer.discount_percent,
                    offer.bill_tick,
                    short_dollars(offer.assessed_before),
                    short_dollars(offer.assessed_after),
                    short_dollars(offer.tax_relief)
                )
            } else {
                let suffix = if offer.bills_remaining == 1 { "" } else { "s" };
                format!(
                    r#"<p id="assessment-bill">{label}: {}% off the assessed value for the next bill at tick {}. Base {} → {}; estimated tax relief {} per bill at current rates. {} bill{suffix} remaining; last bill at tick {}. The following bill returns to the ordinary assessment.</p>"#,
                    offer.discount_percent,
                    offer.bill_tick,
                    short_dollars(offer.assessed_before),
                    short_dollars(offer.assessed_after),
                    short_dollars(offer.tax_relief),
                    offer.bills_remaining,
                    offer.last_bill_tick
                )
            }
        }
        Err(Refusal::NoGrounds) => paragraph(
            "No grounds for a reduction. A surveyed condition of 80% or less qualifies for a review.",
        ),
        Err(Refusal::NoSurvey) => paragraph("Assessment review awaits a survey of this building."),
        Err(Refusal::NotTaxable) => {
            paragraph("Only occupied, privately taxable buildings have a property bill to appeal.")
        }
        Err(
            Refusal::AlreadyGranted
            | Refusal::CalendarEnded
            | Refusal::InvalidTerm
            | Refusal::TermsChanged
            | Refusal::NotSevere,
        ) => paragraph("No new decision is available for this bill."),
    };
    format!(
        r#"<section aria-labelledby="assessment-heading" data-testid="assessment-appeal"><h4 id="assessment-heading" tabindex="-1">Property assessment appeal</h4>{detail}</section>"#
    )
}

/// Making a service building or its vehicles as good as new.
pub fn renewals(city: &City, cell: usize) -> String {
    let services = city.services();
    let Some(at) = services.at(cell) else {
        return String::new();
    };
    let service = &services.list()[at];
    let quotes = [Asset::Building, Asset::Fleet].map(|asset| service.renewal(asset));
    let quotes = quotes.iter().flatten();
    let rows: String = quotes.map(|quote| renewal(city, quote)).collect();
    if rows.is_empty() {
        return rows;
    }
    format!(
        r#"<section class="facility-renewal-editor" aria-labelledby="facility-renewal-heading"><h4 id="facility-renewal-heading" tabindex="-1">Capital renewal</h4>{rows}</section>"#
    )
}

fn renewal(city: &City, quote: &RenewalQuote) -> String {
    let (id, action) = match quote.asset {
        Asset::Building => ("service-renewal-building", "Overhaul building"),
        Asset::Fleet => ("service-renewal-fleet", "Replace fleet"),
    };
    if !quote.eligible {
        let threshold = plain(quote.threshold);
        return format!(
            r#"<p id="{id}-detail">{action}: available at {threshold}% condition or below.</p>"#
        );
    }
    let (before, after) = (&quote.before, &quote.after);
    let effect = match quote.asset {
        Asset::Building => format!(
            "Effective capacity {} → {}.",
            fixed(before.effective_capacity, 1),
            fixed(after.effective_capacity, 1)
        ),
        Asset::Fleet => format!(
            "Crewed vehicles {} → {}.",
            before.vehicles_in_service, after.vehicles_in_service
        ),
    };
    let recovery = if before.recovery_ticks == after.recovery_ticks {
        String::new()
    } else {
        format!(
            " Future restocking: {} → {} ticks.",
            plain(before.recovery_ticks),
            plain(after.recovery_ticks)
        )
    };
    let is_affordable = is_affordable(city, quote);
    let warning = if is_affordable {
        ""
    } else {
        " Insufficient funds."
    };
    format!(
        r#"<p id="{id}-detail">{effect}{recovery}{warning}</p><button type="button" class="plate-btn" data-testid="{id}" aria-describedby="{id}-detail"{}>{action} for {}</button>"#,
        off(!is_affordable),
        short_dollars(quote.cost)
    )
}

fn is_affordable(city: &City, quote: &RenewalQuote) -> bool {
    city.treasury.balance() >= quote.cost
}

/// Without cents if there are none.
pub fn short_dollars(value: f64) -> String {
    let least = if value.fract() == 0.0 { 0 } else { 2 };
    format!("${}", grouped(value, least, 2))
}

/// What the player reads after renewing something.
pub fn renewed(asset: Asset, result: Result<f64, RenewalRefusal>) -> Result<String, String> {
    let reason = match result {
        Ok(cost) => {
            let what = match asset {
                Asset::Building => "Building overhauled",
                Asset::Fleet => "Fleet replaced",
            };
            return Ok(format!("{what} for {}.", short_dollars(cost)));
        }
        Err(RenewalRefusal::QuoteChanged) => {
            return Err("Renewal quote changed. Review the updated terms.".to_owned());
        }
        Err(RenewalRefusal::Unavailable) => "asset unavailable",
        Err(RenewalRefusal::NotNeeded) => "renewal not needed",
        Err(RenewalRefusal::InsufficientFunds) => "insufficient funds",
    };
    Err(format!("Renewal unavailable: {reason}."))
}

pub fn resurfacing_refusal(refusal: ResurfaceRefusal) -> &'static str {
    match refusal {
        ResurfaceRefusal::NoStreets => "no connected road links",
        ResurfaceRefusal::NotWorn => "no resurfacing needed",
        ResurfaceRefusal::InsufficientFunds { .. } => "insufficient funds",
    }
}

pub fn works_refusal(refusal: WorksRefusal) -> &'static str {
    match refusal {
        WorksRefusal::NoStreet => "Choose a road link touching this cell.",
        WorksRefusal::NoWorks => "There is no active work zone on this link.",
        WorksRefusal::Duration => "Work zones last 10 to 120 whole simulation ticks.",
        WorksRefusal::AlreadyThere => "This link already has a work zone.",
        WorksRefusal::TooMany => "At most eight work zones can run at once.",
        WorksRefusal::NoKnownDetour => {
            "Complete closure requires a known physical alternate road path in both directions."
        }
        WorksRefusal::ActiveTransitRoute => {
            "An active road transit vehicle still needs this link. Wait for it to finish."
        }
        WorksRefusal::Occupied => {
            "A freight truck or emergency responder occupies this link. Wait until it is clear."
        }
    }
}

pub fn curb_refusal(refusal: CurbRefusal) -> &'static str {
    match refusal {
        CurbRefusal::NoRoad => "not a road segment",
        CurbRefusal::Arterial => "arterial streets carry no curb parking",
    }
}

/// Closing an empty landfill.
pub fn landfill(city: &City, cell: usize) -> String {
    let services = city.services();
    let landfill = ServiceKind::Landfill.definition();
    let site = services.at(cell).map(|at| &services.list()[at]);
    let Some(site) = site.filter(|it| it.definition == landfill) else {
        return String::new();
    };
    let (disabled, detail) = match city.landfill_replacement(&site.id) {
        Err(reason) => (true, closing_refusal(reason).to_owned()),
        Ok(report) if report.check().is_err() => (true, replacement_advice(&report)),
        Ok(_) => (
            false,
            "Empty site. Another reachable staffed landfill can replace its throughput.".to_owned(),
        ),
    };
    format!(
        r#"<section aria-label="Landfill decommission"><p id="landfill-decommission-status">{detail}</p><button type="button" class="action-btn" data-testid="decommission-landfill"{} aria-describedby="landfill-decommission-status">Decommission empty landfill</button></section>"#,
        off(disabled)
    )
}

fn replacement_advice(report: &ReplacementCapacity) -> String {
    let amount = |value| {
        let text = fixed(value, 3);
        text.trim_end_matches('0').trim_end_matches('.').to_owned()
    };
    let sites = |count| if count == 1 { "site" } else { "sites" };
    let mut advice = format!(
        "Replacement capacity is {} of {} needed.",
        amount(report.available),
        amount(report.needed),
    );
    if report.needed == 0.0 {
        advice.push_str(" At least one other landfill must be operating.");
    }
    if report.disconnected > 0 {
        advice.push_str(&format!(
            " No round trip to {} {}. Connect the roads both ways.",
            report.disconnected,
            sites(report.disconnected)
        ));
    }
    if report.inactive > 0 {
        advice.push_str(&format!(
            " Check staffing and fleet condition at {} {} without working trucks or capacity.",
            report.inactive,
            sites(report.inactive)
        ));
    }
    if report.full > 0 {
        advice.push_str(&format!(
            " No room for waste at {} {}.",
            report.full,
            sites(report.full)
        ));
    }
    if report.available > 0.0 {
        advice.push_str(" Repair worn sites or increase staffing to add capacity.");
    } else if report.inactive == 0 && report.disconnected == 0 {
        advice.push_str(" Use the Waste depot tool on a connected road.");
    }
    advice
}

pub fn closing_refusal(refusal: ClosingRefusal) -> &'static str {
    match refusal {
        ClosingRefusal::Unavailable => "Landfill unavailable.",
        ClosingRefusal::HoldsWaste => "Queued or buried waste must remain on site.",
        ClosingRefusal::TruckIsOut => "A landfill vehicle has not returned to idle service.",
        ClosingRefusal::NamedByCall => {
            "A current or retained service job still references this landfill."
        }
        ClosingRefusal::NoReplacement => {
            "Reachable staffed replacement landfill throughput is insufficient."
        }
    }
}

/// How the districts are served, and what to renew there. `shown` is the position of the
/// district that the player chose, or that of the cell if there is none.
pub fn districts(city: &City, cell: usize, shown: Option<usize>, is_citywide: bool) -> String {
    district_view(city, cell, shown, is_citywide).html
}

/// HTML and the click targets generated by the same district/renewal read.
#[derive(Default)]
pub struct DistrictView {
    pub html: String,
    pub wanted: Vec<(String, usize)>,
}

/// A single read of live reports and procurement candidates for the browser.
pub fn district_view(
    city: &City,
    cell: usize,
    shown: Option<usize>,
    is_citywide: bool,
) -> DistrictView {
    let Some(own) = city.field_services().district_at(cell) else {
        return DistrictView::default();
    };
    let reports = city.district_reports();
    let own_at = reports.iter().position(|it| it.district_id == own);
    let shown = shown.filter(|&at| at < reports.len()).or(own_at);
    let options = reports.iter().enumerate().map(|(at, report)| {
        let here = if Some(at) == own_at {
            " (selected tile)"
        } else {
            ""
        };
        let label = format!("District {}{here}", at + 1);
        option(&report.district_id, &label, Some(at) == shown)
    });
    let options: String = options.collect();
    let report = shown.map(|at| {
        let lines: String = district::lines(&reports[at])
            .iter()
            .map(paragraph)
            .collect();
        let tick = grouped(city.tick as f64, 0, 0);
        format!("<h4>District {} · tick {tick}</h4>{lines}", at + 1)
    });
    let district = shown.map(|at| reports[at].district_id.as_str());
    let renewals = city.renewals(district.filter(|_| !is_citywide));
    let checked = if is_citywide { r#" checked="""# } else { "" };
    let procurement = procurement(city, &renewals);
    let html = format!(
        r#"<details data-testid="service-districts"><summary>Service district comparison</summary><label class="field-row">Reported district<select data-testid="service-district-select">{options}</select></label><button type="button" class="action-btn">Refresh district report</button><div data-testid="service-district-report" role="status" aria-atomic="true">{}</div><section data-testid="service-procurement" aria-label="Capital procurement planning"><h4>Capital procurement planning</h4><label><input type="checkbox"{checked}> Include all districts</label><div>{}</div></section></details>"#,
        report.as_deref().unwrap_or("No district report available."),
        procurement.html
    );
    DistrictView {
        html,
        wanted: procurement.wanted,
    }
}

/// What most needs renewal.
fn procurement(city: &City, renewals: &Renewals) -> DistrictView {
    let Renewals { total, items } = renewals;
    let status = if *total == 0 {
        "No assets currently eligible for renewal.".to_owned()
    } else {
        format!(
            "Showing {} of {total} eligible assets · Tick {}. Quotes are individual; no funds are reserved.",
            items.len(),
            city.tick
        )
    };
    let mut rows = String::new();
    let mut targets = Vec::with_capacity(items.len());
    for item in items {
        let (row, cell) = wanted(city, item);
        rows.push_str(&row);
        targets.push((item.quote.facility_id.clone(), cell));
    }
    DistrictView {
        html: format!(r#"<p role="status">{status}</p><ul>{rows}</ul>"#),
        wanted: targets,
    }
}

fn wanted(city: &City, item: &Renewal) -> (String, usize) {
    let quote = &item.quote;
    let (before, after) = (&quote.before, &quote.after);
    let benefit = if item.operational_benefit {
        let turnaround = if after.vehicles_in_service > 0 {
            format!(
                "; turnaround {} → {} ticks",
                plain(before.recovery_ticks),
                plain(after.recovery_ticks)
            )
        } else {
            String::new()
        };
        format!(
            "Modeled capacity {} → {}; crewed vehicles {} → {}{turnaround}.",
            fixed(before.effective_capacity, 1),
            fixed(after.effective_capacity, 1),
            before.vehicles_in_service,
            after.vehicles_in_service
        )
    } else {
        "No immediate modeled operating gain at current staffing and condition.".to_owned()
    };
    let kind = match quote.asset {
        Asset::Building => "building overhaul",
        Asset::Fleet => "fleet replacement",
    };
    let funds = if is_affordable(city, quote) {
        "Affordable individually"
    } else {
        "Insufficient current funds"
    };
    let services = city.services();
    let at = services.find(&quote.facility_id);
    let service = &services.list()[at.expect("the quote is for a service of the city")];
    let (x, y) = position(city, service.cell);
    let html = format!(
        r#"<li><p>{kind} · {}% condition · {} · {funds}. {benefit}</p><button type="button" class="action-btn">Inspect {} ({x}, {y})</button></li>"#,
        fixed(quote.condition, 1),
        dollars(quote.cost, 2),
        service.definition.label
    );
    (html, service.cell)
}

/// Making the streets at a cell as new.
pub fn resurfacing(city: &City, cell: usize) -> String {
    match city.resurfacing(cell) {
        Some(quote) if quote.cost > 0 => format!(
            r#"<button type="button" class="plate-btn" data-testid="resurface-road">Resurface for ${}</button>"#,
            grouped(f64::from(quote.cost), 0, 0)
        ),
        _ => String::new(),
    }
}

/// Bridge-specific upkeep uses the same actual pavement and treasury as local resurfacing.
pub fn bridge_upkeep(city: &City, cell: usize) -> String {
    use prism_city::pavement::BridgeUpkeepRefusal;
    match city.bridge_upkeep_quote(cell) {
        Ok(quote) => {
            let mut html = format!(
                r#"<section data-testid="bridge-upkeep"><h4 id="bridge-upkeep-heading" tabindex="-1">Bridge span upkeep</h4><p>{} deck cells, {} of {} links worn. Worst pavement condition: {}%.</p>"#,
                quote.deck_cells,
                quote.worn_segments,
                quote.linked_segments,
                fixed(quote.condition * 100.0, 1)
            );
            if quote.cost > 0 {
                html.push_str(&format!(
                    r#"<button type="button" class="plate-btn" data-testid="resurface-bridge-span" data-quote="{}">Repair bridge span for ${}</button>"#,
                    quote.fingerprint(), grouped(f64::from(quote.cost), 0, 0)
                ));
            } else {
                html.push_str("<p>The bridge deck and ramps need no resurfacing.</p>");
            }
            html.push_str("</section>");
            html
        }
        Err(BridgeUpkeepRefusal::TooLarge) => {
            "<p>Bridge span exceeds 32 deck cells; use local resurfacing.</p>".to_owned()
        }
        Err(BridgeUpkeepRefusal::NoLinks) => {
            "<p>This bridge has no connected pavement links.</p>".to_owned()
        }
        Err(_) => String::new(),
    }
}

/// Explicit web Inspector control, outside the default road snapshot.
pub fn gateway_import_quota(city: &City, cell: usize) -> String {
    let Some(quota) = city.economy().gateway_import_quota(cell) else {
        return String::new();
    };
    let options = [None, Some(0), Some(15), Some(30), Some(60)]
        .map(|choice| {
            let value = choice.map_or_else(|| "legacy".to_owned(), |n| n.to_string());
            let label =
                choice.map_or_else(|| "Legacy / default".to_owned(), |n| format!("{n} units"));
            option(&value, &label, choice == quota)
        })
        .concat();
    let configured = quota.map_or_else(
        || "Legacy / default (no general booking cap)".to_owned(),
        |n| format!("{n} units per dispatch pass"),
    );
    let effective = city
        .import_limit(cell, f64::from(quota.unwrap_or(60)))
        .or(quota.map(f64::from))
        .map_or_else(
            || "No general booking cap".to_owned(),
            |n| format!("{} units per dispatch pass", plain(n)),
        );
    format!(
        r#"<section data-testid="gateway-import-quota"><h4>Regional import quota</h4><p role="status" data-testid="gateway-quota-status">Configured: {configured}. Effective: {effective}.</p><label for="gateway-import-quota">New import bookings</label><select id="gateway-import-quota" data-testid="gateway-quota-choice">{options}</select><button type="button" class="action-btn" data-testid="apply-gateway-import-quota" data-action="apply-gateway-import-quota">Apply quota</button><p>Existing freight may finish; exports are unchanged. Legacy uses nominal 60 only when the existing road-work restriction applies.</p></section>"#
    )
}

/// Road works on the streets at a cell.
pub fn road_works(city: &City, cell: usize) -> String {
    let sites = city.work_sites(cell);
    if sites.is_empty() {
        return String::new();
    }
    let durations = WORK_TICKS.map(|ticks| {
        let label = format!("{ticks} simulation ticks");
        option(&ticks.to_string(), &label, ticks == USUAL_WORK_TICKS)
    });
    let capacity = city.economy().gateway_capacity(cell);
    let limit = capacity.and_then(|capacity| city.import_limit(cell, capacity));
    let shock = limit.map(|limit| {
        paragraph(format!(
            "Supply shock: road works limit new imports to {} units per booking pass. Existing deliveries are unchanged.",
            plain(limit)
        ))
    });
    let rows = sites.iter().map(|site| {
        let to = format!("toward ({}, {})", site.x, site.y);
        let (status, action) = match site.end_tick {
            None => ("no work zone".to_owned(), "Start"),
            Some(tick) if site.complete_closure => (format!("completely closed until tick {tick}"), "Clear"),
            Some(tick) => (format!("active until tick {tick}"), "Clear"),
        };
        let complete = if site.end_tick.is_none() {
            format!(
                r#"<button type="button" class="plate-btn" data-construction-closure-segment="{}">Start complete closure {to}</button>"#,
                escape(&site.segment_id)
            )
        } else {
            String::new()
        };
        format!(
            r#"<div><p>Toward ({}, {}): {status}</p><button type="button" class="plate-btn" data-work-zone-segment="{}">{action} work {to}</button>{complete}<button type="button" class="plate-btn">Preview closure {to}</button><p role="status"></p></div>"#,
            site.x,
            site.y,
            escape(&site.segment_id)
        )
    });
    let rows: String = rows.collect();
    format!(
        r#"<section data-testid="road-work-zones" aria-label="Temporary road works"><h4>Temporary road works</h4><p>Keeps {}% of approach capacity and adds {} ticks to the link cost for partial work. Complete closure blocks both directions, requires a known physical alternate, and may be refused while vehicles need the link. Preview is topology only. No charge.</p><label>Work zone duration<select>{}</select></label>{}{rows}</section>"#,
        whole(WORKS_OPEN_SHARE * 100.0),
        plain(WORKS_DELAY),
        durations.concat(),
        shock.unwrap_or_default()
    )
}

/// What closing the street between two cells would mean.
pub fn closure(city: &City, cells: [usize; 2]) -> String {
    let Some(detours) = city.detours(cells) else {
        return "This road link is no longer available.".to_owned();
    };
    let [out, back] = detours.map(|detour| match detour {
        Detour::Alternate(streets) => format!("{streets} road links by alternate path"),
        Detour::NoAlternate => "no alternate road path".to_owned(),
        Detour::AlreadyBlocked => "direct road direction already unavailable".to_owned(),
        Detour::Incomplete => "unknown (search limit reached)".to_owned(),
    });
    format!(
        "Road topology at tick {}, excluding turn rules and travel time. Outbound: {out}. Inbound: {back}.",
        city.tick
    )
}

/// Optional maximum on an existing toll point, independent of the citywide rate.
pub fn toll_point_cap(city: &City, cell: usize) -> String {
    if !city.tolls().is_at(cell) {
        return String::new();
    }
    let cap = city.tolls().point_cap(cell);
    let status = cap.map_or_else(
        || "Uncapped: ordinary citywide pricing.".to_owned(),
        |cents| {
            format!(
                "Maximum {} per traveler in a car.",
                crate::alerts::toll(f64::from(cents) / 100.0)
            )
        },
    );
    let value = cap.map_or_else(String::new, |cents| cents.to_string());
    let disabled = off(cap.is_none());
    format!(
        r#"<section data-testid="toll-point-cap" aria-label="Toll point maximum"><h4>Toll point maximum</h4><p data-testid="toll-point-cap-status" role="status">{status}</p><label for="toll-point-max-cents">Maximum price (cents, 0 = free)</label><input id="toll-point-max-cents" data-testid="toll-point-max-cents" type="number" min="0" max="{}" step="1" value="{value}" placeholder="0–4000"><button type="button" class="action-btn" data-action="apply-toll-point-cap" data-testid="apply-toll-point-cap">Apply maximum</button> <button type="button" class="action-btn" data-action="clear-toll-point-cap" data-testid="clear-toll-point-cap"{disabled}>Remove maximum</button><p>Applied after traffic-adjusted pricing to this point only. No setup fee. Trucks, transit and service vehicles still pass free.</p></section>"#,
        prism_city::tolls::MAX_POINT_CAP_CENTS
    )
}

/// Where private cars can turn left.
pub fn left_turns(city: &City, cell: usize) -> String {
    let rows = city.left_turns(cell).into_iter().map(|turn| {
        let [from, to] = [turn.from, turn.to].map(|(x, y)| match (x, y) {
            (..0, _) => "west",
            (1.., _) => "east",
            (0, ..0) => "north",
            (0, 0..) => "south",
        });
        let checked = if turn.is_banned { r#" checked="""# } else { "" };
        format!(
            r#"<label class="field-row"><input type="checkbox"{checked} data-turn-id="{}"> Ban left from {from} to {to}</label>"#,
            escape(&turn.name)
        )
    });
    let rows: String = rows.collect();
    if rows.is_empty() {
        return rows;
    }
    format!(
        r#"<section aria-label="Private-car left turns" data-testid="private-car-left-turn-controls"><h4>Private-car left turns</h4><p>Restrictions apply to newly planned car trips. Vehicles already en route and other modes are unchanged.</p>{rows}</section>"#
    )
}

/// Where new private-car routes may continue straight.
pub fn through_turns(city: &City, cell: usize) -> String {
    let rows: String = city.through_turns(cell).into_iter().map(|turn| {
        let [from, to] = [turn.from, turn.to].map(|(x, y)| match (x, y) {
            (..0, _) => "west",
            (1.., _) => "east",
            (0, ..0) => "north",
            (0, 0..) => "south",
        });
        let checked = if turn.is_banned { r#" checked="""# } else { "" };
        format!(
            r#"<label class="field-row"><input type="checkbox"{checked} data-through-turn-id="{}"> Ban through from {from} to {to}</label>"#,
            escape(&turn.name)
        )
    }).collect();
    if rows.is_empty() {
        return rows;
    }
    format!(
        r#"<section aria-label="Private-car through movements" data-testid="private-car-through-turn-controls"><h4>Private-car through movements</h4><p>Restrictions apply to newly planned car trips. Vehicles already en route and other modes are unchanged.</p>{rows}</section>"#
    )
}

/// Whether a power station helps out the other groups of roads beside it.
pub fn feeder(city: &City, cell: usize) -> String {
    let Some((is_isolated, others)) = city.feeder(cell) else {
        return String::new();
    };
    let primary_isolated = city
        .primary_feeder(cell)
        .is_some_and(|(isolated, _)| isolated);
    let (status, action) = if is_isolated {
        (
            if primary_isolated {
                "Alternate export isolated. The primary feeder is also isolated; this station has no usable feeder."
            } else {
                "Alternate export isolated. Primary generation is unchanged."
            },
            Some("Reconnect"),
        )
    } else if others > 0 {
        (
            "Alternate export enabled. Isolating it may interrupt service on independent feeders at the next utility pass.",
            Some("Isolate"),
        )
    } else {
        ("No alternate feeder frontage.", None)
    };
    let button = action.map(|action| {
        format!(
            r#"<button type="button" class="action-btn" data-testid="alternate-feeder-toggle">{action} alternate export</button>"#
        )
    });
    format!(
        r#"<section aria-label="Alternate power feeder"><p>{status}</p>{}</section>"#,
        button.unwrap_or_default()
    )
}

/// Independent physical primary power feeder switch.
pub fn primary_feeder(city: &City, cell: usize) -> String {
    let Some((isolated, groups)) = city.primary_feeder(cell) else {
        return String::new();
    };
    let (status, action) = if isolated {
        (
            "Primary feeder isolated. Only enabled alternate frontage can receive this station's output; the next utility pass measures service.",
            Some("Reconnect"),
        )
    } else if groups > 0 {
        (
            "Primary feeder connected. Isolating its own frontage may interrupt service; enabled alternate frontage remains available.",
            Some("Isolate"),
        )
    } else {
        ("No primary feeder frontage.", None)
    };
    let button = action.map(|action| {
        format!(
            r#"<button type="button" class="action-btn" data-testid="primary-feeder-toggle">{action} primary feeder</button>"#
        )
    });
    format!(
        r#"<section aria-label="Primary power feeder"><p>{status}</p>{}</section>"#,
        button.unwrap_or_default()
    )
}

/// Hiring a crew for a power station or water plant that broke down, or overhauling it.
pub fn utility_care(city: &City, cell: usize) -> String {
    let Some(care) = city.utility_care(cell) else {
        return String::new();
    };
    let cash = city.treasury.balance();
    let button = |id: &str, text: String, price: f64, detail: String| {
        let warning = if price > cash {
            " Insufficient funds."
        } else {
            ""
        };
        format!(
            r#"<p id="{id}-detail">{detail}{warning}</p><button type="button" class="plate-btn" data-testid="{id}" aria-describedby="{id}-detail"{}>{text} for {}</button>"#,
            off(price > cash),
            short_dollars(price)
        )
    };
    let rows = if let Some((price, ready)) = care.rush {
        let detail = format!("A hired crew would be done at tick {ready}.");
        button("utility-rush", "Hire a crew".to_owned(), price, detail)
    } else if care.health.is_broken() && city.is_flooded(cell) {
        paragraph("Nobody can work under water. Crews begin once the water is gone.")
    } else if care.health.is_broken() {
        paragraph("The crew is almost done. Nobody could be faster.")
    } else if let Some(price) = care.overhaul {
        let detail = "An overhaul makes it as good as new. The price goes up as it wears down.";
        let text = "Overhaul".to_owned();
        button("utility-overhaul", text, price, detail.to_owned())
    } else {
        paragraph(format!(
            "Overhaul: available at {}% condition or below.",
            plain(OVERHAUL_CONDITION)
        ))
    };
    format!(
        r#"<section class="facility-renewal-editor" aria-labelledby="utility-care-heading"><h4 id="utility-care-heading" tabindex="-1">Repairs</h4>{rows}</section>"#
    )
}

/// What the player reads after paying for a crew or an overhaul.
pub fn cared(done: &str, result: Result<f64, CareRefusal>) -> Result<String, String> {
    let reason = match result {
        Ok(cost) => return Ok(format!("{done} for {}.", short_dollars(cost))),
        Err(CareRefusal::Unavailable) => "Nothing here can be repaired.",
        Err(CareRefusal::Unneeded) => "There is nothing to do here now.",
        Err(CareRefusal::PriceChanged) => "The price changed. Review the new one.",
        Err(CareRefusal::InsufficientFunds) => "Insufficient funds.",
    };
    Err(reason.to_owned())
}

/// The form for a journey from the stop in a cell to another one.
pub fn stop_journey(city: &City, cell: usize) -> String {
    let stops = city.transit().stops();
    let Some((&own, _)) = stops.iter().find(|(_, it)| it.cell == cell) else {
        return String::new();
    };
    let others = stops.iter().filter(|&(&number, _)| number != own);
    let options = others.map(|(&number, stop): (&StopNumber, _)| {
        let kind = match stop.kind {
            StopKind::MetroStation => "Metro",
            StopKind::SurfaceStop => "Stop",
        };
        let (x, y) = position(city, stop.cell);
        option(&stop_name(number), &format!("{kind} ({x}, {y})"), false)
    });
    let options: String = options.collect();
    let form = if options.is_empty() {
        paragraph("Place another stop to estimate a journey.")
    } else {
        let first = option("", "Choose a destination", false);
        let label = if super::station_interior::has_assessed_interiors(city) {
            "Avoid known step-free barriers"
        } else {
            "Low-gradient stop approaches only"
        };
        format!(
            r#"<label class="field-row">Destination<select data-testid="stop-journey-destination">{first}{options}</select></label><label class="field-row">{label}<input type="checkbox"></label><button type="submit" class="action-btn" disabled="">Estimate journey</button><div role="status" aria-atomic="true" data-testid="stop-journey-result"></div>"#
        )
    };
    format!(
        r#"<form aria-label="Transit journey estimate"><h4>Plan a transit journey</h4>{form}<button type="button" class="action-btn ghost">Check intermodal transfers</button><div role="status" data-testid="intermodal-transfer-result"></div><button type="button" class="action-btn ghost" data-action="sample-terminal-capacity" data-testid="terminal-capacity-button">Check boarding capacity</button><div role="status" aria-atomic="true" data-testid="terminal-capacity-result"></div></form>"#
    )
}

/// The form for a journey from the parcel in a cell to another one.
pub fn parcel_journey(city: &City, cell: usize) -> String {
    if city.parcel_at(cell).is_none() {
        return String::new();
    }
    let grid = &city.world.terrain().grid;
    let field = |name: &str, axis: &str, cells: usize| {
        format!(
            r#"<label class="field-row">Destination {name}<input type="number" required="" min="0" step="1" max="{}" data-testid="parcel-journey-{axis}"></label>"#,
            cells - 1
        )
    };
    format!(
        r#"<form aria-label="Parcel journey estimate"><h4>Estimate a parcel journey</h4>{}{}<button type="submit" class="action-btn">Estimate journey</button><div role="status" aria-atomic="true" data-testid="parcel-journey-result"></div></form>"#,
        field("X", "x", grid.width),
        field("Y", "y", grid.height)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn landfill_guidance_distinguishes_a_missing_route_from_a_shortfall() {
        use prism_city::roads::RoadKind;
        let mut city = City::starter().ok().expect("starter");
        city.place_service(ServiceKind::Landfill, 58.0, 42.0)
            .expect("first");
        let cell = city.services().list()[0].cell;
        city.build_road(&[(59., 45.), (60., 45.)], RoadKind::Local)
            .expect("isolated road");
        city.place_service(ServiceKind::Landfill, 60.0, 44.0)
            .expect("second");
        let html = landfill(&city, cell);
        assert!(html.contains("round trip"), "{html}");
        assert!(html.contains("disabled"));

        let link: Vec<_> = (41..=45).map(|y| (59., f64::from(y))).collect();
        city.build_road(&link, RoadKind::Local).expect("connect");
        let html = landfill(&city, cell);
        assert!(
            !html.contains("round trip") && !html.contains("disabled"),
            "{html}"
        );
        let mut saved = city.saved();
        let second = &city.services().list()[1];
        let upkeep = saved.city.civic_institutions.as_mut().expect("upkeep");
        upkeep
            .facilities
            .iter_mut()
            .find(|s| s.facility_id == second.id)
            .expect("second")
            .condition = 50.;
        let worn = City::load(&serde_json::to_vec(&saved).expect("save")).expect("worn");
        let html = landfill(&worn, cell);
        assert!(
            html.contains("Repair") && html.contains("disabled"),
            "{html}"
        );
        assert!(!html.contains("round trip"));
    }

    #[test]
    fn landfill_guidance_keeps_waste_and_staffing_separate() {
        use prism_city::waste_sites::LANDFILL_VOLUME;
        use prism_domain::compat::city_save::{SavedWaste, SavedWasteSite};

        let mut city = City::starter().ok().expect("starter");
        for x in [58., 60.] {
            city.place_service(ServiceKind::Landfill, x, 42.)
                .expect("site");
        }
        let sites = city.services().list();
        let first = &sites[0];
        let second = &sites[1];
        let mut save = city.saved();
        let upkeep = save.city.civic_institutions.as_mut().expect("upkeep");
        for site in &mut upkeep.facilities {
            site.staff = 0;
        }
        let idle = City::load(&serde_json::to_vec(&save).expect("save")).expect("idle");
        let html = landfill(&idle, first.cell);
        assert!(
            html.contains("staffing") && html.contains("disabled"),
            "{html}"
        );
        assert_eq!(
            idle.closing_refusal(&first.id),
            Some(ClosingRefusal::NoReplacement)
        );

        let mut save = city.saved();
        save.city.civic_institutions.as_mut().expect("upkeep").waste = Some(SavedWaste {
            facilities: vec![SavedWasteSite {
                facility_id: second.id.clone(),
                intake: 0.,
                residue: 0.,
                landfill_used: LANDFILL_VOLUME,
            }],
            recycled: 0.,
            landfilled: LANDFILL_VOLUME,
        });
        let full = City::load(&serde_json::to_vec(&save).expect("save")).expect("full");
        assert!(landfill(&full, first.cell).contains("No room for waste"));
        let html = landfill(&full, second.cell);
        assert!(
            html.contains("buried waste") && !html.contains("Replacement capacity"),
            "{html}"
        );
    }

    #[test]
    fn landfill_guidance_tracks_replacement_without_editing_the_city() {
        let mut city = City::starter().ok().expect("starter");
        city.place_service(ServiceKind::Landfill, 58.0, 42.0)
            .expect("first landfill");
        let site = &city.services().list()[0];
        let cell = site.cell;
        let name = site.id.clone();
        let before = serde_json::to_vec(&city.saved()).expect("save");
        let html = landfill(&city, cell);
        assert!(html.contains("Waste depot"), "{html}");
        assert!(
            html.contains("Replacement capacity is 0 of 45 needed."),
            "{html}"
        );
        assert!(html.contains("disabled"));
        assert_eq!(
            city.close_landfill(&name),
            Err(ClosingRefusal::NoReplacement)
        );
        assert_eq!(serde_json::to_vec(&city.saved()).expect("save"), before);
        let loaded = City::load(&before).expect("reload");
        assert_eq!(landfill(&loaded, cell), html);

        city.place_service(ServiceKind::Landfill, 60.0, 42.0)
            .expect("second landfill");
        let html = landfill(&city, cell);
        assert!(!html.contains("disabled"), "{html}");
        assert!(!html.contains("Waste depot"));
        city.close_landfill(&name).expect("matching capacity");
    }

    #[test]
    fn district_view_binds_the_same_worn_assets_it_displays() {
        let city = City::living().ok().expect("living city");
        let mut save = city.saved();
        let upkeep = save
            .city
            .civic_institutions
            .as_mut()
            .expect("service upkeep");
        assert!(!upkeep.facilities.is_empty());
        for facility in &mut upkeep.facilities {
            facility.condition = 57.0;
            let services = city.services();
            let service = &services.list()[services.find(&facility.facility_id).expect("service")];
            if service.definition.fleet.is_some() {
                facility.fleet_condition = 59.0;
            }
        }
        let city = City::load(&serde_json::to_vec(&save).expect("save")).expect("worn city");
        let before = serde_json::to_vec(&city.saved()).expect("city save");
        let reports = city.district_reports();
        let selected = city
            .services()
            .list()
            .iter()
            .find(|service| city.field_services().district_at(service.cell).is_some())
            .expect("district service")
            .cell;
        let own = city
            .field_services()
            .district_at(selected)
            .expect("district");
        let own_at = reports
            .iter()
            .position(|report| report.district_id == own)
            .expect("index");
        for shown in [None, Some(0), Some(99999)] {
            let district = shown.filter(|&at| at < reports.len()).unwrap_or(own_at);
            for citywide in [false, true] {
                let expected =
                    city.renewals((!citywide).then_some(reports[district].district_id.as_str()));
                let view = district_view(&city, selected, shown, citywide);
                let expected_targets: Vec<_> = expected
                    .items
                    .iter()
                    .map(|item| {
                        let facilities = city.services();
                        let cell = facilities.list()
                            [facilities.find(&item.quote.facility_id).expect("service")]
                        .cell;
                        (item.quote.facility_id.clone(), cell)
                    })
                    .collect();
                assert_eq!(view.wanted, expected_targets);
                assert_eq!(view.html, districts(&city, selected, shown, citywide));
                assert_eq!(view.html.matches("<li>").count(), expected.items.len());
                let chosen = &reports[district].district_id;
                let chosen_label = format!(
                    "District {}{}",
                    district + 1,
                    if district == own_at {
                        " (selected tile)"
                    } else {
                        ""
                    }
                );
                assert!(view.html.contains(&option(chosen, &chosen_label, true)));
                for line in district::lines(&reports[district]) {
                    assert!(view.html.contains(&paragraph(line)));
                }
                let expected_buttons: Vec<_> = expected_targets
                    .iter()
                    .map(|(name, cell)| {
                        let (x, y) = position(&city, *cell);
                        let service =
                            &city.services().list()[city.services().find(name).expect("target")];
                        format!("Inspect {} ({x}, {y})</button>", service.definition.label)
                    })
                    .collect();
                let rows = view.html.split("<li>").skip(1);
                assert!(
                    rows.zip(&expected_buttons)
                        .all(|(row, button)| row.contains(button))
                );
                assert!(view.html.contains(&procurement(&city, &expected).html));
            }
        }
        assert!(!district_view(&city, selected, None, true).wanted.is_empty());
        if let Some(outside) = (0..city.world.terrain().grid.len())
            .find(|&cell| city.field_services().district_at(cell).is_none())
        {
            let outside_view = district_view(&city, outside, None, true);
            assert!(outside_view.html.is_empty());
            assert!(outside_view.wanted.is_empty());
        }
        assert_eq!(
            serde_json::to_vec(&city.saved()).expect("city save"),
            before
        );
    }

    #[test]
    fn road_works_offer_complete_construction_closure() {
        let city = City::living().ok().expect("populated city");
        let cell = city
            .roads()
            .cells()
            .iter()
            .enumerate()
            .find_map(|(cell, _)| (!city.work_sites(cell).is_empty()).then_some(cell))
            .expect("road with a neighboring link");
        let before = serde_json::to_vec(&city.saved()).expect("save");
        let html = road_works(&city, cell);
        assert!(
            html.contains("Start complete closure"),
            "road works must offer an explicit complete closure mode"
        );
        assert!(html.contains("Start work toward"));
        assert_eq!(serde_json::to_vec(&city.saved()).expect("save"), before);
    }

    #[test]
    fn closure_preview_preserves_text_and_city_save() {
        let city = City::living().ok().expect("populated city");
        let grid = city.world.terrain().grid;
        let roads = city.roads().cells();
        let cells = roads
            .iter()
            .enumerate()
            .filter(|(_, road)| road.is_some())
            .find_map(|(from, _)| {
                grid.sides(from)
                    .find(|&to| roads[to].is_some())
                    .map(|to| [from, to])
            })
            .expect("connected road");
        let before = serde_json::to_vec(&city.saved()).expect("valid city save");
        let detours = city.detours(cells).expect("road preview");
        let [out, back] = detours.map(|detour| match detour {
            Detour::Alternate(streets) => format!("{streets} road links by alternate path"),
            Detour::NoAlternate => "no alternate road path".to_owned(),
            Detour::AlreadyBlocked => "direct road direction already unavailable".to_owned(),
            Detour::Incomplete => "unknown (search limit reached)".to_owned(),
        });
        assert_eq!(
            closure(&city, cells),
            format!(
                "Road topology at tick {}, excluding turn rules and travel time. Outbound: {out}. Inbound: {back}.",
                city.tick
            )
        );
        assert_eq!(
            closure(&city, [cells[0], cells[0]]),
            "This road link is no longer available."
        );
        assert_eq!(
            serde_json::to_vec(&city.saved()).expect("valid city save"),
            before
        );
    }
}
