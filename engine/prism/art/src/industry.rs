//! Workshops, warehouses and factories. They face south.

use std::f64::consts::PI;

use crate::blocks::{
    Block, CONTAINERS, Face, Look, Parapet, container, mirrored, parking_lines, pipe, plain_window,
    planter, roll_door, sign, stack, tank, trailer, trees,
};
use crate::cars::{Car, PAINTS};
use crate::color::Finish::{Brick, Glass, Matte, Metal, Satin, Siding};
use crate::color::{Paint, Rgb, shade};
use crate::scene::{Dye, Gable, Scene, Span, Spot, WHITE, WINDOW, Wall, gable_roof};
use crate::shops::{BRICKS, CREAM, SIGNS};
use crate::yard::{CONCRETE, cooler};

const YARD: Rgb = 0xa6_a298;
const ASPHALT: Rgb = 0x5a_5e63;
const STEEL: Rgb = 0xb9_c0c2;
const HALLS: [Rgb; 5] = [0xd9_dcd6, 0x9f_b9c4, 0xd8_c39a, 0xb7_c2ab, 0xc9_a08a];

fn ground(scene: &mut Scene, look: &Look, seed: usize) {
    scene.lawn(seed + look.form, 0.25);
    scene.paved((-0.46, 0.46), (-0.6, 0.44), YARD, Some(0.23));
}

fn parapet(wall: Paint) -> Parapet {
    Parapet {
        wall,
        cap: 0xdd_dad0,
        height: 0.02,
        deck: 0xb5_b2a8,
    }
}

/// Glass to the north above each step, as painters and weavers like it.
fn sawtooth(scene: &mut Scene, xs: Span, ys: Span, z: f64, count: usize, wall: Paint, roof: Rgb) {
    let rise = 0.085;
    for tooth in 0..count {
        let (from, to) = Block::bay(xs, count, tooth);
        let side = |y: f64| [Spot(from, y, z), Spot(to, y, z), Spot(from, y, z + rise)];
        let ends = [side(ys.0), side(ys.1)].concat();
        let faces = vec![
            vec![0, 1, 2],
            vec![5, 4, 3],
            vec![0, 3, 4, 1],
            vec![1, 4, 5, 2],
            vec![2, 5, 3, 0],
        ];
        scene.add(ends, faces, crate::scene::Skin::Plain(wall));
        let cover = [
            Spot(from - 0.006, ys.0 - 0.012, z + rise + 0.003),
            Spot(to, ys.0 - 0.012, z + 0.003),
            Spot(to, ys.1 + 0.012, z + 0.003),
            Spot(from - 0.006, ys.1 + 0.012, z + rise + 0.003),
        ];
        scene.slab(&cover, 0.008, Satin.on(roof));
        let pane = (ys.0 + 0.015, ys.1 - 0.015);
        let glass = (from - 0.004, from + 0.002);
        scene.cuboid(glass, pane, (z + 0.012, z + rise - 0.008), WINDOW, 0.0);
    }
}

/// A hall with ribs of sheet metal and a low gable.
fn metal_hall(scene: &mut Scene, xs: Span, ys: Span, high: f64, wall: Rgb, roof: Rgb) {
    scene.cuboid(xs, ys, (0.0, high), Satin.on(wall), 0.002);
    let block = Block {
        xs,
        ys,
        z: 0.0,
        floors: 1,
        floor: high,
    };
    for (side, (from, to)) in block.walls() {
        let count = ((to - from) / 0.025).round() as usize;
        for rib in 0..=count {
            let u = from + (to - from) * rib as f64 / count as f64;
            side.cuboid(
                scene,
                (u - 0.002, u + 0.002),
                (0.02, high),
                (0.0, 0.003),
                shade(wall, 0.87),
            );
        }
        side.cuboid(scene, (from, to), (0.0, 0.022), (0.0, 0.005), 0x8c_8a83u32);
    }
    let middle = f64::midpoint(ys.0, ys.1);
    let rise = 0.055;
    let (a, b) = (xs.0 - 0.012, xs.1 + 0.012);
    let gable = [
        Spot(xs.0, ys.0, high),
        Spot(xs.0, ys.1, high),
        Spot(xs.0, middle, high + rise),
        Spot(xs.1, ys.0, high),
        Spot(xs.1, ys.1, high),
        Spot(xs.1, middle, high + rise),
    ];
    let faces = vec![
        vec![0, 2, 1],
        vec![3, 4, 5],
        vec![0, 3, 5, 2],
        vec![1, 2, 5, 4],
        vec![0, 1, 4, 3],
    ];
    scene.add(
        gable.to_vec(),
        faces,
        crate::scene::Skin::Plain(Satin.on(wall)),
    );
    for (edge, way) in [(ys.0 - 0.016, 1.0), (ys.1 + 0.016, -1.0)] {
        let low = high - 0.004;
        let mut cover = [
            Spot(a, edge, low),
            Spot(b, edge, low),
            Spot(b, middle, high + rise + 0.003),
            Spot(a, middle, high + rise + 0.003),
        ];
        if way < 0.0 {
            cover.reverse();
        }
        scene.slab(&cover, 0.006, Satin.on(roof));
        let count = ((b - a) / 0.03).round() as usize;
        for seam in 0..=count {
            let x = a + (b - a) * seam as f64 / count as f64;
            let from = Spot(x, edge, low + 0.006);
            scene.rod(
                from,
                Spot(x, middle, high + rise + 0.009),
                0.0022,
                shade(roof, 0.9),
                4,
            );
        }
    }
}

