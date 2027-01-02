//! What players read about a place, and the forms with which they change it there.

use prism_city::city::assessment::{MultiBillQuote, Refusal as AssessmentRefusal};
use prism_city::city::streets::ResurfaceRefusal;
use prism_city::economy::equipment::EquipmentReview;
use prism_city::economy::names::StopNumber;
use prism_city::obstructions::WorkSite;
use prism_city::property::mortgages::LoanOffer;
use prism_city::reconstruction::SiteOrder;
use prism_city::rent_limit::CovenantQuote;
use prism_city::research::{ClinicalQuote, ClinicalRefusal, ClinicalStudy};
use prism_city::services::{Department, ServiceKind};
use prism_city::upkeep::{Asset, RenewalQuote};
use prism_domain::parking::CurbRule;
use prism_domain::transit::StopKind;
use prism_game::inspect::editors::{self, EarthworksDraft, SIGNAL_FIELDS};
use prism_game::inspect::rental_covenant;
use prism_game::inspect::{
    self, Inspection, area, college, controls, equipment, festival, fleet, heritage, household,
    journey, land, library, parcel, park, property, public_homes, shelter, soil_treatment, source,
    stadium, station_interior,
};
use prism_game::panels::escape;
use prism_game::panels::transit::transfers;
use prism_game::streets;
use web_sys::{
    Element, HtmlButtonElement, HtmlDetailsElement, HtmlElement, HtmlInputElement,
    HtmlSelectElement,
};

use crate::app::App;
use crate::hud::Mood;
use crate::map::Cell;
use crate::page;

const INSPECTOR: &str = "#inspector-content";
const STREET: &str = "#inspector-content > [data-street]";
const STREET_DETAIL: &str = "#inspector-content > [data-street-detail]";
const WORKS: &str = r#"[data-testid="road-work-zones"]"#;
const DISTRICTS: &str = r#"[data-testid="service-districts"]"#;
const HOSPITAL_BOARD: &str = r#"[data-testid="hospital-board"]"#;
const LOANS: &str = r#"[data-testid="mortgage-refinance"]"#;
const EQUIPMENT: &str = "[data-firm-equipment]";
const SUBDIVISION: &str = r#"[data-testid="subdivision-survey"]"#;
const AUCTION: &str = r#"[data-testid="development-auction"]"#;
const INPUT_ARRIVAL: &str = r#"[data-testid="input-arrival-forecast"]"#;
const INCIDENT_REPORT: &str = r#"[data-testid="network-incident-report"]"#;
const CREW_FIT: &str = r#"[data-testid="candidate-crew-fit"]"#;
const CARE: &str = "#utility-care-heading";
const PARK_CARE: &str = "#park-care-heading";
const FESTIVAL: &str = "#festival-heading";
const FLEET: &str = "#fleet-heading";
const TICKETS: &str = "#stadium-heading";
const COURSES: &str = "#college-heading";
const TUITION: &str = "#tuition-heading";
const RESEARCH: &str = "#research-heading";
const PATENTS: &str = "#research-patents-heading";
const PATENT_FORM: &str = r#"[data-testid="research-patents"]"#;
const PATENT_BUTTON: &str = r#"[data-testid="research-file-patent"]"#;
const CLINICAL: &str = "#clinical-study-heading";
const CLINICAL_FORM: &str = r#"[data-testid="clinical-study"]"#;
const CLINICAL_BUTTON: &str = r#"[data-testid="clinical-study-commission"]"#;
const HERITAGE: &str = "#heritage-heading";
const AREA: &str = "#area-heading";
const OPENING: &str = "#library-heading";
const SOURCE: &str = "#power-source-heading";
const BATTERY: &str = "#battery-heading";
const BEDS: &str = "#shelter-heading";
const FEEDER: &str = r#"[data-testid="alternate-feeder-toggle"]"#;
const PRIMARY_FEEDER: &str = r#"[data-testid="primary-feeder-toggle"]"#;

/// What the Inspector offered. If the city has changed since, the player reads the new
/// terms first.
#[derive(Default)]
pub struct Offers {
    renewals: Vec<RenewalQuote>,
    /// What overhauling a power station or water plant costs.
    overhaul: Option<f64>,
    /// What renewing a park costs.
    park_renewal: Option<f64>,
    resurfacing: Option<u32>,
    site_order: Option<SiteOrder>,
    equipment: Option<EquipmentReview>,
    rental_covenant: Option<CovenantQuote>,
    rental_covenant_until: Option<u64>,
    assessment_multi: Option<MultiBillQuote>,
    assessment_bill: Option<u64>,
    /// Last rendered patent form; only the selected college needs an update.
    patents: Option<String>,
    clinical: Option<(
        Result<ClinicalQuote, ClinicalRefusal>,
        Option<ClinicalStudy>,
    )>,
    works: Vec<WorkSite>,
    /// When the next road works end that it shows.
    works_end: Option<u64>,
    loans: Vec<LoanOffer>,
    loan_page: usize,
    /// Services that most need renewal, and their cells.
    wanted: Vec<(String, usize)>,
    /// What the player typed for earthworks, and where.
    dig: Option<(Cell, [String; 3])>,
    /// Those on the street, by the keys in the list.
    passersby: Option<Vec<String>>,
}

fn paragraphs(lines: &[String]) -> String {
    let line = |it: &String| format!("<p>{}</p>", escape(it));
    lines.iter().map(line).collect()
}

fn html_of(inspection: &Inspection) -> String {
    let title = escape(&inspection.title);
    format!("<h3>{title}</h3>{}", paragraphs(&inspection.lines))
}

