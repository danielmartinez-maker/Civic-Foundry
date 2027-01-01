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

/// How hard the city is that the player has, and what it will be.
pub fn status(city: &City) -> String {
    let difficulty = city.difficulty();
    // The money at the start is long gone.
    let hint = match difficulty {
        Difficulty::Sandbox => hint(difficulty),
        _ => hint(difficulty).split_once(". ").map_or("", |it| it.1),
    };
    let change = change(city).map(|it| format!(" {it}")).unwrap_or_default();
    format!("{}. {hint}{change}", title(difficulty))
}

/// What a player chose for later.
pub fn change(city: &City) -> Option<String> {
    let next = title(city.next_level()?);
    Some(format!(
        "{next} begins at the end of the first month without any trouble underway or announced."
    ))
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
            // In the menu, for maps of the player's own, and for later.
            let is_for_later = [Difficulty::Easy, Difficulty::Hard].contains(&difficulty);
            let lists = if is_for_later { 3 } else { 2 };
            assert_eq!(page.matches(&option).count(), lists, "{option}");
            let mut city = City::starter().ok().unwrap();
            city.begin(difficulty);
            assert!(status(&city).starts_with(title(difficulty)));
            assert_eq!(change(&city), None);
            let answer = city.change_level(Difficulty::Hard);
            assert_eq!(answer.is_err(), difficulty == Difficulty::Sandbox);
            let is_waiting = status(&city).contains("Hard begins at the end of");
            assert_eq!(
                is_waiting,
                [Difficulty::Easy, Difficulty::Usual].contains(&difficulty)
            );
        }
        assert_eq!(of_id("impossible"), None);
    }
}