fn van(scene: &mut Scene, (x, y): (f64, f64), turn: f64, color: Rgb) {
    let first = scene.parts.len();
    scene.cuboid(
        (-0.085, 0.045),
        (-0.034, 0.034),
        (0.018, 0.088),
        Satin.on(color),
        0.007,
    );
    scene.cuboid(
        (0.03, 0.085),
        (-0.032, 0.032),
        (0.018, 0.05),
        Satin.on(color),
        0.007,
    );
    scene.cuboid(
        (0.035, 0.066),
        (-0.029, 0.029),
        (0.045, 0.078),
        Glass.on(0x2f_4452),
        0.005,
    );
    for x in [-0.052, 0.054] {
        for y in [-0.033, 0.026] {
            let at = |y| Spot(x, y, 0.016);
            scene.rod(at(y), at(y + 0.007), 0.016, 0x26_2a2du32, 12);
        }
    }
    scene.place(first, Spot(x, y, 0.004), turn, 1.0);
}

fn pallets(scene: &mut Scene, (x, y): (f64, f64), high: usize, color: Rgb) {
    let (xs, ys) = ((x - 0.026, x + 0.026), (y - 0.026, y + 0.026));
    for at in 0..high {
        let z = at as f64 * 0.038;
        scene.cuboid(xs, ys, (z, z + 0.008), 0xb0_8a5cu32, 0.0);
        let load = ((xs.0 + 0.003, xs.1 - 0.003), (ys.0 + 0.003, ys.1 - 0.003));
        scene.cuboid(load.0, load.1, (z + 0.008, z + 0.036), color, 0.002);
    }
}

/// A brick hall with a saw-tooth roof.
pub fn workshop(scene: &mut Scene, style: usize) {
    let mut look = Look::new("workshop", style);
    let flip = look.flip();
    ground(scene, &look, 800);
    let brick = Brick.on(BRICKS[(style * 3 + 5) % 10]);
    let color = SIGNS[(style * 3 + 1) % 10];
    scene.dye(Dye::Main, brick);
    scene.dye(Dye::Third, color);
    let (xs, ys) = ((-0.38, 0.38), (-0.08, 0.32));
    scene.cuboid(xs, ys, (0.0, 0.17), brick, 0.002);
    sawtooth(scene, xs, ys, 0.17, 4, brick, 0x7d_868a);
    let front = Wall::Front(ys.0);
    roll_door(
        scene,
        front,
        mirrored((0.06, 0.2), flip),
        (0.0, 0.12),
        color,
    );
    front.door(scene, 0.28 * flip, 0.0, (0.055, 0.1), color, CREAM);
    for u in [-0.3, -0.18, -0.06] {
        front.window(scene, u * flip, 0.05, (0.09, 0.075), CREAM, None);
    }
    for (wall, count) in [
        (Wall::Right(xs.1), 3),
        (Wall::Left(xs.0), 3),
        (Wall::Back(ys.1), 6),
    ] {
        for at in 0..count {
            let u = (at as f64 + 0.5) * 0.125 - count as f64 * 0.0625;
            let u = if count == 3 { wall.along(u + 0.12) } else { u };
            wall.window(scene, u, 0.06, (0.075, 0.07), CREAM, None);
        }
    }
    sign(
        scene,
        front,
        mirrored((-0.3, -0.06), flip),
        (0.142, 0.03),
        color,
        6,
    );
    van(scene, (0.13 * flip, -0.24), PI / 2.0, 0xf1_efe8);
    pallets(scene, (-0.33 * flip, -0.17), 2, 0xc9_a06a);
    pallets(scene, (-0.25 * flip, -0.17), 1, 0x7f_9fb0);
    for at in 0..3 {
        let x = (-0.38 + f64::from(at) * 0.035) * flip;
        let at = |z| Spot(x, -0.3, z);
        scene.rod(
            at(0.0),
            at(0.045),
            0.015,
            Satin.on(SIGNS[(style + 2) % 10]),
            12,
        );
    }
    let first = scene.parts.len();
    stack(scene, (0.0, 0.0), 0.018, 0.36, brick.color, CREAM);
    scene.place(first, Spot(-0.33 * flip, 0.36, 0.0), 0.0, 1.0);
    let places = [
        (-0.44, -0.42),
        (0.43, -0.4),
        (0.3 * flip, 0.43),
        (0.02, 0.43),
    ];
    trees(scene, &mut look, &places, (0.28, 0.38));
}

