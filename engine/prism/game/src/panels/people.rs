//! The households of a city.

use prism_city::city::City;
use prism_city::homes::{Band, Tenure};
use prism_city::households::{ByKind, PeopleSummary, size};
use prism_domain::households::HouseholdKind;

use crate::inspect::{childcare, public_homes, shelter};

use super::rows::{Row, capitalized, household_name, index, integer, money, number, percent};
use super::rows::{joined, rows_html};

fn share(value: f64, total: f64) -> f64 {
    if total > 0.0 { value / total } else { 0.0 }
}

pub fn html(city: &City) -> String {
    let people = city
        .households()
        .summary(city.employment_rate(), city.parents_at_home());
    let (bands, saved) = count_households(city);
    let homeless = city.outlook().affordability.unplaced_residents;
    let mut rows = vec![
        Row::new(
            "Population",
            format!(
                "{} people · {} households · {} people each",
                number(people.people),
                number(people.households),
                index(people.average_household_size)
            ),
        ),
        Row::new("Unplaced residents", number(homeless)),
    ];
    rows.extend(shelter::nights(city).map(|it| Row::new("In shelters", it)));
    rows.extend(childcare::days(city).map(|it| Row::new("Childcare", it)));
    rows.extend(public_homes::tenants(city).map(|it| Row::new("City homes", it)));
    rows.extend(kind_rows(&people, &bands));
    rows.extend(breakdown_rows(&people));
    let events = &people.life_cycle;
    rows.extend([
        Row::new(
            "Savings & debt",
            format!(
                "{} saved in total · {} average · {} households in debt ({}) owing {}",
                money(saved / 100.0),
                money(people.average_savings),
                number(people.households_in_debt),
                percent(share(people.households_in_debt, people.households)),
                money(people.total_debt)
            ),
        ),
        Row::new("Cars", number(people.vehicles)),
        Row::new(
            "Life events since founding",
            format!(
                "{} born · {} died · {} came of age · {} graduated · {} retired · {} left home",
                integer(events.births),
                integer(events.deaths),
                number(events.came_of_age),
                number(events.graduations),
                number(events.retirements),
                number(events.left_home)
            ),
        ),
    ]);
    let empty = if people.households > 0.0 {
        ""
    } else {
        r#"<p class="dashboard-empty">No households yet.</p>"#
    };
    format!(
        r#"<h3 class="dashboard-heading">Households &amp; People</h3>{empty}{}"#,
        rows_html(&rows)
    )
}

/// How many households of each kind are in each band, and what everyone has saved, in
/// cents.
fn count_households(city: &City) -> ([[f64; 3]; 7], f64) {
    let mut groups: Vec<_> = city.households().savings().collect();
    // In the order that the game adds them up.
    groups.sort_by_key(|(home, kind, ..)| {
        let is_rented = home.tenure == Tenure::Renter;
        (*kind, home.band, home.address, is_rented)
    });
    let mut bands = [[0.0; 3]; 7];
    let mut saved = 0.0;
    for (home, kind, households, savings) in groups {
        bands[kind as usize][home.band as usize] += households;
        saved += households * savings;
    }
    (bands, saved)
}

fn kind_rows(people: &PeopleSummary, bands: &[[f64; 3]; 7]) -> [Row; 7] {
    ByKind::list(&people.by_type).map(|(kind, count)| {
        let kind_bands = &bands[kind as usize];
        let of = |band: Band| percent(share(kind_bands[band as usize], count));
        Row::new(
            title(kind),
            format!(
                "{} households ({}) · {} people each · lower-income {} · middle-income {} · upper-income {}",
                number(count),
                percent(share(count, people.households)),
                number(size(kind)),
                of(Band::Lower),
                of(Band::Middle),
                of(Band::Upper)
            ),
        )
    })
}

fn title(kind: HouseholdKind) -> String {
    capitalized(household_name(kind))
}

/// How many people there are of each age, with each education and in each activity.
fn breakdown_rows(people: &PeopleSummary) -> [Row; 3] {
    let row = |label: &str, total: f64, parts: &[(&str, f64)]| {
        let parts = parts.iter().map(|&(name, count)| {
            let share = percent(share(count, total));
            format!("{} {name} ({share})", number(count))
        });
        Row::new(label, joined(parts, ""))
    };
    let ages = &people.by_age;
    let education = &people.by_education;
    let grown_ups = education.basic + education.secondary + education.tertiary;
    let status = &people.by_status;
    [
        row(
            "People by age",
            people.people,
            &[
                ("children", ages.child),
                ("youth", ages.youth),
                ("adults", ages.adult),
                ("seniors", ages.senior),
            ],
        ),
        row(
            "Education",
            grown_ups,
            &[
                ("basic", education.basic),
                ("secondary", education.secondary),
                ("degree", education.tertiary),
            ],
        ),
        row(
            "Activity",
            people.people,
            &[
                ("working", status.employed),
                ("looking for work", status.unemployed),
                ("in school", status.student),
                ("retired", status.retired),
            ],
        ),
    ]
}
