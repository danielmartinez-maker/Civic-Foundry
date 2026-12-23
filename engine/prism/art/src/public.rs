//! Buildings that serve the city, and its utilities. They face south.

use std::f64::consts::{PI, TAU};

use crate::blocks::{
    Block, Face, Look, Parapet, container, mirrored, parking_lines, pipe, planter, roll_door,
    roof_machines, sign, stack, tank, trees,
};
use crate::cars::{Car, PAINTS};
use crate::color::Finish::{Brick, Glass, Glow, Matte, Metal, Satin, Water};
use crate::color::{Paint, Rgb, shade};
use crate::scene::{Dye, Scene, Span, Spot, WHITE, WINDOW, Wall};
use crate::shops::CREAM;
use crate::yard::{CONCRETE, PAVER, cooler, fence};

const ASPHALT: Rgb = 0x5a_5e63;
const DECK: Rgb = 0xbd_b8ac;
const DARK: Rgb = 0x26_2a2d;

fn parapet(wall: Paint, cap: Rgb) -> Parapet {
    Parapet {
        wall,
        cap,
        height: 0.022,
        deck: DECK,
    }
}

fn flag(scene: &mut Scene, (x, y): (f64, f64), high: f64, color: Rgb) {
    let at = |z| Spot(x, y, z);
    scene.rod(at(0.0), at(high), 0.004, WHITE, 8);
    scene.rod(at(high), at(high + 0.008), 0.007, Metal.on(0xe6_c766), 8);
    for wave in 0..4 {
        let from = f64::from(wave) * 0.022;
        let bend = [0.0, 0.006, 0.0, -0.005][wave as usize];
        let xs = (x + 0.004 + from, x + 0.026 + from);
        let ys = (y - 0.002 + bend, y + 0.002 + bend);
        scene.cuboid(xs, ys, (high - 0.058, high - 0.006), color, 0.0);
    }
}

/// A truck or bus with windows along its sides. `turn` 0 points east.
fn coach(
    scene: &mut Scene,
    (x, y): (f64, f64),
    turn: f64,
    length: f64,
    (color, stripe): (Rgb, Rgb),
) {
    let first = scene.parts.len();
    let half = length / 2.0;
    scene.cuboid(
        (-half, half),
        (-0.034, 0.034),
        (0.018, 0.1),
        Satin.on(color),
        0.006,
    );
    let glass = Glass.on(0x2f_4452);
    scene.cuboid(
        (-half + 0.015, half - 0.012),
        (-0.0352, 0.0352),
        (0.06, 0.086),
        glass,
        0.0,
    );
    scene.cuboid(
        (half - 0.01, half + 0.001),
        (-0.029, 0.029),
        (0.05, 0.088),
        glass,
        0.0,
    );
    scene.cuboid(
        (-half + 0.004, half - 0.004),
        (-0.0355, 0.0355),
        (0.038, 0.048),
        stripe,
        0.0,
    );
    scene.cuboid(
        (-half * 0.5, half * 0.3),
        (-0.018, 0.018),
        (0.1, 0.108),
        WHITE,
        0.002,
    );
    for x in [-half * 0.62, half * 0.66] {
        for y in [-0.035, 0.027] {
            let at = |y| Spot(x, y, 0.017);
            scene.rod(at(y), at(y + 0.008), 0.017, DARK, 12);
        }
    }
    scene.stretch(first, [1.25, 1.5, 1.35]);
    scene.place(first, Spot(x, y, 0.004), turn, 1.0);
    scene.keep(first);
}

/// A sign that is seen from afar: a cross in the color of the place.
fn cross(scene: &mut Scene, wall: Wall, (u, z): (f64, f64), size: f64, color: Rgb) {
    let across = |by: f64| (u - by, u + by);
    let up = |by: f64| (z - by, z + by);
    wall.cuboid(scene, across(size), up(size), (0.0, 0.01), Satin.on(color));
    wall.cuboid(
        scene,
        across(size * 0.66),
        up(size * 0.2),
        (0.0, 0.014),
        WHITE,
    );
    wall.cuboid(
        scene,
        across(size * 0.2),
        up(size * 0.66),
        (0.0, 0.014),
        WHITE,
    );
}

fn parked(scene: &mut Scene, look: &Look, xs: Span, y: f64, count: usize) {
    let (from, to) = xs;
    parking_lines(scene, xs, (y - 0.08, y + 0.08), count);
    for spot in 0..count {
        if (spot + look.form) % 3 == 1 {
            continue;
        }
        let (a, b) = Block::bay((from, to), count, spot);
        let car = Car {
            is_tall: spot % 2 == 1,
            color: PAINTS[(spot * 3 + look.form * 2) % 10],
            style: spot,
        };
        car.park(scene, (f64::midpoint(a, b), y), PI / 2.0);
    }
}

