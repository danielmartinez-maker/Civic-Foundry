//! Floods, what they put under water, and barriers against them.

use std::collections::BTreeMap;

use prism_city::casualties::Disaster;
use prism_city::city::City;
use prism_city::floods::{DEEP, Flood, HELD_BACK};

use super::rows::{Row, money, rows_html};
use super::weather::ticks;
use super::{casualties, escape};
use crate::numbers::{fixed, plain};

/// How many meters above its bed the water of a severe flood gets at least.
const SEVERE: f64 = 4.5;

fn name(flood: &Flood) -> &'static str {
    if flood.rise < SEVERE {
        "flood"
    } else {
        "severe flood"
    }
}

/// What people know of the flood of now or the next one. `None` if there is nothing to say.
pub fn news(city: &City) -> Option<String> {
    if let Some(flood) = city.flood() {
        let what = if flood.rise < SEVERE {
            "Flood"
        } else {
            "Severe flood"
        };
        return Some(format!(
            "{what} for another {}. Deep water closes streets, stops power stations and water plants, and wears down buildings and parks.",
            ticks(flood.end - city.tick)
        ));
    }
    let flood = city.coming_flood()?;
    let advice = if city.flood_barriers().is_on_call() {
        "Barriers will be put up."
    } else {
        "Raise low ground beside the water, or have barriers put up."
    };
    Some(format!(
        "Rivers and lakes will rise: a {} comes in {} and lasts {}. {advice}",
        name(&flood),
        ticks(flood.start - city.tick),
        ticks(flood.end - flood.start)
    ))
}

/// How many cells with something built, other than streets, are in deep water.
fn buildings(city: &City, depths: &BTreeMap<usize, f64>) -> usize {
    let deep = depths.iter().filter(|&(_, &depth)| depth > DEEP);
    let built = deep.filter(|&(&cell, _)| {
        city.buildings().on_lots().contains_key(&cell)
            || city.services().at(cell).is_some()
            || city.utilities().is_at(cell)
    });
    built.count()
}

pub fn html(city: &City) -> String {
    if !city.is_by_water() {
        return r#"<p class="legend" role="status">There is no river or lake here that could rise.</p>"#
            .to_owned();
    }
    let news = news(city).unwrap_or_else(|| "No flood in sight.".to_owned());
    let mut rows = Vec::new();
    if city.flood().is_some() {
        let now = city.flooded();
        rows.push(Row::new(
            "Street tiles in deep water",
            city.flooded_streets().to_string(),
        ));
        rows.push(Row::new(
            "Buildings in deep water",
            buildings(city, &now).to_string(),
        ));
    }
    rows.extend(casualties::rows(city, Disaster::Flood));
    let risks = city.flood_risks();
    rows.push(Row::new(
        "Street tiles in the worst flood",
        city.streets_at_risk().to_string(),
    ));
    rows.push(Row::new(
        "Buildings in the worst flood",
        buildings(city, &risks).to_string(),
    ));
    format!(
        r#"<p class="legend" role="status">{}</p>{}"#,
        escape(&news),
        rows_html(&rows)
    )
}

/// What barriers do and cost.
pub fn barriers(city: &City) -> String {
    if !city.is_by_water() {
        return "Barriers are of no use here.".to_owned();
    }
    let cost = money(city.flood_barrier_cost());
    let meters = plain(HELD_BACK);
    if city.flood_barriers().is_on_call() {
        format!(
            "In floods, barriers hold back {meters} m of water. That costs {cost} in every 10 ticks of a flood."
        )
    } else {
        format!(
            "Barriers could hold back {meters} m of water in floods. That would cost {cost} in every 10 ticks of a flood."
        )
    }
}

/// What the Inspector says of a place that is under water, or would be.
pub fn at(city: &City, cell: usize) -> Vec<String> {
    let mut lines = Vec::new();
    let meters = |depth: f64| fixed(depth.max(0.1), 1);
    if let Some(&depth) = city.flooded().get(&cell) {
        let effect = if depth <= DEEP {
            ""
        } else if city.roads().cells()[cell].is_some() {
            " The street is closed."
        } else {
            " Nothing works here until it is gone."
        };
        lines.push(format!("Under {} m of water now.{effect}", meters(depth)));
    }
    if let Some(&depth) = city.flood_risks().get(&cell) {
        lines.push(format!(
            "The worst flood puts it under {} m of water.",
            meters(depth)
        ));
    }
    lines
}

#[cfg(test)]
mod tests {
    use prism_city::utilities::UtilityKind;

    use super::*;
    use crate::alerts::{Remedy, alerts};
    use crate::inspect;
    use crate::overlays::{Layer, Overlay, View};

