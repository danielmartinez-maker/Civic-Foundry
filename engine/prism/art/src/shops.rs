//! Shops and offices of low density. They face south.

use std::f64::consts::PI;

use crate::cars::{Car, PAINTS};
use crate::chance::Chance;
use crate::color::Finish::{Brick, Glass, Glow, Matte, Satin, Water};
use crate::color::{Paint, Rgb, shade};
use crate::plants::Tree::{Birch, Blossom, Maple, Oak};
use crate::plants::{hedge, shrub, slim_tree, tree};
use crate::scene::{Scene, Span, Spot, WHITE, WINDOW, Wall, span};
use crate::yard::{PAVER, ROOFS, TREES, WALLS, cooler, flip, garden_table};

const CREAM: Rgb = 0xef_e6d0;
const BRICKS: [Rgb; 10] = [
    0xb5_654c, 0xc9_8f6a, 0x9c_5546, 0xd5_a57c, 0xa8_7860, 0x8f_5a4d, 0xc7_7a58, 0xb8_8d74,
    0xa3_634f, 0xd9_b596,
];
const SIGNS: [Rgb; 10] = [
    0xc8_412f, 0x2d_7d8a, 0xe2_982f, 0x35_6bab, 0x5a_8f3d, 0x8d_3f63, 0x1f_5a57, 0xd9_622b,
    0x6b_56a5, 0x2f_3f52,
];

fn awning(
    scene: &mut Scene,
    (from, to): Span,
    y: f64,
    z: f64,
    color: Rgb,
    (reach, drop): (f64, f64),
) {
    let count = ((to - from) / 0.032).round().max(3.0) as usize;
    let (edge, low) = (y - reach, z - drop);
    let at = |stripe: usize| from + (to - from) * stripe as f64 / count as f64;
    for stripe in 0..count {
        let (a, b) = (at(stripe), at(stripe + 1));
        let color = if stripe % 2 == 0 { color } else { WHITE };
        let cloth = [
            Spot(a, edge, low),
            Spot(b, edge, low),
            Spot(b, y, z),
            Spot(a, y, z),
        ];
        scene.slab(&cloth, 0.004, color);
        let zs = (low - 0.014, low + 0.004);
        scene.cuboid((a, b), (edge - 0.002, edge + 0.002), zs, color, 0.0);
    }
}

/// Large panes with goods behind them.
fn shopfront(
    scene: &mut Scene,
    wall: Wall,
    (from, to): Span,
    (z, height): (f64, f64),
    frame: Rgb,
    is_lit: bool,
) {
    const GOODS: [Rgb; 4] = [0xe0_634a, 0xf0_c04c, 0x4f_9a86, 0xf3_efe2];
    wall.cuboid(scene, (from, to), (z, z + height), (0.0, 0.004), frame);
    let count = ((to - from) / 0.09).round().max(1.0) as usize;
    let width = (to - from) / count as f64;
    let glass = if is_lit {
        Glow.on(0xff_df9c)
    } else {
        Glass.on(0x6d_9bb3)
    };
    for pane in 0..count {
        let a = from + pane as f64 * width + 0.006;
        let b = a + width - 0.012;
        wall.cuboid(
            scene,
            (a, b),
            (z + 0.022, z + height - 0.008),
            (0.0, 0.0065),
            glass,
        );
        for good in 0..3 {
            let u = a + (b - a) * (good as f64 + 0.5) / 3.0;
            let top = z + 0.038 + 0.008 * ((pane + good) % 3) as f64;
            let color = GOODS[(pane + good) % 4];
            wall.cuboid(
                scene,
                (u - 0.008, u + 0.008),
                (z + 0.022, top),
                (0.0, 0.0075),
                color,
            );
        }
    }
}

/// How a flat roof looks.
struct Parapet {
    wall: Paint,
    cap: Rgb,
    height: f64,
    deck: Rgb,
}

