//! What the city pays for culture, and what grows from it.

use prism_city::city::City;
use prism_city::culture::{Funding, TRADITIONS_HELP, in_the_end, price, relief};

use super::rows::{Row, money, percent, rows_html};

/// How strong traditions are.
fn strength(strength: f64) -> &'static str {
    match strength {
        it if it <= 0.0 => "None",
        it if it < 0.15 => "First steps",
        it if it < 0.4 => "Growing",
        it if it < 0.75 => "Strong",
        _ => "Known far beyond the city",
    }
}

/// The districts with traditions, the strongest first.
pub fn html(city: &City) -> String {
    let mut districts: Vec<_> = city.culture().districts().collect();
    districts.sort_by(|a, b| b.1.total_cmp(&a.1));
    if districts.is_empty() {
        return r#"<p class="legend">No district has traditions yet.</p>"#.to_owned();
    }
    let rows: Vec<_> = districts
        .into_iter()
        .map(|(at, it)| Row::new(format!("District {}", at + 1), strength(it)))
        .collect();
    rows_html(&rows)
}

/// What it costs and changes.
pub fn status(city: &City) -> String {
    let funding = city.culture().funding();
    let now = relief(city.traditions());
    let mut text = if funding == Funding::None {
        "The city pays nothing for culture.".to_owned()
    } else {
        format!(
            "Culture costs {} a month, ${:.2} for each resident.",
            money(city.culture_cost(funding)),
            price(funding)
        )
    };
    if now > 0.0 {
        text += &format!(
            " Traditions take away {} of what weighs on people now, and more visitors want to come.",
            percent(now)
        );
    }
    let offers = [Funding::Some, Funding::Generous].map(|it| {
        format!(
            "{} a month could bring that to {} over the years",
            money(city.culture_cost(it)),
            percent(relief(in_the_end(it)))
        )
    });
    if funding == Funding::None {
        text += &format!(
            " Traditions take away up to {} of what weighs on people, and draw visitors. {}, and {}.",
            percent(TRADITIONS_HELP),
            offers[0],
            offers[1]
        );
    }
    text
}

/// The funding with this name on the page.
pub fn choice(name: &str) -> Option<Funding> {
    match name {
        "none" => Some(Funding::None),
        "some" => Some(Funding::Some),
        "generous" => Some(Funding::Generous),
        _ => None,
    }
}

pub fn name(funding: Funding) -> &'static str {
    match funding {
        Funding::None => "none",
        Funding::Some => "some",
        Funding::Generous => "generous",
    }
}

/// What the player reads after a choice.
pub fn chosen(funding: Funding) -> &'static str {
    match funding {
        Funding::None => "The city no longer pays for culture. Traditions fade slowly.",
        Funding::Some => "Clubs and choirs get some money from the city.",
        Funding::Generous => "Clubs, choirs and theater groups get a lot of money from the city.",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use prism_city::culture::FUNDINGS;

    #[test]
    fn players_read_what_culture_costs_and_where_it_grows() {
        let mut city = City::living().ok().unwrap();
        assert!(html(&city).contains("No district has traditions yet."));
        let offer = status(&city);
        assert!(offer.starts_with("The city pays nothing"), "{offer}");
        assert!(
            offer.contains("bring that to 10% over the years"),
            "{offer}"
        );
        for funding in FUNDINGS {
            assert_eq!(choice(name(funding)), Some(funding));
        }
        city.fund_culture(Funding::Generous);
        for _ in 0..1_200 {
            city.step().ok().unwrap();
        }
        let text = status(&city);
        assert!(text.contains("$1.20 for each resident") && text.contains("Traditions take away"));
        assert!(html(&city).contains("Strong"), "{}", html(&city));
    }
}