/// Three doors for cars that need help.
pub fn repair(scene: &mut Scene, style: usize) {
    let mut look = Look::new("repair", style);
    let flip = look.flip();
    scene.lawn(810 + look.form, 0.1);
    scene.paved((-0.46, 0.46), (-0.6, 0.02), ASPHALT, None);
    let color = look.color(&[0xd2_452f, 0x2f_72a8, 0xe5_a52e, 0x3f_8a5c, 0xd9_622b]);
    let wall = Matte.on(look.color(&[0xf1_ede2, 0xe4_e6e2, 0xf0_e3c8, 0xdd_e2d6, 0xf4_efe6]));
    scene.dye(Dye::Main, wall);
    scene.dye(Dye::Third, color);
    let garage = Block {
        xs: mirrored((-0.42, 0.14), flip),
        ys: (0.0, 0.32),
        z: 0.0,
        floors: 1,
        floor: 0.185,
    };
    let office = Block {
        xs: mirrored((0.14, 0.4), flip),
        ys: (-0.03, 0.26),
        floor: 0.14,
        ..garage
    };
    for block in [garage, office] {
        scene.cuboid(block.xs, block.ys, (0.0, block.floor), wall, 0.002);
        block.roof(scene, parapet(wall));
        for (side, along) in block.walls() {
            let top = block.top();
            side.cuboid(
                scene,
                along,
                (top - 0.03, top + 0.02),
                (0.0, 0.008),
                Satin.on(color),
            );
            side.cuboid(scene, along, (top - 0.038, top - 0.03), (0.0, 0.009), WHITE);
        }
    }
    let front = Wall::Front(garage.ys.0);
    for bay in 0..3 {
        let (from, to) = Block::bay(garage.xs, 3, bay);
        let across = (from + 0.022, to - 0.022);
        if bay == 1 {
            // This one is open.
            front.cuboid(scene, across, (0.0, 0.128), (0.0, 0.003), 0x2b_2f33u32);
            let car = Car {
                is_tall: false,
                color: PAINTS[(look.form * 3 + 2) % 10],
                style: 2,
            };
            let x = f64::midpoint(from, to);
            car.park(scene, (x, -0.035), PI / 2.0, 0.62);
        } else {
            roll_door(scene, front, across, (0.0, 0.128), 0xdf_e2e0);
            for pane in 0..3 {
                let (a, b) = Block::bay(across, 3, pane);
                front.cuboid(
                    scene,
                    (a + 0.006, b - 0.006),
                    (0.07, 0.092),
                    (0.0, 0.01),
                    WINDOW,
                );
            }
        }
        let z = garage.top() - 0.026;
        let number = f64::midpoint(from, to);
        front.cuboid(
            scene,
            (number - 0.02, number + 0.02),
            (z, z + 0.03),
            (0.0, 0.012),
            WHITE,
        );
    }
    let wall = Wall::Front(office.ys.0);
    let (a, b) = office.xs;
    wall.cuboid(
        scene,
        (a + 0.02, b - 0.02),
        (0.02, 0.1),
        (0.0, 0.006),
        Glass.on(0x6d_9bb3),
    );
    wall.door(
        scene,
        f64::midpoint(a, b) + 0.06,
        0.0,
        (0.055, 0.1),
        color,
        WHITE,
    );
    for side in [
        Wall::Back(0.32),
        Wall::Left(garage.xs.0),
        Wall::Right(garage.xs.1),
    ] {
        for u in [-0.1, 0.0, 0.1] {
            let u = match side {
                Wall::Back(_) => u + 0.14 * flip,
                _ => side.along(u + 0.16),
            };
            side.window(scene, u, 0.09, (0.06, 0.045), WHITE, None);
        }
    }
    cooler(scene, (0.27 * flip, 0.12), office.top() + 0.004);
    // Tires, a sign on a pole and cars that wait.
    for (x, y, count) in [(0.4, -0.1, 4), (0.36, -0.085, 3), (0.44, -0.14, 2)] {
        for at in 0..count {
            let z = f64::from(at) * 0.014;
            let at = |up: f64| Spot(x * flip, y, z + up);
            scene.rod(at(0.0), at(0.012), 0.021, 0x2b_2e30u32, 14);
        }
    }
    let x = -0.41 * flip;
    scene.rod(
        Spot(x, -0.42, 0.0),
        Spot(x, -0.42, 0.24),
        0.007,
        0x6a_7074u32,
        8,
    );
    scene.cuboid(
        (x - 0.055, x + 0.055),
        (-0.43, -0.41),
        (0.2, 0.28),
        Satin.on(color),
        0.004,
    );
    scene.cuboid(
        (x - 0.04, x + 0.04),
        (-0.434, -0.406),
        (0.225, 0.255),
        WHITE,
        0.0,
    );
    parking_lines(scene, mirrored((-0.3, 0.44), flip), (-0.38, -0.2), 5);
    for (at, spot) in [-0.226, 0.07, 0.218].into_iter().enumerate() {
        let car = Car {
            is_tall: at == 1,
            color: PAINTS[(at * 4 + look.form * 5 + 1) % 10],
            style: at,
        };
        car.park(scene, (spot * flip, -0.29), PI / 2.0, 0.62);
    }
    let places = [(-0.35 * flip, 0.42), (0.02, 0.43), (0.33 * flip, 0.4)];
    trees(scene, &mut look, &places, (0.34, 0.46));
}

/// A metal hall with doors for trucks.
pub fn warehouse(scene: &mut Scene, style: usize) {
    let mut look = Look::new("warehouse", style);
    let flip = look.flip();
    ground(scene, &look, 820);
    let color = look.color(&[0x3f_6f8f, 0xb5_4f3c, 0x5a_7f5a, 0xc9_8a35, 0x6a_6f78]);
    scene.dye(Dye::Main, color);
    let (xs, ys) = ((-0.4, 0.4), (-0.06, 0.34));
    metal_hall(scene, xs, ys, 0.2, HALLS[style], color);
    let front = Wall::Front(ys.0);
    for (at, x) in [-0.26, -0.06, 0.14].into_iter().enumerate() {
        let across = mirrored((x - 0.065, x + 0.065), flip);
        roll_door(
            scene,
            front,
            across,
            (0.03, 0.14),
            if at == 1 { WHITE } else { color },
        );
        let deck = (across, (ys.0 - 0.03, ys.0));
        scene.cuboid(deck.0, deck.1, (0.0, 0.03), CONCRETE, 0.0);
        scene.cuboid(deck.0, (ys.0 - 0.05, ys.0), (0.15, 0.157), color, 0.0);
    }
    front.door(scene, 0.32 * flip, 0.0, (0.055, 0.1), color, WHITE);
    sign(
        scene,
        front,
        mirrored((-0.12, 0.12), flip),
        (0.166, 0.028),
        color,
        6,
    );
    trailer(
        scene,
        (-0.26 * flip, -0.24),
        -PI / 2.0,
        0xef_ede6,
        Some(color),
    );
    for (at, (x, y)) in [(0.26, -0.24), (0.33, -0.24), (0.26, -0.31), (0.4, -0.3)]
        .into_iter()
        .enumerate()
    {
        pallets(
            scene,
            (x * flip, y),
            1 + at % 2,
            CONTAINERS[(at + look.form) % 6],
        );
    }
    for (wall, _) in [(Wall::Right(xs.1), 0), (Wall::Left(xs.0), 0)] {
        for u in [0.02, 0.14, 0.26] {
            let u = wall.along(u);
            plain_window(scene, wall, u, 0.13, (0.07, 0.035), WHITE);
        }
    }
    let places = [(-0.42, -0.44), (0.44, -0.43), (-0.2, 0.44), (0.24, 0.43)];
    trees(scene, &mut look, &places, (0.26, 0.36));
}

