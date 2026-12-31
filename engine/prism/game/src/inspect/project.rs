//! How a new building came to be, and whether it pays off.

use prism_city::city::City;
use prism_city::property::construction::FinancedProject;
use prism_domain::property::{SavedApproval, SavedDisplacement, Terms};
use prism_world::js_math::round;

use crate::numbers::{fixed, grouped, plain, whole};
use crate::panels::rows::money;

pub fn lines(city: &City, cell: usize) -> Vec<String> {
    let works = city.works_at(cell);
    let mut lines = Vec::new();
    lines.extend(works.approval.map(approval));
    let left = |it: &&SavedDisplacement| it.displaced_renters + it.displaced_owners > 0;
    lines.extend(works.displacement.filter(left).map(displacement));
    if let Some(project) = works.project {
        lines.extend(financing(&project));
        lines.extend(appraisal(&project));
    }
    lines
}

fn approval(approval: &SavedApproval) -> String {
    let kind = if approval.variance {
        "variance granted"
    } else {
        "by right"
    };
    let (filed, permit) = (approval.filed_tick, approval.permit_tick);
    format!(
        "Approval: {kind} · filed tick {filed} · permit tick {permit} · {} ticks in planning",
        permit - filed
    )
}

fn displacement(case: &SavedDisplacement) -> String {
    let dollars = |cents: i64| money(cents as f64 / 100.0);
    let loans = if case.loans_repaid > 0 {
        format!(" · {} mortgages repaid", case.loans_repaid)
    } else {
        String::new()
    };
    format!(
        "Displacement: {} renters given {} relocation aid · {} owners bought out for {}{loans}",
        case.displaced_renters,
        dollars(case.assistance),
        case.displaced_owners,
        dollars(case.buyouts)
    )
}

pub(crate) fn company_name(id: &str) -> &str {
    match id {
        "lender:community_bank" => "Community bank",
        "lender:regional_bank" => "Regional bank",
        "lender:pension_fund" => "Pension fund",
        "contractor:corner_builders" => "Corner builders",
        "contractor:metro_construction" => "Metro construction",
        "contractor:heavy_works" => "Heavy works",
        _ => id,
    }
}

fn financing(project: &FinancedProject) -> [String; 4] {
    let terms = project.terms;
    let late = if terms.delay_ticks > 0.0 {
        format!(" ({} late)", plain(terms.delay_ticks))
    } else {
        String::new()
    };
    let escalation = if project.escalation > 0.0 {
        format!(" · costs +{}%", whole(project.escalation * 100.0))
    } else {
        String::new()
    };
    [
        format!(
            "Pro forma: {} cost · {} value · {}% IRR · {}x equity",
            money(terms.total_cost),
            money(terms.value),
            fixed(terms.irr * 100.0, 1),
            fixed(terms.equity_multiple, 2)
        ),
        format!(
            "Costs: {} land · {} hard · {} soft and fees · {} interest",
            money(terms.land_acquisition),
            money(terms.hard_cost),
            money(terms.soft_cost + terms.fees),
            money(terms.interest_carry)
        ),
        format!(
            "Financing: {} · {} loan at {}% · {} equity · {}x coverage",
            company_name(project.lender),
            money(terms.loan),
            fixed(terms.rate * 100.0, 2),
            money(terms.equity),
            fixed(terms.debt_service_coverage, 2)
        ),
        format!(
            "Contractor: {} · {} crews · {} ticks{late}{escalation}",
            company_name(project.contractor),
            project.crews,
            plain(terms.schedule_ticks)
        ),
    ]
}

/// What a building is worth and costs, in cents.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Case {
    value: i64,
    cost: i64,
}

impl Case {
    fn outcome(self) -> String {
        let margin = self.value - self.cost;
        match margin {
            0 => "break-even".to_owned(),
            1.. => format!("{} surplus", dollars(margin)),
            _ => format!("{} shortfall", dollars(margin)),
        }
    }
}

/// Cents as dollars, without a sign.
fn dollars(cents: i64) -> String {
    let cents = cents.unsigned_abs();
    let whole = grouped((cents / 100) as f64, 0, 0);
    format!("${whole}.{:02}", cents % 100)
}

/// The project as planned, and if its value is a tenth lower, if construction costs a tenth
/// more, and with both. `None` for impossible terms.
fn cases(terms: &Terms) -> Option<[Case; 4]> {
    let cents = |amount: f64| {
        let cents = round(amount * 100.0);
        let is_exact = cents.abs() <= prism_domain::js_math::MAX_SAFE_INTEGER;
        (is_exact && amount >= 0.0).then_some(cents as i64)
    };
    let value = cents(terms.value)?;
    let cost = cents(terms.total_cost)?;
    let hard = cents(terms.hard_cost).filter(|&hard| hard <= cost)?;
    let tenth = |amount: i64| (amount + 5) / 10;
    let low = value - tenth(value);
    let high = cost + tenth(hard);
    Some(
        [(value, cost), (low, cost), (value, high), (low, high)]
            .map(|(value, cost)| Case { value, cost }),
    )
}

fn appraisal(project: &FinancedProject) -> Vec<String> {
    let Some([base, less_value, more_cost, both]) = cases(project.terms) else {
        return vec!["Project appraisal unavailable: invalid pro forma amounts".to_owned()];
    };
    vec![
        format!(
            "Appraisal basis: project pro forma · scheduled completion tick {} · undiscounted value less total cost",
            project.completion_tick
        ),
        format!(
            "Break-even exit value: {} · base {}",
            dollars(base.cost),
            base.outcome()
        ),
        format!(
            "Value −10%: {} · Hard cost +10%: {}",
            less_value.outcome(),
            more_cost.outcome()
        ),
        format!(
            "Both shocks: {} · stressed break-even {}",
            both.outcome(),
            dollars(both.cost)
        ),
        "Sensitivity only: financing, schedule, fees and other costs held fixed.".to_owned(),
    ]
}
