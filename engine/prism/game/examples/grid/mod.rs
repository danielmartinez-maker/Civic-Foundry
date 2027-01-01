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
    lay_out(blocks, false)
}

/// Nearly the same, but with all streets and zones of a kind in one edit. Each edit surveys the
/// whole land, so that a large city would take hours otherwise.
#[allow(dead_code, reason = "not every user of this file builds at once")]
pub fn build_at_once(blocks: usize) -> City {
    lay_out(blocks, true)
}

fn lay_out(blocks: usize, is_at_once: bool) -> City {
    let side = blocks * 4 + 1;
    let world = World::generate(5, side, side, 30.0, Preset::Plain).expect("a world");
    let mut city = City::found(&world, 5e9).expect("a city");
    let at = |x: usize, y: usize| y * side + x;
    let mut streets = vec![None; side * side];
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
                if is_at_once {
                    streets[cell].get_or_insert(kind);
                } else {
                    // Crossings are there already.
                    let _ = tools::build_road(&mut city, kind, &[cell]);
                }
            }
        }
    }
    let buildable = |cell: &usize| city.world.terrain().buildable[*cell] != 0;
    let on_land: Vec<_> = (0..side * side).filter(buildable).collect();
    for kind in [RoadKind::Arterial, RoadKind::Local, RoadKind::Collector] {
        let cells = on_land.iter().copied();
        let cells: Vec<_> = cells.filter(|&it| streets[it] == Some(kind)).collect();
        if !cells.is_empty() {
            tools::build_road(&mut city, kind, &cells).expect("streets");
        }
    }
    let kinds = [
        ZoneKind::Commercial,
        ZoneKind::Industrial,
        ZoneKind::Residential,
    ];
    let mut zones = kinds.map(|kind| (kind, Vec::new()));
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
        if is_at_once {
            let cells = (0..9).map(|it| corner(x + it % 3, y + it / 3));
            let zones = zones.iter_mut().find(|it| it.0 == zone);
            zones.expect("all kinds").1.extend(cells);
        } else {
            let _ = tools::paint_area(&mut city, zone.into(), [at(x, y), at(x + 2, y + 2)]);
        }
    }
    for (zone, cells) in zones {
        if !cells.is_empty() {
            city.paint_zone(&cells, zone.into()).expect("zones");
        }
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
