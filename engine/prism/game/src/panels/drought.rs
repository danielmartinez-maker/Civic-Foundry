//! Droughts, how much water the city has in one, and saving water.

use prism_city::city::City;
use prism_city::city::droughts::WaterOutlook;
use prism_city::droughts::yield_left;
use prism_city::utilities::UtilityKind;
use prism_city::water::SourceKind;

use super::escape;
use super::rows::{Row, percent, rows_html};
use super::weather::ticks;
use crate::numbers::grouped;

fn units(outlook: WaterOutlook) -> String {
    let [makes, needs] = [outlook.makes, outlook.needs].map(|it| grouped(it as f64, 0, 0));
    format!("{makes} / {needs} units")
}

/// What people know of the drought of now or the next one. `None` if there is nothing to
/// say, or if the city has no water plants.
pub fn news(city: &City) -> Option<String> {
    let drought = city.drought().or_else(|| city.coming_drought())?;
    if city.utilities().of_kind(UtilityKind::Water).is_empty() {
        return None;
    }
    let outlook = city.water_outlook(Some(drought.dryness));
    let advice = if outlook.makes >= outlook.needs {
        "That is enough for now."
    } else if city.is_saving_water() {
        "Build more water plants, best at a lake."
    } else {
        "Make everyone save water, or build more water plants, best at a lake."
    };
    let [makes, needs] = [outlook.makes, outlook.needs].map(|it| grouped(it as f64, 0, 0));
    Some(if drought.start > city.tick {
        format!(
            "A drought comes in {} and lasts {}. Water plants will make {makes} units, and the city needs {needs}. {advice}",
            ticks(drought.start - city.tick),
            ticks(drought.end - drought.start)
        )
    } else {
        format!(
            "Drought for another {}. Water plants make {makes} units, and the city needs {needs}. {advice}",
            ticks(drought.end - city.tick)
        )
    })
}

pub fn html(city: &City) -> String {
    let rows = [
        Row::new("Water made / needed", units(city.water_outlook(None))),
        Row::new("In the worst drought", units(city.water_outlook(Some(1.0)))),
    ];
    let news = news(city).unwrap_or_else(|| "No drought in sight.".to_owned());
    let mut html = format!(
        r#"<p class="legend" role="status">{}</p>{}"#,
        escape(&news),
        rows_html(&rows)
    );
    if city.is_reserving_drought_sources() {
        html.push_str("<p class=\"legend\">The forecasts include the drought source reserve.</p>");
    }
    html
}

/// What saving water does.
pub fn saving(city: &City) -> &'static str {
    if city.is_saving_water() {
        "Everyone uses about a fifth less water. Residents do not like that."
    } else {
        "Everyone could use about a fifth less water, but residents would not like that."
    }
}

/// Where a plant takes its water from, and what is left of that in a drought.
pub fn source(city: &City, kind: Option<SourceKind>) -> String {
    let name = match kind {
        Some(SourceKind::Lake) => "a lake",
        Some(SourceKind::River) => "a river",
        Some(SourceKind::Channel) => "a small stream",
        None => "a well",
    };
    let left = |dryness| percent(yield_left(kind, dryness));
    let now = match city.drought() {
        Some(drought) => format!(
            "{} of its water is left in this drought",
            left(drought.dryness)
        ),
        None => format!("{} of its water is left in the worst drought", left(1.0)),
    };
    format!("Takes water from {name}: {now}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::alerts::alerts;

    #[test]
    fn players_hear_of_a_drought_and_what_to_do() {
        let mut city = City::living().ok().unwrap();
        assert_eq!(news(&city), None);
        assert!(html(&city).contains("No drought in sight."));
        let told = |city: &City| {
            let alerts = alerts(city).into_iter();
            let mut names = alerts
                .map(|it| it.name)
                .filter(|it| it.starts_with("drought"));
            names.next()
        };
        while city.coming_drought().is_none() {
            city.tick += 1;
        }
        let text = news(&city).unwrap();
        assert!(text.starts_with("A drought comes in 100 ticks"), "{text}");
        assert_eq!(told(&city), Some("drought-forecast"));
        while city.drought().is_none() {
            city.tick += 1;
        }
        let text = news(&city).unwrap();
        assert!(text.starts_with("Drought for another "), "{text}");
        assert_eq!(told(&city), Some("drought"));
    }

    #[test]
    fn players_see_what_the_worst_drought_would_do() {
        let mut city = City::living().ok().unwrap();
        let html = html(&city);
        assert!(html.contains("450 / 300 units"), "{html}");
        assert!(html.contains("180 / 300 units"), "{html}");
        assert!(saving(&city).contains("could use"));
        city.save_water(true);
        assert!(!saving(&city).contains("could use"));
        assert_eq!(
            source(&city, Some(SourceKind::River)),
            "Takes water from a river: 55% of its water is left in the worst drought"
        );
    }
}
