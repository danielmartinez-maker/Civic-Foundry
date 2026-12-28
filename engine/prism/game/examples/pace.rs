//! Times a town, a city and a metropolis: `cargo run --release --example pace`.
//!
//! Each is built anew on a plain, filled with people, lives for a while and is then timed. Compare only runs
//! on the same machine. The state at the end shows whether two versions did the same work.
//! With a number, only that many of them are timed, and with a folder too, a save of each goes there.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::Instant;

use prism_city::city::City;
use prism_city::roads::RoadKind;
use prism_city::services::ServiceKind;
use prism_city::utilities::UtilityKind;
use prism_city::zones::ZoneKind;
use prism_domain::transit::{StopKind, TransitMode};
use prism_game::panels::lines;
use prism_game::scene::art::Sheet;
use prism_game::scene::camera::Point;
use prism_game::scene::mesh::Mesh;
use prism_game::scene::palette::Colors;
use prism_game::scene::show::{Show, Wish};
use prism_game::tools;
use prism_world::terrain_generator::Preset;
use prism_world::world::World;

const SERVICES: [ServiceKind; 5] = [
    ServiceKind::FireStation,
    ServiceKind::PoliceStation,
    ServiceKind::Clinic,
    ServiceKind::ElementarySchool,
    ServiceKind::Hospital,
];

/// Streets every four cells, zones between them, and all services.
fn build(blocks: usize) -> City {
    let side = blocks * 4 + 1;
    let world = World::generate(5, side, side, 30.0, Preset::Plain).expect("a world");
    let mut city = City::found(&world, 5e9).expect("a city");
    let at = |x: usize, y: usize| y * side + x;
    for line in (0..side).step_by(4) {
        let kind = match line / 4 % 4 {
            0 => RoadKind::Arterial,
            2 => RoadKind::Collector,
            _ => RoadKind::Local,
        };
        for (from, to) in [
            (at(0, line), at(side - 1, line)),
            (at(line, 0), at(line, side - 1)),
        ] {
            for cell in tools::path(side, from, to) {
                // Crossings are there already.
                let _ = tools::build_road(&mut city, kind, &[cell]);
            }
        }
    }
    let mut services = SERVICES.iter().cycle();
    for block in 0..blocks * blocks {
        let (x, y) = (block % blocks * 4 + 1, block / blocks * 4 + 1);
        let corner = |x: usize, y: usize| (x as f64, y as f64);
        if block % 11 == 5 {
            let kind = *services.next().expect("a cycle");
            let _ = city.place_service(kind, x as f64, y as f64);
        }
        if block % 4 == 3 {
            for (kind, along) in [
                (UtilityKind::Power, 0),
                (UtilityKind::Water, 1),
                (UtilityKind::Landfill, 2),
            ] {
                for down in [1, 2] {
                    let (x, y) = corner(x + along, y + down);
                    let _ = city.place_utility(kind, x, y);
                }
            }
        }
        if block % 5 == 0 {
            let _ = city.place_stop(StopKind::SurfaceStop, (x + 2) as f64, y as f64);
        }
        let zone = match block % 7 {
            2 | 5 => ZoneKind::Commercial,
            3 => ZoneKind::Industrial,
            _ => ZoneKind::Residential,
        };
        let _ = tools::paint_area(&mut city, zone, [at(x, y), at(x + 2, y + 2)]);
    }
    let stops: Vec<_> = city.transit().stops().keys().copied().collect();
    for stops in stops.chunks(8) {
        let transit = city.transit_mut();
        if let Some(line) = transit.create_line(TransitMode::Bus, "Line") {
            let _ = lines::set_stops(&mut city, line, stops);
        }
    }
    city
}

/// The median and the largest, in milliseconds.
fn spread(mut times: Vec<f64>) -> String {
    times.sort_by(f64::total_cmp);
    let largest = times.last().copied().unwrap_or_default();
    format!("{:8.2} {largest:8.2}", times[times.len() / 2])
}

fn time(blocks: usize, population: f64, growth: u64, folder: Option<&Path>) {
    let start = Instant::now();
    let mut city = build(blocks);
    if city.settle(population).is_err() {
        panic!("a city for them");
    }
    let built = start.elapsed().as_secs_f64();
    for _ in 0..growth {
        city.step().expect("a tick");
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
    for _ in 0..500 {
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
        "  500 simulation ticks in {elapsed:.3} s, {:.1} ticks/s",
        500.0 / elapsed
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
}

fn main() {
    let count = std::env::args().nth(1).and_then(|it| it.parse().ok());
    let folder = std::env::args().nth(2).map(PathBuf::from);
    let sizes = [(8, 2_000.0, 300), (20, 10_000.0, 300), (40, 40_000.0, 200)];
    for (blocks, population, growth) in sizes.into_iter().take(count.unwrap_or(sizes.len())) {
        time(blocks, population, growth, folder.as_deref());
    }
}
