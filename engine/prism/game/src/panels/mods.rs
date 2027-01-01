//! Mods: what they are, those of the city, and why one cannot be used.

use prism_city::city::City;
use prism_city::definitions::{MOST_MODS, ModError};
use prism_domain::mods::{ModFile, NeededMod};

use super::budget::plural;
use super::rows::{Row, rows_html};

/// Larger files are not read at all, in bytes.
pub const LARGEST_MOD: f64 = 1024.0 * 1024.0;
pub const TOO_LARGE: &str = "This file is too large for a mod.";
/// What the file of the example is called.
pub const EXAMPLE_NAME: &str = "civic-foundry-example-mod.json";

/// What a mod brings, in words.
fn content(file: &ModFile) -> String {
    let parts = [
        (file.buildings.len(), "building", "buildings"),
        (file.goods.len(), "good", "goods"),
        (file.trades.len(), "trade", "trades"),
        (file.policies.len(), "set of rules", "sets of rules"),
    ];
    let parts = parts.into_iter().filter(|it| it.0 > 0);
    let parts: Vec<_> = parts.map(|(count, a, b)| plural(count, a, b)).collect();
    if parts.is_empty() {
        "nothing".to_owned()
    } else {
        parts.join(", ")
    }
}

pub fn html(city: &City) -> String {
    let mods = city.definitions().mods();
    let rows = mods
        .iter()
        .map(|it| Row::new(format!("{} {}", it.name, it.version), content(it)));
    let rows: Vec<_> = rows.collect();
    let button = |action: &str, label: &str| {
        format!(
            r#"<button type="button" class="plate-btn" data-action="{action}">{label}</button> "#
        )
    };
    let add = if mods.len() < MOST_MODS {
        button("choose-mod-file", "Add a mod")
    } else {
        String::new()
    };
    format!(
        r#"<p class="legend">A mod is a file with new buildings, goods, trades and rules for policy areas. A mod stays in the city and is saved with it.</p>{}{add}{}"#,
        rows_html(&rows),
        button("download-example-mod", "Download an example")
    )
}

fn wanted(needed: &NeededMod) -> String {
    let id = &needed.id;
    match &needed.version {
        Some(version) => format!("the mod “{id}” from version {version} on"),
        None => format!("the mod “{id}”"),
    }
}

/// Why a mod cannot be used.
pub fn why_not(error: &ModError) -> String {
    match error {
        ModError::Unreadable(text) => format!("This is not the file of a mod: {text}."),
        ModError::Format(format) => {
            format!("This mod is made for another version of the game (format {format}).")
        }
        ModError::TooMany => format!("A city can have {MOST_MODS} mods at most."),
        ModError::Known(id) => format!("The city has the mod “{id}” already."),
        ModError::Missing(needed) => {
            format!("This mod needs {}, so add that one first.", wanted(needed))
        }
        ModError::Old { needed, has } => {
            format!(
                "This mod needs {}, but the city has version {has}.",
                wanted(needed)
            )
        }
        ModError::Conflict(new, there) => {
            format!("The mod “{new}” cannot be in a city with the mod “{there}”.")
        }
        ModError::Wrong { id, field, rule } => {
            format!("The mod has a mistake. “{field}” of “{id}” must be: {rule}.")
        }
    }
}

/// What the player reads after adding one.
pub fn added(file: &ModFile, result: Result<(), ModError>) -> Result<String, String> {
    result
        .map(|()| format!("The city has the mod “{}”: {}.", file.name, content(file)))
        .map_err(|it| why_not(&it))
}

/// Why a save with mods cannot be opened.
pub fn why_save_fails(error: &ModError) -> String {
    format!("A mod in this save cannot be used. {}", why_not(error))
}

#[cfg(test)]
mod tests {
    use super::*;
    use prism_city::definitions::{EXAMPLE, read};

    #[test]
    fn players_read_what_mods_bring() {
        let mut city = City::living().ok().unwrap();
        assert!(html(&city).contains("Add a mod"));
        let mut file = read(EXAMPLE.as_bytes()).unwrap();
        file.name = "Garden <b>".into();
        let text = added(&file, city.add_mod(&file)).unwrap();
        assert!(
            text.contains("1 building, 1 good, 2 trades, 1 set of rules"),
            "{text}"
        );
        assert!(html(&city).contains("Garden &lt;b&gt; 1.0"));
        let again = added(&file, city.add_mod(&file)).unwrap_err();
        assert_eq!(again, "The city has the mod “garden_city” already.");
    }

    #[test]
    fn mistakes_in_mods_are_named() {
        let mut city = City::living().ok().unwrap();
        let mut file = read(EXAMPLE.as_bytes()).unwrap();
        file.goods[0].price = 0.0;
        let text = added(&file, city.add_mod(&file)).unwrap_err();
        assert_eq!(
            text,
            "The mod has a mistake. “price” of “garden_city_flowers” must be: 1 to 1000."
        );
        let text = why_not(&read(b"{}").unwrap_err());
        assert!(text.contains("missing field"), "{text}");
    }

    #[test]
    fn players_read_which_other_mod_is_missing_or_in_the_way() {
        let needed = |version: Option<&str>| NeededMod {
            id: "base".to_owned(),
            version: version.map(str::to_owned),
        };
        let missing = why_not(&ModError::Missing(needed(None)));
        assert_eq!(
            missing,
            "This mod needs the mod “base”, so add that one first."
        );
        let old = ModError::Old {
            needed: needed(Some("2")),
            has: "1.4".to_owned(),
        };
        assert_eq!(
            why_not(&old),
            "This mod needs the mod “base” from version 2 on, but the city has version 1.4."
        );
        let conflict = ModError::Conflict("new".to_owned(), "base".to_owned());
        assert!(why_not(&conflict).contains("“new” cannot be in a city with the mod “base”"));
    }
}
