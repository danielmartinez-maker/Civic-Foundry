//! Small things that are drawn rather than pictures: shadows, blocks in place of buildings,
//! cranes, and the lamps of junctions and vehicles.

use std::f64::consts::TAU;

use super::art::{Sheet, visual_hash};
use super::camera::{Lay, Point};
use super::drawing::{Drawing, Outline, Paint, see_through, solid, stroke};
use super::motion::{Beacon, Hoist};
use super::sprites::{Block, Sprite, StandIn};
use super::street_life::Lamps;
use prism_city::roads::RoadKind;
use prism_city::zones::{ZoneKind, Zoning};
use prism_domain::math::{cos, sin};

/// What buildings throw on the ground that have no picture of it.
pub fn shadows(objects: &[Sprite], lay: Lay, has: impl Fn(Sheet) -> bool) -> Drawing {
    let mut drawing = Drawing::default();
    for object in objects {
        let StandIn::Block(_, height) = object.stand_in else {
            continue;
        };
        if object.picture.shadow().is_some_and(|it| has(it.sheet)) {
            continue;
        }
        let at = lay.logical(object.at);
        let reach = height * 0.82;
        let corners = [
            (-22.0, 4.0),
            (-3.0, -10.0),
            (reach + 18.0, 3.0),
            (reach, 13.0),
            (2.0, 15.0),
        ];
        let corners = corners.map(|(x, y)| at + Point::new(x, y));
        drawing.polygon(&corners, see_through(0x19_2e3a, 0.24));
        let foot = Outline::Ellipse(at + Point::new(4.0, 4.0), 23.0, 8.0);
        drawing.fill(foot, see_through(0x19_2e3a, 0.26));
    }
    drawing
}

/// The top, the left and the right side, and the edges.
fn block_colors(block: Block) -> [u32; 4] {
    const EDGES: u32 = 0x28_3033;
    match block {
        Block::Zone(ZoneKind::Residential) => [0xd8_dcc9, 0xa8_ad9b, 0xbd_c2ae, EDGES],
        Block::Zone(ZoneKind::Commercial) => [0xc9_d7e1, 0x8f_a8b8, 0xa9_bdc9, EDGES],
        Block::Zone(ZoneKind::Industrial) => [0xd7_c6ac, 0xa9_9172, 0xbe_a785, EDGES],
        Block::Construction => [0xd3_b67c, 0x9e_8152, 0xb8_9a62, EDGES],
        Block::Civic => [0xd9_edf0, 0x79_a8af, 0x96_bdc2, 0x24_4248],
        Block::Utility => [0xe6_d6a7, 0x9e_8950, 0xbb_a66b, 0x40_3a27],
        Block::Park => [0x8c_c26a, 0x4f_7d3c, 0x64_9a4b, 0x24_3a1e],
    }
}

/// A block on a cell with these corners.
pub fn block(block: Block, height: f64, base: [Point; 4]) -> Drawing {
    let [top, left, right, edges] = block_colors(block);
    let up = base.map(|it| Point::new(it.x, it.y - height));
    let mut drawing = Drawing::default();
    let mut side = |corners: [Point; 4], color, opacity| {
        let outline = Outline::Polygon(corners.to_vec());
        let edge = stroke(see_through(edges, opacity), 1.0);
        drawing.fill_and_trace(outline, solid(color), edge);
    };
    side([base[2], base[3], up[3], up[2]], left, 0.5);
    side([base[1], base[2], up[2], up[1]], right, 0.5);
    side(up, top, 0.72);
    drawing
}

