//! Buildings of the public services.

use prism_city::city::City;
use prism_city::research::{ClinicalQuote, ClinicalRefusal};
use prism_city::services::{Department, Service, ServiceKind};
use prism_city::upkeep::{Limit, Operation};
use prism_city::waste_sites::LANDFILL_VOLUME;
use prism_domain::compat::city_save::{SavedCallStatus, SavedDuty};
use prism_domain::js_math::round;

use super::Inspection;
use super::controls::short_dollars;
use crate::numbers::{fixed, grouped, plain, whole};
use crate::panels::attendance;
use crate::panels::weather;

pub fn facility(city: &City, at: usize) -> Inspection {
    let services = city.services();
    let service = &services.list()[at];
    let definition = &service.plan();
    let department = definition.department;
    let funding = services.funding(department);
    let operation = service.operation();
    let upkeep = service.upkeep;
    let fleet = definition.fleet.map_or(0, |fleet| fleet.size);
    let is_recovering = |duty| duty == SavedDuty::Recovering;

    let calls = city.field_services().calls().open();
    let own = calls.iter().filter(|it| it.response.facility == Some(at));
    let waiting = calls
        .iter()
        .filter(|it| it.kind.department() == department && it.status == SavedCallStatus::Waiting);
    let responders = city.field_services().responders().list().iter();
    let recovering = responders.filter(|it| it.facility == at && is_recovering(it.duty));
    let more = |count: usize, what| match count {
        0 => String::new(),
        _ => format!(" · {count} {what}"),
    };

    let mut lines = vec![
        format!("ID: {}", service.id),
        format!("Department: {}", department.name()),
        format!("Funding: {}%", plain(funding)),
        format!(
            "Fiscal payment: {}%",
            whole(services.payment_ratio() * 100.0)
        ),
        format!(
            "Effective staffing: {} of {} staff ({}%)",
            upkeep.staff,
            definition.required_staff,
            whole(operation.staffing_ratio * 100.0)
        ),
        format!(
            "Staff origin: {} residents, {} regional",
            upkeep.resident_staff,
            upkeep.staff - upkeep.resident_staff
        ),
        format!(
            "Effective capacity: {} of {}",
            fixed(operation.effective_capacity, 1),
            plain(definition.capacity)
        ),
        format!("Takes care of: {}", work(city, service)),
        format!(
            "Active vehicles: {} of {fleet} in service{}",
            operation.vehicles_in_service,
            more(recovering.count(), "restocking at base")
        ),
        format!("Power service: {}%", whole(service.power * 100.0)),
        format!(
            "Building condition: {}%{}",
            whole(upkeep.condition),
            if fleet > 0 {
                format!(" · fleet {}%", whole(upkeep.fleet_condition))
            } else {
                String::new()
            }
        ),
        format!(
            "Bottleneck: {}",
            match operation.limiting_factor {
                Limit::None => "none, running at full strength",
                Limit::Staff => "short of staff, hiring each shift",
                Limit::Condition => "building wear, raise department funding",
                Limit::Power => "too little power, see the view of power lines",
                Limit::Fleet => "vehicles off the road, raise funding or hire crews",
            }
        ),
    ];
    lines.extend(match department {
        Department::Healthcare => patients(city, at),
        Department::Garbage => waste(city, at),
        Department::Education => school(city, service, &operation),
        Department::Fire | Department::Police => Vec::new(),
    });
    lines.push(format!(
        "Open jobs: {}{}",
        own.count(),
        more(waiting.count(), "waiting citywide")
    ));
    lines.extend(weather::center(city, service.cell));
    let cost = round(definition.operating_cost * funding / 100.0);
    lines.push(format!("Operating cost: ${}", grouped(cost, 0, 0)));
    Inspection {
        kind: "service",
        title: definition.label.to_owned(),
        lines,
    }
}

