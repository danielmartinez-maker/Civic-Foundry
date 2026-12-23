//! Homes of low density. They face south, and each style differs in shape and color.

use std::f64::consts::PI;

use crate::cars::{Car, PAINTS};
use crate::chance::Chance;
use crate::color::Finish::{Brick, Glass, Matte, Siding};
use crate::color::{Paint, Rgb, mixed, shade};
use crate::plants::{hedge, slim_tree, tree};
use crate::scene::{
    Dye, Gable, Scene, Span, Spot, WHITE, WINDOW, Wall, gable_roof, hip_roof, span,
};
use crate::yard::{
    CONCRETE, DOORS, PAVER, ROOFS, TREES, WALLS, chimney, fence, flip, garden_bed, garden_table,
    pool,
};

const DOOR: (f64, f64) = (0.066, 0.135);
const CAR: f64 = 0.66;

/// Paths from the street to the door and the garage, and trees.
fn front_yard(
    scene: &mut Scene,
    chance: &mut Chance,
    style: usize,
    (path, door): (f64, f64),
    drive: Option<f64>,
) {
    scene.paved(
        (path - 0.028, path + 0.028),
        (-0.6, door),
        PAVER,
        Some(0.05),
    );
    if let Some(at) = drive {
        let xs = (at - 0.075, at + 0.075);
        scene.paved(xs, (-0.6, door + 0.02), CONCRETE, Some(0.15));
    }
    let side = -drive.unwrap_or(path).signum();
    let mut plant = |x: f64, y: f64, heights: Span, kind: usize, slim: f64| {
        let height = chance.between(heights.0, heights.1);
        let kind = TREES[(style + kind) % 10];
        slim_tree(scene, (side * x, y), height, kind, slim, chance);
    };
    plant(0.36, -0.33, (0.34, 0.42), 0, 1.0);
    plant(-0.38, 0.37, (0.38, 0.5), 3, 1.0);
    if style % 2 == 1 {
        plant(0.38, 0.36, (0.28, 0.36), 6, 0.8);
    }
}

