//! Help for people with skills who move to the city.

use prism_city::city::City;
use prism_city::city::recruiting::PRICE;

use super::rows::money;
use crate::numbers::fixed;

/// What players read of a city that was just loaded.
pub const UNCOUNTED: &str = "Nobody counted the workers yet. Let time run to see it.";

pub fn status(city: &City) -> String {
    let Some(labor) = city.economy().labor_report() else {
        return UNCOUNTED.to_owned();
    };
    let [trades, degrees] = city.newcomers();
    let price = money(PRICE);
    let open = labor.skill_shortage_vacancies;
    let jobs = open.mid + open.high;
    let who = if trades + degrees > 0.0 {
        format!(
            "Each month about {} with a trade and {} with a degree {} for {price} each, {} in all.",
            fixed(trades, 1),
            fixed(degrees, 1),
            if city.is_recruiting() {
                "come"
            } else {
                "would come"
            },
            money(PRICE * (trades + degrees))
        )
    } else if city.is_recruiting() {
        "Nobody comes now, and the city pays nothing.".to_owned()
    } else {
        "Nobody would come now.".to_owned()
    };
    format!("{jobs} jobs stay open because nobody has the skills. {who}")
}

/// What the player reads after a choice.
pub fn chosen(recruits: bool) -> &'static str {
    if recruits {
        "The city helps people with skills to move here."
    } else {
        "The city no longer helps people with skills to move here."
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn players_read_who_would_come_and_for_how_much() {
        let mut empty = City::starter().ok().unwrap();
        assert_eq!(status(&empty), UNCOUNTED);
        for _ in 0..50 {
            empty.step().ok().unwrap();
        }
        let text = status(&empty);
        assert!(text.ends_with("Nobody would come now."), "{text}");
        let mut city = City::living().ok().unwrap();
        for _ in 0..150 {
            city.step().ok().unwrap();
        }
        let text = status(&city);
        assert!(text.contains(" would come for $600 each, $"), "{text}");
        city.recruit(true);
        let text = status(&city);
        assert!(!text.contains("would") && text.contains(" come for $600 each, $"));
    }
}
