//! What becomes of cities that are played for a while.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::thread;

use prism_city::city::City;
use prism_city::ecs::Workers;
use prism_city::invariants::Checker;
use prism_domain::compat::city_save::ByZone;
use prism_game::panels::housing::Sample;
use prism_world::random::SeededRandom;
use prism_world::terrain_generator::Preset;
use prism_world::world::World;

use prism_city::recording::{Recording, mark as mark_of};

use crate::{player, readings, saves};

/// How often the marks are taken.
const READING_TICKS: u64 = 60;

struct Game {
    name: String,
    save: String,
    ticks: u64,
    /// None if nobody plays, so that the city lives on its own.
    seed: Option<u32>,
}

struct Played {
    marks: Vec<String>,
    /// What must be so in every city and was not, with the first time.
    broken: BTreeMap<&'static str, String>,
    done: BTreeSet<&'static str>,
    /// What was refused, and why.
    refused: BTreeSet<(&'static str, String)>,
}

/// A city with debt that could not pay its bills for months.
fn broke() -> Option<City> {
    let mut city = City::living().ok()?;
    let live = |city: &mut City, ticks| (0..ticks).try_for_each(|_| city.step().ok());
    live(&mut city, 100)?;
    city.issue_bond(50_000.0, 60).ok()?;
    city.set_taxes(ByZone::default()).ok()?;
    let mut save: serde_json::Value = serde_json::from_str(&readings::save(&city)).ok()?;
    save["treasury"] = serde_json::json!({ "balance": 0.0, "transactions": [] });
    let mut city = City::load(save.to_string().as_bytes()).ok()?;
    live(&mut city, 150)?;
    Some(city)
}

fn games() -> Vec<Game> {
    let game = |name: &str, city: Option<City>, ticks, seed| Game {
        name: name.to_owned(),
        save: readings::save(&city.expect(name)),
        ticks,
        seed,
    };
    let mut games = vec![
        game("starter", City::starter().ok(), 600, None),
        game("living", City::living().ok(), 600, None),
        game("living, played", City::living().ok(), 3_000, Some(3)),
        game("broke", broke(), 600, None),
        game("broke, played", broke(), 3_000, Some(4)),
    ];
    for (code, seed) in (0..).zip(20..) {
        let Some(preset) = Preset::from_code(code) else {
            break;
        };
        let world = World::generate(seed, 48, 36, 30.0, preset);
        let city = world.ok().and_then(|it| City::found(&it, 2e6).ok());
        games.push(game(&format!("new land {code}"), city, 600, Some(seed)));
    }
    for (number, (name, save)) in (1..).zip(saves::read("towns.jsonl")) {
        games.push(Game {
            name,
            save,
            ticks: if number % 4 == 0 { 3_000 } else { 1_500 },
            seed: (number % 5 != 1).then_some(number),
        });
    }
    games
}

/// FNV-1a, with 64 bits.
fn mark(text: &str) -> String {
    let hash = text.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
    });
    format!("{hash:016x}")
}

fn write_texts(folder: &Path, name: &str, texts: &[(&str, String)]) {
    let folder = folder.join(name.replace([' ', ','], "-"));
    std::fs::create_dir_all(&folder).expect("a folder");
    for (part, text) in texts {
        std::fs::write(folder.join(part), text).expect("a file");
    }
}

