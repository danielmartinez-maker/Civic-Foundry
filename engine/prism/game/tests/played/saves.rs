//! The saves in `tests/saves`, which the TypeScript game wrote before it was retired.
//!
//! Each line is a whole save, or one as changes to an earlier one.

use std::collections::HashMap;
use std::path::Path;

use prism_city::city::City;
use serde::Deserialize;
use serde_json::Value;

use crate::readings;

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
    assert_eq!(saves.len(), 28, "version 9 to 34, and formats 1 and 2");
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
    let opened = damaged
        .iter()
        .filter(|(_, save)| City::load(save.as_bytes()).is_ok());
    let opened: Vec<_> = opened.map(|(name, _)| name).collect();
    assert!(opened.is_empty(), "opened {opened:?}");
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

#[test]
fn format_1_save_loads_with_identical_city() {
    let saves = read("formats.jsonl");
    let format_1 = saves.iter().find(|(name, _)| name == "format 1");
    let (_, before) = format_1.expect("format 1");
    assert!(!before.contains("kernelId"));
    let mut city = City::load(before.as_bytes()).expect("opens");
    let cells: Vec<_> = city.buildings().on_lots().keys().copied().collect();
    let ids: Vec<_> = cells.iter().map(|&it| city.buildings().id_at(it)).collect();
    assert!(!ids.is_empty() && ids.iter().all(Option::is_some));

    // All but the identities is saved as it was opened.
    let saved = readings::save(&city);
    let mut without: Value = serde_json::from_str(&saved).expect("JSON");
    without
        .as_object_mut()
        .expect("city")
        .remove("buildingIdentity");
    for lot in without["buildings"]["items"].as_array_mut().expect("lots") {
        assert!(
            lot.as_object_mut()
                .expect("lot")
                .remove("kernelId")
                .is_some()
        );
    }
    let mut plain = City::load(without.to_string().as_bytes()).expect("opens");
    assert_eq!(readings::save(&plain), saved);

    // It goes on the same, whether it was saved and opened or not.
    let mut again = City::load(saved.as_bytes()).expect("opens again");
    for city in [&mut city, &mut again, &mut plain] {
        (0..600).for_each(|_| city.step().expect("ticks"));
    }
    assert!(readings::save(&city) == readings::save(&again));
    assert!(readings::save(&city) == readings::save(&plain));
}

/// How many people live in each building or lost it, and what all households have and owe in cents.
fn counted(save: &Value) -> (HashMap<String, f64>, [f64; 2]) {
    let mut homes = HashMap::new();
    let mut money = [0.0; 2];
    let households = save["residents"]["households"].as_array();
    for household in households.expect("households") {
        let home = household["buildingId"].as_str().unwrap_or_default();
        let people = household["people"].as_array().expect("people").len();
        *homes.entry(home.to_owned()).or_default() += people as f64;
        for (sum, part) in money.iter_mut().zip(["savings", "debt"]) {
            *sum += household[part].as_f64().unwrap_or_default();
        }
    }
    (homes, money)
}

#[test]
fn household_agents_conserve_population_and_money_on_migration_from_cohorts() {
    let mut seen = 0;
    for (name, text) in [read("formats.jsonl"), read("towns.jsonl")].concat() {
        let old: Value = serde_json::from_str(&text).expect("JSON");
        let Some(cohorts) = old["households"]["cohorts"].as_array() else {
            continue;
        };
        seen += 1;
        let city = City::load(text.as_bytes()).expect(&name);
        let new = serde_json::to_value(city.saved()).expect("JSON");
        let (homes, money) = counted(&new);
        let people: f64 = homes.values().sum();
        assert_eq!(people, old["population"], "{name}");

        let mut before: HashMap<&str, f64> = HashMap::new();
        for it in old["housingState"]["allocations"]
            .as_array()
            .expect("homes")
        {
            let home = it["buildingId"].as_str().expect("a building");
            *before.entry(home).or_default() += it["residents"].as_f64().expect("residents");
        }
        for (home, before) in before {
            let after = homes.get(home).copied().unwrap_or_default();
            // Each income and tenure there can be rounded by itself.
            assert!(
                (after - before).abs() < 6.0,
                "{name} {home}: {before} {after}"
            );
        }
        for (part, after) in ["savings", "debt"].into_iter().zip(money) {
            let each = |it: &Value, part: &str| it[part].as_f64().expect("a number");
            let mut before: f64 = cohorts
                .iter()
                .map(|it| each(it, "households") * each(it, part))
                .sum();
            if let Some(evicted) = old["households"]["evicted"].as_object() {
                let evicted = evicted.values();
                before += evicted
                    .map(|it| each(it, "people") * each(it, part))
                    .sum::<f64>();
            }
            assert!(
                (after - before).abs() <= 1.0,
                "{name} {part}: {before} {after}"
            );
        }
        assert_eq!(
            counted(&serde_json::from_str(&readings::save(&city)).expect("JSON")).1,
            money
        );
    }
    assert!(seen > 10, "{seen}");
}

/// People from older saves had their last month at another tick than the game has now.
#[test]
fn cities_from_older_saves_go_on_and_open_again() {
    std::thread::scope(|scope| {
        for (name, save) in [read("formats.jsonl"), read("towns.jsonl")].concat() {
            scope.spawn(move || {
                let mut city = City::load(save.as_bytes()).expect(&name);
                for _ in 0..24 {
                    (0..25).for_each(|_| city.step().expect(&name));
                    let saved = readings::save(&city);
                    let opened = City::load(saved.as_bytes());
                    let opened = opened.unwrap_or_else(|_| panic!("{name} at {}", city.tick));
                    assert!(readings::save(&opened) == saved, "{name} at {}", city.tick);
                    city = opened;
                }
            });
        }
    });
}
