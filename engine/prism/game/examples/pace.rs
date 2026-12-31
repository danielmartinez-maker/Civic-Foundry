//! Times a town, a city and a metropolis: `cargo run --release --example pace`.
//!
//! Each is built anew on a plain, filled with people, lives for a while and is then timed. Compare only runs
//! on the same machine. The state at the end shows whether two versions did the same work.
//! With a number, only that many of them are timed, and with a folder too, a save of each goes there.
//!
//! `pace grow 400000 [folder]` builds and times one city of that many people. That can take an hour
//! and more memory than a computer has.

mod grid;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::Instant;

use prism_city::city::City;
use prism_game::scene::art::Sheet;
use prism_game::scene::camera::Point;
use prism_game::scene::mesh::Mesh;
use prism_game::scene::palette::Colors;
use prism_game::scene::show::{Show, Wish};

/// The median and the largest, in milliseconds.
fn spread(mut times: Vec<f64>) -> String {
    times.sort_by(f64::total_cmp);
    let largest = times.last().copied().unwrap_or_default();
    format!("{:8.2} {largest:8.2}", times[times.len() / 2])
}

/// The most memory that this program ever used, where Linux tells it.
fn most_memory() -> Option<String> {
    let status = std::fs::read_to_string("/proc/self/status").ok()?;
    let line = status.lines().find_map(|it| it.strip_prefix("VmHWM:"))?;
    let kilobytes: f64 = line.trim().strip_suffix(" kB")?.parse().ok()?;
    Some(format!("{:.1} GB", kilobytes / 1e6))
}

