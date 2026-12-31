//! When visitors want to come, and what the winter market changes.

use prism_city::city::City;
use prism_city::seasons::{MARKET_PRICE, SEASONS, season_at};
use prism_world::climate::Season;

use super::rows::{Row, integer, money, rows_html};
use crate::inspect::ground::season_name;

fn visitors(count: u32) -> String {
    format!("{} each week", integer(f64::from(count)))
}

/// How many want to come in each season.
pub fn html(city: &City) -> String {
    let now = season_at(city.tick);
    let rows = SEASONS.map(|season| {
        let name = super::rows::capitalized(season_name(season));
        let name = if season == now {
            format!("{name}, now")
        } else {
            name
        };
        let count = city.visitors_in(season, city.has_winter_market());
        let arrival_text = visitors(count);
        let detail = if city.hotels().seasonal_pricing() {
            let price = money(f64::from(city.hotels().room_price(season)));
            format!("{arrival_text}, {price} per guest per week")
        } else {
            arrival_text
        };
        Row::new(name, detail)
    });
    rows_html(&rows)
}

/// What the market brings and costs.
pub fn market(city: &City) -> String {
    let [with, without] = [true, false].map(|it| city.visitors_in(Season::Winter, it));
    let price = money(MARKET_PRICE);
    let rooms = if city.hotels().capacity() == 0 {
        " The city has no hotels yet, so nobody can stay."
    } else {
        ""
    };
    if city.has_winter_market() {
        return format!(
            "The market costs {price} in each of the 3 months of winter. {} want to come then, and without it {} would.{rooms}",
            visitors(with),
            visitors(without)
        );
    }
    format!(
        "A market would cost {price} in each of the 3 months of winter. {} would want to come then, not {}.{rooms}",
        visitors(with),
        visitors(without)
    )
}

/// What the player reads after a choice.
pub fn chosen(is_held: bool) -> &'static str {
    if is_held {
        "The city holds a market each winter."
    } else {
        "The city no longer holds a winter market."
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn players_read_when_visitors_come_and_what_a_market_changes() {
        let mut city = City::living().ok().unwrap();
        let text = html(&city);
        for part in ["Winter, now", "Spring", "Summer", "Autumn", " each week"] {
            assert!(text.contains(part), "{part} is not in {text}");
        }
        city.set_seasonal_pricing(true);
        let priced = html(&city);
        assert!(priced.contains("$80 per guest per week"));
        assert!(priced.contains("$120 per guest per week"));
        city.set_seasonal_pricing(false);
        assert_eq!(text, html(&city));
        let offer = market(&city);
        assert!(offer.contains("would cost $1,200 in each of the 3 months"));
        assert!(offer.ends_with("so nobody can stay."), "{offer}");
        city.hold_winter_market(true);
        assert!(market(&city).starts_with("The market costs $1,200"));
    }
}
