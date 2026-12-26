//! How hard a city is, in words.

use prism_city::city::City;
use prism_city::difficulty::Difficulty;

/// The name of a level in the page.
pub fn id(difficulty: Difficulty) -> &'static str {
    match difficulty {
        Difficulty::Sandbox => "sandbox",
        Difficulty::Easy => "easy",
        Difficulty::Usual => "usual",
        Difficulty::Hard => "hard",
    }
}

pub fn of_id(id: &str) -> Option<Difficulty> {
    Difficulty::ALL.into_iter().find(|&it| self::id(it) == id)
}

pub fn title(difficulty: Difficulty) -> &'static str {
    match difficulty {
        Difficulty::Sandbox => "Sandbox",
        Difficulty::Easy => "Easy",
        Difficulty::Usual => "Normal",
        Difficulty::Hard => "Hard",
    }
}

/// What a level means for those who choose one.
pub fn hint(difficulty: Difficulty) -> &'static str {
    match difficulty {
        Difficulty::Sandbox => {
            "Money does not run out. No heat waves, droughts, storms, floods, earthquakes, flu or breakdowns."
        }
        Difficulty::Easy => {
            "Twice the money at the start. Heat waves, droughts, storms, floods, earthquakes, flu and breakdowns come half as often."
        }
        Difficulty::Usual => {
            "The usual money at the start. Heat waves, droughts, storms, floods, earthquakes, flu and breakdowns come now and then."
        }
        Difficulty::Hard => {
            "Half the money at the start. Heat waves, droughts, storms, floods, earthquakes, flu and breakdowns come more often."
        }
    }
}

/// How hard the city is that the player has.
pub fn status(city: &City) -> String {
    let difficulty = city.difficulty();
    format!("{}. {}", title(difficulty), hint(difficulty))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn players_can_choose_every_level_and_see_it() {
        let page = include_str!("../../../web/src/page.html");
        for difficulty in Difficulty::ALL {
            assert_eq!(of_id(id(difficulty)), Some(difficulty));
            let option = format!(r#"<option value="{}""#, id(difficulty));
            // In the menu, and for maps of the player's own.
            assert_eq!(page.matches(&option).count(), 2, "{option}");
            let mut city = City::starter().ok().unwrap();
            city.begin(difficulty);
            assert!(status(&city).starts_with(title(difficulty)));
        }
        assert_eq!(of_id("impossible"), None);
    }
}
