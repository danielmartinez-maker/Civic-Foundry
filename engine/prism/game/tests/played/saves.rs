//! The saves in `tests/saves`, which the TypeScript game wrote before it was retired.
//!
//! Each line is a whole save, or one as changes to an earlier one.

use std::collections::HashMap;
use std::path::Path;

use prism_city::city::City;
use serde::Deserialize;
use serde_json::Value;

#[derive(Deserialize)]
struct Line {
    name: String,
    save: Option<Value>,
    /// The save that this one starts from.
    from: Option<String>,
    /// A path, and what to put there. Without a value, it is removed.
    #[serde(default)]
    changes: Vec<(String, Option<Kept>)>,
}

/// Tells `null` as a value from no value.
#[derive(Deserialize)]
struct Kept {
    value: Value,
}

fn change(save: &mut Value, path: &str, kept: Option<&Kept>) {
    let (parent, key) = path.rsplit_once('/').expect("a path");
    let parent = save.pointer_mut(parent).expect(path);
    let key = key.replace("~1", "/").replace("~0", "~");
    match (parent, kept) {
        (Value::Object(fields), Some(kept)) => {
            fields.insert(key, kept.value.clone());
        }
        (Value::Object(fields), None) => {
            fields.remove(&key).expect(path);
        }
        (Value::Array(items), kept) => {
            let at: usize = key.parse().expect(path);
            match kept {
                Some(kept) if at < items.len() => items[at] = kept.value.clone(),
                Some(kept) => items.push(kept.value.clone()),
                None => items.truncate(at),
            }
        }
        _ => panic!("nothing can be at {path}"),
    }
}

/// The saves of a file with their names, in the order of its lines.
pub fn read(file: &str) -> Vec<(String, String)> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/saves");
    let text = std::fs::read_to_string(path.join(file)).expect(file);
    let mut known: HashMap<String, Value> = HashMap::new();
    let mut saves = Vec::new();
    for line in text.lines() {
        let line: Line = serde_json::from_str(line).expect(file);
        let mut save = match (line.save, line.from) {
            (Some(save), _) => save,
            (None, from) => known[&from.expect(&line.name)].clone(),
        };
        for (path, kept) in &line.changes {
            change(&mut save, path, kept.as_ref());
        }
        saves.push((line.name.clone(), save.to_string()));
        known.insert(line.name, save);
    }
    saves
}

#[test]
fn every_old_format_loads_as_the_same_city() {
    let saves = read("formats.jsonl");
    assert_eq!(saves.len(), 27, "version 9 to 34, and format 1");
    let cities = saves.iter().map(|(name, save)| {
        City::load(save.as_bytes()).unwrap_or_else(|error| panic!("{name}: {error:?}"))
    });
    let cities: Vec<_> = cities.collect();
    let newest = cities.last().expect("a city");
    assert!(newest.population() > 100.0);
    for ((name, _), city) in saves.iter().zip(&cities) {
        assert_eq!(city.tick, newest.tick, "{name}");
        assert_eq!(city.population(), newest.population(), "{name}");
        let [mine, theirs] = [city, newest].map(|it| {
            let saved = serde_json::to_value(it.saved()).expect("JSON");
            ["world", "roads", "treasury", "urbanFabric"].map(|part| saved[part].clone())
        });
        assert_eq!(mine, theirs, "{name}");
    }
}

#[test]
fn damaged_saves_are_refused() {
    let saves = read("damaged.jsonl");
    let (whole, damaged): (Vec<_>, Vec<_>) = saves
        .iter()
        .partition(|(name, _)| name.starts_with("whole"));
    assert!(damaged.len() > 400, "{}", damaged.len());
    for (name, save) in whole {
        City::load(save.as_bytes()).unwrap_or_else(|error| panic!("{name}: {error:?}"));
    }
    for (name, save) in damaged {
        assert!(City::load(save.as_bytes()).is_err(), "{name} was opened");
    }
}

#[test]
fn what_is_not_a_save_is_refused() {
    for text in ["", "{", "null", "[]", "\"\u{e9}\""] {
        assert!(City::load(text.as_bytes()).is_err(), "{text}");
    }
}

/// Every city goes on from its save as another copy of it does.
#[test]
fn a_saved_city_opens_as_it_was() {
    for (name, save) in read("towns.jsonl") {
        let city = City::load(save.as_bytes()).expect(&name);
        let first = serde_json::to_string(&city.saved()).expect("JSON");
        let again = City::load(first.as_bytes()).expect(&name);
        let second = serde_json::to_string(&again.saved()).expect("JSON");
        assert!(first == second, "{name} changed when it was opened again");
    }
}

/// KRN-05: a format 1 save (no kernel identity) loads with the same city,
/// identities are assigned, and the lot building and the standing building
/// are one entity carrying the same identity.
#[test]
fn format_1_save_loads_with_identical_city() {
    let saves = read("formats.jsonl");
    let (name, save) = saves.last().expect("format 1");
    let city = City::load(save.as_bytes()).unwrap_or_else(|error| panic!("{name}: {error:?}"));
    assert!(city.population() > 100.0);
    let buildings = city.buildings();
    assert!(!buildings.on_lots().is_empty());
    let mut ids = std::collections::HashSet::new();
    for &cell in buildings.on_lots().keys() {
        let id = buildings.id_at(cell).expect("identity assigned on load");
        assert!(ids.insert(id.packed()), "identities are unique");
        assert_eq!(buildings.cell_of(id), Some(cell));
    }
    // One entity: every standing building that carries a kernel identity
    // names a live lot building, never a second identity space.
    for standing in buildings.standing() {
        if let Some(packed) = standing.kernel_id {
            assert!(
                ids.contains(&packed),
                "standing identity is the lot identity"
            );
        }
    }
    // Saving and reloading preserves the assigned identities exactly.
    let saved = serde_json::to_string(&city.saved()).expect("JSON");
    let again = City::load(saved.as_bytes()).expect("reload");
    assert_eq!(again.population(), city.population());
    for &cell in buildings.on_lots().keys() {
        assert_eq!(again.buildings().id_at(cell), buildings.id_at(cell));
    }
}
