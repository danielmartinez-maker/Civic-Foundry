//! Parks that make power from wind and sun. They face south.

use std::f64::consts::TAU;

use crate::blocks::{Look, mirrored, planter, trees};
use crate::color::Finish::{Glass, Matte, Metal, Satin};
use crate::color::Rgb;
use crate::plants::hedge;
use crate::scene::{Scene, Span, Spot, THIRD, WHITE, Wall};
use crate::yard::{CONCRETE, PAVER, fence};

const STEEL: Rgb = 0x9f_a7aa;
const BOX: Rgb = 0xe4_e6e2;
const PANEL: Rgb = 0x27_4a78;

/// How far a blade is from the hub, how wide it is there and how thick.
const BLADE: [(f64, f64, f64); 5] = [
    (0.0, 0.016, 0.014),
    (0.12, 0.034, 0.011),
    (0.35, 0.028, 0.008),
    (0.75, 0.016, 0.005),
    (1.0, 0.005, 0.002),
];

/// A turbine that looks to the south, turned a little. `turn` is where its blades stand.
fn turbine(scene: &mut Scene, at: (f64, f64), height: f64, turn: f64) {
    let first = scene.parts.len();
    let blade = height * 0.56;
    let up = |z: f64| Spot(0.0, 0.0, z);
    scene.cone(up(0.0), up(0.012), (0.055, 0.05), CONCRETE, 24);
    let white = Satin.on(WHITE);
    scene.cone(up(0.012), up(height), (0.021, 0.011), white, 20);
    Wall::Front(-0.0185).cuboid(
        scene,
        (-0.008, 0.008),
        (0.02, 0.055),
        (0.0, 0.004),
        Satin.on(THIRD),
    );
    // The house of the generator, with a stripe.
    let (x, z) = (0.018, height);
    scene.cuboid(
        (-x, x),
        (-0.03, 0.065),
        (z - 0.014, z + 0.022),
        white,
        0.005,
    );
    let stripe = Satin.on(THIRD);
    scene.cuboid(
        (-x - 0.001, x + 0.001),
        (0.03, 0.05),
        (z - 0.0145, z + 0.0225),
        stripe,
        0.005,
    );
    let hub = |y: f64| Spot(0.0, y, z + 0.004);
    scene.cone(hub(-0.03), hub(-0.055), (0.018, 0.017), white, 18);
    scene.cone(hub(-0.055), hub(-0.075), (0.017, 0.004), white, 18);
    for at in 0..3 {
        let (sine, cosine) = (turn + f64::from(at) * TAU / 3.0).sin_cos();
        // Along the blade, and across it in the plane where it turns.
        let (along, across) = (Spot(sine, 0.0, cosine), Spot(cosine, 0.0, -sine));
        let ring = |(out, wide, thick): (f64, f64, f64)| {
            let middle = hub(-0.045) + along * (out * blade);
            let (half, deep) = (across * (wide * 0.5), Spot(0.0, thick * 0.5, 0.0));
            // Its front edge is nearer to the wind.
            let lean = Spot(0.0, wide * 0.22, 0.0);
            [
                middle - half - deep - lean,
                middle + half - deep + lean,
                middle + half + deep + lean,
                middle - half + deep - lean,
            ]
        };
        for ends in BLADE.windows(2) {
            scene.solid([ring(ends[0]), ring(ends[1])].concat(), white);
        }
    }
    scene.place(first, Spot(at.0, at.1, 0.0), 0.18, 1.0);
}

