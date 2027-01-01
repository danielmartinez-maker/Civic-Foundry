//! Storms, what they may break, and crews that stand by.

use prism_city::casualties::Disaster;
use prism_city::city::City;
use prism_city::storms::risk;
use prism_city::utilities::Utility;

use super::rows::{Row, capitalized, money, percent, rows_html};
use super::weather::ticks;
use super::{casualties, escape};

/// What people know of the storm of now or the next one. `None` if there is nothing to say.
pub fn news(city: &City) -> Option<String> {
    let (storm, is_here) = match city.storm() {
        Some(storm) => (storm, true),
        None => (city.coming_storm()?, false),
    };
    let strength = if storm.strength < 0.75 {
        "storm"
    } else {
        "severe storm"
    };
    Some(if is_here {
        format!(
            "{} for another {}. Trees may fall onto streets, parks suffer, and worn power stations and water plants may break down.",
            capitalized(strength),
            ticks(storm.end - city.tick)
        )
    } else {
        let advice = if city.storm_crews().is_on_call() {
            "Overhaul worn power stations and water plants. Crews will stand by."
        } else {
            "Overhaul worn power stations and water plants, or have crews stand by."
        };
        format!(
            "A {strength} comes in {} and lasts {}. {advice}",
            ticks(storm.start - city.tick),
            ticks(storm.end - storm.start)
        )
    })
}

/// What to say of streets with fallen trees, and where the first is. `None` without any.
pub fn blocked(city: &City) -> Option<(usize, String)> {
    let trees = city.fallen_trees();
    let first = trees.first()?.cell;
    let count = trees.len();
    let text = if count == 1 {
        "A fallen tree blocks a street.".to_owned()
    } else {
        format!("Fallen trees block {count} streets.")
    };
    Some((first, text))
}

/// The one that a storm breaks first, if there is any that can break.
fn weakest(city: &City) -> Option<&Utility> {
    let all = city.utilities().list().iter();
    let whole = all.filter(|it| it.kind.can_break() && !it.health.is_broken());
    whole.min_by(|a, b| a.health.condition.total_cmp(&b.health.condition))
}

pub fn html(city: &City) -> String {
    let mut rows = vec![Row::new(
        "Streets blocked by trees",
        city.fallen_trees().len().to_string(),
    )];
    rows.extend(casualties::rows(city, Disaster::Storm));
    if let Some(weakest) = weakest(city) {
        let condition = weakest.health.condition;
        rows.push(Row::new(
            format!("Most worn: a {}", weakest.kind.label()),
            format!("{} condition", percent(condition / 100.0)),
        ));
        rows.push(Row::new(
            "Chance that the worst storm breaks it",
            percent(risk(condition)),
        ));
    }
    let news = news(city).unwrap_or_else(|| "No storm in sight.".to_owned());
    format!(
        r#"<p class="legend" role="status">{}</p>{}"#,
        escape(&news),
        rows_html(&rows)
    )
}

/// What crews that stand by do and cost.
pub fn crews(city: &City) -> String {
    let cost = money(city.storm_crew_cost());
    if city.storm_crews().is_on_call() {
        format!(
            "In storms, crews clear streets four times and repair three times as fast. That costs {cost} in every 10 ticks of a storm."
        )
    } else {
        format!(
            "Crews could stand by in storms, to clear streets four times and repair three times as fast. That would cost {cost} in every 10 ticks of a storm."
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::alerts::{Remedy, alerts};
    use crate::inspect;

    fn told(city: &City, start: &str) -> Vec<&'static str> {
        let names = alerts(city).into_iter().map(|it| it.name);
        names.filter(|it| it.starts_with(start)).collect()
    }

    /// The town, moved on to the notice of its first storm.
    fn warned() -> City {
        let mut city = City::living().ok().unwrap();
        while city.coming_storm().is_none() {
            city.tick += 1;
        }
        city
    }

    #[test]
    fn players_hear_of_a_storm_and_what_to_do() {
        let calm = City::living().ok().unwrap();
        assert_eq!(news(&calm), None);
        assert!(html(&calm).contains("No storm in sight."));
        assert!(told(&calm, "storm").is_empty());

        let mut city = warned();
        let text = news(&city).unwrap();
        assert!(text.contains("storm comes in 50 ticks"), "{text}");
        assert!(text.contains("or have crews stand by"), "{text}");
        city.put_crews_on_call(true);
        assert!(news(&city).unwrap().contains("Crews will stand by."));
        assert_eq!(told(&city, "storm"), ["storm-forecast"]);
        while city.storm().is_none() {
            city.tick += 1;
        }
        let text = news(&city).unwrap();
        assert!(text.contains("torm for another "), "{text}");
        assert_eq!(told(&city, "storm"), ["storm"]);
    }

    #[test]
    fn players_find_the_trees_on_streets() {
        let mut city = warned();
        assert_eq!(blocked(&city), None);
        for _ in 0..20 {
            while city.storm().is_none() {
                city.tick += 1;
            }
            while city.storm().is_some() && city.fallen_trees().is_empty() {
                city.prepare_streets(city.tick + 1);
            }
            if !city.fallen_trees().is_empty() {
                break;
            }
        }
        let (cell, text) = blocked(&city).expect("a tree in twenty storms");
        assert!(text.contains("block"), "{text}");
        let alerts = alerts(&city);
        let alert = alerts.iter().find(|it| it.name == "fallen-trees").unwrap();
        assert_eq!(alert.remedy, Remedy::Place(cell));
        let lines = inspect::cell(&city, cell).lines;
        let tree = lines.iter().find(|it| it.contains("fallen tree"));
        assert!(tree.is_some(), "{lines:?}");
    }

    #[test]
    fn players_see_what_a_storm_may_break() {
        let city = City::living().ok().unwrap();
        let mut save = serde_json::to_value(city.saved()).unwrap();
        let all = city.utilities().list().iter();
        let station = all.clone().find(|it| it.kind.can_break()).unwrap();
        save["utilityCondition"] =
            serde_json::json!([{ "facilityId": station.id, "condition": 50.0 }]);
        let city = City::load(save.to_string().as_bytes()).unwrap();
        let html = html(&city);
        assert!(html.contains("50% condition"), "{html}");
        // Three checks with a chance of 12.5% each.
        assert!(html.contains("33%"), "{html}");
        let lines = inspect::cell(&city, station.cell).lines;
        assert!(
            lines
                .iter()
                .any(|it| it.contains("worst storm") && it.contains("33%")),
            "{lines:?}"
        );
        assert!(crews(&city).starts_with("Crews could"));
    }
}