pub fn fire_station(scene: &mut Scene, style: usize) {
    let mut look = Look::new("fire", style);
    let flip = look.flip();
    scene.lawn(900 + look.form, 0.0);
    let brick = Brick.on(look.color(&[0xb0_4a38, 0xa8_5a42]));
    scene.dye(Dye::Main, brick);
    let red = 0xc8_352a;
    let garage = Block {
        xs: mirrored((-0.44, 0.16), flip),
        ys: (-0.12, 0.26),
        z: 0.0,
        floors: 1,
        floor: 0.24,
    };
    scene.paved(
        (garage.xs.0 - 0.02, garage.xs.1 + 0.02),
        (-0.6, -0.12),
        CONCRETE,
        Some(0.15),
    );
    scene.cuboid(garage.xs, garage.ys, (0.0, 0.24), brick, 0.002);
    garage.roof(scene, parapet(brick, CREAM));
    let front = Wall::Front(-0.12);
    for bay in 0..3 {
        let (from, to) = Block::bay(garage.xs, 3, bay);
        let across = (from + 0.025, to - 0.025);
        front.cuboid(
            scene,
            (from + 0.012, to - 0.012),
            (0.0, 0.185),
            (0.0, 0.006),
            CREAM,
        );
        roll_door(scene, front, across, (0.0, 0.17), red);
        for pane in 0..3 {
            let (a, b) = Block::bay(across, 3, pane);
            front.cuboid(
                scene,
                (a + 0.005, b - 0.005),
                (0.095, 0.125),
                (0.0, 0.011),
                WINDOW,
            );
        }
    }
    let house = Block {
        xs: mirrored((0.16, 0.43), flip),
        ys: (-0.09, 0.26),
        z: 0.0,
        floors: 2,
        floor: 0.14,
    };
    let face = Face::Windows {
        wall: brick,
        trim: CREAM,
        step: 0.09,
        size: (0.052, 0.075),
    };
    house.build(scene, face);
    house.roof(scene, parapet(brick, CREAM));
    let x = 0.3 * flip;
    Wall::Front(-0.09).door(scene, x, 0.0, (0.06, 0.11), red, CREAM);
    // The tower where hoses dry.
    let tower = Block {
        xs: mirrored((0.05, 0.18), flip),
        ys: (0.12, 0.25),
        z: 0.0,
        floors: 1,
        floor: 0.62,
    };
    scene.cuboid(tower.xs, tower.ys, (0.0, 0.62), brick, 0.002);
    for (wall, along) in tower.walls() {
        let middle = f64::midpoint(along.0, along.1);
        let across = (middle - 0.028, middle + 0.028);
        wall.cuboid(scene, across, (0.48, 0.58), (0.0, 0.006), CREAM);
        wall.cuboid(
            scene,
            (across.0 + 0.007, across.1 - 0.007),
            (0.49, 0.57),
            (0.0, 0.008),
            WINDOW,
        );
        wall.cuboid(scene, along, (0.44, 0.452), (0.0, 0.01), CREAM);
    }
    let lid = ((tower.xs.0 - 0.02, tower.xs.1 + 0.02), (0.1, 0.27));
    scene.cuboid(lid.0, lid.1, (0.62, 0.64), red, 0.003);
    let across = mirrored((-0.3, 0.02), flip);
    sign(scene, front, across, (0.2, 0.034), red, 8);
    cooler(scene, (-0.25 * flip, 0.1), 0.244);
    roof_machines(scene, (0.32 * flip, 0.12), house.top() + 0.004, brick);
    // An engine with its ladder in front of the first door.
    let x = -0.34 * flip;
    let first = scene.parts.len();
    coach(scene, (x, -0.3), -PI / 2.0, 0.23, (red, WHITE));
    for side in [-0.012, 0.012] {
        let at = |y| Spot(x + side, y, 0.156);
        scene.rod(at(-0.22), at(-0.39), 0.003, 0xd8_dcdcu32, 6);
    }
    for step in 0..7 {
        let y = -0.23 - f64::from(step) * 0.024;
        scene.rod(
            Spot(x - 0.012, y, 0.156),
            Spot(x + 0.012, y, 0.156),
            0.002,
            0xd8_dcdcu32,
            5,
        );
    }
    scene.keep(first);
    scene.cuboid(
        (x - 0.024, x + 0.024),
        (-0.4, -0.39),
        (0.104, 0.114),
        Glow.on(0x4a_90ff),
        0.002,
    );
    flag(scene, (0.4 * flip, -0.36), 0.36, red);
    planter(
        scene,
        mirrored((0.2, 0.38), flip),
        (-0.18, -0.145),
        0.0,
        &mut look,
    );
    trees(
        scene,
        &mut look,
        &[(0.3 * flip, -0.4), (-0.3, 0.39), (0.0, 0.41), (0.32, 0.4)],
        (0.28, 0.38),
    );
}

pub fn police_station(scene: &mut Scene, style: usize) {
    let mut look = Look::new("police", style);
    let flip = look.flip();
    scene.lawn(910 + look.form, 0.0);
    scene.paved((-0.6, 0.6), (-0.6, -0.14), CONCRETE, Some(0.15));
    let wall = Matte.on(look.color(&[0xe9_e6db, 0xd7_dde0]));
    scene.dye(Dye::Main, wall);
    let blue = 0x2f_5a9e;
    let main = Block {
        xs: (-0.4, 0.4),
        ys: (-0.08, 0.28),
        z: 0.0,
        floors: 3,
        floor: 0.13,
    };
    let face = Face::Bands {
        band: wall,
        glass: Glass.on(0x55_86a8),
    };
    main.build(scene, face);
    main.roof(scene, parapet(wall, WHITE));
    let hall = Block {
        xs: mirrored((-0.12, 0.14), flip),
        ys: (-0.16, 0.0),
        z: 0.0,
        floors: 1,
        floor: 0.46,
    };
    scene.cuboid(hall.xs, hall.ys, (0.0, 0.46), Matte.on(blue), 0.002);
    hall.roof(scene, parapet(blue.into(), WHITE));
    let x = 0.01 * flip;
    let front = Wall::Front(-0.16);
    front.cuboid(
        scene,
        (x - 0.09, x + 0.09),
        (0.02, 0.28),
        (0.0, 0.006),
        Glass.on(0x7f_abc0),
    );
    front.door(scene, x - 0.032, 0.0, (0.058, 0.11), 0x2f_3a42, WHITE);
    front.door(scene, x + 0.032, 0.0, (0.058, 0.11), 0x2f_3a42, WHITE);
    sign(
        scene,
        front,
        (x - 0.1, x + 0.1),
        (0.3, 0.04),
        shade(blue, 0.75),
        6,
    );
    let star = Spot(x, -0.17, 0.4);
    for point in 0..5 {
        let angle = f64::from(point) * TAU / 5.0 + PI / 2.0;
        let tip = star + Spot(angle.cos() * 0.036, 0.0, angle.sin() * 0.036);
        scene.cone(star, tip, (0.013, 0.001), Metal.on(0xe6_c766), 6);
    }
    let z = main.top();
    roof_machines(scene, (0.26 * flip, 0.12), z + 0.004, wall);
    let mast = |up: f64| Spot(-0.28 * flip, 0.14, z + up);
    scene.cone(mast(0.0), mast(0.3), (0.012, 0.003), 0xd8_4a3au32, 6);
    scene.rod(
        mast(0.18) - Spot(0.03, 0.0, 0.0),
        mast(0.18) + Spot(0.03, 0.0, 0.0),
        0.003,
        WHITE,
        6,
    );
    cooler(scene, (-0.12 * flip, 0.16), z + 0.004);
    for (at, x) in [-0.36, -0.24, 0.26, 0.38].into_iter().enumerate() {
        let x = x * flip;
        let car = Car {
            is_tall: at % 2 == 1,
            color: 0xf4_f4f0,
            style: 0,
        };
        let first = scene.parts.len();
        car.park(scene, (x, -0.3), PI / 2.0);
        let roof = if at % 2 == 1 { 0.107 } else { 0.089 };
        scene.cuboid(
            (x - 0.022, x),
            (-0.322, -0.31),
            (roof, roof + 0.009),
            Glow.on(0xe0_3328),
            0.0,
        );
        scene.cuboid(
            (x, x + 0.022),
            (-0.322, -0.31),
            (roof, roof + 0.009),
            Glow.on(0x3a_78f0),
            0.0,
        );
        for side in [-0.0605, 0.0605] {
            let door = (x + side - 0.0015, x + side + 0.0015);
            scene.cuboid(door, (-0.36, -0.26), (0.024, 0.048), blue, 0.0);
        }
        // The lights stay on the roof.
        scene.keep(first);
    }
    flag(scene, (0.17 * flip, -0.4), 0.38, blue);
    trees(
        scene,
        &mut look,
        &[(-0.42, 0.4), (-0.14, 0.41), (0.14, 0.4), (0.42, 0.4)],
        (0.3, 0.4),
    );
}

