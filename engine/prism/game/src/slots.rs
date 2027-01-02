//! Places for several cities, and what the menu shows of them. The page keeps the cities.

use prism_city::city::City;

use crate::numbers::grouped;
use crate::panels::escape;
use crate::panels::rows::money;

pub const SLOTS: [&str; 5] = ["1", "2", "3", "4", "5"];
/// The game itself saves here.
pub const AUTOSAVE: &str = "autosave";
/// Fixed keys: newest previous autosave first, then the oldest retained one.
pub const PREVIOUS: [&str; 2] = ["autosave-previous-1", "autosave-previous-2"];
pub const HISTORY: &str = "autosave-history";

/// What a slot tells about its city without opening it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct About {
    pub tick: u64,
    pub citizens: f64,
    pub funds: f64,
    /// When it was saved, in milliseconds since 1970.
    pub saved_ms: f64,
}

impl About {
    pub fn of(city: &City, saved_ms: f64) -> Self {
        Self {
            tick: city.tick,
            citizens: city.population(),
            funds: city.treasury.balance(),
            saved_ms,
        }
    }

    /// What is kept beside the city.
    pub fn text(&self) -> String {
        let Self {
            tick,
            citizens,
            funds,
            saved_ms,
        } = self;
        format!("{tick} {citizens} {funds} {saved_ms}")
    }

    /// `None` if someone else wrote it.
    pub fn read(text: &str) -> Option<Self> {
        let parts: Vec<_> = text.split(' ').collect();
        let [tick, numbers @ ..] = parts.as_slice() else {
            return None;
        };
        let number = |it: &&str| it.parse().ok().filter(|it: &f64| it.is_finite());
        let numbers: Option<Vec<_>> = numbers.iter().map(number).collect();
        let &[citizens, funds, saved_ms] = numbers?.as_slice() else {
            return None;
        };
        Some(Self {
            tick: tick.parse().ok()?,
            citizens,
            funds,
            saved_ms,
        })
    }
}

/// A slot with a city.
#[derive(Clone, Debug, PartialEq)]
pub struct Kept {
    pub slot: String,
    /// `None` if it cannot be read. The city may still open.
    pub about: Option<About>,
    /// When it was saved, as the player writes dates.
    pub when: String,
}

/// What the player has to confirm, as a city would be gone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Question {
    Replace,
    Empty,
    Restore,
    ClearHistory,
}

/// What a button of a slot does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Deed {
    Save,
    Load,
    /// Makes a file of it.
    Download,
    Empty,
    ToggleHistory,
    ClearHistory,
    /// Shows the question first.
    Ask(Question),
    /// Takes the question away.
    Keep,
}

fn find<'a>(kept: &'a [Kept], slot: &str) -> Option<&'a Kept> {
    kept.iter().find(|it| it.slot == slot)
}

/// What a click on a button does. `None` for buttons and slots that do not exist.
pub fn deed(
    kept: &[Kept],
    slot: &str,
    button: &str,
    asked: Option<(&str, Question)>,
) -> Option<Deed> {
    if slot == HISTORY {
        let has_history = PREVIOUS.iter().any(|it| find(kept, it).is_some());
        return match button {
            "toggle" => Some(Deed::ToggleHistory),
            "clear" if has_history => Some(Deed::Ask(Question::ClearHistory)),
            "confirm-clear" if has_history && asked == Some((slot, Question::ClearHistory)) => {
                Some(Deed::ClearHistory)
            }
            "keep" if asked == Some((slot, Question::ClearHistory)) => Some(Deed::Keep),
            _ => None,
        };
    }
    if PREVIOUS.contains(&slot) {
        let is_full = find(kept, slot).is_some();
        return match button {
            "load" if is_full => Some(Deed::Ask(Question::Restore)),
            "restore" if is_full && asked == Some((slot, Question::Restore)) => Some(Deed::Load),
            "download" if is_full => Some(Deed::Download),
            "keep" if asked == Some((slot, Question::Restore)) => Some(Deed::Keep),
            _ => None,
        };
    }
    let is_own = SLOTS.contains(&slot);
    if !is_own && slot != AUTOSAVE {
        return None;
    }
    let is_full = find(kept, slot).is_some();
    match button {
        "save" if is_own && is_full => Some(Deed::Ask(Question::Replace)),
        "save" | "replace" if is_own => Some(Deed::Save),
        "load" if is_full => Some(Deed::Load),
        "download" if is_full => Some(Deed::Download),
        "empty" if is_own && is_full => Some(Deed::Ask(Question::Empty)),
        "remove" if is_own => Some(Deed::Empty),
        "keep" => Some(Deed::Keep),
        _ => None,
    }
}

