//! Places for several cities, and what the menu shows of them. The page keeps the cities.

use prism_city::city::City;

use crate::numbers::grouped;
use crate::panels::escape;
use crate::panels::rows::money;

pub const SLOTS: [&str; 5] = ["1", "2", "3", "4", "5"];
/// The game itself saves here.
pub const AUTOSAVE: &str = "autosave";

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
}

/// What a button of a slot does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Deed {
    Save,
    Load,
    /// Makes a file of it.
    Download,
    Empty,
    /// Shows the question first.
    Ask(Question),
    /// Takes the question away.
    Keep,
}

fn find<'a>(kept: &'a [Kept], slot: &str) -> Option<&'a Kept> {
    kept.iter().find(|it| it.slot == slot)
}

/// What a click on a button does. `None` for buttons and slots that do not exist.
pub fn deed(kept: &[Kept], slot: &str, button: &str) -> Option<Deed> {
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
pub fn html(kept: &[Kept], asked: Option<(&str, Question)>) -> String {
    let slots = SLOTS.iter().chain([&AUTOSAVE]);
    let rows = slots.map(|&slot| {
        let question = asked.filter(|it| it.0 == slot).map(|it| it.1);
        row(slot, find(kept, slot), question)
    });
    rows.collect()
}

/// How messages call a slot.
pub fn name(slot: &str) -> String {
    if slot == AUTOSAVE {
        "Autosave".to_owned()
    } else {
        format!("Slot {slot}")
    }
}

fn row(slot: &str, kept: Option<&Kept>, question: Option<Question>) -> String {
    let name = name(slot);
    let is_own = slot != AUTOSAVE;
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
        let click = |slot, button| deed(&list, slot, button);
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
    fn the_menu_shows_what_is_in_each_slot() {
        let mut damaged = kept("3");
        damaged.about = None;
        let list = [kept("2"), damaged];
        let page = html(&list, None);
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

        let page = html(&list, Some(("2", Question::Replace)));
        assert!(page.contains("Replace this city?"));
        assert!(page.contains(r#"data-slot="2" data-slot-do="replace""#));
        assert_eq!(page.matches(">Load<").count(), 1);
    }
}