/// The moving part of a crane, in pixels of the picture.
pub fn crane(name: &str, height: f64, frame: u32) -> Drawing {
    let Hoist { trolley, drop } = Hoist::at(height, frame + visual_hash(name) % Hoist::FRAMES);
    let hook = trolley + Point::new(0.0, drop);
    let from_trolley = |x, y| trolley + Point::new(x, y);
    let from_hook = |x, y| hook + Point::new(x, y);
    let mut drawing = Drawing::default();
    let mut bar = |at, width, height, color| {
        drawing.fill(Outline::Rectangle(at, width, height), solid(color));
    };
    bar(from_trolley(-3.0, -2.0), 6.0, 4.0, 0x33_4454);
    let slings = vec![from_hook(-6.0, 5.0), hook, from_hook(6.0, 5.0)];
    let cables = Outline::Lines(vec![vec![trolley, hook], slings]);
    drawing.trace(cables, stroke(solid(0x28_3944), 1.4));
    drawing.fill(Outline::circle(hook, 2.0), solid(0xff_ac22));
    let mut bar = |at, width, height, color| {
        drawing.fill(Outline::Rectangle(at, width, height), solid(color));
    };
    bar(from_hook(-8.0, 5.0), 16.0, 5.0, 0x80_3f25);
    bar(from_hook(-8.0, 5.0), 16.0, 2.0, 0xf6_bd77);
    bar(from_hook(-5.0, 5.0), 2.0, 5.0, 0x36_434c);
    bar(from_hook(3.0, 5.0), 2.0, 5.0, 0x36_434c);
    drawing
}

/// The lamps of a junction, in pixels of the picture. Signals of other styles than the first
/// have other sizes.
pub fn lamps(lamps: Lamps, style: usize) -> Drawing {
    let scale = if style == 0 {
        1.0
    } else {
        0.8 + 0.035 * (style % 6) as f64
    };
    let mut drawing = Drawing::default();
    let posts = [
        (-0.22, -0.44, Lamps::Horizontal),
        (0.22, 0.44, Lamps::Horizontal),
        (0.44, -0.22, Lamps::Vertical),
    ];
    for (x, y, street) in posts {
        let foot = Point::new((x - y) * 64.0, (x + y + 0.052) * 32.0);
        let red = Point::new(foot.x, foot.y - 18.4 * scale);
        let green = Point::new(foot.x, foot.y - 12.6 * scale);
        let mut housing = stroke(solid(0x18_262e), 3.6);
        housing.has_round_ends = true;
        drawing.trace(Outline::line(red, green), housing);
        let (lamp, color) = if lamps == street {
            (green, 0x43_ffae)
        } else {
            (red, 0xff_493c)
        };
        drawing.fill(Outline::circle(lamp, 2.9), see_through(color, 0.28));
        drawing.fill(Outline::circle(lamp, 1.7), solid(color));
    }
    drawing
}

/// The lights on the roof of a vehicle.
pub fn beacon(beacon: Beacon, frame: Option<u32>, at: Point, drawing: &mut Drawing) {
    for lobe in beacon.lobes(frame) {
        let paint = see_through(lobe.color, lobe.opacity);
        drawing.fill(Outline::circle(at + lobe.at, 1.12), paint);
    }
}

/// The brake lights of a vehicle that shows some side.
pub fn brake_lights(sheet: Sheet, side: usize, at: Point, drawing: &mut Drawing) {
    let dx = if side == 0 || side == 3 { 1.0 } else { -1.0 };
    let dy = if side < 2 { 1.0 } else { -1.0 };
    // Rendered cars are longer.
    let rear = if sheet == Sheet::Cars { 6.2 } else { 4.0 };
    for end in [-1.0, 1.0] {
        let light = Point::new(
            at.x - dx * rear + end * dy * 1.7,
            at.y - 2.0 - dy * rear / 2.0 - end * dx * 0.85,
        );
        drawing.fill(Outline::circle(light, 1.5), see_through(0xff_321e, 0.45));
        drawing.fill(Outline::circle(light, 0.8), solid(0xff_5b42));
    }
}

