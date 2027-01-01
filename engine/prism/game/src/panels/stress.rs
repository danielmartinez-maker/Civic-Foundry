//! What weighs on households, where, and what helps them.

use prism_city::city::City;
use prism_city::counselors::COUNSELORS_HELP;
use prism_city::culture::{TRADITIONS_HELP, relief};
use prism_city::leaving::{LEAVE, LONG, Strain};
use prism_city::stress::{FEWER_BIRTHS, LIBRARY_HELPS, MORE_PATIENTS, PARKS_HELP, Stress};

use std::collections::BTreeMap;

use super::elections::months;
use super::rows::{Row, capitalized, integer, percent, rows_html};

/// The worst causes that are shown.
const SHOWN_CAUSES: usize = 4;

fn name(strain: Strain) -> &'static str {
    match strain {
        Strain::Money => "too little money",
        Strain::Debt => "debts for the home",
        Strain::Work => "too little work",
        Strain::Travel => "long ways",
        Strain::Services => "help, doctors or schools far away",
        Strain::Supply => "power or water cuts",
        Strain::Noise => "loud streets",
        Strain::Air => "dirty air",
    }
}

fn count(stress: &Stress) -> String {
    format!(
        "{} of {} households ({})",
        integer(stress.stressed_households),
        integer(stress.households),
        percent(stress.share())
    )
}

/// How many people left in the last year, and what weighed on most of them.
fn left(city: &City) -> Option<(u32, Strain)> {
    let mut causes: BTreeMap<Strain, u32> = BTreeMap::new();
    for left in city.departures().last_year(city.tick) {
        *causes.entry(left.cause).or_default() += left.people;
    }
    let (&cause, _) = causes
        .iter()
        .max_by_key(|&(&cause, &people)| (people, std::cmp::Reverse(cause)))?;
    Some((causes.values().sum(), cause))
}

fn people(count: u32) -> String {
    match count {
        1 => "1 person".to_owned(),
        _ => format!("{} people", integer(f64::from(count))),
    }
}

/// Who leaves the city, and from where.
fn leaving(city: &City) -> String {
    let past = left(city).map_or_else(
        || "Nobody in the last year".to_owned(),
        |(count, cause)| {
            let count = people(count);
            format!(
                "{count} in the last year, mostly because of {}",
                name(cause)
            )
        },
    );
    match city.departures().buildings() {
        0 => past,
        1 => format!("{past}. More will leave from 1 building"),
        count => format!("{past}. More will leave from {count} buildings"),
    }
}

/// News if many people left.
pub fn news(city: &City) -> Option<String> {
    const MANY_PEOPLE: u32 = 10;
    const LARGE_SHARE: f64 = 0.03;
    let (count, cause) = left(city)?;
    let is_many = count >= MANY_PEOPLE && f64::from(count) >= LARGE_SHARE * city.population();
    is_many.then(|| {
        format!(
            "{} left the city in the last year because of stress, mostly from {}.",
            people(count),
            name(cause)
        )
    })
}

