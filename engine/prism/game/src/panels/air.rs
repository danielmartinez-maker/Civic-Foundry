//! How dirty the air is, what makes it so, and what helps.

use prism_city::air::{Air, BAD, Dirt, FILTERED};
use prism_city::city::City;
use prism_city::spreading::Flows;

use super::rows::{Row, capitalized, percent, rows_html};
use crate::numbers::whole;

/// From this share of the residents in bad air on, players are told.
const MANY: f64 = 0.2;
/// The air is fair from here on, and very bad from the second on.
const FAIR: f64 = 15.0;
const VERY_BAD: f64 = 60.0;

fn name(dirt: Dirt) -> &'static str {
    match dirt {
        Dirt::Factories => "factories",
        Dirt::Stations => "Gas power stations",
        Dirt::Traffic => "cars and trucks",
        Dirt::Waste => "waste depots",
    }
}

/// An index of the air in a word.
fn quality(index: f64) -> &'static str {
    if index < FAIR {
        "clean"
    } else if index < BAD {
        "fair"
    } else if index < VERY_BAD {
        "bad"
    } else {
        "very bad"
    }
}

fn list(sources: &[(Dirt, f64)], most: usize) -> String {
    let sources = sources.iter().take(most);
    let sources: Vec<_> = sources
        .map(|&(dirt, part)| format!("{} ({})", name(dirt), percent(part)))
        .collect();
    sources.join(" · ")
}

pub fn html(city: &City) -> String {
    let wind = Row::new(
        "Wind this season",
        format!("From the {}", city.wind().name()),
    );
    let breathing = city.breathing(city.air());
    if breathing.residents <= 0.0 {
        return rows_html(&[wind]);
    }
    let mut rows = vec![
        Row::new(
            "Air at home",
            format!(
                "{}, {} of 100",
                capitalized(quality(breathing.mean)),
                whole(breathing.mean)
            ),
        ),
        Row::new(
            "In bad air",
            format!(
                "{} of {} residents ({})",
                whole(breathing.in_bad_air),
                whole(breathing.residents),
                percent(breathing.in_bad_air / breathing.residents)
            ),
        ),
    ];
    if !breathing.sources.is_empty() {
        rows.push(Row::new(
            "What makes it dirty",
            capitalized(&list(&breathing.sources, breathing.sources.len())),
        ));
    }
    if let Some(went) = where_it_went(city.air().went()) {
        rows.push(Row::new("Where it went", went));
    }
    rows.push(wind);
    rows_html(&rows)
}

/// What took the dirt out of the air in the last round, the most first.
fn where_it_went(went: Flows) -> Option<String> {
    let ways = [
        ("fell to the ground", went.fell),
        ("washed out by rain", went.washed),
        ("taken by trees", went.taken),
        ("blown off the map", went.left),
    ];
    let gone = went.gone();
    let mut ways: Vec<_> = ways.into_iter().filter(|it| it.1 > 0).collect();
    ways.sort_by_key(|&(_, amount)| std::cmp::Reverse(amount));
    let ways = ways
        .into_iter()
        .map(|(name, amount)| format!("{} {name}", percent(amount as f64 / gone as f64)));
    (gone > 0).then(|| ways.collect::<Vec<_>>().join(" · "))
}

/// What a rule for filters does.
pub fn filters(city: &City) -> String {
    let less = percent(1.0 - FILTERED);
    if city.has_factory_filters() {
        format!(
            "Factories have to filter what they emit. That is {less} less, and costs them money for each worker."
        )
    } else {
        format!("Filters would take {less} from what factories emit, and cost their owners money.")
    }
}

/// What players should know if many live in bad air.
pub fn news(city: &City) -> Option<String> {
    let breathing = city.breathing(city.air());
    let share = breathing.in_bad_air / f64::max(1.0, breathing.residents);
    let is_bad = share >= MANY;
    is_bad.then(|| {
        format!(
            "{} of the residents live in bad air, mostly from {}. They need doctors more often.",
            percent(share),
            breathing.sources.first().map_or("", |it| name(it.0))
        )
    })
}

/// What the Inspector says of a place.
pub fn at(air: &Air, cell: usize) -> String {
    let index = air.index(cell);
    let sources = list(&air.sources(cell), 2);
    let from = if index < 1.0 {
        String::new()
    } else {
        format!(", from {sources}")
    };
    format!("Air: {}, {} of 100{from}", quality(index), whole(index))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::overlays::{Layer, Overlay, View};

    fn town(ticks: u64) -> City {
        let mut city = City::living().ok().unwrap();
        for _ in 0..ticks {
            city.step().unwrap();
        }
        city
    }

    #[test]
    fn players_read_how_the_air_is_and_why() {
        let city = town(250);
        let text = html(&city);
        for part in [
            "Air at home",
            "In bad air",
            "Where it went",
            "fell to the ground",
            "Gas power stations",
            "From the",
        ] {
            assert!(text.contains(part), "{part}: {text}");
        }
        let empty = City::starter().ok().unwrap();
        assert!(!html(&empty).contains("Air at home"));
        assert_eq!(news(&empty), None);
    }

    #[test]
    fn players_read_where_dirt_went() {
        let went = Flows {
            came: 9,
            fell: 6,
            washed: 0,
            taken: 1,
            left: 3,
        };
        assert_eq!(
            where_it_went(went).unwrap(),
            "60% fell to the ground · 30% blown off the map · 10% taken by trees"
        );
        assert_eq!(where_it_went(Flows::default()), None);
    }

    #[test]
    fn players_read_what_filters_do() {
        let mut city = town(0);
        assert!(filters(&city).starts_with("Filters would take 60%"));
        city.require_factory_filters(true);
        assert!(filters(&city).starts_with("Factories have to"));
    }

    #[test]
    fn the_map_and_the_inspector_say_the_same() {
        let city = town(250);
        let view = View::named(Layer::Service, "air").expect("a view");
        let overlay = Overlay::of(&city, view);
        assert!(!overlay.marks.is_empty());
        assert!(
            overlay
                .marks
                .iter()
                .all(|it| (0.0..=1.0).contains(&it.value))
        );
        let noise = View::named(Layer::Service, "noise").expect("a view");
        assert!(!Overlay::of(&city, noise).marks.is_empty());
        let home = *city.buildings().on_lots().keys().next().unwrap();
        let air = at(city.air(), home);
        let lines = crate::inspect::cell(&city, home).lines;
        assert!(lines.contains(&air), "{lines:?}");
    }
}
