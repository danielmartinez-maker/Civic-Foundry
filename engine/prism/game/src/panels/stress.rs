//! What weighs on households, where, and what helps them.

use prism_city::city::City;
use prism_city::stress::{FEWER_BIRTHS, LIBRARY_HELPS, MORE_PATIENTS, PARKS_HELP, Strain, Stress};

use super::rows::{Row, capitalized, number, percent, rows_html};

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
        number(stress.stressed_households),
        number(stress.households),
        percent(stress.share())
    )
}

pub fn html(city: &City) -> String {
    let (all, _) = city.stress();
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
        Row::new(
            "What helps them",
            format!(
                "Parks nearby take away up to {}, and a library up to {}",
                percent(PARKS_HELP),
                percent(LIBRARY_HELPS)
            ),
        ),
        Row::new(
            "What it does",
            format!(
                "People under stress go to a doctor {} more often and have {} fewer children",
                percent(MORE_PATIENTS),
                percent(FEWER_BIRTHS)
            ),
        ),
    ]);
    heading.to_owned() + &rows_html(&rows)
}

/// What the Inspector says of a building with households under stress.
pub(crate) fn at(city: &City, cell: usize) -> Option<String> {
    let here = *city.stress().1.get(&cell)?;
    let (worst, _) = *here.causes().first()?;
    (here.stressed_households > 0.0).then(|| {
        format!(
            "Under stress: {}, mostly from {}",
            count(&here),
            name(worst)
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;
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
}