/// How much of the need around it the facility meets, of what it could.
fn work(city: &City, service: &Service) -> String {
    let Some(work) = city.work_at(service.cell) else {
        return "not measured yet".to_owned();
    };
    if work.possible <= 0.0 {
        return "nobody, as it cannot work".to_owned();
    }
    let share = whole(work.done / work.possible * 100.0);
    let full = if work.done >= work.possible * 0.999 {
        ", and others nearby are left out or go farther"
    } else {
        ""
    };
    format!("as much need as {share}% of what it can{full}")
}

fn patients(city: &City, at: usize) -> Vec<String> {
    let patients = city.services().patients();
    let (in_bed, waiting) = patients.at(at);
    let mut lines = vec![
        format!(
            "Beds: {in_bed} of {} staffed beds in use",
            city.services().beds(at)
        ),
        format!(
            "Intake: {waiting} waiting · typical wait {} ticks",
            whole(patients.recent_wait())
        ),
    ];
    if let Some(call) = city.field_services().calls().next_patient(city.tick) {
        lines.push(format!(
            "Ambulance triage citywide: {}/100 priority after {} ticks waiting.",
            whole(call.urgency(city.tick) * 100.0),
            call.waited(city.tick)
        ));
        lines.push(
            "Older calls gain priority. Dispatch still needs a free ambulance and a road route."
                .to_owned(),
        );
    }
    lines
}

fn waste(city: &City, at: usize) -> Vec<String> {
    let services = city.services();
    let site = services.waste().site(at).copied().unwrap_or_default();
    let queued = format!("Unloaded and waiting: {}", whole(site.intake));
    if services.list()[at].definition.kind == ServiceKind::RecyclingCenter {
        let residue = whole(site.residue);
        return vec![queued, format!("Residue to haul to a landfill: {residue}")];
    }
    let filled = round(site.buried / LANDFILL_VOLUME * 100.0);
    let hauling = if filled >= 100.0 {
        ", hauling new waste to other depots"
    } else {
        ""
    };
    let filled = plain(filled);
    vec![queued, format!("Landfill: {filled}% full{hauling}")]
}

fn school(city: &City, school: &Service, operation: &Operation) -> Vec<String> {
    let count = |value| grouped(value, 0, 2);
    let &Operation {
        teachers,
        classrooms,
        ..
    } = operation;
    let is_high_school = school.definition.kind == ServiceKind::HighSchool;
    let (all, whose) = if is_high_school {
        (city.high_schooling(), "children of 14 to 17 years")
    } else {
        (Some(city.schooling()), "children of 6 to 13 years")
    };
    let Some(all) = all else {
        return vec!["School enrollment: pending next education pass".to_owned()];
    };
    let breakdown = format!(
        "{} enrolled of {} {whose} · {} can reach a school",
        count(all.enrolled),
        count(all.pupils),
        count(all.reachable)
    );
    let mut lines = vec![format!(
        "Classrooms: {teachers} of {classrooms} have a teacher"
    )];
    if let Some(pupils) = city.pupils_at(school) {
        let class = if teachers > 0 {
            pupils / f64::from(teachers)
        } else {
            0.0
        };
        let class = whole(class);
        lines.push(format!(
            "Pupils: {} · average class {class} (24 is ideal)",
            count(pupils)
        ));
        lines.push(format!("In the whole city: {breakdown}"));
    } else {
        lines.push("School enrollment: pending next education pass".to_owned());
        if all.pupils > 0.0 {
            lines.push(format!("Last city education pass: {breakdown}"));
        }
    }
    lines.push(attendance::at_school(city));
    lines
}

