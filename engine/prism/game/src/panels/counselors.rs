//! What counselors do and cost.

use prism_city::city::City;
use prism_city::counselors::{COST_PER_HEAD, COUNSELORS_HELP};

use super::rows::{integer, money, percent};

pub fn status(city: &City) -> String {
    if let Some(report) = city.counseling_desk_report() {
        let paid = city.counselors().is_paid();
        let label = if paid { "Assigned" } else { "Could assign" };
        return format!(
            "Desk capacity: {} households per month. Eligible: {}; {label}: {}; left waiting: {}. Projected monthly bill: {} at $0.40 per assigned resident. Not paid yet: {}. Assignments are recalculated from current household stress and staffing, not medical visits.",
            report.capacity,
            report.eligible,
            report.served,
            report.waiting,
            money(report.served_people * COST_PER_HEAD),
            money(city.counselors().owed())
        );
    }
    let (with, without) = (city.stress_if(true), city.stress_if(false));
    if without.households <= 0.0 {
        return "Nobody lives here yet.".to_owned();
    }
    let (reached, cost) = (
        integer(city.reached_by_counselors()),
        money(city.counselors_cost()),
    );
    let (with, without) = (percent(with.share()), percent(without.share()));
    let counselors = city.counselors();
    if counselors.is_paid() {
        return format!(
            "Counselors reach {reached} residents and cost {cost} a month. {with} of the households are under stress, and without counselors it would be {without}. Not paid yet: {}.",
            money(counselors.owed())
        );
    }
    format!(
        "{without} of the households are under stress. Counselors would reach {reached} residents and lower that to {with}. They would cost {cost} a month, ${COST_PER_HEAD:.2} for each resident they reach."
    )
}

/// Facility choices for the opt-in dedicated desk. IDs come from the actual service owner.
pub fn desk_controls(city: &City) -> String {
    let selected = city.counselors().desk();
    let default = if selected.is_none() { " selected" } else { "" };
    let mut options =
        format!(r#"<option value=""{default}>All nearby residents (ordinary policy)</option>"#);
    for service in city.services().list() {
        if !matches!(
            service.definition.kind,
            prism_city::services::ServiceKind::Clinic | prism_city::services::ServiceKind::Hospital
        ) {
            continue;
        }
        let Some(number) = service
            .id
            .strip_prefix("service:")
            .and_then(|part| part.parse::<u64>().ok())
        else {
            continue;
        };
        let active = selected == Some(number);
        let choice = if active { " selected" } else { "" };
        let staffing = service.operation().staffing_ratio;
        let disabled = if active || city.counseling_desk_capacity(number) > 0 {
            ""
        } else {
            " disabled"
        };
        options.push_str(&format!(
            r#"<option value="service:{number}"{choice}{disabled}>{} {} ({}% staffing)</option>"#,
            service.definition.label,
            number,
            integer(staffing * 100.0)
        ));
    }
    format!(
        r#"<label class="field-row"><span>Dedicated counseling desk</span><select data-testid="counseling-desk">{options}</select></label><button type="button" class="action-btn" data-action="apply-counseling-desk" data-testid="apply-counseling-desk">Apply desk</button><p class="legend">One staffed clinic or hospital, up to 20 households in a month within 12 tiles and existing healthcare reach. Priority by measured stress, then household number. The existing offer switch funds or pauses the desk.</p>"#
    )
}

/// What the player reads after a choice.
pub fn chosen(is_paid: bool) -> String {
    if is_paid {
        format!(
            "Counselors now take away up to {} of what weighs on people near clinics.",
            percent(COUNSELORS_HELP)
        )
    } else {
        "The city no longer pays counselors.".to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn players_read_what_counselors_change() {
        let empty = City::starter().ok().unwrap();
        assert_eq!(status(&empty), "Nobody lives here yet.");
        let mut city = City::living().ok().unwrap();
        for _ in 0..900 {
            city.step().ok().unwrap();
        }
        let offer = status(&city);
        assert!(
            offer.contains("Counselors would reach ")
                && offer.ends_with("$0.40 for each resident they reach.")
        );
        city.pay_counselors(true);
        let now = status(&city);
        assert!(now.contains("without counselors it would be "), "{now}");
        assert!(chosen(true).contains("up to 20%"));
    }
}
