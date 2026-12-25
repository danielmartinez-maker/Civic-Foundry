//! Buildings that a city has one or a few of. They face south.

use std::f64::consts::TAU;

use crate::blocks::{Block, Face, Look, Parapet, mirrored, planter, sign, trees};
use crate::color::Finish::{Brick, Glow, Matte, Metal, Satin};
use crate::color::{Rgb, shade};
use crate::plants::hedge;
use crate::scene::{Gable, Scene, Spot, THIRD, WHITE, WINDOW, Wall, gable_roof, hip_roof};
use crate::yard::{CONCRETE, PAVER};

const FACADE: Rgb = 0xee_ebe2;
const STEEL: Rgb = 0xc9_d0d4;
const TURF: Rgb = 0x5f_a544;

/// How many parts the stands have all around.
const AROUND: usize = 48;
const ROWS: usize = 6;
/// Half of the length and the width of the stands inside and outside.
const INSIDE: (f64, f64) = (0.275, 0.2);
const OUTSIDE: (f64, f64) = (0.455, 0.385);
/// How high the first and the last row are.
const LOW: f64 = 0.03;
const HIGH: f64 = 0.15;

/// A point of an oval with nearly straight sides, some share of the way around from the east
/// and some share of the way from inside to outside.
fn around(turn: f64, out: f64, z: f64) -> Spot {
    let (sine, cosine) = (turn * TAU).sin_cos();
    let bent = |it: f64| it.signum() * it.abs().powf(0.62);
    let half = |(inside, outside): (f64, f64)| inside + (outside - inside) * out;
    let x = half((INSIDE.0, OUTSIDE.0)) * bent(cosine);
    let y = half((INSIDE.1, OUTSIDE.1)) * bent(sine);
    Spot(x, y + 0.03, z)
}

/// A part of the oval between two shares of the way around and two out, from the ground or
/// another height up to a height at each end.
fn segment(
    scene: &mut Scene,
    turns: (f64, f64),
    outs: (f64, f64),
    zs: [(f64, f64); 2],
    color: Rgb,
) {
    let ring = |high: bool| {
        let z = |(low, top): (f64, f64)| if high { top } else { low };
        [
            around(turns.0, outs.0, z(zs[0])),
            around(turns.0, outs.1, z(zs[1])),
            around(turns.1, outs.1, z(zs[1])),
            around(turns.1, outs.0, z(zs[0])),
        ]
    };
    scene.solid([ring(false), ring(true)].concat(), Matte.on(color));
}

/// The ground of a club, with stands all around and a roof over the main one.
pub fn stadium(scene: &mut Scene) {
    let mut look = Look::new("stadium", 0);
    scene.paved((-0.6, 0.6), (-0.6, 0.6), PAVER, Some(0.083));
    pitch(scene);

    let share = |at: usize| at as f64 / AROUND as f64;
    for at in 0..AROUND {
        let turns = (share(at), share(at + 1));
        // Steps lead up between the seats.
        let is_aisle = at % 6 == 3;
        for row in 0..ROWS {
            let part = |at: usize| at as f64 / ROWS as f64;
            let outs = (part(row), part(row + 1));
            let top = LOW + (HIGH - LOW) * part(row + 1);
            let color = if is_aisle {
                CONCRETE
            } else {
                shade(THIRD, if row % 2 == 0 { 1.0 } else { 0.86 })
            };
            segment(scene, turns, outs, [(0.0, top); 2], color);
        }
        // The wall outside, with open arches below a band.
        let arch = (HIGH * 0.12, HIGH * 0.68);
        for (outs, zs, color) in [
            ((1.0, 1.02), (0.0, HIGH + 0.02), shade(FACADE, 0.5)),
            ((1.02, 1.05), (0.0, arch.0), FACADE),
            ((1.02, 1.05), (arch.1, HIGH + 0.03), FACADE),
        ] {
            segment(scene, turns, outs, [zs; 2], color);
        }
        let pillar = (turns.0, turns.0 + 0.3 / AROUND as f64);
        segment(scene, pillar, (1.02, 1.07), [(0.0, HIGH + 0.03); 2], FACADE);
    }

    // The main stand is in the north. Its roof hangs over the seats.
    for at in 0..AROUND / 2 {
        let turns = (share(at), share(at + 1));
        if !(4..AROUND / 2 - 4).contains(&at) {
            continue;
        }
        let zs = [(0.262, 0.27), (0.222, 0.23)];
        segment(
            scene,
            turns,
            (0.3, 1.1),
            zs,
            if at % 2 == 0 { WHITE } else { FACADE },
        );
        if at % 2 == 0 {
            let foot = around(turns.0, 1.03, HIGH);
            scene.rod(
                foot,
                around(turns.0, 1.03, 0.226),
                0.005,
                Metal.on(STEEL),
                8,
            );
        }
    }

    lights(scene);
    entrance(scene);
    for x in [-0.44, 0.44] {
        hedge(
            scene,
            (x - 0.05, x + 0.05),
            (-0.49, -0.46),
            0.04,
            &mut look.chance,
        );
    }
    planter(scene, (-0.3, -0.18), (-0.49, -0.455), 0.0, &mut look);
    planter(scene, (0.18, 0.3), (-0.49, -0.455), 0.0, &mut look);
    trees(
        scene,
        &mut look,
        &[(-0.46, -0.4), (0.46, -0.4)],
        (0.24, 0.28),
    );
}