/// Dots over vehicles that wait and in place of missing pictures.
pub fn vehicle_dots(
    vehicles: &[Sprite],
    lay: Lay,
    zoom: f64,
    has: impl Fn(Sheet) -> bool,
) -> Drawing {
    let mut drawing = Drawing::default();
    for vehicle in vehicles {
        let at = lay.logical(vehicle.at);
        match vehicle.stand_in {
            StandIn::Dot(color, radius) if !has(vehicle.picture.sheet) => {
                let middle = Point::new(at.x, at.y - 2.0);
                let dot = Outline::circle(middle, f64::max(1.5 / zoom, radius));
                let edge = stroke(see_through(0x1d_2528, 0.75), 1.0);
                drawing.fill_and_trace(dot, see_through(color, 0.96), edge);
            }
            _ if vehicle.is_queued && zoom >= 0.8 => {
                let dot = Outline::circle(Point::new(at.x, at.y - 7.0), 2.0);
                drawing.fill(dot, solid(0xff_d166));
            }
            _ => {}
        }
    }
    drawing
}

/// A sign with a coin over each toll point, so that players find them again.
pub fn toll_signs(places: impl Iterator<Item = Point>, lay: Lay) -> Drawing {
    let mut drawing = Drawing::default();
    for place in places {
        let foot = lay.logical(place);
        let up = |x: f64, y: f64| foot + Point::new(x, -y);
        drawing.trace(
            Outline::line(foot, up(0.0, 17.0)),
            stroke(solid(0x2c_3a42), 1.6),
        );
        let coin = Outline::circle(up(0.0, 22.0), 6.0);
        drawing.fill_and_trace(coin, solid(0xf2_b632), stroke(solid(0x2c_3a42), 1.4));
        // A coin has a rim and a stroke on it, which also reads without colors.
        drawing.trace(
            Outline::circle(up(0.0, 22.0), 3.9),
            stroke(solid(0x8a_5a10), 0.7),
        );
        drawing.trace(
            Outline::line(up(0.0, 24.4), up(0.0, 19.6)),
            stroke(solid(0x5b_3a08), 1.5),
        );
    }
    drawing
}

/// A red sign with an exclamation mark over everything that broke down.
pub fn trouble_signs(places: impl Iterator<Item = Point>, lay: Lay) -> Drawing {
    let mut drawing = Drawing::default();
    for place in places {
        let foot = lay.logical(place);
        let up = |x: f64, y: f64| foot + Point::new(x, -y);
        let corners = [up(0.0, 59.0), up(12.0, 38.0), up(-12.0, 38.0)];
        drawing.polygon(&corners, solid(0xd9_3a2b));
        let [top, right, left] = corners;
        for (from, to) in [(top, right), (right, left), (left, top)] {
            drawing.trace(Outline::line(from, to), stroke(solid(0xff_f4e6), 1.8));
        }
        drawing.trace(
            Outline::line(up(0.0, 52.5), up(0.0, 45.5)),
            stroke(solid(0xff_f4e6), 2.4),
        );
        drawing.fill(Outline::circle(up(0.0, 41.8), 1.4), solid(0xff_f4e6));
    }
    drawing
}

/// The ring and the island of each roundabout, on top of the street.
pub fn roundabouts(places: impl Iterator<Item = Point>, lay: Lay) -> Drawing {
    let mut drawing = Drawing::default();
    for place in places {
        let ring = |radius: f64| {
            let corner = |step: u32| {
                let angle = f64::from(step) * TAU / 40.0;
                lay.logical(place + Point::new(cos(angle), sin(angle)) * radius)
            };
            (0..=40).map(corner).collect::<Vec<_>>()
        };
        let line = |radius| Outline::Lines(vec![ring(radius)]);
        drawing.polygon(&ring(0.41), solid(0x4a_4d50));
        drawing.trace(line(0.41), stroke(solid(0xb4_b2aa), 1.0));
        // A light kerb, the apron for long vehicles and grass.
        drawing.polygon(&ring(0.17), solid(0xc9_c5b8));
        drawing.polygon(&ring(0.15), solid(0x9a_6a52));
        drawing.polygon(&ring(0.12), solid(0x5f_8f45));
    }
    drawing
}

