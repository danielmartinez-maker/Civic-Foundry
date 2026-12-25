//! Buildings that a city has only one of. They face south.

use std::f64::consts::TAU;

use crate::blocks::{Look, planter, sign, trees};
use crate::color::Finish::{Glow, Matte, Metal, Satin};
use crate::color::{Rgb, shade};
use crate::plants::hedge;
use crate::scene::{Scene, Spot, THIRD, WHITE, WINDOW, Wall};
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
