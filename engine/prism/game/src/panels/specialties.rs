//! What a city is known for, and the trade that it promotes.

use prism_city::city::City;
pub use prism_city::specialties::TRADES;
use prism_city::specialties::{CollegePartnership, GAIN, PROMOTION_PRICE};

use prism_domain::economy::Sector;

use super::economy::sector_name;
use super::rows::{Row, money, percent, rows_html};
use crate::numbers::whole;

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

/// What people elsewhere call a city that is known for a trade.
fn nickname(sector: Sector) -> Option<&'static str> {
    Some(match sector {
        Sector::FoodProcessing => "Bread Town",
        Sector::ConstructionMaterials => "Brick Town",
        Sector::SteelMetals => "Steel City",
        Sector::Machinery => "Machine Town",
        Sector::Automotive => "Motor City",
        Sector::LogisticsWarehousing => "Freight Town",
        Sector::Wholesale => "Market Town",
        _ => return None,
    })
}

/// How the city is called, and who comes because of it.
fn fame(city: &City) -> String {
    let specialties = city.specialties();
    let Some(name) = specialties.famous_for().and_then(nickname) else {
        return String::new();
    };
    format!(
        r#"<p class="legend">People call it {name}. Its trades bring as many visitors to hotels as {} shops.</p>"#,
        whole(specialties.sights())
    )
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
        r#"<p class="legend">{text}A trade in which many people work gets up to {} better over the years, and draws new firms. Cities forget it only slowly.</p>{}{}"#,
        percent(GAIN),
        fame(city),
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
        assert!(!text.contains("People call it"));
    }

    #[test]
    fn a_famous_city_has_a_name_and_visitors() {
        for &trade in &TRADES {
            assert!(nickname(trade).is_some(), "{trade:?}");
        }
        let city = City::living().ok().unwrap();
        let mut save = serde_json::to_value(city.saved()).unwrap();
        save["specialties"] = serde_json::json!({ "known": { "steel_metals": 0.6 } });
        let famous = City::load(save.to_string().as_bytes()).ok().unwrap();
        let text = html(&famous);
        assert!(text.contains("People call it Steel City."), "{text}");
        assert!(text.contains("as 9 shops"), "{text}");
        assert!(famous.interest().visitors() > city.interest().visitors());
    }
}