pub fn clinic(scene: &mut Scene, style: usize) {
    let mut look = Look::new("clinic", style);
    let flip = look.flip();
    scene.lawn(920 + look.form, 0.0);
    scene.paved((-0.6, 0.6), (-0.6, -0.34), PAVER, Some(0.083));
    let teal = look.color(&[0x2a_9a94, 0x3f_8a6c]);
    scene.dye(Dye::Third, teal);
    let wall = Matte.on(0xf4_f3ec);
    let face = Face::Windows {
        wall,
        trim: shade(teal, 1.3),
        step: 0.1,
        size: (0.066, 0.068),
    };
    let main = Block {
        xs: mirrored((-0.4, 0.18), flip),
        ys: (-0.12, 0.2),
        z: 0.0,
        floors: 2,
        floor: 0.13,
    };
    main.build(scene, face);
    main.roof(scene, parapet(wall, teal));
    let hall = Block {
        xs: mirrored((0.12, 0.4), flip),
        ys: (-0.2, 0.12),
        z: 0.0,
        floors: 1,
        floor: 0.34,
    };
    scene.cuboid(hall.xs, hall.ys, (0.0, 0.34), Matte.on(teal), 0.002);
    hall.roof(scene, parapet(teal.into(), WHITE));
    let (front, x) = (Wall::Front(-0.2), 0.26 * flip);
    front.cuboid(
        scene,
        (x - 0.1, x + 0.1),
        (0.0, 0.17),
        (0.0, 0.006),
        Glass.on(0x7f_c0c0),
    );
    front.door(scene, x, 0.0, (0.07, 0.11), 0xf4_f3ec, WHITE);
    cross(scene, front, (x, 0.26), 0.05, shade(teal, 0.8));
    let side = if flip > 0.0 {
        Wall::Right(0.4)
    } else {
        Wall::Left(-0.4)
    };
    cross(
        scene,
        side,
        (side.along(-0.04), 0.24),
        0.05,
        shade(teal, 0.8),
    );
    scene.cuboid(
        (x - 0.13, x + 0.13),
        (-0.3, -0.2),
        (0.175, 0.187),
        WHITE,
        0.003,
    );
    for x in [x - 0.115, x + 0.115] {
        scene.rod(
            Spot(x, -0.285, 0.0),
            Spot(x, -0.285, 0.175),
            0.006,
            WHITE,
            8,
        );
    }
    scene.paved((x - 0.05, x + 0.05), (-0.4, -0.2), PAVER, Some(0.05));
    roof_machines(scene, (-0.05 * flip, 0.08), main.top() + 0.004, wall);
    for at in 0..3 {
        let x = (-0.33 + f64::from(at) * 0.08) * flip;
        let grass = ((x - 0.032, x + 0.032), (-0.08, 0.16));
        let color = if at % 2 == 0 { 0x7f_a84b } else { 0x94_b85a };
        scene.cuboid(grass.0, grass.1, (0.264, 0.274), color, 0.0);
    }
    for side in [(-0.38, -0.22), (-0.16, 0.0)] {
        planter(scene, mirrored(side, flip), (-0.25, -0.21), 0.0, &mut look);
    }
    scene.paved((-0.4, 0.4), (0.26, 0.6), ASPHALT, None);
    parked(scene, &look, (-0.38, 0.38), 0.355, 6);
    trees(
        scene,
        &mut look,
        &[
            (-0.42, -0.42),
            (-0.05 * flip, -0.42),
            (0.43, -0.44),
            (0.42 * flip, 0.2),
        ],
        (0.28, 0.36),
    );
}

pub fn school(scene: &mut Scene, style: usize) {
    let mut look = Look::new("school", style);
    let flip = look.flip();
    scene.lawn(930 + look.form, 0.05);
    scene.paved((-0.6, 0.6), (-0.6, -0.4), PAVER, Some(0.083));
    let brick = Brick.on(look.color(&[0xc2_7050, 0xb5_8a62]));
    let color = look.color(&[0x2f_72a8, 0x3f_8a5c]);
    scene.dye(Dye::Main, brick);
    scene.dye(Dye::Third, color);
    let face = Face::Windows {
        wall: brick,
        trim: WHITE,
        step: 0.105,
        size: (0.078, 0.075),
    };
    let wings = [
        Block {
            xs: (-0.43, 0.43),
            ys: (0.08, 0.32),
            z: 0.0,
            floors: 2,
            floor: 0.135,
        },
        Block {
            xs: mirrored((-0.43, -0.16), flip),
            ys: (-0.26, 0.08),
            z: 0.0,
            floors: 2,
            floor: 0.135,
        },
    ];
    for wing in wings {
        wing.build(scene, face);
        wing.roof(scene, parapet(brick, WHITE));
        for (wall, along) in wing.walls() {
            wall.cuboid(scene, along, (0.13, 0.142), (0.0, 0.008), CREAM);
        }
    }
    let x = -0.06 * flip;
    let entry = ((x - 0.09, x + 0.09), (0.0, 0.1));
    scene.cuboid(entry.0, entry.1, (0.0, 0.36), Matte.on(color), 0.002);
    let front = Wall::Front(0.0);
    front.cuboid(
        scene,
        (x - 0.06, x + 0.06),
        (0.0, 0.2),
        (0.0, 0.005),
        Glass.on(0x7f_abc0),
    );
    front.door(scene, x, 0.0, (0.07, 0.11), 0xe0_a32c, WHITE);
    let clock = Spot(x, -0.001, 0.29);
    scene.rod(clock, clock - Spot(0.0, 0.01, 0.0), 0.038, WHITE, 24);
    for (dx, dz) in [(0.0, 0.026), (0.018, 0.0)] {
        let from = clock - Spot(0.0, 0.011, 0.0);
        scene.rod(from, from + Spot(dx, 0.0, dz), 0.003, DARK, 5);
    }
    let lid = ((entry.0.0 - 0.012, entry.0.1 + 0.012), (-0.012, 0.112));
    scene.cuboid(lid.0, lid.1, (0.36, 0.375), WHITE, 0.003);
    scene.paved((x - 0.04, x + 0.04), (-0.4, 0.0), PAVER, Some(0.05));
    cooler(scene, (0.25 * flip, 0.22), 0.274);
    cooler(scene, (0.1 * flip, 0.22), 0.274);
    cooler(scene, (-0.3 * flip, -0.1), 0.274);
    // A place to play, with lines on colored ground.
    let play = (mirrored((0.06, 0.42), flip), (-0.28, 0.0));
    scene.flat(play.0, play.1, (0.0, 0.006), 0xc9_7a55u32);
    let inner = ((play.0.0 + 0.02, play.0.1 - 0.02), (-0.26, -0.02));
    for (xs, ys) in [
        (inner.0, (inner.1.0, inner.1.0 + 0.005)),
        (inner.0, (inner.1.1 - 0.005, inner.1.1)),
        ((inner.0.0, inner.0.0 + 0.005), inner.1),
        ((inner.0.1 - 0.005, inner.0.1), inner.1),
        ((0.24 * flip - 0.0025, 0.24 * flip + 0.0025), inner.1),
    ] {
        scene.flat(xs, ys, (0.006, 0.007), WHITE);
    }
    for (x, way) in [(play.0.0 + 0.015, 1.0), (play.0.1 - 0.015, -1.0)] {
        let at = |z| Spot(x, -0.14, z);
        scene.rod(at(0.0), at(0.13), 0.004, 0x5c_656au32, 6);
        let board = (x + way * 0.012 - 0.002, x + way * 0.012 + 0.002);
        scene.cuboid(board, (-0.175, -0.105), (0.115, 0.165), WHITE, 0.0);
    }
    coach(scene, (0.24 * flip, -0.46), 0.0, 0.25, (0xf2_b52e, DARK));
    flag(scene, (x + 0.11 * flip, -0.34), 0.36, color);
    trees(
        scene,
        &mut look,
        &[
            (-0.43 * flip, -0.4),
            (-0.24 * flip, -0.42),
            (-0.3, 0.42),
            (0.02, 0.42),
            (0.34, 0.42),
        ],
        (0.27, 0.36),
    );
}

