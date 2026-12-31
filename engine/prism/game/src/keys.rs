//! What each key does, and the list of keys that players can read.

pub mod bindings;
use crate::tools::{TOOLS, ToolSpec};

/// How fast time can run, with the pause.
pub const SPEEDS: [f64; 4] = [0.0, 1.0, 2.0, 4.0];
/// The panels in the order of their buttons, for Shift and a digit.
pub const PANELS: [&str; 7] = [
    "city", "transit", "economy", "housing", "budget", "news", "search",
];

/// What a key does while no field or button has the focus.
#[derive(Clone, Copy, Debug)]
pub enum Action {
    Tool(&'static ToolSpec),
    /// Opens a panel, or closes it if it is open.
    Panel(&'static str),
    Pause,
    Slower,
    Faster,
    /// Clockwise or not.
    Turn(bool),
    /// Nearer or not.
    Zoom(bool),
    /// Up or not, only in 3D.
    Tilt(bool),
    /// To the right and ahead.
    Move(i8, i8),
    Middle,
    Help,
}

/// What a key does. `key` is what it writes, and `code` where it is, both as browsers call them.
pub fn action(key: &str, code: &str, is_shift: bool) -> Option<Action> {
    let mut letters = key.chars();
    if let (Some(letter), None) = (letters.next(), letters.next()) {
        let letter = letter.to_ascii_uppercase();
        if let Some(tool) = TOOLS.iter().find(|it| it.key == letter) {
            return Some(Action::Tool(tool));
        }
    }
    if let Some(tool) = TOOLS.iter().find(|it| it.key.to_string() == key) {
        return Some(Action::Tool(tool));
    }
    let found = match key {
        // Some keyboards have it on a digit.
        "/" => Action::Panel("search"),
        "?" => Action::Help,
        " " => Action::Pause,
        "," => Action::Slower,
        "." => Action::Faster,
        "q" | "Q" => Action::Turn(false),
        "e" | "E" => Action::Turn(true),
        // The same key without Shift on American keyboards.
        "+" | "=" => Action::Zoom(true),
        "-" => Action::Zoom(false),
        "PageUp" => Action::Tilt(true),
        "PageDown" => Action::Tilt(false),
        "Home" => Action::Middle,
        "ArrowLeft" => Action::Move(-1, 0),
        "ArrowRight" => Action::Move(1, 0),
        "ArrowUp" => Action::Move(0, 1),
        "ArrowDown" => Action::Move(0, -1),
        _ => {
            let digit = code.strip_prefix("Digit").filter(|_| is_shift)?;
            let at = digit.parse::<usize>().ok()?.checked_sub(1)?;
            Action::Panel(PANELS.get(at)?)
        }
    };
    Some(found)
}

/// The next speed in a direction. The slowest is the pause.
pub fn next_speed(speed: f64, is_faster: bool) -> f64 {
    let next = if is_faster {
        SPEEDS.into_iter().find(|&it| it > speed)
    } else {
        SPEEDS.into_iter().rev().find(|&it| it < speed)
    };
    next.unwrap_or(speed)
}

/// Keys that belong together, with what each does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Section {
    pub title: &'static str,
    pub keys: Vec<(String, &'static str)>,
}

/// All keys, for players to read.
pub fn list() -> Vec<Section> {
    let section = |title, keys: &[(&str, &'static str)]| Section {
        title,
        keys: keys.iter().map(|&(key, does)| (key.into(), does)).collect(),
    };
    vec![
        section(
            "Build without a mouse",
            &[
                ("Shift + arrows", "Mark the next cell"),
                ("Enter", "Use the tool there; roads need a start and an end"),
                ("Esc", "Stop"),
                ("Ctrl + Z", "Undo"),
                ("Ctrl + Y", "Redo"),
            ],
        ),
        section(
            "Map",
            &[
                ("Arrows", "Move"),
                ("+", "Nearer"),
                ("-", "Farther"),
                ("Q", "Turn left"),
                ("E", "Turn right"),
                ("Home", "Go to the middle"),
                ("PageUp", "Tilt up, in 3D"),
                ("PageDown", "Tilt down, in 3D"),
            ],
        ),
        section(
            "Time and city",
            &[
                ("Space", "Pause or go on"),
                (",", "Slower"),
                (".", "Faster"),
                ("Ctrl + S", "Save"),
                ("?", "Show these keys"),
            ],
        ),
        section(
            "Panels",
            &[
                ("Shift + 1", "City"),
                ("Shift + 2", "Transit"),
                ("Shift + 3", "Economy"),
                ("Shift + 4", "Housing"),
                ("Shift + 5", "Budget"),
                ("Shift + 6", "News"),
                ("Shift + 7 or /", "Search"),
            ],
        ),
        Section {
            title: "Tools",
            keys: TOOLS.iter().map(|it| (it.key.into(), it.label)).collect(),
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What a key on an American keyboard does.
    fn pressed(key: &str) -> Option<Action> {
        action(key, "", false)
    }

    #[test]
    fn every_tool_has_a_key_in_both_cases() {
        for tool in &TOOLS {
            for key in [tool.key.to_ascii_lowercase(), tool.key] {
                let Some(Action::Tool(found)) = pressed(&key.to_string()) else {
                    panic!("{key} picks no tool");
                };
                assert_eq!(found.id, tool.id);
            }
        }
        // A digit is a tool even where keyboards need Shift for it, as in France.
        let french = action("1", "Digit1", true);
        assert!(matches!(french, Some(Action::Tool(it)) if it.id == "zone-residential"));
    }

    #[test]
    fn shift_and_a_digit_opens_a_panel_on_any_keyboard() {
        for (at, panel) in PANELS.iter().enumerate() {
            let code = format!("Digit{}", at + 1);
            // What it writes differs between countries.
            for key in ["!", "\"", "§", "/", "&"] {
                let found = action(key, &code, true);
                assert!(
                    matches!(found, Some(Action::Panel(it)) if it == *panel)
                        // The key for the search, wherever it is.
                        || key == "/" && matches!(found, Some(Action::Panel("search"))),
                    "{key} at {code}: {found:?}"
                );
            }
        }
        assert!(action("(", "Digit9", true).is_none());
        assert!(matches!(pressed("/"), Some(Action::Panel("search"))));
    }

    #[test]
    fn what_players_can_read_is_what_keys_do() {
        let mut names = std::collections::BTreeSet::new();
        for (key, does) in list().into_iter().flat_map(|it| it.keys) {
            assert!(names.insert(key.clone()), "{key} is there twice");
            assert!(!does.is_empty());
            let found = match key.as_str() {
                // These need more than the key; the map knows about them.
                "Shift + arrows" | "Enter" | "Esc" => continue,
                it if it.starts_with("Ctrl + ") => continue,
                "Arrows" => pressed("ArrowUp"),
                "Space" => pressed(" "),
                "Shift + 7 or /" => pressed("/"),
                it => match it.strip_prefix("Shift + ") {
                    Some(digit) => action("", &format!("Digit{digit}"), true),
                    None => pressed(it),
                },
            };
            match found {
                Some(Action::Panel(it)) => assert_eq!(it, does.to_lowercase()),
                Some(Action::Tool(it)) => assert_eq!(it.label, does),
                Some(_) => {}
                None => panic!("{key} does nothing"),
            }
        }
        assert!(pressed("~").is_none(), "a key that the list does not know");
    }

    #[test]
    fn time_runs_faster_and_slower_by_steps() {
        let up = SPEEDS.map(|it| next_speed(it, true));
        assert_eq!(up, [1.0, 2.0, 4.0, 4.0]);
        let down = SPEEDS.map(|it| next_speed(it, false));
        assert_eq!(down, [0.0, 0.0, 1.0, 2.0]);
    }
}