/// One and a half stories with a deep porch.
pub fn cottage(scene: &mut Scene, style: usize) {
    let mut chance = Chance::of("cottage", style);
    let chance = &mut chance;
    let flip = flip(style);
    scene.lawn(100 + style, 0.15);
    let walls = Siding.on(WALLS[style]);
    let (roof, door) = (ROOFS[style], DOORS[style * 3 % 10]);
    scene.dye(Dye::Main, walls);
    scene.dye(Dye::Second, roof);
    scene.dye(Dye::Third, door);
    let (xs, ys) = ((-0.21, 0.21), (-0.13, 0.25));
    let ((x0, x1), (y0, y1), z0, z1) = (xs, ys, 0.025, 0.2);
    let around = |(from, to): Span| (from - 0.006, to + 0.006);
    let stone = Paint::from(0xb1_a89a);
    scene.cuboid(around(xs), around(ys), (0.0, z0), stone, 0.003);
    scene.cuboid(xs, ys, (z0, z1), walls, 0.002);
    let rise = 0.19 + 0.012 * (style % 3) as f64;
    let is_deep = style % 3 != 1;
    let gable = Gable {
        color: roof,
        wall: walls,
        is_deep,
        over: 0.035,
    };
    gable_roof(scene, xs, ys, (z1, rise), gable, chance);
    let (front, back) = (Wall::Front(y0), Wall::Back(y1));
    let shutters = (style % 4 != 2).then_some(door);
    front.door(scene, 0.09 * flip, z0, DOOR, door, WHITE);
    front.window(scene, -0.085 * flip, z0 + 0.045, (0.11, 0.085), WHITE, None);
    if is_deep {
        front.window(scene, 0.0, z1 + 0.035, (0.07, 0.07), WHITE, shutters);
        back.window(scene, 0.0, z1 + 0.035, (0.07, 0.07), WHITE, None);
    } else {
        // A dormer breaks up the long slope to the front.
        let (xs, y) = ((-0.06, 0.06), y0 + 0.015);
        scene.cuboid(xs, (y, y0 + 0.16), (z1 + 0.02, z1 + 0.115), walls, 0.002);
        Wall::Front(y).window(scene, 0.0, z1 + 0.045, (0.06, 0.055), WHITE, None);
        let gable = Gable {
            is_deep: true,
            over: 0.018,
            ..gable
        };
        gable_roof(scene, xs, (y, y0 + 0.17), (z1 + 0.115, 0.05), gable, chance);
    }
    for wall in [Wall::Right(x1), Wall::Left(x0)] {
        for u in [-0.03, 0.14] {
            let u = wall.along(u);
            wall.window(scene, u, z0 + 0.05, (0.07, 0.085), WHITE, shutters);
        }
    }
    back.door(scene, 0.1, z0, DOOR, door, WHITE);
    back.window(scene, -0.08, z0 + 0.05, (0.1, 0.085), WHITE, None);

    // The porch.
    let py = y0 - 0.1;
    let deck = Paint::from(0xc9_a97f);
    scene.cuboid(
        (x0 + 0.01, x1 - 0.01),
        (py, y0),
        (0.0, z0 - 0.002),
        deck,
        0.003,
    );
    for x in [x0 + 0.025, -0.03 * flip, 0.155 * flip, x1 - 0.025] {
        let (xs, ys) = ((x - 0.008, x + 0.008), (py + 0.008, py + 0.024));
        scene.cuboid(xs, ys, (z0, z1 - 0.035), WHITE, 0.002);
    }
    let cover = [
        Spot(x0 - 0.01, py - 0.02, z1 - 0.04),
        Spot(x1 + 0.01, py - 0.02, z1 - 0.04),
        Spot(x1 + 0.01, y0, z1 + 0.012),
        Spot(x0 - 0.01, y0, z1 + 0.012),
    ];
    scene.slab(&cover, 0.006, mixed(roof, 0xff_ffff, 0.12));
    for step in 0..3 {
        let down = f64::from(step + 1);
        let xs = (0.09 * flip - 0.04, 0.09 * flip + 0.04);
        let zs = (0.0, z0 - 0.007 * down);
        scene.cuboid(xs, (py - 0.014 * down, py), zs, CONCRETE, 0.0);
    }
    let rails = if flip > 0.0 {
        [(x0 + 0.02, 0.045), (0.135, x1 - 0.02)]
    } else {
        [(x0 + 0.02, -0.13), (-0.045, x1 - 0.02)]
    };
    for (from, to) in rails {
        let top = |x| Spot(x, py + 0.016, z0 + 0.04);
        scene.rod(top(from), top(to), 0.004, WHITE, 4);
        let count = ((to - from) / 0.022).round().max(2.0) as usize;
        for at in 0..count {
            let x = from + (to - from) * at as f64 / (count - 1) as f64;
            let (xs, ys) = ((x - 0.002, x + 0.002), (py + 0.014, py + 0.018));
            scene.cuboid(xs, ys, (z0, z0 + 0.04), WHITE, 0.0);
        }
    }
    let top = z1 + rise + if is_deep { 0.05 } else { 0.01 };
    chimney(scene, (-0.12 * flip, 0.12), top, 0xa9_604a);
    let bed = span(x0 * flip + 0.02 * flip, 0.02 * flip);
    garden_bed(scene, bed, (py - 0.05, py - 0.012), chance);
    front_yard(scene, chance, style, (0.09 * flip, py - 0.04), None);
    let path = 0.09 * flip;
    if style.is_multiple_of(2) {
        fence(scene, (-0.46, path - 0.045), -0.46);
        fence(scene, (path + 0.045, 0.46), -0.46);
    } else {
        for xs in [(-0.47, path - 0.05), (path + 0.05, 0.47)] {
            hedge(scene, xs, (-0.475, -0.435), 0.05, chance);
        }
    }
    garden_table(scene, (0.36 * flip, 0.08), DOORS[(style + 5) % 10]);
}