/// How high a hill of waste is at some share of its radius, as a share of its height.
fn slope(share: f64) -> f64 {
    let down = |from: f64, to: f64| ((share - from) / (to - from)).clamp(0.0, 1.0);
    1.0 - 0.45 * down(0.4, 0.68) - 0.55 * down(0.74, 1.0)
}

/// Waste in layers, with a machine that flattens it.
pub fn landfill(scene: &mut Scene, style: usize, is_utility: bool) {
    let name = if is_utility {
        "landfill-utility"
    } else {
        "landfill"
    };
    let mut look = Look::new(name, style);
    let flip = look.flip();
    scene.lawn(940 + look.form, 0.4);
    scene.flat((-0.46, 0.46), (-0.42, 0.46), (0.0, 0.003), 0xa8_8a62u32);
    const WASTE: [Rgb; 6] = [
        0xb9_ac96, 0x8f_9aa0, 0xc9_b48a, 0x7c_8f86, 0xd2_cbbd, 0xa3_7f68,
    ];
    // Hills with flat tops.
    let hills = if is_utility {
        [(-0.12, 0.12, 0.3, 0.17), (0.2, 0.22, 0.2, 0.11)]
    } else {
        [(-0.14, 0.18, 0.26, 0.13), (0.16, 0.1, 0.24, 0.2)]
    };
    for (at, (x, y, radius, high)) in hills.into_iter().enumerate() {
        let x = x * flip;
        let spot = |z| Spot(x, y, z);
        let soil = if at == 0 { 0x9c_8058 } else { 0x86_9a52 };
        scene.cone(
            spot(0.0),
            spot(high * 0.55),
            (radius, radius * 0.74),
            soil,
            14,
        );
        scene.cone(
            spot(high * 0.55),
            spot(high),
            (radius * 0.68, radius * 0.4),
            shade(soil, 1.08),
            14,
        );
        for _ in 0..70 {
            let angle = look.chance.between(0.0, TAU);
            let share = look.chance.between(0.0, 0.95).sqrt();
            let far = radius * share;
            // The outline of both cones, a little below their surface.
            let z = high * slope(share) - 0.003;
            let size = look.chance.between(0.008, 0.02);
            let (px, py) = (x + angle.cos() * far, y + angle.sin() * far);
            let paint = look.chance.pick(&WASTE);
            let first = scene.parts.len();
            scene.cuboid(
                (-size, size),
                (-size * 0.7, size * 0.7),
                (0.0, size),
                paint,
                0.001,
            );
            let turn = look.chance.between(0.0, PI);
            scene.place(first, Spot(px, py, z), turn, 1.0);
        }
    }
    // The bulldozer.
    let first = scene.parts.len();
    let yellow = Satin.on(0xf0_b12c);
    for y in [-0.035, 0.035] {
        scene.cuboid(
            (-0.055, 0.055),
            (y - 0.011, y + 0.011),
            (0.0, 0.032),
            DARK,
            0.006,
        );
    }
    scene.cuboid(
        (-0.045, 0.05),
        (-0.024, 0.024),
        (0.018, 0.058),
        yellow,
        0.004,
    );
    scene.cuboid(
        (-0.04, 0.005),
        (-0.022, 0.022),
        (0.058, 0.1),
        Glass.on(0x2f_4452),
        0.002,
    );
    scene.cuboid(
        (-0.044, 0.009),
        (-0.026, 0.026),
        (0.1, 0.106),
        yellow,
        0.002,
    );
    scene.cuboid(
        (0.07, 0.078),
        (-0.055, 0.055),
        (0.004, 0.052),
        yellow,
        0.002,
    );
    let (_, _, _, high) = hills[0];
    let z = if is_utility { high } else { 0.004 };
    let place = if is_utility {
        (hills[0].0 * flip, hills[0].1)
    } else {
        (-0.24 * flip, -0.16)
    };
    scene.place(
        first,
        Spot(place.0, place.1, z),
        if flip > 0.0 { 0.3 } else { 2.8 },
        1.0,
    );
    // The gate with a scale and a hut.
    scene.paved(mirrored((0.12, 0.3), flip), (-0.6, -0.2), ASPHALT, None);
    let hut = mirrored((0.34, 0.44), flip);
    scene.cuboid(hut, (-0.36, -0.25), (0.0, 0.1), WHITE, 0.002);
    scene.cuboid(
        (hut.0 - 0.012, hut.1 + 0.012),
        (-0.375, -0.235),
        (0.1, 0.112),
        0x3f_8a5cu32,
        0.002,
    );
    Wall::Front(-0.36).window(scene, 0.39 * flip, 0.045, (0.05, 0.035), 0x3f_8a5c, None);
    coach(
        scene,
        (0.21 * flip, -0.32),
        PI / 2.0,
        0.2,
        (0x4d_8f52, WHITE),
    );
    fence(scene, mirrored((-0.46, 0.08), flip), -0.42);
    if is_utility {
        pipe(
            scene,
            &[
                (0.2 * flip, 0.22, 0.1),
                (0.2 * flip, 0.22, 0.19),
                (0.4 * flip, 0.22, 0.19),
                (0.4 * flip, 0.22, 0.0),
            ],
            0.009,
            0xe0_a32c,
        );
    }
    trees(
        scene,
        &mut look,
        &[(-0.43, 0.44), (0.43, 0.43), (-0.4 * flip, -0.36)],
        (0.26, 0.34),
    );
}

