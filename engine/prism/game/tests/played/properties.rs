//! What must be so whatever players do. Each seed is a player of its own, so a failure can be
//! played again with `PRISM_SEEDS=<seed>..<seed + 1>`.

use std::thread;

use prism_city::city::City;
use prism_city::invariants::Checker;
use prism_world::random::SeededRandom;

use crate::{player, readings, saves};

const TICKS: u64 = 400;

/// How often a city is saved and opened again.
const SAVE_TICKS: u64 = 20;

/// The seeds that are played: a few, or those that someone asks for.
fn seeds() -> std::ops::Range<u32> {
    let usual = 1_000..1_012;
    let Ok(asked) = std::env::var("PRISM_SEEDS") else {
        return usual;
    };
    let ends = asked.split_once("..").expect("like 0..100");
    let end = |text: &str| text.parse().expect("a number");
    end(ends.0)..end(ends.1)
}

/// A save must open as the same city.
fn opens_again(city: &City) -> Result<(), String> {
    let kept = readings::save(city);
    let opened = City::load(kept.as_bytes()).map_err(|it| format!("not opened again: {it:?}"))?;
    if readings::save(&opened) == kept {
        Ok(())
    } else {
        Err("another city after opening it again".to_owned())
    }
}

/// Plays a city and returns the first thing that is wrong.
fn play(seed: u32, save: &str) -> Result<(), String> {
    let mut city = City::load(save.as_bytes()).map_err(|it| format!("{it:?}"))?;
    let mut random = SeededRandom::new(seed);
    let mut checker = Checker::default();
    player::found_utilities(&mut city, &mut random);
    for tick in 1..=TICKS {
        if random.next_below(3) == 0 {
            let (what, outcome) = player::play(&mut city, &mut random);
            if let Some(it) = checker.check(&city).first() {
                return Err(format!("tick {tick}, after “{what}” ({outcome:?}): {it}"));
            }
        }
        city.step().map_err(|it| format!("tick {tick}: {it:?}"))?;
        if let Some(it) = checker.check(&city).first() {
            return Err(format!("tick {tick}: {it}"));
        }
        if tick % SAVE_TICKS == 0 {
            opens_again(&city).map_err(|it| format!("tick {tick}: {it}"))?;
        }
    }
    Ok(())
}

#[test]
fn no_player_can_break_an_invariant() {
    let mut cities: Vec<_> = saves::read("towns.jsonl").into_iter().collect();
    cities.push((
        "living".to_owned(),
        readings::save(&City::living().ok().expect("a city")),
    ));
    let seeds = seeds();
    let threads = thread::available_parallelism().map_or(1, usize::from);
    let next = std::sync::atomic::AtomicU32::new(seeds.start);
    let mut broken: Vec<(u32, String)> = thread::scope(|scope| {
        let work = || {
            let mut mine = Vec::new();
            loop {
                let seed = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                if seed >= seeds.end {
                    return mine;
                }
                let (name, save) = &cities[seed as usize % cities.len()];
                if let Err(why) = play(seed, save) {
                    mine.push((seed, format!("seed {seed}, {name}: {why}")));
                }
            }
        };
        let workers: Vec<_> = (0..threads).map(|_| scope.spawn(work)).collect();
        let found = workers
            .into_iter()
            .flat_map(|it| it.join().expect("a city"));
        found.collect()
    });
    broken.sort_unstable();
    assert!(broken.is_empty(), "{broken:#?}");
}
