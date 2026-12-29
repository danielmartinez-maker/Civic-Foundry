//! A city on a plain with everything that a city needs, to measure how long its ticks take.

use prism_city::city::City;
use prism_city::roads::RoadKind;
use prism_city::services::ServiceKind;
use prism_city::utilities::UtilityKind;
use prism_city::zones::ZoneKind;
use prism_domain::transit::{StopKind, TransitMode};
use prism_game::panels::lines;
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
pub fn build(blocks: usize) -> City {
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
        let _ = tools::paint_area(&mut city, zone.into(), [at(x, y), at(x + 2, y + 2)]);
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