/// All slots, and the question for one of them.
pub fn html(kept: &[Kept], asked: Option<(&str, Question)>, history: bool) -> String {
    let slots = SLOTS.iter().chain([&AUTOSAVE]);
    let rows = slots.map(|&slot| {
        let question = asked.filter(|it| it.0 == slot).map(|it| it.1);
        row(slot, find(kept, slot), question)
    });
    let mut html: String = rows.collect();
    let pressed = if history { "true" } else { "false" };
    let count = PREVIOUS
        .iter()
        .filter(|it| find(kept, it).is_some())
        .count();
    let controls = if asked == Some((HISTORY, Question::ClearHistory)) {
        format!(
            r#"<em>Delete both previous autosaves? The current autosave stays.</em><button type="button" data-slot="{HISTORY}" data-slot-do="confirm-clear">Delete previous autosaves</button><button type="button" data-slot="{HISTORY}" data-slot-do="keep">Keep previous autosaves</button>"#
        )
    } else {
        let disabled = if count == 0 { " disabled" } else { "" };
        format!(
            r#"<button type="button" data-slot="{HISTORY}" data-slot-do="toggle" aria-pressed="{pressed}">Keep two previous autosaves</button><button type="button" data-slot="{HISTORY}" data-slot-do="clear"{disabled}>Clear previous autosaves</button>"#
        )
    };
    html.push_str(&format!(r#"<li><strong>Previous autosaves ({count}/2)</strong><span>Optional. Uses extra browser storage and keeps the last two overwritten autosaves, even from other cities. Turning it off stops rotation; existing copies stay.</span><div>{controls}</div></li>"#));
    for &slot in &PREVIOUS {
        if let Some(saved) = find(kept, slot) {
            let question = asked.filter(|it| it.0 == slot).map(|it| it.1);
            html.push_str(&row(slot, Some(saved), question));
        }
    }
    html
}

/// How messages call a slot.
pub fn name(slot: &str) -> String {
    if slot == AUTOSAVE {
        "Autosave".to_owned()
    } else if let Some(index) = PREVIOUS.iter().position(|it| *it == slot) {
        format!("Previous autosave {}", index + 1)
    } else {
        format!("Slot {slot}")
    }
}

fn row(slot: &str, kept: Option<&Kept>, question: Option<Question>) -> String {
    let name = name(slot);
    let is_own = SLOTS.contains(&slot);
    let (what, when) = match kept {
        None if is_own => ("Empty".to_owned(), ""),
        None => ("No autosave yet".to_owned(), ""),
        Some(it) => (
            it.about.map_or("Cannot be read".to_owned(), told),
            &*it.when,
        ),
    };
    let button = |id: &str, label: &str| {
        format!(
            r#"<button type="button" data-slot="{slot}" data-slot-do="{id}" aria-label="{label}: {name}">{label}</button>"#
        )
    };
    let buttons = match (question, kept) {
        (Some(Question::Replace), _) => {
            "<em>Replace this city?</em>".to_owned()
                + &button("replace", "Replace")
                + &button("keep", "Keep it")
        }
        (Some(Question::Empty), _) => {
            "<em>Delete this city?</em>".to_owned()
                + &button("remove", "Delete")
                + &button("keep", "Keep it")
        }
        (Some(Question::Restore), _) => {
            "<em>Open this previous autosave? Unsaved progress will be lost.</em>".to_owned()
                + &button("restore", "Open it")
                + &button("keep", "Keep playing")
        }
        (Some(Question::ClearHistory), _) => String::new(),
        (None, None) if is_own => button("save", "Save here"),
        (None, None) => String::new(),
        (None, Some(_)) if is_own => {
            button("load", "Load")
                + &button("save", "Save here")
                + &button("download", "Download")
                + &button("empty", "Delete")
        }
        (None, Some(_)) => button("load", "Load") + &button("download", "Download"),
    };
    format!(
        r#"<li data-slot-row="{slot}"><strong>{name}</strong><time>{}</time><span>{}</span><div>{buttons}</div></li>"#,
        escape(when),
        escape(&what)
    )
}

pub(crate) fn told(about: About) -> String {
    let citizens = grouped(about.citizens, 0, 0);
    let sign = if about.funds < 0.0 { "-" } else { "" };
    let funds = money(about.funds.abs());
    let tick = grouped(about.tick as f64, 0, 0);
    format!("{citizens} citizens · {sign}{funds} · tick {tick}")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn about() -> About {
        About {
            tick: 2_692,
            citizens: 1_200.0,
            funds: -243_164.4,
            saved_ms: 1_766_588_700_000.0,
        }
    }

    fn kept(slot: &str) -> Kept {
        Kept {
            slot: slot.to_owned(),
            about: Some(about()),
            when: "24 Dec, 15:05".to_owned(),
        }
    }

    #[test]
    fn a_slot_tells_about_its_city() {
        let mut city = City::living().ok().unwrap();
        city.step().unwrap();
        let about = About::of(&city, 5.0);
        assert_eq!(about.tick, city.tick);
        assert_eq!(about.funds, city.treasury.balance());
        assert!(about.citizens > 0.0);
        assert_eq!(about.saved_ms, 5.0);
    }

    #[test]
    fn what_a_slot_tells_is_read_as_it_was_written() {
        assert_eq!(About::read(&about().text()), Some(about()));
        for wrong in [
            "",
            "1",
            "1 2 3",
            "1 2 3 4 5",
            "x 2 3 4",
            "1 NaN 3 4",
            "1 2 inf 4",
            "-1 2 3 4",
        ] {
            assert_eq!(About::read(wrong), None, "{wrong}");
        }
    }

    #[test]
    fn a_city_is_only_lost_after_a_question() {
        let list = [kept("2"), kept(AUTOSAVE)];
        let click = |slot, button| deed(&list, slot, button, None);
        assert_eq!(click("1", "save"), Some(Deed::Save));
        assert_eq!(click("2", "save"), Some(Deed::Ask(Question::Replace)));
        assert_eq!(click("2", "replace"), Some(Deed::Save));
        assert_eq!(click("2", "empty"), Some(Deed::Ask(Question::Empty)));
        assert_eq!(click("2", "remove"), Some(Deed::Empty));
        assert_eq!(click("2", "load"), Some(Deed::Load));
        assert_eq!(click("2", "keep"), Some(Deed::Keep));
        assert_eq!(click("2", "download"), Some(Deed::Download));
        assert_eq!(click(AUTOSAVE, "download"), Some(Deed::Download));
        assert_eq!(click("1", "download"), None);
        // There is nothing in it.
        assert_eq!(click("1", "load"), None);
        assert_eq!(click("1", "empty"), None);
        // Only the game saves there.
        assert_eq!(click(AUTOSAVE, "save"), None);
        assert_eq!(click(AUTOSAVE, "replace"), None);
        assert_eq!(click(AUTOSAVE, "load"), Some(Deed::Load));
        assert_eq!(click("6", "save"), None);
        assert_eq!(click("2", "other"), None);
    }

    #[test]
    fn previous_autosaves_cannot_be_overwritten_or_opened_without_confirmation() {
        let list = [kept(AUTOSAVE), kept(PREVIOUS[0]), kept("1")];
        let previous = PREVIOUS[0];
        assert_eq!(
            deed(&list, previous, "load", None),
            Some(Deed::Ask(Question::Restore))
        );
        assert_eq!(deed(&list, previous, "restore", None), None);
        assert_eq!(
            deed(
                &list,
                previous,
                "restore",
                Some((previous, Question::Restore))
            ),
            Some(Deed::Load)
        );
        assert_eq!(
            deed(
                &list,
                previous,
                "restore",
                Some((PREVIOUS[1], Question::Restore))
            ),
            None
        );
        assert_eq!(
            deed(&list, previous, "download", None),
            Some(Deed::Download)
        );
        for action in ["save", "replace", "remove", "empty"] {
            assert_eq!(deed(&list, previous, action, None), None);
        }
        assert_eq!(deed(&list, PREVIOUS[1], "load", None), None);
        assert_eq!(deed(&list, "autosave-previous-3", "load", None), None);
        assert_eq!(
            deed(&list, HISTORY, "clear", None),
            Some(Deed::Ask(Question::ClearHistory))
        );
        assert_eq!(deed(&list, HISTORY, "confirm-clear", None), None);
        assert_eq!(
            deed(
                &list,
                HISTORY,
                "confirm-clear",
                Some((HISTORY, Question::ClearHistory))
            ),
            Some(Deed::ClearHistory)
        );
        assert_eq!(deed(&[], HISTORY, "clear", None), None);
        assert_eq!(
            deed(&list, HISTORY, "toggle", None),
            Some(Deed::ToggleHistory)
        );
    }

    #[test]
    fn history_display_keeps_existing_slots_and_reports_its_bounded_count() {
        let list = [
            kept(AUTOSAVE),
            kept(PREVIOUS[0]),
            kept(PREVIOUS[1]),
            kept("1"),
        ];
        let view = html(&list, None, true);
        assert!(view.contains("Previous autosaves (2/2)"));
        assert!(view.contains("Previous autosave 1"));
        assert!(view.contains("Previous autosave 2"));
        assert!(view.contains(r#"aria-pressed="true">Keep two previous autosaves"#));
        assert_eq!(view.matches("data-slot-row").count(), 8);
        let confirm = html(&list, Some((PREVIOUS[1], Question::Restore)), true);
        assert!(confirm.contains("Open this previous autosave?"));
        assert!(confirm.contains(r#"data-slot="autosave-previous-2" data-slot-do="restore""#));
        let clear = html(&list, Some((HISTORY, Question::ClearHistory)), false);
        assert!(clear.contains("Delete both previous autosaves?"));
        assert!(clear.contains("The current autosave stays."));
    }

    #[test]
    fn the_menu_shows_what_is_in_each_slot() {
        let mut damaged = kept("3");
        damaged.about = None;
        let list = [kept("2"), damaged];
        let page = html(&list, None, false);
        assert_eq!(page.matches("data-slot-row").count(), 6);
        assert!(
            page.contains("1,200 citizens · -$243,164 · tick 2,692"),
            "{page}"
        );
        assert!(page.contains("24 Dec, 15:05"));
        assert!(page.contains("Cannot be read"));
        assert!(page.contains("No autosave yet"));
        assert_eq!(page.matches(">Load<").count(), 2);
        assert_eq!(page.matches(">Download<").count(), 2);
        assert!(!page.contains("Replace"));

        let page = html(&list, Some(("2", Question::Replace)), false);
        assert!(page.contains("Replace this city?"));
        assert!(page.contains(r#"data-slot="2" data-slot-do="replace""#));
        assert_eq!(page.matches(">Load<").count(), 1);
    }
}
