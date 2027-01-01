//! What a city is known for, and the trade that it promotes.

use prism_city::city::City;
pub use prism_city::specialties::TRADES;
use prism_city::specialties::{GAIN, PROMOTION_PRICE};

use super::economy::sector_name;
use super::rows::{Row, money, percent, rows_html};

/// How many trades players see.
const SHOWN: usize = 4;

fn renown(known: f64) -> &'static str {
    match known {
        0.75.. => "Famous",
        0.5.. => "Well known",
        0.25.. => "Known",
        0.05.. => "Some know-how",
        _ => "First steps",
    }
}

pub fn html(city: &City) -> String {
    let specialties = city.specialties();
    let known = specialties.known();
    let text = if known.is_empty() {
        "This city is known for nothing yet. "
    } else {
        ""
    };
    let rows = known.iter().take(SHOWN).map(|&(sector, value)| {
        let gain = percent(value * GAIN);
        let value = match gain.as_str() {
            "0%" => renown(value).to_owned(),
            _ => format!("{}, {gain} more output", renown(value)),
        };
        Row::new(sector_name(sector), value)
    });
    format!(
        r#"<p class="legend">{text}A trade in which many people work gets up to {} better over the years, and draws new firms. Cities forget it only slowly.</p>{}"#,
        percent(GAIN),
        rows_html(&rows.collect::<Vec<_>>())
    )
}

/// What promotion does and costs.
pub fn status(city: &City) -> String {
    let price = money(PROMOTION_PRICE);
    let Some(sector) = city.specialties().promoted() else {
        return format!(
            "The city promotes no trade. Fairs and courses for one would cost {price} a month, and the city would learn it twice as fast."
        );
    };
    let name = sector_name(sector);
    let mut firms = city.economy().firms();
    if firms.any(|it| it.is_open() && it.sector() == sector) {
        format!("Fairs and courses cost {price} a month. The city learns twice as fast: {name}.")
    } else {
        format!("Fairs and courses cost {price} a month, but no firm here does this: {name}.")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn players_read_what_their_city_is_known_for() {
        let mut city = City::living().ok().unwrap();
        assert!(html(&city).contains("known for nothing yet"));
        assert!(status(&city).contains("would cost $300 a month"));
        for _ in 0..600 {
            city.step().ok().unwrap();
        }
        let text = html(&city);
        assert!(text.contains("<strong>First steps</strong>") && !text.contains(" 0% more"));
        let sector = city.specialties().known()[0].0;
        city.promote_trade(Some(sector));
        assert!(status(&city).contains("learns twice as fast"));
    }
}