/// A long hall full of doors, with trailers in front of them.
pub fn distribution(scene: &mut Scene, style: usize) {
    let mut look = Look::new("distribution", style);
    let flip = look.flip();
    scene.lawn(830 + look.form, 0.1);
    scene.paved((-0.6, 0.6), (-0.6, 0.0), ASPHALT, None);
    let wall = Satin.on(look.color(&[0xf0_f0ea, 0xdd_e4e6, 0xef_e6d2, 0xe2_e6dc, 0xf2_ece4]));
    let color = look.color(&[0xe0_782c, 0x2f_72a8, 0x4d_8f52, 0xc8_412f, 0x5b_5a9a]);
    scene.dye(Dye::Main, wall);
    scene.dye(Dye::Third, color);
    let hall = Block {
        xs: (-0.45, 0.45),
        ys: (-0.02, 0.4),
        z: 0.0,
        floors: 1,
        floor: 0.27,
    };
    scene.cuboid(hall.xs, hall.ys, (0.0, 0.27), wall, 0.002);
    hall.roof(scene, parapet(wall));
    for (side, along) in hall.walls() {
        side.cuboid(scene, along, (0.205, 0.245), (0.0, 0.005), color);
        side.cuboid(scene, along, (0.0, 0.03), (0.0, 0.005), 0x8c_8a83u32);
        let count = ((along.1 - along.0) / 0.1).round() as usize;
        for seam in 1..count {
            let u = along.0 + (along.1 - along.0) * seam as f64 / count as f64;
            side.cuboid(
                scene,
                (u - 0.0015, u + 0.0015),
                (0.03, 0.27),
                (0.0, 0.002),
                shade(wall.color, 0.85),
            );
        }
    }
    let front = Wall::Front(hall.ys.0);
    for dock in 0..6 {
        let (from, to) = Block::bay(mirrored((-0.44, 0.2), flip), 6, dock);
        let across = (from + 0.014, to - 0.014);
        roll_door(scene, front, across, (0.035, 0.13), 0xe9_ebe8);
        front.cuboid(scene, across, (0.134, 0.146), (0.0, 0.03), 0x33_383cu32);
        for u in [across.0 - 0.004, across.1 + 0.004] {
            front.cuboid(
                scene,
                (u - 0.004, u + 0.004),
                (0.02, 0.146),
                (0.0, 0.03),
                0x33_383cu32,
            );
        }
        if (dock + look.form) % 3 != 1 {
            let x = f64::midpoint(from, to);
            let cab = (dock % 2 == 0).then_some(color);
            let load = if dock % 2 == 0 { 0xf2_f1ec } else { color };
            trailer(scene, (x, -0.165), -PI / 2.0, load, cab);
        }
    }
    // Offices behind glass at the corner.
    let office = Block {
        xs: mirrored((0.24, 0.47), flip),
        ys: (-0.07, 0.14),
        z: 0.0,
        floors: 2,
        floor: 0.125,
    };
    let face = Face::Bands {
        band: Paint::from(WHITE),
        glass: Glass.on(0x5d_94b3),
    };
    office.build(scene, face);
    office.roof(scene, parapet(Paint::from(color)));
    let x = 0.355 * flip;
    Wall::Front(-0.07).door(scene, x, 0.0, (0.06, 0.1), 0x2f_3a42, WHITE);
    sign(
        scene,
        Wall::Front(-0.07),
        (x - 0.09, x + 0.09),
        (0.262, 0.04),
        color,
        5,
    );
    for at in 0..5 {
        let x = -0.36 + f64::from(at) * 0.16;
        let light = ((x - 0.045, x + 0.045), (0.24, 0.31));
        scene.cuboid(light.0, light.1, (0.27, 0.284), Glass.on(0x9f_c6cf), 0.003);
        if at % 2 == 1 {
            cooler(scene, (x, 0.12), 0.274);
        }
    }
    parking_lines(scene, mirrored((0.24, 0.46), flip), (-0.34, -0.18), 2);
    let car = Car {
        is_tall: false,
        color: PAINTS[(look.form * 4 + 3) % 10],
        style: 1,
    };
    car.park(scene, (0.295 * flip, -0.26), PI / 2.0, 0.6);
    trees(
        scene,
        &mut look,
        &[(-0.44, -0.46), (0.44, -0.46)],
        (0.22, 0.28),
    );
}