/// Details for a hospital or clinic, calculated only when its board is opened.
pub fn hospital_board(city: &City, cell: usize) -> Option<String> {
    let services = city.services();
    let at = services.at(cell)?;
    if services.list()[at].definition.department != Department::Healthcare {
        return None;
    }
    let review = services
        .patients()
        .intake_review(at, city.tick, services.beds(at));
    let mut lines = Vec::new();
    lines.push(format!(
        "Hospital board: next intake at tick {} · {} staffed beds free now.",
        city.tick.saturating_add(1),
        review.free_now
    ));
    if review.waiting != 0 {
        lines.push(format!(
            "At current staffing, from this queue: {} can enter, {} would leave without a bed, {} would keep waiting.",
            review.admissions, review.expirations, review.still_waiting
        ));
        if let Some(tick) = review.oldest_deadline {
            lines.push(format!("First waiting deadline: tick {tick}."));
        }
    } else {
        lines.push("Nobody is waiting here.".to_owned());
    }
    if let Some((tick, count)) = review.next_discharge {
        lines.push(format!("Next scheduled discharge: {count} at tick {tick}."));
    } else {
        lines.push("No inpatient discharges scheduled.".to_owned());
    }
    if review.expirations != 0 {
        lines.push("Check this facility’s staffing, power and condition. More ambulances alone do not add staffed beds.".to_owned());
    }

    let mut html = String::from("<details><summary>Hospital bed review</summary>");
    for line in lines {
        html.push_str(&super::controls::paragraph(line));
    }
    html.push_str("</details>");
    Some(html)
}

fn clinical_refusal(refusal: ClinicalRefusal) -> &'static str {
    match refusal {
        ClinicalRefusal::NoHospital => "Select a hospital.",
        ClinicalRefusal::NoCollege => "A college is required.",
        ClinicalRefusal::NotFunded => "Fund research at the college first.",
        ClinicalRefusal::NoStaffedBeds => "No staffed beds at this hospital.",
        ClinicalRefusal::NoInpatients => "No occupied inpatient beds at this hospital.",
        ClinicalRefusal::AlreadyThisMonth => {
            "The city already commissioned a review this municipal month."
        }
        ClinicalRefusal::NoGap => "Research has reached its current funded target.",
        ClinicalRefusal::TooSmall => "Too few cases to earn the minimum measurable new knowledge.",
        ClinicalRefusal::InsufficientFunds => "The city cannot pay the review fee.",
        ClinicalRefusal::ChangedQuote => {
            "The case count or research quote changed. Review the new terms."
        }
    }
}

/// The latest review remains city history even if both facilities close.
pub fn clinical_study_history(city: &City) -> String {
    city.research().clinical_study().map_or_else(String::new, |record| {
        format!(
            r#"<p data-testid="clinical-study-history">Latest clinical review: {} anonymous cases at tick {}; paid {}.</p>"#,
            record.cases, record.tick, short_dollars(ClinicalQuote::fee_for(record.cases))
        )
    })
}

pub fn clinical_study(city: &City, quote: Result<ClinicalQuote, ClinicalRefusal>) -> String {
    if quote == Err(ClinicalRefusal::NoHospital) {
        return String::new();
    }
    let terms = match quote {
        Ok(quote) => format!(
            r#"<p id="clinical-study-quote">{} anonymous inpatient cases. Cost {}. Earns {} percentage points of knowledge toward the funded research target.</p><button type="button" class="plate-btn" data-testid="clinical-study-commission" aria-describedby="clinical-study-quote">Commission clinical review</button>"#,
            quote.cases,
            short_dollars(quote.fee),
            fixed(quote.gain * 100.0, 4)
        ),
        Err(reason) => format!("<p>{}</p>", clinical_refusal(reason)),
    };
    let history = clinical_study_history(city);
    // Only the city owner issues a quote; this form cannot infer a new patient count.
    format!(
        r#"<section class="facility-renewal-editor festival-editor" data-testid="clinical-study" aria-labelledby="clinical-study-heading"><h4 id="clinical-study-heading" tabindex="-1">Clinical research review</h4><p>One paid review per municipal month across the city. Uses occupied staffed hospital beds, up to 20 cases; does not change treatment, admission or staffing.</p>{history}{terms}</section>"#
    )
}

pub fn clinical_study_completed(
    result: Result<ClinicalQuote, ClinicalRefusal>,
) -> Result<String, String> {
    result
        .map(|quote| {
            format!(
                "Reviewed {} anonymous cases for {}.",
                quote.cases,
                short_dollars(quote.fee)
            )
        })
        .map_err(|reason| clinical_refusal(reason).to_owned())
}
