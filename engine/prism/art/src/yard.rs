//! Colors, and things in gardens and yards.

use std::f64::consts::TAU;

use crate::chance::Chance;
use crate::color::Finish::{Brick, Metal, Satin, Water};
use crate::color::{Paint, Rgb};
use crate::plants::Tree::{self, Autumn, Birch, Blossom, Maple, Oak, Pine, Red};
use crate::plants::shrub;
use crate::scene::{Scene, Span, Spot, WHITE};

pub const CONCRETE: Rgb = 0xcf_c8ba;
pub const PAVER: Rgb = 0xd9_cdb6;
pub const WALLS: [Rgb; 10] = [
    0xf3_ead6, 0xa9_c4d6, 0xf0_cf8a, 0xc9_d8b0, 0xe8_b49a, 0xf6_f3ec, 0x8f_b0ac, 0xdc_c7e0,
    0xd9_d3c4, 0xe7_9a7c,
];
pub const ROOFS: [Rgb; 10] = [
    0x7a_4f43, 0x4f_5b6b, 0x8c_5a3e, 0x5b_6357, 0x6a_4450, 0xa3_553f, 0x3f_4d57, 0x69_5a70,
    0x84_705a, 0x54_443f,
];
pub const DOORS: [Rgb; 10] = [
    0xc9_4f3d, 0x2f_7f86, 0xe0_a13a, 0x3f_6fa8, 0x6b_4a35, 0xd9_682f, 0xf2_c14e, 0x7b_3f57,
    0x2f_6b4f, 0x24_506b,
];
pub const TREES: [Tree; 10] = [
    Oak, Maple, Birch, Autumn, Maple, Blossom, Oak, Red, Birch, Pine,
];

/// 1 or -1, so that every second building is mirrored.
pub fn flip(style: usize) -> f64 {
    if style.is_multiple_of(2) { 1.0 } else { -1.0 }
}

pub fn chimney(scene: &mut Scene, (x, y): (f64, f64), top: f64, color: Rgb) {
    let around = |x: f64, by: f64| (x - by, x + by);
    let brick = Brick.on(color);
    scene.cuboid(around(x, 0.028), around(y, 0.024), (0.1, top), brick, 0.002);
    let cap = (top - 0.012, top);
    scene.cuboid(around(x, 0.034), around(y, 0.03), cap, CONCRETE, 0.002);
    for x in [x - 0.013, x + 0.013] {
        let pot = Spot(x, y, top);
        scene.rod(
            pot,
            pot + Spot(0.0, 0.0, 0.022),
            0.008,
            Paint::from(0xb5_694a),
            8,
        );
    }
}

/// From west to east.
pub fn fence(scene: &mut Scene, (from, to): Span, y: f64) {
    const HEIGHT: f64 = 0.055;
    let count = ((to - from) / 0.024).round().max(2.0) as usize;
    for z in [HEIGHT * 0.3, HEIGHT * 0.72] {
        scene.rod(Spot(from, y, z), Spot(to, y, z), 0.0032, WHITE, 4);
    }
    for at in 0..=count {
        let x = from + (to - from) * at as f64 / count as f64;
        let height = HEIGHT * if at % 6 == 0 { 1.12 } else { 1.0 };
        let post = ((x - 0.005, x + 0.005), (y - 0.005, y + 0.005));
        scene.cuboid(post.0, post.1, (0.0, height), WHITE, 0.0);
    }
}

pub fn garden_bed(scene: &mut Scene, xs: Span, ys: Span, chance: &mut Chance) {
    scene.flat(xs, ys, (0.0, 0.007), Paint::from(0x7a_5c43));
    let (width, depth) = (xs.1 - xs.0, ys.1 - ys.0);
    let count = (width.max(depth) / 0.045).round().max(2.0) as usize;
    for at in 0..count {
        let share = (at as f64 + 0.5) / count as f64;
        let (dx, dy) = if width > depth {
            (share, 0.5)
        } else {
            (0.5, share)
        };
        let size = chance.between(0.022, 0.03);
        let kind = chance.pick(&[Oak, Maple, Birch]);
        let flowers = chance.pick(&[
            Some(0xf2_a7bb),
            Some(0xff_f3d6),
            Some(0xf6_cf4a),
            Some(0xc9_8fd6),
            Some(0xee_7a5c),
            None,
        ]);
        let place = (xs.0 + width * dx, ys.0 + depth * dy);
        shrub(scene, place, size, kind, flowers, chance);
    }
}

/// A round table with chairs under a parasol.
pub fn garden_table(scene: &mut Scene, (x, y): (f64, f64), color: Rgb) {
    let first = scene.parts.len();
    let at = |z: f64| Spot(x, y, z);
    let around =
        |angle: f64, reach: f64, z: f64| Spot(x + angle.cos() * reach, y + angle.sin() * reach, z);
    scene.rod(at(0.0), at(0.135), 0.0035, Paint::from(0xe8_e2d4), 6);
    scene.rod(at(0.045), at(0.05), 0.03, Paint::from(0xf4_efe2), 14);
    for side in 0..8 {
        let rim = |side: i32| around(f64::from(side) * TAU / 8.0, 0.062, 0.115);
        let color = if side % 2 == 1 { color } else { WHITE };
        scene.slab(&[rim(side), rim(side + 1), at(0.147)], 0.002, color);
    }
    for chair in 0..3 {
        let Spot(x, y, _) = around(f64::from(chair) * TAU / 3.0 + 0.5, 0.05, 0.0);
        let (xs, ys) = ((x - 0.011, x + 0.011), (y - 0.011, y + 0.011));
        scene.cuboid(xs, ys, (0.018, 0.028), Paint::from(0x8c_6b4c), 0.002);
    }
    scene.keep(first);
}

pub fn pool(scene: &mut Scene, (x, y): (f64, f64), (width, height): (f64, f64)) {
    let around = |by: f64| {
        let (dx, dy) = (width / 2.0 + by, height / 2.0 + by);
        ((x - dx, x + dx), (y - dy, y + dy))
    };
    let deck = around(0.035);
    scene.paved(deck.0, deck.1, PAVER, Some(0.05));
    let rim = around(0.008);
    scene.flat(rim.0, rim.1, (0.0, 0.008), WHITE);
    let water = around(0.0);
    scene.flat(water.0, water.1, (0.0, 0.0095), Water.on(0x45_b9d6));
    let gleam = (
        (x - width * 0.42, x + width * 0.1),
        (y - height * 0.32, y - height * 0.24),
    );
    scene.flat(gleam.0, gleam.1, (0.0095, 0.0102), Paint::from(0xa9_e4ef));
}

/// Machines on flat roofs.
pub fn cooler(scene: &mut Scene, (x, y): (f64, f64), z: f64) {
    let body = Satin.on(0xc9_cccb);
    let (xs, ys) = ((x - 0.04, x + 0.04), (y - 0.03, y + 0.03));
    scene.cuboid(xs, ys, (z, z + 0.042), body, 0.003);
    let fan = |up: f64| Spot(x - 0.015, y, z + up);
    scene.rod(fan(0.042), fan(0.046), 0.02, Paint::from(0x4a_5054), 14);
    let duct = ((x + 0.04, x + 0.085), (y - 0.008, y + 0.008));
    scene.cuboid(
        duct.0,
        duct.1,
        (z + 0.012, z + 0.026),
        Metal.on(0xb3_b7b6),
        0.002,
    );
}