    /// The valley, moved on to the notice of its first flood.
    fn warned() -> City {
        let mut city = City::mountain_valley().ok().unwrap();
        while city.coming_flood().is_none() {
            city.tick += 1;
        }
        city
    }

    /// The same at the height of the first flood that closes a street.
    fn flooded() -> City {
        let mut city = warned();
        while city.flooded_streets() == 0 {
            city.tick += 10;
        }
        city
    }

    fn told(city: &City) -> Vec<(String, Remedy)> {
        let all = alerts(city).into_iter();
        let all = all.map(|it| (it.name.to_owned(), it.remedy));
        all.filter(|it| it.0.starts_with("flood")).collect()
    }

    #[test]
    fn players_hear_of_a_flood_and_what_to_do() {
        let calm = City::mountain_valley().ok().unwrap();
        assert_eq!(news(&calm), None);
        assert!(html(&calm).contains("No flood in sight."));
        assert!(told(&calm).is_empty());

        let mut city = warned();
        let text = news(&city).unwrap();
        assert!(text.contains("flood comes in 60 ticks"), "{text}");
        assert!(text.contains("or have barriers put up"), "{text}");
        let remedy = Remedy::Panel("city", Some("floods"));
        assert_eq!(told(&city), [("flood-forecast".to_owned(), remedy)]);
        assert!(barriers(&city).starts_with("Barriers could"));
        city.put_up_flood_barriers(true);
        assert!(news(&city).unwrap().contains("Barriers will be put up."));
        assert!(barriers(&city).starts_with("In floods"));
        while city.flood().is_none() {
            city.tick += 1;
        }
        assert!(news(&city).unwrap().contains("lood for another "));
        assert_eq!(told(&city), [("flood".to_owned(), remedy)]);
    }

    #[test]
    fn a_city_without_rivers_and_lakes_has_no_floods() {
        let mut city = City::starter().ok().unwrap();
        for _ in 0..600 {
            assert_eq!(news(&city), None);
            city.tick += 10;
        }
        assert!(html(&city).contains("no river or lake"));
        assert!(barriers(&city).contains("no use"));
    }

    #[test]
    fn players_see_where_the_water_is_and_where_it_could_get() {
        let city = flooded();
        assert!(html(&city).contains("Street tiles in deep water"));
        let depths = city.flooded();
        let wet = |it: &(&usize, &f64)| *it.1 > DEEP;
        let road = |it: &(&usize, &f64)| city.roads().cells()[*it.0].is_some();
        let street = depths.iter().filter(wet).find(road).unwrap();
        let (cell, depth) = (*street.0, *street.1);
        let lines = inspect::cell(&city, cell).lines.join("\n");
        let now = format!(
            "Under {} m of water now. The street is closed.",
            fixed(depth, 1)
        );
        assert!(lines.contains(&now), "{lines}");
        assert!(lines.contains("The worst flood puts it under"), "{lines}");

        let view = View::named(Layer::Service, "floods").unwrap();
        let overlay = Overlay::of(&city, view);
        assert_eq!(overlay.marks.len(), city.flood_risks().len());
        assert!(overlay.marks.iter().all(|it| it.label.ends_with(" m")));
        assert!(
            overlay
                .marks
                .iter()
                .all(|it| (0.0..1.0).contains(&it.value))
        );
        let dry = City::starter().ok().unwrap();
        assert!(Overlay::of(&dry, view).marks.is_empty());
    }

    #[test]
    fn players_read_why_nobody_repairs_a_station_under_water() {
        let mut city = City::mountain_valley().ok().unwrap();
        let mut risks: Vec<_> = city.flood_risks().into_iter().collect();
        risks.sort_by(|a, b| b.1.total_cmp(&a.1));
        let width = city.world.terrain().grid.width;
        let mut cells = risks.iter().map(|it| it.0);
        let cell = cells.find(|&cell| {
            let (x, y) = ((cell % width) as f64, (cell / width) as f64);
            city.place_utility(UtilityKind::Power, x, y).is_ok()
        });
        let cell = cell.expect("a place for a station");
        while !city.is_flooded(cell) {
            city.tick += 10;
        }
        city.tick -= 1;
        city.step().unwrap();
        assert!(city.is_flooded(cell));
        let text = "Crews begin once the water is gone.";
        let lines = inspect::cell(&city, cell).lines.join("\n");
        assert!(lines.contains(text), "{lines}");
        assert!(inspect::controls::utility_care(&city, cell).contains(text));
        let alerts = alerts(&city);
        let alert = alerts.iter().find(|it| it.name == "power-breakdown");
        let told = &alert.unwrap().text;
        assert_eq!(
            told,
            &format!("1 power station stopped under water. {text}")
        );
    }
}
