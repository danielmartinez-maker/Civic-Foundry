//! Browser-profile shortcuts. The default keyboard layout remains the authority when no
//! override exists (including the physical Shift+digit shortcuts on international layouts).
use std::collections::{BTreeMap, BTreeSet};

use super::{Action, PANELS, TOOLS, action};

const COMMANDS: &[(&str, &str, &str)] = &[
    ("pause", "Pause or go on", " "),
    ("slower", "Slower", ","),
    ("faster", "Faster", "."),
    ("left-turn", "Turn left", "q"),
    ("right-turn", "Turn right", "e"),
    ("nearer", "Nearer", "+"),
    ("farther", "Farther", "-"),
    ("tilt-up", "Tilt up, in 3D", "PageUp"),
    ("tilt-down", "Tilt down, in 3D", "PageDown"),
    ("middle", "Go to the middle", "Home"),
    ("west", "Move left", "ArrowLeft"),
    ("east", "Move right", "ArrowRight"),
    ("north", "Move up", "ArrowUp"),
    ("south", "Move down", "ArrowDown"),
    ("help", "Show these keys", "?"),
];

impl Action {
    pub fn id(self) -> &'static str {
        match self {
            Self::Tool(t) => t.id,
            Self::Panel(p) => p,
            Self::Pause => "pause",
            Self::Slower => "slower",
            Self::Faster => "faster",
            Self::Turn(false) => "left-turn",
            Self::Turn(true) => "right-turn",
            Self::Zoom(true) => "nearer",
            Self::Zoom(false) => "farther",
            Self::Tilt(true) => "tilt-up",
            Self::Tilt(false) => "tilt-down",
            Self::Move(x, _) if x < 0 => "west",
            Self::Move(x, _) if x > 0 => "east",
            Self::Move(_, y) if y > 0 => "north",
            Self::Move(_, _) => "south",
            Self::Middle => "middle",
            Self::Help => "help",
        }
    }
}

fn named(id: &str) -> Option<Action> {
    if let Some(tool) = TOOLS.iter().find(|it| it.id == id) {
        return Some(Action::Tool(tool));
    }
    if let Some(&panel) = PANELS.iter().find(|&&it| it == id) {
        return Some(Action::Panel(panel));
    }
    COMMANDS
        .iter()
        .find(|it| it.0 == id)
        .and_then(|it| action(it.2, "", false))
}

pub fn commands() -> impl Iterator<Item = (&'static str, &'static str)> {
    TOOLS
        .iter()
        .map(|it| (it.id, it.label))
        .chain(COMMANDS.iter().map(|&(id, label, _)| (id, label)))
        .chain(PANELS.into_iter().zip([
            "City panel",
            "Transit panel",
            "Economy panel",
            "Housing panel",
            "Budget panel",
            "News panel",
            "Search panel",
        ]))
}

pub fn alternatives() -> impl Iterator<Item = String> {
    ('A'..='Z')
        .chain('0'..='9')
        .map(|c| c.to_string())
        .chain(('A'..='Z').map(|c| format!("Shift+{c}")))
}

fn allowed(chord: &str) -> bool {
    let bytes = chord.as_bytes();
    (bytes.len() == 1 && (bytes[0].is_ascii_uppercase() || bytes[0].is_ascii_digit()))
        || chord
            .strip_prefix("Shift+")
            .is_some_and(|c| c.len() == 1 && c.as_bytes()[0].is_ascii_uppercase())
}

#[derive(Default, Debug)]
pub struct Bindings(BTreeMap<String, String>);

impl Bindings {
    pub fn choices(&self) -> &BTreeMap<String, String> {
        &self.0
    }

    pub fn from_choices(choices: BTreeMap<String, String>) -> Self {
        let bindings = Self(choices);
        if bindings.valid().is_ok() {
            bindings
        } else {
            Self::default()
        }
    }

    fn valid(&self) -> Result<(), &'static str> {
        let mut claimed = BTreeSet::new();
        for (id, chord) in &self.0 {
            if named(id).is_none() || (!allowed(chord) && chord != "Unassigned") {
                return Err("That shortcut is not available.");
            }
            if chord == "Unassigned" {
                continue;
            }
            if !claimed.insert(chord) {
                return Err("Another action already uses that shortcut.");
            }
            // Unassigned Shift+letters have historically been case-insensitive aliases,
            // not separate commands. The plain letter continues to work.
            if !chord.starts_with("Shift+")
                && let Some(owner) = action(chord, "", false)
                && owner.id() != id
                && !self.0.contains_key(owner.id())
            {
                return Err("Another action already uses that shortcut.");
            }
        }
        Ok(())
    }

    pub fn assign(&mut self, id: &str, chord: &str) -> Result<(), &'static str> {
        if named(id).is_none() {
            return Err("Unknown action.");
        }
        let mut changed = Self(self.0.clone());
        if chord == "Default" {
            changed.0.remove(id);
        } else {
            changed.0.insert(id.into(), chord.into());
        }
        changed.valid()?;
        *self = changed;
        Ok(())
    }

    pub fn resolve(&self, key: &str, code: &str, shift: bool) -> Option<Action> {
        let default = action(key, code, shift);
        if self.0.is_empty() {
            return default;
        }
        if key.len() == 1 && key.as_bytes()[0].is_ascii_alphanumeric() {
            let c = char::from(key.as_bytes()[0].to_ascii_uppercase());
            let chord = if shift && c.is_ascii_alphabetic() {
                format!("Shift+{c}")
            } else {
                c.to_string()
            };
            if let Some((id, _)) = self.0.iter().find(|(_, v)| **v == chord) {
                return named(id);
            }
        }
        default.filter(|it| !self.0.contains_key(it.id()))
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn moving_keys_releases_defaults_and_prevents_collisions() {
        let mut keys = Bindings::default();
        assert!(keys.assign("road-local", "I").is_err());
        keys.assign("road-local", "Shift+I").unwrap();
        assert_eq!(keys.resolve("I", "KeyI", true).unwrap().id(), "road-local");
        assert_eq!(keys.resolve("i", "KeyI", false).unwrap().id(), "inspect");
        assert!(keys.resolve("r", "KeyR", false).is_none());
        assert!(keys.assign("inspect", "Shift+I").is_err());
        keys.assign("inspect", "R").unwrap();
        assert_eq!(keys.resolve("r", "KeyR", false).unwrap().id(), "inspect");
        assert!(keys.assign("road-local", "Default").is_err());
        let back = Bindings::from_choices(keys.choices().clone());
        assert_eq!(back.choices(), keys.choices());
        assert!(keys.assign("pause", "Control+T").is_err());
        assert!(keys.assign("typo", "Shift+G").is_err());
        assert_eq!(
            Bindings::default().resolve("r", "", false).unwrap().id(),
            "road-local"
        );
    }

    #[test]
    fn corrupt_profile_is_rejected_as_one_unit_and_aliases_follow_remap() {
        let mut keys = Bindings::default();
        keys.assign("search", "Shift+K").unwrap();
        assert!(keys.resolve("/", "Slash", false).is_none());
        assert!(keys.resolve("&", "Digit7", true).is_none());
        assert_eq!(keys.resolve("K", "KeyK", true).unwrap().id(), "search");
        let mut damaged = keys.choices().clone();
        damaged.insert("no-such-action".into(), "R".into());
        assert!(Bindings::from_choices(damaged).choices().is_empty());
    }
}
