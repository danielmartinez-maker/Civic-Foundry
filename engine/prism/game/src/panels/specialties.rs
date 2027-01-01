//! What a city is known for, and the trade that it promotes.

use prism_city::city::City;
use prism_city::specialties::{CollegePartnership, GAIN, PROMOTION_PRICE, TRADES};
use prism_domain::economy::Sector;

use super::economy::sector_name;
use super::rows::{Row, money, percent, rows_html};

/// How many trades players see.
const SHOWN: usize = 4;

/// The value of a choice in the page.
pub fn choice(sector: Option<Sector>) -> String {
    let at = sector.and_then(|sector| TRADES.iter().position(|&it| it == sector));
    at.map_or("none".to_owned(), |at| at.to_string())
}

/// The trade of a choice. `None` if there is no such choice.
pub fn of_choice(value: &str) -> Option<Option<Sector>> {
    if value == "none" {
        return Some(None);
    }
    let at: usize = value.parse().ok()?;
    TRADES.get(at).map(|&it| Some(it))
}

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
    let partnership = city.college_partnership();
    if let Some(CollegePartnership::Active(learning)) = partnership {
        return format!(
            "Fairs and courses cost {price} a month: {name}. College partnership active: {} staffed firms and {} local jobs ({} in this trade citywide). The city learns at {:.2} times the normal rate while it is gaining know-how.",
            learning.firms,
            learning.local_jobs,
            learning.trade_jobs,
            learning.pace()
        );
    }
    let heard = match partnership {
        Some(CollegePartnership::ResearchStarting) => {
            " The partnership starts after the college builds some research knowledge."
        }
        Some(CollegePartnership::NoStaffedCluster) => {
            " A college partnership needs two staffed firms of this trade less than 10 cells from the college and each other."
        }
        _ => "",
    };
    let mut firms = city.economy().firms();
    if firms.any(|it| it.is_open() && it.sector() == sector) {
        format!(
            "Fairs and courses cost {price} a month. The city learns twice as fast: {name}.{heard}"
        )
    } else {
        format!(
            "Fairs and courses cost {price} a month, but no firm here does this: {name}.{heard}"
        )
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

    #[test]
    fn every_trade_has_a_choice() {
        for sector in TRADES.map(Some).into_iter().chain([None]) {
            assert_eq!(of_choice(&choice(sector)), Some(sector));
        }
        for value in ["", "7", "-1", "steel"] {
            assert_eq!(of_choice(value), None);
        }
    }
}