pub fn html(city: &City) -> String {
    let (all, buildings) = city.stress();
    let heading = r#"<h3 class="dashboard-heading">Stress</h3>"#;
    if all.households <= 0.0 {
        return format!(r#"{heading}<p class="dashboard-empty">Nobody lives here yet.</p>"#);
    }
    let causes = all.causes();
    let causes = causes.iter().take(SHOWN_CAUSES);
    let causes: Vec<_> = causes
        .map(|&(strain, part)| format!("{} ({})", name(strain), percent(part)))
        .collect();
    let mut rows = vec![Row::new("Under stress", count(&all))];
    if !causes.is_empty() {
        rows.push(Row::new(
            "What weighs on people",
            capitalized(&causes.join(" · ")),
        ));
    }
    rows.extend([
        Row::new("What helps them", helpers(city)),
        Row::new("Who left", leaving(city)),
        Row::new(
            "What it does",
            format!(
                "People under stress go to a doctor {} more often and have {} fewer children. If \
                 most households in a building are under stress for {}, {} of them leave \
                 each month",
                percent(MORE_PATIENTS),
                percent(FEWER_BIRTHS),
                months(u64::from(LONG) * 50),
                percent(LEAVE)
            ),
        ),
    ]);
    if city.departures().stress_relocation() {
        let eligible = buildings
            .iter()
            .filter(|(cell, stress)| {
                city.departures().is_leaving(**cell) && stress.share() > prism_city::leaving::MANY
            })
            .count();
        rows.push(Row::new("Priority moves", format!(
            "{} currently qualifying buildings; {} residents moved by priority in the latest relocation round. Round counts restart on load.",
            eligible, integer(city.residents().stress_priority_moved())
        )));
    }
    heading.to_owned() + &rows_html(&rows)
}

/// What the Inspector says of a building with households under stress.
pub(crate) fn at(city: &City, cell: usize) -> Option<String> {
    let here = *city.stress().1.get(&cell)?;
    let (worst, _) = *here.causes().first()?;
    let some_leave = if city.departures().is_leaving(cell) {
        ". Some leave the city each month"
    } else {
        ""
    };
    (here.stressed_households > 0.0).then(|| {
        format!(
            "Under stress: {}, mostly from {}{some_leave}",
            count(&here),
            name(worst)
        )
    })
}

/// What takes stress away.
fn helpers(city: &City) -> String {
    let counselors = percent(COUNSELORS_HELP);
    let counselors = if city.counselors().is_paid() {
        format!("counselors up to {counselors}")
    } else {
        format!("counselors could take away {counselors}")
    };
    let traditions = percent(TRADITIONS_HELP);
    let traditions = match relief(city.traditions()) {
        it if it > 0.0 => format!("traditions {}", percent(it)),
        _ => format!("traditions could take away {traditions}"),
    };
    format!(
        "Parks nearby take away up to {} · a library up to {} · {counselors} · {traditions}",
        percent(PARKS_HELP),
        percent(LIBRARY_HELPS)
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::alerts::alerts;
    use crate::overlays::{Layer, Overlay, Place, View};

    #[test]
    fn an_empty_city_says_so() {
        let city = City::starter().ok().unwrap();
        assert!(html(&city).contains("Nobody lives here yet."));
    }

    #[test]
    fn players_read_who_is_under_stress_where_and_why() {
        let city = City::living().ok().unwrap();
        let (all, homes) = city.stress();
        let text = html(&city);
        let worst = capitalized(name(all.causes()[0].0));
        for part in [
            count(&all).as_str(),
            &worst,
            "Parks nearby",
            "50% more often",
        ] {
            assert!(text.contains(part), "{part}: {text}");
        }

        let view = View::named(Layer::Housing, "stress").unwrap();
        let overlay = Overlay::of(&city, view);
        assert_eq!(overlay.marks.len(), homes.len());
        let (&cell, here) = homes.iter().find(|it| it.1.share() > 0.0).unwrap();
        let mut marks = overlay.marks.iter();
        let mark = marks.find(|it| it.place == Place::Cell(cell)).unwrap();
        assert!((mark.value - here.share()).abs() < 1e-9);
        let lines = crate::inspect::cell(&city, cell).lines;
        assert!(lines.contains(&at(&city, cell).unwrap()));
    }

    #[test]
    fn players_read_who_left_and_why() {
        let city = City::living().ok().unwrap();
        assert!(html(&city).contains("Nobody in the last year<"));
        let save = serde_json::to_value(city.saved()).unwrap();
        let left = |people: u32| {
            let mut save = save.clone();
            save["leaving"] = serde_json::json!({
                "buildings": [{ "cell": 5, "months": 6 }, { "cell": 6, "months": 2 }],
                "left": [{ "tick": city.tick / 50 * 50, "people": people, "cause": "supply" }],
            });
            City::load(save.to_string().as_bytes()).unwrap()
        };
        let one = left(1);
        let text = html(&one);
        let expected = "1 person in the last year, mostly because of power or water cuts. \
                        More will leave from 1 building<";
        assert!(text.contains(expected), "{text}");
        assert_eq!(news(&one), None);
        let many = left(50);
        let text = news(&many).unwrap();
        assert!(text.starts_with("50 people left the city"), "{text}");
        assert!(alerts(&many).iter().any(|it| it.name == "leaving"));
    }
}