/// Two stories with a garage beside them.
pub fn family_house(scene: &mut Scene, style: usize) {
    const BRICKS: [Rgb; 4] = [0xb8_6f55, 0xc9_a184, 0xa8_5f50, 0xd0_b293];
    const FLOOR: f64 = 0.155;
    let mut chance = Chance::of("family", style);
    let chance = &mut chance;
    let flip = flip(style);
    scene.lawn(200 + style, 0.1);
    let walls = if style.is_multiple_of(3) {
        Brick.on(BRICKS[style / 3])
    } else {
        Siding.on(WALLS[(style * 3 + 1) % 10])
    };
    let (roof, door) = (ROOFS[(style * 3 + 2) % 10], DOORS[style]);
    scene.dye(Dye::Main, walls);
    scene.dye(Dye::Second, roof);
    scene.dye(Dye::Third, door);
    let xs = span(-0.3 * flip, 0.1 * flip);
    let (y0, y1, z0) = (-0.12, 0.24, 0.02);
    let (ys, top) = ((y0, y1), z0 + 2.0 * FLOOR);
    let around = |(from, to): Span, by: f64| (from - by, to + by);
    let stone = Paint::from(0xa8_a196);
    scene.cuboid(
        around(xs, 0.006),
        around(ys, 0.006),
        (0.0, z0),
        stone,
        0.003,
    );
    scene.cuboid(xs, ys, (z0, top), walls, 0.002);
    let band = (z0 + FLOOR - 0.005, z0 + FLOOR + 0.004);
    scene.cuboid(around(xs, 0.004), around(ys, 0.004), band, WHITE, 0.0);
    let gable = Gable {
        color: roof,
        wall: walls,
        is_deep: false,
        over: 0.035,
    };
    if style % 4 == 1 {
        gable_roof(scene, xs, ys, (top, 0.17), gable, chance);
    } else {
        hip_roof(scene, xs, ys, (top + 0.012, 0.155), (roof, 0.035), chance);
    }
    let front = Wall::Front(y0);
    let mid = f64::midpoint(xs.0, xs.1);
    let shutters = (!style.is_multiple_of(3)).then(|| shade(door, 0.9));
    let has_bay = style % 5 != 2;
    let entry = if has_bay { mid - 0.1 * flip } else { mid };
    front.door(scene, entry, z0, DOOR, door, WHITE);
    for u in [mid - 0.12, mid, mid + 0.12] {
        let shutters = shutters.filter(|_| u != mid);
        let z = z0 + FLOOR + 0.045;
        front.window(scene, u, z, (0.062, 0.08), WHITE, shutters);
        if (u - entry).abs() > 0.07 {
            front.window(scene, u, z0 + 0.042, (0.068, 0.085), WHITE, None);
        }
    }
    if has_bay {
        let (x, y) = (mid + 0.08 * flip, y0 - 0.055);
        let xs = (x - 0.075, x + 0.075);
        scene.cuboid(xs, (y, y0 + 0.02), (z0, top - 0.01), walls, 0.002);
        let bay = Wall::Front(y);
        bay.window(scene, x, z0 + 0.04, (0.095, 0.09), WHITE, None);
        bay.window(scene, x, z0 + FLOOR + 0.04, (0.085, 0.085), WHITE, None);
        let gable = Gable {
            is_deep: true,
            over: 0.02,
            ..gable
        };
        gable_roof(
            scene,
            xs,
            (y, y0 + 0.16),
            (top - 0.01, 0.085),
            gable,
            chance,
        );
    }
    // A small roof on columns covers the door.
    let steps = (entry - 0.055, entry + 0.055);
    scene.cuboid(steps, (y0 - 0.075, y0), (0.0, z0 - 0.002), CONCRETE, 0.002);
    for x in [entry - 0.043, entry + 0.043] {
        let at = |z| Spot(x, y0 - 0.062, z);
        scene.rod(at(z0), at(z0 + 0.15), 0.007, WHITE, 10);
    }
    let (cover, zs) = ((entry - 0.06, entry + 0.06), (z0 + 0.15, z0 + 0.165));
    scene.cuboid(cover, (y0 - 0.08, y0), zs, WHITE, 0.003);
    for wall in [Wall::Right(xs.1), Wall::Left(xs.0)] {
        let is_free = matches!(wall, Wall::Left(_)) == (flip > 0.0);
        for u in [0.0, 0.14] {
            let u = wall.along(u);
            let z = z0 + FLOOR + 0.045;
            wall.window(scene, u, z, (0.06, 0.08), WHITE, None);
            if is_free {
                wall.window(scene, u, z0 + 0.045, (0.06, 0.08), WHITE, None);
            }
        }
    }
    let back = Wall::Back(y1);
    for u in [-0.12, 0.0, 0.12] {
        let z = z0 + FLOOR + 0.045;
        back.window(scene, u - mid, z, (0.062, 0.08), WHITE, None);
    }
    let (wide, zs) = ((-mid - 0.07, -mid + 0.07), (z0, z0 + 0.13));
    back.cuboid(scene, wide, zs, (0.0, 0.008), WINDOW);
    let post = (-mid - 0.004, -mid + 0.004);
    back.cuboid(scene, post, zs, (0.0, 0.011), WHITE);

    let garage = span(0.1 * flip, 0.32 * flip);
    let ys = (-0.06, 0.2);
    scene.cuboid(garage, ys, (0.0, 0.16), walls, 0.002);
    if style % 2 == 1 {
        let gable = Gable {
            is_deep: true,
            over: 0.025,
            ..gable
        };
        gable_roof(scene, garage, ys, (0.16, 0.09), gable, chance);
    } else {
        hip_roof(scene, garage, ys, (0.172, 0.085), (roof, 0.025), chance);
    }
    let (x, gate) = (f64::midpoint(garage.0, garage.1), Wall::Front(ys.0));
    let frame = (x - 0.083, x + 0.083);
    gate.cuboid(scene, frame, (0.004, 0.128), (-0.002, 0.005), WHITE);
    for row in 0..4 {
        let z = f64::from(row) * 0.029;
        let color = Paint::from(0xe9_e4d8);
        let panel = (x - 0.075, x + 0.075);
        gate.cuboid(scene, panel, (0.008 + z, 0.034 + z), (0.0, 0.008), color);
        let x = x + f64::from(row) * 0.036;
        let pane = (x - 0.066, x - 0.042);
        gate.cuboid(scene, pane, (0.1, 0.116), (0.0, 0.0095), WINDOW);
    }
    if style % 3 != 1 {
        let x = if flip > 0.0 { xs.0 + 0.05 } else { xs.1 - 0.05 };
        chimney(scene, (x, 0.13), top + 0.18, 0xa9_604a);
    }
    if !has_bay {
        let x = mid - 0.04 * flip;
        let bed = (x - 0.09, x + 0.09);
        garden_bed(scene, bed, (y0 - 0.115, y0 - 0.08), chance);
    }
    garden_bed(scene, (xs.0, xs.0 + 0.07), (y0 - 0.05, y0 - 0.012), chance);
    front_yard(scene, chance, style, (entry, y0 - 0.075), Some(x));
    if style % 3 != 2 {
        let car = Car {
            is_tall: style % 2 == 1,
            color: PAINTS[(style * 7 + 2) % 10],
            style,
        };
        let turn = if style.is_multiple_of(4) {
            -PI / 2.0
        } else {
            PI / 2.0
        };
        car.park(scene, (x, -0.27), turn, CAR);
    }
    if style.is_multiple_of(3) {
        pool(scene, (-0.05 * flip, 0.385), (0.22, 0.11));
    }
    let side = span(-0.47 * flip, -0.43 * flip);
    hedge(scene, side, (-0.1, 0.44), 0.07, chance);
}

