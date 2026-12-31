//! Who goes to school, why others stay at home, and what meals do about it.

use prism_city::attendance::{Absence, BUSES_COST, BY_BUS, MEALS_COST, MEALS_HELP, Reason};
use prism_city::city::City;
use prism_domain::flu::Distance;

use crate::numbers::fixed;

use super::rows::{Row, capitalized, integer, money, number, percent, rows_html};

fn name(reason: Reason) -> &'static str {
    match reason {
        Reason::Chance => "chance",
        Reason::Poverty => "poverty",
        Reason::Stress => "stress at home",
        Reason::Flu => "flu",
    }
}

fn reasons(absence: &Absence) -> String {
    let reasons: Vec<_> = absence
        .reasons()
        .iter()
        .map(|&(reason, part)| format!("{} ({})", name(reason), percent(part)))
        .collect();
    capitalized(&reasons.join(" · "))
}

pub fn html(city: &City) -> String {
    let all = city.absence();
    if all.pupils <= 0.0 {
        return r#"<p class="dashboard-empty">No children live here yet.</p>"#.to_owned();
    }
    let schools = city.schooling();
    let high_schools = city.high_schooling().map_or_else(
        || "not known yet".to_owned(),
        |it| {
            let (all, seats) = (integer(it.pupils), integer(it.enrolled));
            format!("{all} · {seats} with a seat at a high school. The others learn less.")
        },
    );
    rows_html(&[
        Row::new(
            "Pupils",
            format!(
                "{} · {} with a seat at a school",
                integer(all.pupils),
                integer(schools.enrolled)
            ),
        ),
        Row::new("From 14 to 17", high_schools),
        Row::new(
            "Stay at home",
            format!(
                "{} on a usual day ({})",
                number(all.away()),
                percent(1.0 - all.present())
            ),
        ),
        Row::new("Why", reasons(&all)),
    ])
}

/// What meals do and cost.
pub fn meals(city: &City) -> String {
    let cost = money(city.meals_cost());
    if city.school_attendance().has_meals() {
        return format!(
            "Meals cost {cost} a month. Not paid yet: {}.",
            money(city.school_attendance().owed())
        );
    }
    format!(
        "Free meals bring back {} of those who stay at home as they are poor. They would cost {cost} a month, {} for each pupil.",
        percent(MEALS_HELP),
        money(MEALS_COST)
    )
}

/// What school buses do and cost.
pub fn buses(city: &City) -> String {
    let schools = city.schooling();
    let cost = money(city.school_buses_cost());
    if schools.reachable <= 0.0 {
        return "No pupils can get to a school yet.".to_owned();
    }
    let ticks = fixed(schools.average_ticks, 0);
    if city.school_attendance().has_buses() {
        return format!(
            "The way to school takes {ticks} ticks on average by bus. That costs {cost} a month, together with the bill for meals."
        );
    }
    format!(
        "The way to school takes {ticks} ticks on average, and {} with buses. Schools close to home teach better. They would cost {cost} a month, {} for each pupil.",
        fixed(schools.average_ticks * BY_BUS, 0),
        money(BUSES_COST)
    )
}

/// Catch-up teaching buys back some instruction; it does not count as attendance.
pub fn catch_up(city: &City) -> String {
    let school = city.school_attendance();
    let policy = if school.has_catch_up() {
        "Funded"
    } else {
        "Not funded"
    };
    let price = money(prism_city::attendance::CATCH_UP_COST);
    format!(
        "{policy}. Extra lessons can recover a quarter of missed teaching for pupils with seats who can attend. No lessons during school closures. Last school round: {} of a full month recovered per pupil. The city pays {price} per full pupil-month taught.",
        percent(school.recovered())
    )
}

/// What the Inspector says of a building where pupils live.
pub(crate) fn at(city: &City, cell: usize) -> Option<String> {
    let homes = city.absence_at_home();
    let here = homes.get(&cell)?;
    Some(format!(
        "Pupils who stay at home on a usual day: {} of {}. {}",
        number(here.away()),
        integer(here.pupils),
        reasons(here)
    ))
}

/// What the Inspector says of a school.
pub(crate) fn at_school(city: &City) -> String {
    if city.closed_by_flu() != Distance::None {
        return "Closed because of the flu. Pupils learn at home, half as much.".to_owned();
    }
    format!(
        "At school on a usual day: {} of all pupils in the city",
        percent(city.school_attendance().present())
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn players_read_who_stays_at_home_and_what_meals_do() {
        let empty = City::starter().ok().unwrap();
        assert!(html(&empty).contains("No children live here yet."));
        let mut city = City::living().ok().unwrap();
        for _ in 0..300 {
            city.step().ok().unwrap();
        }
        let text = html(&city);
        for part in ["with a seat at a school", "on a usual day (", "chance ("] {
            assert!(text.to_lowercase().contains(part), "{text}");
        }
        assert!(meals(&city).contains("60%"));
        city.offer_meals(true);
        assert!(meals(&city).starts_with("Meals cost $"));
        assert!(at_school(&city).contains('%'));
        let homes = city.absence_at_home();
        for &cell in homes.keys() {
            assert!(at(&city, cell).unwrap().starts_with("Pupils who stay"));
        }
        assert_eq!(at(&city, 0), None);
    }

    #[test]
    fn players_read_what_school_buses_change() {
        let empty = City::starter().ok().unwrap();
        assert!(buses(&empty).starts_with("No pupils"));
        let mut city = City::living().ok().unwrap();
        for _ in 0..100 {
            city.step().ok().unwrap();
        }
        assert!(
            buses(&city).ends_with(" a month, $15 for each pupil."),
            "{}",
            buses(&city)
        );
        city.run_school_buses(true);
        assert!(buses(&city).contains(" on average by bus."));
    }
}