fn parapet_roof(scene: &mut Scene, (x0, x1): Span, (y0, y1): Span, z: f64, look: Parapet) {
    const T: f64 = 0.012;
    let Parapet {
        wall,
        cap,
        height,
        deck,
    } = look;
    let top = z + height;
    scene.cuboid((x0, x1), (y0, y1), (z, z + 0.004), deck, 0.0);
    let sides = [
        ((x0, x1), (y0, y0 + T)),
        ((x0, x1), (y1 - T, y1)),
        ((x0, x0 + T), (y0, y1)),
        ((x1 - T, x1), (y0, y1)),
    ];
    for (xs, ys) in sides {
        scene.cuboid(xs, ys, (z, top), wall, 0.0);
    }
    let (a, b, c, d) = (x0 - 0.006, x1 + 0.006, y0 - 0.006, y1 + 0.006);
    let caps = [
        ((a, b), (c, y0 + T)),
        ((a, b), (y1 - T, d)),
        ((a, x0 + T), (y0, y1)),
        ((x1 - T, b), (y0, y1)),
    ];
    for (xs, ys) in caps {
        scene.cuboid(xs, ys, (top, top + 0.009), cap, 0.002);
    }
}

/// Floors of homes over a shop at a corner.
pub fn corner_shop(scene: &mut Scene, style: usize) {
    const GROUND: f64 = 0.155;
    const FLOOR: f64 = 0.13;
    let mut chance = Chance::of("corner", style);
    let chance = &mut chance;
    let flip = flip(style);
    scene.lawn(400 + style, 0.0);
    scene.paved((-0.6, 0.6), (-0.6, -0.1), PAVER, Some(0.083));
    scene.paved(
        span(0.2 * flip, 0.6 * flip),
        (-0.1, 0.6),
        PAVER,
        Some(0.083),
    );
    let walls = if style % 3 == 1 {
        Matte.on(WALLS[style])
    } else {
        Brick.on(BRICKS[style])
    };
    let (sign, frame) = (SIGNS[style], shade(SIGNS[style], 0.75));
    let (xs, ys) = ((-0.34, 0.34), (-0.24, 0.22));
    let y0 = ys.0;
    let floors = if style.is_multiple_of(3) { 1 } else { 2 };
    let top = GROUND + f64::from(floors) * FLOOR;
    scene.cuboid(xs, ys, (0.0, top), walls, 0.002);
    let look = Parapet {
        wall: walls,
        cap: CREAM,
        height: 0.03,
        deck: 0xc4_beb1,
    };
    parapet_roof(scene, xs, ys, top, look);
    let (front, back) = (Wall::Front(y0), Wall::Back(ys.1));
    let (right, left) = (Wall::Right(xs.1), Wall::Left(xs.0));
    let is_lit = style % 4 == 2;
    for panes in [(-0.31, -0.05), (0.05, 0.31)] {
        shopfront(scene, front, panes, (0.008, 0.125), frame, is_lit);
    }
    front.door(scene, 0.0, 0.0, (0.07, 0.125), sign, CREAM);
    let (side, panes) = if flip > 0.0 {
        (right, (-0.2, 0.0))
    } else {
        (left, (0.0, 0.2))
    };
    shopfront(scene, side, panes, (0.008, 0.125), frame, false);
    for (wall, along) in [
        (front, (-0.34, 0.34)),
        (right, (-0.22, 0.24)),
        (left, (-0.24, 0.22)),
    ] {
        let zs = (GROUND - 0.004, GROUND + 0.018);
        wall.cuboid(scene, along, zs, (-0.002, 0.012), CREAM);
    }
    let board = (GROUND + 0.02, GROUND + 0.05);
    front.cuboid(scene, (-0.2, 0.2), board, (0.0, 0.012), Satin.on(sign));
    for letter in 0..7 {
        let u = -0.13 + f64::from(letter) * 0.038;
        let zs = (GROUND + 0.028, GROUND + 0.043);
        let color = Paint::from(0xff_f8e6);
        front.cuboid(scene, (u, u + 0.022), zs, (0.01, 0.015), color);
    }
    for along in [(-0.32, -0.045), (0.045, 0.32)] {
        awning(scene, along, y0, 0.142, sign, (0.06, 0.035));
    }
    for floor in 0..floors {
        let (up, height) = if floor == 0 {
            (0.062, 0.055)
        } else {
            (0.03, 0.075)
        };
        let (z, size) = (GROUND + f64::from(floor) * FLOOR + up, (0.06, height));
        for u in [-0.26, -0.13, 0.0, 0.13, 0.26_f64] {
            front.window(scene, u, z, size, CREAM, None);
            if u.abs() < 0.2 {
                back.window(scene, u, z, size, CREAM, None);
                right.window(scene, u, z, size, CREAM, None);
                left.window(scene, u, z, size, CREAM, None);
            }
        }
    }
    back.door(scene, 0.1, 0.0, (0.066, 0.135), 0x6a_5a4c, WHITE);
    if style.is_multiple_of(2) {
        // A turret marks the corner of the streets.
        let (x, y) = (0.295 * flip, y0 + 0.045);
        let at = |z: f64| Spot(x, y, z);
        scene.rod(at(GROUND), at(top + 0.075), 0.072, walls, 12);
        scene.rod(at(top + 0.075), at(top + 0.085), 0.08, CREAM, 12);
        let roof = ROOFS[(style + 1) % 10];
        scene.cone(at(top + 0.085), at(top + 0.18), (0.076, 0.002), roof, 12);
        for angle in [-90.0, if flip > 0.0 { -30.0 } else { -150.0_f64 }] {
            let (sine, cosine) = angle.to_radians().sin_cos();
            for floor in 0..floors {
                let z = GROUND + 0.045 + f64::from(floor) * FLOOR;
                let at = |z| Spot(x + cosine * 0.0715, y + sine * 0.0715, z);
                scene.rod(at(z), at(z + 0.075), 0.017, WINDOW, 8);
            }
        }
    } else {
        // Others have a sign on the roof.
        for x in [-0.1, 0.1] {
            let at = |z| Spot(x, y0 + 0.05, z);
            scene.rod(at(top), at(top + 0.09), 0.004, Paint::from(0x56_5c60), 6);
        }
        let board = ((y0 + 0.04, y0 + 0.054), (top + 0.045, top + 0.12));
        scene.cuboid((-0.14, 0.14), board.0, board.1, Satin.on(sign), 0.004);
        for letter in 0..5 {
            let x = -0.105 + f64::from(letter) * 0.045;
            let at = ((y0 + 0.034, y0 + 0.041), (top + 0.065, top + 0.1));
            scene.cuboid((x, x + 0.027), at.0, at.1, Paint::from(0xff_f3cf), 0.0);
        }
    }
    cooler(scene, (-0.12 * flip, 0.08), top + 0.004);
    cooler(scene, (0.12 * flip, 0.13), top + 0.004);
    for x in [-0.18, 0.18] {
        garden_table(scene, (x, -0.365), sign);
    }
    let kind = [Maple, Birch, Oak][style % 3];
    slim_tree(scene, (-0.42 * flip, -0.4), 0.33, kind, 0.85, chance);
    tree(scene, (-0.4 * flip, 0.38), 0.42, TREES[style], chance);
    tree(scene, (0.0, 0.4), 0.34, TREES[(style + 2) % 10], chance);
    for x in [-0.08, 0.08] {
        let tub = ((x - 0.018, x + 0.018), (y0 - 0.05, y0 - 0.014));
        scene.cuboid(tub.0, tub.1, (0.0, 0.026), Paint::from(0x8b_8379), 0.002);
        shrub(
            scene,
            (x, y0 - 0.032),
            0.025,
            Maple,
            Some(0xf3_a5b8),
            chance,
        );
    }
}