fn play(game: &Game, texts_in: Option<&Path>) -> Played {
    let Game {
        name,
        save,
        ticks,
        seed,
    } = game;
    let open = |save: &str| City::load(save.as_bytes()).expect(name);
    let mut city = open(save);
    let mut start = Sample::of(&city);
    let mut random = SeededRandom::new(seed.unwrap_or(1));
    // What is looked at must not change what is done.
    let mut looks = SeededRandom::new(seed.unwrap_or(1) + 1_000);
    let mut show = readings::show();
    let mut edits = 0;
    let mut checker = Checker::default();
    let mut played = Played {
        marks: Vec::new(),
        broken: BTreeMap::new(),
        done: BTreeSet::new(),
        refused: BTreeSet::new(),
    };
    if seed.is_some() {
        player::found_utilities(&mut city, &mut random);
    }
    for tick in 1..=*ticks {
        let outcomes = match seed {
            None => Vec::new(),
            Some(_) if tick == 1 => player::play_all(&mut city, &mut random),
            Some(_) if random.next_below(5) == 0 => vec![player::play(&mut city, &mut random)],
            Some(_) => Vec::new(),
        };
        edits += outcomes.len() as u64;
        for (what, outcome) in outcomes {
            match outcome {
                Ok(()) => played.done.insert(what),
                Err(why) => played.refused.insert((what, why)),
            };
        }
        city.step().expect(name);
        for violation in checker.check(&city) {
            let first = played.broken.entry(violation.invariant);
            first.or_insert_with(|| format!("{name}, tick {tick}: {violation}"));
        }
        // Half-way, the player goes on from a save.
        if tick == ticks / 2 / READING_TICKS * READING_TICKS + 7 {
            city = open(&readings::save(&city));
            start = Sample::of(&city);
            show.close();
        }
        if tick % READING_TICKS == 0 {
            let texts = [
                ("save", readings::save(&city)),
                ("panels", readings::panels(&mut city, &start)),
                ("cells", readings::cells(&mut city, &mut looks)),
                ("overlays", readings::overlays(&city)),
                (
                    "picture",
                    readings::picture(&city, &mut show, &mut looks, edits),
                ),
            ];
            let marks = texts.each_ref().map(|(_, text)| mark(text));
            played.marks.push(format!("{tick} {}", marks.join(" ")));
            if let Some(folder) = texts_in {
                write_texts(&folder.join(name), &tick.to_string(), &texts);
            }
        }
    }
    played
}

fn record() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/futures.txt")
}

/// The marks by game, from lines under its name.
fn read_marks(text: &str) -> BTreeMap<&str, Vec<&str>> {
    let mut marks = BTreeMap::new();
    let mut name = "";
    for line in text.lines().filter(|it| !it.starts_with('#')) {
        match line.strip_prefix("  ") {
            Some(mark) => marks.entry(name).or_insert_with(Vec::new).push(mark),
            None => name = line,
        }
    }
    marks
}

/// One report per city, in checkpoint order, even if the actual run ends early.
fn replay_difference(name: &str, before: &[&str], after: &[String]) -> Option<String> {
    let at = (0..before.len().max(after.len()))
        .find(|&at| before.get(at).copied() != after.get(at).map(String::as_str))?;
    let was = before.get(at).copied();
    let now = after.get(at).map(String::as_str);
    let tick = now
        .or(was)
        .and_then(|mark| mark.split_whitespace().next())
        .unwrap_or("unknown");
    let reason = match (was, now) {
        (Some(was), Some(now)) => {
            let was: Vec<_> = was.split_whitespace().collect();
            let now: Vec<_> = now.split_whitespace().collect();
            let labels = ["tick", "save", "panels", "cells", "overlays", "picture"];
            let mut changed: Vec<_> = labels
                .iter()
                .enumerate()
                .filter(|(at, _)| was.get(*at) != now.get(*at))
                .map(|(_, label)| *label)
                .collect();
            if changed.is_empty() || was.len() != labels.len() || now.len() != labels.len() {
                changed.push("record format");
            }
            format!("changed: {}", changed.join(", "))
        }
        (Some(_), None) => format!("missing actual checkpoint at tick {tick}"),
        (None, Some(_)) => format!("unexpected actual checkpoint at tick {tick}"),
        (None, None) => return None,
    };
    Some(format!(
        "{name}, checkpoint {} (tick {tick})\n  {reason}\n  was {}\n  is  {}",
        at + 1,
        was.unwrap_or("nothing"),
        now.unwrap_or("nothing"),
    ))
}

