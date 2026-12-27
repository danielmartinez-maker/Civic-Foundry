//! Apprentices in firms.

use prism_city::city::City;
use prism_city::city::apprentices::PRICE;

use super::recruiting::UNCOUNTED;
use super::rows::money;
use crate::numbers::fixed;

pub fn status(city: &City) -> String {
    let count = city.apprentices();
    let are_paid = city.has_apprentices();
    if city.economy().labor_report().is_none() {
        return UNCOUNTED.to_owned();
    }
    if count <= 0.0 {
        return "Nobody could learn a trade now: that takes workers who know one.".to_owned();
    }
    let who = fixed(count, 1);
    let price = money(PRICE * count);
    if are_paid {
        format!(
            "{who} people without skills learn a trade in firms, for {price} a month. It takes them half a year."
        )
    } else {
        format!(
            "{who} people without skills would learn a trade in firms, for {price} a month. It would take them half a year."
        )
    }
}

/// What the player reads after a choice.
pub fn chosen(are_paid: bool) -> &'static str {
    if are_paid {
        "The city pays firms that take apprentices."
    } else {
        "The city no longer pays for apprentices."
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn players_read_how_many_would_learn_and_for_how_much() {
        let mut empty = City::starter().ok().unwrap();
        assert_eq!(status(&empty), UNCOUNTED);
        for _ in 0..50 {
            empty.step().ok().unwrap();
        }
        assert!(status(&empty).starts_with("Nobody could learn"));
        let mut city = City::living().ok().unwrap();
        for _ in 0..150 {
            city.step().ok().unwrap();
        }
        let text = status(&city);
        assert!(
            text.contains(" would learn a trade in firms, for $"),
            "{text}"
        );
        city.pay_for_apprentices(true);
        let text = status(&city);
        assert!(text.contains(" learn a trade in firms, for $"), "{text}");
        assert_ne!(chosen(true), chosen(false));
    }
}