pub fn recycling_center(scene: &mut Scene, style: usize) {
    let mut look = Look::new("recycling", style);
    let flip = look.flip();
    scene.lawn(960 + look.form, 0.1);
    scene.paved((-0.46, 0.46), (-0.6, 0.44), CONCRETE, Some(0.23));
    let green = look.color(&[0x4d_9a4f, 0x2f_8f83]);
    let wall = Satin.on(look.color(&[0xee_efe8, 0xe6_e4d6]));
    scene.dye(Dye::Main, wall);
    scene.dye(Dye::Third, green);
    let hall = Block {
        xs: mirrored((-0.42, 0.14), flip),
        ys: (0.02, 0.4),
        z: 0.0,
        floors: 1,
        floor: 0.26,
    };
    scene.cuboid(hall.xs, hall.ys, (0.0, 0.26), wall, 0.002);
    hall.roof(scene, parapet(green.into(), WHITE));
    for (side, along) in hall.walls() {
        side.cuboid(scene, along, (0.19, 0.265), (0.0, 0.007), Satin.on(green));
        side.cuboid(
            scene,
            (along.0 + 0.03, along.1 - 0.03),
            (0.14, 0.175),
            (0.0, 0.005),
            WINDOW,
        );
    }
    let front = Wall::Front(0.02);
    for bay in 0..2 {
        let (from, to) = Block::bay(hall.xs, 2, bay);
        front.cuboid(
            scene,
            (from + 0.05, to - 0.05),
            (0.0, 0.13),
            (0.0, 0.004),
            DARK,
        );
    }
    // Three arrows that follow each other.
    let middle = Spot(-0.14 * flip, 0.01, 0.228);
    for arrow in 0..3 {
        let at = |share: f64| {
            let angle = (f64::from(arrow) + share) * TAU / 3.0 + PI / 2.0;
            middle + Spot(angle.cos() * 0.032, 0.0, angle.sin() * 0.026)
        };
        scene.rod(at(0.05), at(0.35), 0.005, WHITE, 6);
        scene.rod(at(0.35), at(0.62), 0.005, WHITE, 6);
        scene.cone(at(0.6), at(0.9), (0.012, 0.001), WHITE, 6);
    }
    for at in 0..4 {
        let x = (-0.34 + f64::from(at) * 0.13) * flip;
        let panel = [
            Spot(x - 0.05, 0.12, 0.275),
            Spot(x + 0.05, 0.12, 0.275),
            Spot(x + 0.05, 0.24, 0.33),
            Spot(x - 0.05, 0.24, 0.33),
        ];
        scene.slab(&panel, 0.004, Glass.on(0x24_477a));
    }
    // Bays for what was sorted.
    const HEAPS: [Rgb; 4] = [0x7f_b5c4, 0xc9_a06a, 0xd9_d4c6, 0x6f_9a55];
    for (bay, color) in HEAPS.into_iter().enumerate() {
        let y = 0.36 - bay as f64 * 0.125;
        let xs = mirrored((0.22, 0.44), flip);
        scene.cuboid(xs, (y + 0.05, y + 0.06), (0.0, 0.085), 0x9a_978eu32, 0.0);
        for _ in 0..24 {
            let x = look.chance.between(0.27, 0.43) * flip;
            let dy = look.chance.between(-0.045, 0.035);
            let size = look.chance.between(0.012, 0.022);
            let z = look.chance.between(0.0, 0.04);
            scene.cuboid(
                (x - size, x + size),
                (y + dy - size, y + dy + size),
                (z, z + size * 1.4),
                color,
                0.002,
            );
        }
    }
    let back = mirrored((0.44, 0.452), flip);
    scene.cuboid(back, (-0.07, 0.42), (0.0, 0.085), 0x9a_978eu32, 0.0);
    for (at, color) in [0x3c_7fa6, 0xe0_a33a, green].into_iter().enumerate() {
        container(scene, ((-0.34 + 0.2 * at as f64) * flip, -0.36), 0.0, color);
    }
    coach(scene, (-0.14 * flip, -0.17), 0.0, 0.21, (green, WHITE));
    trees(
        scene,
        &mut look,
        &[(-0.44, -0.45), (0.43, -0.42), (0.3 * flip, -0.44)],
        (0.27, 0.34),
    );
}