/// Containers below a crane that rolls over them.
pub fn logistics(scene: &mut Scene, style: usize) {
    let mut look = Look::new("logistics", style);
    let flip = look.flip();
    scene.paved((-0.6, 0.6), (-0.6, 0.6), 0x8b_8d8a, Some(0.2));
    let color = look.color(&[0xe0_a32c, 0xc8_412f, 0x2f_72a8, 0x3f_8a5c, 0xd9_622b]);
    scene.dye(Dye::Third, color);
    for row in 0..3 {
        for column in 0..3 {
            let x = (-0.33 + f64::from(column) * 0.165) * flip;
            let y = 0.31 - f64::from(row) * 0.13;
            let high = 1 + look.chance.below(3);
            for level in 0..high {
                let paint = CONTAINERS[look.chance.below(6)];
                container(scene, (x, y), level as f64 * 0.067, paint);
            }
        }
    }
    let paint = Satin.on(color);
    let xs = [-0.42 * flip, 0.09 * flip];
    for x in xs {
        for y in [-0.05, 0.4] {
            let at = |z| Spot(x, y, z);
            scene.rod(at(0.012), at(0.4), 0.011, paint, 8);
            let foot = ((x - 0.025, x + 0.025), (y - 0.035, y + 0.035));
            scene.cuboid(foot.0, foot.1, (0.0, 0.026), 0x3a_4045u32, 0.003);
        }
        scene.cuboid(
            (x - 0.011, x + 0.011),
            (-0.07, 0.42),
            (0.39, 0.415),
            paint,
            0.0,
        );
        scene.flat(
            (x - 0.006, x + 0.006),
            (-0.44, 0.6),
            (0.0, 0.007),
            0x5c_6063u32,
        );
        scene.rod(Spot(x, -0.05, 0.05), Spot(x, 0.4, 0.38), 0.006, paint, 6);
    }
    let wide = (xs[0].min(xs[1]) - 0.05, xs[0].max(xs[1]) + 0.05);
    for y in [0.14, 0.22] {
        scene.cuboid(wide, (y - 0.012, y + 0.012), (0.415, 0.445), paint, 0.002);
    }
    let x = -0.2 * flip;
    scene.cuboid(
        (x - 0.04, x + 0.04),
        (0.12, 0.24),
        (0.445, 0.485),
        0x40_474cu32,
        0.003,
    );
    for y in [0.15, 0.21] {
        scene.rod(Spot(x, y, 0.3), Spot(x, y, 0.42), 0.002, 0x2b_2e30u32, 4);
    }
    container(scene, (x, 0.18), 0.235, CONTAINERS[(look.form * 2 + 1) % 6]);
    // The office is made of containers too.
    let office = Block {
        xs: mirrored((0.2, 0.45), flip),
        ys: (0.06, 0.36),
        z: 0.0,
        floors: 3,
        floor: 0.115,
    };
    let face = Face::Bands {
        band: Matte.on(HALLS[(style + 1) % 5]),
        glass: Glass.on(0x5d_94b3),
    };
    office.build(scene, face);
    office.roof(scene, parapet(Paint::from(color)));
    let x = 0.325 * flip;
    cooler(scene, (x, 0.22), office.top() + 0.004);
    Wall::Front(0.06).door(scene, x, 0.0, (0.06, 0.1), color, WHITE);
    sign(
        scene,
        Wall::Front(0.06),
        (x - 0.1, x + 0.1),
        (0.35, 0.04),
        color,
        6,
    );
    trailer(
        scene,
        (-0.12 * flip, -0.2),
        0.0,
        CONTAINERS[style],
        Some(0xf1_efe8),
    );
    trailer(
        scene,
        (0.24 * flip, -0.32),
        PI,
        CONTAINERS[(style + 3) % 6],
        Some(color),
    );
    van(scene, (0.35 * flip, -0.08), 0.0, 0xf1_efe8);
    planter(scene, (-0.42, -0.14), (-0.45, -0.41), 0.0, &mut look);
    planter(scene, (0.14, 0.42), (-0.45, -0.41), 0.0, &mut look);
}