#[test]
fn replay_diagnostics_name_changed_outputs_and_tick() {
    let before = ["60 a b c d e", "120 f g h i j"];
    let after = ["60 a b c d e".to_owned(), "120 F g H i j".to_owned()];
    let report = replay_difference("starter", &before, &after).expect("changed outputs");
    assert!(report.contains("starter, checkpoint 2"));
    assert!(report.contains("tick 120"));
    assert!(report.contains("changed: save, cells"));
    assert!(report.contains("was 120 f g h i j"));
    assert!(report.contains("is  120 F g H i j"));
    assert!(!report.contains("changed: panels"));
}

#[test]
fn replay_diagnostics_detect_missing_and_extra_checkpoints() {
    let recorded = ["60 a b c d e", "120 f g h i j"];
    let empty = replay_difference("starter", &recorded, &[]).expect("no checkpoints");
    assert!(empty.contains("missing actual checkpoint at tick 60"));
    let actual = ["60 a b c d e".to_owned()];
    let report = replay_difference("starter", &recorded, &actual).expect("missing checkpoint");
    assert!(report.contains("checkpoint 2"));
    assert!(report.contains("missing actual checkpoint at tick 120"));
    let report = replay_difference("starter", &recorded[..1], &recorded.map(str::to_owned))
        .expect("extra checkpoint");
    assert!(report.contains("unexpected actual checkpoint at tick 120"));
}

#[test]
fn replay_diagnostics_accept_identical_and_empty_recordings() {
    assert_eq!(replay_difference("empty", &[], &[]), None);
    let before = ["60 a b c d e"];
    assert_eq!(
        replay_difference("same", &before, &before.map(str::to_owned)),
        None
    );
}

#[test]
fn replay_diagnostics_show_tick_changes_and_bound_the_report() {
    let report = replay_difference("city", &["60 a b c d e"], &["120 a b c d e".to_owned()])
        .expect("tick differs");
    assert!(report.contains("changed: tick"));
    let after = vec!["60 A b c d e".to_owned(); 1000];
    let report = replay_difference("city", &["60 a b c d e"], &after).expect("first difference");
    assert!(report.contains("checkpoint 1"));
    assert!(!report.contains("checkpoint 2"));
    assert!(report.len() < 300);
}

#[test]
fn cities_have_the_futures_that_they_had() {
    let texts_in = std::env::var_os("PRISM_TEXTS").map(PathBuf::from);
    let texts_in = texts_in.as_deref();
    let games = games();
    let threads = thread::available_parallelism().map_or(1, usize::from);
    let next = std::sync::atomic::AtomicUsize::new(0);
    let mut played: Vec<(usize, Played)> = thread::scope(|scope| {
        let work = || {
            let mut mine = Vec::new();
            loop {
                let at = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                match games.get(at) {
                    Some(game) => mine.push((at, play(game, texts_in))),
                    None => return mine,
                }
            }
        };
        let workers: Vec<_> = (0..threads).map(|_| scope.spawn(work)).collect();
        let done = workers
            .into_iter()
            .flat_map(|it| it.join().expect("a city"));
        done.collect()
    });
    played.sort_by_key(|it| it.0);

    let broken: Vec<_> = played.iter().flat_map(|it| it.1.broken.values()).collect();
    assert!(broken.is_empty(), "{broken:#?}");

    if std::env::var_os("PRISM_RECORD").is_some() {
        let mut text =
            "# Tick, save, panels, cells, overlays, picture. See played/main.rs.\n".to_owned();
        for (at, played) in &played {
            text += &format!("{}\n", games[*at].name);
            for mark in &played.marks {
                text += &format!("  {mark}\n");
            }
        }
        std::fs::write(record(), text).expect("a record");
    }
    let text = std::fs::read_to_string(record()).expect("a record");
    let marks = read_marks(&text);
    let mut changed = Vec::new();
    for (at, played) in &played {
        let name = games[*at].name.as_str();
        let before = marks.get(name).cloned().unwrap_or_default();
        if let Some(report) = replay_difference(name, &before, &played.marks) {
            changed.push(report);
        }
    }
    assert!(
        changed.is_empty(),
        "{} of {} cities have another future. See played/main.rs.\n{}",
        changed.len(),
        games.len(),
        changed.join("\n")
    );
    let done: BTreeSet<_> = played.iter().flat_map(|it| &it.1.done).copied().collect();
    let refused: BTreeSet<_> = played.iter().flat_map(|it| &it.1.refused).collect();
    for what in player::names() {
        let why: Vec<_> = refused.iter().filter(|it| it.0 == what).collect();
        assert!(done.contains(what), "{what} never worked: {why:?}");
    }
    assert!(refused.len() > 40, "too little was refused");
}