/// Lids, patches, cracks and other traces of use on roads. Only this game has them.
pub fn wear(road: &Sprite, lay: Lay) -> Drawing {
    let mut drawing = Drawing::default();
    let number = visual_hash(&format!("wear|{}", road.key));
    // Along and across the lane, in cells.
    let share = |shift: u32| f64::from(number >> shift & 31) / 31.0 - 0.5;
    let place = Point::new(share(4) * 0.3, share(9) * 0.3);
    // Not on the plants between the lanes of an avenue.
    let into_lane = |it: f64| (0.135 + it.abs() * 0.4).copysign(it);
    let middle = road.at
        + match road.stand_in {
            StandIn::Road(RoadKind::Arterial) => Point::new(into_lane(place.x), into_lane(place.y)),
            _ => place,
        };
    let on = |x: f64, y: f64| lay.logical(middle + Point::new(x, y));
    let at = on(0.0, 0.0);
    match number % 16 {
        0..=2 => {
            drawing.fill(
                Outline::Ellipse(at, 2.7, 1.35),
                see_through(0x3a_3d40, 0.75),
            );
            let rim = stroke(see_through(0x8d_9194, 0.7), 0.5);
            drawing.trace(Outline::Ellipse(at, 2.1, 1.05), rim);
        }
        3..=5 => {
            let (x, y) = (0.05 + share(14).abs() * 0.1, 0.04 + share(19).abs() * 0.08);
            let corners = [on(-x, -y), on(x, -y), on(x, y), on(-x, y)];
            let color = if number & 1 << 24 == 0 {
                0x35_383b
            } else {
                0x9a_9a96
            };
            drawing.polygon(&corners, see_through(color, 0.22));
        }
        6 | 7 => {
            let steps = (0..5).map(|step| {
                let x = f64::from(step) * 0.05 - 0.1;
                on(x, share(12 + step * 3) * 0.05)
            });
            let crack = Outline::Lines(vec![steps.collect()]);
            drawing.trace(crack, stroke(see_through(0x2c_2f32, 0.4), 0.5));
        }
        8 => {
            for (size, opacity) in [(4.4, 0.1), (2.6, 0.13)] {
                let stain = Outline::Ellipse(at, size, size / 2.0);
                drawing.fill(stain, see_through(0x1c_2024, opacity));
            }
        }
        _ => {}
    }
    drawing
}

/// Roads without pictures.
pub fn plain_roads(roads: &[Sprite], lay: Lay, has: impl Fn(Sheet) -> bool) -> Drawing {
    let mut drawing = Drawing::default();
    for road in roads {
        let StandIn::Road(kind) = road.stand_in else {
            continue;
        };
        if has(road.picture.sheet) {
            continue;
        }
        let edge = stroke(see_through(0xc5_b7a7, 0.12), 1.0);
        let diamond = Outline::Polygon(lay.diamond(road.at).to_vec());
        drawing.fill_and_trace(diamond, solid(road_color(kind)), edge);
        let at = lay.logical(road.at);
        let half = Point::new(7.7, 0.0);
        let line = stroke(see_through(0xd8_d1c8, 0.2), 1.0);
        drawing.trace(Outline::line(at - half, at + half), line);
    }
    drawing
}

fn road_color(kind: RoadKind) -> u32 {
    match kind {
        RoadKind::Local => 0x66_584f,
        RoadKind::Collector => 0x75_6054,
        RoadKind::Arterial => 0x8b_6754,
    }
}

/// The color of a policy area, over the zones.
pub fn area_paint(number: u32) -> Paint {
    const COLORS: [u32; 8] = [
        0xe0_4f8b, 0x2f_b7c4, 0xf0_a53a, 0x7a_5fd0, 0x9c_c23c, 0xd9_5b3f, 0x3f_74d9, 0xc9_4fc0,
    ];
    let at = number.saturating_sub(1) as usize % COLORS.len();
    see_through(COLORS[at], 0.22)
}

/// The color of zoned land.
pub fn zone_paint(zone: Zoning) -> Paint {
    let color = match zone {
        Zoning::Residential => 0x53_b566,
        Zoning::Apartments => 0x1f_8a4c,
        Zoning::Commercial => 0x49_87d7,
        Zoning::Mixed => 0x8a_6fd1,
        Zoning::Industrial => 0xcc_9946,
    };
    see_through(color, 0.28)
}