fn time(
    build: fn(usize) -> City,
    (blocks, population): (usize, f64),
    (growth, ticks): (u64, usize),
    folder: Option<&Path>,
) {
    let start = Instant::now();
    let mut city = build(blocks);
    if city.settle(population).is_err() {
        panic!("a city for them");
    }
    let built = start.elapsed().as_secs_f64();
    eprintln!("{population} people: built after {built:.0} s");
    for _ in 0..growth {
        city.step().expect("a tick");
        if city.tick.is_multiple_of(20) {
            let seconds = start.elapsed().as_secs_f64();
            eprintln!("  tick {} after {seconds:.0} s", city.tick);
        }
    }
    let grown = start.elapsed().as_secs_f64() - built;
    if let Some(folder) = folder {
        let file = folder.join(format!("city-{population}.json"));
        let save = city.save_file().expect("a save");
        std::fs::write(file, save).expect("a folder to write to");
    }
    // One background job copies the city and retires an old copy. Time
    // this separately so the cost of running one or many ticks stays clear.
    let mut copies = Vec::new();
    for _ in 0..30 {
        let start = Instant::now();
        drop(std::hint::black_box(city.clone()));
        copies.push(start.elapsed().as_secs_f64() * 1_000.0);
    }
    let mut kinds: [(&str, Vec<f64>); 3] =
        ["tick", "round", "month"].map(|name| (name, Vec::new()));
    let mut systems = BTreeMap::new();
    let simulation = Instant::now();
    for _ in 0..ticks {
        let start = Instant::now();
        let mut last = (None, start);
        let mut end = |next| {
            let now = Instant::now();
            if let Some(name) = std::mem::replace(&mut last.0, next) {
                let spent: &mut (f64, f64) = systems.entry(name).or_default();
                let took = (now - last.1).as_secs_f64() * 1_000.0;
                *spent = (spent.0 + took, spent.1.max(took));
            }
            last.1 = now;
        };
        city.step_watched(|name| end(Some(name))).expect("a tick");
        end(None);
        let took = start.elapsed().as_secs_f64() * 1_000.0;
        let kind = match city.tick {
            tick if tick.is_multiple_of(50) => 2,
            tick if tick.is_multiple_of(10) => 1,
            _ => 0,
        };
        kinds[kind].1.push(took);
    }
    let elapsed = simulation.elapsed().as_secs_f64();
    let mut show = Show::rich();
    for sheet in Sheet::ALL {
        show.add_sheet(sheet);
    }
    let mut pictures = Vec::new();
    for frame in 0..60_u32 {
        // Two pictures to a tick, as at the usual speed.
        if frame.is_multiple_of(2) {
            city.step().expect("a tick");
        }
        let start = Instant::now();
        let wish = Wish {
            overlay: None,
            colors: Colors::Usual,
            parcel: None,
            selected: None,
            path: &[],
            speed: 1.0,
            tick_share: f64::from(frame % 2) / 2.0,
            now_ms: f64::from(frame) * 16.0,
            is_still: false,
            screen: Point::new(1920.0, 1080.0),
            edits: 0,
        };
        show.update(&city, &wish);
        let mut mesh = Mesh::default();
        for part in show.frame() {
            mesh.add(part, &show.camera);
        }
        std::hint::black_box(&mesh);
        pictures.push(start.elapsed().as_secs_f64() * 1_000.0);
    }
    let start = Instant::now();
    let save = serde_json::to_string(&city.saved()).expect("JSON");
    let saving = start.elapsed().as_secs_f64() * 1_000.0;
    let start = Instant::now();
    City::load(save.as_bytes()).expect("a city");
    let loading = start.elapsed().as_secs_f64() * 1_000.0;

    println!(
        "\n{0} x {0} cells, {1} residents, {2} buildings, {3} cars, {4:.2}, at tick {5}",
        blocks * 4 + 1,
        city.population(),
        city.lots()
            .iter()
            .filter(|it| city.standing_at(it.cell).is_some())
            .count(),
        city.traffic().trips().count(),
        city.treasury.balance(),
        city.tick,
    );
    println!("  built in {built:.2} s, {growth} ticks of growth in {grown:.2} s");
    println!(
        "  {ticks} simulation ticks in {elapsed:.3} s, {:.1} ticks/s",
        ticks as f64 / elapsed
    );
    println!("  milliseconds   median  largest");
    println!("  copy + drop  {}", spread(copies));
    for (name, times) in kinds {
        println!("  {name:12} {}", spread(times));
    }
    println!("  system                     all ticks  largest");
    let mut systems: Vec<_> = systems.into_iter().collect();
    systems.sort_by(|a, b| b.1.0.total_cmp(&a.1.0));
    for (name, (all, largest)) in systems.into_iter().take(12) {
        println!("  {name:26} {all:9.1} {largest:8.2}");
    }
    println!("  picture      {}", spread(pictures.split_off(1)));
    println!("  first picture{:8.2}", pictures[0]);
    println!(
        "  saving       {saving:8.2}, {:.1} MB",
        save.len() as f64 / 1e6
    );
    println!("  loading      {loading:8.2}");
    if let Some(memory) = most_memory() {
        println!("  most memory  {memory}");
    }
}

/// As many people to a block as in the metropolis.
fn grow(population: f64, folder: Option<&Path>) {
    let blocks = (40.0 * (population / 40_000.0).sqrt()).ceil() as usize;
    time(
        grid::build_at_once,
        (blocks, population),
        (100, 100),
        folder,
    );
}

fn main() {
    if std::env::args().nth(1).as_deref() == Some("grow") {
        let population = std::env::args().nth(2).and_then(|it| it.parse().ok());
        let folder = std::env::args().nth(3).map(PathBuf::from);
        grow(population.expect("how many people"), folder.as_deref());
        return;
    }
    let count = std::env::args().nth(1).and_then(|it| it.parse().ok());
    let folder = std::env::args().nth(2).map(PathBuf::from);
    let sizes = [(8, 2_000.0, 300), (20, 10_000.0, 300), (40, 40_000.0, 200)];
    for (blocks, population, growth) in sizes.into_iter().take(count.unwrap_or(sizes.len())) {
        time(
            grid::build,
            (blocks, population),
            (growth, 500),
            folder.as_deref(),
        );
    }
}