/// Brick halls with a chimney and tanks.
pub fn factory(scene: &mut Scene, style: usize) {
    let mut look = Look::new("factory", style);
    let flip = look.flip();
    ground(scene, &look, 850);
    let brick = Brick.on(BRICKS[(style * 3 + 1) % 10]);
    let color = SIGNS[(style * 2 + 3) % 10];
    scene.dye(Dye::Main, brick);
    scene.dye(Dye::Third, color);
    let hall = (mirrored((-0.44, 0.16), flip), (-0.04, 0.36));
    scene.cuboid(hall.0, hall.1, (0.0, 0.24), brick, 0.002);
    sawtooth(scene, hall.0, hall.1, 0.24, 4, brick, 0x6f_7b80);
    let tower = Block {
        xs: mirrored((0.16, 0.42), flip),
        ys: (-0.1, 0.2),
        z: 0.0,
        floors: 4,
        floor: 0.125,
    };
    let face = Face::Windows {
        wall: brick,
        trim: CREAM,
        step: 0.095,
        size: (0.062, 0.078),
    };
    tower.build(scene, face);
    let look_of_roof = parapet(brick);
    tower.roof(scene, look_of_roof);
    for (wall, along) in tower.walls() {
        let top = tower.top();
        wall.cuboid(
            scene,
            along,
            (top - 0.005, top + 0.014),
            (0.0, 0.014),
            CREAM,
        );
        wall.cuboid(scene, along, (0.118, 0.13), (0.0, 0.01), CREAM);
    }
    let front = Wall::Front(hall.1.0);
    for bay in 0..4 {
        let (from, to) = Block::bay(hall.0, 4, bay);
        let middle = f64::midpoint(from, to);
        if bay == 1 {
            roll_door(scene, front, (from + 0.02, to - 0.02), (0.0, 0.14), color);
        } else {
            front.window(scene, middle, 0.06, (0.1, 0.11), CREAM, None);
        }
        Wall::Back(hall.1.1).window(scene, -middle, 0.06, (0.1, 0.11), CREAM, None);
        let post = (from - 0.01, from + 0.01);
        front.cuboid(scene, post, (0.0, 0.24), (0.0, 0.012), brick);
    }
    let side = if flip > 0.0 {
        Wall::Left(-0.44)
    } else {
        Wall::Right(0.44)
    };
    for u in [0.03, 0.16, 0.29] {
        side.window(scene, side.along(u), 0.06, (0.08, 0.11), CREAM, None);
    }
    stack(scene, (0.35 * flip, 0.33), 0.034, 0.92, brick.color, CREAM);
    tank(scene, (0.21 * flip, 0.33), 0.058, (0.0, 0.24), STEEL);
    let z = tower.top();
    let legs = [
        (-0.035, -0.035),
        (0.035, -0.035),
        (0.035, 0.035),
        (-0.035, 0.035),
    ];
    let (x, y) = (0.29 * flip, 0.06);
    for (dx, dy) in legs {
        scene.rod(
            Spot(x + dx, y + dy, z),
            Spot(x + dx, y + dy, z + 0.07),
            0.004,
            0x55_5d62u32,
            6,
        );
    }
    tank(scene, (x, y), 0.052, (z + 0.07, z + 0.15), color);
    let across = mirrored((0.18, 0.4), flip);
    sign(
        scene,
        Wall::Front(tower.ys.0),
        across,
        (0.4, 0.045),
        color,
        6,
    );
    Wall::Front(tower.ys.0).door(scene, 0.29 * flip, 0.0, (0.06, 0.1), color, CREAM);
    pipe(
        scene,
        &[
            (0.21 * flip, 0.33, 0.2),
            (0.21 * flip, 0.24, 0.2),
            (0.21 * flip, 0.18, 0.2),
        ],
        0.01,
        STEEL,
    );
    trailer(scene, (-0.2 * flip, -0.25), 0.0, color, Some(0xf1_efe8));
    pallets(scene, (-0.4 * flip, -0.12), 2, 0xc9_a06a);
    trees(
        scene,
        &mut look,
        &[(-0.44, -0.44), (0.44, -0.44), (0.12, -0.45)],
        (0.26, 0.34),
    );
}

/// A power-hungry plant with two chimneys and silos.
pub fn plant(scene: &mut Scene, style: usize) {
    let mut look = Look::new("plant", style);
    let flip = look.flip();
    ground(scene, &look, 860);
    let color = look.color(&[0x3f_6f8f, 0xb5_4f3c, 0x5a_7f5a, 0xc9_8a35, 0x6b_5a86]);
    let wall = HALLS[(style + 1) % 5];
    scene.dye(Dye::Main, wall);
    scene.dye(Dye::Third, color);
    let halls = [
        (mirrored((-0.44, 0.1), flip), (-0.08, 0.2), 0.36),
        (mirrored((-0.44, -0.06), flip), (0.2, 0.42), 0.5),
    ];
    for (xs, ys, high) in halls {
        metal_hall(scene, xs, ys, high, wall, color);
        let block = Block {
            xs,
            ys,
            z: 0.0,
            floors: 1,
            floor: high,
        };
        for (side, along) in block.walls() {
            let zs = (high * 0.62, high * 0.78);
            side.cuboid(
                scene,
                (along.0 + 0.02, along.1 - 0.02),
                zs,
                (0.0, 0.006),
                WINDOW,
            );
            side.cuboid(
                scene,
                along,
                (high * 0.84, high * 0.92),
                (0.0, 0.006),
                color,
            );
        }
    }
    let front = Wall::Front(-0.08);
    roll_door(
        scene,
        front,
        mirrored((-0.36, -0.2), flip),
        (0.0, 0.16),
        color,
    );
    front.door(scene, -0.06 * flip, 0.0, (0.055, 0.1), color, WHITE);
    for (x, y) in [(0.06, 0.33), (0.18, 0.36)] {
        stack(scene, (x * flip, y), 0.036, 1.32, 0xe4_e0d6, 0xcb_4a38);
    }
    for (at, y) in [-0.02, 0.12, 0.26].into_iter().enumerate() {
        tank(
            scene,
            (0.35 * flip, y),
            0.062,
            (0.05, 0.44 - 0.03 * at as f64),
            0xe6_e5de,
        );
        for (dx, dy) in [(-0.04, -0.04), (0.04, -0.04), (0.04, 0.04), (-0.04, 0.04)] {
            let at = |z| Spot(0.35 * flip + dx, y + dy, z);
            scene.rod(at(0.0), at(0.06), 0.006, 0x55_5d62u32, 6);
        }
    }
    // A bridge between the silos, and a belt down to the hall.
    let bridge = ((0.35 * flip - 0.018, 0.35 * flip + 0.018), (-0.06, 0.3));
    scene.cuboid(bridge.0, bridge.1, (0.47, 0.5), color, 0.002);
    let belt =
        [(0.35 * flip, 0.02, 0.485), (0.04 * flip, 0.02, 0.4)].map(|(x, y, z)| Spot(x, y, z));
    scene.rod(belt[0], belt[1], 0.02, Satin.on(shade(color, 0.85)), 8);
    pipe(
        scene,
        &[
            (0.12 * flip, -0.03, 0.0),
            (0.12 * flip, -0.03, 0.3),
            (0.12 * flip, 0.28, 0.3),
            (0.12 * flip, 0.34, 0.3),
        ],
        0.014,
        STEEL,
    );
    trailer(scene, (0.02 * flip, -0.27), 0.0, 0xe6_e5de, Some(color));
    pallets(scene, (0.36 * flip, -0.2), 2, CONTAINERS[style]);
    pallets(scene, (0.29 * flip, -0.18), 1, CONTAINERS[style + 1]);
    trees(
        scene,
        &mut look,
        &[(-0.44, -0.44), (0.44, -0.43)],
        (0.28, 0.34),
    );
}