/// A row of shops behind their parking.
pub fn strip_mall(scene: &mut Scene, style: usize) {
    const TOP: f64 = 0.165;
    let mut chance = Chance::of("strip", style);
    let chance = &mut chance;
    let flip = flip(style);
    scene.lawn(500 + style, 0.0);
    scene.paved((-0.45, 0.45), (-0.6, -0.055), 0x5a_5e63, None);
    for line in 0..6 {
        let x = -0.4 + f64::from(line) * 0.16;
        let zs = (0.004, 0.0052);
        scene.flat(
            (x - 0.004, x + 0.004),
            (-0.27, -0.085),
            zs,
            Paint::from(0xf1_eee2),
        );
    }
    scene.paved_up_to(0.009, (-0.45, 0.45), (-0.055, 0.02), PAVER, Some(0.075));
    let base = if style % 2 == 1 {
        CREAM
    } else {
        WALLS[style * 3 % 10]
    };
    let (xs, ys) = ((-0.43, 0.43), (0.02, 0.36));
    let y0 = ys.0;
    scene.cuboid(xs, ys, (0.0, TOP), base, 0.002);
    let look = Parapet {
        wall: base.into(),
        cap: WHITE,
        height: 0.03,
        deck: 0xc4_beb1,
    };
    parapet_roof(scene, xs, ys, TOP, look);
    let (front, back) = (Wall::Front(y0), Wall::Back(ys.1));
    let units = if style.is_multiple_of(3) { 4 } else { 3 };
    let width = 0.86 / units as f64;
    for unit in 0..units {
        let a = -0.43 + unit as f64 * width;
        let (b, mid) = (a + width, a + width / 2.0);
        let sign = SIGNS[(style + unit) * 3 % 10];
        let top = TOP + if unit == style % units { 0.075 } else { 0.03 };
        let brick = Brick.on(BRICKS[(style + unit * 3) % 10]);
        let wall = ((a + 0.005, b - 0.005), (y0 - 0.014, y0 + 0.012));
        scene.cuboid(wall.0, wall.1, (0.125, top), brick, 0.002);
        let cap = (y0 - 0.018, y0 + 0.016);
        scene.cuboid((a, b), cap, (top, top + 0.009), WHITE, 0.002);
        let is_lit = (style + unit).is_multiple_of(3);
        shopfront(
            scene,
            front,
            (a + 0.02, mid + 0.02),
            (0.009, 0.112),
            0x3f_464b,
            is_lit,
        );
        front.door(scene, mid + 0.065, 0.009, (0.06, 0.108), sign, 0xe9_e5da);
        let (z, half) = (top - 0.05, width * 0.32);
        let board = ((mid - half, mid + half), (y0 - 0.023, y0 - 0.013));
        scene.cuboid(board.0, board.1, (z, z + 0.034), Satin.on(sign), 0.003);
        for letter in 0..5 {
            let x = mid + width * (-0.22 + f64::from(letter) * 0.11);
            let xs = (x - width * 0.035, x + width * 0.035);
            let zs = (z + 0.01, z + 0.025);
            scene.cuboid(
                xs,
                (y0 - 0.027, y0 - 0.022),
                zs,
                Paint::from(0xff_faf0),
                0.0,
            );
        }
        let along = (a + 0.015, b - 0.015);
        awning(scene, along, y0 - 0.014, 0.126, sign, (0.045, 0.025));
        cooler(
            scene,
            (mid - 0.02, 0.17 + 0.07 * (unit % 2) as f64),
            TOP + 0.004,
        );
        back.door(scene, mid, 0.0, (0.066, 0.135), 0x7d_8587, WHITE);
    }
    for wall in [Wall::Right(xs.1), Wall::Left(xs.0)] {
        for u in [0.1, 0.22] {
            let u = wall.along(u);
            wall.window(scene, u, 0.05, (0.06, 0.06), WHITE, None);
        }
    }
    let mut spots: Vec<_> = (0..5).filter(|_| chance.between(0.0, 1.0) < 0.7).collect();
    if spots.is_empty() {
        spots.push(2);
    }
    for spot in spots {
        let car = Car {
            is_tall: chance.pick(&[false, true]),
            color: chance.pick(&PAINTS),
            style: spot,
        };
        let turn = chance.pick(&[PI / 2.0, -PI / 2.0]);
        car.park(scene, (-0.32 + spot as f64 * 0.16, -0.175), turn, 0.62);
    }
    // A sign on poles by the street.
    let x = 0.4 * flip;
    let around = |by: f64| (x - by, x + by);
    let foot = Paint::from(0x9a_9083);
    scene.cuboid(around(0.045), (-0.455, -0.41), (0.0, 0.02), foot, 0.003);
    for x in [x - 0.022, x + 0.022] {
        let at = |z| Spot(x, -0.432, z);
        scene.rod(at(0.0), at(0.17), 0.005, Paint::from(0x5c_6266), 6);
    }
    let board = Satin.on(SIGNS[style * 3 % 10]);
    scene.cuboid(around(0.048), (-0.441, -0.423), (0.17, 0.25), board, 0.004);
    let light = Paint::from(0xff_f6dc);
    scene.cuboid(around(0.036), (-0.444, -0.42), (0.205, 0.235), light, 0.0);
    for (x, kind) in [(-0.36, 6), (-0.12, 9), (0.12, 1), (0.36, 4)] {
        let height = chance.between(0.24, 0.32);
        let kind = TREES[(style + kind) % 10];
        slim_tree(scene, (x, 0.435), height, kind, 0.85, chance);
    }
    let xs = span(-0.44 * flip, -0.12 * flip);
    hedge(scene, xs, (-0.465, -0.43), 0.04, chance);
}

