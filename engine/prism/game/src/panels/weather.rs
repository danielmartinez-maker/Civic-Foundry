//! The weather of now, and heat waves.

use prism_city::city::City;
use prism_city::cooling_centers::ROUNDS_PER_MONTH;
use prism_city::heat_waves::{HeatRisk, HeatWave};

use super::escape;
use super::rows::{Row, money, percent, rows_html};
use crate::inspect::season_name;
use crate::numbers::{fixed, grouped};

pub(super) fn ticks(count: u64) -> String {
    let plural = if count == 1 { "" } else { "s" };
    format!("{} tick{plural}", grouped(count as f64, 0, 0))
}

/// What people know of the heat wave of now or the next one. `None` if there is nothing to
/// say.
pub fn heat_wave(city: &City) -> Option<String> {
    let hotter = |wave: &HeatWave| fixed(wave.degrees, 1);
    if let Some(wave) = city.heat_wave() {
        return Some(format!(
            "Heat wave: {} °C hotter than usual for another {}. Cooling takes more power, and more people need healthcare.",
            hotter(&wave),
            ticks(wave.end - city.tick)
        ));
    }
    let wave = city.coming_heat_wave()?;
    Some(format!(
        "A heat wave comes in {}: {} °C hotter than usual for {}. Have power and healthcare to spare.",
        ticks(wave.start - city.tick),
        hotter(&wave),
        ticks(wave.end - wave.start)
    ))
}

/// How the heat is for those who live somewhere.
pub fn risk(risk: &HeatRisk) -> String {
    format!(
        "{} · {} °C · {} are 65 or older",
        percent(risk.score),
        fixed(risk.celsius, 1),
        percent(risk.seniors)
    ) + &sheltered(risk)
}

fn sheltered(risk: &HeatRisk) -> String {
    if risk.sheltered == 0.0 {
        return String::new();
    }
    format!(" · {} find a cooling center", percent(risk.sheltered))
}

/// Which buildings can take people in from the heat, how many come, and what that costs.
pub fn centers(city: &City) -> String {
    let refuge = city.refuge();
    if refuge.centers.is_empty() {
        return "Schools, fire stations and police stations can be cooling centers. The city has none of them.".to_owned();
    }
    let places: f64 = refuge.centers.iter().map(|it| it.places).sum();
    let people = city.population();
    let cost = money(refuge.cost() * ROUNDS_PER_MONTH);
    let (visitors, people) = (grouped(refuge.visitors(), 0, 0), grouped(people, 0, 0));
    let places = grouped(places, 0, 0);
    let is_open = city.cooling_centers().is_open();
    if is_open && city.heat_wave().is_some() {
        return format!(
            "Open now: {visitors} of {people} residents are in cooling centers, which have room for {places}. That costs {cost} a month."
        );
    }
    let state = if is_open { "will" } else { "could" };
    format!(
        "In a heat wave, {visitors} of {people} residents {state} find a place within a walk. The city has room for {places}. That costs {cost} a month while it is hot."
    )
}

/// What a public building does for people in the heat. `None` if it has no room for them.
pub fn center(city: &City, cell: usize) -> Option<String> {
    let refuge = city.refuge();
    let center = refuge.centers.iter().find(|it| it.cell == cell)?;
    let state = match (city.cooling_centers().is_open(), city.heat_wave()) {
        (false, _) => "closed",
        (true, None) => "opens in heat waves",
        (true, Some(_)) if center.visitors > 0.0 => "open",
        (true, Some(_)) => "closed, as nobody nearby needs it",
    };
    Some(format!(
        "Cooling center: {state} · {} of {} places needed",
        grouped(center.visitors, 0, 0),
        grouped(center.places, 0, 0)
    ))
}

/// How much the climate has changed.
fn climate(city: &City) -> String {
    let (warmer, extremes) = city.climate_change();
    if warmer < 0.05 {
        return "As in the first year".to_owned();
    }
    format!(
        "{} °C warmer than in the first year. Heat waves, droughts, storms and floods come {} more often",
        fixed(warmer, 1),
        percent(extremes - 1.0)
    )
}

pub fn html(city: &City) -> String {
    let (weather, wetness) = city.weather();
    let risks = city.heat_risks();
    let scores = risks.values().map(|it| it.score);
    let highest = scores.clone().fold(0.0, f64::max);
    let average = scores.sum::<f64>() / f64::max(1.0, risks.len() as f64);
    let when = if city.heat_wave().is_some() {
        "now"
    } else {
        "if a heat wave came"
    };
    let rows = [
        Row::new(
            format!("Regional air in {}", season_name(weather.season)),
            fixed(weather.reference_temperature, 1) + " °C",
        ),
        Row::new("Climate", climate(city)),
        Row::new("Surface wetness", percent(wetness)),
        Row::new(
            format!("Average heat risk at home {when}"),
            percent(average),
        ),
        Row::new(
            format!("Highest heat risk at home {when}"),
            percent(highest),
        ),
    ];
    let news = heat_wave(city).unwrap_or_else(|| "No heat wave in sight.".to_owned());
    format!(
        r#"<p class="legend" role="status">{}</p>{}"#,
        escape(&news),
        rows_html(&rows)
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::alerts::alerts;

    #[test]
    fn players_see_how_the_climate_changes() {
        let mut city = City::living().ok().unwrap();
        assert!(html(&city).contains("As in the first year"));
        city.tick = 600 * 10;
        assert!(html(&city).contains("0.5 °C warmer") && html(&city).contains("10% more often"));
        city.begin(prism_city::difficulty::Difficulty::Sandbox);
        assert!(html(&city).contains("As in the first year"));
    }

    #[test]
    fn players_see_what_cooling_centers_do_and_cost() {
        let mut city = City::living().ok().unwrap();
        let school = city.services().list().iter();
        let school = school.clone().find(|it| it.definition.is_school).unwrap();
        let cell = school.cell;
        assert!(centers(&city).contains("residents could find a place"));
        let shown = center(&city, cell).unwrap();
        assert!(shown.starts_with("Cooling center: closed · "), "{shown}");
        assert_eq!(center(&city, 0), None);
        let highest = |city: &City| {
            let risks = city.heat_risks();
            risks
                .values()
                .map(risk)
                .any(|it| it.contains("find a cooling center"))
        };
        assert!(!highest(&city));
        city.open_cooling_centers(true);
        assert!(highest(&city));
        assert!(centers(&city).contains("residents will find a place"));
        while city.heat_wave().is_none() {
            city.step().unwrap();
        }
        assert!(centers(&city).starts_with("Open now: "));
    }

    #[test]
    fn players_hear_of_a_heat_wave_before_and_while_it_lasts() {
        let mut city = City::living().ok().unwrap();
        assert!(html(&city).contains("No heat wave in sight."));
        let has = |city: &City, name| alerts(city).iter().any(|it| it.name == name);
        while city.coming_heat_wave().is_none() {
            assert!(!has(&city, "heat-wave-forecast"));
            city.step().unwrap();
            assert!(city.tick < 10_000, "no heat wave");
        }
        assert!(html(&city).contains("A heat wave comes in 60 ticks"));
        assert!(has(&city, "heat-wave-forecast"));
        while city.heat_wave().is_none() {
            city.step().unwrap();
        }
        assert!(html(&city).contains("Heat wave: "));
        assert!(has(&city, "heat-wave") && !has(&city, "heat-wave-forecast"));
    }
}