/// Columns, tanks and pipes.
pub fn processing(scene: &mut Scene, style: usize) {
    let mut look = Look::new("processing", style);
    let flip = look.flip();
    ground(scene, &look, 870);
    let color = look.color(&[0xe0_a32c, 0x3f_8a9a, 0xc8_5a35, 0x5a_8f52, 0x8a_5a86]);
    let body = look.color(&[0xe9_e8e1, 0xd5_dcdd, 0xec_e0ca, 0xdd_e2d6, 0xe2_dadf]);
    scene.dye(Dye::Main, body);
    scene.dye(Dye::Third, color);
    for (at, (x, y)) in [(-0.33, 0.28), (-0.15, 0.3), (-0.34, 0.1)]
        .into_iter()
        .enumerate()
    {
        tank(
            scene,
            (x * flip, y),
            0.082,
            (0.0, 0.18 + 0.05 * at as f64),
            body,
        );
        let ring = |z: f64| Spot(x * flip, y, z);
        scene.rod(ring(0.1), ring(0.122), 0.084, Satin.on(color), 24);
    }
    // Columns with platforms.
    for (x, y, radius, top) in [
        (0.1, 0.28, 0.034, 1.15),
        (0.22, 0.3, 0.028, 0.92),
        (0.33, 0.27, 0.038, 0.72),
    ] {
        let x = x * flip;
        let at = |z| Spot(x, y, z);
        scene.rod(at(0.0), at(top), radius, Metal.on(0xcf_d5d6), 20);
        scene.cone(
            at(top),
            at(top + 0.03),
            (radius, radius * 0.3),
            Metal.on(0xcf_d5d6),
            20,
        );
        let mut z = 0.16;
        while z < top {
            scene.rod(at(z), at(z + 0.007), radius + 0.024, 0x4d_565bu32, 16);
            scene.rod(at(z + 0.032), at(z + 0.035), radius + 0.024, color, 16);
            for post in 0..8 {
                let (sine, cosine) = (f64::from(post) * PI / 4.0).sin_cos();
                let at = |z| {
                    Spot(
                        x + cosine * (radius + 0.023),
                        y + sine * (radius + 0.023),
                        z,
                    )
                };
                scene.rod(at(z), at(z + 0.034), 0.0018, color, 4);
            }
            z += 0.19;
        }
    }
    // A rack that carries pipes through the plant.
    for x in [-0.4, -0.2, 0.0, 0.2, 0.4] {
        for y in [-0.03, 0.05] {
            scene.rod(Spot(x, y, 0.0), Spot(x, y, 0.24), 0.007, 0x5c_656au32, 6);
        }
        for z in [0.15, 0.24] {
            scene.cuboid(
                (x - 0.006, x + 0.006),
                (-0.04, 0.06),
                (z - 0.01, z),
                0x5c_656au32,
                0.0,
            );
        }
    }
    let colors = [0xd8_dcdc, color, 0x7f_a9b8, 0xd8_dcdc, 0xb5_8a5a];
    for (at, paint) in colors.into_iter().enumerate() {
        let y = -0.025 + 0.018 * at as f64;
        for z in [0.158, 0.25] {
            scene.rod(
                Spot(-0.44, y, z),
                Spot(0.44, y, z),
                0.0068,
                Metal.on(paint),
                8,
            );
        }
    }
    for (x, y, z) in [(0.1, 0.24, 0.4), (0.22, 0.27, 0.55), (0.33, 0.23, 0.3)] {
        pipe(
            scene,
            &[
                (x * flip, y, z),
                (x * flip, 0.1, z),
                (x * flip, 0.1, 0.25),
                (x * flip, 0.04, 0.25),
            ],
            0.009,
            STEEL,
        );
    }
    pipe(
        scene,
        &[
            (-0.33 * flip, 0.2, 0.08),
            (-0.24 * flip, 0.2, 0.08),
            (-0.24 * flip, 0.03, 0.08),
            (-0.24 * flip, 0.03, 0.16),
        ],
        0.01,
        color,
    );
    stack(scene, (0.42 * flip, 0.4), 0.02, 1.25, 0xe4_e0d6, 0xcb_4a38);
    // The control room.
    let office = Block {
        xs: mirrored((-0.42, -0.12), flip),
        ys: (-0.32, -0.12),
        z: 0.0,
        floors: 2,
        floor: 0.115,
    };
    let face = Face::Bands {
        band: Paint::from(WHITE),
        glass: Glass.on(0x5d_94b3),
    };
    office.build(scene, face);
    office.roof(scene, parapet(Paint::from(color)));
    cooler(scene, (-0.27 * flip, -0.2), office.top() + 0.004);
    Wall::Front(-0.32).door(scene, -0.27 * flip, 0.0, (0.055, 0.095), color, WHITE);
    // Round tanks for gas.
    for x in [0.1, 0.24] {
        let at = |x: f64| Spot(x * flip, -0.17, 0.07);
        scene.rod(at(x - 0.055), at(x + 0.055), 0.045, Satin.on(body), 18);
        for x in [x - 0.04, x + 0.04] {
            let xs = (x * flip - 0.008, x * flip + 0.008);
            scene.cuboid(xs, (-0.205, -0.135), (0.0, 0.04), CONCRETE, 0.0);
        }
    }
    van(scene, (0.3 * flip, -0.33), 0.0, color);
    trees(
        scene,
        &mut look,
        &[(-0.44, -0.45), (0.44, -0.44)],
        (0.26, 0.32),
    );
}