fn closed(name: &str, title: &str) -> String {
    format!(r#"<details data-testid="{name}"><summary>{title}</summary></details>"#)
}

fn testid(element: &Element) -> String {
    element.get_attribute("data-testid").unwrap_or_default()
}

/// Puts new content below the summary, and the focus where it was.
fn refill(details: &Element, html: &str) {
    const CONTROLS: &str = "summary, select, input, button";
    let controls = || page::all_in::<HtmlElement>(details, CONTROLS);
    let active = page::document().active_element();
    let focused = controls()
        .iter()
        .position(|it| active.as_ref() == Some(it.as_ref()));
    let new = page::document().create_element("div");
    let Ok(new) = new else { return };
    new.set_inner_html(html);
    let Some(new) = new.first_element_child() else {
        return;
    };
    while details.child_element_count() > 1
        && let Some(last) = details.last_element_child()
    {
        last.remove();
    }
    if let Some(summary) = new.first_element_child() {
        summary.remove();
    }
    while let Some(first) = new.first_element_child() {
        // Only fails if it had no place to go.
        let _ = details.append_child(&first);
    }
    if let Some(at) = focused.filter(|&at| at > 0)
        && let Some(control) = controls().get(at)
    {
        page::focus_on(control);
    }
}

/// The first that can have the focus gets it.
fn focus_first(selectors: &[&str]) {
    let is_usable = |it: &HtmlElement| !it.has_attribute("disabled");
    let mut found = selectors.iter().filter_map(|it| page::find(it));
    if let Some(element) = found.find(is_usable) {
        page::focus_on(&element);
    }
}

fn focus_inspector() {
    if let Some(inspector) = page::find::<HtmlElement>(INSPECTOR) {
        inspector.set_tab_index(-1);
        page::focus_on(&inspector);
    }
}

fn curb_rule(name: &str) -> Option<CurbRule> {
    match name {
        "none" => Some(CurbRule::None),
        "metered" => Some(CurbRule::Metered),
        "permit" => Some(CurbRule::Permit),
        "no-parking" => Some(CurbRule::NoParking),
        "time-limited" => Some(CurbRule::TimeLimited),
        "loading" => Some(CurbRule::Loading),
        _ => None,
    }
}

impl App {
    fn selected_index(&self) -> Option<usize> {
        self.selected.map(|cell| self.index(cell))
    }

    /// Shows something that has no place on the map.
    pub fn show_inspection(&mut self, inspection: &Inspection) {
        self.offers.passersby = None;
        self.offers.patents = None;
        self.show.track(None);
        page::write_html(INSPECTOR, &html_of(inspection));
    }

    pub fn show_inspector(&mut self) {
        self.show.track(None);
        let dig = self.offers.dig.take();
        self.offers = Offers {
            dig: dig.filter(|it| Some(it.0) == self.selected),
            ..Offers::default()
        };
        let Some(at) = self.selected_index() else {
            page::write_html(INSPECTOR, "Pick Inspect (I), then click a cell.");
            return;
        };
        let inspection = inspect::cell(&self.city, at);
        let mut html = String::new();
        if self.city.roads().cells()[at].is_some() {
            html += r#"<select data-street aria-label="Track walking or cycling journey"><option value="">Track a journey</option></select><p data-street-detail></p>"#;
            self.offers.passersby = Some(Vec::new());
        }
        html += &html_of(&inspection);
        if inspect::has_input_arrivals(&self.city, at) {
            html += &closed("input-arrival-forecast", "Input arrival forecast");
        }
        if self.city.roads().cells()[at].is_some() {
            html += &closed("network-incident-report", "Network incident report");
        }
        html += &self.planning_ruler();
        html += &prism_game::panels::commissioning::site_controls(&self.city, at);
        html += &soil_treatment::controls(&self.city, at);
        self.offers.site_order = self.city.site_order_at(at);
        if let Some(order) = self.offers.site_order {
            html += &prism_game::panels::reconstruction::site_order_form(order);
        }
        self.offers.equipment = self.city.economy().firm_equipment_at(at);
        if let Some(review) = &self.offers.equipment {
            html += &format!("<div data-firm-equipment>{}</div>", equipment::html(review));
        }
        html += &equipment::private_research(&self.city, at);
        let covenant = self.rental_covenant_html(at);
        if !covenant.is_empty() {
            html += &format!("<div data-rental-covenant>{covenant}</div>");
        }
        html += &household::html(&self.city, at);
        html += &land::html(&self.city, at);
        let own = self.city.parcel_at(at).map(|it| it.id.clone());
        html += &controls::parcel_journey(&self.city, at);
        if let Some(own) = &own {
            html += &parcel::utility_corridor(&self.city, at);
            html += &closed("subdivision-survey", "Subdivision survey");
            let own = escape(own);
            html += &format!(r#"<section data-parcel-inspection="{own}" hidden></section>"#);
        }
        if own.is_some() || inspection.kind == "building" {
            html += &closed("development-auction", "Developer competition");
            html += &closed("candidate-crew-fit", "Construction crew fit");
        }
        html += &station_interior::controls(&self.city, at);
        html += &controls::stop_journey(&self.city, at);
        let assessment = self.assessment_html(at);
        if !assessment.is_empty() {
            html += &format!(r#"<div data-assessment-review>{assessment}</div>"#);
        }
        html += &controls::renewals(&self.city, at);
        html += &fleet::size(&self.city, at);
        html += &festival::festival(&self.city, at);
        html += &stadium::tickets(&self.city, at);
        html += &college::courses(&self.city, at);
        html += &college::tuition(&self.city, at);
        html += &college::research(&self.city, at);
        let patents = college::research_patents(&self.city, at);
        if !patents.is_empty() {
            html += &patents;
            self.offers.patents = Some(patents);
        }
        html += &library::hours(&self.city, at);
        html += &shelter::beds(&self.city, at);
        html += &source::form(&self.city, at);
        html += &source::battery_form(&self.city, at);
        html += &public_homes::form(&self.city, at);
        html += &heritage::form(&self.city, at);
        html += &area::rules(&self.city, at);
        let services = self.city.services();
        if let Some(service) = services.at(at).map(|it| &services.list()[it]) {
            if service.definition.department == Department::Healthcare {
                html += &closed("hospital-board", "Hospital bed review");
            }
            if service.definition.kind == ServiceKind::Hospital {
                let quote = self.city.clinical_study_quote(at);
                html += &inspect::clinical_study(&self.city, quote);
                self.offers.clinical = Some((quote, self.city.research().clinical_study()));
            }
            let quotes = [Asset::Building, Asset::Fleet].map(|asset| service.renewal(asset));
            self.offers.renewals = quotes.into_iter().flatten().collect();
        }
        html += &controls::landfill(&self.city, at);
        if self.city.field_services().district_at(at).is_some() {
            html += &closed("service-districts", "Service district comparison");
        }
        html += &controls::resurfacing(&self.city, at);
        if self.city.is_bridge(at) {
            html += &controls::bridge_upkeep(&self.city, at);
        }
        self.offers.resurfacing = self.city.resurfacing(at).map(|it| it.cost);
        html += &self.works_html(at);
        html += &editors::signals(&self.city, at);
        html += &editors::curb(&self.city, at);
        html += &controls::left_turns(&self.city, at);
        html += &controls::through_turns(&self.city, at);
        html += &controls::toll_point_cap(&self.city, at);
        html += &controls::gateway_import_quota(&self.city, at);
        if inspection.kind == "park" {
            html += &park::renewal(&self.city, at);
            let worn = self.city.parks().worn_at(at);
            self.offers.park_renewal = worn.map(|it| it.cost);
        }
        if inspection.kind == "utility" {
            html += &controls::utility_care(&self.city, at);
            let care = self.city.utility_care(at);
            self.offers.overhaul = care.and_then(|it| it.overhaul);
            html += &controls::feeder(&self.city, at);
            html += &controls::primary_feeder(&self.city, at);
        }
        if inspection.kind == "terrain" {
            let draft = self.offers.dig.as_ref().map(|it| &it.1);
            let draft = draft.map_or(["raise", "1", "0"], |it| [&it[0], &it[1], &it[2]]);
            html += &editors::earthworks(&self.city, at, dig_draft(draft));
        }
        if inspection.kind == "building" && self.city.loan_offers_at(at, 0).count > 0 {
            html += &closed("mortgage-refinance", "Mortgage refinance");
        }
        page::write_html(INSPECTOR, &html);
        self.show_parcel();
        self.show_passersby();
    }

    /// The parcel, while the map shows how land is divided.
    pub fn show_parcel(&self) {
        let Some(host) = page::find::<HtmlElement>("[data-parcel-inspection]") else {
            return;
        };
        let cell = self.selected_index().filter(|_| self.fabric.is_some());
        let html = cell.and_then(|cell| parcel::html(&self.city, cell));
        host.set_hidden(html.is_none());
        host.set_inner_html(&html.unwrap_or_default());
    }

    fn works_html(&mut self, at: usize) -> String {
        self.offers.works = self.city.work_sites(at);
        let html = controls::road_works(&self.city, at);
        let is_working = self.offers.works.iter().any(|it| it.end_tick.is_some());
        let is_short = html.contains("Supply shock");
        self.offers.works_end = if is_working || is_short {
            self.city.next_works_end()
        } else {
            None
        };
        html
    }

    /// Shows the road works anew, and leaves the rest of the Inspector alone.
    fn show_works(&mut self) {
        let Some(at) = self.selected_index() else {
            return;
        };
        let old = page::find::<Element>(WORKS);
        let html = self.works_html(at);
        let Some(old) = old else { return };
        let duration = page::value(&format!("{WORKS} select"));
        let active = page::document().active_element();
        let street = active.filter(|it| old.contains(Some(it)));
        let was_complete = street
            .as_ref()
            .is_some_and(|it| it.has_attribute("data-construction-closure-segment"));
        let street = street.and_then(|it| {
            it.get_attribute("data-work-zone-segment")
                .or_else(|| it.get_attribute("data-construction-closure-segment"))
        });
        old.set_outer_html(&html);
        page::set_value(&format!("{WORKS} select"), &duration);
        let Some(street) = street else { return };
        // A refused full closure keeps its own button focused; a successful one
        // replaces that button with the existing clear control.
        for attribute in if was_complete {
            [
                "data-construction-closure-segment",
                "data-work-zone-segment",
            ]
        } else {
            [
                "data-work-zone-segment",
                "data-construction-closure-segment",
            ]
        } {
            let button = page::all::<HtmlElement>(&format!("[{attribute}]"))
                .into_iter()
                .find(|it| it.get_attribute(attribute).as_deref() == Some(street.as_str()));
            if let Some(button) = button {
                page::focus_on(&button);
                break;
            }
        }
    }

    /// Refresh only the selected factory's displayed terms, once per panel round.
    pub fn follow_equipment(&mut self) {
        if self.offers.equipment.is_none() {
            return;
        }
        let review = self
            .selected_index()
            .and_then(|at| self.city.economy().firm_equipment_at(at));
        if self.offers.equipment == review {
            return;
        }
        self.offers.equipment = review;
        let Some(host) = page::find::<Element>(EQUIPMENT) else {
            return;
        };
        let has_focus = page::document()
            .active_element()
            .is_some_and(|it| host.contains(Some(&it)));
        let html = self
            .offers
            .equipment
            .as_ref()
            .map(equipment::html)
            .unwrap_or_default();
        host.set_inner_html(&html);
        if has_focus {
            if html.is_empty() {
                focus_inspector();
            } else {
                focus_first(&["#firm-equipment-heading"]);
            }
        }
    }

    fn assessment_html(&mut self, at: usize) -> String {
        self.offers.assessment_multi = self.city.multi_bill_assessment_quote(at).ok();
        self.offers.assessment_bill = self.city.granted_assessment(at).map(|it| it.bill_tick);
        controls::assessment(&self.city, at)
    }

    /// Only an approved assessment's next actual bill changes this open region.
    pub fn follow_assessment(&mut self) {
        if !self
            .offers
            .assessment_bill
            .is_some_and(|bill| self.city.tick >= bill)
        {
            return;
        }
        let Some(at) = self.selected_index() else {
            return;
        };
        let html = self.assessment_html(at);
        if let Some(host) = page::find::<Element>("[data-assessment-review]") {
            let focused = page::document()
                .active_element()
                .is_some_and(|it| host.contains(Some(&it)));
            host.set_inner_html(&html);
            if focused {
                if html.is_empty() {
                    focus_inspector();
                } else {
                    focus_first(&["#assessment-heading"]);
                }
            }
        }
    }

    fn rental_covenant_html(&mut self, at: usize) -> String {
        self.offers.rental_covenant = None;
        self.offers.rental_covenant_until = None;
        if let Some(terms) = self.city.rent_covenant_at(at) {
            self.offers.rental_covenant_until = Some(terms.expires_at());
            return rental_covenant::active(terms);
        }
        if let Ok(quote) = self.city.rent_covenant_quote(at) {
            self.offers.rental_covenant = Some(quote);
            return rental_covenant::offer(quote);
        }
        String::new()
    }

    /// A completed covenant offers renewal at the next Inspector panel round.
    pub fn follow_rental_covenant(&mut self) {
        if self.offers.rental_covenant_until.is_none() {
            return;
        }
        let Some(at) = self.selected_index() else {
            return;
        };
        if self.city.rent_covenant_at(at).is_some() {
            return;
        }
        let html = self.rental_covenant_html(at);
        if let Some(host) = page::find::<Element>("[data-rental-covenant]") {
            let focused = page::document()
                .active_element()
                .is_some_and(|it| host.contains(Some(&it)));
            host.set_inner_html(&html);
            if focused {
                if html.is_empty() {
                    focus_inspector();
                } else {
                    focus_first(&["#rental-covenant-heading"]);
                }
            }
        }
    }

    /// Refresh just the selected college's patent quote and register on a round or edit.
    /// Leave course, tuition and research-effort selectors (including their focus) alone.
    pub fn follow_patents(&mut self) {
        if self.offers.patents.is_none() {
            return;
        }
        let Some(host) = page::find::<Element>(PATENT_FORM) else {
            self.offers.patents = None;
            return;
        };
        let html = self
            .selected_index()
            .map_or_else(String::new, |at| college::research_patents(&self.city, at));
        if self.offers.patents.as_ref() == Some(&html) {
            return;
        }
        let focused = page::document()
            .active_element()
            .filter(|it| host.contains(Some(it)));
        let on_button = focused
            .as_ref()
            .is_some_and(|it| testid(it) == "research-file-patent");
        let has_patents = !html.is_empty();
        host.set_outer_html(&html);
        self.offers.patents = has_patents.then_some(html);
        if focused.is_some() {
            if !has_patents {
                focus_inspector();
            } else {
                let button = on_button
                    .then(|| page::find::<HtmlElement>(PATENT_BUTTON))
                    .flatten();
                if let Some(target) = button.or_else(|| page::find::<HtmlElement>(PATENTS)) {
                    page::focus_quietly(&target);
                }
            }
        }
    }

    /// Only the selected hospital's offer is read on a panel round or paused edit.
    /// A stable quote and history require no DOM replacement.
    pub fn follow_clinical_study(&mut self) {
        let Some(previous) = self.offers.clinical else {
            return;
        };
        let Some(at) = self.selected_index() else {
            return;
        };
        let current = (
            self.city.clinical_study_quote(at),
            self.city.research().clinical_study(),
        );
        if previous == current {
            return;
        }
        let Some(host) = page::find::<Element>(CLINICAL_FORM) else {
            self.offers.clinical = None;
            return;
        };
        let focused = page::document()
            .active_element()
            .filter(|it| host.contains(Some(it)));
        let on_button = focused
            .as_ref()
            .is_some_and(|it| testid(it) == "clinical-study-commission");
        let html = inspect::clinical_study(&self.city, current.0);
        let exists = !html.is_empty();
        host.set_outer_html(&html);
        self.offers.clinical = exists.then_some(current);
        if focused.is_some() {
            if !exists {
                focus_inspector();
            } else {
                let button = on_button
                    .then(|| page::find::<HtmlElement>(CLINICAL_BUTTON))
                    .flatten();
                if let Some(target) = button.or_else(|| page::find::<HtmlElement>(CLINICAL)) {
                    page::focus_quietly(&target);
                }
            }
        }
    }

    pub fn follow_works(&mut self) {
        if self.offers.works_end.is_some_and(|it| self.city.tick >= it) {
            self.show_works();
        }
    }

    /// Those who walk or cycle along the street that the player looks at.
    pub fn show_passersby(&mut self) {
        let Some(at) = self.selected_index() else {
            return;
        };
        let Some(known) = &mut self.offers.passersby else {
            return;
        };
        let Some(list) = page::find::<HtmlSelectElement>(STREET) else {
            return;
        };
        let found = streets::passersby(&self.city, self.show.travelers(), at);
        let keys: Vec<_> = found.iter().map(streets::Passerby::key).collect();
        let current = list.value();
        if *known != keys {
            let option = |it: &streets::Passerby| {
                let (key, label) = (escape(&it.key()), escape(&it.label));
                format!(r#"<option value="{key}">{label}</option>"#)
            };
            let options: String = found.iter().map(option).collect();
            list.set_inner_html(&format!(
                r#"<option value="">Track a journey</option>{options}"#
            ));
            let is_there = keys.contains(&current);
            list.set_value(if is_there { &current } else { "" });
            if !is_there && !current.is_empty() {
                self.show.track(None);
            }
            *known = keys;
        }
        if list.disabled() != found.is_empty() {
            list.set_disabled(found.is_empty());
        }
        let chosen = list.value();
        let detail = match found.iter().find(|it| it.key() == chosen) {
            Some(passerby) => passerby.detail.clone(),
            None if found.is_empty() => "No live walking or cycling trips here.".to_owned(),
            None => format!("{} live journeys use this street.", found.len()),
        };
        page::write(STREET_DETAIL, &detail);
    }

    /// Follows someone on the map.
    pub fn follow(&mut self, key: &str) {
        page::set_value(STREET, key);
        self.show.track(streets::party_of(key));
        self.show_passersby();
    }

    fn after_edit(&mut self, result: Result<String, String>, focus: &[&str]) {
        self.edited();
        self.tell(result);
        self.show_inspector();
        self.show_panel();
        focus_first(focus);
    }

    fn approve_assessment_term(&mut self, at: usize) {
        let Some(quote) = self.offers.assessment_multi else {
            return;
        };
        let Ok(bills) = page::value("#assessment-term").parse::<u8>() else {
            return;
        };
        let result = self
            .city
            .review_assessment_multiple(at, quote.identity, quote.discount_percent, quote.bill_tick, bills)
            .map(|terms| format!("Assessment corrected by {}% for {} bills, through tick {}.", terms.discount_percent, terms.bills_remaining, terms.last_bill_tick))
            .map_err(|reason| match reason {
                AssessmentRefusal::AlreadyGranted => "This property already has an approved assessment appeal.",
                AssessmentRefusal::InvalidTerm => "Choose two or three consecutive bills.",
                AssessmentRefusal::CalendarEnded => "The selected term does not fit the billing calendar.",
                AssessmentRefusal::NotSevere => "Only surveyed condition of 50% or less qualifies for an extended term.",
                AssessmentRefusal::NotTaxable | AssessmentRefusal::NoSurvey | AssessmentRefusal::NoGrounds | AssessmentRefusal::TermsChanged => "The property or its quoted assessment changed. Check the current assessment before approving.",
            }.to_owned());
        if result.is_ok() {
            self.after_edit(result, &["#assessment-heading"]);
        } else {
            self.tell(result);
            self.show_inspector();
            focus_first(&["#assessment-heading"]);
        }
    }

    fn relocate_corridor(&mut self, at: usize, button: &Element) {
        const TARGET: &str = r#"[data-testid="utility-corridor-relocation-target"]"#;
        let Some(source) = button.get_attribute("data-parcel") else {
            return;
        };
        let selected = page::value(TARGET);
        let Some((target, parcel)) = selected.split_once(':') else {
            self.tell(Err("Choose a replacement municipal parcel.".to_owned()));
            focus_first(&[TARGET]);
            return;
        };
        let Ok(target) = target.parse::<usize>() else {
            self.tell(Err(
                "The replacement parcel is no longer available.".to_owned()
            ));
            focus_first(&[TARGET]);
            return;
        };
        let result = self
            .city
            .relocate_utility_corridor(at, &source, target, parcel)
            .map(|()| {
                "Municipal utility corridor relocated. The replacement remains reserved.".to_owned()
            })
            .map_err(|reason| parcel::corridor_refusal(reason).to_owned());
        let focus = ["#utility-corridor-heading"];
        if result.is_ok() {
            self.after_edit(result, &focus);
        } else {
            self.tell(result);
            self.show_inspector();
            focus_first(&focus);
        }
    }

    fn treat_soil(&mut self, at: usize, button: &Element) {
        let Some(expected) = button
            .get_attribute("data-before")
            .and_then(|value| value.parse::<f64>().ok())
        else {
            return;
        };
        let result = self
            .city
            .treat_soil(at, expected)
            .map(|quote| {
                format!(
                    "Municipal treatment removed {} percentage points of dirt.",
                    prism_game::numbers::fixed(quote.removed * 100.0, 1)
                )
            })
            .map_err(|reason| soil_treatment::refused(reason).to_owned());
        let focus = &["#soil-treatment-heading"];
        if result.is_ok() {
            self.after_edit(result, focus);
            if self.city.soil().at(at) == 0.0 {
                focus_inspector();
            }
        } else {
            self.tell(result);
            self.show_inspector();
            focus_first(focus);
        }
    }

    fn set_toll_point_maximum(&mut self, at: usize, clear: bool) {
        let cap = if clear {
            None
        } else {
            let Ok(cents) = page::value("#toll-point-max-cents").parse::<u32>() else {
                self.tell(Err("Enter a whole number of cents from 0 to 4000."));
                return;
            };
            Some(cents)
        };
        // No journal entry or undo step for an identical value.
        if self.city.tolls().is_at(at) && self.city.tolls().point_cap(at) == cap {
            return;
        }
        let result = self
            .city
            .set_toll_point_cap(at, cap)
            .map(|()| {
                cap.map_or_else(
                    || "Toll point maximum removed.".to_owned(),
                    |cents| {
                        format!(
                            "Maximum toll {} applied.",
                            prism_game::alerts::toll(f64::from(cents) / 100.0)
                        )
                    },
                )
            })
            .map_err(|reason| {
                match reason {
                    prism_city::tolls::TollCapRefusal::NoPoint => {
                        "There is no toll point here anymore."
                    }
                    prism_city::tolls::TollCapRefusal::AboveMaximum => {
                        "Enter a whole number of cents from 0 to 4000."
                    }
                }
                .to_owned()
            });
        if result.is_ok() {
            self.after_edit(result, &["#toll-point-max-cents"]);
        } else {
            self.tell(result);
        }
    }

    fn set_site_commissioning(&mut self, at: usize, button: &Element) {
        let Some(identity) = button
            .get_attribute("data-identity")
            .and_then(|v| v.parse().ok())
        else {
            return;
        };
        let Some(required) = button
            .get_attribute("data-required")
            .and_then(|v| v.parse::<bool>().ok())
        else {
            return;
        };
        let result = self
            .city
            .set_site_commissioning(at, identity, required)
            .map(|()| {
                if required {
                    "Commissioning hold required."
                } else {
                    "Commissioning cleared; site may open on the next tick."
                }
                .to_owned()
            });
        let focus = &["#site-commissioning-heading"];
        if result.is_ok() {
            self.after_edit(result, focus);
        } else {
            self.tell(result);
            self.show_inspector();
            focus_first(focus);
        }
    }

    fn set_gateway_import_quota(&mut self, at: usize) {
        let value = page::value("#gateway-import-quota");
        let units = if value == "legacy" {
            None
        } else {
            let Ok(units) = value.parse::<u32>() else {
                self.tell(Err("Choose a gateway quota."));
                return;
            };
            Some(units)
        };
        if self.city.economy().gateway_import_quota(at) == Some(units) {
            return;
        }
        let result = self
            .city
            .set_gateway_import_quota(at, units)
            .map(|()| "Gateway import quota updated.".to_owned())
            .map_err(|reason| match reason {
                prism_city::economy::GatewayQuotaRefusal::NoGateway => {
                    "There is no gateway here anymore.".to_owned()
                }
                prism_city::economy::GatewayQuotaRefusal::InvalidQuota => {
                    "Choose Legacy, 0, 15, 30 or 60.".to_owned()
                }
            });
        if result.is_ok() {
            self.after_edit(result, &["#gateway-import-quota"]);
        } else {
            self.tell(result);
        }
    }

    fn commission_private_research(&mut self, at: usize, button: &Element) {
        use prism_city::research::PrivateResearchRefusal;
        let parse = |name: &str| button.get_attribute(name);
        let expected = parse("data-firm")
            .zip(parse("data-staff").and_then(|value| value.parse::<u32>().ok()))
            .zip(parse("data-fee").and_then(|value| value.parse::<i64>().ok()))
            .zip(parse("data-gain").and_then(|value| value.parse::<f64>().ok()));
        let Some((((firm, staff), fee), gain)) = expected else {
            return;
        };
        let result = self.city.private_research_quote(at).and_then(|quote| {
            if quote.firm_id != firm
                || quote.staff != staff
                || quote.fee_cents != fee
                || quote.gain != gain
            {
                return Err(PrivateResearchRefusal::ChangedQuote);
            }
            self.city.commission_private_research(at, &firm, staff, fee)
        });
        let result = result
            .map(|_| "Private research sponsored from the firm's cash.".to_owned())
            .map_err(|reason| equipment::private_research_refused(reason).to_owned());
        self.after_edit(result, &["#private-research-heading"]);
    }

    fn infrastructure_inspector_click(&mut self, at: usize, name: &str, button: &Element) -> bool {
        match name {
            "site-commissioning-toggle" => self.set_site_commissioning(at, button),
            "resurface-bridge-span" => self.resurface_bridge_span(at, button),

            "apply-gateway-import-quota" => self.set_gateway_import_quota(at),
            "apply-toll-point-cap" => self.set_toll_point_maximum(at, false),
            "clear-toll-point-cap" => self.set_toll_point_maximum(at, true),
            "relocate-utility-corridor" => self.relocate_corridor(at, button),
            "treat-soil" => self.treat_soil(at, button),
            "primary-feeder-toggle" => self.switch_primary_feeder(at),
            "private-research-contract" => self.commission_private_research(at, button),
            _ => return false,
        }
        true
    }

    /// Whether a click in the Inspector was for something that is done here.
    pub fn inspector_click(&mut self, button: &Element) {
        let Some(at) = self.selected_index() else {
            return;
        };
        let action = button.get_attribute("data-action").unwrap_or_default();
        let name = testid(button);
        if self.infrastructure_inspector_click(at, &name, button) {
            return;
        }
        if name == "reserve-utility-corridor" || name == "release-utility-corridor" {
            let Some(expected) = button.get_attribute("data-parcel") else {
                return;
            };
            let result = if name == "reserve-utility-corridor" {
                self.city
                    .reserve_utility_corridor(at, &expected)
                    .map(|()| "Municipal utility corridor reserved.".to_owned())
            } else {
                self.city
                    .release_utility_corridor(at, &expected)
                    .map(|()| "Municipal utility corridor released.".to_owned())
            }
            .map_err(|reason| parcel::corridor_refusal(reason).to_owned());
            let focus = &["#utility-corridor-heading"];
            if result.is_ok() {
                self.after_edit(result, focus);
            } else {
                self.tell(result);
                self.show_inspector();
                focus_first(focus);
            }
        } else if name == "review-assessment" {
            let result = self.city.review_assessment(at).map(|q| format!("Assessment corrected by {}% for the bill at tick {}.",q.discount_percent,q.bill_tick))
                .map_err(|_| "The property no longer qualifies for this appeal. Check the current assessment.".to_owned());
            if result.is_ok() {
                self.after_edit(result, &["#assessment-heading"]);
            } else {
                self.tell(result);
                self.show_inspector();
                focus_first(&["#assessment-heading"]);
            }
        } else if name == "review-assessment-multiple" {
            self.approve_assessment_term(at);
        } else if name.starts_with("service-renewal-") {
            self.renew(&name);
        } else if name == "firm-equipment-purchase" {
            let Some(EquipmentReview::Purchase(quote)) = &self.offers.equipment else {
                return;
            };
            let result = self
                .city
                .buy_firm_equipment(at, &quote.firm_id, quote.price_cents, quote.reserve_cents)
                .map(|()| "Equipment purchased from the firm's cash.".to_owned())
                .map_err(|reason| equipment::refused(reason).to_owned());
            let focus = &["#firm-equipment-heading"];
            if result.is_ok() {
                self.after_edit(result, focus);
            } else {
                self.tell(result);
                self.show_inspector();
                focus_first(focus);
            }
        } else if name == "apply-rental-covenant" {
            let Some(quote) = self.offers.rental_covenant else {
                return;
            };
            let Ok(months) = page::value("#rental-covenant-term").parse::<u8>() else {
                return;
            };
            let result = self
                .city
                .apply_rent_covenant(
                    at,
                    quote.identity,
                    quote.gross_cents,
                    quote.first_bill,
                    months,
                )
                .map(|()| "Municipal rental covenant applied.".to_owned())
                .map_err(|reason| rental_covenant::refused(reason).to_owned());
            let focus = &["#rental-covenant-heading"];
            if result.is_ok() {
                self.after_edit(result, focus);
            } else {
                self.tell(result);
                self.show_inspector();
                focus_first(focus);
            }
        } else if name == "rebuild-site-order" {
            if let Some(offer) = self.offers.site_order {
                let added = !offer.approved;
                if self
                    .city
                    .set_site_order(at, offer.identity, offer.price, added)
                    .is_some()
                {
                    self.edited();
                    self.tell(Ok::<_, String>(
                        if added {
                            "Change order approved. No charge until the extra work is performed."
                        } else {
                            "Change order withdrawn. No extra work will be billed for this order."
                        }
                        .to_owned(),
                    ));
                } else {
                    self.tell(Err(
                        "The work or its price changed. Review the latest site quote.",
                    ));
                }
                self.show_inspector();
                self.show_panel();
                focus_first(&[r#"[data-testid="rebuild-site-order"]"#, INSPECTOR]);
            }
        } else if name == "decommission-landfill" {
            self.close_landfill(at);
        } else if name == "resurface-road" {
            self.resurface(at);
        } else if name == "utility-rush" {
            let result = self.city.rush_repair(at);
            self.after_edit(controls::cared("Crew hired", result), &[CARE]);
        } else if name == "utility-overhaul" {
            let Some(price) = self.offers.overhaul else {
                return;
            };
            let result = self.city.overhaul_utility(at, price);
            self.after_edit(controls::cared("Overhauled", result), &[CARE]);
        } else if name == "park-renew" {
            let Some(price) = self.offers.park_renewal else {
                return;
            };
            let result = self.city.renew_park(at, price);
            self.after_edit(controls::cared("Park renewed", result), &[PARK_CARE]);
        } else if name == "festival-plan" {
            let chosen = |name: &str| page::value(&format!(r#"[data-testid="{name}"]"#));
            let date = chosen("festival-date").parse();
            let price = chosen("festival-price").parse();
            let (Ok(date), Ok(price)) = (date, price) else {
                return;
            };
            let result = self.city.plan_festival(at, date, price);
            self.after_edit(festival::planned(result), &[FESTIVAL]);
        } else if name == "stadium-set-price" {
            let price = page::value(r#"[data-testid="stadium-price"]"#);
            let Ok(price) = price.parse() else { return };
            let result = self.city.set_match_price(price);
            self.after_edit(stadium::priced(price, result), &[TICKETS]);
        } else if name == "college-set-courses" {
            let course = college::course(&page::value(r#"[data-testid="college-course"]"#));
            let places = page::value(r#"[data-testid="college-places"]"#).parse();
            let (Some(course), Ok(places)) = (course, places) else {
                return;
            };
            let result = self.city.plan_courses(course, places);
            self.after_edit(college::planned(course, places, result), &[COURSES]);
        } else if name == "tuition-set" {
            let fee = page::value(r#"[data-testid="tuition-fee"]"#).parse();
            let Ok(fee) = fee else { return };
            let result = self.city.set_tuition(fee);
            self.after_edit(college::asked(fee, result), &[TUITION]);
        } else if name == "clinical-study-commission" {
            let Some((Ok(quote), _)) = self.offers.clinical else {
                return;
            };
            let current = self.city.clinical_study_quote(at);
            let result = if current == Ok(quote) {
                self.city.commission_clinical_study(at, quote.cases)
            } else {
                Err(ClinicalRefusal::ChangedQuote)
            };
            self.after_edit(inspect::clinical_study_completed(result), &[CLINICAL]);
        } else if name == "research-file-patent" {
            let label = button.get_attribute("data-patent").unwrap_or_default();
            let Some(stage) = college::patent_stage(&label) else {
                return;
            };
            let result = self.city.file_research_patent(stage);
            self.after_edit(college::patent_filed(stage, result), &[PATENTS]);
        } else if name == "research-fund" {
            let effort = college::effort(&page::value(r#"[data-testid="research-effort"]"#));
            let Some(effort) = effort else { return };
            let result = self.city.fund_research(effort);
            self.after_edit(college::funded(effort, result), &[RESEARCH]);
        } else if name == "area-set-rules" {
            let fields = [
                "area-taxes",
                "area-funding",
                "area-limit",
                "area-code",
                "area-traffic",
                "area-detail-level",
                "area-school-enrollment",
            ];
            let [taxes, funding, limit, code, traffic, detail, schools] =
                fields.map(|it| page::value(&format!(r#"[data-testid="{it}"]"#)));
            let rules =
                area::choice([&taxes, &funding, &limit, &code, &traffic, &detail, &schools]);
            let (Some(rules), Some(number)) = (rules, self.city.areas().at(at)) else {
                return;
            };
            let result = self.city.set_area_rules(number, rules);
            self.after_edit(area::changed(number, result), &[AREA]);
        } else if name == "area-policy" {
            let id = button.get_attribute("data-policy").unwrap_or_default();
            let rules = area::policy(&self.city, &id);
            let (Some(rules), Some(number)) = (rules, self.city.areas().at(at)) else {
                return;
            };
            let result = self.city.set_area_rules(number, rules);
            self.after_edit(area::changed(number, result), &[AREA]);
        } else if name == "area-remove" {
            let Some(number) = self.city.areas().at(at) else {
                return;
            };
            let result = self.city.remove_area(number);
            self.after_edit(area::removed(number, result), &[AREA]);
        } else if name == "library-set-hours" {
            let hours = library::choice(&page::value(r#"[data-testid="library-hours"]"#));
            let Some(hours) = hours else { return };
            let result = self.city.set_library_hours(at, hours);
            self.after_edit(library::opened(hours, result), &[OPENING]);
        } else if name == "fleet-set-size" {
            let vehicles = page::value(r#"[data-testid="fleet-size"]"#).parse();
            let Ok(vehicles) = vehicles else { return };
            let result = self.city.set_fleet(at, vehicles);
            self.after_edit(fleet::changed(&self.city, at, result), &[FLEET]);
        } else if name == "shelter-set-beds" {
            let beds = page::value(r#"[data-testid="shelter-beds"]"#).parse();
            let Ok(beds) = beds else { return };
            let result = self.city.set_shelter_beds(at, beds);
            self.after_edit(shelter::changed(beds, result), &[BEDS]);
        } else if name == "power-source-build" {
            let source = source::choice(&page::value(r#"[data-testid="power-source-select"]"#));
            let Some(source) = source else { return };
            let result = self.city.change_source(at, source);
            self.after_edit(source::rebuilt(source, result), &[SOURCE]);
        } else if name == "battery-build" {
            let result = self.city.add_battery(at);
            self.after_edit(source::stored(result), &[BATTERY]);
        } else if name == "heritage-protect" {
            let result = self.city.protect(at);
            self.after_edit(heritage::protected(result), &[HERITAGE]);
        } else if name == "heritage-end" {
            let result = self.city.end_protection(at);
            let text = heritage::ended(&self.city, result);
            self.after_edit(text, &[HERITAGE]);
        } else if name == "public-homes-build" {
            let kind = page::value(r#"[data-testid="public-homes-kind"]"#);
            let result = self.city.build_public_homes(at, &kind);
            self.after_edit(public_homes::built(result), &[]);
        } else if name == "alternate-feeder-toggle" {
            self.switch_feeder(at);
        } else if action == "apply-signal-timing" {
            let fields = SIGNAL_FIELDS
                .map(|(field, _)| page::value(&format!(r#"[data-signal-timing-field="{field}"]"#)));
            let result = editors::signal_timing(&fields).and_then(|timing| {
                let set = self.city.set_signal_timing(at, Some(timing));
                set.map_err(|it| editors::signal_refusal(it).to_owned())
            });
            self.after_edit(result.map(|()| "Signal timing applied.".to_owned()), &[]);
        } else if action == "reset-signal-timing" {
            let set = self.city.set_signal_timing(at, None);
            let set = set.map_err(|it| editors::signal_refusal(it).to_owned());
            let done = |()| "Signal timing reset to default.".to_owned();
            self.after_edit(set.map(done), &[]);
        } else if action == "apply-curb-regulation" {
            let rule = page::value(r#"[data-curb-regulation-field="regulation"]"#);
            self.set_curb(at, curb_rule(&rule), "Curb regulation applied.");
        } else if action == "reset-curb-regulation" {
            self.set_curb(at, None, "Curb regulation reset to default.");
        } else if let Some(works) = page::closest::<Element>(button, WORKS) {
            self.works_click(at, &works, button);
        } else if let Some(districts) = page::closest::<HtmlDetailsElement>(button, DISTRICTS) {
            self.districts_click(&districts, button);
        } else if page::closest::<Element>(button, LOANS).is_some() {
            self.loans_click(at, button);
        } else if name == "station-interior-action" {
            self.edit_station_interior(at, &action);
        } else if action == "sample-terminal-capacity" {
            if let Some((&stop, _)) = self
                .city
                .transit()
                .stops()
                .iter()
                .find(|(_, s)| s.cell == at)
            {
                let rows = inspect::transit::terminal_capacity(&self.city, stop);
                page::write_html(
                    r#"[data-testid="terminal-capacity-result"]"#,
                    &paragraphs(&rows),
                );
            }
        } else if page::closest::<Element>(button, "form").is_some()
            && button.get_attribute("type").as_deref() == Some("button")
        {
            let stops = self.city.transit().stops();
            let own = stops.iter().find(|(_, stop)| stop.cell == at);
            if let Some((&own, _)) = own {
                let lines = paragraphs(&transfers(&self.city, own));
                page::write_html(r#"[data-testid="intermodal-transfer-result"]"#, &lines);
            }
        }
    }

    fn edit_station_interior(&mut self, at: usize, action: &str) {
        let Some((stop, _)) = station_interior::at(&self.city, at) else {
            return;
        };
        let Some(edit) = station_interior::action(action) else {
            return;
        };
        let result = self.city.set_station_interior(stop, edit);
        let feedback = station_interior::feedback(edit, result);
        let button = r#"[data-testid="station-interior-action"]"#;
        if feedback.is_ok() {
            self.after_edit(feedback, &[button]);
        } else {
            self.tell(feedback);
            self.show_inspector();
            focus_first(&[button]);
        }
    }

    fn renew(&mut self, name: &str) {
        let asset = if name.ends_with("building") {
            Asset::Building
        } else {
            Asset::Fleet
        };
        let quote = self.offers.renewals.iter().find(|it| it.asset == asset);
        let Some(quote) = quote else { return };
        let result = controls::renewed(asset, self.city.renew_service(quote));
        let button = format!(r#"[data-testid="{name}"]"#);
        self.after_edit(result, &[&button, "#facility-renewal-heading"]);
    }

    fn close_landfill(&mut self, at: usize) {
        let services = self.city.services();
        let site = services.at(at).map(|it| &services.list()[it]);
        let landfill = ServiceKind::Landfill.definition();
        let Some(site) = site.filter(|it| it.definition == landfill) else {
            return;
        };
        let name = site.id.clone();
        let result = self.city.close_landfill(&name);
        let result = result.map_err(|it| controls::closing_refusal(it).to_owned());
        let done = |()| "Empty landfill decommissioned.".to_owned();
        self.after_edit(result.map(done), &[]);
        focus_inspector();
    }

    fn resurface_bridge_span(&mut self, at: usize, button: &Element) {
        use prism_city::pavement::BridgeUpkeepRefusal;
        let Some(quote) = button.get_attribute("data-quote") else {
            return;
        };
        let result = self
            .city
            .resurface_bridge(at, &quote)
            .map(|cost| {
                format!(
                    "Bridge span resurfaced for {}.",
                    controls::short_dollars(cost.into())
                )
            })
            .map_err(|reason| {
                match reason {
                    BridgeUpkeepRefusal::NotBridge => "This is no longer a bridge.",
                    BridgeUpkeepRefusal::NoLinks => "The bridge has no connected pavement links.",
                    BridgeUpkeepRefusal::TooLarge => "Bridge span exceeds 32 deck cells.",
                    BridgeUpkeepRefusal::NotWorn => "The bridge span is already pristine.",
                    BridgeUpkeepRefusal::QuoteChanged => {
                        "The bridge span or pavement condition changed. Review the new quote."
                    }
                    BridgeUpkeepRefusal::InsufficientFunds => {
                        "The city cannot pay for bridge resurfacing."
                    }
                }
                .to_owned()
            });
        let focus = &["#bridge-upkeep-heading"];
        if result.is_ok() {
            self.after_edit(result, focus);
        } else {
            self.tell(result);
            self.show_inspector();
            focus_first(focus);
        }
    }

    fn resurface(&mut self, at: usize) {
        let cost = self.city.resurfacing(at).map(|it| it.cost);
        if cost != self.offers.resurfacing {
            let text = "Road maintenance price changed. Review the new quote.";
            self.after_edit(Err(text.to_owned()), &[]);
            return;
        }
        let refusal = |it: ResurfaceRefusal| controls::resurfacing_refusal(it).to_owned();
        let result = self.city.resurface(at).map_err(refusal);
        let done = |cost: u32| {
            let cost = controls::short_dollars(cost.into());
            format!("Pavement resurfaced for {cost}.")
        };
        self.after_edit(result.map(done), &[]);
    }

    fn switch_feeder(&mut self, at: usize) {
        let Some((is_isolated, _)) = self.city.feeder(at) else {
            return;
        };
        if self.city.isolate_station(at, !is_isolated).is_err() {
            self.say("Feeder switch rejected.", Mood::Bad);
            return;
        }
        let text = "Feeder setting changed. Supply updates on the next utility pass.";
        self.after_edit(Ok(text.to_owned()), &[FEEDER]);
    }

    fn switch_primary_feeder(&mut self, at: usize) {
        let Some((isolated, _)) = self.city.primary_feeder(at) else {
            return;
        };
        if self.city.isolate_primary_station(at, !isolated).is_err() {
            self.say("Primary feeder switch rejected.", Mood::Bad);
            return;
        }
        let text = "Primary feeder setting changed. Supply updates on the next utility pass.";
        self.after_edit(Ok(text.to_owned()), &[PRIMARY_FEEDER]);
    }

    fn set_curb(&mut self, at: usize, rule: Option<CurbRule>, done: &str) {
        let result = self.city.set_curb_rule(at, rule);
        let result = result.map_err(|it| controls::curb_refusal(it).to_owned());
        self.after_edit(result.map(|()| done.to_owned()), &[]);
    }

    fn works_click(&mut self, at: usize, works: &Element, button: &Element) {
        let row = button.parent_element();
        let rows = page::all_in::<Element>(works, "div");
        let position = rows.iter().position(|it| Some(it) == row.as_ref());
        let Some(site) = position.and_then(|it| self.offers.works.get(it)) else {
            return;
        };
        let cells = [at, self.index((site.x, site.y))];
        let complete = button.has_attribute("data-construction-closure-segment");
        if !complete && !button.has_attribute("data-work-zone-segment") {
            let status = row.and_then(|it| page::find_in::<Element>(&it, r#"[role="status"]"#));
            if let Some(status) = status {
                page::write_to(&status, &controls::closure(&self.city, cells));
            }
            return;
        }
        let is_start = site.end_tick.is_none();
        let duration = page::value(&format!("{WORKS} select"));
        let duration = duration.parse().ok().filter(|_| is_start);
        let result = if complete {
            match duration {
                Some(ticks) => self.city.start_construction_closure(cells, ticks),
                None => Err(prism_city::obstructions::WorksRefusal::Duration),
            }
        } else {
            self.city.set_road_works(cells, duration)
        };
        let done = if complete {
            "Complete construction closure started."
        } else if is_start {
            "Temporary work zone started."
        } else {
            "Temporary work zone cleared."
        };
        if result.is_ok() {
            self.edited();
        }
        self.tell(
            result
                .map(|()| done.to_owned())
                .map_err(controls::works_refusal),
        );
        self.show_works();
    }

    /// Fills a part of the Inspector that the player just opened.
    pub fn inspector_opened(&mut self, details: &HtmlDetailsElement) {
        let Some(at) = self.selected_index() else {
            return;
        };
        if details.matches(AUCTION) == Ok(true) {
            let own = self.city.parcel_at(at).map(|it| it.id.as_str());
            refill(details, &property::auction(&self.city, at, own));
        } else if details.matches(INCIDENT_REPORT) == Ok(true) {
            refill(details, &inspect::incidents::network_html(&self.city));
        } else if details.matches(INPUT_ARRIVAL) == Ok(true) {
            refill(details, &inspect::input_arrival_html(&self.city, at));
        } else if details.matches(CREW_FIT) == Ok(true) {
            let own = self.city.parcel_at(at).map(|it| it.id.as_str());
            refill(details, &property::crew_fit(&self.city, at, own));
        } else if details.matches(SUBDIVISION) == Ok(true) {
            refill(details, &parcel::subdivision(&self.city, at));
        } else if details.matches(LOANS) == Ok(true) {
            self.show_loans(at, details, self.offers.loan_page);
        } else if details.matches(HOSPITAL_BOARD) == Ok(true) {
            if let Some(html) = inspect::hospital_board(&self.city, at) {
                refill(details, &html);
            }
        } else if details.matches(DISTRICTS) == Ok(true) {
            self.show_districts(details);
        }
    }

    fn show_loans(&mut self, at: usize, details: &Element, page: usize) {
        let loans = self.city.loan_offers_at(at, page);
        self.offers.loan_page = loans.page;
        self.offers.loans = loans.offers;
        let html = property::loans(&self.city, at, page);
        if html.is_empty() {
            let text = "No active loans remain at this property.";
            refill(
                details,
                &format!("<details><summary></summary><p>{text}</p></details>"),
            );
        } else {
            refill(details, &html);
        }
    }

    fn loans_click(&mut self, at: usize, button: &Element) {
        let Some(details) = page::find::<HtmlDetailsElement>(LOANS) else {
            return;
        };
        let label = button.text_content().unwrap_or_default();
        let turn = match label.as_str() {
            "Previous loans" => self.offers.loan_page.checked_sub(1),
            "Next loans" => Some(self.offers.loan_page + 1),
            _ => None,
        };
        if let Some(page) = turn {
            self.show_loans(at, &details, page);
            if let Some(status) = page::find_in::<HtmlElement>(&details, r#"[role="status"]"#) {
                status.set_tab_index(-1);
                page::focus_on(&status);
            }
            return;
        }
        let number = label
            .rsplit(':')
            .next()
            .and_then(|it| it.parse::<i64>().ok());
        let offer = self
            .offers
            .loans
            .iter()
            .find(|it| Some(it.number) == number);
        let Some(offer) = offer else { return };
        let result = self.city.accept_loan(at, offer);
        let result = result.map_err(|it| property::loan_refusal(it).to_owned());
        let done = |()| "Mortgage refinanced. No cash out.".to_owned();
        self.after_edit(result.map(done), &[]);
        if let Some(details) = page::find::<HtmlDetailsElement>(LOANS) {
            // The browser then calls `inspector_opened`.
            details.set_open(true);
            focus_first(&[&format!("{LOANS} summary")]);
        }
    }

    fn show_districts(&mut self, details: &Element) {
        let Some(at) = self.selected_index() else {
            return;
        };
        let list = page::find_in::<HtmlSelectElement>(details, "select");
        let shown = list.and_then(|it| usize::try_from(it.selected_index()).ok());
        let box_ = page::find_in::<HtmlInputElement>(details, r#"input[type="checkbox"]"#);
        let is_citywide = box_.is_some_and(|it| it.checked());
        let view = controls::district_view(&self.city, at, shown, is_citywide);
        refill(details, &view.html);
        self.offers.wanted = view.wanted;
    }

    fn districts_click(&mut self, details: &HtmlDetailsElement, button: &Element) {
        let row = page::closest::<Element>(button, "li");
        let Some(row) = row else {
            self.show_districts(details);
            return;
        };
        let rows = page::all_in::<Element>(details, "li");
        let position = rows.iter().position(|it| *it == row);
        let Some((name, cell)) = position.and_then(|it| self.offers.wanted.get(it)) else {
            return;
        };
        let services = self.city.services();
        let there = services.at(*cell).map(|it| &services.list()[it].id);
        if there != Some(name) {
            return;
        }
        let width = self.city.world.terrain().grid.width;
        let cell = (cell % width, cell / width);
        self.pick_tool("inspect");
        self.selected = Some(cell);
        self.look_at(cell, true);
        self.show_inspector();
        focus_inspector();
    }

    /// When the player chose something in the Inspector.
    pub fn inspector_change(&mut self, control: &Element) {
        let Some(at) = self.selected_index() else {
            return;
        };
        if control.has_attribute("data-street") {
            let key = page::value_of(control);
            self.follow(&key);
        } else if let Some(name) = control.get_attribute("data-turn-id") {
            self.set_turn(at, &name, control, false);
        } else if let Some(name) = control.get_attribute("data-through-turn-id") {
            self.set_turn(at, &name, control, true);
        } else if let Some(districts) = page::closest::<Element>(control, DISTRICTS) {
            self.show_districts(&districts);
        } else if let Some(form) = page::closest::<Element>(control, "form")
            && form.get_attribute("aria-label").as_deref() == Some("Transit journey estimate")
        {
            let to = page::value(r#"[data-testid="stop-journey-destination"]"#);
            if let Some(button) = page::find_in::<HtmlButtonElement>(&form, r#"[type="submit"]"#) {
                button.set_disabled(to.is_empty());
            }
            page::write_html(r#"[data-testid="stop-journey-result"]"#, "");
        }
    }

    fn set_turn(&mut self, at: usize, name: &str, control: &Element, through: bool) {
        let (turns, description, attribute) = if through {
            (
                self.city.through_turns(at),
                "Through movement",
                "data-through-turn-id",
            )
        } else {
            (self.city.left_turns(at), "Left turn", "data-turn-id")
        };
        let turn = turns.iter().find(|it| it.name == name);
        let is_banned = page::is_checked(control);
        let is_done = turn.is_some_and(|it| {
            if through {
                self.city.set_through_turn_ban(it.turn, is_banned).is_some()
            } else {
                self.city.set_turn_ban(it.turn, is_banned)
            }
        });
        let result = match (is_done, is_banned) {
            (false, _) => Err(if through {
                "Choose an existing through movement at this junction."
            } else {
                "Choose an existing left turn at this junction."
            }
            .to_owned()),
            (true, true) => Ok(format!("{description} restricted.")),
            (true, false) => Ok(format!("{description} restored.")),
        };
        self.after_edit(result, &[]);
        for input in page::all::<HtmlElement>(&format!("input[{attribute}]")) {
            if input.get_attribute(attribute).as_deref() == Some(name) {
                page::focus_on(&input);
            }
        }
    }

    /// Whether a form in the Inspector was for this.
    pub fn inspector_submit(&mut self, form: &Element) {
        let Some(at) = self.selected_index() else {
            return;
        };
        if form.has_attribute("data-terrain-sculpt-form") {
            self.dig(form);
            return;
        }
        match form.get_attribute("aria-label").as_deref() {
            Some("Parcel journey estimate") => {
                let number = |axis| {
                    let field = format!(r#"[data-testid="parcel-journey-{axis}"]"#);
                    page::number(&field)
                };
                let (x, y) = (number("x"), number("y"));
                let to = self.city.world.terrain().grid.cell_at(x, y);
                let to = to.and_then(|it| self.city.parcel_at(it));
                let from = self.city.parcel_at(at);
                let lines = match (from, to) {
                    (Some(from), Some(to)) => {
                        journey::between_parcels(&self.city, [&from.id, &to.id])
                    }
                    _ => vec!["No parcel at the destination cell.".to_owned()],
                };
                let result = r#"[data-testid="parcel-journey-result"]"#;
                page::write_html(result, &paragraphs(&lines));
            }
            Some("Transit journey estimate") => {
                let to = page::value(r#"[data-testid="stop-journey-destination"]"#);
                let stops = self.city.transit().stops();
                let from = stops.iter().find(|(_, stop)| stop.cell == at);
                let (Some((&from, _)), Some(to)) = (from, StopNumber::read(&to)) else {
                    return;
                };
                let box_ = page::find_in::<Element>(form, r#"input[type="checkbox"]"#);
                let is_gentle = box_.is_some_and(|it| page::is_checked(&it));
                let lines = journey::between_stops(&self.city, [from, to], is_gentle);
                let result = r#"[data-testid="stop-journey-result"]"#;
                page::write_html(result, &paragraphs(&lines));
            }
            _ => {}
        }
    }

    /// Shows what earthworks cost, while the player types.
    pub fn quote_dig(&mut self, form: &Element) {
        let Some(cell) = self.selected else { return };
        let draft = typed_dig(form);
        let parts = [&*draft[0], &*draft[1], &*draft[2]];
        let quote = editors::earthworks_quote(&self.city, cell.0, cell.1, dig_draft(parts));
        page::write("[data-terrain-quote]", &quote.0);
        page::set_disabled(r#"[data-action="apply-terrain-sculpt"]"#, quote.1.is_none());
        if let Some(step) = page::find::<HtmlInputElement>(r#"[data-terrain-field="amountMeters"]"#)
        {
            let is_level = draft[0] == "level";
            step.set_disabled(is_level);
            step.set_required(!is_level);
        }
        self.offers.dig = Some((cell, draft));
    }

    fn dig(&mut self, form: &Element) {
        let Some(cell) = self.selected else { return };
        let typed = typed_dig(form);
        let known = self.offers.dig.as_ref().map(|it| it.1.clone());
        let known = known.unwrap_or(["raise", "1", "0"].map(str::to_owned));
        let shown = page::find::<Element>("[data-terrain-quote]").and_then(|it| it.text_content());
        let parts = [&*typed[0], &*typed[1], &*typed[2]];
        let draft = dig_draft(parts);
        let (text, quote) = editors::earthworks_quote(&self.city, cell.0, cell.1, draft);
        if known != typed || shown.as_deref() != Some(&*text) {
            self.quote_dig(form);
            self.say("Review the updated earthworks quote.", Mood::Bad);
            return;
        }
        let Some(work) = draft.at(cell.0, cell.1).filter(|_| quote.is_some()) else {
            return;
        };
        let result = self.city.sculpt(work);
        let result = result.map_err(|it| editors::earthworks_refusal(it).to_owned());
        let result = result.map(|quote| {
            let cost = prism_game::numbers::fixed(quote.cost, 2);
            format!("Earthworks applied for ${cost}.")
        });
        let button = r#"[data-action="apply-terrain-sculpt"]"#;
        self.after_edit(result, &[button, "#terrain-sculpt-heading"]);
    }

    /// The kinds of stops that count for a bus line.
    pub fn surface_stops(&self) -> usize {
        let stops = self.city.transit().stops().values();
        stops.filter(|it| it.kind == StopKind::SurfaceStop).count()
    }
}

fn typed_dig(form: &Element) -> [String; 3] {
    ["operation", "amountMeters", "radius"].map(|name| {
        let field = page::find_in::<Element>(form, &format!(r#"[data-terrain-field="{name}"]"#));
        field.as_ref().map(page::value_of).unwrap_or_default()
    })
}

fn dig_draft(parts: [&str; 3]) -> EarthworksDraft<'_> {
    EarthworksDraft {
        operation: parts[0],
        meters: parts[1],
        radius: parts[2],
    }
}