/// A low and wide house from around 1960, with large windows.
pub fn ranch(scene: &mut Scene, style: usize) {
    const ACCENTS: [Rgb; 4] = [0xa8_694c, 0x8c_8478, 0xb5_8b5e, 0x7a_6a5e];
    let mut chance = Chance::of("ranch", style);
    let chance = &mut chance;
    let flip = flip(style);
    scene.lawn(300 + style, 0.12);
    let is_odd = style % 2 == 1;
    let finish = if is_odd { Siding } else { Matte };
    let walls = finish.on(WALLS[(style * 7 + 5) % 10]);
    let accent = Brick.on(ACCENTS[style % 4]);
    let (roof, door) = (ROOFS[(style * 7 + 1) % 10], DOORS[(style * 7 + 4) % 10]);
    scene.dye(Dye::Main, walls);
    scene.dye(Dye::Second, roof);
    scene.dye(Dye::Third, door);
    let (z0, z1) = (0.015, 0.165);
    // One wing along the back, and another toward the street.
    scene.cuboid((-0.37, 0.37), (0.0, 0.25), (0.0, z1), walls, 0.002);
    let wing = span(0.12 * flip, 0.37 * flip);
    scene.cuboid(wing, (-0.2, 0.02), (0.0, z1), accent, 0.002);
    if style % 3 == 2 {
        flat_roofs(scene, z1, wing, roof, flip);
    } else {
        let gable = Gable {
            color: roof,
            wall: walls,
            is_deep: false,
            over: 0.04,
        };
        gable_roof(scene, (-0.37, 0.37), (0.0, 0.25), (z1, 0.1), gable, chance);
        let gable = Gable {
            wall: accent,
            is_deep: true,
            over: 0.035,
            ..gable
        };
        gable_roof(scene, wing, (-0.2, 0.13), (z1, 0.092), gable, chance);
    }
    let (front, entry) = (Wall::Front(0.0), 0.045 * flip);
    front.door(scene, entry, z0, DOOR, door, WHITE);
    let frame = span(-0.3 * flip, -0.04 * flip);
    front.cuboid(scene, frame, (z0 + 0.012, z0 + 0.128), (0.0, 0.007), WHITE);
    for at in 0..3 {
        let u = (-0.258 + f64::from(at) * 0.087) * flip;
        let pane = (u - 0.038, u + 0.038);
        front.cuboid(scene, pane, (z0 + 0.02, z0 + 0.12), (0.0, 0.009), WINDOW);
    }
    let (gate, drive) = (Wall::Front(-0.2), f64::midpoint(wing.0, wing.1));
    if is_odd {
        let frame = (drive - 0.085, drive + 0.085);
        gate.cuboid(scene, frame, (0.003, 0.13), (0.0, 0.006), WHITE);
        for row in 0..5 {
            let z = f64::from(row) * 0.0245;
            let (panel, zs) = ((drive - 0.077, drive + 0.077), (0.007 + z, 0.0285 + z));
            gate.cuboid(scene, panel, zs, (0.0, 0.009), shade(door, 1.35));
        }
    } else {
        gate.window(scene, drive, z0 + 0.03, (0.15, 0.09), WHITE, None);
    }
    for wall in [Wall::Right(0.37), Wall::Left(-0.37)] {
        for u in [0.07, 0.18] {
            let u = wall.along(u);
            wall.window(scene, u, z0 + 0.05, (0.06, 0.07), WHITE, None);
        }
    }
    let (inner, outer) = if flip > 0.0 {
        (Wall::Left(wing.0), Wall::Right(wing.1))
    } else {
        (Wall::Right(wing.1), Wall::Left(wing.0))
    };
    for wall in [inner, outer] {
        let u = wall.along(-0.1);
        wall.window(scene, u, z0 + 0.045, (0.09, 0.08), WHITE, None);
    }
    let back = Wall::Back(0.25);
    for u in [-0.24, -0.08, 0.24] {
        back.window(scene, u, z0 + 0.045, (0.09, 0.08), WHITE, None);
    }
    back.door(scene, 0.1, z0, DOOR, door, WHITE);
    chimney(scene, (-0.16 * flip, 0.2), z1 + 0.17, accent.color);
    let path = (entry - 0.028, entry + 0.028);
    if is_odd {
        let drive_xs = (drive - 0.08, drive + 0.08);
        scene.paved(drive_xs, (-0.6, -0.2), CONCRETE, Some(0.16));
        scene.paved(path, (-0.3, -0.005), PAVER, Some(0.05));
        let link = span(entry - 0.028 * flip, drive);
        scene.paved(link, (-0.33, -0.28), PAVER, Some(0.05));
        if !style.is_multiple_of(3) {
            let car = Car {
                is_tall: style % 4 != 1,
                color: PAINTS[(style * 3 + 1) % 10],
                style,
            };
            car.park(scene, (drive, -0.34), -PI / 2.0, CAR);
        }
        let height = chance.between(0.36, 0.44);
        let kind = TREES[(style + 1) % 10];
        tree(scene, (-0.3 * flip, -0.3), height, kind, chance);
    } else {
        pool(scene, (-0.2 * flip, -0.21), (0.24, 0.13));
        garden_table(scene, (-0.4 * flip, -0.12), DOORS[(style + 2) % 10]);
        scene.paved(path, (-0.6, -0.005), PAVER, Some(0.05));
        let xs = span(-0.46 * flip, entry - 0.05 * flip);
        hedge(scene, xs, (-0.46, -0.42), 0.055, chance);
    }
    let bed = span(-0.3 * flip, -0.06 * flip);
    garden_bed(scene, bed, (-0.045, -0.012), chance);
    let height = chance.between(0.4, 0.5);
    tree(scene, (-0.38 * flip, 0.38), height, TREES[style], chance);
    let (height, kind) = (chance.between(0.26, 0.34), TREES[(style + 4) % 10]);
    slim_tree(scene, (0.36 * flip, 0.4), height, kind, 0.85, chance);
}