/// Where the power goes from here: a small house, a transformer and wires.
fn substation(scene: &mut Scene, x: f64, y: f64) {
    let around = |at: f64, by: f64| (at - by, at + by);
    scene.flat(around(x, 0.1), around(y, 0.065), (0.0, 0.006), 0xb5_afa2u32);
    let house = around(x - 0.045, 0.036);
    scene.cuboid(house, around(y, 0.04), (0.0, 0.085), Satin.on(BOX), 0.002);
    let roof = Matte.on(0x5b_6670);
    scene.cuboid(
        around(x - 0.045, 0.043),
        around(y, 0.047),
        (0.085, 0.096),
        roof,
        0.002,
    );
    let door = around(x - 0.045, 0.014);
    Wall::Front(y - 0.04).cuboid(scene, door, (0.0, 0.062), (0.0, 0.003), Satin.on(THIRD));
    let xs = around(x + 0.045, 0.028);
    scene.cuboid(
        xs,
        around(y, 0.03),
        (0.006, 0.06),
        Satin.on(0x7f_8f96),
        0.003,
    );
    for fin in 0..4 {
        let y = y - 0.024 + f64::from(fin) * 0.016;
        let xs = around(x + 0.045, 0.036);
        scene.cuboid(
            xs,
            (y - 0.002, y + 0.002),
            (0.014, 0.052),
            0x6a_787eu32,
            0.0,
        );
    }
    for post in [-0.016, 0.0, 0.016] {
        let at = |z| Spot(x + 0.045 + post, y, z);
        scene.cone(at(0.06), at(0.088), (0.006, 0.003), 0xc9_7a55u32, 8);
    }
}

fn sheep(scene: &mut Scene, x: f64, y: f64, turn: f64) {
    let first = scene.parts.len();
    let wool = Matte.on(0xf3_eee2);
    for (dx, dz, size) in [
        (-0.012, 0.026, 0.014),
        (0.0, 0.028, 0.016),
        (0.012, 0.026, 0.014),
    ] {
        scene.ball(Spot(dx, 0.0, dz), size, size * 0.9, wool);
    }
    let dark = Matte.on(0x4a_4440);
    scene.ball(Spot(0.03, 0.0, 0.032), 0.0075, 0.009, dark);
    for (dx, dy) in [
        (-0.012, -0.007),
        (-0.012, 0.007),
        (0.012, -0.007),
        (0.012, 0.007),
    ] {
        scene.rod(Spot(dx, dy, 0.0), Spot(dx, dy, 0.018), 0.0025, dark, 5);
    }
    scene.place(first, Spot(x, y, 0.0), turn, 1.0);
    scene.keep(first);
}

/// Turbines in a meadow with sheep.
pub fn wind(scene: &mut Scene, style: usize) {
    let mut look = Look::new("wind", style);
    let flip = look.flip();
    scene.lawn(1100 + style, 0.35);
    // A track of gravel to each turbine.
    let gravel = 0xcb_bf9f;
    scene.paved(mirrored((0.16, 0.24), flip), (-0.6, 0.27), gravel, None);
    scene.paved(mirrored((-0.27, 0.24), flip), (0.03, 0.09), gravel, None);
    let places: [((f64, f64), f64, f64); 3] = [
        ((-0.27, 0.06), 0.66, 0.25),
        ((0.2, 0.3), 0.6, 0.55),
        ((-0.1, -0.3), 0.5, 1.75),
    ];
    let count = if style == 0 { 3 } else { 2 };
    for ((x, y), height, turn) in places.into_iter().take(count) {
        turbine(scene, (x * flip, y), height, turn);
    }
    substation(scene, 0.35 * flip, -0.12);
    let flock = [
        (-0.3, -0.2, 0.4),
        (-0.36, -0.12, 2.2),
        (0.02, -0.12, 3.4),
        (-0.2, 0.33, 5.0),
        (0.02, 0.2, 1.1),
    ];
    for (x, y, turn) in flock {
        sheep(scene, x * flip, y, turn);
    }
    fence(scene, mirrored((-0.45, 0.12), flip), -0.43);
    fence(scene, mirrored((0.28, 0.45), flip), -0.43);
    let places = [(-0.43, 0.42), (0.43, 0.12), (0.4, -0.34), (-0.43, -0.33)];
    let places = places.map(|(x, y)| (x * flip, y));
    trees(scene, &mut look, &places, (0.17, 0.24));
}