pub fn hospital(scene: &mut Scene, style: usize) {
    let mut look = Look::new("hospital", style);
    let flip = look.flip();
    scene.paved((-0.6, 0.6), (-0.6, 0.6), PAVER, Some(0.083));
    let teal = look.color(&[0x2a_8f9a, 0x35_6bab]);
    scene.dye(Dye::Third, teal);
    let wall = Matte.on(0xf5_f3ec);
    let face = Face::Bands {
        band: wall,
        glass: Glass.on(0x5d_94b3),
    };
    let base = Block {
        xs: (-0.42, 0.42),
        ys: (-0.2, 0.36),
        z: 0.0,
        floors: 2,
        floor: 0.12,
    };
    base.build(scene, face);
    base.roof(scene, parapet(wall, teal));
    let deck = base.top();
    let main = Block {
        xs: mirrored((-0.4, 0.12), flip),
        ys: (0.06, 0.32),
        z: deck,
        floors: 5,
        floor: 0.108,
    };
    main.build(scene, face);
    main.roof(scene, parapet(wall, teal));
    let wing = Block {
        xs: mirrored((0.12, 0.38), flip),
        ys: (-0.1, 0.32),
        floors: 3,
        ..main
    };
    wing.build(scene, face);
    wing.roof(scene, parapet(wall, teal));
    let core = (mirrored((0.05, 0.15), flip), (0.02, 0.14));
    let top = main.top();
    scene.cuboid(core.0, core.1, (deck, top + 0.09), Matte.on(teal), 0.003);
    cross(
        scene,
        Wall::Front(0.02),
        (0.1 * flip, top + 0.02),
        0.042,
        shade(teal, 0.75),
    );
    // Where helicopters land.
    let (x, y, z) = (0.25 * flip, 0.12, wing.top() + 0.03);
    let at = |up: f64| Spot(x, y, z + up);
    scene.rod(at(-0.03), at(0.0), 0.05, 0x8c_9295u32, 12);
    scene.rod(at(0.0), at(0.012), 0.12, 0x5f_676cu32, 28);
    scene.rod(at(0.012), at(0.0135), 0.105, 0xf2_c14eu32, 28);
    scene.rod(at(0.0135), at(0.015), 0.096, 0x5f_676cu32, 28);
    for (xs, ys) in [
        ((x - 0.04, x - 0.024), (y - 0.045, y + 0.045)),
        ((x + 0.024, x + 0.04), (y - 0.045, y + 0.045)),
        ((x - 0.03, x + 0.03), (y - 0.008, y + 0.008)),
    ] {
        scene.cuboid(xs, ys, (z + 0.015, z + 0.017), WHITE, 0.0);
    }
    roof_machines(scene, (-0.2 * flip, 0.18), top + 0.004, wall);
    cooler(scene, (-0.05 * flip, 0.22), top + 0.004);
    let garden = (mirrored((-0.38, 0.08), flip), (-0.17, 0.03));
    scene.cuboid(
        garden.0,
        garden.1,
        (deck + 0.004, deck + 0.012),
        0x86_ab50u32,
        0.0,
    );
    planter(
        scene,
        mirrored((-0.34, -0.04), flip),
        (-0.13, -0.09),
        deck + 0.012,
        &mut look,
    );
    let front = Wall::Front(-0.2);
    let x = -0.14 * flip;
    for u in [x - 0.04, x + 0.04] {
        front.door(scene, u, 0.0, (0.065, 0.107), 0x2f_3a42, WHITE);
    }
    scene.cuboid(
        (x - 0.13, x + 0.13),
        (-0.33, -0.2),
        (0.112, 0.128),
        teal,
        0.003,
    );
    for x in [x - 0.115, x + 0.115] {
        scene.rod(
            Spot(x, -0.315, 0.0),
            Spot(x, -0.315, 0.112),
            0.007,
            WHITE,
            8,
        );
    }
    // The way in for emergencies.
    let bay = mirrored((0.14, 0.38), flip);
    scene.paved(bay, (-0.6, -0.2), ASPHALT, None);
    front.cuboid(scene, bay, (0.1, 0.135), (0.0, 0.08), 0xc8_352au32);
    front.cuboid(
        scene,
        (bay.0 + 0.03, bay.1 - 0.03),
        (0.0, 0.09),
        (0.0, 0.006),
        WINDOW,
    );
    for x in [0.2, 0.32] {
        let x = x * flip;
        let first = scene.parts.len();
        coach(scene, (x, -0.33), PI / 2.0, 0.15, (0xf6_f5ef, 0xd8_452f));
        scene.cuboid(
            (x - 0.02, x + 0.02),
            (-0.29, -0.28),
            (0.139, 0.151),
            Glow.on(0x4a_90ff),
            0.0,
        );
        scene.keep(first);
    }
    let places = [
        (-0.42, -0.42),
        (-0.24 * flip, -0.44),
        (0.0, -0.43),
        (0.45, -0.42),
        (-0.2, 0.44),
        (0.2, 0.44),
    ];
    trees(scene, &mut look, &places, (0.27, 0.32));
}

pub fn bus_depot(scene: &mut Scene, style: usize) {
    let mut look = Look::new("bus-depot", style);
    let flip = look.flip();
    scene.lawn(970 + look.form, 0.0);
    scene.paved((-0.46, 0.46), (-0.6, 0.44), ASPHALT, None);
    let color = look.color(&[0xe0_8a2c, 0x2f_8f83]);
    let wall = Matte.on(look.color(&[0xf0_ebdd, 0xe3_e6e2]));
    scene.dye(Dye::Main, wall);
    scene.dye(Dye::Third, color);
    let hall = Block {
        xs: mirrored((-0.44, 0.2), flip),
        ys: (0.06, 0.4),
        z: 0.0,
        floors: 1,
        floor: 0.23,
    };
    scene.cuboid(hall.xs, hall.ys, (0.0, 0.23), wall, 0.002);
    // Vaults over each bay.
    for bay in 0..4 {
        let (from, to) = Block::bay(hall.xs, 4, bay);
        let (x, radius) = (f64::midpoint(from, to), (to - from) / 2.0);
        for piece in 0..8 {
            let at = |step: i32, y: f64| {
                let (sine, cosine) = (f64::from(step) * PI / 8.0).sin_cos();
                Spot(x + cosine * radius, y, 0.23 + sine * radius * 0.6)
            };
            let sheet = [
                at(piece, 0.045),
                at(piece, 0.415),
                at(piece + 1, 0.415),
                at(piece + 1, 0.045),
            ];
            let paint = if piece == 3 || piece == 4 {
                Glass.on(0x9f_c6cf)
            } else {
                Satin.on(color)
            };
            scene.slab(&sheet, -0.006, paint);
        }
        let front = Wall::Front(0.06);
        front.cuboid(
            scene,
            (from + 0.014, to - 0.014),
            (0.0, 0.17),
            (0.0, 0.005),
            DARK,
        );
        front.cuboid(
            scene,
            (from, to),
            (0.185, 0.21),
            (0.0, 0.01),
            Satin.on(color),
        );
        if (bay + look.form).is_multiple_of(2) {
            coach(scene, (x, 0.02), -PI / 2.0, 0.26, (0xf2_f0e8, color));
        }
    }
    let office = Block {
        xs: mirrored((0.2, 0.44), flip),
        ys: (0.0, 0.34),
        z: 0.0,
        floors: 2,
        floor: 0.13,
    };
    let face = Face::Windows {
        wall,
        trim: color,
        step: 0.085,
        size: (0.056, 0.066),
    };
    office.build(scene, face);
    office.roof(scene, parapet(wall, color));
    let x = 0.32 * flip;
    Wall::Front(0.0).door(scene, x, 0.0, (0.06, 0.107), color, WHITE);
    sign(
        scene,
        Wall::Front(0.0),
        (x - 0.09, x + 0.09),
        (0.255, 0.04),
        color,
        5,
    );
    cooler(scene, (x, 0.2), 0.264);
    // Buses in a row, at an angle.
    for at in 0..4 {
        let x = (-0.32 + f64::from(at) * 0.15) * flip;
        if at != 2 {
            coach(
                scene,
                (x, -0.28),
                PI / 2.0 - 0.35 * flip,
                0.26,
                (0xf2_f0e8, if at == 1 { 0x3a_78b0 } else { color }),
            );
        }
    }
    let x = 0.38 * flip;
    tank(scene, (x, -0.14), 0.035, (0.0, 0.1), 0xe6_e5de);
    trees(
        scene,
        &mut look,
        &[(0.4 * flip, -0.36), (0.42 * flip, -0.24)],
        (0.26, 0.32),
    );
}