/// With a raised part that lets in light, and sun panels.
fn flat_roofs(scene: &mut Scene, z: f64, wing: Span, roof: Rgb, flip: f64) {
    let main = ((-0.4, 0.4), (-0.045, 0.28), z);
    let second = ((wing.0 - 0.03, wing.1 + 0.03), (-0.235, 0.0), z + 0.0004);
    for (xs, ys, z) in [main, second] {
        scene.cuboid(xs, ys, (z, z + 0.018), WHITE, 0.003);
        let inside = |(from, to): Span| (from + 0.014, to - 0.014);
        let gravel = Paint::from(0xb9_b4a9);
        scene.cuboid(inside(xs), inside(ys), (z + 0.012, z + 0.02), gravel, 0.0);
    }
    let xs = span(-0.26 * flip, -0.02 * flip);
    scene.cuboid(xs, (0.06, 0.2), (z + 0.018, z + 0.075), WINDOW, 0.0);
    let (cover, zs) = ((xs.0 - 0.02, xs.1 + 0.02), (z + 0.075, z + 0.09));
    scene.cuboid(
        cover,
        (0.035, 0.225),
        zs,
        mixed(roof, 0xff_ffff, 0.15),
        0.003,
    );
    for at in 0..3 {
        let x = wing.0 + 0.04 + f64::from(at) * 0.06;
        let panel = Glass.on(0x27_4a78);
        let zs = (z + 0.024, z + 0.032);
        scene.cuboid((x, x + 0.045), (-0.15, -0.06), zs, panel, 0.001);
    }
}
