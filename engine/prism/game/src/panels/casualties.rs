//! People whom a disaster hurt, and fires that it started.

use prism_city::casualties::Disaster;
use prism_city::city::{City, Help};

use super::budget::plural;
use super::rows::Row;

fn row(label: &str, help: Help) -> Option<Row> {
    let all = help.all();
    let mut parts = vec![all.to_string()];
    for (count, what) in [
        (help.helped, "got help"),
        (help.waiting, "waiting"),
        (help.missed, "got none"),
    ] {
        if count > 0 {
            parts.push(format!("{count} {what}"));
        }
    }
    (all > 0).then(|| Row::new(label, parts.join(" · ")))
}

/// What the panel of a kind of disaster says of the last one, if that caused emergencies.
pub fn rows(city: &City, cause: Disaster) -> Vec<Row> {
    let casualties = city.casualties().filter(|it| it.cause == cause);
    let Some(casualties) = casualties else {
        return Vec::new();
    };
    let [hurt, fires] = [&casualties.hurt, &casualties.fires].map(|it| city.help_for(it));
    let rows = [row("People hurt", hurt), row("Fires", fires)];
    rows.into_iter().flatten().collect()
}

/// The panel of a disaster, and what waits for help since then. `None` if nothing does.
pub fn news(city: &City) -> Option<(&'static str, String)> {
    let casualties = city.casualties().filter(|it| it.is_recent(city.tick))?;
    let hurt = city.help_for(&casualties.hurt).waiting;
    let fires = city.help_for(&casualties.fires).waiting;
    let (section, what) = match casualties.cause {
        Disaster::Earthquake => ("earthquakes", "earthquake"),
        Disaster::Storm => ("storms", "storm"),
        Disaster::Flood => ("floods", "flood"),
    };
    let mut parts = Vec::new();
    if hurt > 0 {
        let who = plural(hurt, "person", "people");
        let wait = if hurt == 1 { "waits" } else { "wait" };
        parts.push(format!(
            "{who} hurt by the {what} still {wait} for an ambulance."
        ));
    }
    if fires > 0 {
        let burn = if fires == 1 { "burns" } else { "burn" };
        parts.push(format!("{} still {burn}.", plural(fires, "fire", "fires")));
    }
    (!parts.is_empty()).then(|| (section, parts.join(" ")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_row_says_what_became_of_those_who_were_hurt() {
        let help = Help {
            helped: 3,
            waiting: 2,
            missed: 0,
        };
        let text = |help| row("People hurt", help).map(|it| super::super::rows::rows_html([&it]));
        assert!(text(help).unwrap().contains("5 · 3 got help · 2 waiting"));
        assert!(text(Help::default()).is_none());
    }

    #[test]
    fn nobody_is_hurt_without_a_disaster() {
        let city = City::living().ok().unwrap();
        assert!(news(&city).is_none());
        assert!(rows(&city, Disaster::Earthquake).is_empty());
    }
}