fn pitch(scene: &mut Scene) {
    let (half, deep, y) = (0.215, 0.14, 0.03);
    segment(
        scene,
        (0.0, 0.5),
        (-3.0, 0.0),
        [(0.0, 0.006); 2],
        shade(TURF, 0.85),
    );
    segment(
        scene,
        (0.5, 1.0),
        (-3.0, 0.0),
        [(0.0, 0.006); 2],
        shade(TURF, 0.85),
    );
    const STRIPES: usize = 10;
    for stripe in 0..STRIPES {
        let from = -half + 2.0 * half * stripe as f64 / STRIPES as f64;
        let color = shade(TURF, if stripe % 2 == 0 { 1.12 } else { 0.96 });
        let xs = (from, from + 2.0 * half / STRIPES as f64);
        scene.cuboid(xs, (y - deep, y + deep), (0.006, 0.01), color, 0.0);
    }
    let line = 0.0022;
    let zs = (0.01, 0.012);
    let mut across = |xs, ys| {
        scene.cuboid(xs, ys, zs, WHITE, 0.0);
    };
    let (long, wide) = (half - 0.012, deep - 0.012);
    for side in [-1.0, 1.0] {
        let (goal, touch) = (side * long, y + side * wide);
        across((-long, long), (touch - line, touch + line));
        across((goal - line, goal + line), (y - wide, y + wide));
        let front = side * (long - 0.06);
        across((front - line, front + line), (y - 0.062, y + 0.062));
        let (from, to) = (f64::min(front, goal), f64::max(front, goal));
        for edge in [y - 0.062, y + 0.062] {
            across((from, to), (edge - line, edge + line));
        }
    }
    across((-line, line), (y - wide, y + wide));
    const STEPS: usize = 24;
    let point = |step: usize| {
        let (sine, cosine) = (step as f64 / STEPS as f64 * TAU).sin_cos();
        Spot(cosine * 0.04, y + sine * 0.04, 0.0115)
    };
    for step in 0..STEPS {
        scene.rod(point(step), point(step + 1), line * 0.8, WHITE, 5);
    }
    for side in [-1.0, 1.0] {
        let x = side * long;
        let post = |y: f64, z: f64| Spot(x, y, z);
        let (left, right, top) = (y - 0.02, y + 0.02, 0.036);
        scene.rod(post(left, 0.01), post(left, top), 0.0025, WHITE, 6);
        scene.rod(post(right, 0.01), post(right, top), 0.0025, WHITE, 6);
        scene.rod(post(left, top), post(right, top), 0.0025, WHITE, 6);
    }
}