/// What players do is noted whole: a city that is played again from its journal is the same,
/// whatever they did.
#[test]
fn replayed_session_matches_played_session_byte_for_byte() {
    let towns = saves::read("towns.jsonl");
    let sessions = towns
        .iter()
        .zip(100_u32..)
        .step_by(3)
        .map(|((name, save), seed)| {
            move || {
                let mut city = City::load(save.as_bytes()).expect(name);
                let mut random = SeededRandom::new(seed);
                player::found_utilities(&mut city, &mut random);
                player::play_all(&mut city, &mut random);
                for _ in 0..250 {
                    city.step().expect(name);
                    let _ = player::play(&mut city, &mut random);
                }
                let recording = Recording::of(&city).expect(name);
                let file = recording.file().expect(name);
                let opened = Recording::open(&file).expect(name);
                assert!(
                    opened.edits().len() > 50,
                    "{name}: {}",
                    opened.edits().len()
                );
                let again = opened.play(|_| {}).expect(name);
                assert_eq!(mark_of(&again).as_deref(), Some(opened.mark()), "{name}");
            }
        });
    thread::scope(|scope| {
        let players: Vec<_> = sessions.map(|it| scope.spawn(it)).collect();
        for player in players {
            player.join().expect("plays");
        }
    });
}

/// Several cores do parts of a tick, which must not change anything, whoever is done first.
#[test]
fn cities_are_the_same_with_any_number_of_workers() {
    let towns = saves::read("towns.jsonl");
    let towns = towns.iter().zip(200_u32..).skip(1).step_by(3);
    thread::scope(|scope| {
        for ((name, save), seed) in towns {
            scope.spawn(move || {
                let play = |workers: usize| {
                    let mut city = City::load(save.as_bytes()).expect(name);
                    city.set_workers(Workers::threads(workers));
                    let mut random = SeededRandom::new(seed);
                    player::found_utilities(&mut city, &mut random);
                    player::play_all(&mut city, &mut random);
                    for _ in 0..200 {
                        city.step().expect(name);
                        let _ = player::play(&mut city, &mut random);
                    }
                    serde_json::to_string(&city.saved()).expect(name)
                };
                let alone = play(1);
                for workers in [2, 5] {
                    // Not `assert_eq`, which would write both saves.
                    assert!(play(workers) == alone, "{name}: {workers} workers");
                }
            });
        }
    });
}

/// Exercise the opt-in policy on a real session without reassigning existing random edits.
#[test]
fn catch_up_policy_replays_at_the_same_school_round() {
    let mut city = City::living().unwrap_or_else(|reason| panic!("{}", reason.0));
    for _ in 0..100 {
        city.step().expect("ready schools");
    }
    city.offer_catch_up(true);
    for _ in 0..50 {
        city.step().expect("school round");
    }
    assert!(city.school_attendance().recovered() > 0.0);
    city.offer_catch_up(false);
    let recording = Recording::of(&city).expect("recording");
    let replayed = recording.play(|_| {}).expect("same edits");
    assert_eq!(mark_of(&replayed), mark_of(&city));
}
