//! The households of a city.

use prism_city::city::City;
use prism_city::homes::Band;
use prism_city::households::{ByKind, PeopleSummary};
use prism_domain::households::HouseholdKind;

use crate::inspect::{cemetery, public_homes, shelter};

use super::rows::{Row, capitalized, household_name, index, integer, money, percent};
use super::rows::{joined, rows_html};
use super::{demography, household_months};

fn share(value: f64, total: f64) -> f64 {
    if total > 0.0 { value / total } else { 0.0 }
}

/// What all households got and paid in the last month.
fn month(city: &City) -> String {
    let month = city.households().books().month;
    let dollars = |cents: i64| money(cents as f64 / 100.0);
    let mut text = format!(
        "{} from work · {} from pensions and aid · {} for living · {} for rent · {} for own homes",
        dollars(month.wages),
        dollars(month.support + month.allowance),
        dollars(month.living),
        dollars(month.rent + month.public_rent),
        dollars(month.homes),
    );
    if month.interest > 0 {
        text += &format!(" · {} of interest on savings", dollars(month.interest));
    }
    if month.car_tax > 0 {
        text += &format!(" · {} of tax on cars", dollars(month.car_tax));
    }
    if month.wage_tax > 0 {
        text += &format!(" · {} of tax on wages", dollars(month.wage_tax));
    }
    if month.debt_help > 0 {
        text += &format!(" · {} of debts paid by the city", dollars(month.debt_help));
    }
    if month.bankruptcies > 0 {
        text += &format!(
            " · {} owners went bankrupt, and banks lost {}",
            month.bankruptcies,
            dollars(month.written_off)
        );
    }
    text
}

pub fn html(city: &City) -> String {
    let people = city.households().summary();
    let (bands, saved) = count_households(city);
    let homeless = city.outlook().affordability.unplaced_residents;
    let mut rows = vec![
        Row::new(
            "Population",
            format!(
                "{} people · {} households · {} people each",
                integer(people.people),
                integer(people.households),
                index(people.average_household_size)
            ),
        ),
        Row::new("Unplaced residents", integer(homeless)),
    ];
    rows.extend(shelter::nights(city).map(|it| Row::new("In shelters", it)));
    rows.extend(public_homes::tenants(city).map(|it| Row::new("City homes", it)));
    rows.extend(kind_rows(&people, &bands));
    rows.extend(breakdown_rows(&people));
    let events = &people.life_cycle;
    rows.extend([
        Row::new("Funerals last month", cemetery::summary(city)),
        Row::new(
            "Savings & debt",
            format!(
                "{} saved in total · {} average · {} households in debt ({}) owing {}",
                money(saved / 100.0),
                money(people.average_savings),
                integer(people.households_in_debt),
                percent(share(people.households_in_debt, people.households)),
                money(people.total_debt)
            ),
        ),
        Row::new("Money last month", month(city)),
        Row::new("Cars", integer(people.vehicles)),
        Row::new(
            "Life events since founding",
            format!(
                "{} born · {} died · {} came of age · {} graduated · {} retired · {} left home",
                integer(events.births),
                integer(events.deaths),
                integer(events.came_of_age),
                integer(events.graduations),
                integer(events.retirements),
                integer(events.left_home)
            ),
        ),
    ]);
    let empty = if people.households > 0.0 {
        ""
    } else {
        r#"<p class="dashboard-empty">No households yet.</p>"#
    };
    format!(
        r#"<h3 class="dashboard-heading">Households &amp; People</h3>{empty}{}{}{}"#,
        rows_html(&rows),
        demography::html(city),
        household_months::html(city)
    )
}

/// Households of one kind.
#[derive(Clone, Copy, Default)]
struct Kind {
    /// How many are in each band.
    bands: [f64; 3],
    people: f64,
}

/// The households of each kind, and what everyone has saved, in cents.
fn count_households(city: &City) -> ([Kind; 7], f64) {
    let mut kinds = [Kind::default(); 7];
    let mut saved = 0;
    for (home, household) in city.households().at_home() {
        let kind = &mut kinds[household.kind as usize];
        kind.bands[home.band as usize] += 1.0;
        kind.people += household.size();
        saved += household.savings;
    }
    (kinds, saved as f64)
}

fn kind_rows(people: &PeopleSummary, kinds: &[Kind; 7]) -> [Row; 7] {
    ByKind::list(&people.by_type).map(|(kind, count)| {
        let it = &kinds[kind as usize];
        let of = |band: Band| percent(share(it.bands[band as usize], count));
        Row::new(
            title(kind),
            format!(
                "{} households ({}) · {} people each · lower-income {} · middle-income {} · upper-income {}",
                integer(count),
                percent(share(count, people.households)),
                index(share(it.people, count)),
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
            format!("{} {name} ({share})", integer(count))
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
                ("at home", status.at_home),
                ("retired", status.retired),
            ],
        ),
    ]
}