/// A mast in each corner.
fn lights(scene: &mut Scene) {
    for (x, y) in [(-0.44, -0.33), (0.44, -0.33), (0.44, 0.41), (-0.44, 0.41)] {
        let top = 0.5;
        scene.cone(
            Spot(x, y, 0.0),
            Spot(x, y, top),
            (0.011, 0.006),
            Metal.on(STEEL),
            10,
        );
        // The lamps look to the middle.
        let first = scene.parts.len();
        scene.cuboid(
            (-0.045, 0.045),
            (0.0, 0.01),
            (-0.03, 0.03),
            0x48_4840u32,
            0.002,
        );
        for lamp in 0..8 {
            let u = -0.033 + 0.022 * f64::from(lamp % 4);
            let z = -0.014 + 0.028 * f64::from(lamp / 4);
            let xs = (u - 0.008, u + 0.008);
            scene.cuboid(
                xs,
                (-0.003, 0.0),
                (z - 0.01, z + 0.01),
                Glow.on(0xff_f4d2),
                0.0,
            );
        }
        let turn = f64::atan2(-x, y - 0.03);
        scene.place(first, Spot(x, y, top), turn, 1.0);
    }
}

/// Doors, tickets and flags in front.
fn entrance(scene: &mut Scene) {
    let ys = (-0.44, -0.33);
    scene.cuboid((-0.15, 0.15), ys, (0.0, 0.2), Matte.on(FACADE), 0.004);
    scene.cuboid(
        (-0.16, 0.16),
        (-0.45, -0.32),
        (0.2, 0.212),
        0x5b_6670u32,
        0.002,
    );
    let wall = Wall::Front(ys.0);
    for bay in 0..4 {
        let u = -0.105 + 0.07 * f64::from(bay);
        let across = (u - 0.027, u + 0.027);
        wall.cuboid(scene, across, (0.0, 0.135), (0.0, 0.006), Satin.on(THIRD));
        wall.cuboid(
            scene,
            (u - 0.021, u + 0.021),
            (0.0, 0.128),
            (0.0, 0.009),
            WINDOW,
        );
        scene.doors.push(0.128);
    }
    sign(scene, wall, (-0.11, 0.11), (0.148, 0.04), THIRD, 7);
    for (at, x) in [-0.2, -0.17, 0.17, 0.2].into_iter().enumerate() {
        let foot = Spot(x, -0.43, 0.0);
        let top = 0.3 - 0.02 * (at % 3) as f64;
        scene.rod(foot, Spot(x, -0.43, top), 0.004, Metal.on(STEEL), 8);
        let ends = (x + 0.004, x + 0.05);
        scene.cuboid(
            ends,
            (-0.432, -0.428),
            (top - 0.04, top - 0.004),
            THIRD,
            0.0,
        );
    }
}

const STONE: Rgb = 0xe9_e1cf;
const SLATE: Rgb = 0x55_6470;
const COPPER: Rgb = 0x6f_ab97;

/// Two wings of brick beside a hall with columns and a dome, around a green yard.
pub fn college(scene: &mut Scene) {
    let mut look = Look::new("college", 0);
    scene.lawn(960, 0.03);
    scene.paved((-0.6, 0.6), (-0.6, -0.43), PAVER, Some(0.083));
    scene.paved((-0.055, 0.055), (-0.43, 0.02), PAVER, Some(0.055));
    scene.paved((-0.2, 0.2), (-0.2, -0.13), PAVER, Some(0.055));
    let brick = Brick.on(0xad_5f48);
    let face = Face::Windows {
        wall: brick,
        trim: STONE,
        step: 0.1,
        size: (0.05, 0.085),
    };
    let block = |xs, ys| Block {
        xs,
        ys,
        z: 0.0,
        floors: 2,
        floor: 0.13,
    };
    let wings = [
        block((-0.45, -0.24), (-0.17, 0.38)),
        block((0.24, 0.45), (-0.17, 0.38)),
        block((-0.24, 0.24), (0.14, 0.38)),
    ];
    for wing in wings {
        wing.build(scene, face);
        for (wall, along) in wing.walls() {
            wall.cuboid(scene, along, (0.0, 0.018), (0.0, 0.006), STONE);
            wall.cuboid(scene, along, (0.125, 0.135), (0.0, 0.006), STONE);
        }
        wing.roof(
            scene,
            Parapet {
                wall: brick,
                cap: STONE,
                height: 0.022,
                deck: SLATE,
            },
        );
    }
    hall(scene, &mut look);
    for (x, y) in [(-0.13, -0.02), (0.13, -0.02), (-0.13, -0.3), (0.13, -0.3)] {
        planter(
            scene,
            (x - 0.045, x + 0.045),
            (y - 0.02, y + 0.02),
            0.0,
            &mut look,
        );
    }
    for x in [-0.33, 0.33] {
        hedge(
            scene,
            (x - 0.09, x + 0.09),
            (-0.4, -0.37),
            0.04,
            &mut look.chance,
        );
    }
    trees(
        scene,
        &mut look,
        &[
            (-0.17, -0.38),
            (0.17, -0.38),
            (-0.17, -0.09),
            (0.17, -0.09),
            (-0.3, 0.45),
            (0.3, 0.45),
        ],
        (0.22, 0.3),
    );
}

