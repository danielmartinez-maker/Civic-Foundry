//! What the city pays for culture, and what grows from it.

use prism_city::city::City;
use prism_city::culture::{Funding, MONTH_GROWTH, TRADITIONS_HELP, in_the_end, price, relief};

use super::rows::{Row, money, percent, rows_html};
use super::weather::ticks;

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

/// When the month of culture is, and what it costs and brings.
pub fn month(city: &City) -> String {
    let cost = money(city.culture_month_cost());
    let what = format!(
        "It costs {cost}, draws visitors and makes traditions {} stronger.",
        percent(MONTH_GROWTH)
    );
    match city.culture().until_month(city.tick) {
        None => format!("The city could hold a month of culture each year. {what}"),
        Some(0) => format!("The month of culture is on. {what}"),
        Some(left) => format!(
            "The next month of culture begins in {}. {what}",
            ticks(left)
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use prism_city::culture::CultureMonth;

    #[test]
    fn players_read_when_the_month_of_culture_is() {
        let mut city = City::living().ok().unwrap();
        assert!(month(&city).starts_with("The city could hold"));
        city.plan_culture_month(Some(CultureMonth::Spring)).unwrap();
        let left = 200 - city.tick;
        assert!(
            month(&city).contains(&format!("begins in {left} ticks")),
            "{}",
            month(&city)
        );
        while city.tick < 200 {
            city.step().ok().unwrap();
        }
        assert!(month(&city).starts_with("The month of culture is on."));
    }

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
        city.fund_culture(Funding::Generous);
        for _ in 0..1_200 {
            city.step().ok().unwrap();
        }
        let text = status(&city);
        assert!(text.contains("$1.20 for each resident") && text.contains("Traditions take away"));
        assert!(html(&city).contains("Strong"), "{}", html(&city));
    }
}