/// A small and modern office with a terrace on its roof.
pub fn small_office(scene: &mut Scene, style: usize) {
    const PANELS: [Rgb; 5] = [WHITE, 0xd9_d2c3, 0xc9_d4d6, 0xe8_ddc9, 0xb9_c4c4];
    const FRAMES: [Rgb; 5] = [0x2f_3a42, 0x8a_5a3c, 0x3d_5a66, 0x4a_4f52, 0x6b_4d3a];
    const FLOOR: f64 = 0.125;
    let mut chance = Chance::of("office", style);
    let chance = &mut chance;
    let flip = flip(style);
    let is_odd = style % 2 == 1;
    scene.lawn(600 + style, 0.05);
    scene.paved((-0.6, 0.6), (-0.6, -0.36), PAVER, Some(0.083));
    scene.paved((-0.09, 0.09), (-0.36, -0.12), PAVER, Some(0.06));
    let (panel, frame) = (PANELS[style % 5], FRAMES[style * 3 % 5]);
    let accent = SIGNS[(style * 7 + 1) % 10];
    let glass = Glass.on([0x5d_94b3, 0x6a_a39c, 0x7f_98b8][style % 3]);
    let is_tall = style.is_multiple_of(3);
    let floors = if is_tall { 3 } else { 2 };
    let (x0, x1, y0, y1) = (-0.33, 0.33, -0.14, 0.26);
    // The top of taller ones is set back.
    let back_by = |by: f64| {
        if flip > 0.0 {
            (x0 + by, x1)
        } else {
            (x0, x1 - by)
        }
    };
    for floor in 0..floors {
        let inset = if is_tall && floor == 2 { 0.07 } else { 0.0 };
        let (a, b) = back_by(inset * 2.4);
        let (c, d) = (y0 + inset, y1);
        let z = f64::from(floor) * FLOOR;
        let inside = ((a + 0.01, b - 0.01), (c + 0.01, d - 0.01));
        scene.cuboid(inside.0, inside.1, (z, z + FLOOR - 0.004), glass, 0.0);
        let slab = ((a - 0.008, b + 0.008), (c - 0.008, d + 0.008));
        scene.cuboid(slab.0, slab.1, (z + FLOOR - 0.024, z + FLOOR), panel, 0.003);
        for (wall, (from, to)) in [
            (Wall::Front(c + 0.01), (a, b)),
            (Wall::Back(d - 0.01), (-b, -a)),
            (Wall::Right(b - 0.01), (c, d)),
            (Wall::Left(a + 0.01), (-d, -c)),
        ] {
            let count = ((to - from) / 0.055).round() as usize;
            for post in 0..=count {
                let u = from + (to - from) * post as f64 / count as f64;
                let zs = (z, z + FLOOR - 0.02);
                wall.cuboid(scene, (u - 0.0025, u + 0.0025), zs, (0.0, 0.007), frame);
            }
            let zs = (z + 0.002, z + 0.026);
            wall.cuboid(scene, (from, to), zs, (0.0, 0.005), panel);
        }
    }
    let top = f64::from(floors) * FLOOR;
    let stairs = span(0.17 * flip, 0.3 * flip);
    let paint = if is_odd {
        Brick.on(BRICKS[style * 3 % 10])
    } else {
        accent.into()
    };
    scene.cuboid(
        stairs,
        (y0 - 0.035, y0 + 0.13),
        (0.0, top + 0.06),
        paint,
        0.003,
    );
    for floor in 0..floors {
        let (x, z) = (f64::midpoint(stairs.0, stairs.1), f64::from(floor) * FLOOR);
        let at = ((y0 - 0.04, y0 - 0.034), (0.05 + z, 0.115 + z));
        scene.cuboid((x - 0.02, x + 0.02), at.0, at.1, glass, 0.0);
    }
    let (xs, front) = if is_tall {
        (back_by(0.17), y0 + 0.07)
    } else {
        ((x0, x1), y0)
    };
    let look = Parapet {
        wall: panel.into(),
        cap: WHITE,
        height: 0.016,
        deck: if is_odd { 0xc9_b392 } else { 0xbd_b8ac },
    };
    parapet_roof(scene, xs, (front, y1), top, look);
    cooler(scene, (-0.05 * flip, 0.18), top + 0.004);
    for at in 0..3 {
        let x = (-0.12 + f64::from(at) * 0.085) * flip;
        let (low, high) = (top + 0.016, top + 0.045);
        let sun_panel = [
            Spot(x - 0.034, 0.0, low),
            Spot(x + 0.034, 0.0, low),
            Spot(x + 0.034, 0.075, high),
            Spot(x - 0.034, 0.075, high),
        ];
        scene.slab(&sun_panel, 0.003, Glass.on(0x24_477a));
    }
    if is_tall {
        for y in [0.02, 0.18] {
            let first = scene.parts.len();
            let kind = if y < 0.1 { Oak } else { Birch };
            shrub(scene, (0.0, 0.0), 0.035, kind, None, chance);
            let terrace = Spot(-0.27 * flip, y, 2.0 * FLOOR);
            scene.place(first, terrace, 0.0, 1.0);
        }
    }
    // The way in.
    let wall = Wall::Front(y0);
    for u in [-0.035, 0.035] {
        wall.door(scene, u, 0.0, (0.055, 0.095), accent, frame);
    }
    scene.cuboid((-0.1, 0.1), (y0 - 0.09, y0), (0.108, 0.118), accent, 0.002);
    for x in [-0.088, 0.088] {
        let at = |z| Spot(x, y0 - 0.08, z);
        scene.rod(at(0.0), at(0.108), 0.0045, Paint::from(0xd6_dadb), 8);
    }
    for side in [-1.0, 1.0] {
        let tub = span(side * 0.13, side * 0.3);
        let stone = Paint::from(0xa9_a294);
        scene.cuboid(tub, (-0.33, -0.27), (0.0, 0.022), stone, 0.003);
        for at in 0..4 {
            let x = side * (0.155 + f64::from(at) * 0.04);
            let kind = if at % 2 == 0 { Maple } else { Oak };
            let flowers = if is_odd { 0xf2_a0b5 } else { 0xf6_d35b };
            shrub(scene, (x, -0.3), 0.026, kind, Some(flowers), chance);
        }
        let height = chance.between(0.33, 0.4);
        let kind = [Birch, Maple, Blossom][style % 3];
        slim_tree(scene, (side * 0.4, -0.3), height, kind, 0.85, chance);
    }
    for (x, kind) in [(-0.36, 0), (0.0, 4), (0.36, 8)] {
        let height = chance.between(0.32, 0.44);
        tree(scene, (x, 0.39), height, TREES[(style + kind) % 10], chance);
    }
    if is_odd {
        for x in [-0.2, 0.2] {
            garden_table(scene, (x, -0.43), accent);
        }
    } else {
        let at = |z| Spot(0.0, -0.42, z);
        scene.rod(at(0.0), at(0.014), 0.075, Paint::from(0xb9_b1a3), 20);
        scene.rod(at(0.013), at(0.016), 0.062, Water.on(0x4f_b7d2), 20);
        let jet = Paint::from(0xd9_d2c4);
        scene.cone(at(0.01), at(0.05), (0.012, 0.02), jet, 10);
    }
}