/// A row of panels on a frame, tilted to the south.
fn row(scene: &mut Scene, (from, to): Span, y: f64) {
    const WIDE: f64 = 0.062;
    const RISE: (f64, f64) = (0.035, 0.105);
    const DEEP: f64 = 0.058;
    let count = ((to - from) / WIDE).floor().max(1.0) as usize;
    let steel = Metal.on(STEEL);
    let slope = |x: f64, share: f64, up: f64| {
        Spot(
            x,
            y - DEEP + 2.0 * DEEP * share,
            RISE.0 + (RISE.1 - RISE.0) * share + up,
        )
    };
    for at in 0..=count {
        let x = from + at as f64 * WIDE;
        if at % 2 == 0 {
            for share in [0.12, 0.88] {
                let top = slope(x, share, 0.0);
                scene.rod(Spot(top.0, top.1, 0.0), top, 0.004, steel, 6);
            }
        }
    }
    let end = from + count as f64 * WIDE;
    for share in [0.2, 0.8] {
        scene.rod(
            slope(from, share, -0.003),
            slope(end, share, -0.003),
            0.003,
            steel,
            6,
        );
    }
    for at in 0..count {
        let left = from + at as f64 * WIDE;
        for half in 0..2 {
            let shares = (0.5 * f64::from(half) + 0.012, 0.5 * f64::from(half) + 0.488);
            let xs = (left + 0.0015, left + WIDE - 0.0015);
            let corners = |up: f64, by: f64| {
                [
                    slope(xs.0 + by, shares.0 + by * 4.0, up),
                    slope(xs.1 - by, shares.0 + by * 4.0, up),
                    slope(xs.1 - by, shares.1 - by * 4.0, up),
                    slope(xs.0 + by, shares.1 - by * 4.0, up),
                ]
            };
            // A light frame around dark cells.
            scene.slab(&corners(0.0, 0.0), 0.004, Metal.on(0xd5_dadc));
            scene.slab(&corners(0.004, 0.002), 0.0012, Glass.on(PANEL));
            for line in 1..3 {
                let x = xs.0 + (xs.1 - xs.0) * f64::from(line) / 3.0;
                let ends = (
                    slope(x, shares.0 + 0.02, 0.0056),
                    slope(x, shares.1 - 0.02, 0.0056),
                );
                scene.rod(ends.0, ends.1, 0.0008, 0x8f_a9c4u32, 4);
            }
        }
    }
}

fn hive(scene: &mut Scene, x: f64, y: f64, color: Rgb) {
    let around = |at: f64, by: f64| (at - by, at + by);
    for (dx, dy) in [
        (-0.013, -0.01),
        (0.013, -0.01),
        (0.013, 0.01),
        (-0.013, 0.01),
    ] {
        scene.rod(
            Spot(x + dx, y + dy, 0.0),
            Spot(x + dx, y + dy, 0.014),
            0.0025,
            STEEL,
            5,
        );
    }
    scene.cuboid(
        around(x, 0.018),
        around(y, 0.016),
        (0.014, 0.046),
        Matte.on(color),
        0.002,
    );
    scene.cuboid(
        around(x, 0.021),
        around(y, 0.019),
        (0.046, 0.052),
        WHITE,
        0.002,
    );
}

/// Rows of panels between strips of flowers, with hives beside them.
pub fn sun(scene: &mut Scene, style: usize) {
    let mut look = Look::new("sun", style);
    let flip = look.flip();
    scene.lawn(1110 + style, 0.3);
    scene.paved(mirrored((0.26, 0.34), flip), (-0.6, 0.42), 0xcb_bf9f, None);
    for y in [0.36, 0.175, -0.01, -0.195] {
        row(scene, mirrored((-0.44, 0.24), flip), y);
    }
    substation(scene, 0.12 * flip, -0.36);
    for (at, x) in [-0.4, -0.34, -0.28].into_iter().enumerate() {
        hive(
            scene,
            x * flip,
            -0.34,
            [0xf0_c65a, 0x8f_c1d6, 0xe8_a48c][at],
        );
    }
    planter(
        scene,
        mirrored((-0.2, -0.06), flip),
        (-0.36, -0.32),
        0.0,
        &mut look,
    );
    scene.paved(
        mirrored((-0.44, 0.0), flip),
        (-0.6, -0.47),
        PAVER,
        Some(0.05),
    );
    let edge = mirrored((-0.45, 0.22), flip);
    hedge(scene, edge, (-0.46, -0.43), 0.045, &mut look.chance);
    let places = [(0.42, 0.38), (0.42, 0.14), (0.43, -0.1), (0.41, -0.36)];
    let places = places.map(|(x, y)| (x * flip, y));
    trees(scene, &mut look, &places, (0.15, 0.21));
}