pub fn rail_yard(scene: &mut Scene, style: usize) {
    let mut look = Look::new("rail-yard", style);
    let flip = look.flip();
    scene.lawn(980 + look.form, 0.3);
    scene.flat((-0.6, 0.6), (-0.3, 0.42), (0.0, 0.005), 0xa3_9a8au32);
    let color = look.color(&[0x3f_8a6c, 0xc8_5a35]);
    scene.dye(Dye::Third, color);
    let tracks = [-0.22, -0.08, 0.1, 0.26];
    for y in tracks {
        for tie in 0..22 {
            let x = -0.58 + f64::from(tie) * 0.055;
            scene.flat(
                (x - 0.009, x + 0.009),
                (y - 0.05, y + 0.05),
                (0.004, 0.009),
                0x73_5c47u32,
            );
        }
        for rail in [-0.028, 0.028] {
            let ys = (y + rail - 0.003, y + rail + 0.003);
            scene.flat((-0.6, 0.6), ys, (0.008, 0.015), Metal.on(0xb9_bfc0));
        }
    }
    // Two tracks end in a shed.
    let shed = (mirrored((-0.44, -0.02), flip), (0.02, 0.35));
    for y in [0.02, 0.17, 0.33] {
        let ys = (y, y + 0.02);
        scene.cuboid(shed.0, ys, (0.0, 0.2), Brick.on(0xb5_654c), 0.0);
    }
    for (from, to) in [(0.01, 0.18), (0.18, 0.36)] {
        let middle = f64::midpoint(from, to);
        for (a, b) in [(from, middle), (to, middle)] {
            let mut cover = [
                Spot(shed.0.0 - 0.01, a, 0.2),
                Spot(shed.0.1 + 0.01, a, 0.2),
                Spot(shed.0.1 + 0.01, b, 0.26),
                Spot(shed.0.0 - 0.01, b, 0.26),
            ];
            if a > b {
                cover.reverse();
            }
            scene.slab(&cover, 0.008, Satin.on(color));
        }
        let light = (shed.0.0 + 0.04, shed.0.1 - 0.04);
        scene.cuboid(
            light,
            (middle - 0.018, middle + 0.018),
            (0.255, 0.278),
            Glass.on(0x9f_c6cf),
            0.003,
        );
    }
    let mut wagon = |x: f64, y: f64, color: Rgb, is_engine: bool| {
        let first = scene.parts.len();
        scene.cuboid((-0.13, 0.13), (-0.036, 0.036), (0.022, 0.032), DARK, 0.0);
        for x in [-0.09, -0.06, 0.06, 0.09] {
            for y in [-0.032, 0.026] {
                let at = |y| Spot(x, y, 0.024);
                scene.rod(at(y), at(y + 0.006), 0.012, DARK, 10);
            }
        }
        if is_engine {
            scene.cuboid(
                (-0.125, 0.06),
                (-0.028, 0.028),
                (0.032, 0.105),
                Satin.on(color),
                0.004,
            );
            scene.cuboid(
                (0.06, 0.125),
                (-0.034, 0.034),
                (0.032, 0.126),
                Satin.on(color),
                0.005,
            );
            scene.cuboid(
                (0.078, 0.127),
                (-0.0352, 0.0352),
                (0.088, 0.114),
                Glass.on(0x2f_4452),
                0.0,
            );
            scene.cuboid(
                (-0.126, 0.126),
                (-0.036, 0.036),
                (0.05, 0.06),
                0xf2_c14eu32,
                0.0,
            );
        } else {
            scene.cuboid(
                (-0.125, 0.125),
                (-0.034, 0.034),
                (0.032, 0.118),
                Satin.on(color),
                0.004,
            );
            scene.cuboid(
                (-0.112, 0.112),
                (-0.0352, 0.0352),
                (0.074, 0.102),
                Glass.on(0x2f_4452),
                0.0,
            );
            scene.cuboid(
                (-0.126, 0.126),
                (-0.0355, 0.0355),
                (0.046, 0.056),
                WHITE,
                0.0,
            );
        }
        scene.place(first, Spot(x, y, 0.0), 0.0, 1.0);
    };
    wagon(-0.28 * flip, -0.22, color, true);
    wagon(0.0, -0.22, 0xc9_b48a, false);
    wagon(0.28 * flip, -0.22, 0xc9_b48a, false);
    wagon(0.24 * flip, -0.08, 0x3a_78b0, false);
    wagon(0.14 * flip, 0.1, color, false);
    wagon(0.3 * flip, 0.26, 0xb5_4f3c, true);
    // Lights on a mast, and the tower that sets the points.
    for x in [-0.44, 0.44] {
        let at = |z| Spot(x, -0.33, z);
        scene.rod(at(0.0), at(0.4), 0.006, 0x8c_9295u32, 8);
        scene.cuboid(
            (x - 0.03, x + 0.03),
            (-0.337, -0.323),
            (0.4, 0.414),
            Glow.on(0xff_f3cf),
            0.0,
        );
    }
    let x = -0.3 * flip;
    scene.cuboid(
        (x - 0.05, x + 0.05),
        (-0.46, -0.37),
        (0.0, 0.15),
        Brick.on(0xb5_654c),
        0.0,
    );
    scene.cuboid(
        (x - 0.062, x + 0.062),
        (-0.472, -0.358),
        (0.15, 0.22),
        Glass.on(0x7f_abc0),
        0.0,
    );
    scene.cuboid(
        (x - 0.075, x + 0.075),
        (-0.485, -0.345),
        (0.22, 0.234),
        color,
        0.003,
    );
    trees(
        scene,
        &mut look,
        &[(0.0, -0.42), (0.22 * flip, -0.42), (-0.44 * flip, -0.44)],
        (0.24, 0.3),
    );
}