/// Long halls that pass their work on through a bridge.
pub fn manufacturing(scene: &mut Scene, style: usize) {
    let mut look = Look::new("manufacturing", style);
    let flip = look.flip();
    ground(scene, &look, 880);
    let color = look.color(&[0x2f_72a8, 0xd2_552f, 0x3f_8a5c, 0xe0_a32c, 0x5b_5a9a]);
    let wall = look.color(&[0xf0_efe8, 0xe0_e4e4, 0xee_e5d3, 0xe2_e6dc, 0xec_e6ea]);
    scene.dye(Dye::Main, wall);
    scene.dye(Dye::Third, color);
    let halls = [
        ((-0.45, 0.45), (0.16, 0.42), 0.38),
        (mirrored((-0.45, 0.17), flip), (-0.14, 0.08), 0.28),
    ];
    for (xs, ys, high) in halls {
        let block = Block {
            xs,
            ys,
            z: 0.0,
            floors: 1,
            floor: high,
        };
        scene.cuboid(xs, ys, (0.0, high), Satin.on(wall), 0.002);
        block.roof(scene, parapet(Paint::from(wall)));
        for (side, along) in block.walls() {
            let (from, to) = along;
            side.cuboid(
                scene,
                along,
                (high - 0.05, high + 0.02),
                (0.0, 0.006),
                Satin.on(color),
            );
            let count = ((to - from) / 0.09).round() as usize;
            for bay in 0..count {
                let (a, b) = Block::bay(along, count, bay);
                let zs = (high * 0.42, high * 0.68);
                side.cuboid(scene, (a + 0.008, b - 0.008), zs, (0.0, 0.005), WINDOW);
                side.cuboid(
                    scene,
                    (a - 0.004, a + 0.004),
                    (0.0, high),
                    (0.0, 0.007),
                    shade(wall, 0.86),
                );
            }
            side.cuboid(scene, along, (0.0, 0.035), (0.0, 0.007), 0x8c_8a83u32);
        }
        // Skylights along the middle, with vents between them.
        let y = f64::midpoint(ys.0, ys.1);
        let count = ((xs.1 - xs.0) / 0.15) as usize;
        for at in 0..count {
            let (a, b) = Block::bay(xs, count, at);
            let light = ((a + 0.02, b - 0.02), (y - 0.035, y + 0.035));
            scene.cuboid(
                light.0,
                light.1,
                (high, high + 0.03),
                Glass.on(0x9f_c6cf),
                0.004,
            );
            let vent = |z| Spot(a + 0.004, y + 0.06, z);
            scene.rod(vent(high), vent(high + 0.05), 0.014, Metal.on(STEEL), 12);
            scene.cone(
                vent(high + 0.05),
                vent(high + 0.066),
                (0.022, 0.006),
                Metal.on(STEEL),
                12,
            );
        }
    }
    let bridge = mirrored((-0.12, -0.02), flip);
    scene.cuboid(bridge, (0.06, 0.18), (0.17, 0.25), Satin.on(color), 0.003);
    let front = Wall::Front(-0.14);
    roll_door(
        scene,
        front,
        mirrored((-0.4, -0.26), flip),
        (0.0, 0.115),
        color,
    );
    front.door(scene, 0.1 * flip, 0.0, (0.055, 0.1), color, WHITE);
    let across = mirrored((-0.2, 0.06), flip);
    sign(scene, front, across, (0.206, 0.06), color, 6);
    stack(scene, (0.32 * flip, 0.07), 0.03, 1.15, 0xe4_e0d6, color);
    tank(scene, (0.24 * flip, -0.06), 0.048, (0.0, 0.3), STEEL);
    tank(scene, (0.36 * flip, -0.06), 0.048, (0.0, 0.3), STEEL);
    pipe(
        scene,
        &[
            (0.24 * flip, -0.06, 0.32),
            (0.24 * flip, 0.12, 0.32),
            (0.24 * flip, 0.18, 0.32),
        ],
        0.012,
        STEEL,
    );
    trailer(scene, (-0.3 * flip, -0.31), 0.0, wall, Some(color));
    trailer(scene, (0.18 * flip, -0.27), PI, color, Some(0xf1_efe8));
    trees(
        scene,
        &mut look,
        &[(-0.44, -0.46), (0.44, -0.44)],
        (0.26, 0.32),
    );
    let gable = Gable {
        color,
        wall: Siding.on(wall),
        is_deep: true,
        over: 0.01,
    };
    // The hut at the gate.
    let (xs, ys) = (mirrored((0.36, 0.44), flip), (-0.35, -0.27));
    scene.cuboid(xs, ys, (0.0, 0.075), Siding.on(wall), 0.0);
    gable_roof(scene, xs, ys, (0.075, 0.03), gable, &mut look.chance);
}