/// The way in: steps, columns below a gable, and a dome of copper behind it.
fn hall(scene: &mut Scene, look: &mut Look) {
    let stone = Matte.on(STONE);
    let (xs, ys) = ((-0.16, 0.16), (0.06, 0.3));
    scene.cuboid(xs, ys, (0.0, 0.33), stone, 0.002);
    for step in 0..4 {
        let (out, top) = (0.012 * f64::from(4 - step), 0.009 * f64::from(step + 1));
        let sides = (-0.15 - out * 0.4, 0.15 + out * 0.4);
        scene.cuboid(sides, (0.0 - out, 0.07), (0.0, top), CONCRETE, 0.0);
    }
    let (floor, top) = (0.036, 0.236);
    for column in 0..6 {
        let x = -0.13 + 0.052 * f64::from(column);
        let at = |z| Spot(x, 0.012, z);
        scene.cone(at(floor), at(top), (0.0125, 0.0105), Satin.on(WHITE), 16);
        for zs in [(floor, floor + 0.01), (top - 0.01, top)] {
            scene.cuboid((x - 0.016, x + 0.016), (-0.004, 0.028), zs, WHITE, 0.0);
        }
    }
    let wall = Wall::Front(ys.0);
    wall.door(scene, 0.0, floor, (0.058, 0.138), THIRD, WHITE);
    for x in [-0.104, -0.052, 0.052, 0.104] {
        wall.cuboid(
            scene,
            (x - 0.014, x + 0.014),
            (0.075, 0.2),
            (0.0, 0.004),
            WINDOW,
        );
    }
    let porch = ((-0.15, 0.15), (-0.008, 0.07));
    scene.cuboid(porch.0, porch.1, (top, 0.268), stone, 0.002);
    let front = Wall::Front(porch.1.0);
    front.cuboid(scene, (-0.1, 0.1), (0.246, 0.258), (0.0, 0.003), THIRD);
    let gable = Gable {
        color: SLATE,
        wall: WHITE.into(),
        is_deep: true,
        over: 0.01,
    };
    gable_roof(
        scene,
        porch.0,
        porch.1,
        (0.268, 0.07),
        gable,
        &mut look.chance,
    );
    scene.cuboid((-0.166, 0.166), (0.054, 0.306), (0.33, 0.342), WHITE, 0.002);

    // The dome stands on a ring of windows.
    let middle = |z| Spot(0.0, 0.18, z);
    scene.rod(middle(0.342), middle(0.42), 0.098, stone, 32);
    for window in 0..12 {
        let (sine, cosine) = (f64::from(window) / 12.0 * TAU).sin_cos();
        let at = |z| middle(z) + Spot(0.094 * cosine, 0.094 * sine, 0.0);
        scene.rod(at(0.36), at(0.405), 0.0085, WINDOW, 8);
    }
    scene.rod(middle(0.42), middle(0.43), 0.106, WHITE, 32);
    const RINGS: usize = 8;
    let ring = |at: usize| {
        let (rise, half) = (at as f64 / RINGS as f64 * TAU / 4.0).sin_cos();
        (0.098 * half.max(0.12), 0.43 + 0.105 * rise)
    };
    for at in 0..RINGS {
        let ((wide, low), (narrow, high)) = (ring(at), ring(at + 1));
        let copper = Satin.on(COPPER);
        scene.cone(middle(low), middle(high), (wide, narrow), copper, 32);
    }
    scene.rod(middle(0.533), middle(0.57), 0.015, WHITE, 12);
    let tip = (middle(0.57), middle(0.6));
    scene.cone(tip.0, tip.1, (0.018, 0.001), Satin.on(COPPER), 12);
    for x in [-0.215, 0.215] {
        let at = |z| Spot(x, -0.33, z);
        scene.rod(at(0.0), at(0.3), 0.004, Metal.on(STEEL), 8);
        let ends = (x + 0.004, x + 0.06);
        scene.cuboid(ends, (-0.332, -0.328), (0.255, 0.292), THIRD, 0.0);
    }
}

