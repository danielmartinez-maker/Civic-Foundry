//! Earthquakes, how soft the ground is, and buildings that are ready for them.

use prism_city::casualties::Disaster;
use prism_city::city::City;
use prism_city::reconstruction::{STRICT_COST, STRONGER_LOSS};

use super::budget::plural;
use super::rows::{Row, money, rows_html};
use super::{casualties, escape};
use crate::numbers::{fixed, whole};

/// From this magnitude on, an earthquake is a strong one.
const STRONG: f64 = 6.0;
/// Ground that shakes so much more or less than usual is worth a word.
const NOTABLE: f64 = 0.05;

/// What people talk about after an earthquake. `None` if there was none lately.
pub fn news(city: &City) -> Option<String> {
    let quake = city.recent_earthquake()?;
    let what = if quake.magnitude < STRONG {
        "An earthquake"
    } else {
        "A strong earthquake"
    };
    Some(format!(
        "{what} of magnitude {} shook the city. It damaged buildings, and can break power stations and water plants and leave rubble on streets.",
        fixed(quake.magnitude, 1)
    ))
}

pub fn html(city: &City) -> String {
    let news = news(city);
    let is_calm = news.is_none();
    let text = news.unwrap_or_else(|| {
        "No earthquake lately. Nobody can tell when the next one comes.".to_owned()
    });
    let mut rows = Vec::new();
    if !is_calm {
        rows.push(Row::new(
            "Streets under rubble",
            city.rubble().len().to_string(),
        ));
    }
    rows.extend(casualties::rows(city, Disaster::Earthquake));
    let ready = city.readiness();
    rows.push(Row::new(
        "Safer buildings",
        format!("{} of {}", ready.safer, ready.buildings),
    ));
    format!(
        r#"<p class="legend" role="status">{}</p>{}"#,
        escape(&text),
        rows_html(&rows)
    )
}

/// What crews do that make buildings safer, and what that costs.
pub fn preparation(city: &City) -> String {
    let ready = city.readiness();
    let left = ready.buildings - ready.safer;
    let less = whole((1.0 - STRONGER_LOSS) * 100.0);
    if ready.buildings == 0 {
        return "There are no buildings yet.".to_owned();
    }
    if left == 0 {
        return format!("Earthquakes and floods do {less}% less damage to all buildings.");
    }
    let what = plural(left, "building", "buildings");
    let cost = money(ready.cost);
    if !city.reconstruction().prepares() {
        format!(
            "Crews could make {what} safer for {cost}, so that earthquakes and floods do {less}% less damage. That takes some time."
        )
    } else if city.can_rebuild() {
        format!("Crews make {what} safer, those at the highest risk first. That costs {cost}.")
    } else {
        "Crews wait, as the city did not pay all its bills of last month.".to_owned()
    }
}

/// What the building code asks of new buildings.
pub fn code(city: &City) -> String {
    let less = whole((1.0 - STRONGER_LOSS) * 100.0);
    let more = whole(STRICT_COST * 100.0);
    if city.reconstruction().strict_since().is_some() {
        format!(
            "Earthquakes and floods do {less}% less damage to buildings planned from now on. They cost {more}% more to build, and their owners pay for it."
        )
    } else {
        format!(
            "New buildings could cost {more}% more, so that earthquakes and floods do {less}% less damage to them. Their owners would pay for it."
        )
    }
}

/// What the Inspector says of the ground of a place where something stands or can stand.
pub fn at(city: &City, cell: usize) -> Option<String> {
    let terrain = city.world.terrain();
    let is_wet = terrain.surface_water[cell] != 0;
    let softness = city.softness_at(cell);
    let percent = whole((softness - 1.0).abs() * 100.0);
    if is_wet || (softness - 1.0).abs() < NOTABLE {
        None
    } else if softness > 1.0 {
        Some(format!(
            "Soft ground: earthquakes shake it {percent}% more than usual."
        ))
    } else {
        Some(format!(
            "Firm ground: earthquakes shake it {percent}% less than usual."
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::alerts::alerts;
    use crate::overlays::{Layer, Overlay, View};

    /// A town right after an earthquake.
    fn shaken() -> City {
        let mut city = City::living().ok().unwrap();
        while city.recent_earthquake().is_none() {
            city.tick += 10;
            assert!(city.tick < 60_000, "no earthquake in a hundred years");
        }
        city
    }

    #[test]
    fn players_hear_of_an_earthquake_and_where_to_look() {
        let calm = City::living().ok().unwrap();
        assert_eq!(news(&calm), None);
        assert!(html(&calm).contains("Nobody can tell when"));
        let told = |city: &City| alerts(city).into_iter().any(|it| it.name == "earthquake");
        assert!(!told(&calm));
        let city = shaken();
        assert!(told(&city));
        assert!(html(&city).contains("of magnitude"));
        assert!(html(&city).contains("Streets under rubble"));
        assert_eq!(crate::news::kind("earthquake"), "earthquake");
    }

    #[test]
    fn players_read_what_safer_buildings_cost() {
        let mut city = City::living().ok().unwrap();
        let cost = money(city.readiness().cost);
        assert!(preparation(&city).contains(&cost));
        assert!(preparation(&city).contains("could make"));
        city.prepare_buildings(true);
        assert!(preparation(&city).starts_with("Crews make"));
        for _ in 0..600 {
            city.step().unwrap();
        }
        assert!(city.readiness().safer > 0);
        let empty = City::starter().ok().unwrap();
        assert_eq!(preparation(&empty), "There are no buildings yet.");
    }

    #[test]
    fn players_read_what_the_building_code_asks() {
        let mut city = City::living().ok().unwrap();
        assert!(code(&city).starts_with("New buildings could cost 3% more"));
        city.require_strong_buildings(true);
        assert!(
            code(&city).contains("do 50% less damage"),
            "{}",
            code(&city)
        );
    }

    #[test]
    fn the_map_shows_where_buildings_are_at_risk() {
        let mut city = City::living().ok().unwrap();
        let view = View::named(Layer::Service, "earthquakes").expect("a view");
        let before = Overlay::of(&city, view);
        assert_eq!(before.marks.len(), city.readiness().buildings);
        city.prepare_buildings(true);
        while city.readiness().safer < city.readiness().buildings {
            city.step().unwrap();
            assert!(city.tick < 3_000, "not all are safer");
        }
        let after = Overlay::of(&city, view);
        let mean = |it: &Overlay| {
            it.marks.iter().fold(0.0, |sum, it| sum + it.value) / it.marks.len() as f64
        };
        assert!(mean(&after) > mean(&before));
    }
}