/// A station that burns gas, with a yard full of transformers.
pub fn power(scene: &mut Scene, style: usize) {
    let mut look = Look::new("power", style);
    let flip = look.flip();
    scene.lawn(990 + look.form, 0.1);
    scene.flat((-0.45, 0.45), (-0.42, 0.44), (0.0, 0.005), 0xb5_afa2u32);
    let color = look.color(&[0x3a_78b0, 0xe0_a32c]);
    scene.dye(Dye::Third, color);
    let hall = Block {
        xs: mirrored((-0.42, 0.06), flip),
        ys: (0.06, 0.38),
        z: 0.0,
        floors: 1,
        floor: 0.36,
    };
    let wall = 0xe9_e8e1;
    scene.cuboid(hall.xs, hall.ys, (0.0, 0.36), Satin.on(wall), 0.002);
    hall.roof(scene, parapet(wall.into(), color));
    for (side, along) in hall.walls() {
        side.cuboid(scene, along, (0.3, 0.365), (0.0, 0.007), Satin.on(color));
        let count = ((along.1 - along.0) / 0.08).round() as usize;
        for bay in 0..count {
            let (a, b) = Block::bay(along, count, bay);
            side.cuboid(
                scene,
                (a + 0.014, b - 0.014),
                (0.1, 0.25),
                (0.0, 0.005),
                WINDOW,
            );
        }
    }
    let bolt = Spot(-0.18 * flip, 0.045, 0.332);
    for (from, to) in [
        ((0.012, 0.024), (-0.012, -0.002)),
        ((-0.012, -0.002), (0.012, 0.002)),
        ((0.012, 0.002), (-0.012, -0.024)),
    ] {
        let at = |(x, z): (f64, f64)| bolt + Spot(x, 0.0, z);
        scene.rod(at(from), at(to), 0.004, 0xff_f3cfu32, 6);
    }
    for x in [-0.32, -0.16, 0.0] {
        cooler(scene, (x * flip, 0.24), 0.364);
    }
    for x in [0.16, 0.3] {
        stack(scene, (x * flip, 0.32), 0.034, 0.98, 0xe4_e0d6, 0xcb_4a38);
        let xs = mirrored((x - 0.045, x + 0.045), flip);
        scene.cuboid(xs, (0.25, 0.39), (0.0, 0.14), Satin.on(0xb9_c0c2), 0.003);
    }
    pipe(
        scene,
        &[
            (0.06 * flip, 0.2, 0.24),
            (0.16 * flip, 0.2, 0.24),
            (0.16 * flip, 0.3, 0.24),
        ],
        0.02,
        0xb9_c0c2,
    );
    // Transformers below a frame with wires.
    for x in [-0.3, -0.06, 0.18] {
        let x = x * flip;
        scene.cuboid(
            (x - 0.045, x + 0.045),
            (-0.17, -0.09),
            (0.01, 0.1),
            Satin.on(0x7f_8f96),
            0.004,
        );
        for fin in 0..5 {
            let y = -0.165 + f64::from(fin) * 0.017;
            scene.cuboid(
                (x - 0.062, x + 0.062),
                (y - 0.003, y + 0.003),
                (0.02, 0.088),
                0x6a_787eu32,
                0.0,
            );
        }
        for post in [-0.026, 0.0, 0.026] {
            let at = |z| Spot(x + post, -0.13, z);
            scene.cone(at(0.1), at(0.15), (0.008, 0.004), 0xc9_7a55u32, 8);
            scene.rod(at(0.15), Spot(x + post, -0.28, 0.27), 0.0014, DARK, 4);
        }
    }
    for x in [-0.42, 0.0, 0.42] {
        for dx in [-0.02, 0.02] {
            scene.rod(
                Spot(x + dx, -0.28, 0.0),
                Spot(x, -0.28, 0.32),
                0.005,
                0x9f_a7aau32,
                6,
            );
        }
    }
    for z in [0.27, 0.3] {
        scene.rod(
            Spot(-0.44, -0.28, z),
            Spot(0.44, -0.28, z),
            0.005,
            0x9f_a7aau32,
            6,
        );
    }
    fence(scene, (-0.45, 0.45), -0.42);
    trees(
        scene,
        &mut look,
        &[(0.4 * flip, 0.02), (0.41 * flip, -0.16)],
        (0.24, 0.3),
    );
}

/// A water tower, and basins that clean the water.
pub fn water(scene: &mut Scene, style: usize) {
    let mut look = Look::new("water", style);
    let flip = look.flip();
    scene.lawn(1000 + look.form, 0.05);
    let color = look.color(&[0x3a_8fc0, 0x3f_9a94]);
    scene.dye(Dye::Main, color);
    let (x, y) = (-0.24 * flip, 0.2);
    let at = |z: f64| Spot(x, y, z);
    scene.cone(at(0.0), at(0.06), (0.09, 0.05), CONCRETE, 20);
    scene.rod(at(0.06), at(0.5), 0.038, WHITE, 20);
    scene.cone(at(0.46), at(0.6), (0.04, 0.16), Satin.on(color), 28);
    scene.rod(at(0.6), at(0.71), 0.16, WHITE, 28);
    scene.rod(at(0.63), at(0.665), 0.1615, Satin.on(color), 28);
    scene.cone(at(0.71), at(0.78), (0.16, 0.05), Satin.on(color), 28);
    scene.rod(at(0.78), at(0.8), 0.02, WHITE, 12);
    for (x, y) in [(0.18, 0.26), (0.18, -0.06)] {
        let at = |z: f64| Spot(x * flip, y, z);
        scene.rod(at(0.0), at(0.05), 0.15, CONCRETE, 32);
        scene.rod(at(0.05), at(0.052), 0.138, Water.on(0x4f_b7d2), 32);
        scene.rod(at(0.0), at(0.075), 0.02, 0x8c_9295u32, 12);
        let (a, b) = (
            at(0.07) - Spot(0.148, 0.0, 0.0),
            at(0.07) + Spot(0.148, 0.0, 0.0),
        );
        scene.rod(a, b, 0.008, 0xd8_dcdcu32, 6);
    }
    let house = Block {
        xs: mirrored((-0.42, -0.08), flip),
        ys: (-0.26, -0.04),
        z: 0.0,
        floors: 1,
        floor: 0.16,
    };
    let brick = Brick.on(look.color(&[0xc7_7a58, 0xd5_a57c]));
    let face = Face::Windows {
        wall: brick,
        trim: WHITE,
        step: 0.1,
        size: (0.06, 0.075),
    };
    house.build(scene, face);
    house.roof(scene, parapet(brick, color));
    Wall::Front(-0.26).door(scene, -0.25 * flip, 0.0, (0.06, 0.107), color, WHITE);
    cooler(scene, (-0.3 * flip, -0.14), 0.164);
    pipe(
        scene,
        &[
            (-0.24 * flip, 0.16, 0.03),
            (-0.24 * flip, 0.0, 0.03),
            (-0.24 * flip, -0.04, 0.03),
        ],
        0.016,
        color,
    );
    pipe(
        scene,
        &[(-0.08 * flip, -0.12, 0.04), (0.04 * flip, -0.12, 0.04)],
        0.016,
        color,
    );
    scene.paved(
        (-0.25 * flip - 0.04, -0.25 * flip + 0.04),
        (-0.6, -0.26),
        PAVER,
        Some(0.05),
    );
    planter(
        scene,
        mirrored((-0.16, -0.02), flip),
        (-0.36, -0.32),
        0.0,
        &mut look,
    );
    trees(
        scene,
        &mut look,
        &[
            (-0.42 * flip, -0.4),
            (0.12 * flip, -0.4),
            (0.38 * flip, -0.38),
            (-0.44 * flip, 0.42),
        ],
        (0.28, 0.38),
    );
}