/// A hall with tall round windows beside a wing of glass, a garden to read in, and an open
/// book in front.
pub fn library(scene: &mut Scene, style: usize) {
    const WALLS: [Rgb; 3] = [0xb8_6a4e, 0xe3_d3ae, 0x9c_5a4a];
    const ROOFS: [Rgb; 3] = [SLATE, 0xb0_5a3c, COPPER];
    let mut look = Look::new("library", style);
    let flip = look.flip();
    scene.lawn(970 + style, 0.03);
    scene.paved((-0.6, 0.6), (-0.6, -0.43), PAVER, Some(0.083));
    let path = mirrored((-0.3, 0.02), flip);
    scene.paved(path, (-0.43, -0.12), PAVER, Some(0.055));
    let brick = Brick.on(look.color(&WALLS));

    let hall = Block {
        xs: mirrored((-0.42, 0.14), flip),
        ys: (-0.06, 0.34),
        z: 0.0,
        floors: 1,
        floor: 0.25,
    };
    scene.cuboid(hall.xs, hall.ys, (0.0, hall.top()), brick, 0.002);
    for (wall, (from, to)) in hall.walls() {
        wall.cuboid(scene, (from, to), (0.0, 0.024), (0.0, 0.007), STONE);
        wall.cuboid(scene, (from, to), (0.222, 0.236), (0.0, 0.007), STONE);
        let count = if to - from > 0.5 { 5 } else { 3 };
        for at in 0..count {
            let (from, to) = Block::bay((from, to), count, at);
            let u = f64::midpoint(from, to);
            let is_door = matches!(wall, Wall::Front(_)) && at == count / 2;
            if !is_door {
                round_window(scene, wall, u);
            }
        }
    }
    let front = Wall::Front(hall.ys.0);
    porch(scene, &mut look, f64::midpoint(hall.xs.0, hall.xs.1), front);
    let roof = (look.color(&ROOFS), 0.022);
    let chance = &mut look.chance;
    hip_roof(scene, hall.xs, hall.ys, (hall.top(), 0.13), roof, chance);

    // The wing for children, with grass on its roof.
    let wing = Block {
        xs: mirrored((0.14, 0.44), flip),
        ys: (0.0, 0.3),
        z: 0.0,
        floors: 1,
        floor: 0.16,
    };
    let glass = Face::Glass {
        glass: WINDOW,
        post: Matte.on(WHITE),
        step: 0.06,
    };
    wing.build(scene, glass);
    let green = Parapet {
        wall: Matte.on(WHITE),
        cap: STONE,
        height: 0.018,
        deck: 0x7f_b069,
    };
    wing.roof(scene, green);

    book(scene, 0.3 * flip, -0.27);
    for x in [0.2, 0.4] {
        let xs = mirrored((x - 0.05, x + 0.05), flip);
        planter(scene, xs, (-0.09, -0.05), 0.0, &mut look);
    }
    for x in [-0.4, 0.1] {
        bench(scene, x * flip, -0.3);
    }
    let places = [
        (-0.47, -0.36),
        (-0.36, -0.2),
        (0.12, -0.38),
        (-0.5, 0.08),
        (0.38, 0.42),
        (-0.48, 0.44),
    ];
    let places = places.map(|(x, y)| (x * flip, y));
    trees(scene, &mut look, &places, (0.19, 0.27));
}

