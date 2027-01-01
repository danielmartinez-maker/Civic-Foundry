//! Ticks of a city must not take much longer than they do now.
//!
//! How long a tick takes depends on the machine, so times are only compared with others of the
//! same run, and the same ticks are played several times to keep the fastest. See
//! `docs/PERFORMANCE_BUDGETS.md`.

#![allow(
    clippy::unwrap_used,
    reason = "a test stops where something is missing"
)]

#[path = "../examples/grid/mod.rs"]
mod grid;

use std::time::Instant;

use prism_city::city::City;

/// Two months, so that all that happens now and then is among them.
const TICKS: usize = 100;
const PLAYS: usize = 5;
/// How many times as long as a usual tick the longest one may take.
const LONGEST: f64 = 16.0;
/// How many times as long as `yardstick` all ticks may take.
const ALL: f64 = 70.0;

fn seconds(work: impl FnOnce()) -> f64 {
    let start = Instant::now();
    work();
    start.elapsed().as_secs_f64()
}

/// Work that never changes, to see how fast this machine is.
fn yardstick() -> f64 {
    let fastest = (0..PLAYS).map(|_| {
        seconds(|| {
            let mut places: Vec<u32> = (0..1 << 18).collect();
            let mut at = 1_u32;
            for _ in 0..4_000_000 {
                at = at.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                let place = (at >> 14) as usize;
                places[place] = places[place].wrapping_add(at);
            }
            std::hint::black_box(&places);
        })
    });
    fastest.fold(f64::INFINITY, f64::min)
}

/// The fastest that each tick was.
fn ticks(city: &City) -> [f64; TICKS] {
    let mut fastest = [f64::INFINITY; TICKS];
    for _ in 0..PLAYS {
        let mut city = city.clone();
        for known in &mut fastest {
            let took = seconds(|| city.step().unwrap());
            *known = known.min(took);
        }
    }
    fastest
}

#[test]
fn ticks_of_a_city_take_no_longer_than_they_may() {
    let mut city = grid::build(8);
    city.settle(2_000.0).ok().unwrap();
    for _ in 0..100 {
        city.step().unwrap();
    }
    let ticks = ticks(&city);
    let all: f64 = ticks.iter().sum();
    let longest = ticks.iter().copied().fold(0.0, f64::max) / (all / TICKS as f64);
    let all = all / yardstick();
    let told =
        format!("the longest tick is {longest:.1} usual ones, and all are {all:.1} yardsticks");
    assert!(longest < LONGEST, "too much in one tick: {told}");
    assert!(all < ALL, "ticks take too long: {told}");
}
