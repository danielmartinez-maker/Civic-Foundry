//! The weather of now, and heat waves.

use prism_city::city::City;
use prism_city::heat_waves::{HeatRisk, HeatWave};

use super::escape;
use super::rows::{Row, percent, rows_html};
use crate::inspect::season_name;
use crate::numbers::{fixed, grouped};

fn ticks(count: u64) -> String {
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
