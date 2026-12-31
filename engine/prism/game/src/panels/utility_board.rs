//! Who sets the prices of water and sewage.

use prism_city::city::City;
use prism_city::utility_board::{COMPLAINTS_LEFT, LEAST_STAY, TooEarly};

use super::elections::months;
use super::rows::percent;
use crate::numbers::dollars;

fn money(value: f64) -> String {
    dollars(value, 2)
}

pub fn status(city: &City) -> String {
    let cost = money(city.water_cost());
    let board = city.utility_board();
    if !board.is_there() {
        return format!(
            "You set the prices below. A board would look for prices that bring in the {cost} that water plants cost each month, and no more. People would mind high prices {} less. The board stays for {} at least.",
            percent(1.0 - COMPLAINTS_LEFT),
            months(LEAST_STAY)
        );
    }
    let last = city.last_settlement();
    let stay = match board.stays_for(city.tick) {
        0 => "You can take the prices back.".to_owned(),
        left => format!("You can take the prices back in {}.", months(left)),
    };
    format!(
        "The board asks {} for each unit of water and {} for sewage. Together they brought in {} in the last settlement, and water plants cost {cost}. {stay}",
        money(city.water_charges().price()),
        money(city.sewage_charges().price()),
        money(last.water_revenue + last.sewage_revenue)
    )
}

/// What the player reads after a choice.
pub fn chosen(has_board: bool) -> &'static str {
    if has_board {
        "A board sets the prices of water and sewage from the next settlement on."
    } else {
        "You set the prices of water and sewage again."
    }
}

pub fn why_not(TooEarly(left): TooEarly) -> String {
    format!("The board stays for another {}.", months(left))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn players_read_what_a_board_does() {
        let mut city = City::living().ok().unwrap();
        let text = status(&city);
        assert!(
            text.contains("People would mind high prices 50% less"),
            "{text}"
        );
        city.use_utility_board(true).unwrap();
        for _ in 0..100 {
            city.step().ok().unwrap();
        }
        let text = status(&city);
        assert!(
            text.contains("The board asks $0.") && text.contains("back in"),
            "{text}"
        );
        let refusal = city.use_utility_board(false).unwrap_err();
        assert!(
            why_not(refusal).contains("another 10 months"),
            "{}",
            why_not(refusal)
        );
        assert_ne!(chosen(true), chosen(false));
    }
}