/// A tall window with a round top.
fn round_window(scene: &mut Scene, wall: Wall, u: f64) {
    const HALF: f64 = 0.027;
    let (low, bend) = (0.045, 0.165);
    for (by, out, paint) in [(0.007, 0.005, Matte.on(STONE)), (0.0, 0.008, WINDOW)] {
        let half = HALF + by;
        wall.cuboid(
            scene,
            (u - half, u + half),
            (low - by, bend),
            (0.0, out),
            paint,
        );
        // The round part in steps, as walls take only boxes.
        const STEPS: usize = 6;
        for step in 0..STEPS {
            let share = |at: usize| at as f64 / STEPS as f64;
            let wide = half * (1.0 - share(step).powi(2)).sqrt();
            let zs = (bend + half * share(step), bend + half * share(step + 1));
            wall.cuboid(scene, (u - wide, u + wide), zs, (0.0, out), paint);
        }
    }
    let bars = Matte.on(WHITE);
    wall.cuboid(
        scene,
        (u - 0.0018, u + 0.0018),
        (low, bend + HALF),
        (0.0, 0.01),
        bars,
    );
    for z in [0.085, 0.125, bend] {
        wall.cuboid(
            scene,
            (u - HALF, u + HALF),
            (z - 0.0018, z + 0.0018),
            (0.0, 0.01),
            bars,
        );
    }
}

/// The way in, with steps and a small gable on four columns.
fn porch(scene: &mut Scene, look: &mut Look, x: f64, wall: Wall) {
    let Wall::Front(y) = wall else { return };
    for step in 0..3 {
        let (out, top) = (0.014 * f64::from(3 - step), 0.009 * f64::from(step + 1));
        let sides = (x - 0.085 - out * 0.4, x + 0.085 + out * 0.4);
        scene.cuboid(sides, (y - 0.075 - out, y), (0.0, top), CONCRETE, 0.0);
    }
    wall.door(scene, x, 0.027, (0.06, 0.13), THIRD, WHITE);
    for at in [-0.07, -0.042, 0.042, 0.07] {
        let at = |z| Spot(x + at, y - 0.06, z);
        scene.cone(at(0.027), at(0.185), (0.0095, 0.008), Satin.on(WHITE), 14);
    }
    let (xs, ys) = ((x - 0.085, x + 0.085), (y - 0.075, y));
    scene.cuboid(xs, ys, (0.185, 0.212), Matte.on(STONE), 0.002);
    sign(
        scene,
        Wall::Front(ys.0),
        (x - 0.06, x + 0.06),
        (0.189, 0.019),
        THIRD,
        7,
    );
    let gable = Gable {
        color: SLATE,
        wall: WHITE.into(),
        is_deep: true,
        over: 0.008,
    };
    gable_roof(scene, xs, ys, (0.212, 0.045), gable, &mut look.chance);
}

/// An open book of stone and bronze that stands on a block.
fn book(scene: &mut Scene, x: f64, y: f64) {
    scene.cuboid(
        (x - 0.06, x + 0.06),
        (y - 0.04, y + 0.04),
        (0.0, 0.03),
        CONCRETE,
        0.003,
    );
    for side in [-1.0, 1.0] {
        // Each half rises from the spine and leans back.
        let page = |out: f64, up: f64, by: f64| {
            Spot(
                x + side * out * 0.09,
                y - 0.03 + up * 0.05 + by,
                0.045 + up * 0.1 + out * 0.016,
            )
        };
        for (by, wide, paint) in [(0.008, 1.05, Satin.on(THIRD)), (0.0, 1.0, Satin.on(WHITE))] {
            let mut corners = vec![
                page(0.0, 0.0, by),
                page(wide, 0.0, by),
                page(wide, 1.0, by),
                page(0.0, 1.0, by),
            ];
            if side < 0.0 {
                corners.reverse();
            }
            scene.slab(&corners, 0.008, paint);
        }
        for line in 0..5 {
            let up = 0.2 + 0.14 * f64::from(line);
            let ends = (page(0.18, up, -0.0095), page(0.82, up, -0.0095));
            scene.rod(ends.0, ends.1, 0.0022, Matte.on(0x6b_7780), 4);
        }
    }
}

fn bench(scene: &mut Scene, x: f64, y: f64) {
    const WOOD: Rgb = 0xa8_7748;
    for leg in [-0.035, 0.035] {
        let across = (x + leg - 0.004, x + leg + 0.004);
        scene.cuboid(
            across,
            (y - 0.014, y + 0.014),
            (0.0, 0.022),
            Metal.on(STEEL),
            0.0,
        );
    }
    let across = (x - 0.045, x + 0.045);
    scene.cuboid(across, (y - 0.015, y + 0.013), (0.022, 0.028), WOOD, 0.0);
    scene.cuboid(across, (y + 0.012, y + 0.017), (0.034, 0.054), WOOD, 0.0);
}
