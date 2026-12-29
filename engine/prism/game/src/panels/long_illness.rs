//! Illnesses that stay: how many residents have one, why, and what check-ups do.

use prism_city::city::City;
use prism_city::long_illness::{CHECKUPS_HELP, COST_PER_HEAD, LOST_WORK, Patients, Reason};

use super::rows::{Row, capitalized, money, number, percent, rows_html};

fn name(reason: Reason) -> &'static str {
    match reason {
        Reason::Chance => "chance",
        Reason::Age => "age",
        Reason::Air => "dirty air",
        Reason::Stress => "stress",
    }
}

pub fn html(city: &City) -> String {
    let all = city.patients();
    if all.people <= 0.0 {
        return r#"<p class="dashboard-empty">Nobody lives here yet.</p>"#.to_owned();
    }
    let reasons: Vec<_> = all
        .reasons()
        .iter()
        .map(|&(reason, part)| format!("{} ({})", name(reason), percent(part)))
        .collect();
    let rows = [
        Row::new(
            "Ill",
            format!("{} residents ({})", number(all.ill), percent(all.share())),
        ),
        Row::new("Under control", under_control(&all)),
        Row::new("Why people fall ill", capitalized(&reasons.join(" · "))),
        Row::new(
            "Work that is not done",
            percent(city.long_illness().lost_work()),
        ),
    ];
    rows_html(&rows)
}

fn under_control(patients: &Patients) -> String {
    let share = if patients.ill > 0.0 {
        patients.controlled / patients.ill
    } else {
        0.0
    };
    format!("{} of the ill, thanks to a doctor", percent(share))
}

/// What check-ups do and cost.
pub fn checkups(city: &City) -> String {
    let cost = money(city.checkups_cost());
    if city.long_illness().has_checkups() {
        return format!(
            "Check-ups cost {cost} a month. Not paid yet: {}.",
            money(city.long_illness().owed())
        );
    }
    format!(
        "Without check-ups, 4 of 10 who are ill do not know it and work {} less. Check-ups find them, and prevent {} of new illness where doctors are near. They would cost {cost} a month, ${COST_PER_HEAD:.2} for each resident they reach.",
        percent(LOST_WORK),
        percent(CHECKUPS_HELP)
    )
}

/// What the Inspector says of a building where people live.
pub(crate) fn at(city: &City, cell: usize) -> Option<String> {
    let homes = city.patients_at_home();
    let here = homes.get(&cell)?;
    let known = here.reasons();
    let worst = known.iter().find(|it| it.0 != Reason::Chance);
    let risk = worst.map(|it| format!(". Biggest risk here: {}", name(it.0)));
    Some(format!(
        "Long-term illness: {} of residents, {}{}",
        percent(here.share()),
        under_control(here),
        risk.unwrap_or_default()
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::overlays::{Layer, Overlay, Place, View};

    #[test]
    fn players_read_who_is_ill_and_what_checkups_do() {
        let empty = City::starter().ok().unwrap();
        assert!(html(&empty).contains("Nobody lives here yet."));
        let mut city = City::living().ok().unwrap();
        for _ in 0..300 {
            city.step().ok().unwrap();
        }
        let text = html(&city);
        for part in ["residents (", "of the ill, thanks to a doctor", "Chance ("] {
            assert!(
                text.contains(part) || text.contains(&part.to_lowercase()),
                "{text}"
            );
        }
        assert!(checkups(&city).contains("$0.50 for each resident"));
        city.offer_checkups(true);
        assert!(checkups(&city).starts_with("Check-ups cost $"));
    }

    #[test]
    fn homes_with_ill_people_are_on_the_map_and_in_the_inspector() {
        let mut city = City::living().ok().unwrap();
        for _ in 0..300 {
            city.step().ok().unwrap();
        }
        let view = View::named(Layer::Service, "illness").unwrap();
        let overlay = Overlay::of(&city, view);
        let homes = city.patients_at_home();
        assert_eq!(overlay.marks.len(), homes.len());
        for mark in &overlay.marks {
            let Place::Cell(cell) = mark.place else {
                panic!("a mark that is not on a building")
            };
            assert!(at(&city, cell).unwrap().starts_with("Long-term illness: "));
        }
        assert_eq!(at(&city, 0), None);
    }
}
